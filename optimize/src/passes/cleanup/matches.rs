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
        Variant(String, u64, Vec<u64>),
    }
    // A constant may have the same terminal spelling as a constructor.
    // Restrict the closed-world proof to resolved constructor paths.
    fn variant(path: &AstPath, owner: &str, n: u64, c: &Context) -> bool {
        let ids = written(path);
        let Some((id, prefix)) = ids.split_last() else {
            return false;
        };
        *id == n
            && (!c.index.hol_values
                || c.index.datatype(c.module, prefix, c.symbols).as_deref() == Some(owner))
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
            (Pat::PCtor(path, xs), Tag::Variant(owner, n, _)) if variant(path, owner, *n, c) => {
                vec![match xs.as_ref() {
                    Opt::Some(ps) => vec(ps.clone()),
                    Opt::None => Vec::new(),
                }]
            }
            (Pat::PAssocUnit(p, args, id), Tag::Variant(owner, n, _))
                if !c.index.preserve_api
                    && arity == 0
                    && id == n
                    && c.index.datatype(c.module, &written(p), c.symbols).as_ref()
                        == Some(owner)
                    && vec(args.clone()).len() == c.index.data[owner].params.len() =>
            {
                vec![vec![]]
            }
            (Pat::PRawIdent(s), Tag::Variant(_, n, _))
                if !c.index.hol_values
                    && n == s
                    && arity == 0
                    && c.index
                        .resolve(c.module, &[*s], c.symbols, |k| {
                            c.index.constants.contains(k)
                        })
                        .is_none() =>
            {
                vec![vec![]]
            }
            (Pat::PStruct(path, fs, _), Tag::Variant(owner, n, order))
                if variant(path, owner, *n, c) =>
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
                            Tag::Variant(c.ty_name(t).unwrap(), *name, order),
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
/// A call may have an unknown result type even when the match itself gives
/// enough information. Use only the outer shape here. Do not guess type
/// arguments or export these facts to Copy or Borrow.
fn covers_from_patterns(ps: &[Pat], c: &Context) -> bool {
    if ps
        .iter()
        .any(|p| matches!(p, Pat::PTuple(xs) if vec(*xs.clone()).iter().all(wildcard)))
    {
        return true;
    }
    // Count a variant only if the path resolves to the same local enum
    // and every field is unconstrained. In particular, Some(true) is not
    // enough to cover Some. Unresolved imports cannot supply evidence.
    let mut owner = None;
    let mut seen = BTreeSet::new();
    for p in ps {
        let (path, fields) = match p {
            Pat::PCtor(path, fields) => (
                written(path),
                match fields.as_ref() {
                    Opt::Some(xs) => vec(xs.clone()),
                    Opt::None => vec![],
                },
            ),
            Pat::PAssocUnit(path, _, name) => {
                let mut ids = written(path);
                ids.push(*name);
                (ids, vec![])
            }
            _ => return false,
        };
        let Some((name, prefix)) = path.split_last() else {
            return false;
        };
        let Some(key) = c.index.datatype(c.module, prefix, c.symbols) else {
            return false;
        };
        if owner.as_ref().is_some_and(|prev| prev != &key) {
            return false;
        }
        let data = &c.index.data[&key];
        let Some((_, shape)) = data.fields.iter().find(|(id, _)| id == name) else {
            return false;
        };
        if fields.len() != field_types(shape).len() || !fields.iter().all(wildcard) {
            return false;
        }
        seen.insert(*name);
        owner = Some(key);
    }
    owner.is_some_and(|k| c.index.data[&k].fields.len() == seen.len())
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
        self.rewrite(e, None);
    }
    fn block(&mut self, b: &mut Blk) {
        self.body(b, None);
    }
}
impl Match<'_, '_> {
    fn body(&mut self, b: &mut Blk, result: Option<&mut Opt<Ty>>) {
        let Blk::Body(ss, tail) = b;
        each(ss, |stmt| match stmt {
            Stmt::SLet(_, ty, init) => {
                if let Opt::Some(x) = init.as_mut() {
                    self.rewrite(x, Some(ty));
                }
            }
            Stmt::SReturn(r) => {
                if let Opt::Some(x) = r.as_mut() {
                    self.expr(x);
                }
            }
            Stmt::SExpr(x, _) => self.expr(x),
            _ => (),
        });
        if let Opt::Some(x) = tail.as_mut() {
            self.rewrite(x, result);
        }
    }
    // Exhaustiveness alone says nothing about type inference. In particular
    // an empty variant can acquire all its type arguments from a dead arm.
    fn needs_context(&self, e: &Expr) -> bool {
        use Ekind::*;
        match kind(e) {
            // An unqualified empty variant (including the prelude's None)
            // may have no declaration in the package.
            EVar(Ident::Raw(_) | Ident::Global(..)) => true,
            EPath(_,ts) | ECtor(_,ts,_) if ts.clone().pop().is_none() =>
                infer(e,&self.facts.types,self.c).is_none(),
            ETuple(xs) | EArray(xs) => xs.clone().pop().is_none() || vec(*xs.clone()).iter().any(|x|self.needs_context(x)),
            EBlock(b) => matches!(b.as_ref(),Blk::Body(_,r) if matches!(r.as_ref(),Opt::Some(e) if self.needs_context(e))),
            EClosure(..) | EBorrow(..) => true,
            EIf(_,yes,no)=>matches!(yes.as_ref(),Blk::Body(_,r) if matches!(r.as_ref(),Opt::Some(e) if self.needs_context(e)))
                ||matches!(no.as_ref(),Opt::Some(x) if self.needs_context(x)),
            ECall(_,_,xs) if xs.clone().pop().is_none() =>infer(e,&self.facts.types,self.c).is_none(),
            ECall(f,_,_) => self.c.index.function(self.c.module,f,self.c.symbols)
                .is_some_and(|k| matches!(&self.c.index.funcs[&k], FnSig::FnSig(_,gs,..) if gs.clone().pop().is_some()))
                && infer(e,&self.facts.types,self.c).is_none(),
            _ => false
        }
    }
    fn retain_type(&self, kept: &[Arm], removed: &[Arm], annotation: Option<&mut Opt<Ty>>) -> bool {
        if removed
            .iter()
            .all(|Arm::Arm(_, _, e)| matches!(kind(e), Ekind::EPanic(..)))
            || !kept.iter().any(|Arm::Arm(_, _, e)| self.needs_context(e))
        {
            return true;
        }
        let Some(ty) = annotation else { return false };
        if let Opt::Some(t) = ty {
            fn complete(t: &Ty) -> bool {
                let mut known = !matches!(t, Ty::TyInfer);
                type_children(&mut t.clone(), |child| known &= complete(child));
                known
            }
            return complete(t);
        }
        // Only synthesize an annotation for a directly named local ADT and
        // fully known scalar payloads. Never invent lifetimes or coercions.
        for Arm::Arm(_, _, body) in removed {
            let Some(value) = infer(body, &self.facts.types, self.c) else {
                continue;
            };
            let Some(k) = self.c.ty_name(&value) else {
                continue;
            };
            let Ty::TyAdt(_, args) = value else { continue };
            if !vec(*args.clone())
                .iter()
                .all(|v| matches!(v, Ty::TyBool | Ty::TyInt(_)))
            {
                continue;
            }
            let Some(prefix) = kept
                .iter()
                .map(|Arm::Arm(_, _, e)| {
                    let Ekind::EPath(path, _) = kind(e) else {
                        return None;
                    };
                    let mut p = written(path);
                    p.pop()?;
                    (self.c.index.datatype(self.c.module, &p, self.c.symbols)? == k).then_some(p)
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if let Some(p) = prefix.first() {
                *ty = Opt::Some(Ty::TyAdt(ast_path(p.clone()), args));
                return true;
            }
        }
        false
    }
    fn rewrite(&mut self, e: &mut Expr, annotation: Option<&mut Opt<Ty>>) {
        expressions(self, e);
        let Ekind::EMatch(x, arms) = node(e) else {
            return;
        };
        let ty = infer(x, &self.facts.types, self.c);
        let mut xs = take(arms);
        // HOL equations sometimes end with an entire second decision
        // tree, or with several ordinary equations after a total prefix.
        // Only unguarded rows contribute to the proof. On a budget failure
        // keep the remaining rows, even if the true prefix is shorter.
        let generated_panic = matches!(xs.last(), Some(Arm::Arm(Pat::PWild,g,y))
            if unguarded(g) && matches!(kind(y), Ekind::EPanic(Opt::Some(
                MacroStringLiteral::MacroStringLiteral(_, bytes)
            )) if vec(bytes.clone()) == b"non-exhaustive match"));
        if xs.len() > 1 && (self.c.index.hol_values || generated_panic) {
            let mut ps: Vec<_> = xs[..xs.len() - 1]
                .iter()
                .filter(|Arm::Arm(_, g, _)| unguarded(g))
                .map(|Arm::Arm(p, _, _)| p.clone())
                .collect();
            let total = |ps: &[Pat]| match &ty {
                Some(t) => covers(ps, t, self.c),
                None => self.c.index.hol_values && covers_from_patterns(ps, self.c),
            };
            if total(&ps) {
                let mut cut = xs.len() - 1;
                if self.c.index.hol_values {
                    while let Some(Arm::Arm(_, g, _)) = xs[..cut].last() {
                        if unguarded(g) {
                            ps.pop();
                            if !total(&ps) {
                                break;
                            }
                        }
                        cut -= 1;
                    }
                }
                if self.retain_type(&xs[..cut], &xs[cut..], annotation) {
                    xs.truncate(cut);
                } else if generated_panic {
                    xs.pop();
                }
            }
        }
        if let [Arm::Arm(p, g, y)] = xs.as_slice() {
            // A well-typed HOL export with just one unguarded arm already
            // supplies exhaustiveness even for opaque trait projections.
            if unguarded(g)
                && !matches!(p, Pat::POr(..))
                && (self.c.index.hol_values
                    || ty
                        .as_ref()
                        .is_some_and(|t| covers(std::slice::from_ref(p), t, self.c)))
            {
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
        if self.c.index.preserve_api {
            **arms = list(xs);
            return;
        }
        **arms = list(
            xs.into_iter()
                .flat_map(|arm| {
                    let Arm::Arm(p, g, y) = &arm;
                    if unguarded(g) {
                        if let Some(merged) = fuse(p, y) {
                            if merged.iter().all(|Arm::Arm(_, g, _)| unguarded(g)) {
                                return merged;
                            }
                        }
                    }
                    vec![arm]
                })
                .collect(),
        );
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
            // The signature supplies the expected type to a direct tail
            // match. It does not constrain an arbitrary nested initializer.
            let FnDecl::FnDecl(_, _, FnSig::FnSig(_, _, _, ret, _), b) = f;
            let expected = matches!(ret, Opt::Some(_)).then_some(ret);
            Match { c: &c, facts }.body(b, expected);
        });
    });
}
