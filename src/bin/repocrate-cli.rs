//! `repocrate-cli`: build the LLM payload of a folder from the command line.
//!
//! Same engine as the GUI (scan, ignore rules, token counting, output format), no window.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use repocrate::core::format::{self, CopyOptions, OutputStyle, SortOrder};
use repocrate::core::git::{self, ChangeScope};
use repocrate::core::ignore_rules::{self, IgnoreMode};
use repocrate::core::scan::{self, FileEntry, ScanRequest};
use repocrate::core::{budget, tokens};

const USAGE: &str = "\
repocrate-cli - build an LLM-ready payload from a folder

USAGE:
    repocrate-cli [OPTIONS] <FOLDER>

OUTPUT (default: print the payload to stdout):
    -o, --out <FILE>              write the payload to FILE
    -c, --copy                    copy the payload to the clipboard

CONTENT:
    -i, --instructions <TEXT>     user instructions (appended as <user_instructions>)
        --instructions-file <FILE>
        --style <structured|pastemax>      default: structured
        --sort <tokens-desc|tokens-asc|name-asc|name-desc|path-asc>
                                           default: tokens-desc
        --no-tree                 omit the <file_map> tree
        --include-binary          list binary files by path
        --compress                lossy compaction (comments, blank lines)

SELECTION (default: every usable text file):
        --include <PATTERN>       keep only files matching (gitignore syntax, repeatable)
        --ignore <PATTERN>        drop files matching (gitignore syntax, repeatable)
        --global-ignore           Global ignore mode instead of reading .gitignore files
        --changed                 only files with uncommitted changes (git)
        --changed-since <BASE>    only files changed against the merge base with BASE;
                                  BASE=auto uses the default branch
        --include-sensitive       also include files that look like secrets
        --max-tokens <N>          drop the largest files until the payload fits in N tokens

    -q, --quiet                   no summary on stderr
    -h, --help                    print this help
    -V, --version                 print the version

EXIT CODES: 0 ok, 1 runtime error, 2 usage error";

#[derive(Debug, Clone, PartialEq)]
struct Config {
    folder: PathBuf,
    out: Option<PathBuf>,
    copy: bool,
    instructions: Option<String>,
    instructions_file: Option<PathBuf>,
    style: OutputStyle,
    sort: SortOrder,
    no_tree: bool,
    include_binary: bool,
    compress: bool,
    include: Vec<String>,
    ignore: Vec<String>,
    global_ignore: bool,
    changed: bool,
    changed_since: Option<String>,
    include_sensitive: bool,
    max_tokens: Option<usize>,
    quiet: bool,
}

#[derive(Debug, PartialEq)]
enum Parsed {
    Run(Box<Config>),
    Help,
    Version,
}

