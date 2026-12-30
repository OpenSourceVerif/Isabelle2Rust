use crate::pipeline::Options;
use crate::{analysis::*, frontend::*, transform::*};
mod literals;
mod matches;
pub use matches::matches;
use rustlight::ast::Lt;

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
    result_name: u64,
    scoped: bool,
}
impl LocalCleanup<'_, '_> {
    fn primitive(&self, e: &Expr) -> bool {
        self.context.index.hol_values
            || matches!(kind(e), Ekind::ELit(_))
            || local(e)
                .and_then(|id| self.types.get(&id))
                .is_some_and(|t| matches!(t, Ty::TyBool | Ty::TyInt(_)))
    }
}
impl Visit for LocalCleanup<'_, '_> {
    fn expr(&mut self, e: &mut Expr) {
        expressions(self, e);
        if !self.options.disable_closure
            && !self.options.disable_borrow
            && !self.options.preserve_api
        {
            immediate_capture(e, self.context, &self.types);
        }
        use Ekind::*;
        match kind(e) {
            EIf(x, b, n) => {
                if self.context.index.hol_values {
                    if let EBlock(block) = kind(x) {
                        let Blk::Body(stmts, tail) = block.as_ref();
                        if let Opt::Some(cond) = tail.as_ref() {
                            let mut names = BTreeSet::new();
                            let mut simple = true;
                            for stmt in vec(*stmts.clone()) {
                                if let Stmt::SLet(mut pat, ..) = stmt {
                                    pat_each(&mut pat, &mut |p| {
                                        if let Some((n, _)) = bound_name(p) {
                                            names.insert(n);
                                        }
                                    });
                                } else {
                                    simple = false;
                                }
                            }
                            let branches = tree(EIf(Box::new(cond.clone()), b.clone(), n.clone()));
                            let arms = tree(EIf(
                                Box::new(tree(ELit(Lit::LBool(true)))),
                                b.clone(),
                                n.clone(),
                            ));
                            inspect(&arms, |expr| match kind(expr) {
                                EVar(Ident::Local(n, _) | Ident::Raw(n)) if names.contains(n) => {
                                    simple = false
                                }
                                _ if path(expr).is_some_and(|p| {
                                    p.first().is_some_and(|i| names.contains(i))
                                }) =>
                                {
                                    simple = false
                                }
                                _ => (),
                            });
                            if simple {
                                *e = tree(EBlock(Box::new(Blk::Body(
                                    stmts.clone(),
                                    Box::new(Opt::Some(branches)),
                                ))));
                                return;
                            }
                        }
                    }
                }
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
        if !self.options.disable_binding_cleanup && self.context.index.hol_values {
            // The single-arm match cleanup can leave an identity rebinding.
            // Restrict it to the start of the block, where the source is visible.
            if let Some(Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(n, id)), Opt::None, x)) =
                ss.first()
            {
                if let Opt::Some(x) = x.as_ref() {
                    if let Ekind::EVar(Ident::Local(name, owner)) = kind(x) {
                        if n == name {
                            let map = BTreeMap::from([(*id, (*name, *owner))]);
                            ss.remove(0);
                            **stmts = list(ss);
                            Rename(&map).block(b);
                            return;
                        }
                    }
                }
            }
        }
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
            if !self.options.disable_borrow && !self.options.preserve_api {
                if let Some((stmt, result)) =
                    scoped_calls(&ss, tail, self.context, &self.types, self.result_name)
                {
                    *ss.last_mut().unwrap() = stmt;
                    **tail = Opt::Some(result);
                    self.scoped = true;
                } else {
                    borrow_capture(&mut ss, tail, self.context, &self.types);
                }
            }
            fold_capture(&mut ss, tail, self.context);
        }
        **stmts = list(ss);
    }
}
/// A local Rc keeps its captures alive until drop. Evaluate a contiguous
/// prefix of scalar calls inside its scope, leaving the rest of the tuple
/// (including transfers of the owners) outside. Never move a call across
/// a branch, another operand, or an observable computation.
fn scoped_calls(
    ss: &[Stmt],
    tail: &Opt<Expr>,
    c: &Context,
    types: &Types,
    name: u64,
) -> Option<(Stmt, Expr)> {
    use Ekind::*;
    let Opt::Some(tail) = tail else { return None };
    let mut binding = ss.last()?.clone();
    let Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, id)), Opt::None, init) = &mut binding
    else {
        return None;
    };
    let Opt::Some(f) = init.as_mut() else {
        return None;
    };
    let expr = match node(f) {
        ECast(x, t) if matches!(c.canonical(t),Ty::TyRc(inner) if matches!(inner.as_ref(),Ty::TyDynFn(_,ret) if matches!(ret.as_ref(),Ty::TyBool|Ty::TyInt(_)|Ty::TyUnit))) => {
            x
        }
        _ => return None,
    };
    let EBlock(block) = node(expr) else {
        return None;
    };
    let Blk::Body(captures, end) = block.as_mut();
    let Opt::Some(rc) = end.as_mut() else {
        return None;
    };
    let ERcNew(path, closure) = node(rc) else {
        return None;
    };
    if !allocation_is_builtin(path, c) {
        return None;
    }
    let EClosure(true, params, _, body) = node(closure) else {
        return None;
    };
    let mut allowed = BTreeSet::new();
    for (p, _) in vec(params.clone()) {
        allowed.extend(ids(&p));
    }
    let mut aliases = take(captures);
    if aliases.is_empty() {
        return None;
    }
    for stmt in &mut aliases {
        let Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, alias)), Opt::None, init) = stmt
        else {
            return None;
        };
        let Opt::Some(v) = init.as_mut() else {
            return None;
        };
        let owner = local(clone_of(v)?)?;
        let ty = types.get(&owner)?;
        if matches!(ty, Ty::TyRef(..)) || !c.transparent_clone(ty, &BTreeSet::new()) {
            return None;
        }
        share_capture(alias, v, body);
        if !matches!(kind(v), EBorrow(Mut::Shared, _)) {
            return None;
        }
        allowed.insert(*alias);
    }
    if !uses(body).is_subset(&allowed) {
        return None;
    }
    **captures = list(aliases);
    fn prefix(
        e: &mut Expr,
        id: u64,
        name: u64,
        calls: &mut Vec<Expr>,
        done: &mut bool,
    ) -> Option<()> {
        if !uses(e).contains(&id) {
            *done = true;
            return Some(());
        }
        if *done {
            return None;
        }
        if let ETuple(xs) = node(e) {
            let mut parts = take(xs);
            for x in &mut parts {
                prefix(x, id, name, calls, done)?;
            }
            **xs = list(parts);
        } else {
            let ECall(f, _, args) = kind(e) else {
                return None;
            };
            if local(f) != Some(id)
                && !matches!(kind(f), EUnOp(Uop::OpDeref,x) if local(x)==Some(id))
            {
                return None;
            }
            if !vec(*args.clone())
                .iter()
                .all(|a| matches!(kind(a), ELit(_)))
            {
                return None;
            }
            let idx = calls.len() as u64;
            calls.push(e.clone());
            *e = tree(EField(
                Box::new(tree(EVar(Ident::Raw(name)))),
                Member::TupleIdx(idx),
            ));
        }
        Some(())
    }
    let mut result = tail.clone();
    let mut calls = Vec::new();
    prefix(&mut result, *id, name, &mut calls, &mut false)?;
    if calls.is_empty() {
        return None;
    }
    let values = tree(ETuple(Box::new(list(calls))));
    let init = tree(EBlock(Box::new(Blk::Body(
        Box::new(list(vec![binding])),
        Box::new(Opt::Some(values)),
    ))));
    Some((
        Stmt::SLet(
            Pat::PVar(Mut::Shared, Ident::Raw(name)),
            Opt::None,
            Box::new(Opt::Some(init)),
        ),
        result,
    ))
}

