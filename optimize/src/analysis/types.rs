use super::index::*;
use crate::{frontend::*, transform::*};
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
    pub(super) fn standard_container(&self, path: &AstPath) -> bool {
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
    /// Before canonicalization an unqualified T may name either a parameter
    /// or an item. Do not infer ownership from the item when T shadows it.
    pub fn shadowed_type(&self, FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, ..), _): &FnDecl) -> bool {
        vec(gs.clone()).iter().any(|g| {
            matches!(g,Gparam::GPType(n,_) if
            self.index.datatype(self.module,&[*n],self.symbols).is_some()
            || matches!(self.symbols.name(*n),"Vec"|"Box"|"String"|"Rc"|"PhantomData"))
        })
    }
    /// Outside closed exports, only checked specializations grant this evidence.
    pub fn transparent_params(&self, sig: &FnSig) -> BTreeSet<u64> {
        let FnSig::FnSig(n, ..) = sig;
        if self.index.hol_values {
            return self.parameters(sig, "Clone");
        }
        self.index
            .specialized
            .get(&qname(self.module, self.symbols.name(*n)))
            .cloned()
            .unwrap_or_default()
    }
    /// A user-defined Clone can change the represented value, even with Copy.
    pub fn transparent_clone(&self, t: &Ty, generics: &BTreeSet<u64>) -> bool {
        fn check(
            c: &Context,
            t: &Ty,
            params: &BTreeSet<u64>,
            seen: &mut BTreeSet<String>,
            boxed: bool,
        ) -> bool {
            // Fields and aliases retain the parser's original container syntax.
            if let Ty::TyContainer(p, rustlight::ast::ContainerKind::CBox, x) = t {
                // Preserve the bootstrap value contract for boxed AST fields.
                // Do not generalize it to arbitrary containers or public lists.
                if c.index.preserve_api
                    && c.index.bootstrap_runtime
                    && vec(p.clone())
                        .iter()
                        .map(|&i| c.symbols.name(i))
                        .eq(["Box"])
                    && c.index.bigint_prelude(c.module)
                {
                    return check(c, x, params, seen, true);
                }
            }
            if matches!(t, Ty::TyContainer(..)) {
                return check(c, &c.canonical(t), params, seen, boxed);
            }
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
                    if boxed
                        && c.index
                            .resolve(c.module, &written(p), c.symbols, |k| {
                                k == "crate::Bytes::List"
                            })
                            .is_some()
                    {
                        return true;
                    }
                    if !vec(*args.clone())
                        .iter()
                        .all(|t| check(c, t, params, seen, boxed))
                    {
                        return false;
                    }
                    let Some(k) = c.ty_name(t) else {
                        return c.standard_container(p) || c.index.hol_values;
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
                        check(&inner, t, &params, seen, boxed)
                    } else {
                        d.clone
                            && d.fields.iter().all(|(_, f)| {
                                field_types(f)
                                    .iter()
                                    .all(|t| check(&inner, t, &params, seen, boxed))
                            })
                    };
                    seen.remove(&k);
                    safe
                }
                Ty::TyBox(x) | Ty::TyArray(x, _) => check(c, x, params, seen, boxed),
                Ty::TyTuple(xs) => vec(*xs.clone())
                    .iter()
                    .all(|x| check(c, x, params, seen, boxed)),
                Ty::TyRc(t)
                    if c.index.observe_rc
                        || (c.index.unwrap_rc && !matches!(t.as_ref(), Ty::TyDynFn(..))) =>
                {
                    false
                }
                Ty::TyInfer | Ty::TySelf | Ty::TyVar(_) => c.index.hol_values,
                _ => true,
            }
        }
        check(self, t, generics, &mut BTreeSet::new(), false)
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
            use rustlight::ast::IntTy;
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
            vec(bs).into_iter().any(|b|matches!(b,Bound::BTrait(p,_) if self.index.standard_trait(self.module,&vec(p.clone()),self.symbols,required)))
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
            use rustlight::ast::ContainerKind;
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
                let ids: Option<Vec<_>> = full.split("::").map(|n| self.symbols.id(n)).collect();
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
    /// Interpret formal types at the declaration and actual types at the
    /// call. In particular, an alias can permute or nest its parameters.
    pub fn infer_arguments(
        &self,
        e: &Expr,
        ts: &List<Ty>,
        args: &List<Expr>,
        types: &Types,
    ) -> Option<BTreeMap<u64, Ty>> {
        let key = self.index.function(self.module, e, self.symbols)?;
        let FnSig::FnSig(_, gs, formal, _, _) = self.index.funcs.get(&key)?;
        let dc = Context {
            module: key.rsplit_once("::")?.0,
            ..*self
        };
        let generic: Vec<_> = vec(gs.clone())
            .into_iter()
            .filter_map(|g| match g {
                Gparam::GPType(n, _) => Some(n),
                _ => None,
            })
            .collect();
        let params = generic.iter().copied().collect();
        let mut sub = BTreeMap::new();
        let explicit = match kind(e) {
            Ekind::EPath(_, xs) if xs.clone().pop().is_some() => xs,
            _ => ts,
        };
        for (n, t) in generic.into_iter().zip(vec(explicit.clone())) {
            if !matches!(t, Ty::TyInfer) {
                sub.insert(n, self.underlying(&t));
            }
        }
        for ((_, p), a) in vec(formal.clone()).iter().zip(vec(args.clone())) {
            if let Some(t) = infer(&a, types, self) {
                unify(&dc, p, self, &t, &params, &mut sub)?;
            }
        }
        Some(sub)
    }
    pub fn call_type(
        &self,
        e: &Expr,
        ts: &List<Ty>,
        args: &List<Expr>,
        types: &Types,
    ) -> Option<Ty> {
        let name = self.index.function(self.module, e, self.symbols)?;
        let FnSig::FnSig(_, gs, _, r, _) = self.index.funcs.get(&name)?;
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
        // Generic arguments irrelevant to the result need not be inferred.
        fn depends(t: &Ty, generic: &[u64]) -> bool {
            let mut found = generic_id(t).is_some_and(|id| generic.contains(&id));
            type_children(&mut t.clone(), |ch| found |= depends(ch, generic));
            found
        }
        if generic.is_empty() || (!self.index.preserve_api && !depends(r, &generic)) {
            return Some(dc.underlying(r));
        }
        let sub = self.infer_arguments(e, ts, args, types)?;
        if generic.iter().any(|n| !sub.contains_key(n)) {
            return None;
        }
        Some(subst(&dc.underlying(r), &sub))
    }
}
pub type Types = BTreeMap<u64, Ty>;
pub(crate) fn allocation_is_builtin(path: &Opt<List<u64>>, c: &Context) -> bool {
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
                && ((*name == "Box" && c.index.prelude_box(c.module))
                    || c.index.imports_standard_type(c.module, name, standard))
        }
        _ => false,
    }
}

