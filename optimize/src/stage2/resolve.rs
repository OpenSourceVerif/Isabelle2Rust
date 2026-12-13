use super::{package::*, tree::*};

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
                if let Opt::Some(x) = no.as_mut() { self.expr(x); }
            }
            Ekind::EIfLetChain(clauses, yes, no) => {
                let outer = self.vars.clone();
                each(clauses, |(p, x)| {
                    self.expr(x);
                    if let Opt::Some(p) = p { self.pattern(p); }
                });
                self.block(yes);
                self.vars = outer;
                if let Opt::Some(x) = no.as_mut() { self.expr(x); }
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

pub struct Context<'a> {
    pub index: &'a Index,
    pub symbols: &'a Symbols,
    pub module: &'a str,
}
impl Context<'_> {
    pub fn ty_name(&self, ty: &Ty) -> Option<String> {
        if let Ty::TyAdt(p, _) = ty {
            self.index.datatype(self.module, &written(p), self.symbols)
        } else {
            None
        }
    }
    fn standard_container(&self, path: &AstPath) -> bool {
        let parts = written(path);
        let names: Vec<_> = parts.iter().map(|id| self.symbols.name(*id)).collect();
        match names.as_slice() {
            ["", "std", "string", "String"] | ["", "std", "vec", "Vec"] => true,
            ["std", "string", "String"] | ["std", "vec", "Vec"] => {
                self.index.unshadowed(self.module, "std")
            }
            [name @ ("Vec" | "String")] => self.index.unshadowed(self.module, name),
            _ => false,
        }
    }
    /// Stage-1 type parameters range over HOL values. A known user-defined
    /// Clone (also inside a derived aggregate) may change the represented value.
    pub fn transparent_clone(&self, t: &Ty, generics: &BTreeSet<u64>) -> bool {
        fn check(c: &Context, t: &Ty, params: &BTreeSet<u64>, seen: &mut BTreeSet<String>) -> bool {
            if generic_id(t).is_some_and(|n| params.contains(&n)) {
                return true;
            }
            match t {
                Ty::TyAdt(p, args) => {
                    if c.ty_name(t)
                        .is_some_and(|k| c.index.trivial_copy.contains(&k))
                    {
                        return true;
                    }
                    if !vec(*args.clone()).iter().all(|t| check(c, t, params, seen)) {
                        return false;
                    }
                    let Some(k) = c.ty_name(t) else {
                        return c.standard_container(p);
                    };
                    if c.index.custom_clone.contains(&k) || c.index.drops.contains(&k) {
                        return false;
                    }
                    if !seen.insert(k.clone()) {
                        return true;
                    }
                    let d = &c.index.data[&k];
                    let inner = Context {
                        module: &d.module,
                        ..*c
                    };
                    let params = d.params.iter().copied().collect();
                    let safe = if let Some(t) = &d.alias {
                        check(&inner, t, &params, seen)
                    } else {
                        d.clone
                            && d.fields.iter().all(|(_, f)| {
                                field_types(f)
                                    .iter()
                                    .all(|t| check(&inner, t, &params, seen))
                            })
                    };
                    seen.remove(&k);
                    safe
                }
                Ty::TyBox(x) | Ty::TyArray(x, _) => check(c, x, params, seen),
                Ty::TyTuple(xs) => vec(*xs.clone()).iter().all(|x| check(c, x, params, seen)),
                Ty::TyInfer | Ty::TySelf | Ty::TyVar(_) => false,
                _ => true,
            }
        }
        check(self, t, generics, &mut BTreeSet::new())
    }
    pub fn is_copy(&self, ty: &Ty, params: &BTreeSet<u64>) -> bool {
        if generic_id(ty).is_some_and(|n| params.contains(&n)) {
            return true;
        }
        match ty {
            Ty::TyUnit
            | Ty::TyBool
            | Ty::TyInt(_)
            | Ty::TyRef(_, Mut::Shared, _)
            | Ty::TyPhantom(_) => true,
            Ty::TyArray(t, _) => self.is_copy(t, params),
            Ty::TyTuple(ts) => vec(*ts.clone()).iter().all(|t| self.is_copy(t, params)),
            Ty::TyAdt(_, ts) => self.ty_name(ty).is_some_and(|k| {
                self.index.trivial_copy.contains(&k)
                    || (self.index.data[&k].copy
                        && vec(*ts.clone()).iter().all(|t| self.is_copy(t, params)))
            }),
            _ => false,
        }
    }
    pub fn small_copy(&self, t: &Ty, params: &BTreeSet<u64>) -> bool {
        fn words(
            c: &Context,
            t: &Ty,
            params: &BTreeSet<u64>,
            visiting: &mut BTreeSet<String>,
        ) -> Option<usize> {
            use rustlight::RL_Types::IntTy;
            if generic_id(t).is_some_and(|i| params.contains(&i)) {
                return Some(1);
            }
            match t {
                Ty::TyUnit | Ty::TyPhantom(_) => Some(0),
                Ty::TyInt(IntTy::I128 | IntTy::U128) => Some(2),
                Ty::TyBool | Ty::TyInt(_) | Ty::TyRef(..) => Some(1),
                Ty::TyTuple(ts) => vec(*ts.clone())
                    .iter()
                    .try_fold(0usize, |a, t| a.checked_add(words(c, t, params, visiting)?)),
                Ty::TyArray(t, n) => {
                    words(c, t, params, visiting)?.checked_mul(usize::try_from(n).ok()?)
                }
                Ty::TyAdt(_, args) => {
                    let k = c.ty_name(t)?;
                    if !visiting.insert(k.clone()) {
                        return None;
                    }
                    let d = &c.index.data[&k];
                    let sub = d.params.iter().copied().zip(vec(*args.clone())).collect();
                    let dc = Context {
                        module: &d.module,
                        ..*c
                    };
                    let mut max = 0;
                    for (_, fs) in &d.fields {
                        let w = field_types(fs).iter().try_fold(0usize, |n, t| {
                            n.checked_add(words(
                                c,
                                &subst(&dc.canonical(t), &sub),
                                params,
                                visiting,
                            )?)
                        })?;
                        max = max.max(w);
                    }
                    visiting.remove(&k);
                    max.checked_add(usize::from(d.fields.len() > 1))
                }
                _ => None,
            }
        }
        let t = self.underlying(t);
        self.is_copy(&t, params)
            && words(self, &t, params, &mut BTreeSet::new()).is_some_and(|w| w <= 2)
    }
    pub fn parameters(&self, sig: &FnSig, required: &str) -> BTreeSet<u64> {
        let FnSig::FnSig(_, gs, _, _, ws) = sig;
        let mut result = BTreeSet::new();
        let has = |bs: List<Bound>| {
            vec(bs).into_iter().any(|b|matches!(b,Bound::BTrait(p,_) if vec(p.clone()).last().is_some_and(|&i|self.symbols.name(i)==required)))
        };
        for g in vec(gs.clone()) {
            if let Gparam::GPType(n, b) = g {
                if has(b) {
                    result.insert(n);
                }
            }
        }
        for w in vec(ws.clone()) {
            if let Wpred::WType(t, b) = w {
                if has(b) {
                    if let Some(n) = generic_id(&t) {
                        result.insert(n);
                    }
                }
            }
        }
        result
    }
    pub fn canonical(&self, t: &Ty) -> Ty {
        let mut t = t.clone();
        if let Ty::TyContainer(path, kind, arg) = t {
            use rustlight::RL_Types::ContainerKind;
            let ids = vec(path);
            let arg = Box::new(self.canonical(&arg));
            if standard_container_path(&ids, self) {
                return match kind {
                    ContainerKind::CBox => Ty::TyBox(arg),
                    ContainerKind::CRc => Ty::TyRc(arg),
                    ContainerKind::CPhantom => Ty::TyPhantom(arg),
                };
            }
            t = Ty::TyAdt(ast_path(ids), Box::new(list(vec![*arg])));
        }
        if let Ty::TyAdt(p, _) = &mut t {
            if let Some(full) = self.index.datatype(self.module, &written(p), self.symbols) {
                let ids: Option<Vec<_>> = full
                    .split("::")
                    .map(|n| {
                        self.symbols
                            .names
                            .iter()
                            .position(|v| v == n)
                            .map(|i| i as u64)
                    })
                    .collect();
                if let Some(ids) = ids {
                    *p = ast_path(ids);
                }
            }
        }
        type_children(&mut t, |v| *v = self.canonical(v));
        t
    }
    pub fn underlying(&self, t: &Ty) -> Ty {
        let mut current = self.canonical(t);
        let mut seen = BTreeSet::new();
        while let Some(k) = self.ty_name(&current) {
            if !seen.insert(k.clone()) {
                break;
            }
            let data = &self.index.data[&k];
            let Some(a) = &data.alias else { break };
            let Ty::TyAdt(_, args) = &current else { break };
            let sub = data
                .params
                .iter()
                .copied()
                .zip(vec(*args.clone()))
                .collect();
            current = subst(
                &Context {
                    module: &data.module,
                    ..*self
                }
                .canonical(a),
                &sub,
            );
        }
        current
    }
    pub fn call_type(
        &self,
        e: &Expr,
        ts: &List<Ty>,
        args: &List<Expr>,
        types: &Types,
    ) -> Option<Ty> {
        let name = self.index.function(self.module, e, self.symbols)?;
        let FnSig::FnSig(_, gs, formal, r, _) = self.index.funcs.get(&name)?;
        let Opt::Some(r) = r else {
            return Some(Ty::TyUnit);
        };
        let m = name.rsplit_once("::")?.0;
        let dc = Context { module: m, ..*self };
        let generic: Vec<_> = vec(gs.clone())
            .into_iter()
            .filter_map(|g| match g {
                Gparam::GPType(n, _) => Some(n),
                _ => None,
            })
            .collect();
        if generic.is_empty() {
            return Some(dc.underlying(r));
        }
        let keys = generic.iter().copied().collect();
        let mut sub = BTreeMap::new();
        for ((_, p), a) in vec(formal.clone()).iter().zip(vec(args.clone())) {
            if let Some(t) = infer(&a, types, self) {
                super::copy::unify(p, &t, &keys, &mut sub);
            }
        }
        let explicit = match kind(e) {
            Ekind::EPath(_, xs) if xs.clone().pop().is_some() => xs,
            _ => ts,
        };
        sub.extend(generic.iter().copied().zip(vec(explicit.clone())));
        if generic.iter().any(|n| !sub.contains_key(n)) {
            return None;
        }
        Some(subst(&dc.underlying(r), &sub))
    }
}
pub type Types = BTreeMap<u64, Ty>;
pub(super) fn allocation_is_builtin(path: &Opt<List<u64>>, c: &Context) -> bool {
    let Opt::Some(path) = path else {
        return true;
    };
    let mut ids = vec(path.clone());
    ids.pop();
    standard_container_path(&ids, c)
}

