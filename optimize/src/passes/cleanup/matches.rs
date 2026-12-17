use super::*;
fn unguarded(g: &Opt<Expr>) -> bool {
    matches!(g, Opt::None)
}
fn wildcard(p: &Pat) -> bool {
    matches!(p, Pat::PWild | Pat::PVar(..))
}
/// Specialize a pattern matrix one column at a time. Each row stays intact:
/// coverage of independent tuple columns does not imply coverage of their product.
fn covers(patterns: &[Pat], ty: &Ty, c: &Context) -> bool {
    enum Tag {
        Bool(bool),
        Tuple,
        Variant(u64, Vec<u64>),
    }
    fn specialize(p: &Pat, tag: &Tag, arity: usize, c: &Context) -> Vec<Vec<Pat>> {
        if wildcard(p) {
            return vec![vec![Pat::PWild; arity]];
        }
        match (p, tag) {
            (Pat::PAt(_, _, p), _) => specialize(p, tag, arity, c),
            (Pat::POr(ps), _) => vec(*ps.clone())
                .into_iter()
                .flat_map(|p| specialize(&p, tag, arity, c))
                .collect(),
            (Pat::PLit(Lit::LBool(a)), Tag::Bool(b)) if a == b => vec![vec![]],
            (Pat::PTuple(xs), Tag::Tuple) => vec![vec(*xs.clone())],
            (Pat::PCtor(path, xs), Tag::Variant(n, _)) if written(path).last() == Some(n) => {
                vec![match xs.as_ref() {
                    Opt::Some(ps) => vec(ps.clone()),
                    Opt::None => Vec::new(),
                }]
            }
            (Pat::PRawIdent(s), Tag::Variant(n, _))
                if n == s
                    && arity == 0
                    && c.index
                        .resolve(c.module, &[*s], c.symbols, |k| {
                            c.index.constants.contains(k)
                        })
                        .is_none() =>
            {
                vec![vec![]]
            }
            (Pat::PStruct(path, fs, _), Tag::Variant(n, order))
                if written(path).last() == Some(n) =>
            {
                let fields: BTreeMap<_, _> = vec(*fs.clone()).into_iter().collect();
                vec![order
                    .iter()
                    .map(|id| fields.get(id).cloned().unwrap_or(Pat::PWild))
                    .collect()]
            }
            _ => vec![],
        }
    }
    fn matrix(rows: Vec<Vec<Pat>>, types: &[Ty], c: &Context, budget: &mut usize) -> bool {
        if rows.is_empty() {
            return false;
        }
        if rows.iter().any(|row| row.iter().all(wildcard)) {
            return true;
        }
        if *budget == 0 || types.is_empty() {
            return false;
        }
        *budget -= 1;
        let t = match &types[0] {
            Ty::TyRef(_, _, t) => t.as_ref(),
            t => t,
        };
        // A column consisting entirely of wildcards cannot constrain coverage.
        if rows.iter().all(|row| wildcard(&row[0])) {
            return matrix(
                rows.into_iter().map(|r| r[1..].to_vec()).collect(),
                &types[1..],
                c,
                budget,
            );
        }
        let constructors: Vec<(Tag, Vec<Ty>)> = match t {
            Ty::TyBool => vec![(Tag::Bool(false), vec![]), (Tag::Bool(true), vec![])],
            Ty::TyTuple(ts) => vec![(Tag::Tuple, vec(*ts.clone()))],
            Ty::TyAdt(_, args) if c.ty_name(t).is_some() => {
                let d = &c.index.data[&c.ty_name(t).unwrap()];
                let sub = d.params.iter().copied().zip(vec(*args.clone())).collect();
                let dc = Context {
                    module: &d.module,
                    ..*c
                };
                d.fields
                    .iter()
                    .map(|(name, fs)| {
                        let order = match fs {
                            Fields::FNamed(xs) => {
                                vec(xs.clone()).into_iter().map(|(_, (n, _))| n).collect()
                            }
                            _ => vec![],
                        };
                        (
                            Tag::Variant(*name, order),
                            field_types(fs)
                                .iter()
                                .map(|t| subst(&dc.canonical(t), &sub))
                                .collect(),
                        )
                    })
                    .collect()
            }
            _ => vec![],
        };
        if constructors.is_empty() {
            return matrix(
                rows.into_iter()
                    .filter(|r| wildcard(&r[0]))
                    .map(|r| r[1..].to_vec())
                    .collect(),
                &types[1..],
                c,
                budget,
            );
        }
        constructors.into_iter().all(|(tag, mut children)| {
            let arity = children.len();
            children.extend_from_slice(&types[1..]);
            let mut next = Vec::new();
            for row in &rows {
                for mut specialized in specialize(&row[0], &tag, arity, c) {
                    if specialized.len() == arity {
                        specialized.extend_from_slice(&row[1..]);
                        next.push(specialized);
                    }
                }
            }
            matrix(next, &children, c, budget)
        })
    }
    matrix(
        patterns.iter().cloned().map(|p| vec![p]).collect(),
        std::slice::from_ref(ty),
        c,
        &mut 4096,
    )
}
fn fuse(outer: &Pat, body: &Expr) -> Option<Vec<Arm>> {
    let Ekind::EMatch(scrutinee, arms) = kind(body) else {
        return None;
    };
    let binding_id = local(scrutinee)?;
    // Replacing a plain binding is valid only if the original constraints
    // survive. In particular, PAt also binds a name but is not a PVar.
    let mut plain = 0;
    let mut ambiguous = false;
    let mut names = BTreeSet::new();
    pat_each(&mut outer.clone(), &mut |p| {
        if matches!(p, Pat::PAt(..) | Pat::PRef(..) | Pat::POr(..)) {
            ambiguous = true;
        }
        if let Some((name, id)) = bound_name(p) {
            if id == binding_id && matches!(p, Pat::PVar(Mut::Shared, _)) {
                plain += 1;
            } else {
                names.insert(name);
            }
        }
    });
    if ambiguous || plain != 1 {
        return None;
    }
    let mut merged = vec(*arms.clone());
    for Arm::Arm(inner, guard, body) in &mut merged {
        let mut collision = false;
        pat_each(inner, &mut |p| {
            collision |= bound_name(p).is_some_and(|(name, _)| names.contains(&name));
        });
        if collision
            || uses(body).contains(&binding_id)
            || matches!(guard.as_ref(),Opt::Some(g) if uses(g).contains(&binding_id))
        {
            return None;
        }
        let mut pattern = outer.clone();
        pat_each(&mut pattern, &mut |p| {
            if binding(p).is_some_and(|(_, i)| i == binding_id) {
                *p = inner.clone();
            }
        });
        *inner = pattern;
    }
    Some(merged)
}
struct Match<'a, 'b> {
    c: &'a Context<'b>,
    facts: BodyFacts,
}
impl Visit for Match<'_, '_> {
    fn function(&mut self, _: &mut FnDecl) {}
    fn expr(&mut self, e: &mut Expr) {
        expressions(self, e);
        let Ekind::EMatch(x, arms) = node(e) else {
            return;
        };
        let Some(ty) = infer(x, &self.facts.types, self.c) else {
            return;
        };
        let mut xs = take(arms);
        if let Some(Arm::Arm(Pat::PWild, g, y)) = xs.last() {
            if unguarded(g)
                && matches!(kind(y),Ekind::EPanic(Opt::Some(MacroStringLiteral::MacroStringLiteral(_, bytes))) if vec(bytes.clone())==b"non-exhaustive match")
            {
                let ps: Vec<_> = xs[..xs.len() - 1]
                    .iter()
                    .filter(|Arm::Arm(_, g, _)| unguarded(g))
                    .map(|Arm::Arm(p, _, _)| p.clone())
                    .collect();
                if covers(&ps, &ty, self.c) {
                    xs.pop();
                }
            }
        }
        if let [Arm::Arm(p, g, y)] = xs.as_slice() {
            if unguarded(g) && covers(std::slice::from_ref(p), &ty, self.c) {
                if let Some(merged) = fuse(p, y) {
                    **arms = list(merged);
                    return;
                }
                let stmt = Stmt::SLet(p.clone(), Opt::None, Box::new(Opt::Some(*x.clone())));
                *e = tree(Ekind::EBlock(Box::new(Blk::Body(
                    Box::new(list(vec![stmt])),
                    Box::new(Opt::Some(*y.clone())),
                ))));
                return;
            }
        }
        **arms = list(xs);
    }
}
pub fn matches(mods: &mut Modules, s: &Symbols, index: &Index) {
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            symbols: s,
            index,
        };
        functions(items, |f| {
            if c.shadowed_type(f) || format_captures(f) {
                return;
            }
            let facts = BodyFacts::new(f, &c);
            let FnDecl::FnDecl(_, _, _, b) = f;
            Match { c: &c, facts }.block(b);
        });
    });
}
