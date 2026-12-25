use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use isabelle2rust_optimize::stage2;
const OPT_DIR_NAME: &str = "opt";

fn main() -> ExitCode {
    match run() {
        Ok(summary) if summary.analysis_only => ExitCode::SUCCESS,
        Ok(summary) => {
            println!(
                "opt finished: wrote {} source file(s) into {}",
                summary.optimized,
                summary.output_root.display()
            );
            println!("generated {}", summary.opt_manifest.display());
            println!("run optimized code with: cargo run-opt");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("opt failed: {err}");
            ExitCode::FAILURE
        }
    }
}

struct Config {
    roundtrip: bool,
    target: PathBuf,
    output_root: Option<PathBuf>,
    keep_unused_copy: bool,
    analysis_report: Option<PathBuf>,
    pipeline: PipelineOptions,
}

type PipelineOptions = stage2::Options;

struct Summary {
    analysis_only: bool,
    output_root: PathBuf,
    opt_manifest: PathBuf,
    analysis_report: Option<PathBuf>,
    optimized: usize,
}

fn run() -> Result<Summary, String> {
    let config = parse_args()?;
    let package_root = find_package_root(&config.target)?;
    let source_root = package_root.join("src");

    if !source_root.is_dir() {
        return Err(format!(
            "expected a Cargo package with a src directory, but {} does not exist",
            source_root.display()
        ));
    }

    let cwd = env::current_dir().map_err(|err| err.to_string())?;
    let output_root = config
        .output_root
        .map(|path| absolute_path_from(&path, &cwd))
        .unwrap_or_else(|| package_root.join(OPT_DIR_NAME));

    if output_root == package_root {
        return Err("output directory must be different from the source package".to_string());
    }

    let opt_manifest = output_root.join("Cargo.toml");
    let mut summary = Summary {
        analysis_only: config.pipeline.analysis_only,
        output_root,
        opt_manifest,
        analysis_report: config.analysis_report,
        optimized: 0,
    };
    write_optimized_sources(
        &source_root,
        config.roundtrip,
        config.keep_unused_copy,
        config.pipeline,
        &mut summary,
    )?;
    if !summary.analysis_only {
        write_opt_manifest(&package_root, &summary)?;
    }

    if summary.optimized == 0 {
        return Err(format!(
            "no Rust source files found under {}",
            source_root.display()
        ));
    }

    Ok(summary)
}

fn parse_args() -> Result<Config, String> {
    // Cargo invokes external subcommands as `cargo-opt opt ...`.
    // Local Cargo aliases usually invoke this binary through `cargo run`,
    // which passes no subcommand name. Supporting both forms keeps the tool
    // flexible.
    let mut target = None;
    let mut output_root = None;
    let mut roundtrip = false;
    let mut keep_unused_copy = false;
    let mut analysis_report = None;
    let mut pipeline = PipelineOptions::default();
    let mut args = env::args_os().skip(1).filter(|arg| arg != "opt").peekable();

    while let Some(arg) = args.next() {
        if arg == "--out-dir" {
            let value = args
                .next()
                .ok_or_else(|| "--out-dir requires a path".to_string())?;
            output_root = Some(PathBuf::from(value));
        } else if let Some(value) = arg.to_str().and_then(|arg| arg.strip_prefix("--out-dir=")) {
            output_root = Some(PathBuf::from(value));
        } else if arg == "--roundtrip" {
            roundtrip = true;
        } else if arg == "--analysis-only" {
            pipeline.analysis_only = true;
        } else if arg == "--analysis-report" {
            analysis_report = Some(PathBuf::from(
                args.next().ok_or("--analysis-report requires a path")?,
            ));
        } else if arg == "--keep-unused-copy" {
            keep_unused_copy = true;
        } else if arg == "--hol-values" {
            pipeline.hol_values = true;
        } else if arg == "--preserve-api" {
            pipeline.preserve_api = true;
        } else if arg == "--disable-copy" {
            pipeline.disable_copy = true;
        } else if arg == "--disable-borrow" {
            pipeline.disable_borrow = true;
        } else if arg == "--disable-prefer-owned" {
            pipeline.disable_prefer_owned = true;
        } else if arg == "--disable-mut" {
            pipeline.disable_mut = true;
        } else if arg == "--disable-last-use" {
            pipeline.disable_last_use = true;
        } else if arg == "--disable-closure" {
            pipeline.disable_closure = true;
        } else if arg == "--disable-binding-cleanup" {
            pipeline.disable_binding_cleanup = true;
        } else if arg == "--disable-closure-cleanup" {
            // Retain the earlier fine-grained spelling as an alias.
            pipeline.disable_closure = true;
        } else if arg == "--disable-match-cleanup" {
            pipeline.disable_match_cleanup = true;
        } else if arg == "--disable-literal-packing" {
            pipeline.disable_literal_packing = true;
        } else if arg == "-h" || arg == "--help" {
            return Err(help_text());
        } else if target.is_none() {
            target = Some(PathBuf::from(arg));
        } else {
            return Err(format!(
                "unexpected argument {}; use: cargo opt [package-path] [--out-dir path] [--hol-values | --preserve-api] [--keep-unused-copy] [--disable-copy] [--disable-borrow] [--disable-prefer-owned] [--disable-mut] [--disable-last-use] [--disable-closure] [diagnostic options]",
                PathBuf::from(arg).display()
            ));
        }
    }

    if pipeline.hol_values && pipeline.preserve_api {
        return Err(
            "--hol-values requires a closed export and conflicts with --preserve-api".into(),
        );
    }
    if roundtrip && (pipeline != PipelineOptions::default() || keep_unused_copy) {
        return Err("--roundtrip cannot be combined with analysis or pass options".into());
    }
    Ok(Config {
        roundtrip,
        target: target.unwrap_or(env::current_dir().map_err(|err| err.to_string())?),
        output_root,
        keep_unused_copy,
        analysis_report,
        pipeline,
    })
}

