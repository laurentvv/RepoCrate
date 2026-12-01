//! End-to-end tests of the `repocrate-cli` binary.

use std::path::Path;
use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_repocrate-cli"))
        .args(args)
        .output()
        .expect("run repocrate-cli")
}

fn s(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

fn sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "src/main.rs",
        "fn main() {\n    println!(\"hi\");\n}\n",
    );
    write(
        dir.path(),
        "docs/guide.md",
        "# Guide\n\nSome documentation text.\n",
    );
    write(dir.path(), ".env", "API_TOKEN=supersecretvalue123\n");
    dir
}

#[test]
fn prints_payload_with_instructions() {
    let dir = sample();
    let out = cli(&[dir.path().to_str().unwrap(), "-i", "Explain this", "-q"]);
    assert!(out.status.success(), "{}", s(&out.stderr));
    let text = s(&out.stdout);
    assert!(text.contains("fn main()"));
    assert!(text.contains("<user_instructions>"));
    assert!(text.contains("Explain this"));
}

#[test]
fn sensitive_files_are_excluded_unless_asked() {
    let dir = sample();
    let p = dir.path().to_str().unwrap();
    let out = cli(&[p]);
    assert!(out.status.success());
    assert!(!s(&out.stdout).contains("supersecretvalue123"));
    assert!(s(&out.stderr).contains("sensitive"));

    let out = cli(&[p, "--include-sensitive", "-q"]);
    assert!(out.status.success());
    assert!(s(&out.stdout).contains("supersecretvalue123"));
}

#[test]
fn out_writes_a_file() {
    let dir = sample();
    let dest_dir = tempfile::tempdir().unwrap();
    let dest = dest_dir.path().join("payload.txt");
    let out = cli(&[
        dir.path().to_str().unwrap(),
        "--out",
        dest.to_str().unwrap(),
        "-q",
    ]);
    assert!(out.status.success(), "{}", s(&out.stderr));
    assert!(out.stdout.is_empty());
    let text = std::fs::read_to_string(&dest).unwrap();
    assert!(text.contains("fn main()"));
}

#[test]
fn include_and_ignore_filter() {
    let dir = sample();
    let p = dir.path().to_str().unwrap();
    let out = cli(&[p, "--include", "src/**", "-q", "--no-tree"]);
    let text = s(&out.stdout);
    assert!(text.contains("fn main()"));
    assert!(!text.contains("Some documentation text"));

    let out = cli(&[p, "--ignore", "*.md", "-q", "--no-tree"]);
    let text = s(&out.stdout);
    assert!(text.contains("fn main()"));
    assert!(!text.contains("Some documentation text"));
}

#[test]
fn max_tokens_drops_the_largest_file() {
    let dir = sample();
    let big = "word ".repeat(3000);
    write(dir.path(), "big.txt", &big);
    let p = dir.path().to_str().unwrap();
    let out = cli(&[p, "--max-tokens", "400", "--no-tree"]);
    assert!(out.status.success(), "{}", s(&out.stderr));
    let text = s(&out.stdout);
    assert!(!text.contains("word word word"));
    assert!(text.contains("fn main()"));
    assert!(s(&out.stderr).contains("dropped 1 file"));
}

#[test]
fn max_tokens_works_with_compression() {
    let dir = tempfile::tempdir().unwrap();
    // Mostly comments: much larger on disk than in the compacted payload.
    for i in 0..4 {
        let comments = "// a long remark that compaction removes
"
        .repeat(200);
        let code = format!(
            "fn f{i}() {{ let value = {i}; }}
"
        )
        .repeat(25);
        write(dir.path(), &format!("f{i}.rs"), &(comments + &code));
    }
    let p = dir.path().to_str().unwrap();
    // The whole compacted payload is over the budget, but part of it fits.
    let out = cli(&[p, "--compress", "--max-tokens", "900"]);
    assert!(out.status.success(), "{}", s(&out.stderr));
    assert!(s(&out.stdout).contains("fn f"));
    assert!(s(&out.stderr).contains("dropped"));
}

#[test]
fn oversized_instructions_file_is_rejected() {
    let dir = sample();
    let big = dir.path().join("big-instructions.log");
    std::fs::write(&big, vec![b'a'; 5 * 1024 * 1024 + 1]).unwrap();
    let out = cli(&[
        dir.path().to_str().unwrap(),
        "--instructions-file",
        big.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(s(&out.stderr).contains("larger than 5 MB"));
}

#[test]
fn compress_removes_full_line_comments() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.rs", "// remove this remark\nfn keep() {}\n");
    let p = dir.path().to_str().unwrap();
    let plain = s(&cli(&[p, "-q"]).stdout);
    assert!(plain.contains("remove this remark"));
    let packed = s(&cli(&[p, "-q", "--compress"]).stdout);
    assert!(!packed.contains("remove this remark"));
    assert!(packed.contains("fn keep()"));
}

fn git_ok(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn changed_selects_uncommitted_files() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git not available, skipping");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "old.txt", "committed content\n");
    write(root, "other.txt", "also committed\n");
    assert!(git_ok(root, &["init", "-q", "-b", "main"]));
    assert!(git_ok(root, &["add", "."]));
    assert!(git_ok(root, &["commit", "-q", "-m", "init"]));
    write(root, "old.txt", "committed content\nmodified line\n");
    write(root, "new.txt", "brand new file\n");

    let out = cli(&[root.to_str().unwrap(), "--changed", "-q", "--no-tree"]);
    assert!(out.status.success(), "{}", s(&out.stderr));
    let text = s(&out.stdout);
    assert!(text.contains("modified line"));
    assert!(text.contains("brand new file"));
    assert!(!text.contains("also committed"));
}

#[test]
fn bad_option_exits_with_2() {
    let out = cli(&["--nope", "."]);
    assert_eq!(out.status.code(), Some(2));
    assert!(s(&out.stderr).contains("try --help"));
}

#[test]
fn empty_selection_exits_with_1() {
    let dir = sample();
    let out = cli(&[
        dir.path().to_str().unwrap(),
        "--include",
        "nothing/**",
        "-q",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(s(&out.stderr).contains("no file selected"));
}
