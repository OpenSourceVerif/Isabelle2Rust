use crate::{analysis::*, frontend::*, transform::*};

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
    index: &'a Index,
    module: String,
    known: &'a mut BTreeMap<(String, String), u64>,
    new: Vec<Item>,
    generics: BTreeSet<u64>,
    placeholders: &'a mut Vec<u64>,
}
impl Aliases<'_> {
    fn generics(&mut self, gs: &List<Gparam>) {
        for g in vec(gs.clone()) {
            if let Gparam::GPType(n, _) = g {
                self.generics.insert(n);
            }
        }
    }
    fn fields(&mut self, fields: &mut Fields) {
        match fields {
            Fields::FUnit => (),
            Fields::FTuple(ts) => each(ts, |(_, t)| self.position(t)),
            Fields::FNamed(ts) => each(ts, |(_, (_, t))| self.position(t)),
        }
    }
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
        // Keep one fresh alphabet per package so alpha-equivalent types still
        // share a key, without capturing concrete names in the alias body.
        while self.placeholders.len() < used.len() {
            self.placeholders.push(
                self.index
                    .fresh(self.symbols, format!("I2rT{}", self.placeholders.len())),
            );
        }
        let names = self.placeholders[..used.len()].to_vec();
        let sub = used
            .iter()
            .zip(&names)
            .map(|(&a, &b)| (a, Ty::TyVar(b)))
            .collect();
        let normalized = subst(ty, &sub);
        let key = String::from_utf8(vec(rustlight::printer::type_text(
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
            let id = self
                .index
                .fresh(self.symbols, format!("I2rComplexTypeH{hash:016x}"));
            self.known.insert(lookup, id);
            let params = list(
                names
                    .into_iter()
                    .map(|n| Gparam::GPType(n, List::nil()))
                    .collect(),
            );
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
pub fn apply(mods: &mut Modules, s: &mut Symbols, index: &Index) {
    let mut known = BTreeMap::new();
    let mut placeholders = Vec::new();
    let snapshot = Symbols::new(&s.table());
    scopes(mods, &snapshot, |m, items| {
        let mut a = Aliases {
            index,
            symbols: s,
            module: m.into(),
            known: &mut known,
            new: vec![],
            generics: BTreeSet::new(),
            placeholders: &mut placeholders,
        };
        each(items, |i| {
            match i {
                Item::IFn(f) => a.function(f),
                Item::IEnum(_, _, _, gs, _, vs) => {
                    a.generics(gs);
                    each(vs, |(_, fs)| a.fields(fs));
                }
                Item::IStruct(_, _, _, gs, _, fs) => {
                    a.generics(gs);
                    a.fields(fs);
                }
                Item::ITrait(_, _, _, gs, _, _, methods) if index.hol_values => {
                    a.generics(gs);
                    each(methods, |FnSig::FnSig(_, gs, args, ret, _)| {
                        let outer = a.generics.clone();
                        a.generics(gs);
                        // Self is only available at the use site. Abstract it
                        // just like a type parameter in a generated trait.
                        let id = a.symbols.intern("Self");
                        a.generics.insert(id);
                        fn abstract_self(ty: &mut Ty, id: u64) {
                            if matches!(ty, Ty::TySelf) {
                                *ty = Ty::TyVar(id);
                            } else {
                                type_children(ty, |t| abstract_self(t, id));
                            }
                        }
                        let mut position = |t: &mut Ty| {
                            abstract_self(t, id);
                            a.position(t);
                            *t = subst(t, &BTreeMap::from([(id, Ty::TySelf)]));
                        };
                        each(args, |(_, t)| position(t));
                        if let Opt::Some(t) = ret {
                            position(t);
                        }
                        a.generics = outer;
                    });
                }
                Item::IImpl(_, gs, _, _, _, fs) => {
                    a.generics(gs);
                    impl_methods(fs, |f| a.function(f));
                }
                _ => (),
            }
            a.generics.clear();
        });
        if !a.new.is_empty() {
            {
                a.new.extend(take(items));
                *items = list(a.new);
            }
        }
    });
}
