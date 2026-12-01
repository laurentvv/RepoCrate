//! Token counting.
//!
//! PasteMax counts with tiktoken's `o200k_base` encoding (GPT-4o family), with a `chars / 4`
//! fallback. RepoCrate needs no fallback: the BPE tables are embedded by `tiktoken-rs`, so the
//! encoder is always available and no network access is ever needed.

use tiktoken_rs::CoreBPE;

/// The BPE tables are embedded in the binary, so building the encoder cannot fail.
fn encoder() -> &'static CoreBPE {
    tiktoken_rs::o200k_base_singleton()
}

/// Count the tokens of `text` with `o200k_base`.
///
/// Special-token markers (for example `<|endoftext|>`) that appear in source files are counted
/// as ordinary text, never as control tokens.
pub fn count(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    encoder().encode_ordinary(text).len()
}

/// Human-friendly token count: `950`, `12.3K`, `1.2M`.
pub fn format_compact(n: usize) -> String {
    if n < 1_000 {
        return n.to_string();
    }
    // Round to tenths first, then pick the unit, so 999_950 reads `1.0M`, not `1000.0K`.
    let k_tenths = (n + 50) / 100;
    if k_tenths < 10_000 {
        format!("{}.{}K", k_tenths / 10, k_tenths % 10)
    } else {
        let m_tenths = (n + 50_000) / 100_000;
        format!("{}.{}M", m_tenths / 10, m_tenths % 10)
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
        assert_eq!(format_compact(1_000), "1.0K");
        assert_eq!(format_compact(999_949), "999.9K");
        assert_eq!(format_compact(999_950), "1.0M");
        assert_eq!(format_grouped(1_234_567), "1,234,567");
        assert_eq!(format_grouped(12), "12");
    }
}