/// Pure argument parsing: no I/O, so it can be unit-tested.
fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut cfg = Config {
        folder: PathBuf::new(),
        out: None,
        copy: false,
        instructions: None,
        instructions_file: None,
        style: OutputStyle::default(),
        sort: SortOrder::default(),
        no_tree: false,
        include_binary: false,
        compress: false,
        include: Vec::new(),
        ignore: Vec::new(),
        global_ignore: false,
        changed: false,
        changed_since: None,
        include_sensitive: false,
        max_tokens: None,
        quiet: false,
    };
    let mut folder: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        // `--opt=value` is split once; `inline` carries the value when present.
        let (name, inline) = match arg.strip_prefix("--").and_then(|_| arg.split_once('=')) {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let value = |it: &mut std::slice::Iter<String>| -> Result<String, String> {
            match inline.clone() {
                Some(v) => Ok(v),
                None => it
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("option {name} needs a value")),
            }
        };
        let no_value = |name: &str| -> Result<(), String> {
            if inline.is_some() {
                Err(format!("option {name} does not take a value"))
            } else {
                Ok(())
            }
        };
        match name {
            "-h" | "--help" => return Ok(Parsed::Help),
            "-V" | "--version" => return Ok(Parsed::Version),
            "-o" | "--out" => cfg.out = Some(PathBuf::from(value(&mut it)?)),
            "-c" | "--copy" => {
                no_value(name)?;
                cfg.copy = true;
            }
            "-i" | "--instructions" => cfg.instructions = Some(value(&mut it)?),
            "--instructions-file" => cfg.instructions_file = Some(PathBuf::from(value(&mut it)?)),
            "--style" => {
                let v = value(&mut it)?;
                cfg.style = match v.as_str() {
                    "structured" => OutputStyle::Structured,
                    "pastemax" => OutputStyle::PasteMax,
                    _ => return Err(format!("invalid --style {v:?} (structured, pastemax)")),
                };
            }
            "--sort" => {
                let v = value(&mut it)?;
                cfg.sort = match v.as_str() {
                    "tokens-desc" => SortOrder::TokensDesc,
                    "tokens-asc" => SortOrder::TokensAsc,
                    "name-asc" => SortOrder::NameAsc,
                    "name-desc" => SortOrder::NameDesc,
                    "path-asc" => SortOrder::PathAsc,
                    _ => {
                        return Err(format!(
                            "invalid --sort {v:?} (tokens-desc, tokens-asc, name-asc, name-desc, path-asc)"
                        ));
                    }
                };
            }
            "--no-tree" => {
                no_value(name)?;
                cfg.no_tree = true;
            }
            "--include-binary" => {
                no_value(name)?;
                cfg.include_binary = true;
            }
            "--compress" => {
                no_value(name)?;
                cfg.compress = true;
            }
            "--include" => cfg.include.push(value(&mut it)?),
            "--ignore" => cfg.ignore.push(value(&mut it)?),
            "--global-ignore" => {
                no_value(name)?;
                cfg.global_ignore = true;
            }
            "--changed" => {
                no_value(name)?;
                cfg.changed = true;
            }
            "--changed-since" => cfg.changed_since = Some(value(&mut it)?),
            "--include-sensitive" => {
                no_value(name)?;
                cfg.include_sensitive = true;
            }
            "--max-tokens" => {
                let v = value(&mut it)?;
                cfg.max_tokens = Some(
                    v.parse::<usize>()
                        .map_err(|_| format!("invalid --max-tokens {v:?} (expected a number)"))?,
                );
            }
            "-q" | "--quiet" => {
                no_value(name)?;
                cfg.quiet = true;
            }
            _ if name.starts_with('-') && name.len() > 1 => {
                return Err(format!("unknown option {name}"));
            }
            _ => {
                if folder.is_some() {
                    return Err(format!("unexpected extra argument {arg:?}"));
                }
                folder = Some(PathBuf::from(arg));
            }
        }
    }
    cfg.folder = folder.ok_or_else(|| "missing <FOLDER> argument".to_string())?;
    Ok(Parsed::Run(Box::new(cfg)))
}