/// R-Closure for a local callable. Capture a shared reference instead of
/// cloning the value into a move closure. End the loan before the first
/// subsequent use of the owner. An escaping callable retains its owned copy.
fn borrow_capture(ss: &mut [Stmt], tail: &Opt<Expr>, c: &Context, types: &Types) {
    let [prefix @ .., Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, func)), Opt::None, closure)] =
        ss
    else {
        return;
    };
    for stmt in prefix.iter_mut().rev() {
        let Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, alias)), Opt::None, init) = stmt
        else {
            break;
        };
        if !matches!(init.as_ref(),Opt::Some(x) if clone_of(x).and_then(local).is_some()) {
            break;
        }
        let (Opt::Some(value), Opt::Some(f), Opt::Some(tail)) =
            (init.as_mut(), closure.as_mut(), tail)
        else {
            return;
        };
        let Some(source) = clone_of(value) else {
            return;
        };
        let Some(owner) = local(source) else { return };
        if !types.get(&owner).is_some_and(|t| {
            !matches!(t, Ty::TyRef(..)) && c.transparent_clone(t, &BTreeSet::new())
        }) {
            return;
        }
        let Ekind::EClosure(true, _, _, body) = node(f) else {
            return;
        };
        if uses(body).contains(&owner) {
            return;
        }
        let parts = match kind(tail) {
            Ekind::ETuple(xs) => vec(*xs.clone()),
            _ => vec![tail.clone()],
        };
        let mut owner_seen = false;
        let mut calls = 0;
        let mut mentions = 0;
        for part in parts {
            let ids = uses(&part);
            if ids.contains(alias) {
                return;
            }
            owner_seen |= ids.contains(&owner);
            if !ids.contains(func) {
                continue;
            }
            if owner_seen {
                return;
            }
            let mut deferred = false;
            inspect(&part, |e| {
                if local(e) == Some(*func) {
                    mentions += 1;
                }
                match kind(e) {
                    Ekind::ECall(fun, ..) if local(fun) == Some(*func) => calls += 1,
                    Ekind::EClosure(..) | Ekind::EWhile(..) | Ekind::ELoop(..) => deferred = true,
                    _ => (),
                }
            });
            if deferred {
                return;
            }
        }
        if calls == 0 || calls != mentions {
            return;
        }
        share_capture(alias, value, body);
    }
}

