//! Formats a file list dumped by the PasteMax comparison harness, with RepoCrate's
//! "PasteMax classic" style, so both outputs can be compared byte for byte.
//!
//! `cargo run --release --example bench_format -- <files.json> <out.txt>`

use std::path::PathBuf;
use std::sync::Arc;

use repocrate::core::format::{self, CopyOptions, OutputStyle, SortOrder};
use repocrate::core::scan::FileEntry;
use serde::Deserialize;

#[derive(Deserialize)]
struct Dump {
    root: String,
    instructions: String,
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    path: String,
    name: String,
    content: String,
    tokens: usize,
    size: u64,
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let input = args
        .next()
        .expect("usage: bench_format <files.json> <out.txt>");
    let output = args
        .next()
        .expect("usage: bench_format <files.json> <out.txt>");
    let dump: Dump = serde_json::from_str(&std::fs::read_to_string(input)?)?;
    let root = dump.root.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let entries: Vec<FileEntry> = dump
        .files
        .into_iter()
        .map(|f| FileEntry {
            rel: f
                .path
                .strip_prefix(root)
                .unwrap_or(&f.path)
                .trim_start_matches('/')
                .to_string(),
            name: f.name,
            abs: PathBuf::from(&f.path),
            size: f.size,
            modified: None,
            tokens: f.tokens,
            content: Arc::from(f.content),
            is_binary: false,
            sensitive: false,
            skipped: None,
        })
        .collect();
    let refs: Vec<&FileEntry> = entries.iter().collect();
    let opts = CopyOptions {
        root_display: &dump.root,
        include_tree: true,
        include_binary_paths: false,
        sort: SortOrder::TokensDesc,
        style: OutputStyle::PasteMax,
        compress: false,
    };
    let out = format::build(&refs, &opts, &dump.instructions);
    std::fs::write(output, &out)?;
    let structured = format::build(
        &refs,
        &CopyOptions {
            style: OutputStyle::Structured,
            ..opts
        },
        &dump.instructions,
    );
    let count = repocrate::core::tokens::count;
    println!(
        "repocrate files={} bytes={} tokens_pastemax_style={} tokens_structured_style={} content_tokens={}",
        refs.len(),
        out.len(),
        count(&out),
        count(&structured),
        refs.iter().map(|f| f.tokens).sum::<usize>()
    );
    Ok(())
}
