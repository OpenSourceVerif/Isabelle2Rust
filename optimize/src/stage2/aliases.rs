use super::{package::*, tree::*};

fn complexity(t: &Ty, n: u64) -> u64 {
    match t {
        Ty::TyRef(_, _, x) => 1 + complexity(x, n),
        Ty::TyNever => 0,
        Ty::TyDynFn(args, ret) => {
            30 * n
                + vec(*args.clone())
                    .iter()
                    .map(|t| complexity(t, n + 1))
                    .sum::<u64>()
                + complexity(ret, n)
        }
        _ => {
            let mut score = 10 * n;
            type_children(&mut t.clone(), |t| score += complexity(t, n + 1));
            score
        }
    }
}
struct Aliases<'a> {
    symbols: &'a mut Symbols,
    module: String,
    known: &'a mut BTreeMap<(String, String), u64>,
    new: Vec<Item>,
    generics: BTreeSet<u64>,
}
impl Aliases<'_> {
    fn position(&mut self, ty: &mut Ty) {
        if let Ty::TyRef(_, _, t) = ty {
            self.position(t);
            return;
        }
        if complexity(ty, 1) <= 250 {
            return;
        }
        fn parameters(t: &Ty, available: &BTreeSet<u64>, used: &mut Vec<u64>, valid: &mut bool) {
            match t {
                Ty::TyRef(..) | Ty::TySelf | Ty::TyInfer => *valid = false,
                _ => {
                    if let Some(n) = generic_id(t).filter(|n| available.contains(n)) {
                        if !used.contains(&n) {
                            used.push(n);
                        }
                    }
                }
            }
            type_children(&mut t.clone(), |c| parameters(c, available, used, valid));
        }
        let mut used = Vec::new();
        let mut valid = true;
        parameters(ty, &self.generics, &mut used, &mut valid);
        if !valid {
            return;
        }
        let names: Vec<_> = (0..used.len())
            .map(|i| self.symbols.intern(&format!("I2rT{i}")))
            .collect();
        let sub = used
            .iter()
            .zip(&names)
            .map(|(&a, &b)| (a, Ty::TyVar(b)))
            .collect();
        let normalized = subst(ty, &sub);
        let key = String::from_utf8(vec(rustlight::Printer::type_text(
            self.symbols.table(),
            normalized.clone(),
        )))
        .unwrap();
        let lookup = (self.module.clone(), key.clone());
        let id = if let Some(&id) = self.known.get(&lookup) {
            id
        } else {
            let hash = key.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            let mut name = format!("I2rComplexTypeH{hash:016x}");
            while self.symbols.names.contains(&name) {
                name.push('_');
            }
            let id = self.symbols.intern(&name);
            self.known.insert(lookup, id);
            let params = list(names.into_iter().map(|n| Gparam::GPType(n, List::nil())).collect());
            #[cfg(rl_item_attrs)]
            let item = Item::IAlias(List::nil(), Vis::Pub, id, params, List::nil(), normalized);
            #[cfg(not(rl_item_attrs))]
            let item = Item::IAlias(Vis::Pub, id, params, List::nil(), normalized);
            self.new.push(item);
            id
        };
        *ty = Ty::TyAdt(
            ast_path(vec![id]),
            Box::new(list(used.into_iter().map(Ty::TyVar).collect())),
        );
    }
}
impl Visit for Aliases<'_> {
    fn function(&mut self, f: &mut FnDecl) {
        let FnDecl::FnDecl(_, _, FnSig::FnSig(_, gs, args, ret, _), b) = f;
        let old = self.generics.clone();
        for g in vec(gs.clone()) {
            if let Gparam::GPType(n, _) = g {
                self.generics.insert(n);
            }
        }
        each(args, |(_, t)| self.position(t));
        if let Opt::Some(t) = ret {
            self.position(t);
        }
        self.block(b);
        self.generics = old;
    }
    fn expr(&mut self, e: &mut Expr) {
        match node(e) {
            Ekind::ECast(_, t) => self.position(t),
            Ekind::EClosure(_, args, ret, _) => {
                each(args, |(_, t)| {
                    if let Opt::Some(t) = t {
                        self.position(t);
                    }
                });
                if let Opt::Some(t) = ret {
                    self.position(t);
                }
            }
            _ => (),
        }
        expressions(self, e);
    }
    fn block(&mut self, b: &mut Blk) {
        let Blk::Body(ss, _) = b;
        each(ss, |s| {
            if let Stmt::SLet(_, Opt::Some(t), _) = s {
                self.position(t);
            }
        });
        statements(self, b);
    }
}
pub fn apply(mods: &mut Modules, s: &mut Symbols) {
    let mut known = BTreeMap::new();
    let snapshot = Symbols::new(&s.table());
    scopes(mods, &snapshot, |m, items| {
        let mut a = Aliases {
            symbols: s,
            module: m.into(),
            known: &mut known,
            new: vec![],
            generics: BTreeSet::new(),
        };
        each(items, |i| {
            if let Item::IFn(f) = i {
                a.function(f);
            }
        });
        if !a.new.is_empty() {
            #[cfg(rl_item_attrs)]
            {
                let mut existing = take(items);
                let prefix = existing.partition_point(|i| matches!(i, Item::IInnerAllow(_)));
                existing.splice(prefix..prefix, a.new);
                *items = list(existing);
            }
            #[cfg(not(rl_item_attrs))]
            {
            a.new.extend(take(items));
            *items = list(a.new);
            }
        }
    });
}
