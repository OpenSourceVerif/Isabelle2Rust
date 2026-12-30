use crate::{analysis::*, frontend::*, transform::*};
pub type Modes = BTreeMap<String, BTreeSet<usize>>;

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Value,
    Return,
    Consume,
    Shared,
    Inspect,
}

#[derive(Clone)]
struct Rewrite<'a, 'b> {
    c: &'a Context<'b>,
    facts: &'a BodyFacts,
    shared: BTreeSet<u64>,
    roots: BTreeSet<u64>,
    trial_matches: bool,
    local_closure: bool,
    called_only: &'a BTreeSet<u64>,
    generic_clone: BTreeSet<u64>,
    generic_copy: BTreeSet<u64>,
    modes: &'a Modes,
    names: &'a BTreeMap<String, Vec<u64>>,
    prefer: bool,
    safe: bool,
    costly: bool,
    materialized: Vec<u64>,
}
impl Rewrite<'_, '_> {
    fn cloneable(&self, t: &Ty) -> bool {
        if self.c.is_copy(t, &self.generic_copy)
            || generic_id(t).is_some_and(|i| self.generic_clone.contains(&i))
        {
            return true;
        }
        match t {
            Ty::TyBigInt | Ty::TyRc(_) => true,
            Ty::TyBox(x) | Ty::TyArray(x, _) => self.cloneable(x),
            Ty::TyTuple(ts) => vec(*ts.clone()).iter().all(|t| self.cloneable(t)),
            Ty::TyAdt(p, ts) => {
                self.c
                    .ty_name(t)
                    .and_then(|k| self.c.index.data.get(&k))
                    .is_some_and(|d| d.clone && vec(*ts.clone()).iter().all(|t| self.cloneable(t)))
                    || written(p)
                        .last()
                        .is_some_and(|&i| self.c.symbols.name(i) == "String")
            }
            _ => false,
        }
    }
    fn materialize(&mut self, e: &mut Expr, need: Need, id: u64) {
        match need {
            Need::Shared | Need::Inspect => return,
            _ => (),
        }
        let Some(t) = self.facts.types.get(&id) else {
            self.safe = false;
            return;
        };
        if self.facts.captures.contains(&id) {
            self.costly = true;
        }
        if self.c.is_copy(t, &self.generic_copy) {
            *e = tree(Ekind::EUnOp(Uop::OpDeref, Box::new(e.clone())));
            return;
        }
        if !self.cloneable(t) || !self.c.transparent_clone(t, &self.generic_clone) {
            self.safe = false;
            return;
        }
        self.materialized.push(id);
        // Returning a generic leaf from a shared HOL structure costs one
        // payload clone, independent of the length of the traversed spine.
        let leaf = self.c.index.hol_values
            && !self.roots.contains(&id)
            && generic_id(t).is_some_and(|p| self.generic_clone.contains(&p));
        if need == Need::Consume || (need == Need::Return && !leaf) {
            self.costly = true;
        }
        *e = cloned(tree(Ekind::EUnOp(Uop::OpDeref, Box::new(e.clone()))));
    }
    fn adapt(&mut self, e: &mut Expr, need: Need) {
        if let Some(id) = local(e) {
            if self.shared.contains(&id) {
                self.materialize(e, need, id);
            } else if need == Need::Shared {
                *e = borrowed(e.clone());
            }
            return;
        }
        if need == Need::Shared {
            if let Ekind::EUnOp(Uop::OpDeref, base) = kind(e) {
                if local(base).is_some_and(|id| {
                    self.shared.contains(&id)
                        && matches!(self.facts.types.get(&id), Some(Ty::TyBox(_)))
                }) {
                    // Reborrow the pointee directly, without a temporary owned tree.
                    *e = borrowed(tree(Ekind::EUnOp(Uop::OpDeref, Box::new(e.clone()))));
                    return;
                }
            }
            if let Some(x) = clone_of(e) {
                if infer(x, &self.facts.types, self.c).is_some_and(|t| {
                    !matches!(t, Ty::TyRef(..)) && self.c.transparent_clone(&t, &self.generic_clone)
                }) {
                    *e = x.clone();
                    self.adapt(e, Need::Shared);
                    return;
                }
            }
            // The original argument satisfied T. This also applies when T
            // itself is a reference and the new parameter consequently needs &&U.
            self.adapt(e, Need::Value);
            *e = borrowed(e.clone());
            return;
        }
        use Ekind::*;
        if let Some(x) = clone_of(e) {
            if let Some(id) = local(x) {
                if self.shared.contains(&id) {
                    if !self
                        .facts
                        .types
                        .get(&id)
                        .is_some_and(|t| self.c.transparent_clone(t, &self.generic_clone))
                    {
                        if self.roots.contains(&id) {
                            self.costly = true;
                        }
                        *e = cloned(tree(Ekind::EUnOp(Uop::OpDeref, Box::new(x.clone()))));
                        return;
                    }
                    let mut base = x.clone();
                    self.materialize(&mut base, Need::Value, id);
                    *e = base;
                    return;
                }
            }
        }
        match node(e) {
            ECall(f, _, args) => {
                let target = self.c.index.function(self.c.module, f, self.c.symbols);
                // For in-place rewrites retain the caller's spelling (including
                // re-exports). A new sibling requires an accessible definition path.
                let mut positions = target
                    .as_ref()
                    .filter(|k| {
                        !self.names.contains_key(*k)
                            || self.c.index.can_name_sibling(self.c.module, k)
                    })
                    .and_then(|k| self.modes.get(k));
                let mut later = BTreeSet::<u64>::new();
                let mut temporary = BTreeSet::new();
                // Removing a clone must not extend a loan across a later move.
                // Shared bindings already have that lifetime. A read through
                // another shared parameter cannot consume the same owner.
                if let Some(selected) = positions {
                    for (i, arg) in vec(*args.clone()).iter().enumerate().rev() {
                        let place = clone_of(arg).unwrap_or(arg);
                        if selected.contains(&i) {
                            if self.c.index.preserve_api && !uses(place).is_disjoint(&later) {
                                positions = None;
                                temporary.clear();
                                break;
                            }
                            if uses(place)
                                .intersection(&later)
                                .any(|id| !self.shared.contains(id))
                            {
                                temporary.insert(i);
                            }
                            if local(place).is_some() {
                                continue;
                            }
                        }
                        later.extend(uses(arg));
                    }
                }
                let mut i = 0;
                each(args, |arg| {
                    if temporary.contains(&i) {
                        // Borrow the original owned expression, e.g. &x.clone().
                        self.adapt(arg, Need::Consume);
                        *arg = borrowed(arg.clone());
                    } else if positions.is_some_and(|p| p.contains(&i)) {
                        self.adapt(arg, Need::Shared);
                    } else {
                        self.adapt(arg, Need::Consume);
                    }
                    i += 1;
                });
                if let Some(p) = positions
                    .and(target.as_ref())
                    .and_then(|k| self.names.get(k))
                {
                    let types = match kind(f) {
                        EPath(_, t) => t.clone(),
                        _ => List::nil(),
                    };
                    *node(f) = EPath(ast_path(p.clone()), types);
                } else {
                    let old = self.local_closure;
                    self.local_closure = matches!(kind(f), EClosure(..));
                    self.adapt(f, Need::Inspect);
                    self.local_closure = old;
                }
            }
            EMatch(x, arms) => {
                if let ETuple(parts) = node(x) {
                    let shared: Vec<_> = vec(*parts.clone())
                        .iter()
                        .map(|e| local(e).is_some_and(|id| self.shared.contains(&id)))
                        .collect();
                    if shared.iter().any(|b| *b) {
                        let mut pos = 0;
                        each(parts, |part| {
                            if !shared[pos] {
                                self.adapt(part, Need::Value);
                            }
                            pos += 1;
                        });
                        each(arms, |Arm::Arm(p, g, body)| {
                            match p {
                                Pat::PWild => (),
                                Pat::PTuple(ps) if vec(*ps.clone()).len() == shared.len() => {
                                    for (pat, &is_shared) in vec(*ps.clone()).iter().zip(&shared) {
                                        if is_shared {
                                            if pattern_has_ref(pat) {
                                                self.safe = false;
                                            }
                                            self.shared.extend(ids(pat));
                                        }
                                    }
                                }
                                _ => self.safe = false,
                            }
                            if let Opt::Some(guard) = g.as_mut() {
                                self.adapt(guard, Need::Value);
                            }
                            self.adapt(body, need);
                        });
                        return;
                    }
                }
                let boxed_origin = match kind(x) {
                    EUnOp(Uop::OpDeref, base) => local(base).filter(|id| {
                        self.shared.contains(id)
                            && matches!(self.facts.types.get(id), Some(Ty::TyBox(_)))
                    }),
                    _ => None,
                };
                let source = local(x)
                    .or_else(|| clone_of(x).and_then(local))
                    .or(boxed_origin);
                // An irrefutable tuple may be projected before evaluating the
                // arm, even if the arm immediately moves the original owner.
                if matches!(kind(x), EMethod(..)) {
                    let mut rows = vec(*arms.clone());
                    if let [Arm::Arm(p @ Pat::PTuple(_), g, y), rest @ ..] = rows.as_mut_slice() {
                        let mut plain = true;
                        pat_each(&mut p.clone(), &mut |p| {
                            plain &= matches!(
                                p,
                                Pat::PTuple(..) | Pat::PVar(Mut::Shared, _) | Pat::PWild
                            )
                        });
                        if plain
                            && matches!(g.as_ref(), Opt::None)
                            && rest.iter().all(|Arm::Arm(p, _, _)| matches!(p, Pat::PWild))
                            && source.is_some_and(|id| uses(y).contains(&id))
                        {
                            if let Some((pat, init)) = self.copy_projection(p, x) {
                                *p = pat;
                                **x = init;
                                **arms = list(rows);
                            }
                        }
                    }
                }
                if self.trial_matches
                    && source.is_some_and(|id| {
                        !self.shared.contains(&id)
                            && vec(*arms.clone()).iter().all(|Arm::Arm(_, g, y)| {
                                !uses(y).contains(&id)
                                    && !matches!(g.as_ref(),Opt::Some(g) if uses(g).contains(&id))
                            })
                    })
                    && clone_of(x).is_some()
                {
                    let id = source.unwrap();
                    let mut trial = self.clone();
                    trial.trial_matches = false;
                    trial.safe = true;
                    trial.costly = false;
                    trial.materialized.clear();
                    trial.shared.insert(id);
                    let mut candidate = tree(EMatch(x.clone(), arms.clone()));
                    trial.adapt(&mut candidate, need);
                    // Replacing an existing whole-value clone by one owned
                    // field cannot duplicate the untouched siblings.
                    let subset = matches!(trial.materialized.as_slice(), [i]
                        if !trial.facts.captures.contains(i) && vec(*arms.clone()).iter()
                          .any(|Arm::Arm(p,_,_)| ids(p).contains(i)));
                    if trial.safe && (!self.prefer || !trial.costly || subset) {
                        if let EMatch(scrut, _) = node(&mut candidate) {
                            **scrut = borrowed(*scrut.clone());
                        }
                        *e = candidate;
                        return;
                    }
                }
                if source.is_some_and(|i| self.shared.contains(&i)) {
                    if boxed_origin.is_some() {
                        **x = borrowed(tree(EUnOp(Uop::OpDeref, x.clone())));
                    } else if clone_of(x).is_some() {
                        if !source
                            .and_then(|id| self.facts.types.get(&id))
                            .is_some_and(|t| self.c.transparent_clone(t, &self.generic_clone))
                        {
                            self.safe = false;
                            return;
                        }
                        **x = clone_of(x).unwrap().clone();
                    }
                    each(arms, |Arm::Arm(p, g, y)| {
                        if pattern_has_ref(p) {
                            self.safe = false;
                            return;
                        }
                        self.shared.extend(ids(p));
                        if let Opt::Some(g) = g.as_mut() {
                            self.adapt(g, Need::Value);
                        }
                        self.adapt(y, need);
                    });
                } else {
                    self.adapt(x, Need::Value);
                    each(arms, |Arm::Arm(_, g, y)| {
                        if let Opt::Some(g) = g.as_mut() {
                            self.adapt(g, Need::Value);
                        }
                        self.adapt(y, need);
                    });
                }
            }
            EBorrow(Mut::Shared, x) if local(x).is_some_and(|i| self.shared.contains(&i)) => {
                *e = *x.clone();
            }
            EBorrow(Mut::Mut, x) | EAssign(x, _) if !uses(x).is_disjoint(&self.shared) => {
                self.safe = false
            }
            EIdentity(_, _, x) => self.adapt(x, need),
            EAssign(place, rhs) => {
                self.adapt(rhs, Need::Consume);
                self.adapt(place, Need::Inspect);
            }
            EAssignOp(_, place, rhs) => {
                if !uses(place).is_disjoint(&self.shared) {
                    self.safe = false;
                }
                self.adapt(rhs, Need::Consume);
                self.adapt(place, Need::Inspect);
            }
            EClosure(_, _, _, b) => {
                if !self.local_closure && !uses(b).is_disjoint(&self.shared) {
                    self.safe = false;
                }
                let outer = self.local_closure;
                self.local_closure = false;
                self.adapt(b, Need::Return);
                self.local_closure = outer;
            }
            EMethod(x, n, _, args, _) => {
                if *n != 0 && !uses(x).is_disjoint(&self.shared) {
                    self.safe = false;
                }
                self.adapt(x, Need::Inspect);
                each(args, |e| self.adapt(e, Need::Consume));
            }
            ETuple(xs) | EArray(xs) | ECtor(_, _, xs) | ETraitCall(_, _, _, _, xs) => {
                each(xs, |x| self.adapt(x, Need::Consume))
            }
            EStruct(_, _, fs) => each(fs, |(_, x)| self.adapt(x, Need::Consume)),
            EWhile(x, b) => {
                self.adapt(x, Need::Value);
                self.block(b, Need::Value);
            }
            EIfLet(_, x, b, n) => {
                // Changing a matched place into a reference can change binding modes.
                if !uses(x).is_disjoint(&self.shared) {
                    self.safe = false;
                }
                self.adapt(x, Need::Value);
                self.block(b, need);
                if let Opt::Some(other) = n.as_mut() {
                    self.adapt(other, need);
                }
            }
            EIfLetChain(cs, b, n) => {
                each(cs, |(p, x)| {
                    if matches!(p, Opt::Some(_)) && !uses(x).is_disjoint(&self.shared) {
                        self.safe = false;
                    }
                    self.adapt(x, Need::Value);
                });
                self.block(b, need);
                if let Opt::Some(other) = n.as_mut() {
                    self.adapt(other, need);
                }
            }
            EIf(x, b, n) => {
                self.adapt(x, Need::Value);
                self.block(b, need);
                if let Opt::Some(e) = n.as_mut() {
                    self.adapt(e, need);
                }
            }
            EBlock(b) => self.block(b, need),
            ELoop(b) => self.block(b, Need::Value),
            EBoxNew(_, x) | ERcNew(_, x) => self.adapt(x, Need::Consume),
            EUnOp(Uop::OpDeref, x) if local(x).is_some_and(|i| self.shared.contains(&i)) => {
                let id = local(x).unwrap();
                if let Some(Ty::TyBox(inner)) = self.facts.types.get(&id) {
                    let t = *inner.clone();
                    let value = tree(EUnOp(
                        Uop::OpDeref,
                        Box::new(tree(EUnOp(Uop::OpDeref, x.clone()))),
                    ));
                    if self.c.is_copy(&t, &self.generic_copy) {
                        *e = value;
                    } else if self.cloneable(&t)
                        && self.c.transparent_clone(&t, &self.generic_clone)
                    {
                        if matches!(need, Need::Consume | Need::Return) {
                            self.costly = true;
                        }
                        *e = cloned(value);
                    } else {
                        self.safe = false;
                    }
                } else {
                    self.safe = false;
                }
            }
            EField(base, _) if !uses(base).is_disjoint(&self.shared) && need != Need::Inspect => {
                // An owned projection may become a field behind a shared borrow.
                self.safe = false;
            }
            EUnOp(_, x) | ECast(x, _) => self.adapt(x, Need::Value),
            EField(x, _) | EBorrow(_, x) => self.adapt(x, Need::Inspect),
            EBinOp(Bop::OpEq | Bop::OpNe | Bop::OpLt | Bop::OpLe | Bop::OpGt | Bop::OpGe, a, b) => {
                self.left_operand(a, b);
                self.implicit_borrow(b);
            }
            EIndex(a, b) => {
                self.left_operand(a, b);
                self.adapt(b, Need::Value);
            }
            EBinOp(_, a, b) => {
                self.adapt(a, Need::Consume);
                self.adapt(b, Need::Consume);
            }
            ELit(_) | EVar(_) | EPath(..) | EAssocPath(..) | EPanic(_) => (),
        }
    }
    fn left_operand(&mut self, a: &mut Expr, b: &Expr) {
        // A temporary on the left may have to survive a move or write on the right.
        if clone_of(a).and_then(local).is_some_and(|id| {
            !self.shared.contains(&id)
                && uses(b).contains(&id)
                && clone_of(b).and_then(local) != Some(id)
        }) {
            self.adapt(a, Need::Value);
        } else {
            self.implicit_borrow(a);
        }
    }
    fn implicit_borrow(&mut self, e: &mut Expr) {
        if self.c.index.hol_values {
            if let Some(x) = clone_of(e).filter(|x| {
                local(x).is_some_and(|id| {
                    self.facts
                        .types
                        .get(&id)
                        .is_none_or(|t| self.c.transparent_clone(t, &self.generic_clone))
                })
            }) {
                *e = x.clone();
            }
        }
        if local(e).is_some_and(|id| self.shared.contains(&id)) {
            // Preserve the operator's operand type. Rust borrows this place itself.
            *e = tree(Ekind::EUnOp(Uop::OpDeref, Box::new(e.clone())));
        } else {
            self.adapt(e, Need::Value);
        }
    }
    /// For one or more Copy fields, put the loan inside the initializer.
    /// This also permits an immediate reassignment of the original owner.
    fn copy_projection(&self, p: &Pat, e: &Expr) -> Option<(Pat, Expr)> {
        if self.c.index.preserve_api
            || pattern_has_ref(p)
            || !matches!(p, Pat::PCtor(..) | Pat::PStruct(..) | Pat::PTuple(..))
        {
            return None;
        }
        let x = clone_of(e)?;
        let id = local(x)?;
        let owner = self.facts.types.get(&id)?;
        if self.shared.contains(&id)
            || matches!(owner, Ty::TyRef(..))
            || !self.c.transparent_clone(owner, &self.generic_clone)
        {
            return None;
        }
        let mut vars = Vec::new();
        let mut valid = true;
        pat_each(&mut p.clone(), &mut |pat| {
            if matches!(pat, Pat::POr(..)) {
                valid = false;
            }
            if let Some((n, id)) = binding(pat) {
                valid &= self.facts.types.get(&id).is_some_and(|t| {
                    self.c.is_copy(t, &self.generic_copy) && !matches!(t, Ty::TyRef(..))
                });
                vars.push(Ident::Local(n, id));
            }
        });
        if !valid || vars.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        let mut values = Vec::new();
        for var in vars {
            out.push(Pat::PVar(Mut::Shared, var.clone()));
            values.push(tree(Ekind::EUnOp(
                Uop::OpDeref,
                Box::new(tree(Ekind::EVar(var))),
            )));
        }
        let (pat, result) = if out.len() == 1 {
            (out.pop()?, values.pop()?)
        } else {
            (
                Pat::PTuple(Box::new(list(out))),
                tree(Ekind::ETuple(Box::new(list(values)))),
            )
        };
        let stmt = Stmt::SLet(
            p.clone(),
            Opt::None,
            Box::new(Opt::Some(borrowed(x.clone()))),
        );
        let init = tree(Ekind::EBlock(Box::new(Blk::Body(
            Box::new(list(vec![stmt])),
            Box::new(Opt::Some(result)),
        ))));
        Some((pat, init))
    }
    fn block(&mut self, b: &mut Blk, tail_need: Need) {
        let Blk::Body(ss, tail) = b;
        each(ss, |s| match s {
            Stmt::SLet(p, annotation, x) => {
                if let Opt::Some(e) = x.as_mut() {
                    if let (Pat::PVar(Mut::Shared, Ident::Local(_, id)), Opt::None) =
                        (p as &Pat, &*annotation)
                    {
                        if let Some(original) = local(e).filter(|id| self.shared.contains(id)) {
                            if !self.facts.captures.contains(id) {
                                self.shared.insert(*id);
                                if self.roots.contains(&original) {
                                    self.roots.insert(*id);
                                }
                                return;
                            }
                        }
                        if let Ekind::EUnOp(Uop::OpDeref, base) = kind(e) {
                            if local(base).is_some_and(|i| {
                                self.shared.contains(&i)
                                    && matches!(self.facts.types.get(&i), Some(Ty::TyBox(_)))
                            }) && !self.facts.captures.contains(id)
                            {
                                // The binding was T from Box<T>; in a borrowed arm it becomes &T.
                                *e = borrowed(tree(Ekind::EUnOp(
                                    Uop::OpDeref,
                                    Box::new(tree(Ekind::EUnOp(Uop::OpDeref, base.clone()))),
                                )));
                                self.shared.insert(*id);
                                return;
                            }
                        }
                        let local_closure = match kind(e) {
                            Ekind::EClosure(..) => true,
                            Ekind::ERcNew(path, _) => allocation_is_builtin(path, self.c),
                            _ => false,
                        };
                        if self.called_only.contains(id) && local_closure {
                            let old = self.local_closure;
                            self.local_closure = true;
                            self.adapt(e, Need::Value);
                            self.local_closure = old;
                            return;
                        }
                    }
                    if matches!(annotation, Opt::None) {
                        if let Some((pat, init)) = self.copy_projection(p, e) {
                            *p = pat;
                            *e = init;
                            return;
                        }
                    }
                    // Borrowed destructuring propagates to each field. Mutable locals
                    // retain their original value type for every subsequent assignment.
                    if binding(p).is_some_and(|(_, id)| self.facts.captures.contains(&id))
                        && local(e).is_some_and(|id| self.shared.contains(&id))
                    {
                        self.costly = true;
                    }
                    if binding(p).is_none() && local(e).is_some_and(|id| self.shared.contains(&id))
                    {
                        if pattern_has_ref(p) || matches!(annotation, Opt::Some(_)) {
                            self.safe = false;
                        }
                        self.shared.extend(ids(p));
                    } else {
                        // A mutable or annotated binding must store an owned value.
                        // Charging its materialization preserves transfers exposed by LastUse.
                        self.adapt(e, Need::Consume);
                    }
                }
            }
            Stmt::SExpr(e, _) => self.adapt(e, Need::Value),
            Stmt::SReturn(x) => {
                if let Opt::Some(e) = x.as_mut() {
                    self.adapt(e, Need::Return);
                }
            }
            _ => (),
        });
        if let Opt::Some(e) = tail.as_mut() {
            self.adapt(e, tail_need);
        }
    }
}
fn pattern_has_ref(p: &Pat) -> bool {
    let mut yes = false;
    pat_each(&mut p.clone(), &mut |p| {
        if matches!(p, Pat::PRef(..) | Pat::PAt(..) | Pat::PVar(Mut::Mut, _)) {
            yes = true;
        }
    });
    yes
}
struct BorrowBody {
    facts: BodyFacts,
    called_only: BTreeSet<u64>,
}
impl BorrowBody {
    fn new(f: &FnDecl, c: &Context) -> Self {
        let facts = BodyFacts::new(f, c);
        let FnDecl::FnDecl(_, _, _, b) = f;
        let mut mentions = BTreeMap::<u64, usize>::new();
        let mut calls = BTreeMap::<u64, usize>::new();
        inspect(&tree(Ekind::EBlock(b.clone())), |e| {
            if let Some(i) = local(e) {
                *mentions.entry(i).or_default() += 1;
            }
            if let Ekind::ECall(f, ..) = kind(e) {
                if let Some(i) = local(f) {
                    *calls.entry(i).or_default() += 1;
                }
            }
        });
        let called_only = calls
            .into_iter()
            .filter_map(|(i, n)| {
                (mentions.get(&i) == Some(&n) && !facts.captures.contains(&i)).then_some(i)
            })
            .collect();
        Self { facts, called_only }
    }
}
fn transform(
    f: &mut FnDecl,
    c: &Context,
    body: &BorrowBody,
    selected: &BTreeSet<usize>,
    modes: &Modes,
    names: &BTreeMap<String, Vec<u64>>,
    policy: (bool, bool),
) -> bool {
    let (prefer, check_parameters) = policy;
    if c.shadowed_type(f) || format_captures(f) {
        return selected.is_empty();
    }
    let facts = &body.facts;
    let FnDecl::FnDecl(_, _, sig, b) = f;
    let FnSig::FnSig(_, _, args, _, _) = sig;
    let roots: BTreeSet<_> = vec(args.clone())
        .iter()
        .enumerate()
        .filter(|(i, _)| selected.contains(i))
        .filter_map(|(_, (p, _))| binding(p).map(|(_, id)| id))
        .collect();
    let mut r = Rewrite {
        c,
        facts,
        trial_matches: true,
        local_closure: false,
        called_only: &body.called_only,
        shared: roots.clone(),
        roots,
        generic_clone: c.transparent_params(sig),
        generic_copy: c.parameters(sig, "Copy"),
        modes,
        names,
        prefer,
        safe: true,
        costly: false,
        materialized: Vec::new(),
    };
    r.block(b, Need::Return);
    let FnSig::FnSig(_, _, args, _, _) = sig;
    let mut i = 0;
    each(args, |(_, t)| {
        if selected.contains(&i) {
            *t = Ty::TyRef(Opt::None, Mut::Shared, Box::new(t.clone()));
        }
        i += 1;
    });
    r.safe && !(check_parameters && r.costly && prefer)
}
pub fn borrow(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &Index,
    prefer: bool,
    preserve_api: bool,
) -> Result<usize, String> {
    let (modes, functions) = solve(mods, s, index, prefer);
    rewrite(mods, s, index, modes, functions, preserve_api, prefer)
}

