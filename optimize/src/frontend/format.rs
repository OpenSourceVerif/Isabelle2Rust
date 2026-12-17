//! Format only contiguous output of the RustLight printer. Original fragments
//! never enter rustfmt, including the raw runtime modules.
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::io::Write;
use std::process::{Command, Stdio};

// rustfmt can leave a deeply nested closure entirely on one line. Supply
// whitespace at token boundaries so even these fallback regions are readable.
// Use the original bytes (including literal contents), never TokenStream::to_string.
struct Layout<'a> {
    text: &'a str,
    start: usize,
    output: String,
}

impl Layout<'_> {
    fn split(&mut self, at: usize, depth: usize, min_width: usize) {
        if at <= self.start {
            return;
        }
        let part = &self.text[self.start..at];
        let last = part.rsplit('\n').next().unwrap();
        if last.trim().is_empty() || last.len() < min_width {
            return;
        }
        self.output.push_str(part.trim_end());
        self.output.push('\n');
        self.output.push_str(&" ".repeat(2 * depth.min(22)));
        self.start = self.text.len() - self.text[at..].trim_start().len();
    }

    fn visit(&mut self, tokens: TokenStream, depth: usize) {
        for token in tokens {
            match token {
                TokenTree::Group(g) => {
                    let block = g.delimiter() == Delimiter::Brace;
                    if !g.stream().is_empty() {
                        self.split(
                            g.span_open().byte_range().end,
                            depth + 1,
                            if block { 0 } else { 90 },
                        );
                        self.visit(g.stream(), depth + 1);
                        if block {
                            self.split(g.span_close().byte_range().start, depth, 0);
                        }
                    }
                }
                TokenTree::Punct(p) if p.as_char() == ';' || p.as_char() == ',' => {
                    self.split(
                        p.span().byte_range().end,
                        depth,
                        if p.as_char() == ';' { 0 } else { 52 },
                    );
                }
                _ => {}
            }
        }
    }
}

fn wrap(text: &str) -> Result<String, String> {
    if text.lines().all(|line| line.len() <= 160) {
        return Ok(text.to_owned());
    }
    let mut layout = Layout {
        text,
        start: 0,
        output: String::with_capacity(text.len()),
    };
    layout.visit(
        text.parse()
            .map_err(|e| format!("invalid printer tokens: {e}"))?,
        0,
    );
    layout.output.push_str(&text[layout.start..]);
    Ok(layout.output)
}

pub(super) fn format_printed(text: &str) -> Result<String, String> {
    let input = wrap(text)?;
    let mut child = Command::new("rustfmt")
        .env("RUSTUP_TOOLCHAIN", "1.94.0")
        .args([
            "--edition",
            "2024",
            "--emit",
            "stdout",
            "--config-path",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
            "--config",
            "skip_children=true,reorder_modules=false,reorder_imports=false,newline_style=Unix",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run rustfmt (Rust 1.94.0): {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let (result, sent) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input.as_bytes()));
        (child.wait_with_output(), writer.join())
    });
    let result = result.map_err(|e| format!("waiting for rustfmt: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "rustfmt {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    sent.map_err(|_| "rustfmt input thread panicked")?
        .map_err(|e| format!("writing to rustfmt: {e}"))?;
    let formatted = String::from_utf8(result.stdout).map_err(|e| e.to_string())?;
    if formatted.trim().is_empty() {
        return Err("rustfmt returned an empty file".into());
    }
    Ok(formatted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_calls_keep_literal_bytes_and_stable_layout() {
        let literal = r##"br#"a, { x; }; )"#"##;
        let source = format!(
            "pub fn f(){{let x=b'{{';let y={};{}{}{};}}",
            literal,
            "some_function(".repeat(48),
            "y",
            ")".repeat(48)
        );
        let wrapped = wrap(&source).unwrap();
        assert_eq!(
            wrapped.parse::<TokenStream>().unwrap().to_string(),
            source.parse::<TokenStream>().unwrap().to_string()
        );
        let formatted = format_printed(&source).unwrap();
        assert!(formatted.contains(literal));
        assert!(formatted.contains("b'{'"));
        assert!(formatted.lines().all(|line| line.len() < 240));
        syn::parse_file(&formatted).unwrap();
    }
}
