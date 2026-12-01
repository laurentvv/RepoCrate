//! Fit a selection into a model's context window.

/// Files to drop so that the payload fits in `budget` tokens.
///
/// `files` holds `(key, tokens)` for every selected file; `overhead` is what the payload costs
/// beyond the file contents (instructions, file map, per-file wrappers). The largest files go
/// first, which keeps as many files as possible. The per-file wrappers of dropped files are
/// not subtracted, so the result errs on the safe side. Returns an empty list when the
/// selection already fits, and every key when even the overhead alone does not fit.
pub fn files_to_drop<K: Copy>(files: &[(K, usize)], overhead: usize, budget: usize) -> Vec<K> {
    let mut total: usize = files.iter().map(|&(_, t)| t).sum::<usize>() + overhead;
    if total <= budget {
        return Vec::new();
    }
    let mut order: Vec<&(K, usize)> = files.iter().collect();
    // Stable: equal sizes keep the caller's order.
    order.sort_by_key(|e| std::cmp::Reverse(e.1));
    let mut drop = Vec::new();
    for &(key, tokens) in order {
        if total <= budget {
            break;
        }
        total -= tokens;
        drop.push(key);
    }
    drop
}

#[cfg(test)]
mod tests {
    use super::files_to_drop;

    #[test]
    fn drops_largest_first_until_it_fits() {
        let files = [("a", 100), ("b", 500), ("c", 300), ("d", 50)];
        assert!(files_to_drop(&files, 10, 1_000).is_empty());
        assert_eq!(files_to_drop(&files, 10, 900), ["b"]);
        assert_eq!(files_to_drop(&files, 10, 400), ["b", "c"]);
        assert_eq!(files_to_drop(&files, 10, 100), ["b", "c", "a"]);
    }

    #[test]
    fn overhead_alone_too_large_drops_everything() {
        let files = [(1, 10), (2, 20)];
        assert_eq!(files_to_drop(&files, 500, 100), [2, 1]);
        assert!(files_to_drop::<u8>(&[], 0, 0).is_empty());
    }
}
