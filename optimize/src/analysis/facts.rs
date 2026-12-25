use super::types::*;
use crate::transform::*;
fn immediate_rc(f: &Expr, c: &Context) -> bool {
    let Ekind::EUnOp(Uop::OpDeref, x) = kind(f) else {
        return false;
    };
    let Ekind::EBlock(b) = kind(x) else {
        return false;
    };
    let Blk::Body(_, tail) = b.as_ref();
    let Opt::Some(e) = tail.as_ref() else {
        return false;
    };
    matches!(kind(e), Ekind::ERcNew(p,cl) if allocation_is_builtin(p,c) && matches!(kind(cl),Ekind::EClosure(true,..)))
}
#[derive(Clone)]
pub struct BodyFacts {
    pub types: Types,
    pub protected: BTreeSet<u64>,
    pub captures: BTreeSet<u64>,
    pub persistent_loans: BTreeSet<u64>,
    pub local_loans: BTreeMap<u64, BTreeSet<u64>>,
}
impl BodyFacts {
    pub fn new(f: &FnDecl, c: &Context) -> Self {
        let FnDecl::FnDecl(_, _, FnSig::FnSig(_, _, args, _, _), b) = f;
        let mut facts = Self {
            types: Types::new(),
            protected: BTreeSet::new(),
            captures: BTreeSet::new(),
            persistent_loans: BTreeSet::new(),
            local_loans: BTreeMap::new(),
        };
        for (p, t) in vec(args.clone()) {
            pattern_types(&p, &c.underlying(&t), &mut facts.types, c);
        }
        // Only track a reference through its own last read when every use is a
        // known non-retaining observation. Unknown calls, captures and aliases
        // keep the original function-wide protection.
        let mut reads = BTreeMap::<u64, usize>::new();
        let mut observations = BTreeMap::<u64, usize>::new();
        inspect(&tree(Ekind::EBlock(b.clone())), |e| {
            if let Some(i) = local(e) {
                *reads.entry(i).or_default() += 1;
            }
            if let Ekind::EMethod(x, n, ts, args, _) = kind(e) {
                if matches!(c.symbols.name(*n), "len" | "is_empty")
                    && ts.clone().pop().is_none()
                    && args.clone().pop().is_none()
                {
                    if let Some(i) = local(x) {
                        *observations.entry(i).or_default() += 1;
                    }
                }
            }
        });
        let observers: BTreeSet<_> = observations
            .into_iter()
            .filter_map(|(id, n)| (reads.get(&id) == Some(&n)).then_some(id))
            .collect();
        struct Scan<'a, 'b> {
            facts: &'a mut BodyFacts,
            observers: &'a BTreeSet<u64>,
            c: &'a Context<'b>,
        }
        impl Visit for Scan<'_, '_> {
            fn block(&mut self, b: &mut Blk) {
                let Blk::Body(ss, t) = b;
                each(ss, |s| match s {
                    Stmt::SLet(p, ty, e) => {
                        if let Opt::Some(x) = e.as_mut() {
                            let local_loan = match (p as &Pat, &*ty, kind(x)) {
                                (
                                    Pat::PVar(Mut::Shared, Ident::Local(_, alias)),
                                    Opt::None,
                                    Ekind::EBorrow(Mut::Shared, place),
                                ) if self.observers.contains(alias) => {
                                    local(place).and_then(|owner| {
                                        let t = self.facts.types.get(&owner)?;
                                        let known = match t {
                                            Ty::TyArray(..) | Ty::TySlice(_) => true,
                                            Ty::TyAdt(path, _) if self.c.ty_name(t).is_none() => {
                                                self.c.standard_container(path)
                                            }
                                            _ => false,
                                        };
                                        known.then_some((owner, *alias))
                                    })
                                }
                                _ => None,
                            };
                            if let Some((owner, alias)) = local_loan {
                                self.facts
                                    .local_loans
                                    .entry(owner)
                                    .or_default()
                                    .insert(alias);
                            } else {
                                self.expr(x);
                            }
                            let t = match ty {
                                Opt::Some(t) => Some(self.c.underlying(t)),
                                _ => infer(x, &self.facts.types, self.c),
                            };
                            if let Some(t) = t {
                                pattern_types(p, &t, &mut self.facts.types, self.c);
                            }
                        }
                    }
                    Stmt::SExpr(x, _) => self.expr(x),
                    Stmt::SReturn(t) => {
                        if let Opt::Some(x) = t.as_mut() {
                            self.expr(x);
                        }
                    }
                    _ => (),
                });
                if let Opt::Some(x) = t.as_mut() {
                    self.expr(x);
                }
            }
            fn expr(&mut self, e: &mut Expr) {
                match kind(e) {
                    Ekind::EBorrow(_, x) => self.facts.protected.extend(uses(x)),
                    Ekind::ECall(f, _, _) if path(f).is_none() => {
                        // A fresh Rc closure is borrowed only for this call.
                        // Its free variables are tracked by EClosure below,
                        // and LastUse keeps the callee live across arguments.
                        if self.c.index.preserve_api || !immediate_rc(f, self.c) {
                            self.facts.protected.extend(uses(f))
                        }
                    }
                    Ekind::EMethod(x, n, _, _, _) if *n != 0 => {
                        self.facts.protected.extend(uses(x))
                    }
                    Ekind::EIfLet(p, x, _, _) => {
                        if let Some(t) = infer(x, &self.facts.types, self.c) {
                            pattern_types(p, &t, &mut self.facts.types, self.c);
                        }
                    }
                    Ekind::EIfLetChain(cs, _, _) => {
                        for (p, x) in vec(*cs.clone()) {
                            if let (Opt::Some(p), Some(t)) =
                                (p, infer(&x, &self.facts.types, self.c))
                            {
                                pattern_types(&p, &t, &mut self.facts.types, self.c);
                            }
                        }
                    }
                    Ekind::EMatch(x, arms) => {
                        if let Some(t) = infer(x, &self.facts.types, self.c) {
                            for Arm::Arm(p, _, _) in vec(*arms.clone()) {
                                pattern_types(&p, &t, &mut self.facts.types, self.c);
                            }
                        }
                    }
                    Ekind::EClosure(_, ps, _, x) => {
                        let mut captured = uses(x);
                        // A let or arm binder allocated afresh on each invocation
                        // is not a free variable of the closure.
                        struct Binders<'a>(&'a mut BTreeSet<u64>);
                        impl Visit for Binders<'_> {
                            fn pattern(&mut self, p: &mut Pat) {
                                for id in ids(p) {
                                    self.0.remove(&id);
                                }
                            }
                            fn function(&mut self, _: &mut FnDecl) {}
                        }
                        if !self.c.index.preserve_api {
                            Binders(&mut captured).expr(&mut x.clone());
                        }
                        for (p, t) in vec(ps.clone()) {
                            for id in ids(&p) {
                                captured.remove(&id);
                            }
                            if let Opt::Some(t) = t {
                                pattern_types(
                                    &p,
                                    &self.c.canonical(&t),
                                    &mut self.facts.types,
                                    self.c,
                                );
                            }
                        }
                        self.facts.captures.extend(&captured);
                        self.facts.protected.extend(captured);
                    }
                    _ => (),
                }
                expressions(self, e);
            }
            fn function(&mut self, _: &mut FnDecl) {}
        }
        Scan {
            facts: &mut facts,
            observers: &observers,
            c,
        }
        .block(&mut b.clone());
        facts.persistent_loans = facts.protected.clone();
        for (&owner, aliases) in &facts.local_loans {
            if !aliases.is_disjoint(&facts.captures) {
                facts.persistent_loans.insert(owner);
            }
            facts.protected.insert(owner);
        }
        facts
    }
}

/// Rust format strings can read bindings that are absent from EVar.
/// Escaped braces are literals. Keep all local names and moves intact when
/// there is a replacement field, including width and precision captures.
pub fn format_captures(FnDecl::FnDecl(_, _, _, body): &FnDecl) -> bool {
    let mut capture = false;
    inspect(&tree(Ekind::EBlock(body.clone())), |e| {
        if let Ekind::EPanic(Opt::Some(MacroStringLiteral::MacroStringLiteral(_, bytes))) = kind(e)
        {
            let mut chars = vec(bytes.clone()).into_iter();
            while let Some(ch) = chars.next() {
                if ch == b'{' && chars.next() != Some(b'{') {
                    capture = true;
                    break;
                }
            }
        }
    });
    capture
}
