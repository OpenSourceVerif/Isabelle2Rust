use crate::{analysis::*, transform::*};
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
enum Decision {
    Move,
    Copy,
    Keep(&'static str),
}
impl Decision {
    fn label(&self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Copy => "copy",
            Self::Keep(reason) => reason,
        }
    }
}
impl Liveness<'_, '_> {
    fn decide(&self, id: u64, allow: bool, later: bool, protected: bool) -> Decision {
        use Decision::*;
        match self.facts.types.get(&id) {
            None => Keep("unknown type"),
            Some(Ty::TyRef(..)) => Keep("borrowed binding"),
            Some(t) if !self.c.transparent_clone(t, &self.clone_params) => {
                Keep("observable or unknown Clone implementation")
            }
            Some(t) if self.copy && self.c.is_copy(t, &self.copy_params) => Copy,
            Some(_) if !self.move_last => Keep("last-use disabled"),
            Some(_) if !allow => Keep("control-flow boundary"),
            Some(_) if later => Keep("read on a continuation"),
            Some(_) if protected => Keep("possible live borrow or reusable capture"),
            Some(_) => Move,
        }
    }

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
            let decision = self.decide(id, allow, later, protected);
            self.reads.push(serde_json::json!({"binding":id,"live_after":later,"protected":protected,"decision":decision.label()}));
            if matches!(decision, Decision::Move | Decision::Copy) {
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
                if let Opt::Some(other) = no.as_mut() {
                    self.expr(other, &mut failure, allow);
                }
                self.block(yes, live, allow);
                for id in ids(p) {
                    live.remove(&id);
                }
                live.extend(failure);
                self.expr(x, live, allow);
            }
            EIfLetChain(clauses, yes, no) => {
                let mut failure = live.clone();
                if let Opt::Some(other) = no.as_mut() {
                    self.expr(other, &mut failure, allow);
                }
                self.block(yes, live, allow);
                let mut entries = take(clauses);
                for (p, x) in entries.iter_mut().rev() {
                    if let Opt::Some(p) = p {
                        for id in ids(p) {
                            live.remove(&id);
                        }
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
                self.block(b, &mut live.clone(), false);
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
            EField(x, _) | EUnOp(_, x) | ECast(x, _) | EBorrow(_, x) => self.expr(x, live, allow),
            EBoxNew(_, x) | ERcNew(_, x) => self.expr(x, live, allow),
            EIndex(a, b)
            | EBinOp(Bop::OpEq | Bop::OpNe | Bop::OpLt | Bop::OpLe | Bop::OpGt | Bop::OpGe, a, b) =>
            {
                // Indexing and comparisons borrow the left place while evaluating the right.
                live.extend(uses(a));
                self.expr(b, live, allow);
                self.expr(a, live, allow);
            }
            EBinOp(Bop::OpAnd | Bop::OpOr, a, b) => {
                // The skipped branch preserves every live value, even if the RHS assigns it.
                let mut taken = live.clone();
                self.expr(b, &mut taken, allow);
                live.extend(taken);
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
