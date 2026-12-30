use super::*;
use crate::transform::*;
use std::collections::VecDeque;
use std::thread;

// Keep generated AST nodes (and their Rc lists) on the analysis thread.
// A bounded queue of text-only jobs lets rustfmt overlap the next module's
// printing. Drain in input order even if a later file finishes first.
enum Piece {
    Original(String),
    Printed(String),
}
fn finish(
    pieces: Vec<Piece>,
    module: String,
    parsed: usize,
    raw: usize,
    format: bool,
    mode: FormatMode,
) -> Result<Output, String> {
    let mut source = String::new();
    for piece in pieces {
        match piece {
            Piece::Printed(text) if format => {
                let formatted =
                    format::format_printed(&text, mode).map_err(|e| format!("{module}: {e}"))?;
                if !source.is_empty() && !source.ends_with('\n') {
                    source.push('\n');
                }
                source.push_str(&formatted);
            }
            Piece::Original(text) | Piece::Printed(text) => source.push_str(&text),
        }
    }
    Ok(Output {
        source,
        parsed,
        raw,
    })
}

pub(crate) fn render(
    layout: Layout,
    mods: Modules,
    s: Symbols,
    mut report: serde_json::Value,
    check: bool,
    format: bool,
    mode: FormatMode,
) -> Result<ResultPackage, String> {
    let mut modules: Vec<_> = mods.into_iter().map(|(_, m)| Some(m)).collect();
    let mut files = Vec::new();
    let mut coverage = Vec::new();
    thread::scope(|scope| -> Result<(), String> {
        let mut pending = VecDeque::new();
        for (m, parts) in layout {
            let mut pieces = Vec::new();
            let mut printed = String::new();
            let flush = |parts: &mut Vec<Piece>, text: &mut String| {
                if !text.is_empty() {
                    parts.push(Piece::Printed(std::mem::take(text)));
                }
            };
            let mut parsed = 0;
            let mut raw = 0;
            let mut original = Vec::new();
            let macros = parts.iter().filter(|p| matches!(p, Part::ParsedMacro(_))).count();
            for p in parts {
                match p {
                    Part::Original(text) | Part::ParsedMacro(text) => {
                        flush(&mut pieces, &mut printed);
                        original.push(
                            text.trim_start()
                                .lines()
                                .next()
                                .unwrap_or("")
                                .chars()
                                .take(120)
                                .collect::<String>(),
                        );
                        pieces.push(Piece::Original(text));
                        raw += 1;
                    }
                    Part::Parsed(i) => {
                        let (tab, bytes) = remap::print_fragment(modules[i].take().unwrap(), &s);
                        if check
                            && matches!(
                                rustlight::parser::parse_module(tab.clone(), bytes.clone()),
                                Opt::None
                            )
                        {
                            return Err(format!("cannot reparse printed fragment {i} in {m}"));
                        }
                        let bytes = vec(bytes);
                        let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
                        if format
                            && !printed.is_empty()
                            && (printed.ends_with("}\n") || text.ends_with("}\n"))
                        {
                            printed.push('\n');
                        }
                        printed.push_str(text);
                        parsed += 1;
                    }
                }
            }
            flush(&mut pieces, &mut printed);
            coverage.push(serde_json::json!({"module":m,"parsed_fragments":parsed,"original_fragments":raw,"original_items":original,"parsed_macro_fragments":macros}));
            let job = move || finish(pieces, m, parsed, raw, format, mode);
            if !format {
                files.push(job()?);
                continue;
            }
            pending.push_back(
                thread::Builder::new()
                    .stack_size(64 * 1024 * 1024)
                    .spawn_scoped(scope, job)
                    .map_err(|e| e.to_string())?,
            );
            if pending.len() >= 3 {
                files.push(
                    pending
                        .pop_front()
                        .unwrap()
                        .join()
                        .map_err(|_| "formatter panicked")??,
                );
            }
        }
        for job in pending {
            files.push(job.join().map_err(|_| "formatter panicked")??);
        }
        Ok(())
    })?;
    report["files"] = coverage.into();
    Ok(ResultPackage { files, report })
}
