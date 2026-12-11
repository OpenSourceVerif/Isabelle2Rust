//! Traversal of the generated nodes. Lists are persistent in the export.
pub use rustlight::{
    Bytes::List,
    RL_Ident::{Attr, Derive, Ident, Mut, Symtab, Vis},
    RL_Ops::{Bop, Lit, Uop},
    RL_Syntax::*,
    RL_Types::Ty,
    RustLight::Option as Opt,
};
pub use std::collections::{BTreeMap, BTreeSet};

#[cfg(rl_path_ref)]
pub use rustlight::RL_Ident::PathRef as AstPath;
#[cfg(not(rl_path_ref))]
pub type AstPath = List<u64>;
pub fn written(p: &AstPath) -> Vec<u64> {
    #[cfg(rl_path_ref)]
    {
        let AstPath::PathRef(written, _) = p;
        vec(written.clone())
    }
    #[cfg(not(rl_path_ref))]
    {
        vec(p.clone())
    }
}
pub fn ast_path(ids: Vec<u64>) -> AstPath {
    #[cfg(rl_path_ref)]
    {
        AstPath::PathRef(list(ids), Opt::None)
    }
    #[cfg(not(rl_path_ref))]
    {
        list(ids)
    }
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
        #[cfg(rl_path_ref)]
        Ekind::EVar(Ident::Global(_, p)) => Some(vec(p.clone())),
        #[cfg(not(rl_path_ref))]
        Ekind::EVar(Ident::Global(p)) => Some(vec(p.clone())),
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
    fn arm(&mut self, a: &mut Arm) {
        let Arm::Arm(_, guard, body) = a;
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
        }
        Stmt::SExpr(e, _) => v.expr(e),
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
        #[cfg(rl_path_ref)]
        EIdentity(_, _, x) => v.expr(x),
        EField(x, _)
        | EUnOp(_, x)
        | ECast(x, _)
        | EBorrow(_, x)
        | EClosure(_, _, _, x) => v.expr(x),
        #[cfg(rl_owned_path)]
        EBoxNew(_, x) | ERcNew(_, x) => v.expr(x),
        #[cfg(not(rl_owned_path))]
        EBoxNew(x) | ERcNew(x) => v.expr(x),
        EIndex(a, b) | EBinOp(_, a, b) | EAssign(a, b) => {
            v.expr(a);
            v.expr(b);
        }
        #[cfg(rl_assign_op)]
        EAssignOp(_, place, rhs) => {
            v.expr(place);
            v.expr(rhs);
        }
        ECall(f, _, xs) | EMethod(f, _, _, xs, _) => {
            v.expr(f);
            each(xs, |x| v.expr(x));
        }
        EBlock(b) | ELoop(b) => v.block(b),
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
/// Constructor arguments in current and older RustLight exports.
pub trait CtorArgs {
    fn subpatterns(&self) -> Option<&List<Pat>>;
    fn subpatterns_mut(&mut self) -> Option<&mut List<Pat>>;
}

impl CtorArgs for Opt<List<Pat>> {
    fn subpatterns(&self) -> Option<&List<Pat>> {
        match self {
            Opt::None => None,
            Opt::Some(xs) => Some(xs),
        }
    }
    fn subpatterns_mut(&mut self) -> Option<&mut List<Pat>> {
        match self {
            Opt::None => None,
            Opt::Some(xs) => Some(xs),
        }
    }
}

impl CtorArgs for List<Pat> {
    fn subpatterns(&self) -> Option<&List<Pat>> {
        Some(self)
    }
    fn subpatterns_mut(&mut self) -> Option<&mut List<Pat>> {
        Some(self)
    }
}

pub fn pat_each(p: &mut Pat, f: &mut impl FnMut(&mut Pat)) {
    f(p);
    match p {
        Pat::PAt(_, _, x) | Pat::PRef(_, x) => pat_each(x, f),
        Pat::PTuple(xs) | Pat::POr(xs) => each(xs, |v| pat_each(v, f)),
        Pat::PCtor(_, args) => {
            if let Some(xs) = args.subpatterns_mut() {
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
#[derive(Default)]
pub struct Symbols {
    pub names: Vec<String>,
    table: std::cell::OnceCell<Symtab>,
}
impl Symbols {
    pub fn new(tab: &Symtab) -> Self {
        let Symtab::SymTab(xs) = tab;
        Self {
            table: std::cell::OnceCell::from(tab.clone()),
            names: vec(xs.clone())
                .into_iter()
                .map(|s| String::from_utf8(vec(s)).expect("UTF-8 symbol"))
                .collect(),
        }
    }
    pub fn name(&self, id: u64) -> &str {
        &self.names[id as usize]
    }
    pub fn intern(&mut self, s: &str) -> u64 {
        if let Some(i) = self.names.iter().position(|v| v == s) {
            return i as u64;
        }
        self.table.take();
        self.names.push(s.to_owned());
        (self.names.len() - 1) as u64
    }
    pub fn table(&self) -> Symtab {
        self.table
            .get_or_init(|| {
                Symtab::SymTab(list(
                    self.names
                        .iter()
                        .map(|s| List::from_source(s.as_bytes()))
                        .collect(),
                ))
            })
            .clone()
    }
}
