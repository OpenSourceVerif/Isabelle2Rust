use crate::{frontend::*, transform::*};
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
    pub hol_values: bool,
    pub preserve_api: bool,
    pub bootstrap_runtime: bool,
    pub fixed_entries: BTreeSet<String>,
    pub specialized: BTreeMap<String, BTreeSet<u64>>,
    modules: BTreeSet<String>,
    visible_modules: BTreeSet<String>,
    pub data: BTreeMap<String, Data>,
    pub funcs: BTreeMap<String, FnSig>,
    pub trait_results: BTreeMap<String, BTreeMap<u64, Ty>>,
    pub observe_rc: bool,
    pub unwrap_rc: bool,
    imports: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    globs: BTreeMap<String, Vec<String>>,
    pub constants: BTreeSet<String>,
    /// Names from preserved source may not appear in the parsed symbol table.
    pub opaque_names: BTreeSet<String>,
    pub custom_clone: BTreeSet<String>,
    pub inherent_clone: BTreeSet<String>,
    pub trivial_copy: BTreeSet<String>,
    pub manual_copy: BTreeSet<String>,
    pub drops: BTreeSet<String>,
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
// Ownership extraction additionally requires a Sized payload, unlike
// observing a count. An Rc<dyn Fn> cannot be passed to try_unwrap.
const RC_EXTRACTORS: &[&str] = &["try_unwrap", "into_inner", "unwrap_or_clone"];
const RC_OBSERVERS: &[&str] = &[
    "strong_count",
    "weak_count",
    "get_mut",
    "make_mut",
    "downgrade",
    "ptr_eq",
];
impl Index {
    pub fn new(mods: &mut Modules, s: &Symbols) -> Self {
        let mut index = Self {
            observe_rc: RC_OBSERVERS.iter().any(|name| s.id(name).is_some()),
            unwrap_rc: RC_EXTRACTORS.iter().any(|name| s.id(name).is_some()),
            ..Self::default()
        };
        scopes(mods, s, |m, _| {
            index.modules.insert(m.to_owned());
        });
        scopes(mods, s, |m, items| {
            for item in vec(items.clone()) {
                let mut item = item;
                while let Item::IAttributed(_, inner) = item {
                    item = *inner;
                }
                match item {
                    Item::IFn(FnDecl::FnDecl(_, _, sig, _)) => {
                        let FnSig::FnSig(n, ..) = sig;
                        index.funcs.insert(qname(m, s.name(n)), sig);
                    }
                    Item::IEnum(a, _, n, g, _, vs) => index.adt(m, s.name(n), g, a, vec(vs), None),
                    Item::IStruct(a, _, n, g, _, fs) => {
                        index.adt(m, s.name(n), g, a, vec![(n, fs)], None)
                    }
                    Item::IAlias(_, n, g, _, ty) => {
                        index.adt(m, s.name(n), g, List::nil(), Vec::new(), Some(ty))
                    }
                    Item::ITrait(_, _, path, _, _, _, methods) => {
                        if let Some(id) = vec(path).last() {
                            index.trait_results.insert(
                                qname(m, s.name(*id)),
                                vec(methods)
                                    .into_iter()
                                    .filter_map(|FnSig::FnSig(n, _, _, r, _)| match r {
                                        Opt::Some(
                                            t @ (Ty::TySelf
                                            | Ty::TyBool
                                            | Ty::TyInt(_)
                                            | Ty::TyBigInt),
                                        ) => Some((n, t)),
                                        _ => None,
                                    })
                                    .collect(),
                            );
                        }
                    }
                    Item::IConst(_, n, _, _) => {
                        index.constants.insert(qname(m, s.name(n)));
                    }
                    Item::IMod(Vis::Pub | Vis::PubCrate, name, _) => {
                        index.visible_modules.insert(qname(m, s.name(name)));
                    }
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
                        if name == Some("Clone")
                            || inherent
                            || matches!(&tr, Opt::Some(p) if index.standard_trait(m, &vec(p.clone()),s,"Clone"))
                        {
                            index.custom_clone.insert(k.clone());
                        }
                        if name == Some("Drop")
                            || matches!(&tr, Opt::Some(p) if index.standard_trait(m, &vec(p.clone()),s,"Drop"))
                        {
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
        name: &str,
        g: List<Gparam>,
        a: List<Attr>,
        fields: Vec<(u64, Fields)>,
        alias: Option<Ty>,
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
            qname(m, name),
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
    /// Reserve both parsed identifiers and tokens from unmodified source.
    pub fn fresh(&self, s: &mut Symbols, mut name: String) -> u64 {
        while s.id(&name).is_some() || self.opaque_names.contains(&name) {
            name.push('_');
        }
        s.intern(&name)
    }

    /// Only positive resolutions can authorize removing a clone or a bound.
    /// An unknown glob may shadow the prelude, even in a closed export.
    pub fn standard_trait(&self, m: &str, p: &[u64], s: &Symbols, name: &str) -> bool {
        let sub = match name {
            "Copy" => "marker",
            "Clone" => "clone",
            "Drop" => "ops",
            _ => return false,
        };
        let names: Vec<_> = p.iter().map(|&n| s.name(n)).collect();
        let known_path = |k: &str| {
            ["std", "core"].iter().any(|root| {
                !self.modules.contains(&format!("crate::{root}"))
                    && k == format!("crate::{root}::{sub}::{name}")
            })
        };
        match names.as_slice() {
            ["", "std" | "core", a, b] => *a == sub && *b == name,
            [root @ ("std" | "core"), a, b] => {
                *a == sub
                    && *b == name
                    && self.unshadowed(m, root)
                    && !self.modules.contains(&format!("crate::{root}"))
            }
            [n] if *n == name
                && !self
                    .imports
                    .get(m)
                    .is_some_and(|imports| imports.contains_key(name)) =>
            {
                let k = qname(m, name);
                !self.trait_results.contains_key(&k)
                    && !self.data.contains_key(&k)
                    && !self.modules.contains(&k)
                    && self.globs.get(m).is_none_or(|g| {
                        g.iter().all(|target| {
                            self.hol_values
                                && target == "crate::num_bigint"
                                && !self.modules.contains(target)
                        })
                    })
            }
            _ => self.resolve(m, p, s, known_path).is_some(),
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
    /// The generated bigint adapter imports the pinned num-bigint exports.
    /// In open Rust, or with any unknown glob, do not infer prelude identity.
    pub fn prelude_box(&self, module: &str) -> bool {
        self.unshadowed(module, "Box") || (self.hol_values && self.bigint_prelude(module))
    }
    pub fn bigint_prelude(&self, module: &str) -> bool {
        !self.data.contains_key(&qname(module, "Box"))
            && !self.modules.contains("crate::num_bigint")
            && !self.modules.contains(&qname(module, "Box"))
            && !self
                .imports
                .get(module)
                .is_some_and(|map| map.contains_key("Box") || map.contains_key("num_bigint"))
            && self
                .globs
                .get(module)
                .is_some_and(|g| g.iter().all(|k| k == "crate::num_bigint"))
    }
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
    /// A re-export can resolve to a function whose defining module is private.
    /// A new sibling name has no such re-export. Only use the absolute path if
    /// the caller can traverse every module segment.
    pub fn can_name_sibling(&self, caller: &str, function: &str) -> bool {
        let Some((mut current, _)) = function.rsplit_once("::") else {
            return false;
        };
        while let Some((parent, _)) = current.rsplit_once("::") {
            if caller == parent
                || caller
                    .strip_prefix(parent)
                    .is_some_and(|p| p.starts_with("::"))
            {
                return true;
            }
            if !self.visible_modules.contains(current) {
                return false;
            }
            current = parent;
        }
        true
    }
    pub fn function(&self, m: &str, e: &Expr, s: &Symbols) -> Option<String> {
        self.resolve(m, &path(e)?, s, |k| self.funcs.contains_key(k))
    }
    pub fn protect_original(&mut self, m: &str, text: &str, s: &Symbols) {
        // Include uses through renamed imports, and the terminal name of
        // qualified calls in opaque code. Unknown paths are overapproximated.
        let names: BTreeSet<_> = text
            .split(|ch: char| ch != '_' && !ch.is_alphanumeric())
            .filter(|n| !n.is_empty())
            .collect();
        // The pinned persistent list shares nodes. Its manual Clone never
        // clones T, and Drop only releases references. A matching path in
        // a different package is insufficient evidence.
        if m == "crate::runtime::Bytes"
            && text == include_str!("../../../../RustLightAST/src/runtime/Bytes.rs")
        {
            self.bootstrap_runtime = true;
        }
        self.observe_rc |= RC_OBSERVERS.iter().any(|name| names.contains(*name));
        self.unwrap_rc |= RC_EXTRACTORS.iter().any(|name| names.contains(*name));
        for key in self.funcs.keys() {
            if names.contains(key.rsplit("::").next().unwrap()) {
                self.fixed_entries.insert(key.clone());
            }
        }
        self.opaque_names
            .extend(names.iter().copied().map(String::from));
        for name in names {
            let Some(id) = s.id(name) else { continue };
            // Opaque qualified calls may use another module's re-export.
            for scope in std::iter::once(m).chain(
                self.imports
                    .iter()
                    .filter(|(_, imports)| imports.contains_key(name))
                    .map(|(m, _)| m.as_str()),
            ) {
                if let Some(k) = self.resolve(scope, &[id], s, |k| self.funcs.contains_key(k)) {
                    self.fixed_entries.insert(k);
                }
            }
        }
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

pub(crate) fn build_index(mods: &mut Modules, s: &Symbols, raw: RawFacts) -> Index {
    let RawFacts {
        mut declarations,
        effects,
        proven,
    } = raw;
    let editable = mods.len();
    mods.append(&mut declarations);
    let mut index = Index::new(mods, s);
    mods.truncate(editable);
    index.trivial_copy = proven
        .into_iter()
        .filter_map(|(k, n)| {
            index
                .data
                .get(&k)
                .is_some_and(|d| d.params.len() == n)
                .then_some(k)
        })
        .collect();
    for (effect, name) in effects {
        for k in index.data.keys() {
            if k.rsplit("::").next() == Some(name.as_str()) {
                match effect.as_str() {
                    "Drop" => {
                        index.drops.insert(k.clone());
                    }
                    "InherentClone" => {
                        index.inherent_clone.insert(k.clone());
                        index.custom_clone.insert(k.clone());
                    }
                    "Clone" => {
                        index.custom_clone.insert(k.clone());
                    }
                    "Copy" => {
                        index.manual_copy.insert(k.clone());
                    }
                    _ => (),
                }
            }
        }
    }
    index
        .trivial_copy
        .retain(|k| !index.inherent_clone.contains(k) && !index.drops.contains(k));
    index
}
