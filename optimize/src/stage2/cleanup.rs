use super::{functions, package::*, resolve::*, tree::*, Options};
use rustlight::RL_Ident::Lt;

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
                vec![match xs.as_ref() { Opt::Some(ps) => vec(ps.clone()), Opt::None => Vec::new() }]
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
    if !ids(outer).contains(&binding_id) {
        return None;
    }
    let mut merged = vec(*arms.clone());
    for Arm::Arm(inner, guard, body) in &mut merged {
        if uses(body).contains(&binding_id)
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
            let facts = BodyFacts::new(f, &c);
            let FnDecl::FnDecl(_, _, _, b) = f;
            Match { c: &c, facts }.block(b);
        });
    });
}
fn bool_lit(e: &Expr) -> Option<bool> {
    if let Ekind::ELit(Lit::LBool(v)) = kind(e) {
        Some(*v)
    } else {
        None
    }
}
fn tail_expr(b: &Blk) -> Option<&Expr> {
    let Blk::Body(ss, t) = b;
    if ss.as_ref().clone().pop().is_some() {
        return None;
    }
    if let Opt::Some(e) = t.as_ref() {
        Some(e)
    } else {
        None
    }
}
fn bool_expr(e: &Expr) -> Option<bool> {
    if let Ekind::EBlock(b) = kind(e) {
        bool_lit(tail_expr(b)?)
    } else {
        bool_lit(e)
    }
}
struct LocalCleanup<'a, 'b> {
    context: &'a Context<'b>,
    options: Options,
    types: Types,
}
impl LocalCleanup<'_, '_> {
    fn primitive(&self, e: &Expr) -> bool {
        matches!(kind(e), Ekind::ELit(_))
            || local(e)
                .and_then(|id| self.types.get(&id))
                .is_some_and(|t| matches!(t, Ty::TyBool | Ty::TyInt(_)))
    }
}
impl Visit for LocalCleanup<'_, '_> {
    fn expr(&mut self, e: &mut Expr) {
        expressions(self, e);
        use Ekind::*;
        match kind(e) {
            EIf(x, b, n) => {
                if let (Some(y), Opt::Some(e2)) = (tail_expr(b).and_then(bool_lit), n.as_ref()) {
                    if bool_expr(e2) == Some(!y) {
                        *e = if y {
                            *x.clone()
                        } else {
                            tree(EUnOp(Uop::OpNot, x.clone()))
                        };
                    }
                }
            }
            EBinOp(Bop::OpOr, a, b) if bool_lit(a) == Some(false) => *e = *b.clone(),
            EBinOp(Bop::OpOr, a, b) if bool_lit(b) == Some(false) => *e = *a.clone(),
            EUnOp(Uop::OpNot, x) => match kind(x) {
                EBinOp(Bop::OpEq, a, b) if self.primitive(a) && self.primitive(b) => {
                    *e = tree(EBinOp(Bop::OpNe, a.clone(), b.clone()))
                }
                EBinOp(Bop::OpNe, a, b) if self.primitive(a) && self.primitive(b) => {
                    *e = tree(EBinOp(Bop::OpEq, a.clone(), b.clone()))
                }
                _ => (),
            },
            _ => (),
        }
    }
    fn block(&mut self, b: &mut Blk) {
        statements(self, b);
        let Blk::Body(stmts, tail) = b;
        let mut ss = take(stmts);
        if !self.options.disable_binding_cleanup {
            while let (
                Some(Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, id)), Opt::None, x)),
                Opt::Some(y),
            ) = (ss.last(), tail.as_ref())
            {
                if local(y) != Some(*id) {
                    break;
                }
                if let Opt::Some(e) = x.as_ref() {
                    **tail = Opt::Some(e.clone());
                    ss.pop();
                } else {
                    break;
                }
            }
        }
        if !self.options.disable_closure {
            fold_capture(&mut ss, tail, self.context);
        }
        **stmts = list(ss);
    }
}
fn fold_capture(ss: &mut Vec<Stmt>, tail: &mut Opt<Expr>, context: &Context<'_>) {
    let Opt::Some(tail) = tail else { return };
    fn captures<'a>(e: &'a mut Expr, context: &Context<'_>) -> Option<(&'a mut List<(Pat, Opt<Ty>)>, &'a mut Expr)> {
        match node(e) {
            Ekind::ECast(x, _) => captures(x, context),
            Ekind::ERcNew(path, x) if allocation_is_builtin(path, context) => captures(x, context),
            Ekind::EClosure(true, args, _, body) => Some((args, body)),
            _ => None,
        }
    }
    let Some((args, body)) = captures(tail, context) else {
        return;
    };
    while let Some(Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, alias)), Opt::None, init)) =
        ss.last()
    {
        let Opt::Some(source) = init.as_ref() else {
            break;
        };
        let Ekind::EVar(Ident::Local(name, _)) = kind(source) else {
            break;
        };
        let mut captured = false;
        let mut shadow = false;
        for (mut p, _) in vec(args.clone()) {
            pat_each(&mut p, &mut |p| {
                if binding(p).is_some_and(|(s, _)| s == *name) {
                    shadow = true;
                }
            });
        }
        // Include unused shadowing declarations. They can capture the spelling on print.
        struct Fold<'a> {
            alias: u64,
            name: u64,
            source: &'a Expr,
            changed: bool,
            shadow: bool,
        }
        impl Fold<'_> {
            fn pat(&mut self, p: &mut Pat) {
                pat_each(p, &mut |p| {
                    if binding(p).is_some_and(|(s, _)| s == self.name) {
                        self.shadow = true;
                    }
                });
            }
        }
        impl Visit for Fold<'_> {
            fn condition_pattern(&mut self, p: &mut Pat) { self.pat(p); }
            fn expr(&mut self, e: &mut Expr) {
                if local(e) == Some(self.alias) {
                    *e = self.source.clone();
                    self.changed = true;
                    return;
                }
                if let Ekind::EClosure(_, args, _, _) = node(e) {
                    each(args, |(p, _)| self.pat(p));
                }
                expressions(self, e);
            }
            fn block(&mut self, b: &mut Blk) {
                let Blk::Body(ss, _) = b;
                each(ss, |s| {
                    if let Stmt::SLet(p, ..) = s {
                        self.pat(p);
                    }
                });
                statements(self, b);
            }
            fn arm(&mut self, a: &mut Arm) {
                let Arm::Arm(p, g, b) = a;
                self.pat(p);
                if let Opt::Some(e) = g.as_mut() {
                    self.expr(e);
                }
                self.expr(b);
            }
        }
        if !shadow {
            let mut rewritten = body.clone();
            let mut fold = Fold {
                alias: *alias,
                name: *name,
                source,
                changed: false,
                shadow: false,
            };
            fold.expr(&mut rewritten);
            captured = fold.changed && !fold.shadow;
            if captured {
                *body = rewritten;
            }
        }
        if !captured {
            break;
        }
        ss.pop();
    }
}
fn bounds(f: &mut FnDecl, s: &Symbols) {
    let FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, args, ret, ws), body) = f;
    fn neutral(t: &Ty) -> bool {
        match t {
            Ty::TyTuple(ts) => vec(*ts.clone()).iter().all(neutral),
            Ty::TyAdt(_, ts) => ts.as_ref().clone().pop().is_none(),
            Ty::TyUnit | Ty::TyBool | Ty::TyInt(_) | Ty::TyVar(_) | Ty::TyBigInt => true,
            _ => false,
        }
    }
    if !vec(args.clone()).iter().all(|(_, t)| neutral(t))
        || matches!(ret,Opt::Some(t) if !neutral(t))
    {
        return;
    }
    let mut safe = true;
    let mut needs_clone = false;
    inspect(&tree(Ekind::EBlock(body.clone())), |e| match kind(e) {
        Ekind::EVar(_)
        | Ekind::ELit(_)
        | Ekind::ETuple(_)
        | Ekind::EBlock(_)
        | Ekind::EMatch(_, _)
        | Ekind::EIf(..)
        | Ekind::EField(_, _) => (),
        Ekind::EMethod(..) if clone_of(e).is_some() => needs_clone = true,
        _ => safe = false,
    });
    if !safe {
        return;
    }
    let conditional = |bs: List<Bound>| {
        vec(bs)
            .into_iter()
            .any(|b| matches!(b,Bound::BTrait(_,args) if args.clone().pop().is_some()))
    };
    if vec(gs.clone())
        .iter()
        .any(|g| matches!(g,Gparam::GPType(_,bs) if conditional(bs.clone())))
        || vec(ws.clone())
            .iter()
            .any(|w| matches!(w,Wpred::WType(_,bs) if conditional(bs.clone())))
    {
        return;
    }
    let filter = |bs: &mut List<Bound>| {
        *bs = list(
            take(bs)
                .into_iter()
                .filter(|b| match b {
                    Bound::BLifetime(Lt::LtStatic) => false,
                    Bound::BTrait(p, _)
                        if !needs_clone
                            && vec(p.clone()).last().is_some_and(|&n| s.name(n) == "Clone") =>
                    {
                        false
                    }
                    _ => true,
                })
                .collect(),
        );
    };
    each(gs, |g| {
        if let Gparam::GPType(_, bs) = g {
            filter(bs);
        }
    });
    let params: BTreeSet<_> = vec(gs.clone())
        .iter()
        .filter_map(|g| match g {
            Gparam::GPType(n, _) => Some(*n),
            _ => None,
        })
        .collect();
    *ws = list(
        take(ws)
            .into_iter()
            .filter_map(|mut w| {
                if let Wpred::WType(t, bs) = &mut w {
                    if generic_id(t).is_some_and(|n| params.contains(&n)) {
                        filter(bs);
                        if bs.clone().pop().is_none() {
                            return None;
                        }
                    }
                }
                Some(w)
            })
            .collect(),
    );
}
pub fn finish(mods: &mut Modules, s: &mut Symbols, index: &Index, options: Options) {
    if !options.disable_match_cleanup {
        matches(mods, s, index);
    }
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            symbols: s,
            index,
        };
        let clean = |f: &mut FnDecl| {
            LocalCleanup {
                context: &c,
                options,
                types: BodyFacts::new(f, &c).types,
            }
            .function(f)
        };
        each(items, |item| match item {
            Item::IFn(f) => {
                clean(f);
                bounds(f, s);
            }
            Item::IImpl(_, _, _, _, _, fs) => each(fs, clean),
            _ => (),
        });
    });
    super::aliases::apply(mods, s);
}
