# Changelog

All notable changes to RepoCrate. Versions follow [Semantic Versioning](https://semver.org).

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

[0.1.1]: https://github.com/laurentvv/RepoCrate/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/laurentvv/RepoCrate/releases/tag/v0.1.0