fn immediate_capture(e: &mut Expr, c: &Context, types: &Types) {
    use Ekind::*;
    let ECall(f, _, args) = node(e) else { return };
    let EUnOp(Uop::OpDeref, x) = node(f) else {
        return;
    };
    let EBlock(b) = node(x) else { return };
    let Blk::Body(ss, tail) = b.as_mut();
    let Opt::Some(e) = tail.as_mut() else { return };
    let ERcNew(p, cl) = node(e) else { return };
    if !allocation_is_builtin(p, c) {
        return;
    }
    let EClosure(true, _, _, body) = node(cl) else {
        return;
    };
    let mut stmts = take(ss);
    if let [Stmt::SLet(Pat::PVar(Mut::Shared, Ident::Local(_, alias)), Opt::None, init)] =
        stmts.as_mut_slice()
    {
        if let Opt::Some(value) = init.as_mut() {
            if let Some(owner) = clone_of(value).and_then(local) {
                if types.get(&owner).is_some_and(|t| {
                    !matches!(t, Ty::TyRef(..)) && c.transparent_clone(t, &BTreeSet::new())
                }) && !uses(body).contains(&owner)
                    && vec(*args.clone()).iter().all(|x| !uses(x).contains(&owner))
                {
                    share_capture(alias, value, body);
                }
            }
        }
    }
    **ss = list(stmts);
}