fn help_text() -> String {
    "usage: cargo opt [package-path] [--out-dir path] [--hol-values | --preserve-api] [--keep-unused-copy] [--disable-copy] [--disable-borrow] [--disable-prefer-owned] [--disable-mut] [--disable-last-use] [--disable-closure] [diagnostic options]\n\
     writes optimized Rust files to <package-path>/opt/src by default\n\
     and generates <package-path>/opt/Cargo.toml for cargo run-opt\n\
     --roundtrip prints and reparses without optimization\n\
     --analysis-only analyzes the input without writing a crate\n\
     --analysis-report PATH writes the package analysis as JSON\n\
     --keep-unused-copy keeps generated _copy functions even when no call site uses them\n\
     --hol-values uses the closed HOL value contract and rewrites exported signatures in place\n\
     --preserve-api keeps derives, bounds and aliases and restricts new helpers to the crate\n\
     --disable-copy skips Copyability recovery\n\
     --disable-borrow skips Borrow analysis and rewriting\n\
     --disable-prefer-owned keeps Borrow enabled but disables its PreferOwned profitability judgment\n\
     --disable-mut skips M-Shadow/M-Mut recovery\n\
     --disable-last-use skips last-use clone elimination\n\
     --disable-closure skips closure cleanup\n\
     --disable-binding-cleanup skips trailing-binding cleanup only (diagnostic option)\n\
     --disable-closure-cleanup is an alias for --disable-closure\n\
     --disable-match-cleanup skips final match cleanup (diagnostic option)\n\
     --disable-literal-packing keeps expanded HOL string constructors"
        .to_string()
}

fn find_package_root(start: &Path) -> Result<PathBuf, String> {
    // Walk upward until a Cargo.toml is found, so the tool can be run from any
    // subdirectory inside the target package.
    let start = if start.is_file() {
        start.parent().unwrap_or(start)
    } else {
        start
    };

    let mut current = start
        .canonicalize()
        .map_err(|err| format!("failed to resolve {}: {err}", start.display()))?;

    loop {
        if current.join("Cargo.toml").is_file() {
            return Ok(current);
        }
        if !current.pop() {
            return Err(format!(
                "could not find Cargo.toml from {} or any parent directory",
                start.display()
            ));
        }
    }
}

