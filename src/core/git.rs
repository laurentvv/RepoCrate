//! Git integration: list the files a working tree changed, through the `git` command line.
//!
//! Paths are returned relative to the scanned folder (`/`-separated), which may be a
//! sub-folder of the repository; files outside it are left out. `git` is optional: every
//! function reports a readable error when it is missing.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

/// Which changes to select.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeScope {
    /// Staged, unstaged and untracked (not ignored) files.
    Uncommitted,
    /// Everything that differs from the merge base with this branch or commit (committed or
    /// not), plus untracked files: the content of a pull request against it.
    SinceBase(String),
}

/// `git -C <root>` with options that keep an untrusted repository from running programs or
/// taking locks.
fn git(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(root)
        // A repository's own config could name an fsmonitor hook: never run it.
        .args(["-c", "core.fsmonitor=false"])
        // Read-only queries must not take the index lock (a concurrent `git` would fail).
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the GUI build has no console, do not flash one.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn run(root: &Path, args: &[&str]) -> anyhow::Result<Vec<u8>> {
    let out = git(root).args(args).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            anyhow::anyhow!("git is not installed or not on the PATH")
        } else {
            anyhow::anyhow!("could not run git: {e}")
        }
    })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("git failed");
        anyhow::bail!("{}", first.trim());
    }
    Ok(out.stdout)
}

/// NUL-separated output (`-z`) to `/`-separated paths.
fn split_z(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes
        .split(|&b| b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).replace('\\', "/"))
}

/// True when `root` is inside a git working tree.
pub fn is_repo(root: &Path) -> bool {
    run(root, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|o| o.trim_ascii() == b"true")
}

/// The branch pull requests usually target: `origin/HEAD`, else `main` / `master` (local, then
/// remote). `None` when none exists.
pub fn default_base(root: &Path) -> Option<String> {
    if let Ok(out) = run(
        root,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    ) {
        let name = String::from_utf8_lossy(&out).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    ["main", "master", "origin/main", "origin/master"]
        .into_iter()
        .find(|b| {
            run(
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{b}^{{commit}}"),
                ],
            )
            .is_ok()
        })
        .map(str::to_string)
}

/// Files changed in `scope`, relative to `root`, sorted and without duplicates. Deleted files
/// are included by git: callers keep only the ones that still exist in their scan.
pub fn changed_files(root: &Path, scope: &ChangeScope) -> anyhow::Result<Vec<String>> {
    // `--relative` keeps only paths under `root` and makes them relative to it; external diff
    // drivers and text conversions are never needed for a name list.
    const DIFF: [&str; 6] = [
        "diff",
        "--name-only",
        "-z",
        "--relative",
        "--no-renames",
        "--no-ext-diff",
    ];
    let mut out = BTreeSet::new();
    match scope {
        ChangeScope::Uncommitted => {
            out.extend(split_z(&run(root, &DIFF)?));
            let mut cached = DIFF.to_vec();
            cached.push("--cached");
            out.extend(split_z(&run(root, &cached)?));
        }
        ChangeScope::SinceBase(base) => {
            let base = base.trim();
            anyhow::ensure!(
                !base.is_empty() && !base.starts_with('-'),
                "invalid base branch: {base:?}"
            );
            // Working tree (committed + staged + unstaged) against the merge base.
            let mut args = DIFF.to_vec();
            args.extend(["--merge-base", base, "--"]);
            out.extend(split_z(&run(root, &args)?));
        }
    }
    // Untracked files that are not ignored (paths are relative to `root` already).
    out.extend(split_z(&run(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?));
    Ok(out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn has_git() -> bool {
        Command::new("git").arg("--version").output().is_ok()
    }

    fn sh(root: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    /// Repository with `main` holding a.txt and sub/b.txt, then a `feature` branch.
    fn repo() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path().to_path_buf();
        sh(&r, &["init", "-q", "-b", "main"]);
        write(&r, "a.txt", "a\n");
        write(&r, "sub/b.txt", "b\n");
        write(&r, ".gitignore", "*.log\n");
        sh(&r, &["add", "."]);
        sh(&r, &["commit", "-q", "-m", "init"]);
        sh(&r, &["switch", "-q", "-c", "feature"]);
        (dir, r)
    }

    #[test]
    fn uncommitted_and_since_base() {
        if !has_git() {
            return;
        }
        let (_dir, r) = repo();
        assert!(is_repo(&r));
        assert_eq!(default_base(&r).as_deref(), Some("main"));

        write(&r, "sub/c.txt", "committed on feature\n");
        sh(&r, &["add", "."]);
        sh(&r, &["commit", "-q", "-m", "c"]);
        write(&r, "a.txt", "changed\n"); // unstaged
        write(&r, "sub/new.txt", "untracked\n");
        write(&r, "noise.log", "ignored\n");

        let unc = changed_files(&r, &ChangeScope::Uncommitted).unwrap();
        assert_eq!(unc, ["a.txt", "sub/new.txt"]);

        let pr = changed_files(&r, &ChangeScope::SinceBase("main".into())).unwrap();
        assert_eq!(pr, ["a.txt", "sub/c.txt", "sub/new.txt"]);

        // Scanning a sub-folder: paths are relative to it, others are left out.
        let sub = changed_files(&r.join("sub"), &ChangeScope::SinceBase("main".into())).unwrap();
        assert_eq!(sub, ["c.txt", "new.txt"]);
    }

    #[test]
    fn rejects_option_like_base_and_non_repos() {
        if !has_git() {
            return;
        }
        let (_dir, r) = repo();
        assert!(changed_files(&r, &ChangeScope::SinceBase("--output=x".into())).is_err());
        let plain = tempfile::tempdir().unwrap();
        assert!(!is_repo(plain.path()));
        assert!(changed_files(plain.path(), &ChangeScope::Uncommitted).is_err());
    }
}
