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
pub(super) fn declaration(fragment: &str) -> Option<String> {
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

fn contains_macro(items: &List<Item>) -> bool {
    // Do not rewrite bindings read by an unexpanded assertion or change
    // the diagnostic spelling captured by the macro.
    struct HasStatementMacro(bool);
    impl Visit for HasStatementMacro {
        fn statement_macro(&mut self) {
            self.0 = true;
        }
    }
    fn has_macro(item: &mut Item) -> bool {
        match item {
            Item::IMacro(_) => true,
            Item::IImpl(_, _, _, _, _, items) => contains_macro(items),
            Item::IFn(f) => {
                let mut probe = HasStatementMacro(false);
                probe.function(f);
                probe.0
            }
            Item::IConst(_, _, _, e) => {
                let mut probe = HasStatementMacro(false);
                probe.expr(e);
                probe.0
            }
            Item::IAttributed(_, inner) => has_macro(inner),
            Item::IModuleLints(_, inner) => contains_macro(inner),
            Item::IMod(_, _, inner) => match inner.as_ref() {
                Opt::Some(body) => contains_macro(body),
                Opt::None => false,
            },
            _ => false,
        }
    }
    let mut iter = items.clone();
    while let Some(mut item) = iter.pop() {
        if has_macro(&mut item) {
            return true;
        }
    }
    false
}

pub(crate) fn parse(sources: Vec<Source>, collect: bool, hol_values: bool) -> ParsedPackage {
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
            let fragments = split(&src.source);
            for &fragment in &fragments {
                if fragment.trim().is_empty() {
                    continue;
                }
                let parsed = if fragment.trim_start().starts_with("#!") {
                    None
                } else {
                    remap::parse_fragment(fragment, &mut tab).or_else(|| {
                        normalization::recover(fragment, &fragments, &mut tab, hol_values)
                    })
                };
                match parsed {
                    Some(Module::Module(_, items)) if contains_macro(&items) => {
                        parts.push(Part::ParsedMacro(fragment.to_owned()));
                    }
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
