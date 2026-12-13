// Read-only evidence from generated raw code modules. A valid unbounded
// Clone implementation returning *self also proves Self: Copy independently
// of the fields and of any PhantomData type parameters.
use super::package::qname;
use std::collections::BTreeMap;
use syn::{
    Expr, GenericArgument, GenericParam, Item, ItemImpl, PathArguments, Stmt, Type, UseTree,
};

fn shadows_clone(tree: &UseTree) -> bool {
    match tree {
        UseTree::Path(p) => shadows_clone(&p.tree),
        UseTree::Group(g) => g.items.iter().any(shadows_clone),
        UseTree::Name(n) => n.ident == "Clone",
        UseTree::Rename(n) => n.rename == "Clone",
        UseTree::Glob(_) => true,
    }
}

fn plain_type_name(t: &Type) -> Option<&syn::Ident> {
    let Type::Path(p) = t else { return None };
    p.path.get_ident().filter(|_| p.qself.is_none())
}

fn unconditional_clone(i: &ItemImpl) -> Option<(String, usize)> {
    let (None, tr, _) = i.trait_.as_ref()? else {
        return None;
    };
    if !tr.is_ident("Clone") || !i.attrs.is_empty() || i.generics.where_clause.is_some() {
        return None;
    }
    let Type::Path(target) = i.self_ty.as_ref() else {
        return None;
    };
    if target.qself.is_some()
        || target.path.leading_colon.is_some()
        || target.path.segments.len() != 1
    {
        return None;
    }
    let seg = target.path.segments.first()?;
    let formal: Vec<_> = i
        .generics
        .params
        .iter()
        .map(|p| match p {
            GenericParam::Type(t) if t.bounds.is_empty() && t.attrs.is_empty() => Some(&t.ident),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let actual: Vec<_> = match &seg.arguments {
        PathArguments::None => Vec::new(),
        PathArguments::AngleBracketed(args) => args
            .args
            .iter()
            .map(|a| match a {
                GenericArgument::Type(t) => plain_type_name(t),
                _ => None,
            })
            .collect::<Option<_>>()?,
        _ => return None,
    };
    if formal != actual {
        return None;
    }
    let [syn::ImplItem::Fn(f)] = i.items.as_slice() else {
        return None;
    };
    if f.sig.ident != "clone"
        || f.attrs
            .iter()
            .any(|a| !a.path().is_ident("inline") && !a.path().is_ident("doc"))
    {
        return None;
    }
    let [Stmt::Expr(Expr::Unary(expr), None)] = f.block.stmts.as_slice() else {
        return None;
    };
    let Expr::Path(receiver) = expr.expr.as_ref() else {
        return None;
    };
    (matches!(expr.op, syn::UnOp::Deref(_)) && receiver.path.is_ident("self"))
        .then(|| (seg.ident.to_string(), formal.len()))
}

pub fn collect(module: &str, src: &str, proven: &mut BTreeMap<String, usize>) {
    let Ok(file) = syn::parse_file(src) else {
        return;
    };
    // Imports, local traits and inherent methods can change which clone is called.
    // Opaque item macros may introduce any of these.
    if file.items.iter().any(|item| match item {
        Item::Use(u) => shadows_clone(&u.tree),
        Item::Trait(t) => t.ident == "Clone",
        Item::TraitAlias(t) => t.ident == "Clone",
        Item::Macro(_) | Item::ExternCrate(_) => true,
        Item::Impl(i) if i.trait_.is_none() => i.items.iter().any(|m| match m {
            syn::ImplItem::Fn(f) => f.sig.ident == "clone",
            syn::ImplItem::Macro(_) => true,
            _ => false,
        }),
        _ => false,
    }) {
        return;
    }
    for item in &file.items {
        if let Item::Impl(i) = item {
            if let Some((name, arity)) = unconditional_clone(i) {
                proven.insert(qname(module, &name), arity);
            }
        }
    }
}
