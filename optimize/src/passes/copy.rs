use crate::{analysis::*, frontend::*, transform::*};

fn generic_set(t: &Ty, params: &BTreeSet<u64>) -> BTreeSet<u64> {
    let mut found = BTreeSet::new();
    if let Some(n) = generic_id(t).filter(|n| params.contains(n)) {
        found.insert(n);
    }
    type_children(&mut t.clone(), |child| {
        found.extend(generic_set(child, params))
    });
    found
}
pub fn apply(mods: &mut Modules, s: &mut Symbols, index: &mut Index, keep: bool) {
    derive_copy(mods, s, index);
    let req = infer_requirements(mods, s, index);
    specialize(mods, s, index, keep, req);
}
type Requirements = BTreeMap<String, BTreeSet<u64>>;
fn derive_copy(mods: &mut Modules, s: &Symbols, index: &mut Index) {
    let mut blocked = index.drops.clone();
    blocked.extend(index.manual_copy.iter().cloned());
    let mut editable = BTreeSet::new();
    let mut explicit = BTreeSet::new();
    scopes(mods, s, |m, items| {
        for item in vec(items.clone()) {
            if let Item::IEnum(_, _, n, ..) | Item::IStruct(_, _, n, ..) = &item {
                editable.insert(qname(m, s.name(*n)));
            }
            if let Item::IImpl(_, _, Opt::Some(Ty::TyAdt(tr, _)), ty, _, _) = item {
                let path = written(&tr);
                let c = Context {
                    module: m,
                    symbols: s,
                    index,
                };
                if let Some(t) = c.ty_name(&ty) {
                    if index.standard_trait(m, &path, s, "Drop") {
                        blocked.insert(t);
                    } else if index.standard_trait(m, &path, s, "Copy") {
                        blocked.insert(t.clone());
                        if index.data[&t].params.is_empty() {
                            explicit.insert(t);
                        }
                    }
                }
            }
        }
    });
    for k in &explicit {
        index.data.get_mut(k).unwrap().copy = true;
    }
    let mut derived = BTreeSet::new();
    loop {
        let mut more = Vec::new();
        for (k, d) in &index.data {
            if d.copy || blocked.contains(k) || d.alias.is_none() && !editable.contains(k) {
                continue;
            }
            let c = Context {
                module: &d.module,
                index,
                symbols: s,
            };
            let ps = d.params.iter().copied().collect();
            if d.alias.as_ref().map_or_else(
                || {
                    d.clone
                        && d.fields
                            .iter()
                            .all(|(_, f)| field_types(f).iter().all(|t| c.is_copy(t, &ps)))
                },
                |t| c.is_copy(t, &ps),
            ) {
                more.push(k.clone());
            }
        }
        if more.is_empty() {
            break;
        }
        for k in more {
            index.data.get_mut(&k).unwrap().copy = true;
            derived.insert(k);
        }
    }
    scopes(mods, s, |m, items| {
        each(items, |item| {
            if let Item::IStruct(attrs, _, n, ..) | Item::IEnum(attrs, _, n, ..) = item {
                if derived.contains(&qname(m, s.name(*n))) {
                    let mut added = false;
                    each(attrs, |a| {
                        if let Attr::Derive(ds) = a {
                            if !added {
                                *ds = List::cons(Derive::DCopy, ds.clone());
                                added = true;
                            }
                        }
                    });
                }
            }
        })
    });
}
fn infer_requirements(mods: &mut Modules, s: &Symbols, index: &Index) -> Requirements {
    let mut funcs = BTreeMap::new();
    let mut req: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    scopes(mods, s, |m, items| {
        for item in vec(items.clone()) {
            if let Item::IFn(f) = item {
                let FnDecl::FnDecl(_, _, sig, b) = &f;
                let FnSig::FnSig(n, ..) = sig;
                let k = qname(m, s.name(*n));
                let c = Context {
                    module: m,
                    symbols: s,
                    index,
                };
                let Blk::Body(statements, tail) = b.as_ref();
                let identity = statements.clone().pop().is_none()
                    && matches!(tail.as_ref(),Opt::Some(e) if clone_of(e).and_then(local).is_some());
                if identity || c.shadowed_type(&f) || format_captures(&f) {
                    continue;
                }
                let available = c.parameters(sig, "Clone");
                let already = c.parameters(sig, "Copy");
                let facts = BodyFacts::new(&f, &c);
                let mut needed = BTreeSet::new();
                inspect(&tree(Ekind::EBlock(b.clone())), |e| {
                    if let Some(x) = clone_of(e) {
                        if let Some(t) = infer(x, &facts.types, &c) {
                            if c.is_copy(&t, &available) {
                                needed.extend(generic_set(&t, &available).difference(&already));
                            }
                        }
                    }
                });
                req.insert(k.clone(), needed);
                funcs.insert(k, (m.to_owned(), f, facts));
            }
        }
    });
    loop {
        let mut next = req.clone();
        for (k, (m, f, facts)) in &funcs {
            let c = Context {
                module: m,
                symbols: s,
                index,
            };
            let FnDecl::FnDecl(_, _, sig, b) = f;
            let available = c.parameters(sig, "Clone");
            let already = c.parameters(sig, "Copy");
            if available.is_empty() {
                continue;
            }
            inspect(&tree(Ekind::EBlock(b.clone())), |e| {
                if let Ekind::ECall(target, ts, args) = kind(e) {
                    if let Some(callee) = index.function(m, target, s) {
                        if req.get(&callee).is_none_or(BTreeSet::is_empty) {
                            return;
                        }
                        let sub = c
                            .infer_arguments(target, ts, args, &facts.types)
                            .unwrap_or_default();
                        for p in req.get(&callee).into_iter().flatten() {
                            if let Some(t) = sub.get(p) {
                                if c.is_copy(t, &available) {
                                    next.get_mut(k)
                                        .unwrap()
                                        .extend(generic_set(t, &available).difference(&already));
                                }
                            }
                        }
                    }
                }
            });
        }
        if req == next {
            break;
        }
        req = next;
    }
    req.retain(|_, v| !v.is_empty());
    req
}
fn specialize(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &mut Index,
    keep: bool,
    req: Requirements,
) {
    let short = s.intern("Copy");
    let qualified = list(vec![
        s.intern(""),
        s.intern("std"),
        s.intern("marker"),
        short,
    ]);
    let mut names = BTreeMap::new();
    // Different modules can use the same newly reserved spelling. Existing
    // spellings (including external tokens) stay blocked across the package.
    let mut reserved = BTreeMap::new();
    for (key, params) in &req {
        let (module, base) = key.rsplit_once("::").unwrap();
        let id = *reserved
            .entry(base)
            .or_insert_with(|| index.fresh(s, format!("{base}_copy")));
        let mut p: Vec<_> = module.split("::").map(|n| s.intern(n)).collect();
        p.push(id);
        index
            .specialized
            .insert(qname(module, s.name(id)), params.clone());
        names.insert(key.clone(), p);
    }
    scopes(mods, s, |m, items| {
        let mut result = Vec::new();
        for it in take(items) {
            if let Item::IFn(mut f) = it.clone() {
                let FnDecl::FnDecl(_, vis, FnSig::FnSig(n, gs, _, _, ws), _) = &mut f;
                let key = qname(m, s.name(*n));
                if let Some(needs) = req.get(&key) {
                    if matches!(vis, Vis::Pub) {
                        *vis = Vis::PubCrate;
                    }
                    *n = *names[&key].last().unwrap();
                    let copy = if index.standard_trait(m, &[short], s, "Copy") {
                        List::cons(short, List::nil())
                    } else {
                        qualified.clone()
                    };
                    let mut placed = BTreeSet::new();
                    each(ws, |w| {
                        if let Wpred::WType(t, bs) = w {
                            if let Some(id) = generic_id(t).filter(|id| needs.contains(id)) {
                                if placed.insert(id) {
                                    *bs = List::cons(
                                        Bound::BTrait(copy.clone(), List::nil()),
                                        bs.clone(),
                                    );
                                }
                            }
                        }
                    });
                    each(gs, |g| {
                        if let Gparam::GPType(n, bs) = g {
                            if needs.contains(n) && !placed.contains(n) {
                                *bs = List::cons(
                                    Bound::BTrait(copy.clone(), List::nil()),
                                    bs.clone(),
                                );
                            }
                        }
                    });
                    result.push(it);
                    result.push(Item::IFn(f));
                    continue;
                }
            }
            result.push(it);
        }
        *items = list(result);
    });
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    struct Calls<'a, 'b> {
        facts: BodyFacts,
        c: Context<'a>,
        params: BTreeSet<u64>,
        req: &'b BTreeMap<String, BTreeSet<u64>>,
        names: &'b BTreeMap<String, Vec<u64>>,
        called: BTreeSet<String>,
    }
    impl Visit for Calls<'_, '_> {
        fn expr(&mut self, e: &mut Expr) {
            if let Ekind::ECall(f, ts, args) = node(e) {
                if let Some(k) = self.c.index.function(self.c.module, f, self.c.symbols) {
                    if let Some(required) = self
                        .req
                        .get(&k)
                        .filter(|_| self.c.index.can_name_sibling(self.c.module, &k))
                    {
                        let sub = self
                            .c
                            .infer_arguments(f, ts, args, &self.facts.types)
                            .unwrap_or_default();
                        if required.iter().all(|p| {
                            sub.get(p).is_some_and(|t| {
                                self.c.is_copy(t, &self.params)
                                    && self.c.transparent_clone(t, &self.params)
                            })
                        }) {
                            let explicit = match kind(f) {
                                Ekind::EPath(_, tys) => tys.clone(),
                                _ => List::nil(),
                            };
                            *node(f) = Ekind::EPath(ast_path(self.names[&k].clone()), explicit);
                            self.called.insert(
                                self.names[&k]
                                    .iter()
                                    .map(|&n| self.c.symbols.name(n))
                                    .collect::<Vec<_>>()
                                    .join("::"),
                            );
                        }
                    }
                }
            }
            expressions(self, e);
        }
        fn function(&mut self, _: &mut FnDecl) {}
    }
    scopes(mods, s, |m, items| {
        functions(items, |f| {
            let c = Context {
                module: m,
                symbols: s,
                index,
            };
            if c.shadowed_type(f) {
                return;
            }
            let facts = BodyFacts::new(f, &c);
            let FnDecl::FnDecl(_, _, sig, b) = f;
            let FnSig::FnSig(n, ..) = sig;
            let params = index
                .specialized
                .get(&qname(m, s.name(*n)))
                .cloned()
                .unwrap_or_default();
            let mut calls = Calls {
                c,
                facts,
                params,
                req: &req,
                names: &names,
                called: BTreeSet::new(),
            };
            calls.block(b);
            edges
                .entry(qname(m, s.name(*n)))
                .or_default()
                .extend(calls.called);
        })
    });
    if !keep {
        let variants: BTreeSet<_> = index.specialized.keys().cloned().collect();
        let mut reached: BTreeSet<_> = edges
            .keys()
            .filter(|f| !variants.contains(*f))
            .cloned()
            .collect();
        let mut todo: Vec<_> = reached.iter().cloned().collect();
        while let Some(f) = todo.pop() {
            for to in edges.get(&f).into_iter().flatten() {
                if reached.insert(to.clone()) {
                    todo.push(to.clone());
                }
            }
        }
        scopes(mods, s, |m, items| {
            *items = list(
                take(items)
                    .into_iter()
                    .filter(|it| {
                        if let Item::IFn(FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _)) = it {
                            let k = qname(m, s.name(*n));
                            !variants.contains(&k) || reached.contains(&k)
                        } else {
                            true
                        }
                    })
                    .collect(),
            );
        });
    }
    let updated = Index::new(mods, s);
    index.funcs.extend(updated.funcs);
}