type Bodies = BTreeMap<String, (String, FnDecl, BorrowBody)>;
// Try candidates on detached bodies until every call agrees with the chosen modes.
fn forwards(f: &FnDecl, c: &Context) -> bool {
    let FnDecl::FnDecl(_, _, FnSig::FnSig(_, _, params, _, _), body) = f;
    let Blk::Body(ss, tail) = body.as_ref();
    let Opt::Some(call) = tail.as_ref() else {
        return false;
    };
    let Ekind::ECall(fun, _, args) = kind(call) else {
        return false;
    };
    let Some(target) = c.index.function(c.module, fun, c.symbols) else {
        return false;
    };
    let FnSig::FnSig(_, _, other, _, _) = &c.index.funcs[&target];
    let actuals = vec(*args.clone());
    let params = vec(params.clone());
    let other = vec(other.clone());
    let mut borrowed = false;
    if ss.clone().pop().is_some() || params.len() != actuals.len() || params.len() != other.len() {
        return false;
    }
    for (((pat, ty), arg), (_, formal)) in params.iter().zip(&actuals).zip(&other) {
        let Some((_, id)) = binding(pat) else {
            return false;
        };
        let (value, expected) = match (kind(arg), formal) {
            (Ekind::EBorrow(Mut::Shared, x), Ty::TyRef(_, Mut::Shared, inner)) => {
                borrowed = true;
                (x.as_ref(), inner.as_ref())
            }
            _ => (arg, formal),
        };
        let text = |t: &Ty| vec(rustlight::printer::type_text(c.symbols.table(), t.clone()));
        if local(value) != Some(id) || text(ty) != text(expected) {
            return false;
        }
    }
    borrowed
}
fn solve(mods: &mut Modules, s: &Symbols, index: &Index, prefer: bool) -> (Modes, Bodies) {
    let mut modes = Modes::new();
    let mut functions = BTreeMap::new();
    let empty = BTreeMap::new();
    scopes(mods, s, |m, items| {
        for item in vec(items.clone()) {
            if let Item::IFn(f) = item {
                let FnDecl::FnDecl(_, _, FnSig::FnSig(n, _, args, _, _), _) = &f;
                let key = qname(m, s.name(*n));
                let c = Context {
                    module: m,
                    index,
                    symbols: s,
                };
                let FnDecl::FnDecl(_, _, sig, _) = &f;
                let copy_params = c.parameters(sig, "Copy");
                let named = !c.shadowed_type(&f)
                    && !forwards(&f, &c)
                    && !format_captures(&f)
                    && vec(args.clone()).iter().all(|(p, _)| binding(p).is_some());
                let mut inspected = BTreeSet::new();
                let FnDecl::FnDecl(_, _, _, body) = &f;
                inspect(&tree(Ekind::EBlock(body.clone())), |e| {
                    if let Ekind::EMatch(x, _) = kind(e) {
                        if let Some(id) = local(x) {
                            inspected.insert(id);
                        }
                    }
                    if let Ekind::EBlock(b) = kind(e) {
                        let Blk::Body(stmts, _) = b.as_ref();
                        for stmt in vec(*stmts.clone()) {
                            if let Stmt::SLet(p, _, init) = stmt {
                                if matches!(p, Pat::PCtor(..) | Pat::PStruct(..)) {
                                    if let Opt::Some(x) = init.as_ref() {
                                        if let Some(id) = local(x) {
                                            inspected.insert(id);
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
                let positions = vec(args.clone())
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (p, t))| {
                        (named
                            && binding(p).is_some()
                            && matches!(
                                c.underlying(t),
                                Ty::TyAdt(..) | Ty::TyBox(_) | Ty::TyBigInt | Ty::TyTuple(_)
                            )
                            && (!c.small_copy(t, &copy_params)
                                || (matches!(t, Ty::TyAdt(..))
                                    && binding(p).is_some_and(|(_, id)| inspected.contains(&id)))))
                        .then_some(i)
                    })
                    .collect();
                modes.insert(key.clone(), positions);
                let summary = BorrowBody::new(&f, &c);
                functions.insert(key, (m.to_owned(), f, summary));
            }
        }
    });
    loop {
        let mut next = modes.clone();
        for (key, (m, f, summary)) in &functions {
            let c = Context {
                module: m,
                index,
                symbols: s,
            };
            let mut accepted = BTreeSet::new();
            for position in &modes[key] {
                accepted.insert(*position);
                if !transform(
                    &mut f.clone(),
                    &c,
                    summary,
                    &accepted,
                    &modes,
                    &empty,
                    (prefer, true),
                ) {
                    accepted.remove(position);
                }
            }
            next.insert(key.clone(), accepted);
        }
        if next == modes {
            break;
        }
        modes = next;
    }
    modes.retain(|_, v| !v.is_empty());
    (modes, functions)
}
/// Identify consumers that cannot be retyped by R-Call. Only a direct
/// callee is exempt. Taking a function value fixes its original signature.
fn fixed_signatures(mods: &mut Modules, index: &Index, s: &Symbols) -> BTreeSet<String> {
    struct Scan<'a, 'b> {
        c: Context<'a>,
        fixed: &'b mut BTreeSet<String>,
        frozen: bool,
    }
    impl Visit for Scan<'_, '_> {
        fn function(&mut self, f: &mut FnDecl) {
            let prior = self.frozen;
            self.frozen |= self.c.shadowed_type(f) || format_captures(f);
            let FnDecl::FnDecl(_, _, _, b) = f;
            self.block(b);
            self.frozen = prior;
        }
        fn expr(&mut self, e: &mut Expr) {
            if !self.frozen {
                if let Ekind::ECall(f, _, args) = node(e) {
                    if self
                        .c
                        .index
                        .function(self.c.module, f, self.c.symbols)
                        .is_some()
                    {
                        each(args, |a| self.expr(a));
                        return;
                    }
                }
            }
            if let Some(k) = self.c.index.function(self.c.module, e, self.c.symbols) {
                self.fixed.insert(k);
            }
            expressions(self, e);
        }
    }
    let mut fixed = index.fixed_entries.clone();
    scopes(mods, s, |m, items| {
        let mut scan = Scan {
            c: Context {
                module: m,
                index,
                symbols: s,
            },
            fixed: &mut fixed,
            frozen: false,
        };
        for mut item in vec(items.clone()) {
            scan.frozen = false;
            while let Item::IAttributed(_, inner) = item {
                item = *inner;
                scan.frozen = true;
            }
            match &mut item {
                Item::IFn(f) => scan.function(f),
                Item::IImpl(_, _, _, _, _, fs) => impl_methods(fs, |f| scan.function(f)),
                Item::IConst(_, _, _, e) => {
                    scan.frozen = true;
                    scan.expr(e);
                }
                _ => (),
            }
        }
    });
    fixed
}
fn rewrite(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &Index,
    modes: Modes,
    functions: Bodies,
    preserve_api: bool,
    prefer: bool,
) -> Result<usize, String> {
    let fixed = fixed_signatures(mods, index, s);
    let mut names = BTreeMap::new();
    for key in modes.keys() {
        let FnDecl::FnDecl(_, vis, _, _) = &functions[key].1;
        if !fixed.contains(key) && !preserve_api && (index.hol_values || !matches!(vis, Vis::Pub)) {
            continue;
        }
        let (module, base) = key.rsplit_once("::").unwrap();
        let mut path: Vec<_> = module.split("::").map(|v| s.intern(v)).collect();
        path.push(index.fresh(s, format!("{base}_borrowed")));
        names.insert(key.clone(), path);
    }
    let none = BTreeSet::new();
    let mut invalid = None;
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            index,
            symbols: s,
        };
        let mut output = Vec::new();
        for mut item in take(items) {
            if let Item::IFn(f) = &mut item {
                let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
                let key = qname(m, s.name(*n));
                let selected = modes.get(&key).unwrap_or(&none);
                if names.contains_key(&key) {
                    // Preserve public interfaces, function values, and opaque callers.
                    let mut wrapper = f.clone();
                    let FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, args, _, _), body) = &mut wrapper;
                    let mut actuals = Vec::new();
                    for (i, (p, _)) in vec(args.clone()).into_iter().enumerate() {
                        let Some((name, id)) = binding(&p) else {
                            unreachable!("wrapper requires named parameters")
                        };
                        let arg = tree(Ekind::EVar(Ident::Local(name, id)));
                        actuals.push(if selected.contains(&i) {
                            borrowed(arg)
                        } else {
                            arg
                        });
                    }
                    let tys = vec(gs.clone())
                        .into_iter()
                        .filter_map(|g| match g {
                            Gparam::GPType(n, _) => Some(Ty::TyVar(n)),
                            _ => None,
                        })
                        .collect();
                    let target = tree(Ekind::EPath(ast_path(names[&key].clone()), list(tys)));
                    **body = Blk::Body(
                        Box::new(List::nil()),
                        Box::new(Opt::Some(tree(Ekind::ECall(
                            Box::new(target),
                            List::nil(),
                            Box::new(list(actuals)),
                        )))),
                    );
                    output.push(Item::IFn(wrapper));
                }
                if !transform(
                    f,
                    &c,
                    &functions[&key].2,
                    selected,
                    &modes,
                    &names,
                    (prefer, false),
                ) {
                    invalid = Some(format!("inconsistent borrow decision for {key}"));
                }
                if let Some(p) = names.get(&key) {
                    let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
                    *n = *p.last().unwrap();
                    let FnDecl::FnDecl(_, vis, _, _) = f;
                    if preserve_api && matches!(vis, Vis::Pub) {
                        *vis = Vis::PubCrate;
                    }
                }
            }
            if preserve_api {
                output.push(item);
                continue;
            }
            // Methods and nested functions retain their own signatures.
            // Their direct calls to free functions still participate in R-Call.
            let mut adapt = |f: &mut FnDecl| {
                let body = BorrowBody::new(f, &c);
                if !transform(f, &c, &body, &none, &modes, &names, (prefer, false)) {
                    invalid = Some(format!("cannot adapt body in {m}"));
                }
            };
            struct Nested<F>(F);
            impl<F: FnMut(&mut FnDecl)> Visit for Nested<F> {
                fn function(&mut self, f: &mut FnDecl) {
                    (self.0)(f);
                    let FnDecl::FnDecl(_, _, _, b) = f;
                    self.block(b);
                }
            }
            let mut nested = Nested(&mut adapt);
            match &mut item {
                Item::IFn(FnDecl::FnDecl(_, _, _, b)) => nested.block(b),
                Item::IImpl(_, _, _, _, _, methods) => impl_methods(methods, |f| nested.function(f)),
                _ => (),
            }
            output.push(item);
        }
        *items = list(output);
    });
    if let Some(err) = invalid {
        return Err(err);
    }
    Ok(modes.values().map(BTreeSet::len).sum())
}
