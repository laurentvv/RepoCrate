//! Folder scanning: walk, filter, read and count tokens — off the UI thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Instant, SystemTime};

use crossbeam_channel::Sender;
use rayon::prelude::*;

use super::ignore_rules::{self, IgnoreMode};
use super::tokens;

/// Files above this size are listed but never read (PasteMax: 5 MB).
pub const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;

/// One file of the scanned folder.
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// Path relative to the root, `/`-separated. Unique key of the file.
    pub rel: String,
    pub name: String,
    pub abs: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub tokens: usize,
    pub content: Arc<str>,
    pub is_binary: bool,
    /// Looks like a secret (`.env`, keys, credentials): never selected automatically.
    pub sensitive: bool,
    /// Why the file could not be used (too large, unreadable, …).
    pub skipped: Option<String>,
}

impl FileEntry {
    pub fn extension(&self) -> String {
        Path::new(&self.name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
    }
}

#[derive(Debug, Clone)]
pub struct ScanRequest {
    pub root: PathBuf,
    pub mode: IgnoreMode,
    pub custom_ignores: Vec<String>,
}

#[derive(Debug)]
pub enum ScanEvent {
    Progress {
        dirs: usize,
        files: usize,
    },
    Done {
        files: Vec<FileEntry>,
        elapsed_ms: u128,
    },
    Cancelled,
    Failed(String),
}

/// Handle on a running scan.
pub struct ScanHandle {
    cancel: Arc<AtomicBool>,
}

impl ScanHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Start a scan on a worker thread. `previous` lets unchanged files (same size and mtime) be
/// reused without re-reading them, which keeps watcher-triggered refreshes cheap.
pub fn start(
    req: ScanRequest,
    previous: HashMap<String, FileEntry>,
    tx: Sender<ScanEvent>,
    wake: impl Fn() + Send + Sync + 'static,
) -> ScanHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    std::thread::Builder::new()
        .name("repocrate-scan".into())
        .spawn(move || {
            let event = match run(&req, &previous, &flag, &tx, &wake) {
                Ok(_) if flag.load(Ordering::Relaxed) => ScanEvent::Cancelled,
                Ok(ev) => ev,
                Err(e) => ScanEvent::Failed(e.to_string()),
            };
            let _ = tx.send(event);
            wake();
        })
        .expect("spawn scan thread");
    ScanHandle { cancel }
}

/// Synchronous scan (used by `start` and by tests).
pub fn scan_blocking(req: &ScanRequest) -> anyhow::Result<Vec<FileEntry>> {
    let (tx, _rx) = crossbeam_channel::unbounded();
    match run(req, &HashMap::new(), &AtomicBool::new(false), &tx, &|| {})? {
        ScanEvent::Done { files, .. } => Ok(files),
        _ => anyhow::bail!("scan did not complete"),
    }
}

