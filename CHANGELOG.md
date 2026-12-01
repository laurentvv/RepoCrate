# Changelog

All notable changes to RepoCrate. Versions follow [Semantic Versioning](https://semver.org).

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

[0.1.2]: https://github.com/laurentvv/RepoCrate/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/laurentvv/RepoCrate/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/laurentvv/RepoCrate/releases/tag/v0.1.0
