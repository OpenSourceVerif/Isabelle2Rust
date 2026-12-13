use super::{resolve::*, tree::*};

pub fn last_use(
    f: &mut FnDecl,
    c: &Context,
    copy: bool,
    move_last: bool,
) -> (usize, Vec<serde_json::Value>) {
    let facts = BodyFacts::new(f, c);
    let FnDecl::FnDecl(_, _, sig, b) = f;
    let mut pass = Liveness {
        facts: &facts,
        c,
        copy_params: c.parameters(sig, "Copy"),
        clone_params: c
            .parameters(sig, "Clone")
            .union(&c.parameters(sig, "Copy"))
            .copied()
            .collect(),
        copy,
        move_last,
        removed: 0,
        reads: Vec::new(),
    };
    pass.block(b, &mut BTreeSet::new(), true);
    (pass.removed, pass.reads)
}
type Live = BTreeSet<u64>;
struct Liveness<'a, 'b> {
    facts: &'a BodyFacts,
    c: &'a Context<'b>,
    copy_params: Live,
    clone_params: Live,
    copy: bool,
    move_last: bool,
    removed: usize,
    reads: Vec<serde_json::Value>,
}
impl Liveness<'_, '_> {
    fn block(&mut self, b: &mut Blk, live: &mut Live, allow: bool) {
        let Blk::Body(ss, tail) = b;
        if let Opt::Some(x) = tail.as_mut() {
            self.expr(x, live, allow);
        }
        let mut stmts = take(ss);
        for s in stmts.iter_mut().rev() {
            match s {
                Stmt::SLet(p, _, x) => {
                    for id in ids(p) {
                        live.remove(&id);
                    }
                    if let Opt::Some(x) = x.as_mut() {
                        self.expr(x, live, allow);
                    }
                }
                Stmt::SExpr(x, _) => self.expr(x, live, allow),
                Stmt::SReturn(x) => {
                    live.clear();
                    if let Opt::Some(x) = x.as_mut() {
                        self.expr(x, live, allow);
                    }
                }
                Stmt::SBreak | Stmt::SContinue | Stmt::SLocalFn(_) => (),
            }
        }
        **ss = list(stmts);
    }
    fn args(&mut self, xs: &mut List<Expr>, live: &mut Live, allow: bool) {
        let mut es = take(xs);
        for e in es.iter_mut().rev() {
            self.expr(e, live, allow);
        }
        *xs = list(es);
    }
    fn expr(&mut self, e: &mut Expr, live: &mut Live, allow: bool) {
        // A computed owned value has no surviving owner. A call, field, or
        // dereference can produce a borrowed place, so keep those separate.
        while let Some(x) = clone_of(e) {
            let fresh = matches!(
                kind(x),
                Ekind::ELit(_)
                    | Ekind::ETuple(_)
                    | Ekind::EArray(_)
                    | Ekind::EBinOp(..)
                    | Ekind::EBoxNew(..)
                    | Ekind::ERcNew(..)
            ) || clone_of(x).is_some();
            if !fresh
                || !self.move_last
                || !infer(x, &self.facts.types, self.c).is_some_and(|t| {
                    !matches!(t, Ty::TyRef(..)) && self.c.transparent_clone(&t, &self.clone_params)
                })
            {
                break;
            }
            self.reads
                .push(serde_json::json!({"binding":null,"decision":"owned temporary"}));
            *e = x.clone();
            self.removed += 1;
        }
        let receiver = clone_of(e).and_then(local);
        if let Some(id) = receiver {
            let protected = self.facts.persistent_loans.contains(&id)
                || self
                    .facts
                    .local_loans
                    .get(&id)
                    .is_some_and(|aliases| !aliases.is_disjoint(live));
            let later = live.contains(&id);
            let reason = match self.facts.types.get(&id) {
                None => "unknown type",
                Some(Ty::TyRef(..)) => "borrowed binding",
                Some(t) if !self.c.transparent_clone(t, &self.clone_params) => {
                    "observable or unknown Clone implementation"
                }
                Some(t) if self.copy && self.c.is_copy(t, &self.copy_params) => "copy",
                Some(_) if !self.move_last => "last-use disabled",
                Some(_) if !allow => "control-flow boundary",
                Some(_) if later => "read on a continuation",
                Some(_) if protected => "possible live borrow or reusable capture",
                Some(_) => "move",
            };
            self.reads.push(serde_json::json!({"binding":id,"live_after":later,"protected":protected,"decision":reason}));
            if matches!(reason, "move" | "copy") {
                *e = clone_of(e).unwrap().clone();
                self.removed += 1;
            }
        }
        use Ekind::*;
        match node(e) {
            EVar(Ident::Local(_, i)) => {
                live.insert(*i);
            }
            ELit(_) | EVar(_) | EPath(..) | EAssocPath(..) | EPanic(_) => (),
            EAssign(lhs, rhs) => {
                if let Some(id) = local(lhs) {
                    live.remove(&id);
                } else {
                    self.expr(lhs, live, false);
                }
                self.expr(rhs, live, allow);
            }
            EAssignOp(_, place, rhs) => {
                self.expr(place, live, false);
                self.expr(rhs, live, allow);
            }
            EBlock(b) => self.block(b, live, allow),
            EWhile(cond, body) => {
                // A continue or back edge may read both condition and body again.
                let mut repeated = uses(cond);
                repeated.extend(uses(&tree(EBlock(body.clone()))));
                let mut iteration = live.clone();
                iteration.extend(&repeated);
                self.block(body, &mut iteration, false);
                self.expr(cond, &mut iteration, false);
                live.extend(repeated);
                live.extend(iteration);
            }
            EIfLet(p, x, yes, no) => {
                let mut failure = live.clone();
                if let Opt::Some(other) = no.as_mut() { self.expr(other, &mut failure, allow); }
                self.block(yes, live, allow);
                for id in ids(p) { live.remove(&id); }
                live.extend(failure);
                self.expr(x, live, allow);
            }
            EIfLetChain(clauses, yes, no) => {
                let mut failure = live.clone();
                if let Opt::Some(other) = no.as_mut() { self.expr(other, &mut failure, allow); }
                self.block(yes, live, allow);
                let mut entries = take(clauses);
                for (p, x) in entries.iter_mut().rev() {
                    if let Opt::Some(p) = p {
                        for id in ids(p) { live.remove(&id); }
                    }
                    // Every clause can short circuit to the same else block.
                    live.extend(&failure);
                    self.expr(x, live, allow);
                }
                **clauses = list(entries);
            }
            EIf(cond, yes, no) => {
                let mut other = live.clone();
                self.block(yes, live, allow);
                if let Opt::Some(no) = no.as_mut() {
                    self.expr(no, &mut other, allow);
                }
                live.extend(other);
                self.expr(cond, live, allow);
            }
            EMatch(x, arms) => {
                let after = live.clone();
                let mut fallback = after.clone();
                let mut values = take(arms);
                for Arm::Arm(p, g, b) in values.iter_mut().rev() {
                    let mut entry = after.clone();
                    self.expr(b, &mut entry, allow);
                    if let Opt::Some(g) = g.as_mut() {
                        entry.extend(&fallback);
                        self.expr(g, &mut entry, false);
                    }
                    for id in ids(p) {
                        entry.remove(&id);
                    }
                    fallback.extend(entry);
                }
                **arms = list(values);
                *live = fallback;
                self.expr(x, live, allow);
            }
            ELoop(b) => {
                let all = uses(&tree(EBlock(b.clone())));
                self.block(b, live, false);
                live.extend(all);
            }
            EClosure(_, args, _, body) => {
                let mut captured = Live::new();
                self.expr(body, &mut captured, allow);
                for (p, _) in vec(args.clone()) {
                    for id in ids(&p) {
                        captured.remove(&id);
                    }
                }
                live.extend(captured);
            }
            ETuple(xs) | EArray(xs) | ECtor(_, _, xs) | ETraitCall(_, _, _, _, xs) => {
                self.args(xs, live, allow)
            }
            EStruct(_, _, fs) => {
                let mut fs_vec = take(fs);
                for (_, e) in fs_vec.iter_mut().rev() {
                    self.expr(e, live, allow);
                }
                **fs = list(fs_vec);
            }
            EIdentity(_, _, x) => self.expr(x, live, allow),
            EField(x, _) | EUnOp(_, x) | ECast(x, _) | EBorrow(_, x) => {
                self.expr(x, live, allow)
            }
            EBoxNew(_, x) | ERcNew(_, x) => self.expr(x, live, allow),
            EIndex(a, b)
            | EBinOp(Bop::OpEq | Bop::OpNe | Bop::OpLt | Bop::OpLe | Bop::OpGt | Bop::OpGe, a, b) =>
            {
                // Indexing and comparisons borrow the left place while evaluating the right.
                live.extend(uses(a));
                self.expr(b, live, allow);
                self.expr(a, live, allow);
            }
            EBinOp(_, a, b) => {
                self.expr(b, live, allow);
                self.expr(a, live, allow);
            }
            ECall(f, _, xs) | EMethod(f, _, _, xs, _) => {
                // Calling Fn borrows the callee through evaluation of the arguments.
                live.extend(uses(f));
                self.args(xs, live, allow);
                self.expr(f, live, allow);
            }
        }
    }
}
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
        impl BoundNames<'_> {
            fn note(&mut self, p: &mut Pat) {
                pat_each(p, &mut |p| {
                    if let Some((n, id)) = binding(p) {
                        self.0.entry(n).or_default().insert(id);
                    }
                });
            }
        }
        impl Visit for BoundNames<'_> {
            fn condition_pattern(&mut self, p: &mut Pat) { self.note(p); }
            fn block(&mut self, b: &mut Blk) {
                let Blk::Body(ss, _) = b;
                each(ss, |s| {
                    if let Stmt::SLet(p, ..) = s {
                        self.note(p);
                    }
                });
                statements(self, b);
            }
            fn arm(&mut self, a: &mut Arm) {
                let Arm::Arm(p, g, b) = a;
                self.note(p);
                if let Opt::Some(g) = g.as_mut() {
                    self.expr(g);
                }
                self.expr(b);
            }
            fn expr(&mut self, e: &mut Expr) {
                if let Ekind::EClosure(_, args, _, _) = node(e) {
                    each(args, |(p, _)| self.note(p));
                }
                expressions(self, e);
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
                            |t: &Ty| vec(rustlight::Printer::type_text(tab.clone(), t.clone()));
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
