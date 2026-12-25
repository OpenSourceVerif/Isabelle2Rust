//! Compare the free public function signatures of two generated frontends.
use std::{collections::BTreeMap, fs, path::Path};
fn collect(items: &[syn::Item], src: &str, prefix: &str, out: &mut BTreeMap<String, String>) {
    for item in items {
        match item {
            syn::Item::Mod(m) => {
                if let Some((_, body)) = &m.content {
                    collect(body, src, &format!("{prefix}::{}", m.ident), out);
                }
            }
            syn::Item::Fn(f) if matches!(f.vis, syn::Visibility::Public(_)) => {
                let start = f.sig.fn_token.span.byte_range().start;
                let end = f.block.brace_token.span.open().byte_range().start;
                let sig = src[start..end]
                    .split_whitespace()
                    .collect::<String>()
                    .replace(",)", ")")
                    .replace(",>", ">");
                let key = format!("{prefix}::{}", f.sig.ident);
                assert!(out.insert(key, sig.trim_end_matches(',').into()).is_none());
            }
            _ => (),
        }
    }
}
fn api(root: &Path) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    for file in ["runtime", "parser", "printer", "util"] {
        let source = fs::read_to_string(root.join(format!("src/{file}.rs"))).unwrap();
        collect(
            &syn::parse_file(&source).unwrap().items,
            &source,
            file,
            &mut result,
        );
    }
    result
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    let a = api(Path::new(&args.next().unwrap()));
    let b = api(Path::new(&args.next().unwrap()));
    assert!(!a.is_empty());
    for (key, sig) in &a {
        assert_eq!(Some(sig), b.get(key), "{key}");
    }
    assert_eq!(a.len(), b.len());
    println!("{} public function signatures equal", a.len());
}
