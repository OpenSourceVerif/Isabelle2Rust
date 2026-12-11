//! Ownership optimization on the split Isabelle export. The public legacy
//! functions in the crate root accept the previous RustModule API.
mod aliases;
mod borrow;
mod cleanup;
mod copy;
mod ownership;
mod package;
mod raw_copy;
mod resolve;
mod tree;
use package::*;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use resolve::*;
use std::str::FromStr;
use tree::*;

#[derive(Default, Clone, Copy)]
pub struct Options {
    pub analysis_only: bool,
    pub disable_copy: bool,
    pub keep_unused_copy: bool,
    pub disable_mut: bool,
    pub disable_borrow: bool,
    pub disable_prefer_owned: bool,
    pub disable_last_use: bool,
    pub disable_binding_cleanup: bool,
    pub disable_closure: bool,
    pub disable_match_cleanup: bool,
}
pub struct Source {
    pub module: String,
    pub source: String,
}
pub struct Output {
    pub source: String,
    pub parsed: usize,
    pub raw: usize,
}
pub struct ResultPackage {
    pub files: Vec<Output>,
    pub report: serde_json::Value,
}

enum Part {
    Original(String),
    Parsed(usize),
}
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
        let Some(tr) = (i..split)
            .filter_map(ident)
            .find(|v| matches!(v.as_str(), "Drop" | "Clone" | "Copy"))
        else {
            return;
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
fn collect_facts(fragment: &str, module: &str, tab: &mut Symtab, facts: &mut Modules) {
    if let Some(header) = declaration(fragment) {
        if let Opt::Some((next, tree)) =
            rustlight::Parser::parse_module(tab.clone(), List::from_source(header.as_bytes()))
        {
            *tab = next;
            facts.push((module.into(), tree));
        }
    }
}
fn top_functions(items: &mut List<Item>, mut f: impl FnMut(&mut FnDecl)) {
    each(items, |item| match item {
        Item::IFn(decl) => f(decl),
        Item::IImpl(_, _, _, _, _, fs) => each(fs, &mut f),
        _ => (),
    });
}
fn functions(items: &mut List<Item>, mut f: impl FnMut(&mut FnDecl)) {
    struct Nested<'a, F>(&'a mut F);
    impl<F: FnMut(&mut FnDecl)> Visit for Nested<'_, F> {
        fn function(&mut self, decl: &mut FnDecl) {
            (self.0)(decl);
            let FnDecl::FnDecl(_, _, _, body) = decl;
            self.block(body);
        }
    }
    top_functions(items, |decl| Nested(&mut f).function(decl));
}
pub fn optimize(sources: Vec<Source>, options: Options) -> Result<ResultPackage, String> {
    std::thread::Builder::new()
        .name("rustlight-stage2".into())
        .stack_size(256 * 1024 * 1024)
        .spawn(move || optimize_package(sources, options))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Stage 2 worker panicked".to_owned())?
}
fn optimize_package(sources: Vec<Source>, options: Options) -> Result<ResultPackage, String> {
    let mut tab = rustlight::RL_Ident::initial_symtab();
    let mut mods = Modules::new();
    let mut declarations = Modules::new();
    let mut effects = Vec::new();
    let mut proven = BTreeMap::new();
    let mut layout = Vec::new();
    for src in sources {
        let mut parts = Vec::new();
        if src.source.lines().next() == Some("// @isabelle2rust:raw_code_module")
            || src
                .source
                .lines()
                .any(|l| l.trim() == "// @isabelle2rust:compound_where")
        {
            raw_copy::collect(&src.module, &src.source, &mut proven);
            for f in split(&src.source) {
                raw_impl_effects(f, &mut effects);
                collect_facts(f, &src.module, &mut tab, &mut declarations);
            }
            parts.push(Part::Original(src.source));
        } else {
            for fragment in split(&src.source) {
                if fragment.trim().is_empty() {
                    continue;
                }
                let parsed = if fragment.trim_start().starts_with("#!") {
                    Opt::None
                } else {
                    rustlight::Parser::parse_module(
                        tab.clone(),
                        List::from_source(fragment.as_bytes()),
                    )
                };
                match parsed {
                    Opt::Some((next, module)) => {
                        tab = next;
                        parts.push(Part::Parsed(mods.len()));
                        mods.push((src.module.clone(), module));
                    }
                    Opt::None => {
                        raw_impl_effects(fragment, &mut effects);
                        collect_facts(fragment, &src.module, &mut tab, &mut declarations);
                        parts.push(Part::Original(fragment.to_owned()));
                    }
                }
            }
        }
        layout.push((src.module, parts));
    }
    let mut s = Symbols::new(&tab);
    s.intern("crate");
    for (name, Module::Module(path, _)) in &mut mods {
        *path = list(name.split("::").skip(1).map(|n| s.intern(n)).collect());
    }
    let editable = mods.len();
    mods.append(&mut declarations);
    let mut index = Index::new(&mut mods, &s);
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
    let mut report = pipeline(&mut mods, &mut s, &mut index, options)?;
    if options.analysis_only {
        report["files"]=layout.iter().map(|(name,parts)|{
            let parsed=parts.iter().filter(|p|matches!(p,Part::Parsed(_))).count();
            serde_json::json!({"module":name,"parsed_fragments":parsed,"original_fragments":parts.len()-parsed})
        }).collect();
        return Ok(ResultPackage {
            files: Vec::new(),
            report,
        });
    }
    let tab = s.table();
    let mut modules: Vec<_> = mods.into_iter().map(|(_, m)| Some(m)).collect();
    let mut files = Vec::new();
    let mut coverage = Vec::new();
    for (m, parts) in layout {
        let mut source = String::new();
        let mut parsed = 0;
        let mut raw = 0;
        let mut original = Vec::new();
        for p in parts {
            match p {
                Part::Original(text) => {
                    original.push(
                        text.trim_start()
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(120)
                            .collect::<String>(),
                    );
                    source.push_str(&text);
                    raw += 1;
                }
                Part::Parsed(i) => {
                    let bytes =
                        rustlight::Printer::print_module(tab.clone(), modules[i].take().unwrap());
                    source.push_str(std::str::from_utf8(&vec(bytes)).map_err(|e| e.to_string())?);
                    parsed += 1;
                }
            }
        }
        coverage.push(serde_json::json!({"module":m,"parsed_fragments":parsed,"original_fragments":raw,"original_items":original}));
        files.push(Output {
            source,
            parsed,
            raw,
        });
    }
    report["files"] = coverage.into();
    Ok(ResultPackage { files, report })
}
fn pipeline(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &mut Index,
    options: Options,
) -> Result<serde_json::Value, String> {
    scopes(mods, s, |m, items| {
        top_functions(items, |f| Resolver::new(m, s, index).function(f))
    });
    let analysis = analysis(mods, s, index);
    if options.analysis_only {
        let mut records = Vec::new();
        scopes(mods, s, |m, items| {
            functions(items, |f| {
                let c = Context {
                    module: m,
                    index: index,
                    symbols: s,
                };
                let (_, reads) = ownership::last_use(
                    &mut f.clone(),
                    &c,
                    !options.disable_copy,
                    !options.disable_last_use,
                );
                let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
                records.push(serde_json::json!({"function":qname(m,s.name(*n)),"clone_sites_reverse_order":reads}));
            })
        });
        return Ok(serde_json::json!({"functions":analysis,"last_use":records}));
    }
    if !options.disable_match_cleanup {
        cleanup::matches(mods, s, index);
    }
    if !options.disable_copy {
        copy::apply(mods, s, index, options.keep_unused_copy);
    }
    let mut moves = 0;
    let mut mutations = 0;
    let mut last_use_report = Vec::new();
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            symbols: s,
            index: index,
        };
        functions(items, |f| {
            if !options.disable_mut {
                mutations += ownership::mutation(f, &c);
            }
            let (removed, reads) =
                ownership::last_use(f, &c, !options.disable_copy, !options.disable_last_use);
            moves += removed;
            let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
            last_use_report.push(serde_json::json!({"function":qname(m,s.name(*n)),"clone_sites_reverse_order":reads}));
        });
    });
    let borrowed = if options.disable_borrow {
        0
    } else {
        borrow::borrow(mods, s, index, !options.disable_prefer_owned)?
    };
    cleanup::finish(mods, s, index, options);
    Ok(
        serde_json::json!({"functions":analysis,"last_use":last_use_report,"mutations":mutations,"clones_removed":moves,"borrowed_parameters":borrowed}),
    )
}

