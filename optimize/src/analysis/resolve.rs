use super::Index;
use crate::{frontend::*, transform::*};
pub struct Resolver<'a> {
    next: u64,
    vars: BTreeMap<u64, u64>,
    pub symbols: &'a Symbols,
    pub index: &'a Index,
    pub module: &'a str,
}
impl<'a> Resolver<'a> {
    pub fn new(module: &'a str, symbols: &'a Symbols, index: &'a Index) -> Self {
        Self {
            next: 0,
            vars: BTreeMap::new(),
            symbols,
            index,
            module,
        }
    }
    fn pattern(&mut self, p: &mut Pat) {
        let mut group = BTreeMap::new();
        pat_each(p, &mut |p| {
            if let Pat::PRawIdent(n) = p {
                if self.symbols.name(*n).starts_with(char::is_uppercase)
                    || self
                        .index
                        .resolve(self.module, &[*n], self.symbols, |k| {
                            self.index.constants.contains(k)
                        })
                        .is_some()
                {
                    return;
                }
                *p = Pat::PVar(Mut::Shared, Ident::Raw(*n));
            }
            if let Pat::PVar(_, name) | Pat::PAt(_, name, _) = p {
                let sym = match name {
                    Ident::Raw(n) | Ident::Local(n, _) => *n,
                    _ => return,
                };
                let id = *group.entry(sym).or_insert_with(|| {
                    self.next += 1;
                    self.next
                });
                *name = Ident::Local(sym, id);
                self.vars.insert(sym, id);
            }
        });
    }
}
impl Visit for Resolver<'_> {
    fn function(&mut self, f: &mut FnDecl) {
        let outer = std::mem::take(&mut self.vars);
        let FnDecl::FnDecl(_, _, FnSig::FnSig(_, _, args, _, _), b) = f;
        each(args, |(p, _)| self.pattern(p));
        self.block(b);
        self.vars = outer;
    }
    fn block(&mut self, b: &mut Blk) {
        let saved = self.vars.clone();
        let Blk::Body(ss, tail) = b;
        for stmt in vec(*ss.clone()) {
            if let Stmt::SLocalFn(f) = stmt {
                let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = *f;
                self.next += 1;
                self.vars.insert(n, self.next);
            }
        }
        each(ss, |stmt| match stmt {
            Stmt::SLet(p, _, init) => {
                if let Opt::Some(e) = init.as_mut() {
                    self.expr(e);
                }
                self.pattern(p);
            }
            Stmt::SExpr(e, _) => self.expr(e),
            Stmt::SReturn(e) => {
                if let Opt::Some(e) = e.as_mut() {
                    self.expr(e);
                }
            }
            Stmt::SLocalFn(f) => self.function(f),
            _ => (),
        });
        if let Opt::Some(e) = tail.as_mut() {
            self.expr(e);
        }
        self.vars = saved;
    }
    fn arm(&mut self, a: &mut Arm) {
        let saved = self.vars.clone();
        let Arm::Arm(p, g, e) = a;
        self.pattern(p);
        if let Opt::Some(g) = g.as_mut() {
            self.expr(g);
        }
        self.expr(e);
        self.vars = saved;
    }
    fn expr(&mut self, e: &mut Expr) {
        match node(e) {
            Ekind::EVar(Ident::Raw(n) | Ident::Local(n, _)) => {
                if let Some(&id) = self.vars.get(n) {
                    *node(e) = Ekind::EVar(Ident::Local(*n, id));
                }
            }
            Ekind::EIfLet(p, x, yes, no) => {
                self.expr(x);
                let outer = self.vars.clone();
                self.pattern(p);
                self.block(yes);
                self.vars = outer;
                if let Opt::Some(x) = no.as_mut() {
                    self.expr(x);
                }
            }
            Ekind::EIfLetChain(clauses, yes, no) => {
                let outer = self.vars.clone();
                each(clauses, |(p, x)| {
                    self.expr(x);
                    if let Opt::Some(p) = p {
                        self.pattern(p);
                    }
                });
                self.block(yes);
                self.vars = outer;
                if let Opt::Some(x) = no.as_mut() {
                    self.expr(x);
                }
            }
            Ekind::EClosure(_, args, _, body) => {
                let saved = self.vars.clone();
                each(args, |(p, _)| self.pattern(p));
                self.expr(body);
                self.vars = saved;
            }
            _ => expressions(self, e),
        }
    }
}
