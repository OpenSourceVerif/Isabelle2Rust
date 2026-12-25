use super::Symbols;
use crate::transform::*;
pub type Modules = Vec<(String, Module)>;

pub fn items_at(
    items: &mut List<Item>,
    module: &str,
    symbols: &Symbols,
    f: &mut impl FnMut(&str, &mut List<Item>),
) {
    // Inner lint attributes wrap a whole scope. Keep inserted items inside it.
    if !matches!(items.clone().pop(), Some(Item::IModuleLints(..))) {
        f(module, items);
    }
    each(items, |item| {
        let mut item = item;
        while let Item::IAttributed(_, inner) = item {
            item = inner.as_mut();
        }
        let nested = match item {
            Item::IModuleLints(_, inner) => {
                items_at(inner, module, symbols, f);
                None
            }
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

pub fn qname(m: &str, n: &str) -> String {
    format!("{m}::{n}")
}