/// Optimize a package that a caller already parsed with the generated frontend.
/// The returned modules retain their original paths and share one symbol table.
pub fn optimize_crate(
    input: Crate,
    options: Options,
) -> Result<(Crate, serde_json::Value), String> {
    let pristine = options.analysis_only.then(|| input.clone());
    let Crate::Crate(table, modules) = input;
    let mut symbols = Symbols::new(&table);
    symbols.intern("crate");
    let mut modules: Modules = vec(modules)
        .into_iter()
        .map(|module| {
            let Module::Module(path, _) = &module;
            let name = vec(path.clone())
                .into_iter()
                .fold(String::from("crate"), |name, id| {
                    qname(&name, symbols.name(id))
                });
            (name, module)
        })
        .collect();
    let mut index = Index::new(&mut modules, &symbols);
    let report = pipeline(&mut modules, &mut symbols, &mut index, options)?;
    Ok((
        pristine.unwrap_or_else(|| {
            Crate::Crate(
                symbols.table(),
                list(modules.into_iter().map(|(_, m)| m).collect()),
            )
        }),
        report,
    ))
}
fn analysis(mods: &mut Modules, s: &Symbols, index: &Index) -> Vec<serde_json::Value> {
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
                    "type":facts.types.get(id).map(|t|String::from_utf8(vec(rustlight::Printer::type_text(s.table(),t.clone()))).unwrap()),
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
