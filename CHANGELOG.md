# Changelog

All notable changes to RepoCrate. Versions follow [Semantic Versioning](https://semver.org).

## [0.3.0] - 2026-12-02

### Added

- **Export to a file**: a button next to **Copy all selected** (or Ctrl+Shift+S)
  writes the payload to a file through the native save dialog — suggested as `<repository>-prompt.xml`
  in the **Structured XML** style, `<repository>-prompt.txt` in **PasteMax classic** (`repocrate-prompt.*`
  when no folder is open). Exports are recorded in the copy history with an `N files · export` label, and
  the sensitive-file confirmation applies to them too.

## [0.2.0] - 2026-12-01

### Added

- **Git selection**: select the files with uncommitted changes, or every file that differs from the
  default branch (`origin/HEAD`, `main` or `master`), untracked files included. Runs the `git` command
  line with repository hooks such as `core.fsmonitor` disabled.
- **Fit to context**: when the payload exceeds the model's context, **Fit** deselects the largest files
  until it fits.
- **Compact code** (lossy, off by default): drops full-line comments and blank lines from code and
  trailing spaces everywhere; the tokens saved are shown next to the total.
- **Content search**: the sidebar search can also look inside file contents.
- **`repocrate-cli`**: a command-line companion with the same scan and output styles, writing to stdout,
  a file or the clipboard, with git filters, include/ignore patterns and a token budget. The Windows
  installer puts it next to the app, and the release assets carry a standalone executable.

### Changed

- The *Applied Ignore Patterns* dialog reads `.gitignore` files in the background instead of freezing the
  window on large repositories.
- **Uninstalling the Windows installer now also removes the app's settings folder** (`%APPDATA%\repocrate`,
  including the copy history). A version upgrade keeps it.

### Fixed

- **Scans**: a scan cancelled by opening another folder (or by a live reload) could still deliver
  its result, or its error, to the scan that replaced it. Each scan now has its own channel.
- **Custom task types**: labels differing only by punctuation or non-ASCII letters (`Docs!` /
  `Docs?`, `Feature!` vs the built-in Feature) shared one id, so editing or deleting one hit both.
  New ids are made unique.
- **Applied Ignore Patterns dialog**: `.gitignore` files above the opened folder could hide nested
  rules that the scan does apply; the dialog now walks the folder exactly like the scan.
- **Model choice**: a saved model missing from a fresh cached catalogue is replaced by the default
  instead of leaving the context gauge empty.
- **Display**: counts just under a unit boundary read `1.0M` / `1M tokens` instead of `1000.0K` /
  `1000k tokens`; the "Sensitive" badge tooltip lost a run of stray spaces.
- **Keyboard shortcuts** (Ctrl+O, Ctrl+Shift+C, Ctrl+F, F5, Esc) no longer act on the window behind an
  open dialog; "Deselect them and copy" now says so when nothing is left to copy.
- **Windows**: the executables statically link the C runtime, so they run on a clean Windows machine
  without the Visual C++ redistributable. Previous releases exited at launch with `STATUS_DLL_NOT_FOUND`
  on such machines (found by installing the MSI in a clean Windows Sandbox).

## [0.1.2] - 2026-12-01

### Fixed

- **Copying now reaches the system clipboard.** eframe was built without its `clipboard` feature, so
  copies were recorded in the history but nothing could be pasted (affected 0.1.0 and 0.1.1).

### Security

Fixes from a security audit (dependencies, data handling, injections, packaging):

- **Sensitive files**: `.env`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa`, `.npmrc`, anything under
  `.ssh/` or `.aws/`… are flagged, never selected automatically, and copying them asks for confirmation.
- **Structured output**: file names are XML-escaped and control characters neutralised; unknown
  extensions only become fence languages when they are plain tokens.
- **Copy history**: 1 MB per entry, 5 MB in total, and a "Keep copy history" toggle that erases it.
- **Network**: the model-list request is HTTPS only, with a 20 s timeout and at most 3 redirects.
- **Preview**: files over 400 KB are previewed truncated instead of freezing the window.
- **Installer**: the Start menu shortcut key path moved from HKCU to HKLM (per-machine package);
  `build-msi.ps1` builds with `--locked` and writes `SHA256SUMS.txt`.
- `SECURITY.md` (private reporting), secret files added to `.gitignore`, safer benchmark scripts.

## [0.1.1] - 2026-12-01

### Fixed

- **PasteMax classic** output is now byte-identical to PasteMax, verified against PasteMax's own formatter
  on four repositories (380 KB to 38 MB of output):
  - `File:` lines carry the absolute path, as PasteMax writes them;
  - code-fence languages come from PasteMax's own language table;
  - the file tree and the name sort follow PasteMax's `localeCompare` ordering.

### Documentation

- README: measured *RepoCrate vs PasteMax* comparison (footprint, memory, scan speed, correctness) and the
  benchmark harness in `bench/pastemax`.

## [0.1.0] - 2026-12-01

First public release: native Rust port of PasteMax with an egui interface, Structured XML and PasteMax
output styles, `.gitignore`-aware scanning, token counting and context gauge, Windows exe and MSI.

[Unreleased]: https://github.com/laurentvv/RepoCrate/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/laurentvv/RepoCrate/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/laurentvv/RepoCrate/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/laurentvv/RepoCrate/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/laurentvv/RepoCrate/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/laurentvv/RepoCrate/releases/tag/v0.1.0