fn write_optimized_sources(
    source_root: &Path,
    roundtrip: bool,
    keep_unused_copy: bool,
    pipeline: PipelineOptions,
    summary: &mut Summary,
) -> Result<(), String> {
    let mut sources = rust_sources_under(source_root)?;
    sources.sort();
    let mut inputs = Vec::new();
    for path in &sources {
        let rel = relative_to(path, source_root);
        let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        ensure_stable_source(path, &source)?;
        inputs.push(stage2::Source {
            module: module_path_from_relative(&rel).join("::"),
            source,
        });
    }
    let options = (!roundtrip).then_some(stage2::Options {
        keep_unused_copy,
        omit_diagnostics: summary.analysis_report.is_none() && !pipeline.analysis_only,
        ..pipeline
    });
    let mut package = stage2::emit(inputs, options)?;
    if let Some(rows) = package.report["files"].as_array_mut() {
        for (row, path) in rows.iter_mut().zip(&sources) {
            row["path"] = format!("src/{}", relative_to(path, source_root).display()).into();
        }
    }
    if pipeline.analysis_only {
        summary.optimized = sources.len();
        if summary.analysis_report.is_none() {
            println!(
                "{}",
                serde_json::to_string_pretty(&package.report).map_err(|e| e.to_string())?
            );
        }
    }
    for (path, file) in sources.iter().zip(package.files) {
        let rel = relative_to(path, source_root);
        write_file(
            &summary.output_root.join("src").join(&rel),
            file.source.as_bytes(),
        )?;
        println!(
            "src/{}: {} parsed, {} original fragments",
            rel.display(),
            file.parsed,
            file.raw
        );
        summary.optimized += 1;
    }
    if let Some(path) = &summary.analysis_report {
        write_file(
            path,
            serde_json::to_string_pretty(&package.report)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
    }
    Ok(())
}

fn rust_sources_under(root: &Path) -> Result<Vec<PathBuf>, String> {
    // Use an explicit stack instead of recursion to collect every Rust file in
    // src, including nested module directories.
    let mut pending = vec![root.to_path_buf()];
    let mut sources = Vec::new();

    while let Some(path) = pending.pop() {
        let entries = fs::read_dir(&path)
            .map_err(|err| format!("failed to read directory {}: {err}", path.display()))?;

        for entry in entries {
            let entry = entry.map_err(|err| err.to_string())?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|err| format!("failed to inspect {}: {err}", path.display()))?;

            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() && is_input_rust_file(&path) {
                sources.push(path);
            }
        }
    }

    Ok(sources)
}

fn write_opt_manifest(package_root: &Path, summary: &Summary) -> Result<(), String> {
    let manifest_path = package_root.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|err| format!("failed to read {}: {err}", manifest_path.display()))?;
    let lib_path = summary.output_root.join("src").join("lib.rs");

    if !lib_path.is_file() {
        return Err(format!(
            "cannot generate optimized Cargo.toml: optimized crate entry {} does not exist",
            lib_path.display()
        ));
    }

    write_file(&summary.opt_manifest, manifest.as_bytes())
}

fn write_file(output_path: &Path, contents: &[u8]) -> Result<(), String> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }

    fs::write(output_path, contents)
        .map_err(|err| format!("failed to write {}: {err}", output_path.display()))
}

fn ensure_stable_source(source_path: &Path, source: &str) -> Result<(), String> {
    for (index, line) in source.lines().enumerate() {
        let compact = line
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        if compact.starts_with("#![feature(") {
            return Err(format!(
                "{}:{} enables an unstable Rust feature; Stage 2 accepts stable Rust sources only",
                source_path.display(),
                index + 1
            ));
        }
    }
    Ok(())
}

fn is_input_rust_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("rs"))
        && (!is_generated_rust_file(path) || path.ends_with("src/bin/cargo-opt.rs"))
}

fn is_generated_rust_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("rs"))
        && path
            .file_stem()
            .and_then(OsStr::to_str)
            .is_some_and(|stem| stem.ends_with("-opt"))
}

fn module_path_from_relative(relative_path: &Path) -> Vec<String> {
    let mut module_path = vec!["crate".to_string()];
    let mut components = relative_path
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect::<Vec<_>>();

    let Some(file_name) = components.pop() else {
        return module_path;
    };

    for component in components {
        module_path.push(sanitize_module_name(component));
    }

    let stem = Path::new(file_name)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(file_name);
    if !matches!(stem, "lib" | "main" | "mod") {
        module_path.push(sanitize_module_name(stem));
    }

    module_path
}

fn sanitize_module_name(stem: &str) -> String {
    // The AST stores a module name, so derive a conservative Rust identifier
    // from the file stem even if the file name contains punctuation.
    let mut out = String::new();

    for (idx, ch) in stem.chars().enumerate() {
        let valid = ch == '_' || ch.is_ascii_alphanumeric();
        if idx == 0 && ch.is_ascii_digit() {
            out.push('_');
        }
        out.push(if valid { ch } else { '_' });
    }

    if out.is_empty() {
        "module".to_string()
    } else {
        out
    }
}

fn relative_to(path: &Path, base: &Path) -> PathBuf {
    path.strip_prefix(base).unwrap_or(path).to_path_buf()
}

fn absolute_path_from(path: &Path, cwd: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::ensure_stable_source;

    #[test]
    fn accepts_stable_source_without_feature_gates() {
        assert!(
            ensure_stable_source(Path::new("src/lib.rs"), "pub fn id(x: u64) -> u64 { x }").is_ok()
        );
    }

    #[test]
    fn rejects_unstable_feature_gates() {
        let error = ensure_stable_source(
            Path::new("src/lib.rs"),
            "  #! [ feature(let_chains) ]\npub fn id(x: u64) -> u64 { x }",
        )
        .unwrap_err();
        assert!(error.contains("src/lib.rs:1"));
        assert!(error.contains("stable Rust sources only"));
    }
}
