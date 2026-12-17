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
            report.push(serde_json::json!({"function":qname(m,s.name(*n)),"calls":calls,"bindings_read":bindings.into_values().collect::<Vec<_>>()}));
        })
    });
    report
}