/// Canonical path for display, without the Windows `\\?\` verbatim prefix.
fn display_root(folder: &Path) -> String {
    let canon = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    let s = canon.to_string_lossy().into_owned();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => s,
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Instructions from a file: a regular file no larger than a scanned file may be, so a device,
/// a pipe or a huge file cannot hang the program or exhaust memory.
fn read_instructions(path: &Path) -> Result<String> {
    let context = || format!("cannot read instructions file {}", path.display());
    if !std::fs::metadata(path).with_context(context)?.is_file() {
        bail!("instructions file {} is not a regular file", path.display());
    }
    let mut text = String::new();
    std::fs::File::open(path)
        .with_context(context)?
        .take(scan::MAX_FILE_SIZE + 1)
        .read_to_string(&mut text)
        .with_context(context)?;
    if text.len() as u64 > scan::MAX_FILE_SIZE {
        bail!(
            "instructions file {} is larger than {} MB",
            path.display(),
            scan::MAX_FILE_SIZE / (1024 * 1024)
        );
    }
    Ok(text)
}

fn run(cfg: &Config) -> Result<()> {
    if !cfg.folder.is_dir() {
        bail!("{} is not a folder", cfg.folder.display());
    }
    let root = display_root(&cfg.folder);
    let root_path = PathBuf::from(&root);

    let mut instructions = cfg.instructions.clone().unwrap_or_default();
    if let Some(f) = &cfg.instructions_file {
        let text = read_instructions(f)?;
        if !instructions.is_empty() {
            instructions.push_str("\n\n");
        }
        instructions.push_str(&text);
    }

    let entries = scan::scan_blocking(&ScanRequest {
        root: root_path.clone(),
        mode: if cfg.global_ignore {
            IgnoreMode::Global
        } else {
            IgnoreMode::Automatic
        },
        custom_ignores: Vec::new(),
    })?;

    let mut sensitive_excluded = 0usize;
    let mut selected: Vec<&FileEntry> = Vec::new();
    for f in &entries {
        if f.skipped.is_some() || (f.is_binary && !cfg.include_binary) {
            continue;
        }
        if f.sensitive && !cfg.include_sensitive {
            sensitive_excluded += 1;
            continue;
        }
        selected.push(f);
    }
    if sensitive_excluded > 0 && !cfg.quiet {
        eprintln!(
            "excluded {sensitive_excluded} sensitive file{} (use --include-sensitive to keep)",
            plural(sensitive_excluded)
        );
    }

    if !cfg.include.is_empty() {
        let m = ignore_rules::build_matcher(&root_path, &cfg.include);
        selected.retain(|f| m.matched_path_or_any_parents(&f.rel, false).is_ignore());
    }
    if !cfg.ignore.is_empty() {
        let m = ignore_rules::build_matcher(&root_path, &cfg.ignore);
        selected.retain(|f| !m.matched_path_or_any_parents(&f.rel, false).is_ignore());
    }

    let scope = match (&cfg.changed_since, cfg.changed) {
        (Some(base), _) => {
            let base = if base == "auto" {
                git::default_base(&root_path)
                    .context("cannot find a default branch (main, master...) in this repository")?
            } else {
                base.clone()
            };
            Some(ChangeScope::SinceBase(base))
        }
        (None, true) => Some(ChangeScope::Uncommitted),
        (None, false) => None,
    };
    if let Some(scope) = scope {
        let changed: HashSet<String> = git::changed_files(&root_path, &scope)?
            .into_iter()
            .collect();
        selected.retain(|f| changed.contains(&f.rel));
    }

    if selected.is_empty() {
        bail!("no file selected");
    }

    let opts = CopyOptions {
        root_display: &root,
        include_tree: !cfg.no_tree,
        include_binary_paths: cfg.include_binary,
        sort: cfg.sort,
        style: cfg.style,
        compress: cfg.compress,
    };
    let mut payload = format::build(&selected, &opts, &instructions);
    let mut total = tokens::count(&payload);

    if let Some(max) = cfg.max_tokens {
        let mut dropped = 0usize;
        for _ in 0..5 {
            if total <= max {
                break;
            }
            let sized: Vec<(usize, usize)> = selected
                .iter()
                .enumerate()
                .map(|(i, f)| (i, format::content_tokens(f, cfg.compress)))
                .collect();
            let file_tokens: usize = sized.iter().map(|&(_, t)| t).sum();
            let overhead = total.saturating_sub(file_tokens);
            let drop: HashSet<usize> = budget::files_to_drop(&sized, overhead, max)
                .into_iter()
                .collect();
            if drop.is_empty() {
                break;
            }
            dropped += drop.len();
            let mut i = 0;
            selected.retain(|_| {
                let keep = !drop.contains(&i);
                i += 1;
                keep
            });
            if selected.is_empty() {
                bail!("no file selected: --max-tokens {max} is too small");
            }
            payload = format::build(&selected, &opts, &instructions);
            total = tokens::count(&payload);
        }
        if dropped > 0 && !cfg.quiet {
            eprintln!(
                "dropped {dropped} file{} to fit --max-tokens {max}",
                plural(dropped)
            );
        }
        if total > max {
            bail!("payload is still {total} tokens after dropping files (limit {max})");
        }
    }

    let mut destinations: Vec<String> = Vec::new();
    if let Some(path) = &cfg.out {
        std::fs::write(path, payload.as_bytes())
            .with_context(|| format!("cannot write {}", path.display()))?;
        destinations.push(path.display().to_string());
    }
    if cfg.copy {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(payload.clone()))
            .map_err(|e| anyhow::anyhow!("cannot copy to the clipboard: {e}"))?;
        destinations.push("clipboard".to_string());
    }
    if destinations.is_empty() {
        let mut out = std::io::stdout().lock();
        // A closed pipe (`| head`) is not an error.
        match out.write_all(payload.as_bytes()).and_then(|()| out.flush()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                return Err(e).context("cannot write to stdout");
            }
            _ => {}
        }
        destinations.push("stdout".to_string());
    }

    if !cfg.quiet {
        eprintln!(
            "{} file{}, {} tokens -> {}",
            selected.len(),
            plural(selected.len()),
            total,
            destinations.join(", ")
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Parsed::Version) => {
            println!("repocrate-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Parsed::Run(cfg)) => match run(&cfg) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e:#}");
                ExitCode::from(1)
            }
        },
        Err(msg) => {
            eprintln!("error: {msg}\ntry --help");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Parsed, String> {
        let v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse_args(&v)
    }

    fn cfg(args: &[&str]) -> Config {
        match parse(args) {
            Ok(Parsed::Run(c)) => *c,
            other => panic!("expected a config, got {other:?}"),
        }
    }

    #[test]
    fn defaults() {
        let c = cfg(&["src"]);
        assert_eq!(c.folder, PathBuf::from("src"));
        assert_eq!(c.style, OutputStyle::Structured);
        assert_eq!(c.sort, SortOrder::TokensDesc);
        assert!(!c.copy && !c.no_tree && !c.compress && !c.quiet);
        assert!(c.out.is_none() && c.max_tokens.is_none() && c.include.is_empty());
    }

    #[test]
    fn space_and_equals_forms() {
        let c = cfg(&[
            "--out",
            "a.txt",
            "--sort=name-asc",
            "-i",
            "do it",
            "--max-tokens=42",
            "d",
        ]);
        assert_eq!(c.out, Some(PathBuf::from("a.txt")));
        assert_eq!(c.sort, SortOrder::NameAsc);
        assert_eq!(c.instructions.as_deref(), Some("do it"));
        assert_eq!(c.max_tokens, Some(42));
    }

    #[test]
    fn repeatable_and_flags() {
        let c = cfg(&[
            "--include",
            "a",
            "--ignore=b",
            "--ignore",
            "c",
            "-q",
            "-c",
            "d",
        ]);
        assert_eq!(c.include, vec!["a"]);
        assert_eq!(c.ignore, vec!["b", "c"]);
        assert!(c.quiet && c.copy);
    }

    #[test]
    fn help_and_version() {
        assert_eq!(parse(&["-h"]), Ok(Parsed::Help));
        assert_eq!(parse(&["x", "--version"]), Ok(Parsed::Version));
    }

    #[test]
    fn errors() {
        assert!(
            parse(&["--bogus", "d"])
                .unwrap_err()
                .contains("unknown option")
        );
        assert!(
            parse(&["d", "--out"])
                .unwrap_err()
                .contains("needs a value")
        );
        assert!(parse(&[]).unwrap_err().contains("missing <FOLDER>"));
        assert!(parse(&["--style", "x", "d"]).is_err());
        assert!(parse(&["--sort=x", "d"]).is_err());
        assert!(parse(&["--max-tokens", "abc", "d"]).is_err());
        assert!(parse(&["a", "b"]).is_err());
        assert!(parse(&["--compress=1", "d"]).is_err());
    }
}
