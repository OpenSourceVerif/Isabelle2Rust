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
        if matches!(need, Need::Consume | Need::Return) {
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
                let positions =
                    target
                        .as_ref()
                        .and_then(|k| self.modes.get(k))
                        .filter(|selected| {
                            // A new argument loan lasts through all subsequent arguments.
                            // Keep the original entry when a later evaluation could move or mutate that place.
                            let mut later = BTreeSet::new();
                            for (i, arg) in vec(*args.clone()).iter().enumerate().rev() {
                                let place = clone_of(arg).unwrap_or(arg);
                                if selected.contains(&i) && !uses(place).is_disjoint(&later) {
                                    return false;
                                }
                                if !selected.contains(&i) || local(place).is_none() {
                                    later.extend(uses(arg));
                                }
                            }
                            true
                        });
                let mut i = 0;
                each(args, |arg| {
                    self.adapt(
                        arg,
                        if positions.is_some_and(|p| p.contains(&i)) {
                            Need::Shared
                        } else {
                            Need::Consume
                        },
                    );
                    i += 1;
                });
                if let Some(p) = positions
                    .and_then(|_| target.as_ref())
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
                    trial.shared.insert(id);
                    let mut candidate = tree(EMatch(x.clone(), arms.clone()));
                    trial.adapt(&mut candidate, need);
                    if trial.safe && (!self.prefer || !trial.costly) {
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
                self.implicit_borrow(a);
                self.implicit_borrow(b);
            }
            EIndex(a, b) => {
                self.implicit_borrow(a);
                self.adapt(b, Need::Value);
            }
            EBinOp(_, a, b) => {
                self.adapt(a, Need::Consume);
                self.adapt(b, Need::Consume);
            }
            ELit(_) | EVar(_) | EPath(..) | EAssocPath(..) | EPanic(_) => (),
        }
    }
    fn implicit_borrow(&mut self, e: &mut Expr) {
        if local(e).is_some_and(|id| self.shared.contains(&id)) {
            // Preserve the operator's operand type. Rust borrows this place itself.
            *e = tree(Ekind::EUnOp(Uop::OpDeref, Box::new(e.clone())));
        } else {
            self.adapt(e, Need::Value);
        }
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
    prefer: bool,
) -> bool {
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
    r.safe && !(r.costly && r.prefer)
}
pub fn borrow(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &Index,
    prefer: bool,
    preserve_api: bool,
) -> Result<usize, String> {
    let (modes, functions) = solve(mods, s, index, prefer);
    rewrite(mods, s, index, modes, functions, preserve_api)
}

type Bodies = BTreeMap<String, (String, FnDecl, BorrowBody)>;
// Try candidates on detached bodies until every call agrees with the chosen modes.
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
                let forwarded = index.funcs.contains_key(&format!("{key}_borrowed"));
                let named = !c.shadowed_type(&f)
                    && !format_captures(&f)
                    && !forwarded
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
                    prefer,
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
fn rewrite(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &Index,
    modes: Modes,
    functions: Bodies,
    preserve_api: bool,
) -> Result<usize, String> {
    let mut names = BTreeMap::new();
    for key in modes.keys() {
        let (module, base) = key.rsplit_once("::").unwrap();
        let mut name = format!("{base}_borrowed");
        while s.names.contains(&name) {
            name.push('_');
        }
        let mut path: Vec<_> = module.split("::").map(|v| s.intern(v)).collect();
        path.push(s.intern(&name));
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
                if !selected.is_empty() {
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
                if !transform(f, &c, &functions[&key].2, selected, &modes, &names, false) {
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
            output.push(item);
        }
        *items = list(output);
    });
    if let Some(err) = invalid {
        return Err(err);
    }
    Ok(modes.values().map(BTreeSet::len).sum())
}
