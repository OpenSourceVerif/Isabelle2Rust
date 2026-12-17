use super::*;
use crate::transform::*;
pub(crate) fn render(
    layout: Layout,
    mods: Modules,
    s: Symbols,
    mut report: serde_json::Value,
    check: bool,
) -> Result<ResultPackage, String> {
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
                        rustlight::printer::print_module(tab.clone(), modules[i].take().unwrap());
                    if check
                        && matches!(
                            rustlight::parser::parse_module(tab.clone(), bytes.clone()),
                            Opt::None
                        )
                    {
                        return Err(format!("cannot reparse printed fragment {i} in {m}"));
                    }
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
