use crate::passes::*;
use crate::{analysis::*, frontend::*, transform::*};
mod options;
mod report;
pub use options::Options;
use report::analysis;
pub fn optimize(sources: Vec<Source>, options: Options) -> Result<ResultPackage, String> {
    run(sources, Some(options), false)
}
/// Print and reparse editable fragments, without analysis or rewriting.
pub fn roundtrip(sources: Vec<Source>) -> Result<ResultPackage, String> {
    run(sources, None, false)
}
/// Emit a formatted package for disk. None selects the roundtrip path.
pub fn emit(sources: Vec<Source>, options: Option<Options>) -> Result<ResultPackage, String> {
    run(sources, options, true)
}
fn run(
    sources: Vec<Source>,
    options: Option<Options>,
    format: bool,
) -> Result<ResultPackage, String> {
    std::thread::Builder::new()
        .name("rustlight-stage2".into())
        .stack_size(256 * 1024 * 1024)
        .spawn(move || optimize_package(sources, options, format))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Stage 2 worker panicked".to_owned())?
}
fn optimize_package(
    sources: Vec<Source>,
    options: Option<Options>,
    format: bool,
) -> Result<ResultPackage, String> {
    let ParsedPackage {
        mut mods,
        layout,
        symbols: mut s,
        raw,
    } = parse(
        sources,
        options.is_some(),
        options.is_some_and(|o| o.hol_values),
    );
    let Some(options) = options else {
        return render(
            layout,
            mods,
            s,
            serde_json::json!({"mode":"roundtrip"}),
            true,
            format,
            FormatMode::Default,
        );
    };
    let mut index = build_index(&mut mods, &s, raw);
    // A body preserved as source can take function values or call through
    // imports. It cannot participate in R-Call.
    for (module, parts) in &layout {
        for part in parts {
            if let Part::Original(text) | Part::ParsedMacro(text) = part {
                index.protect_original(module, text, &s);
            }
        }
    }
    let mut report = pipeline(&mut mods, &mut s, &mut index, options)?;
    if options.analysis_only {
        report["files"]=layout.iter().map(|(name,parts)|{
            let parsed=parts.iter().filter(|p|matches!(p,Part::Parsed(_))).count();
            let macros = parts.iter().filter(|p| matches!(p, Part::ParsedMacro(_))).count();
            serde_json::json!({"module":name,"parsed_fragments":parsed,"original_fragments":parts.len()-parsed,
                              "parsed_macro_fragments":macros})
        }).collect();
        return Ok(ResultPackage {
            files: Vec::new(),
            report,
        });
    }
    let mode = if options.hol_values {
        FormatMode::HolValues
    } else if options.preserve_api {
        FormatMode::PreserveApi
    } else {
        FormatMode::Default
    };
    render(layout, mods, s, report, false, format, mode)
}
fn pipeline(
    mods: &mut Modules,
    s: &mut Symbols,
    index: &mut Index,
    options: Options,
) -> Result<serde_json::Value, String> {
    if options.hol_values && options.preserve_api {
        return Err("closed HOL exports cannot preserve an open Rust API".into());
    }
    index.hol_values = options.hol_values;
    index.preserve_api = options.preserve_api;
    scopes(mods, s, |m, items| {
        top_functions(items, |f| Resolver::new(m, s, index).function(f))
    });
    let diagnose = options.analysis_only || !options.omit_diagnostics;
    let analysis = diagnose.then(|| analysis(mods, s, index));
    if options.analysis_only {
        let mut records = Vec::new();
        scopes(mods, s, |m, items| {
            functions(items, |f| {
                let c = Context {
                    module: m,
                    index,
                    symbols: s,
                };
                let (_, reads) = last_use::last_use(
                    &mut f.clone(),
                    &c,
                    !options.disable_copy,
                    !options.disable_last_use,
                    diagnose,
                );
                let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
                records.push(serde_json::json!({"function":qname(m,s.name(*n)),"clone_sites_reverse_order":reads}));
            })
        });
        return Ok(serde_json::json!({"functions":analysis,"last_use":records}));
    }
    let mut audit = report::Audit::new(mods, s, diagnose);

    // The published RustLightAST bootstrap fixes the earlier match order
    // and printed layout. Normal exports retain matches through Borrow.
    if options.preserve_api && !options.disable_match_cleanup {
        cleanup::matches(mods, s, index);
        audit.record("match", mods, s);
    }
    if !options.disable_copy && !options.preserve_api {
        copy::apply(mods, s, index, options.keep_unused_copy);
    }
    audit.record("copy", mods, s);
    let mut moves = 0;
    let mut mutations = 0;
    if !options.disable_mut {
        scopes(mods, s, |m, items| {
            let c = Context {
                module: m,
                symbols: s,
                index,
            };
            functions(items, |f| mutations += mutation::mutation(f, &c));
        });
    }
    audit.record("mutation", mods, s);
    let mut last_use_report = Vec::new();
    scopes(mods, s, |m, items| {
        let c = Context {
            module: m,
            symbols: s,
            index,
        };
        functions(items, |f| {
            let (removed, reads) = last_use::last_use(
                f,
                &c,
                !options.disable_copy,
                !options.disable_last_use,
                diagnose,
            );
            moves += removed;
            if !diagnose {
                return;
            }
            let FnDecl::FnDecl(_, _, FnSig::FnSig(n, ..), _) = f;
            last_use_report.push(serde_json::json!({"function":qname(m,s.name(*n)),"clone_sites_reverse_order":reads}));
        });
    });
    audit.record("last_use", mods, s);
    let borrowed = if options.disable_borrow {
        0
    } else {
        borrow::borrow(
            mods,
            s,
            index,
            !options.disable_prefer_owned,
            options.preserve_api,
        )?
    };
    if borrowed > 0 {
        index.funcs.extend(Index::new(mods, s).funcs);
    }
    audit.record("borrow", mods, s);
    cleanup::finish(mods, s, index, options);
    audit.record("cleanup", mods, s);
    if !diagnose {
        return Ok(serde_json::json!({}));
    }
    Ok(
        serde_json::json!({"functions":analysis,"last_use":last_use_report,"mutations":mutations,"clone_audit":audit.finish(),"clones_removed":moves,"borrowed_parameters":borrowed}),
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