fn share_capture(alias: &u64, value: &mut Expr, body: &mut Box<Expr>) {
    let Some(source) = clone_of(value) else {
        return;
    };
    // Only direct shared arguments qualify. Keep all other captures intact.
    struct Reborrow(u64, usize);
    impl Visit for Reborrow {
        fn expr(&mut self, e: &mut Expr) {
            if let Ekind::ECall(_, _, args) = node(e) {
                each(args, |a| {
                    if let Ekind::EBorrow(Mut::Shared, x) = kind(a) {
                        if local(x) == Some(self.0) {
                            *a = *x.clone();
                            self.1 += 1;
                        }
                    }
                });
            }
            if !matches!(kind(e), Ekind::EClosure(..)) {
                expressions(self, e);
            }
        }
    }
    let mut total = 0;
    inspect(body, |e| total += usize::from(local(e) == Some(*alias)));
    let mut candidate = body.clone();
    let mut pass = Reborrow(*alias, 0);
    pass.expr(&mut candidate);
    if total > 0 && total == pass.1 {
        *value = borrowed(source.clone());
        *body = candidate;
    }
}
fn fold_capture(ss: &mut Vec<Stmt>, tail: &mut Opt<Expr>, context: &Context<'_>) {
    let Opt::Some(tail) = tail else { return };
    type Captures<'a> = (&'a mut List<(Pat, Opt<Ty>)>, &'a mut Expr);
    fn captures<'a>(e: &'a mut Expr, context: &Context<'_>) -> Option<Captures<'a>> {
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
                if bound_name(p).is_some_and(|(s, _)| s == *name) {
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
        impl Visit for Fold<'_> {
            fn pattern(&mut self, p: &mut Pat) {
                pat_each(p, &mut |p| {
                    if bound_name(p).is_some_and(|(s, _)| s == self.name) {
                        self.shadow = true;
                    }
                });
            }
            fn expr(&mut self, e: &mut Expr) {
                if local(e) == Some(self.alias) {
                    *e = self.source.clone();
                    self.changed = true;
                } else {
                    expressions(self, e);
                }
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
fn neutral(t: &Ty) -> bool {
    match t {
        Ty::TyRef(Opt::None, Mut::Shared, x) => neutral(x),
        Ty::TyTuple(ts) => vec(*ts.clone()).iter().all(neutral),
        Ty::TyAdt(_, ts) => ts.as_ref().clone().pop().is_none(),
        Ty::TyUnit | Ty::TyBool | Ty::TyInt(_) | Ty::TyVar(_) | Ty::TyBigInt => true,
        _ => false,
    }
}
// Solve Clone requirements on a closed graph of leaves and direct forwarders.
// Every member must have only simple type parameters and neutral operations.
// A single unknown call excludes its whole backwards dependency cone.
fn clone_requirements(
    mods: &mut Modules,
    s: &Symbols,
    index: &Index,
) -> BTreeMap<String, BTreeSet<u64>> {
    fn require_type(t: &Ty, params: &BTreeSet<u64>, out: &mut BTreeSet<u64>) {
        if let Some(id) = generic_id(t).filter(|id| params.contains(id)) {
            out.insert(id);
        }
        if matches!(t, Ty::TyInfer | Ty::TySelf) {
            out.extend(params);
        }
        type_children(&mut t.clone(), |x| require_type(x, params, out));
    }
    let mut edges = BTreeMap::new();
    let mut needs = BTreeMap::new();
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            index,
            symbols: s,
        };
        for it in vec(items.clone()) {
            let Item::IFn(f) = it else { continue };
            let FnDecl::FnDecl(_, _, FnSig::FnSig(n, gs, args, ret, ws), body) = &f;
            if c.shadowed_type(&f) || format_captures(&f) {
                continue;
            }
            let allowed = |bs: &List<Bound>| {
                vec(bs.clone()).iter().all(|b| match b {
                    Bound::BLifetime(Lt::LtStatic) => true,
                    Bound::BTrait(p, a) => {
                        a.clone().pop().is_none()
                            && index.standard_trait(m, &vec(p.clone()), s, "Clone")
                    }
                    _ => false,
                })
            };
            let mut params = BTreeSet::new();
            if !vec(gs.clone()).iter().all(|g|matches!(g,Gparam::GPType(n,b) if params.insert(*n) && allowed(b))) ||
                !vec(ws.clone()).iter().all(|w|matches!(w,Wpred::WType(t,b) if generic_id(t).is_some_and(|n|params.contains(&n)) && allowed(b))) {
                continue;
            }
            if !vec(args.clone()).iter().all(|(_, t)| neutral(t))
                || matches!(ret,Opt::Some(t) if !neutral(t))
            {
                continue;
            }
            let mut safe = true;
            let mut calls = Vec::new();
            let mut required = BTreeSet::new();
            let facts = std::cell::OnceCell::new();
            let types = || &facts.get_or_init(|| BodyFacts::new(&f, &c)).types;
            inspect(&tree(Ekind::EBlock(body.clone())), |e| match kind(e) {
                Ekind::EVar(_)
                | Ekind::ELit(_)
                | Ekind::EBlock(_)
                | Ekind::ETuple(_)
                | Ekind::EIf(..)
                | Ekind::EMatch(..)
                | Ekind::EField(..) => (),
                Ekind::EMethod(..) if clone_of(e).is_some() => {
                    if let Some(t) = infer(clone_of(e).unwrap(), types(), &c) {
                        require_type(&t, &params, &mut required);
                    } else {
                        required.extend(&params);
                    }
                }
                Ekind::ECall(fun, ts, xs) => {
                    if let Some(k) = index.function(m, fun, s) {
                        let sub = c.infer_arguments(fun, ts, xs, types()).unwrap_or_default();
                        calls.push((k, sub));
                    } else {
                        safe = false;
                    }
                }
                _ => safe = false,
            });
            if safe {
                let key = qname(m, s.name(*n));
                edges.insert(key.clone(), (params, calls));
                needs.insert(key, required);
            }
        }
    });
    // Missing targets remove a candidate. Remaining requirements only grow.
    // Substitute actual argument types, including swaps on recursive edges.
    loop {
        let prev = needs.clone();
        needs.retain(|k, out| {
            let (params, calls) = &edges[k];
            for (to, sub) in calls {
                let Some(required) = prev.get(to) else {
                    return false;
                };
                for id in required {
                    if let Some(t) = sub.get(id) {
                        require_type(t, params, out);
                    } else {
                        out.extend(params);
                    }
                }
            }
            true
        });
        if needs == prev {
            return needs;
        }
    }
}
fn bounds(f: &mut FnDecl, c: &Context, requirements: Option<&BTreeSet<u64>>) {
    let FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, args, ret, ws), body) = f;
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
        Ekind::ECall(..) | Ekind::EPath(..) if requirements.is_some() => (),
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
    let filter = |id: u64, bs: &mut List<Bound>| {
        let needs_clone = requirements.map_or(needs_clone, |set| set.contains(&id));
        *bs = list(
            take(bs)
                .into_iter()
                .filter(|b| match b {
                    Bound::BLifetime(Lt::LtStatic) => false,
                    Bound::BTrait(p, _)
                        if !needs_clone
                            && c.index.standard_trait(
                                c.module,
                                &vec(p.clone()),
                                c.symbols,
                                "Clone",
                            ) =>
                    {
                        false
                    }
                    _ => true,
                })
                .collect(),
        );
    };
    each(gs, |g| {
        if let Gparam::GPType(id, bs) = g {
            filter(*id, bs);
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
                    if let Some(id) = generic_id(t).filter(|n| params.contains(n)) {
                        filter(id, bs);
                        bs.clone().pop()?;
                    }
                }
                Some(w)
            })
            .collect(),
    );
}
// Keep simple HOL parameter bounds on their declarations. Leave a mixed
// where clause intact (e.g. a predicate on an associated type).
fn inline_bounds(f: &mut FnDecl) {
    let FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, _, _, ws), _) = f;
    if ws.clone().pop().is_none() {
        return;
    }
    let mut pending = BTreeMap::<u64, Vec<Bound>>::new();
    for pred in vec(ws.clone()) {
        let Wpred::WType(t, bs) = pred else { return };
        let Some(id) = generic_id(&t) else { return };
        pending.entry(id).or_default().extend(vec(bs));
    }
    let mut params = vec(gs.clone());
    for param in &mut params {
        if let Gparam::GPType(id, bs) = param {
            if let Some(extra) = pending.remove(id) {
                let mut merged = take(bs);
                merged.extend(extra);
                *bs = list(merged);
            }
        }
    }
    if pending.is_empty() {
        *gs = list(params);
        *ws = List::nil();
    }
}

