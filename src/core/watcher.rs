//! Debounced recursive file-system watcher for the open folder.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::Sender;
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};

/// What the UI needs to know: some paths under the root changed on disk.
#[derive(Debug, Clone)]
pub struct ChangeBatch {
    pub paths: Vec<PathBuf>,
}

/// Keeps the debouncer alive; dropping it stops watching.
pub struct FolderWatcher {
    _debouncer: Debouncer<notify::RecommendedWatcher, RecommendedCache>,
}

impl FolderWatcher {
    /// Watch `root` recursively. Events are coalesced over `debounce` and forwarded on `tx`;
    /// `wake` is called after each batch so the UI can repaint.
    pub fn start(
        root: &Path,
        debounce: Duration,
        tx: Sender<ChangeBatch>,
        wake: impl Fn() + Send + 'static,
    ) -> anyhow::Result<Self> {
        let mut debouncer = new_debouncer(debounce, None, move |res: DebounceEventResult| {
            let Ok(events) = res else { return };
            let mut paths: Vec<PathBuf> = events
                .into_iter()
                .filter(|e| !e.kind.is_access() && !e.kind.is_other())
                .flat_map(|e| e.event.paths)
                .filter(|p| !is_noise(p))
                .collect();
            paths.sort();
            paths.dedup();
            if !paths.is_empty() && tx.send(ChangeBatch { paths }).is_ok() {
                wake();
            }
        })?;
        debouncer.watch(root, RecursiveMode::Recursive)?;
        Ok(Self {
            _debouncer: debouncer,
        })
    }
}

/// Paths whose churn should never trigger a rescan (VCS internals, build output, …).
fn is_noise(path: &Path) -> bool {
    path.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some(".git" | "node_modules" | "target" | ".svn" | ".hg" | "__pycache__" | ".tgrep")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::is_noise;
    use std::path::Path;

    #[test]
    fn filters_noise() {
        assert!(is_noise(Path::new("/repo/.git/index")));
        assert!(is_noise(Path::new("/repo/target/debug/x")));
        assert!(!is_noise(Path::new("/repo/src/main.rs")));
    }
}