fn standard_container_path(ids: &[u64], c: &Context) -> bool {
    let names: Vec<_> = ids.iter().map(|id| c.symbols.name(*id)).collect();
    match names.as_slice() {
        ["", "std", ..] => true,
        ["std", ..] => c.index.unshadowed(c.module, "std"),
        [name @ ("Box" | "Rc" | "PhantomData")] => {
            let standard = match *name {
                "Box" => "crate::std::boxed::Box",
                "Rc" => "crate::std::rc::Rc",
                _ => "crate::std::marker::PhantomData",
            };
            !c.index.data.contains_key(&qname(c.module, name))
                && ((*name == "Box" && c.index.unshadowed(c.module, name))
                    || c.index.imports_standard_type(c.module, name, standard))
        }
        _ => false,
    }
}

pub fn infer(e: &Expr, types: &Types, c: &Context) -> Option<Ty> {
    use Ekind::*;
    if let Some(id) = local(e) {
        return types.get(&id).cloned();
    }
    if let Some(x) = clone_of(e) {
        return infer(x, types, c).and_then(|t| {
            if matches!(t, Ty::TyRef(..)) {
                None
            } else {
                Some(t)
            }
        });
    }
    match kind(e) {
        ELit(Lit::LBool(_)) => Some(Ty::TyBool),
        ELit(Lit::LInt(_, Opt::Some(i))) => Some(Ty::TyInt(i.clone())),
        EBorrow(m, x) => Some(Ty::TyRef(
            Opt::None,
            m.clone(),
            Box::new(infer(x, types, c)?),
        )),
        EUnOp(Uop::OpDeref, x) => match infer(x, types, c)? {
            Ty::TyBox(t) | Ty::TyRef(_, _, t) => Some(*t),
            _ => None,
        },
        EIdentity(_, tys, x) => vec(tys.clone())
            .first()
            .map(|t| c.canonical(t))
            .or_else(|| infer(x, types, c)),
        EBinOp(op, a, b) => match op {
            Bop::OpEq
            | Bop::OpNe
            | Bop::OpLt
            | Bop::OpLe
            | Bop::OpGt
            | Bop::OpGe
            | Bop::OpAnd
            | Bop::OpOr => Some(Ty::TyBool),
            _ => {
                let a = infer(a, types, c)?;
                let b = infer(b, types, c)?;
                if matches!(
                    (&a, &b),
                    (Ty::TyInt(_), Ty::TyInt(_)) | (Ty::TyBigInt, Ty::TyBigInt)
                ) {
                    Some(a)
                } else {
                    None
                }
            }
        },
        EArray(xs) => {
            let xs = vec(*xs.clone());
            Some(Ty::TyArray(
                Box::new(infer(xs.first()?, types, c)?),
                xs.len().into(),
            ))
        }
        ECast(_, t) => Some(c.canonical(t)),
        EBoxNew(p, x) if allocation_is_builtin(p, c) => Some(Ty::TyBox(Box::new(infer(x, types, c)?))),
        ERcNew(p, x) if allocation_is_builtin(p, c) => Some(Ty::TyRc(Box::new(infer(x, types, c)?))),
        ETuple(xs) => Some(Ty::TyTuple(Box::new(list(
            vec(*xs.clone())
                .iter()
                .map(|x| infer(x, types, c))
                .collect::<Option<Vec<_>>>()?,
        )))),
        ECall(f, ts, args) => c
            .call_type(f, ts, args, types)
            .or_else(|| ctor_type(&path(f)?, ts, Some(args), None, types, c)),
        ECtor(p, ts, xs) => ctor_type(&written(p), ts, Some(xs), None, types, c),
        EStruct(p, ts, fs) => ctor_type(&written(p), ts, None, Some(fs), types, c),
        EPath(p, ts) => ctor_type(&written(p), ts, None, None, types, c),
        EAssocPath(owner, ts, member) => {
            let mut parts = written(owner);
            parts.push(*member);
            ctor_type(&parts, ts, None, None, types, c)
        }
        EBlock(b) => {
            let Blk::Body(_, tail) = b.as_ref();
            if let Opt::Some(t) = tail.as_ref() {
                infer(t, types, c)
            } else {
                Some(Ty::TyUnit)
            }
        }
        _ => None,
    }
}
fn ctor_type(
    p: &[u64],
    ts: &List<Ty>,
    args: Option<&List<Expr>>,
    named: Option<&List<(u64, Expr)>>,
    types: &Types,
    c: &Context,
) -> Option<Ty> {
    let (last, prefix) = p.split_last()?;
    let typ = if c.index.datatype(c.module, p, c.symbols).is_some() {
        p
    } else {
        prefix
    };
    let d = c
        .index
        .data
        .get(&c.index.datatype(c.module, typ, c.symbols)?)?;
    let fields = &d.fields.iter().find(|(n, _)| n == last)?.1;
    let mut actual = vec(ts.clone());
    if actual.is_empty() && !d.params.is_empty() {
        let params = d.params.iter().copied().collect();
        let mut sub = BTreeMap::new();
        let dc = Context {
            module: &d.module,
            ..*c
        };
        let mut collect = |formal: &Ty, value: &Expr| {
            if let Some(t) = infer(value, types, c) {
                super::copy::unify(&dc.canonical(formal), &t, &params, &mut sub);
            }
        };
        if let Some(xs) = args {
            for (ft, x) in field_types(fields).iter().zip(vec(xs.clone())) {
                collect(ft, &x);
            }
        }
        if let (Some(xs), Fields::FNamed(fs)) = (named, fields) {
            let fs: BTreeMap<_, _> = vec(fs.clone()).into_iter().map(|(_, pair)| pair).collect();
            for (n, x) in vec(xs.clone()) {
                collect(fs.get(&n)?, &x);
            }
        }
        actual = d
            .params
            .iter()
            .map(|n| sub.get(n).cloned())
            .collect::<Option<_>>()?;
    }
    (actual.len() == d.params.len())
        .then(|| c.canonical(&Ty::TyAdt(ast_path(typ.to_vec()), Box::new(list(actual)))))
}
pub fn pattern_types(p: &Pat, ty: &Ty, types: &mut Types, c: &Context) {
    let (t, by_ref) = if let Ty::TyRef(_, _, t) = ty {
        (t.as_ref(), true)
    } else {
        (ty, false)
    };
    let bind = |v: &Ty| {
        if by_ref {
            Ty::TyRef(Opt::None, Mut::Shared, Box::new(v.clone()))
        } else {
            v.clone()
        }
    };
    match p {
        Pat::PVar(_, Ident::Local(_, id)) => {
            types.insert(*id, ty.clone());
        }
        Pat::PAt(_, Ident::Local(_, id), inner) => {
            types.insert(*id, ty.clone());
            pattern_types(inner, ty, types, c);
        }
        Pat::PTuple(ps) => {
            if let Ty::TyTuple(ts) = t {
                for (p, t) in vec(*ps.clone()).iter().zip(vec(*ts.clone())) {
                    pattern_types(p, &bind(&t), types, c);
                }
            }
        }
        Pat::PCtor(path, _) | Pat::PStruct(path, _, _) => {
            let Some(data) = c.ty_name(t).and_then(|k| c.index.data.get(&k)) else {
                return;
            };
            let variant = written(path).last().copied();
            let Some((_, fields)) = data.fields.iter().find(|(n, _)| Some(*n) == variant) else {
                return;
            };
            let Ty::TyAdt(_, args) = t else { return };
            let args = vec(*args.clone());
            if args.len() != data.params.len() {
                return;
            }
            let sub: BTreeMap<_, _> = data.params.iter().copied().zip(args).collect();
            let dc = Context {
                module: &data.module,
                ..*c
            };
            let ft = |t: &Ty| bind(&subst(&dc.canonical(t), &sub));
            match p {
                Pat::PCtor(_, args) => {
                    let Opt::Some(ps) = args.as_ref() else { return };
                    for (p, t) in vec(ps.clone()).iter().zip(field_types(fields)) {
                        pattern_types(p, &ft(&t), types, c);
                    }
                }
                Pat::PStruct(_, ps, _) => {
                    if let Fields::FNamed(fs) = fields {
                        let fs: BTreeMap<_, _> =
                            vec(fs.clone()).into_iter().map(|(_, pair)| pair).collect();
                        for (n, p) in vec(*ps.clone()) {
                            if let Some(t) = fs.get(&n) {
                                pattern_types(&p, &ft(t), types, c);
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        Pat::PRef(_, p) if by_ref => pattern_types(p, t, types, c),
        Pat::POr(ps) => {
            for p in vec(*ps.clone()) {
                pattern_types(&p, ty, types, c);
            }
        }
        _ => (),
    }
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
                        self.facts.protected.extend(uses(f))
                    }
                    Ekind::EMethod(x, n, _, _, _) if *n != 0 => {
                        self.facts.protected.extend(uses(x))
                    }
                    Ekind::EIfLet(p,x,_,_) => {
                        if let Some(t) = infer(x, &self.facts.types, self.c) {
                            pattern_types(p, &t, &mut self.facts.types, self.c);
                        }
                    }
                    Ekind::EIfLetChain(cs,_,_) => {
                        for (p, x) in vec(*cs.clone()) {
                            if let (Opt::Some(p), Some(t)) = (p, infer(&x, &self.facts.types, self.c)) {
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
