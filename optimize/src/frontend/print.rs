use super::*;
use crate::transform::*;
pub(crate) fn render(
    layout: Layout,
    mods: Modules,
    s: Symbols,
    mut report: serde_json::Value,
    check: bool,
    format: bool,
) -> Result<ResultPackage, String> {
    let tab = s.table();
    let mut modules: Vec<_> = mods.into_iter().map(|(_, m)| Some(m)).collect();
    let mut files = Vec::new();
    let mut coverage = Vec::new();
    for (m, parts) in layout {
        let mut source = String::new();
        let mut printed = String::new();
        let flush = |source: &mut String, printed: &mut String| -> Result<(), String> {
            if !printed.is_empty() {
                if format {
                    let formatted =
                        format::format_printed(printed).map_err(|e| format!("{m}: {e}"))?;
                    if !source.is_empty() && !source.ends_with('\n') {
                        source.push('\n');
                    }
                    source.push_str(&formatted);
                } else {
                    source.push_str(printed);
                }
                printed.clear();
            }
            Ok(())
        };
        let mut parsed = 0;
        let mut raw = 0;
        let mut original = Vec::new();
        for p in parts {
            match p {
                Part::Original(text) => {
                    flush(&mut source, &mut printed)?;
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
                        rustlight::printer::print_module(tab.clone(), modules[i].take().unwrap());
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
        flush(&mut source, &mut printed)?;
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
