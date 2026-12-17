use crate::pipeline::Options;
use crate::{analysis::*, frontend::*, transform::*};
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
    fn captures<'a>(
        e: &'a mut Expr,
        context: &Context<'_>,
    ) -> Option<(&'a mut List<(Pat, Opt<Ty>)>, &'a mut Expr)> {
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
            if c.shadowed_type(f) || format_captures(f) {
                return;
            }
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
                if !options.preserve_api && !c.shadowed_type(f) && !format_captures(f) {
                    bounds(f, s);
                }
            }
            Item::IImpl(_, _, _, _, _, fs) => each(fs, clean),
            _ => (),
        });
    });
    if !options.preserve_api {
        super::aliases::apply(mods, s);
    }
}
