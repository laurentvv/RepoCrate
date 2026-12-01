//! Text search helpers.

/// True when `haystack` contains `needle`, comparing ASCII letters without regard to case.
///
/// Byte-wise: non-ASCII bytes must match exactly (so `É` does not match `é`). An empty
/// needle always matches. Valid UTF-8 cannot match in the middle of a code point because a
/// needle starts with an ASCII byte or a lead byte, never a continuation byte.
pub fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

#[cfg(test)]
mod tests {
    use super::contains_ignore_ascii_case as has;

    #[test]
    fn matches_regardless_of_ascii_case() {
        assert!(has("fn Main() {}", "main"));
        assert!(has("fn main() {}", "MAIN()"));
        assert!(has("MiXeD CaSe", "mixed case"));
        assert!(!has("fn main", "mian"));
    }

    #[test]
    fn non_ascii_must_match_exactly() {
        assert!(has("Café au lait", "café"));
        assert!(has("naïve CAFÉ", "CAFÉ"));
        assert!(!has("naïve CAFÉ", "café"));
        assert!(has("日本語のテキスト", "本語"));
        assert!(!has("日本語", "本a"));
    }

    #[test]
    fn empty_needle_always_matches() {
        assert!(has("abc", ""));
        assert!(has("", ""));
    }

    #[test]
    fn needle_longer_than_haystack() {
        assert!(!has("ab", "abc"));
        assert!(!has("", "a"));
        assert!(has("abc", "ABC"));
    }
}
