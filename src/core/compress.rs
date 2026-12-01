//! Optional, lossy compaction of file contents for the prompt: fewer tokens, same code.
//!
//! Code files lose their full-line comments and blank lines; every file loses trailing
//! whitespace, and other text files keep at most one blank line in a row. Indentation is never
//! touched (Python, YAML), and comments that share a line with code are kept, so string
//! literals cannot be cut. A comment marker at the start of a line inside a multi-line string
//! is the one case where content is lost: the option is off by default and labelled lossy.

use std::borrow::Cow;
use std::path::Path;

/// Line-comment marker of the language of `path`, for languages where a line starting with
/// it is always a comment (so not `#` in C, where it starts a preprocessor directive).
fn line_comment(path: &str) -> Option<&'static str> {
    let p = Path::new(path);
    let name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "makefile" | "gnumakefile" | "dockerfile" | "containerfile" | "cmakelists.txt"
    ) {
        return Some("#");
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    Some(match ext.as_str() {
        "rs" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "cs" | "java" | "kt" | "kts"
        | "scala" | "go" | "swift" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts"
        | "cts" | "dart" | "zig" | "php" | "groovy" | "gradle" | "proto" | "sol" | "fs" | "fsx"
        | "glsl" | "hlsl" | "wgsl" | "scss" | "less" => "//",
        "py" | "pyi" | "rb" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "psm1" | "pl" | "pm"
        | "r" | "jl" | "nim" | "cr" | "ex" | "exs" | "tf" | "hcl" | "cmake" | "mk" => "#",
        "sql" | "lua" | "hs" | "elm" => "--",
        "clj" | "cljs" | "edn" | "el" | "lisp" | "scm" => ";",
        _ => return None,
    })
}

/// Lines that look like comments but carry meaning and must stay.
fn is_directive(trimmed: &str, first_line: bool) -> bool {
    (first_line && trimmed.starts_with("#!")) || trimmed.starts_with("//go:")
}

/// Compacted `text` (borrowed back unchanged when nothing would change).
pub fn compact<'a>(path: &str, text: &'a str) -> Cow<'a, str> {
    let marker = line_comment(path);
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0usize;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            blank_run += 1;
            // Code: no blank line at all; other text: at most one in a row, none at the top.
            if marker.is_none() && blank_run == 1 && !out.is_empty() {
                out.push('\n');
            }
            continue;
        }
        blank_run = 0;
        if let Some(m) = marker
            && trimmed.starts_with(m)
            && !is_directive(trimmed, i == 0)
        {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    // Drop a blank line left at the very end.
    while out.ends_with("\n\n") {
        out.pop();
    }
    if !text.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    if out == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(out)
    }
}

#[cfg(test)]
mod tests {
    use super::compact;

    #[test]
    fn code_loses_comment_lines_and_blank_lines() {
        let src =
            "// header\nfn main() {   \n\n    // note\n    let url = \"http://x\"; // keep\n}\n";
        assert_eq!(
            compact("src/main.rs", src),
            "fn main() {\n    let url = \"http://x\"; // keep\n}\n"
        );
    }

    #[test]
    fn keeps_directives_and_indentation() {
        let py = "#!/usr/bin/env python\n# comment\ndef f():\n\n    # inner\n    return 1\n";
        assert_eq!(
            compact("a.py", py),
            "#!/usr/bin/env python\ndef f():\n    return 1\n"
        );
        let go = "//go:build linux\n// Package x.\npackage x\n";
        assert_eq!(compact("x.go", go), "//go:build linux\npackage x\n");
        // `#` is not a comment in C.
        let c = "#include <stdio.h>\n// c\nint x;\n";
        assert_eq!(compact("a.c", c), "#include <stdio.h>\nint x;\n");
    }

    #[test]
    fn text_keeps_single_blank_lines() {
        let md = "\n# Title\n\n\n\nPara one.  \n\nPara two.\n\n\n";
        assert_eq!(
            compact("README.md", md),
            "# Title\n\nPara one.\n\nPara two.\n"
        );
        assert_eq!(compact("notes.txt", "no newline"), "no newline");
        assert!(matches!(
            compact("a.txt", "clean\n"),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn crlf_is_normalised() {
        assert_eq!(compact("a.rs", "let a = 1;\r\n// c\r\n"), "let a = 1;\n");
    }
}
