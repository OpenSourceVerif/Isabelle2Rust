use super::tree::*;

pub type Modules = Vec<(String, Module)>;

pub fn items_at(
    items: &mut List<Item>,
    module: &str,
    symbols: &Symbols,
    f: &mut impl FnMut(&str, &mut List<Item>),
) {
    f(module, items);
    each(items, |item| {
        #[cfg(rl_item_attrs)]
        let nested = match item {
            Item::IMod(_, _, name, body) => Some((name, body)),
            _ => None,
        };
        #[cfg(not(rl_item_attrs))]
        let nested = match item {
            Item::IMod(_, name, body) => Some((name, body)),
            _ => None,
        };
        if let Some((name, body)) = nested {
            if let Opt::Some(inner) = body.as_mut() {
                items_at(
                    inner,
                    &format!("{module}::{}", symbols.name(*name)),
                    symbols,
                    f,
                );
            }
        }
    });
}
pub fn scopes(modules: &mut Modules, symbols: &Symbols, mut f: impl FnMut(&str, &mut List<Item>)) {
    for (name, Module::Module(_, items)) in modules {
        items_at(items, name, symbols, &mut f);
    }
}

#[derive(Clone)]
pub struct Data {
    pub module: String,
    pub params: Vec<u64>,
    pub fields: Vec<(u64, Fields)>,
    pub clone: bool,
    pub copy: bool,
    pub alias: Option<Ty>,
}
#[derive(Default)]
pub struct Index {
    modules: BTreeSet<String>,
    pub data: BTreeMap<String, Data>,
    pub funcs: BTreeMap<String, FnSig>,
    imports: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    globs: BTreeMap<String, Vec<String>>,
    pub constants: BTreeSet<String>,
    pub custom_clone: BTreeSet<String>,
    pub inherent_clone: BTreeSet<String>,
    pub trivial_copy: BTreeSet<String>,
    pub manual_copy: BTreeSet<String>,
    pub drops: BTreeSet<String>,
}
pub fn qname(m: &str, n: &str) -> String {
    format!("{m}::{n}")
}
fn import_path(module: &str, mut parts: Vec<String>) -> String {
    let mut base = Vec::new();
    if parts.first().is_some_and(|s| s == "self" || s == "super") {
        base = module.split("::").map(str::to_owned).collect();
        while let Some(s) = parts.first() {
            match s.as_str() {
                "self" => {}
                "super" => {
                    if base.len() > 1 {
                        base.pop();
                    }
                }
                _ => break,
            }
            parts.remove(0);
        }
    } else if parts.first().is_none_or(|s| s != "crate") {
        base.push("crate".into());
    }
    base.extend(parts);
    base.join("::")
}
impl Index {
    pub fn new(mods: &mut Modules, s: &Symbols) -> Self {
        let mut index = Self::default();
        scopes(mods, s, |m, _| {
            index.modules.insert(m.to_owned());
        });
        scopes(mods, s, |m, items| {
            for item in vec(items.clone()) {
                match item {
                    Item::IFn(FnDecl::FnDecl(_, _, sig, _)) => {
                        let FnSig::FnSig(n, ..) = sig;
                        index.funcs.insert(qname(m, s.name(n)), sig);
                    }
                    Item::IEnum(a, _, n, g, _, vs) => index.adt(m, n, g, a, vec(vs), None, s),
                    Item::IStruct(a, _, n, g, _, fs) => {
                        index.adt(m, n, g, a, vec![(n, fs)], None, s)
                    }
                    #[cfg(rl_item_attrs)]
                    Item::IAlias(_, _, n, g, _, ty) => {
                        index.adt(m, n, g, List::nil(), Vec::new(), Some(ty), s)
                    }
                    #[cfg(not(rl_item_attrs))]
                    Item::IAlias(_, n, g, _, ty) => {
                        index.adt(m, n, g, List::nil(), Vec::new(), Some(ty), s)
                    }
                    #[cfg(rl_item_attrs)]
                    Item::IConst(_, _, n, _, _) => {
                        index.constants.insert(qname(m, s.name(n)));
                    }
                    #[cfg(not(rl_item_attrs))]
                    Item::IConst(_, n, _, _) => {
                        index.constants.insert(qname(m, s.name(n)));
                    }
                    #[cfg(rl_item_attrs)]
                    Item::IUse(_, _, u) => index.import(m, s, vec![], u),
                    #[cfg(not(rl_item_attrs))]
                    Item::IUse(_, u) => index.import(m, s, vec![], u),
                    _ => (),
                }
            }
        });
        scopes(mods, s, |m, items| {
            for item in vec(items.clone()) {
                if let Item::IImpl(_, _, tr, Ty::TyAdt(t, _), _, fs) = item {
                    if let Some(k) = index.datatype(m, &written(&t), s) {
                        let name = match &tr {
                            Opt::Some(p) => vec(p.clone()).last().map(|&i| s.name(i)),
                            _ => None,
                        };
                        let inherent = matches!(tr, Opt::None)
                            && vec(fs).iter().any(
                                |FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _)| {
                                    s.name(*n) == "clone"
                                },
                            );
                        if inherent {
                            index.inherent_clone.insert(k.clone());
                        }
                        if name == Some("Clone") || inherent {
                            index.custom_clone.insert(k.clone());
                        }
                        if name == Some("Drop") {
                            index.drops.insert(k);
                        }
                    }
                }
            }
        });
        index
    }
    fn adt(
        &mut self,
        m: &str,
        n: u64,
        g: List<Gparam>,
        a: List<Attr>,
        fields: Vec<(u64, Fields)>,
        alias: Option<Ty>,
        s: &Symbols,
    ) {
        let mut copy = false;
        let mut clone = false;
        for attr in vec(a) {
            if let Attr::Derive(ds) = attr {
                for d in vec(ds) {
                    match d {
                        Derive::DCopy => copy = true,
                        Derive::DClone => clone = true,
                        _ => (),
                    }
                }
            }
        }
        let params = vec(g)
            .into_iter()
            .filter_map(|g| {
                if let Gparam::GPType(n, _) = g {
                    Some(n)
                } else {
                    None
                }
            })
            .collect();
        self.data.insert(
            qname(m, s.name(n)),
            Data {
                module: m.into(),
                params,
                fields,
                copy,
                clone,
                alias,
            },
        );
    }
    fn import(&mut self, m: &str, s: &Symbols, mut prefix: Vec<String>, u: UseTree) {
        match u {
            UseTree::UPath(n, u) => {
                prefix.push(s.name(n).into());
                self.import(m, s, prefix, *u);
            }
            UseTree::UGroup(xs) => {
                for u in vec(*xs) {
                    self.import(m, s, prefix.clone(), u);
                }
            }
            UseTree::UGlob => {
                let target = self.import_target(m, prefix);
                self.globs.entry(m.into()).or_default().push(target);
            }
            UseTree::UName(n) | UseTree::URename(n, _) => {
                let mut alias = if let UseTree::URename(_, a) = u {
                    s.name(a).to_owned()
                } else {
                    s.name(n).to_owned()
                };
                if s.name(n) == "self" && !prefix.is_empty() {
                    if alias == "self" {
                        alias = prefix.last().unwrap().clone();
                    }
                } else {
                    prefix.push(s.name(n).into());
                }
                let target = self.import_target(m, prefix);
                self.imports
                    .entry(m.into())
                    .or_default()
                    .entry(alias)
                    .or_default()
                    .push(target);
            }
        }
    }
    fn import_target(&self, module: &str, parts: Vec<String>) -> String {
        if parts
            .first()
            .is_some_and(|name| self.modules.contains(&qname(module, name)))
        {
            qname(module, &parts.join("::"))
        } else {
            import_path(module, parts)
        }
    }
    pub fn unshadowed(&self, module: &str, name: &str) -> bool {
        !self.modules.contains(&qname(module, name))
            && !self
                .imports
                .get(module)
                .is_some_and(|imports| imports.contains_key(name))
            && !self.globs.contains_key(module)
    }
    #[cfg(any(rl_owned_path, rl_container_path))]
    pub fn imports_standard_type(&self, module: &str, name: &str, path: &str) -> bool {
        !self.modules.contains("crate::std")
            && self
                .imports
                .get(module)
                .and_then(|imports| imports.get(name))
                .is_some_and(|targets| targets.as_slice() == [path])
    }
    pub fn resolve(
        &self,
        m: &str,
        p: &[u64],
        s: &Symbols,
        exists: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let parts: Vec<_> = p.iter().map(|&id| s.name(id).to_owned()).collect();
        let first = parts.first()?;
        if first.is_empty() {
            return None;
        }
        let initial = if matches!(first.as_str(), "crate" | "self" | "super") {
            import_path(m, parts)
        } else {
            qname(m, &parts.join("::"))
        };
        let mut work = vec![(initial, BTreeSet::new())];
        let mut matches = BTreeSet::new();
        let mut visited = BTreeSet::new();
        while let Some((path, mut expanded)) = work.pop() {
            if !visited.insert(path.clone()) {
                continue;
            }
            if exists(&path) {
                matches.insert(path);
                continue;
            }
            let mut names = path.split("::");
            let mut module = names.next()?.to_owned();
            while let Some(name) = names.next() {
                let item = qname(&module, name);
                if self.modules.contains(&item) {
                    module = item;
                    continue;
                }
                let rest = names.map(|s| format!("::{s}")).collect::<String>();
                // A cyclic re-export may grow the path on each expansion.
                if !expanded.insert(item) {
                    break;
                }
                if let Some(targets) = self
                    .imports
                    .get(&module)
                    .and_then(|imports| imports.get(name))
                {
                    for target in targets {
                        work.push((format!("{target}{rest}"), expanded.clone()));
                    }
                } else if let Some(targets) = self.globs.get(&module) {
                    for target in targets {
                        if self.modules.contains(target) {
                            work.push((format!("{target}::{name}{rest}"), expanded.clone()));
                        }
                    }
                }
                break;
            }
        }
        (matches.len() == 1).then(|| matches.into_iter().next().unwrap())
    }
    pub fn function(&self, m: &str, e: &Expr, s: &Symbols) -> Option<String> {
        self.resolve(m, &path(e)?, s, |k| self.funcs.contains_key(k))
    }
    pub fn datatype(&self, m: &str, p: &[u64], s: &Symbols) -> Option<String> {
        self.resolve(m, p, s, |k| self.data.contains_key(k))
    }
}
pub fn field_types(f: &Fields) -> Vec<Ty> {
    match f {
        Fields::FUnit => vec![],
        Fields::FTuple(ts) => vec(ts.clone()).into_iter().map(|(_, t)| t).collect(),
        Fields::FNamed(ts) => vec(ts.clone()).into_iter().map(|(_, (_, t))| t).collect(),
    }
}
pub fn generic_id(t: &Ty) -> Option<u64> {
    match t {
        Ty::TyVar(n) => Some(*n),
        Ty::TyAdt(p, ts) if ts.as_ref().clone().pop().is_none() => {
            let ids = written(p);
            (ids.len() == 1).then(|| ids[0])
        }
        _ => None,
    }
}
pub fn type_children(t: &mut Ty, mut f: impl FnMut(&mut Ty)) {
    match t {
        Ty::TyBox(x)
        | Ty::TyRc(x)
        | Ty::TySlice(x)
        | Ty::TyArray(x, _)
        | Ty::TyRef(_, _, x)
        | Ty::TyPhantom(x) => f(x),
        #[cfg(rl_container_path)]
        Ty::TyContainer(_, _, x) => f(x),
        Ty::TyTuple(xs) | Ty::TyAdt(_, xs) => each(xs, f),
        Ty::TyDynFn(xs, r) => {
            each(xs, &mut f);
            f(r);
        }
        _ => (),
    }
}
pub fn subst(t: &Ty, sub: &BTreeMap<u64, Ty>) -> Ty {
    if let Some(v) = generic_id(t).and_then(|n| sub.get(&n)) {
        return v.clone();
    }
    let mut v = t.clone();
    type_children(&mut v, |t| *t = subst(t, sub));
    v
}