pub fn finish(mods: &mut Modules, s: &mut Symbols, index: &Index, options: Options) {
    if !options.disable_match_cleanup {
        matches(mods, s, index);
    }
    let result_name = index.fresh(s, "i2r_calls".into());
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            symbols: s,
            index,
        };
        let clean = |f: &mut FnDecl| {
            if c.shadowed_type(f) || format_captures(f) {
                return;
            }
            let mut clean = LocalCleanup {
                result_name,
                scoped: false,
                context: &c,
                options,
                types: BodyFacts::new(f, &c).types,
            };
            clean.function(f);
            if clean.scoped {
                Resolver::new(m, s, index).function(f);
            }
        };
        each(items, |item| match item {
            Item::IFn(f) => clean(f),
            Item::IImpl(_, _, _, _, _, fs) => impl_methods(fs, clean),
            _ => (),
        });
    });
    if !options.preserve_api {
        let needs = if options.hol_values {
            clone_requirements(mods, s, index)
        } else {
            BTreeMap::new()
        };
        scopes(mods, s, |m, items| {
            let c = Context {
                module: m,
                index,
                symbols: s,
            };
            each(items, |it| {
                if let Item::IFn(f) = it {
                    if !c.shadowed_type(f) && !format_captures(f) {
                        let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
                        let required = needs.get(&qname(m, s.name(*n)));
                        bounds(f, &c, required);
                        if options.hol_values {
                            inline_bounds(f);
                        }
                    }
                }
            });
        });
        super::aliases::apply(mods, s, index);
        if options.hol_values && !options.disable_literal_packing {
            literals::apply(mods, s, index);
        }
    }
}
