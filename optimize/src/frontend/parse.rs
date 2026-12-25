use super::*;
use crate::transform::*;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::str::FromStr;
fn split(source: &str) -> Vec<&str> {
    // Token trees supply byte offsets only. The generated Parser constructs
    // every AST. Keep raw items and inner crate attributes at their positions.
    let Ok(tokens) = TokenStream::from_str(source) else {
        return vec![source];
    };
    let tokens: Vec<_> = tokens.into_iter().collect();
    let mut start = 0;
    let mut parts = Vec::new();
    let mut kind = None;
    let mut inner = false;
    for (i, token) in tokens.iter().enumerate() {
        let boundary = match token {
            TokenTree::Punct(p) if p.as_char() == ';' => true,
            TokenTree::Punct(p)
                if p.as_char() == '!'
                    && i > 0
                    && matches!(&tokens[i-1],TokenTree::Punct(p) if p.as_char()=='#') =>
            {
                inner = true;
                false
            }
            TokenTree::Group(g) if inner && g.delimiter() == Delimiter::Bracket => true,
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                matches!(kind, Some("body"))
            }
            TokenTree::Ident(id) => {
                match id.to_string().as_str() {
                    "fn" | "enum" | "struct" | "union" | "trait" | "impl" | "mod"
                    | "macro_rules"
                        if kind != Some("semi") =>
                    {
                        kind = Some("body")
                    }
                    "use" | "type" | "static" if kind.is_none() => kind = Some("semi"),
                    "const" if kind.is_none() => kind = Some("const"),
                    _ => (),
                }
                false
            }
            _ => false,
        };
        if boundary {
            let end = token.span().byte_range().end;
            if let Some(fragment) = source.get(start..end) {
                parts.push(fragment);
            } else {
                return vec![source];
            }
            start = end;
            kind = None;
            inner = false;
        }
    }
    if start < source.len() {
        parts.push(&source[start..]);
    }
    parts
}
// Raw code can contribute declarations without ever becoming a rewrite target.
fn declaration(fragment: &str) -> Option<String> {
    let tokens = TokenStream::from_str(fragment).ok()?;
    for t in tokens {
        if let TokenTree::Ident(id) = t {
            match id.to_string().as_str() {
                "pub" | "unsafe" | "async" | "extern" => continue,
                "struct" | "enum" | "use" | "type" => return Some(fragment.to_owned()),
                "trait" => {
                    let name = syn::parse_str::<syn::ItemTrait>(fragment).ok()?.ident;
                    return Some(format!("trait {name} {{}}"));
                }
                "fn" => {
                    let last = TokenStream::from_str(fragment).ok()?.into_iter().last()?;
                    if matches!(&last,TokenTree::Group(g) if g.delimiter()==Delimiter::Brace) {
                        return Some(format!(
                            "{} {{}}",
                            fragment.get(..last.span().byte_range().start)?
                        ));
                    }
                    return None;
                }
                _ => return None,
            }
        }
    }
    None
}
fn raw_impl_effects(fragment: &str, effects: &mut Vec<(String, String)>) {
    let Ok(stream) = TokenStream::from_str(fragment) else {
        return;
    };
    let tokens: Vec<_> = stream.into_iter().collect();
    let ident = |i: usize| {
        tokens.get(i).and_then(|t| {
            if let TokenTree::Ident(id) = t {
                Some(id.to_string())
            } else {
                None
            }
        })
    };
    let Some(start) = (0..tokens.len()).find(|&i| ident(i).as_deref() == Some("impl")) else {
        return;
    };
    let Some(end) = (start + 1..tokens.len())
        .find(|&i| matches!(&tokens[i],TokenTree::Group(g) if g.delimiter()==Delimiter::Brace))
    else {
        return;
    };
    let mut i = start + 1;
    if matches!(tokens.get(i),Some(TokenTree::Punct(p)) if p.as_char()=='<') {
        let mut depth = 0;
        while i < end {
            if let TokenTree::Punct(p) = &tokens[i] {
                match p.as_char() {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    _ => (),
                }
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
    }
    let split = (i..end).find(|&n| ident(n).as_deref() == Some("for"));
    let (effect, ty) = if let Some(split) = split {
        let tr = (i..split)
            .filter_map(ident)
            .find(|v| matches!(v.as_str(), "Drop" | "Clone" | "Copy"));
        let tr = if let Some(tr) = tr {
            tr
        } else {
            let TokenTree::Group(body) = &tokens[end] else {
                return;
            };
            let items: Vec<_> = body.stream().into_iter().collect();
            // Renamed imports may hide a Clone or Drop implementation.
            if items
                .windows(2)
                .any(|w| w[0].to_string() == "fn" && w[1].to_string() == "clone")
            {
                "Clone".into()
            } else if items
                .windows(2)
                .any(|w| w[0].to_string() == "fn" && w[1].to_string() == "drop")
            {
                "Drop".into()
            } else {
                return;
            }
        };
        (tr, split + 1)
    } else {
        let TokenTree::Group(body) = &tokens[end] else {
            return;
        };
        let items: Vec<_> = body.stream().into_iter().collect();
        if !items
            .windows(2)
            .any(|w| w[0].to_string() == "fn" && w[1].to_string() == "clone")
        {
            return;
        }
        ("InherentClone".into(), i)
    };
    let name = (ty..end)
        .take_while(|&i| {
            !matches!(&tokens[i],TokenTree::Punct(p) if p.as_char()=='<')
                && ident(i).as_deref() != Some("where")
        })
        .filter_map(ident)
        .last();
    if let Some(n) = name {
        effects.push((effect, n));
    }
}
fn collect_facts(fragment: &str, module: &str, tab: &mut Symbols, facts: &mut Modules) {
    if let Some(header) = declaration(fragment) {
        // Codegen attributes do not affect a read-only signature. The
        // RustLight grammar does not accept all inline attribute forms.
        let header = header.trim_start();
        let header = header
            .strip_prefix("#[inline(always)]")
            .or_else(|| header.strip_prefix("#[inline(never)]"))
            .unwrap_or(header);
        if let Some(tree) = remap::parse_fragment(header, tab) {
            facts.push((module.into(), tree));
        }
    }
}

// RustLight represents tuple variants as PCtor, without a turbofish.
// Recover that representation only when matching the typed parameter
// itself. A computed scrutinee may need those arguments for inference.
fn typed_variant(source: &str, tab: &mut Symbols) -> Option<Module> {
    use syn::{Expr, FnArg, GenericArgument, Pat, PathArguments, Type};
    if !source.contains("::<") {
        return None;
    }
    let function = syn::parse_str::<syn::ItemFn>(source).ok()?;
    let [syn::Stmt::Expr(Expr::Match(m), None)] = function.block.stmts.as_slice() else {
        return None;
    };
    let mut edits = Vec::new();
    for arm in &m.arms {
        let pairs: Vec<_> = match (&*m.expr, &arm.pat) {
            (Expr::Tuple(xs), Pat::Tuple(ps)) if xs.elems.len() == ps.elems.len() => {
                xs.elems.iter().zip(&ps.elems).collect()
            }
            (x, p) => vec![(x, p)],
        };
        for (x, p) in pairs {
            let (Expr::Path(x), Pat::TupleStruct(p)) = (x, p) else {
                continue;
            };
            if p.qself.is_some() || p.path.leading_colon.is_some() || p.path.segments.len() != 2 {
                continue;
            }
            let owner = p.path.segments.first()?;
            let PathArguments::AngleBracketed(g) = &owner.arguments else {
                continue;
            };
            let id = x.path.get_ident()?;
            let ty = function.sig.inputs.iter().find_map(|a| {
                let FnArg::Typed(a) = a else { return None };
                let Pat::Ident(binding) = &*a.pat else {
                    return None;
                };
                (binding.ident == *id && binding.by_ref.is_none() && binding.subpat.is_none())
                    .then_some(&*a.ty)
            })?;
            let Type::Path(ty) = ty else { return None };
            if ty.qself.is_some() || ty.path.leading_colon.is_some() || ty.path.segments.len() != 1
            {
                return None;
            }
            let typed = ty.path.segments.first()?;
            let PathArguments::AngleBracketed(args) = &typed.arguments else {
                return None;
            };
            if owner.ident != typed.ident || args.args.len() != g.args.len() {
                return None;
            }
            for (actual, formal) in g.args.iter().zip(&args.args) {
                match (actual, formal) {
                    (GenericArgument::Type(Type::Infer(_)), GenericArgument::Type(_)) => (),
                    (
                        GenericArgument::Type(Type::Path(a)),
                        GenericArgument::Type(Type::Path(b)),
                    ) if a.qself.is_none()
                        && b.qself.is_none()
                        && a.path.get_ident().is_some()
                        && a.path.get_ident() == b.path.get_ident() => {}
                    _ => return None,
                }
            }
            let span =
                g.colon2_token?.spans[0].byte_range().start..g.gt_token.span.byte_range().end;
            edits.push(span);
        }
    }
    if edits.is_empty() {
        return None;
    }
    let mut text = source.to_owned();
    for range in edits.into_iter().rev() {
        let fragment = text.get(range.clone())?;
        if !fragment.starts_with("::<") || !fragment.ends_with('>') {
            return None;
        }
        text.replace_range(range, "");
    }
    remap::parse_fragment(&text, tab)
}

pub(crate) fn parse(sources: Vec<Source>, collect: bool) -> ParsedPackage {
    let mut tab = Symbols::new(&rustlight::util::initial_symtab());
    let mut mods = Modules::new();
    let mut declarations = Modules::new();
    let mut effects = Vec::new();
    let mut proven = BTreeMap::new();
    let mut layout = Vec::new();
    for src in sources {
        let mut parts = Vec::new();
        // Older Stage 1 exports had no raw-module marker. The same syntactic
        // evidence (an unconditional Clone returning *self) works in either case.
        if collect && src.source.contains("impl") && src.source.contains("Clone") {
            raw_copy::collect(&src.module, &src.source, &mut proven);
        }
        if src.source.lines().next() == Some("// @isabelle2rust:raw_code_module")
            || src
                .source
                .lines()
                .any(|l| l.trim() == "// @isabelle2rust:compound_where")
        {
            if collect {
                for f in split(&src.source) {
                    raw_impl_effects(f, &mut effects);
                    collect_facts(f, &src.module, &mut tab, &mut declarations);
                }
            }
            parts.push(Part::Original(src.source));
        } else {
            for fragment in split(&src.source) {
                if fragment.trim().is_empty() {
                    continue;
                }
                let parsed = if fragment.trim_start().starts_with("#!") {
                    None
                } else {
                    remap::parse_fragment(fragment, &mut tab)
                        .or_else(|| typed_variant(fragment, &mut tab))
                };
                match parsed {
                    Some(module) => {
                        parts.push(Part::Parsed(mods.len()));
                        mods.push((src.module.clone(), module));
                    }
                    None => {
                        if collect {
                            raw_impl_effects(fragment, &mut effects);
                            collect_facts(fragment, &src.module, &mut tab, &mut declarations);
                        }
                        parts.push(Part::Original(fragment.to_owned()));
                    }
                }
            }
        }
        layout.push((src.module, parts));
    }
    let mut s = tab;
    s.intern("crate");
    for (name, Module::Module(path, _)) in &mut mods {
        *path = list(name.split("::").skip(1).map(|n| s.intern(n)).collect());
    }

    ParsedPackage {
        mods,
        layout,
        symbols: s,
        raw: RawFacts {
            declarations,
            effects,
            proven,
        },
    }
}