fn run(
    req: &ScanRequest,
    previous: &HashMap<String, FileEntry>,
    cancel: &AtomicBool,
    tx: &Sender<ScanEvent>,
    wake: &(impl Fn() + Sync + ?Sized),
) -> anyhow::Result<ScanEvent> {
    let started = Instant::now();
    let root = req.root.canonicalize().unwrap_or_else(|_| req.root.clone());
    anyhow::ensure!(root.is_dir(), "Not a folder: {}", req.root.display());

    let patterns = ignore_rules::active_patterns(req.mode, &req.custom_ignores);
    let matcher = Arc::new(ignore_rules::build_matcher(&root, &patterns));
    let automatic = req.mode == IgnoreMode::Automatic;

    let filter = matcher.clone();
    let walker = ignore::WalkBuilder::new(&root)
        .hidden(false)
        .parents(false)
        .git_ignore(automatic)
        .git_exclude(automatic)
        .git_global(false)
        .ignore(automatic)
        .require_git(false)
        .follow_links(false)
        .filter_entry(move |e| {
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !filter.matched(e.path(), is_dir).is_ignore()
        })
        .build();

    // Phase 1: walk the tree (fast, metadata only).
    let mut paths: Vec<(PathBuf, String)> = Vec::new();
    let mut dirs = 0usize;
    let mut last_report = Instant::now();
    for entry in walker {
        if cancel.load(Ordering::Relaxed) {
            return Ok(ScanEvent::Cancelled);
        }
        let Ok(entry) = entry else { continue };
        let Some(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            dirs += 1;
        } else if ft.is_file() {
            let Ok(rel) = entry.path().strip_prefix(&root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            paths.push((entry.into_path(), rel));
        }
        if last_report.elapsed().as_millis() >= 200 {
            last_report = Instant::now();
            let _ = tx.send(ScanEvent::Progress {
                dirs,
                files: paths.len(),
            });
            wake();
        }
    }

    // Phase 2: read and tokenize in parallel.
    let processed = AtomicUsize::new(0);
    let total = paths.len();
    let report_every = (total / 50).max(64);
    let mut files: Vec<FileEntry> = paths
        .into_par_iter()
        .filter_map(|(abs, rel)| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let entry = load_file(abs, rel, previous);
            let n = processed.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(report_every) {
                let _ = tx.send(ScanEvent::Progress { dirs, files: n });
                wake();
            }
            Some(entry)
        })
        .collect();
    if cancel.load(Ordering::Relaxed) {
        return Ok(ScanEvent::Cancelled);
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(ScanEvent::Done {
        files,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

/// Read one file, reusing `previous` when size and mtime are unchanged.
pub fn load_file(abs: PathBuf, rel: String, previous: &HashMap<String, FileEntry>) -> FileEntry {
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel.clone());
    let mut entry = FileEntry {
        rel,
        name,
        abs,
        size: 0,
        modified: None,
        tokens: 0,
        content: Arc::from(""),
        is_binary: false,
        sensitive: false,
        skipped: None,
    };
    entry.sensitive = super::sensitive::is_sensitive(&entry.rel);

    let meta = match std::fs::metadata(&entry.abs) {
        Ok(m) => m,
        Err(e) => {
            entry.skipped = Some(io_reason(&e));
            return entry;
        }
    };
    entry.size = meta.len();
    entry.modified = meta.modified().ok();

    if let Some(prev) = previous.get(&entry.rel)
        && prev.size == entry.size
        && prev.modified.is_some()
        && prev.modified == entry.modified
    {
        return prev.clone();
    }

    if ignore_rules::has_binary_extension(&entry.abs) {
        entry.is_binary = true;
        return entry;
    }
    if entry.size > MAX_FILE_SIZE {
        entry.skipped = Some("File too large to process".into());
        return entry;
    }
    let bytes = match std::fs::read(&entry.abs) {
        Ok(b) => b,
        Err(e) => {
            entry.skipped = Some(io_reason(&e));
            return entry;
        }
    };
    // Content sniffing catches binaries with unknown extensions (PasteMax only checks names).
    let head = &bytes[..bytes.len().min(8192)];
    if content_inspector::inspect(head).is_binary() {
        entry.is_binary = true;
        return entry;
    }
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    entry.tokens = tokens::count(&text);
    entry.content = Arc::from(text);
    entry
}

fn io_reason(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        PermissionDenied => "Permission denied",
        NotFound => "File not found",
        ResourceBusy => "File busy",
        _ => "Could not read file",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, rel: &str, body: &[u8]) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    #[test]
    fn scans_with_gitignore_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "src/main.rs", b"fn main() {}\n");
        write(r, "src/gen/skip.rs", b"// ignored by nested gitignore\n");
        write(r, "src/.gitignore", b"gen/\n");
        write(r, ".gitignore", b"*.log\n");
        write(r, "debug.log", b"noise");
        write(r, "node_modules/x/index.js", b"x");
        write(r, "logo.png", b"\x89PNG");
        write(r, "blob.weird", b"\x00\x01\x02\x03binary");

        let req = ScanRequest {
            root: r.to_path_buf(),
            mode: IgnoreMode::Automatic,
            custom_ignores: vec![],
        };
        let files = scan_blocking(&req).unwrap();
        let rels: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
        assert!(rels.contains(&"src/main.rs"));
        assert!(!rels.contains(&"src/gen/skip.rs"), "{rels:?}");
        assert!(!rels.contains(&"debug.log"));
        assert!(!rels.iter().any(|r| r.starts_with("node_modules")));
        let png = files.iter().find(|f| f.rel == "logo.png").unwrap();
        assert!(png.is_binary && png.tokens == 0);
        assert!(
            files
                .iter()
                .find(|f| f.rel == "blob.weird")
                .unwrap()
                .is_binary
        );
        assert!(
            files
                .iter()
                .find(|f| f.rel == "src/main.rs")
                .unwrap()
                .tokens
                > 0
        );
    }

    #[test]
    fn global_mode_ignores_gitignore_but_uses_custom() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, ".gitignore", b"keep.txt\n");
        write(r, "keep.txt", b"hello");
        write(r, "drop.snap", b"x");
        let req = ScanRequest {
            root: r.to_path_buf(),
            mode: IgnoreMode::Global,
            custom_ignores: vec!["*.snap".into()],
        };
        let rels: Vec<String> = scan_blocking(&req)
            .unwrap()
            .into_iter()
            .map(|f| f.rel)
            .collect();
        assert!(rels.contains(&"keep.txt".to_string()));
        assert!(!rels.contains(&"drop.snap".to_string()));
    }
}
