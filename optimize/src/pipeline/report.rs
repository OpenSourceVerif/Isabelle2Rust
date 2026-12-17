use crate::{analysis::*, frontend::*, transform::*};
pub(super) fn analysis(mods: &mut Modules, s: &Symbols, index: &Index) -> Vec<serde_json::Value> {
    let mut report = Vec::new();
    scopes(mods, s, |m, items| {
        functions(items, |f| {
            let c = Context {
                module: m,
                symbols: s,
                index,
            };
            let facts = BodyFacts::new(f, &c);
            let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), body) = f;
            let e = tree(Ekind::EBlock(body.clone()));
            let mut calls = Vec::new();
            let mut bindings = BTreeMap::new();
            inspect(&e, |x| {
                if let Ekind::EVar(Ident::Local(name, id)) = kind(x) {
                    bindings.entry(*id).or_insert_with(||serde_json::json!({"name":s.name(*name),"id":id,
                    "type":facts.types.get(id).map(|t|String::from_utf8(vec(rustlight::printer::type_text(s.table(),t.clone()))).unwrap()),
                    "possibly_borrowed_or_captured":facts.protected.contains(id)}));
                }
                if let Ekind::ECall(t, _, _) = kind(x) {
                    let spelling = path(t)
                        .map(|p| p.iter().map(|&i| s.name(i)).collect::<Vec<_>>().join("::"));
                    calls.push(
                        serde_json::json!({"written":spelling,"target":index.function(m,t,s)}),
                    );
                }
            });
            report.push(serde_json::json!({"function":qname(m,s.name(*n)),"shadowed_type":c.shadowed_type(f),"implicit_format_reads":format_captures(f),"calls":calls,"bindings_read":bindings.into_values().collect::<Vec<_>>()}));
        })
    });
    report
}

type Counts = BTreeMap<String, usize>;
fn counts(mods: &mut Modules, s: &Symbols) -> Counts {
    let mut result = Counts::new();
    scopes(mods, s, |m, items| {
        functions(items, |f| {
            let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), b) = f;
            let count = result.entry(qname(m, s.name(*n))).or_default();
            inspect(&tree(Ekind::EBlock(b.clone())), |e| {
                *count += usize::from(clone_of(e).is_some())
            });
        })
    });
    result
}

/// Net changes per function, including generated and deleted entry points.
/// Original fragments are opaque. A transfer between functions is visible.
pub(super) struct Audit {
    enabled: bool,
    initial: usize,
    previous: Counts,
    stages: Vec<serde_json::Value>,
}
impl Audit {
    pub fn new(mods: &mut Modules, s: &Symbols, enabled: bool) -> Self {
        let previous = if enabled {
            counts(mods, s)
        } else {
            Counts::new()
        };
        Self {
            enabled,
            initial: previous.values().sum(),
            previous,
            stages: vec![],
        }
    }
    pub fn record(&mut self, stage: &str, mods: &mut Modules, s: &Symbols) {
        if !self.enabled {
            return;
        }
        let current = counts(mods, s);
        let mut added = 0;
        let mut removed = 0;
        let mut changes = Vec::new();
        for key in self
            .previous
            .keys()
            .chain(current.keys())
            .collect::<BTreeSet<_>>()
        {
            let old = self.previous.get(key).copied().unwrap_or(0);
            let new = current.get(key).copied().unwrap_or(0);
            added += new.saturating_sub(old);
            removed += old.saturating_sub(new);
            if old != new || self.previous.contains_key(key) != current.contains_key(key) {
                changes.push(serde_json::json!({"function":key,"before":old,"after":new,
                    "created":!self.previous.contains_key(key),"deleted":!current.contains_key(key)}));
            }
        }
        self.stages.push(
            serde_json::json!({"pass":stage,"net_added_by_function":added,
            "net_removed_by_function":removed,"changes":changes}),
        );
        self.previous = current;
    }
    pub fn finish(self) -> serde_json::Value {
        serde_json::json!({"scope":"parsed functions", "before":self.initial,
            "after":self.previous.values().sum::<usize>(), "stages":self.stages})
    }
}
