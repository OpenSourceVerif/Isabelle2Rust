use crate::{analysis::*, transform::*};
struct Rename<'a>(&'a BTreeMap<u64, (u64, u64)>);
impl Visit for Rename<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Some((s, id)) = local(e).and_then(|i| self.0.get(&i)) {
            *node(e) = Ekind::EVar(Ident::Local(*s, *id));
        }
        expressions(self, e);
    }
    fn function(&mut self, _: &mut FnDecl) {}
}
pub fn mutation(f: &mut FnDecl, c: &Context) -> usize {
    let facts = BodyFacts::new(f, c);
    let FnDecl::FnDecl(_, _, _, b) = f;
    let mut pass = Mutation {
        facts: &facts,
        c,
        changed: 0,
    };
    pass.block(b);
    pass.changed
}
struct Mutation<'a, 'b> {
    facts: &'a BodyFacts,
    c: &'a Context<'b>,
    changed: usize,
}
impl Visit for Mutation<'_, '_> {
    fn function(&mut self, _: &mut FnDecl) {}
    fn block(&mut self, b: &mut Blk) {
        statements(self, b);
        let Blk::Body(ss, tail) = b;
        let mut stmts = take(ss);
        let mut last = BTreeMap::new();
        for (i, s) in stmts.iter().enumerate() {
            let e = match s {
                Stmt::SLet(_, _, x) | Stmt::SReturn(x) => {
                    if let Opt::Some(e) = x.as_ref() {
                        Some(e)
                    } else {
                        None
                    }
                }
                Stmt::SExpr(x, _) => Some(x.as_ref()),
                _ => None,
            };
            if let Some(e) = e {
                for id in uses(e) {
                    last.insert(id, i);
                }
            }
        }
        if let Opt::Some(e) = tail.as_ref() {
            for id in uses(e) {
                last.insert(id, stmts.len());
            }
        }
        let mut names = BTreeMap::<String, (usize, u64, u64)>::new();
        let mut renames = BTreeMap::new();
        let mut heads = BTreeSet::new();
        let mut rewrites = BTreeMap::new();
        // A conflicting spelling in a nested scope could capture a renamed read on printing.
        let mut counts = BTreeMap::<u64, BTreeSet<u64>>::new();
        let whole = tree(Ekind::EBlock(Box::new(Blk::Body(
            Box::new(list(stmts.clone())),
            tail.clone(),
        ))));
        inspect(&whole, |e| {
            if let Ekind::EVar(Ident::Local(s, i)) = kind(e) {
                counts.entry(*s).or_default().insert(*i);
            }
        });
        struct BoundNames<'a>(&'a mut BTreeMap<u64, BTreeSet<u64>>);
        impl Visit for BoundNames<'_> {
            fn pattern(&mut self, p: &mut Pat) {
                pat_each(p, &mut |p| {
                    if let Some((n, id)) = bound_name(p) {
                        self.0.entry(n).or_default().insert(id);
                    }
                });
            }
        }
        BoundNames(&mut counts).expr(&mut whole.clone());
        for (i, s) in stmts.iter().enumerate() {
            let Stmt::SLet(p, _, x) = s else { continue };
            let Some((sym, id)) = binding(p) else {
                continue;
            };
            let name = self.c.symbols.name(sym);
            let mut chars = name.chars();
            let Some(end) = chars.next_back() else {
                continue;
            };
            let pred = match end {
                'a' => chars.as_str().to_owned(),
                'b'..='z' => format!("{}{}", chars.as_str(), (end as u8 - 1) as char),
                _ => String::new(),
            };
            let Opt::Some(init) = x.as_ref() else {
                continue;
            };
            if let Some(&(head, hs, prior)) = names.get(&pred) {
                let prev = renames.get(&prior).copied().unwrap_or((hs, prior));
                let same = self
                    .facts
                    .types
                    .get(&id)
                    .zip(self.facts.types.get(&prior))
                    .is_some_and(|(a, b)| {
                        let tab = self.c.symbols.table();
                        let show =
                            |t: &Ty| vec(rustlight::printer::type_text(tab.clone(), t.clone()));
                        self.c.transparent_clone(a, &BTreeSet::new()) && show(a) == show(b)
                    });
                if same
                    && uses(init).contains(&prior)
                    && last.get(&prior).is_none_or(|&j| j <= i)
                    && !self.facts.protected.contains(&prior)
                    && counts.get(&prev.0).is_none_or(|v| v.len() == 1)
                {
                    heads.insert(head);
                    renames.insert(id, prev);
                    rewrites.insert(i, prev);
                    names.insert(name.into(), (head, hs, id));
                    continue;
                }
            }
            names.insert(name.into(), (i, sym, id));
        }
        for (i, s) in stmts.iter_mut().enumerate() {
            if let Stmt::SLet(p, _, init) = s {
                if let Some(&(sym, id)) = rewrites.get(&i) {
                    if let Opt::Some(rhs) = std::mem::replace(init.as_mut(), Opt::None) {
                        *s = Stmt::SExpr(
                            Box::new(tree(Ekind::EAssign(
                                Box::new(tree(Ekind::EVar(Ident::Local(sym, id)))),
                                Box::new(rhs),
                            ))),
                            true,
                        );
                        self.changed += 1;
                    }
                } else if heads.contains(&i) {
                    if let Pat::PVar(m, _) = p {
                        *m = Mut::Mut;
                    }
                }
            }
        }
        **ss = list(stmts);
        if !renames.is_empty() {
            Rename(&renames).block(b);
        }
    }
}