fn imported_identity(f: &Expr, c: &Context) -> bool {
    let Some(p) = path(f) else { return false };
    let [id] = p.as_slice() else { return false };
    [
        "crate::::std::convert::identity",
        "crate::std::convert::identity",
    ]
    .iter()
    .any(|target| {
        c.index
            .imports_standard_type(c.module, c.symbols.name(*id), target)
    })
}

pub fn infer(e: &Expr, types: &Types, c: &Context) -> Option<Ty> {
    use Ekind::*;
    let same = |x: &Ty, y: &Ty| {
        let text = |t: &Ty| vec(rustlight::printer::type_text(c.symbols.table(), t.clone()));
        text(x) == text(y)
    };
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
        EUnOp(Uop::OpNot, x)
            if !c.index.preserve_api && matches!(infer(x, types, c), Some(Ty::TyBool)) =>
        {
            Some(Ty::TyBool)
        }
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
        EIf(_, yes, no) if !c.index.preserve_api => {
            let Blk::Body(_, tail) = yes.as_ref();
            let (Opt::Some(a), Opt::Some(b)) = (tail.as_ref(), no.as_ref()) else {
                return None;
            };
            let t = infer(a, types, c)?;
            same(&infer(b, types, c)?, &t).then_some(t)
        }
        EMatch(_, arms) if !c.index.preserve_api => {
            let mut results = vec(*arms.clone())
                .into_iter()
                .filter_map(|Arm::Arm(_, _, body)| {
                    (!matches!(kind(&body), EPanic(..))).then(|| infer(&body, types, c))
                });
            let t = results.next()??;
            results
                .all(|other| other.is_some_and(|u| same(&u, &t)))
                .then_some(t)
        }
        ETraitCall(tr, owner, n, _, _) if !c.index.preserve_api => {
            let key = c
                .index
                .resolve(c.module, &vec(tr.clone()), c.symbols, |k| {
                    c.index.trait_results.contains_key(k)
                })?;
            match c.index.trait_results[&key].get(n)? {
                Ty::TySelf => Some(c.canonical(owner)),
                t => Some(t.clone()),
            }
        }
        EArray(xs) => {
            let xs = vec(*xs.clone());
            Some(Ty::TyArray(
                Box::new(infer(xs.first()?, types, c)?),
                xs.len().into(),
            ))
        }
        ECast(_, t) => Some(c.canonical(t)),
        EBoxNew(p, x) if allocation_is_builtin(p, c) => {
            Some(Ty::TyBox(Box::new(infer(x, types, c)?)))
        }
        ERcNew(p, x) if allocation_is_builtin(p, c) => {
            Some(Ty::TyRc(Box::new(infer(x, types, c)?)))
        }
        ETuple(xs) => Some(Ty::TyTuple(Box::new(list(
            vec(*xs.clone())
                .iter()
                .map(|x| infer(x, types, c))
                .collect::<Option<Vec<_>>>()?,
        )))),
        ECall(f, ts, args) if !c.index.preserve_api && imported_identity(f, c) => {
            let xs = vec(*args.clone());
            if xs.len() != 1 {
                return None;
            }
            let ts = match kind(f) {
                EPath(_, t) if t.clone().pop().is_some() => t,
                _ => ts,
            };
            vec(ts.clone())
                .into_iter()
                .next()
                .map(|t| c.canonical(&t))
                .or_else(|| infer(&xs[0], types, c))
        }
        ECall(f, ts, args) => c
            .call_type(f, ts, args, types)
            .or_else(|| {
                if c.index.preserve_api {
                    return None;
                }
                let EUnOp(Uop::OpDeref, base) = kind(f) else {
                    return None;
                };
                let Ty::TyRc(t) = infer(base, types, c)? else {
                    return None;
                };
                let Ty::TyDynFn(_, r) = *t else { return None };
                Some(*r)
            })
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
        let mut collect = |formal: &Ty, value: &Expr| -> Option<()> {
            if let Some(t) = infer(value, types, c) {
                unify(&dc, formal, c, &t, &params, &mut sub)?;
            }
            Some(())
        };
        if let Some(xs) = args {
            for (ft, x) in field_types(fields).iter().zip(vec(xs.clone())) {
                collect(ft, &x)?;
            }
        }
        if let (Some(xs), Fields::FNamed(fs)) = (named, fields) {
            let fs: BTreeMap<_, _> = vec(fs.clone()).into_iter().map(|(_, pair)| pair).collect();
            for (n, x) in vec(xs.clone()) {
                collect(fs.get(&n)?, &x)?;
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
fn unify(
    dc: &Context,
    formal: &Ty,
    c: &Context,
    actual: &Ty,
    params: &BTreeSet<u64>,
    out: &mut BTreeMap<u64, Ty>,
) -> Option<()> {
    let formal = dc.underlying(formal);
    let actual = c.underlying(actual);
    if let Some(n) = generic_id(&formal).filter(|n| params.contains(n)) {
        if let Some(prior) = out.get(&n) {
            let text = |t: &Ty| vec(rustlight::printer::type_text(c.symbols.table(), t.clone()));
            return (text(prior) == text(&actual)).then_some(());
        }
        out.insert(n, actual);
        return Some(());
    }
    match (&formal, &actual) {
        (Ty::TyAdt(p, a), Ty::TyAdt(q, b))
            if written(p) == written(q)
                && (dc.module == c.module
                    || (dc.ty_name(&formal).is_some()
                        && dc.ty_name(&formal) == c.ty_name(&actual))) =>
        {
            unify_list(dc, a, c, b, params, out)?;
        }
        (Ty::TyTuple(a), Ty::TyTuple(b)) => unify_list(dc, a, c, b, params, out)?,
        (Ty::TyBox(x), Ty::TyBox(y))
        | (Ty::TyRc(x), Ty::TyRc(y))
        | (Ty::TyRef(_, Mut::Shared, x), Ty::TyRef(_, Mut::Shared, y))
        | (Ty::TyRef(_, Mut::Mut, x), Ty::TyRef(_, Mut::Mut, y)) => {
            unify(dc, x, c, y, params, out)?
        }
        // A coercion or an unsupported type supplies no evidence.
        _ => (),
    }
    Some(())
}
fn unify_list(
    dc: &Context,
    a: &List<Ty>,
    c: &Context,
    b: &List<Ty>,
    params: &BTreeSet<u64>,
    out: &mut BTreeMap<u64, Ty>,
) -> Option<()> {
    let (a, b) = (vec(a.clone()), vec(b.clone()));
    if a.len() != b.len() {
        return None;
    }
    for (x, y) in a.iter().zip(b) {
        unify(dc, x, c, &y, params, out)?;
    }
    Some(())
}
