//! Exclusion rules, ported from PasteMax `electron/excluded-files.js`.

use std::path::Path;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};

/// How ignore rules are chosen for a scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IgnoreMode {
    /// Defaults + every `.gitignore` / `.ignore` found in the repository (nested ones included).
    #[default]
    Automatic,
    /// Defaults + a static global list + the user's custom patterns; `.gitignore` is not read.
    Global,
}

/// Always applied, whatever the mode.
pub const DEFAULT_PATTERNS: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    "bower_components",
    "vendor",
    "dist",
    "build",
    "out",
    ".next",
    "target",
    "bin",
    "Debug",
    "Release",
    "x64",
    "x86",
    ".output",
    "*.min.js",
    "*.min.css",
    "*.bundle.js",
    "*.compiled.*",
    "*.generated.*",
    ".cache",
    ".parcel-cache",
    ".webpack",
    ".turbo",
    ".idea",
    ".vscode",
    ".vs",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    "*.asar",
    "release-builds",
];

/// Added in [`IgnoreMode::Global`] only.
pub const GLOBAL_PATTERNS: &[&str] = &[
    "npm-debug.log*",
    "yarn-debug.log*",
    "yarn-error.log*",
    "node_modules/**",
    "*.min.js",
    "*.map",
    "__pycache__/**",
    "*.pyc",
    "*.pyo",
    "*.pyd",
    ".pytest_cache/**",
    ".coverage",
    ".python-version",
    "venv/**",
    ".venv/**",
    "*.egg-info/**",
    "pip-log.txt",
    "pip-delete-this-directory.txt",
    "go.sum",
    "go.mod",
    "vendor/**",
    "*.class",
    "*.jar",
    "target/**",
    ".gradle/**",
    "Gemfile.lock",
    ".bundle/**",
    "composer.lock",
    "Cargo.lock",
    "bin/**",
    "obj/**",
    "*.suo",
    "*.user",
    "*.zip",
    "*.tar.gz",
    "*.tgz",
    "*.rar",
    ".idea",
    ".vscode",
    ".vs",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    "*.swp",
    "*.swo",
    "logs/**",
    "*.log",
    "*.sqlite",
    "*.db",
    ".env*",
    ".aws/**",
    "*.pem",
    "*.key",
];

/// Extensions treated as binary without reading the file (lower-case, without the dot).
pub const BINARY_EXTENSIONS: &[&str] = &[
    "svg", "jpg", "jpeg", "png", "gif", "bmp", "tiff", "ico", "icns", "webp", "psd", "heic",
    "heif", "mp4", "avi", "mov", "mkv", "mp3", "wav", "ogg", "flac", "pdf", "doc", "docx", "xls",
    "xlsx", "ppt", "pptx", "zip", "rar", "tar", "gz", "7z", "exe", "dll", "so", "class", "o",
    "pyc", "db", "sqlite", "sqlite3", "bin", "dat", "ttf", "otf", "woff", "woff2", "cmap",
    // Additions over PasteMax: common binaries that would otherwise be sniffed.
    "pdb", "lib", "a", "dylib", "wasm", "rlib", "jar", "avif", "mp2", "m4a", "webm", "duckdb",
];

/// True when the extension of `path` is in [`BINARY_EXTENSIONS`].
pub fn has_binary_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| BINARY_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Patterns applied on top of `.gitignore` handling for the given mode.
pub fn active_patterns(mode: IgnoreMode, custom: &[String]) -> Vec<String> {
    let mut out: Vec<String> = DEFAULT_PATTERNS.iter().map(|s| s.to_string()).collect();
    if mode == IgnoreMode::Global {
        out.extend(GLOBAL_PATTERNS.iter().map(|s| s.to_string()));
        let mut extra: Vec<String> = custom
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        extra.sort();
        out.extend(extra);
    }
    out
}

/// Compile `patterns` with gitignore semantics, rooted at `root`.
pub fn build_matcher(root: &Path, patterns: &[String]) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    for p in patterns {
        // An invalid user pattern must not break the scan: skip it.
        let _ = builder.add_line(None, p);
    }
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// One `.gitignore` file and its active rules, for the "Applied Ignore Patterns" dialog.
#[derive(Debug, Clone)]
pub struct GitignoreFile {
    /// Directory holding the file, relative to the root (`./` for the root itself).
    pub dir: String,
    pub patterns: Vec<String>,
}

/// Collect every `.gitignore` under `root` (skipping default-excluded folders).
pub fn collect_gitignores(root: &Path) -> Vec<GitignoreFile> {
    let defaults = build_matcher(
        root,
        &DEFAULT_PATTERNS
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
    );
    let mut out = Vec::new();
    // Same walk rules as an Automatic scan (`scan::run`): rules above `root` are not applied,
    // so the dialog lists exactly the files the scan honours.
    let walker = ignore::WalkBuilder::new(root)
        .hidden(false)
        .parents(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .ignore(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(move |e| {
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !defaults.matched(e.path(), is_dir).is_ignore()
        })
        .build();
    for entry in walker.flatten() {
        if entry.file_name() != ".gitignore" {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let patterns: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        let dir = entry
            .path()
            .parent()
            .and_then(|p| p.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "./".to_string());
        out.push(GitignoreFile { dir, patterns });
    }
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_dirs_and_globs() {
        let root = Path::new("/r");
        let m = build_matcher(root, &active_patterns(IgnoreMode::Automatic, &[]));
        assert!(m.matched(Path::new("/r/node_modules"), true).is_ignore());
        assert!(m.matched(Path::new("/r/web/app.min.js"), false).is_ignore());
        assert!(!m.matched(Path::new("/r/src/main.rs"), false).is_ignore());
    }

    #[test]
    fn global_mode_adds_custom() {
        let pats = active_patterns(IgnoreMode::Global, &["  *.snap ".into(), String::new()]);
        assert!(pats.contains(&"*.snap".to_string()));
        assert!(pats.contains(&"Cargo.lock".to_string()));
        let auto = active_patterns(IgnoreMode::Automatic, &["*.snap".into()]);
        assert!(!auto.contains(&"*.snap".to_string()));
    }

    #[test]
    fn gitignores_above_root_are_not_applied() {
        let dir = tempfile::tempdir().unwrap();
        // An ignore file in the parent folder must not hide the repository's own rules.
        std::fs::write(
            dir.path().join(".gitignore"),
            "inner
",
        )
        .unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join("inner")).unwrap();
        std::fs::write(
            repo.join(".gitignore"),
            "*.log
",
        )
        .unwrap();
        std::fs::write(
            repo.join("inner/.gitignore"),
            "# c
*.tmp
",
        )
        .unwrap();
        let found = collect_gitignores(&repo);
        let dirs: Vec<&str> = found.iter().map(|g| g.dir.as_str()).collect();
        assert_eq!(dirs, ["./", "inner"]);
        assert_eq!(found[1].patterns, ["*.tmp"]);
    }

    #[test]
    fn binary_ext() {
        assert!(has_binary_extension(Path::new("a/B.PNG")));
        assert!(!has_binary_extension(Path::new("a/b.rs")));
    }
}
