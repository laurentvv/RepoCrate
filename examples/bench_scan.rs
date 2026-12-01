//! Scan benchmark used for the PasteMax comparison.
//!
//! `cargo run --release --example bench_scan -- <repo> [automatic|global]` prints one JSON line:
//! elapsed milliseconds and, for every file kept, its path, binary flag, skip flag and tokens.

use std::time::Instant;

use repocrate::core::ignore_rules::IgnoreMode;
use repocrate::core::scan::{ScanRequest, scan_blocking};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = args
        .next()
        .expect("usage: bench_scan <repo> [automatic|global]");
    let mode = match args.next().as_deref() {
        Some("global") => IgnoreMode::Global,
        _ => IgnoreMode::Automatic,
    };
    let started = Instant::now();
    let files = scan_blocking(&ScanRequest {
        root: root.into(),
        mode,
        custom_ignores: vec![],
    })?;
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let list: Vec<serde_json::Value> = files
        .iter()
        .map(|f| {
            serde_json::json!({
                "rel": f.rel,
                "binary": f.is_binary,
                "sensitive": f.sensitive,
                "skipped": f.skipped.is_some(),
                "tokens": f.tokens,
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({ "tool": "repocrate", "ms": ms, "files": list })
    );
    Ok(())
}
