//! Token counting.
//!
//! PasteMax counts with tiktoken's `o200k_base` encoding (GPT-4o family) and falls back to a
//! `chars / 4` estimate. We do the same: the BPE tables are embedded by `tiktoken-rs`, so no
//! network access is ever needed.

use std::sync::OnceLock;

use tiktoken_rs::CoreBPE;

fn encoder() -> Option<&'static CoreBPE> {
    static BPE: OnceLock<Option<&'static CoreBPE>> = OnceLock::new();
    *BPE.get_or_init(|| Some(tiktoken_rs::o200k_base_singleton()))
}

/// Rough estimate used when the encoder is unavailable: ~4 characters per token.
pub fn estimate(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// Count the tokens of `text` with `o200k_base`.
///
/// Special-token markers (for example `<|endoftext|>`) that appear in source files are counted
/// as ordinary text, never as control tokens.
pub fn count(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    match encoder() {
        Some(bpe) => bpe.encode_ordinary(text).len(),
        None => estimate(text),
    }
}

/// Human-friendly token count: `950`, `12.3K`, `1.2M`.
pub fn format_compact(n: usize) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}K", n as f64 / 1_000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

/// Thousands-separated count: `12,345`.
pub fn format_grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_real_tokens() {
        assert_eq!(count(""), 0);
        let n = count("fn main() { println!(\"hello world\"); }");
        assert!((5..30).contains(&n), "unexpected count {n}");
    }

    #[test]
    fn special_tokens_are_plain_text() {
        assert!(count("<|endoftext|>") > 1);
    }

    #[test]
    fn formatting() {
        assert_eq!(format_compact(950), "950");
        assert_eq!(format_compact(12_345), "12.3K");
        assert_eq!(format_compact(1_234_567), "1.2M");
        assert_eq!(format_grouped(1_234_567), "1,234,567");
        assert_eq!(format_grouped(12), "12");
    }
}
