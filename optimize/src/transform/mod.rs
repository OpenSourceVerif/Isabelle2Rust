//! Traversal of the generated nodes. Lists are persistent in the export.
pub use rustlight::{ast::*, Bytes::List, RustLight::Option as Opt};
pub use std::collections::{BTreeMap, BTreeSet};

pub use rustlight::ast::PathRef as AstPath;
pub fn written(AstPath::PathRef(ids, _): &AstPath) -> Vec<u64> {
    vec(ids.clone())
}
pub fn ast_path(ids: Vec<u64>) -> AstPath {
    AstPath::PathRef(list(ids), Opt::None)
}
pub fn vec<T: Clone>(mut xs: List<T>) -> Vec<T> {
    let mut result = Vec::new();
    while let Some(x) = xs.pop() {
        result.push(x);
    }
    result
}
pub fn list<T>(xs: Vec<T>) -> List<T> {
    xs.into_iter()
        .rev()
        .fold(List::nil(), |rest, x| List::cons(x, rest))
}
pub fn take<T: Clone>(xs: &mut List<T>) -> Vec<T> {
    vec(std::mem::replace(xs, List::nil()))
}
pub fn each<T: Clone>(xs: &mut List<T>, mut action: impl FnMut(&mut T)) {
    let mut values = take(xs);
    values.iter_mut().for_each(&mut action);
    *xs = list(values);
}
pub fn tree(k: Ekind) -> Expr {
    Expr::Expr(Box::new(k), Opt::None)
}
pub fn kind(e: &Expr) -> &Ekind {
    let Expr::Expr(k, _) = e;
    k
}
pub fn node(e: &mut Expr) -> &mut Ekind {
    let Expr::Expr(k, _) = e;
    k
}
pub fn local(e: &Expr) -> Option<u64> {
    if let Ekind::EVar(Ident::Local(_, id)) = kind(e) {
        Some(*id)
    } else {
        None
    }
}
pub fn binding(p: &Pat) -> Option<(u64, u64)> {
    if let Pat::PVar(_, Ident::Local(s, id)) = p {
        Some((*s, *id))
    } else {
        None
    }
}
pub fn path(e: &Expr) -> Option<Vec<u64>> {
    match kind(e) {
        Ekind::EVar(Ident::Raw(s)) => Some(vec![*s]),
        Ekind::EPath(p, _) => Some(written(p)),
        Ekind::EVar(Ident::Global(_, p)) => Some(vec(p.clone())),
        _ => None,
    }
}
pub fn clone_of(e: &Expr) -> Option<&Expr> {
    match kind(e) {
        Ekind::EMethod(x, 0, t, a, _)
            if t.clone().pop().is_none() && a.as_ref().clone().pop().is_none() =>
        {
            Some(x)
        }
        _ => None,
    }
}
pub fn cloned(e: Expr) -> Expr {
    tree(Ekind::EMethod(
        Box::new(e),
        0,
        List::nil(),
        Box::new(List::nil()),
        Opt::None,
    ))
}
pub fn borrowed(e: Expr) -> Expr {
    tree(Ekind::EBorrow(Mut::Shared, Box::new(e)))
}
pub trait Visit {
    fn statement_macro(&mut self) {}
    fn expr(&mut self, e: &mut Expr) {
        expressions(self, e);
    }
    fn block(&mut self, b: &mut Blk) {
        statements(self, b);
    }
    fn function(&mut self, f: &mut FnDecl) {
        let FnDecl::FnDecl(_, _, _, b) = f;
        self.block(b);
    }
    // A condition binds its pattern only after the scrutinee is visited.
    fn pattern(&mut self, _: &mut Pat) {}
    fn condition_pattern(&mut self, p: &mut Pat) {
        self.pattern(p)
    }
    fn arm(&mut self, a: &mut Arm) {
        let Arm::Arm(p, guard, body) = a;
        self.pattern(p);
        if let Opt::Some(e) = guard.as_mut() {
            self.expr(e);
        }
        self.expr(body);
    }
}
pub fn statements<V: Visit + ?Sized>(v: &mut V, b: &mut Blk) {
    let Blk::Body(ss, tail) = b;
    each(ss, |s| match s {
        Stmt::SLet(_, _, e) | Stmt::SReturn(e) => {
            if let Opt::Some(x) = e.as_mut() {
                v.expr(x);
            }
            if let Stmt::SLet(p, ..) = s {
                v.pattern(p);
            }
        }
        Stmt::SExpr(e, _) => v.expr(e),
        Stmt::SMacro(_) => v.statement_macro(),
        Stmt::SLocalFn(f) => v.function(f),
        Stmt::SBreak | Stmt::SContinue => (),
    });
    if let Opt::Some(x) = tail.as_mut() {
        v.expr(x);
    }
}
pub fn expressions<V: Visit + ?Sized>(v: &mut V, e: &mut Expr) {
    use Ekind::*;
    match node(e) {
        EVar(_) | EPath(..) | EAssocPath(..) | ELit(_) | EPanic(_) => (),
        ETuple(xs) | EArray(xs) | ECtor(_, _, xs) | ETraitCall(_, _, _, _, xs) => {
            each(xs, |x| v.expr(x))
        }
        EStruct(_, _, fields) => each(fields, |(_, x)| v.expr(x)),
        EIdentity(_, _, x) => v.expr(x),
        EField(x, _) | EUnOp(_, x) | ECast(x, _) | EBorrow(_, x) => v.expr(x),
        EClosure(_, args, _, x) => {
            each(args, |(p, _)| v.pattern(p));
            v.expr(x)
        }
        EBoxNew(_, x) | ERcNew(_, x) => v.expr(x),
        EIndex(a, b) | EBinOp(_, a, b) | EAssign(a, b) => {
            v.expr(a);
            v.expr(b);
        }
        EAssignOp(_, place, rhs) => {
            v.expr(place);
            v.expr(rhs);
        }
        ECall(f, _, xs) | EMethod(f, _, _, xs, _) => {
            v.expr(f);
            each(xs, |x| v.expr(x));
        }
        EBlock(b) | ELoop(b) => v.block(b),
        EWhile(c, b) => {
            v.expr(c);
            v.block(b);
        }
        EIfLet(p, x, b, no) => {
            v.expr(x);
            v.condition_pattern(p);
            v.block(b);
            if let Opt::Some(x) = no.as_mut() {
                v.expr(x);
            }
        }
        EIfLetChain(clauses, b, no) => {
            each(clauses, |(p, x)| {
                v.expr(x);
                if let Opt::Some(p) = p {
                    v.condition_pattern(p);
                }
            });
            v.block(b);
            if let Opt::Some(x) = no.as_mut() {
                v.expr(x);
            }
        }
        EIf(c, b, no) => {
            v.expr(c);
            v.block(b);
            if let Opt::Some(x) = no.as_mut() {
                v.expr(x);
            }
        }
        EMatch(x, arms) => {
            v.expr(x);
            each(arms, |a| v.arm(a));
        }
    }
}
pub fn inspect(e: &Expr, f: impl FnMut(&Expr)) {
    struct Inspect<F>(F);
    impl<F: FnMut(&Expr)> Visit for Inspect<F> {
        fn expr(&mut self, x: &mut Expr) {
            (self.0)(x);
            expressions(self, x);
        }
        fn function(&mut self, _: &mut FnDecl) {}
    }
    Inspect(f).expr(&mut e.clone());
}
pub fn uses(e: &Expr) -> BTreeSet<u64> {
    let mut ids = BTreeSet::new();
    inspect(e, |x| {
        if let Some(i) = local(x) {
            ids.insert(i);
        }
    });
    ids
}
pub fn pat_each(p: &mut Pat, f: &mut impl FnMut(&mut Pat)) {
    f(p);
    match p {
        Pat::PAt(_, _, x) | Pat::PRef(_, x) => pat_each(x, f),
        Pat::PTuple(xs) | Pat::POr(xs) => each(xs, |v| pat_each(v, f)),
        Pat::PCtor(_, args) => {
            if let Opt::Some(xs) = args.as_mut() {
                each(xs, |v| pat_each(v, f));
            }
        }
        Pat::PStruct(_, fs, _) => each(fs, |(_, v)| pat_each(v, f)),
        _ => (),
    }
}
pub fn ids(p: &Pat) -> BTreeSet<u64> {
    let mut result = BTreeSet::new();
    pat_each(&mut p.clone(), &mut |p| {
        if let Pat::PVar(_, Ident::Local(_, i)) | Pat::PAt(_, Ident::Local(_, i), _) = p {
            result.insert(*i);
        }
    });
    result
}
/// Walk the functions of one impl without treating associated types and
/// constants as methods or losing their relative order.
pub(crate) fn impl_methods(items: &mut List<Item>, mut f: impl FnMut(&mut FnDecl)) {
    each(items, |item| {
        if let Item::IFn(decl) = item {
            f(decl);
        }
    });
}

pub(crate) fn top_functions(items: &mut List<Item>, mut f: impl FnMut(&mut FnDecl)) {
    each(items, |item| match item {
        Item::IFn(decl) => f(decl),
        Item::IImpl(_, _, _, _, _, fs) => impl_methods(fs, &mut f),
        _ => (),
    });
}
pub(crate) fn functions(items: &mut List<Item>, mut f: impl FnMut(&mut FnDecl)) {
    struct Nested<'a, F>(&'a mut F);
    impl<F: FnMut(&mut FnDecl)> Visit for Nested<'_, F> {
        fn function(&mut self, decl: &mut FnDecl) {
            (self.0)(decl);
            let FnDecl::FnDecl(_, _, _, body) = decl;
            self.block(body);
        }
    }
    top_functions(items, |decl| Nested(&mut f).function(decl));
}

// A whole-value binding in an @ pattern shadows a spelling just like a simple let.
pub fn bound_name(p: &Pat) -> Option<(u64, u64)> {
    match p {
        Pat::PAt(_, Ident::Local(n, id), _) => Some((*n, *id)),
        _ => binding(p),
    }
}

mod rename;
pub(crate) use rename::Rename;
