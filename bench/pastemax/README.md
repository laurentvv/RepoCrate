# PasteMax comparison harness

Scripts used to produce the measured figures in the main README's *RepoCrate vs PasteMax* section.
They run **PasteMax's own code** (its scanner and its copy formatter) next to RepoCrate's, on the same
repositories, so the comparison does not rely on reading the source.

## Setup

1. Copy a PasteMax checkout (without `.git`) into a work directory, e.g. `<work>/pastemax`, then:
   ```sh
   cd <work>/pastemax
   npm ci
   npm run package:win          # packaged app in release-builds/
   ./node_modules/.bin/esbuild src/utils/contentFormatUtils.ts --bundle --platform=node --format=cjs --outfile=<work>/pm_format.cjs
   ./node_modules/.bin/esbuild src/utils/languageUtils.ts --bundle --platform=node --format=cjs --outfile=<work>/pm_lang.cjs
   ```
2. Build the RepoCrate side: `cargo build --release --examples` (and `cargo build --release` for the app).

## Scripts

| Script | What it measures |
|---|---|
| `pastemax_scan.cjs` | Runs PasteMax's `readFilesRecursively` under plain Node (an `electron` stub provides `app.getAppPath()`), prints timing and the kept files as JSON. Counterpart: `examples/bench_scan.rs`. |
| `run_bench.py` | Scanner benchmark: warm-up + 5 runs per tool and repository, median time, and a file-by-file diff (kept files, binary detection, token counts). |
| `pastemax_format.cjs` | Selects every usable text file and formats it with PasteMax's real formatter; dumps the output and the exact file data. Counterpart: `examples/bench_format.rs` (byte comparison and token cost of both styles). |
| `gen_lang_rs.cjs` | Regenerates `src/core/pastemax_lang.rs` from PasteMax's language tables. |
| `app_bench.ps1` | Packaged apps: time until the window exists, process count and memory, idle and (RepoCrate) with each repository loaded. Its PasteMax "with repository" rows are not reliable: the folder written to `localStorage` is not always persisted before the forced restart. Use `pm_load_bench.ps1` for PasteMax with a repository. |
| `pm_load_bench.ps1` | PasteMax only: time from a page reload to a complete file list (through the local Chromium debug port, `cdp_eval.cjs`) and memory once loaded. These are the PasteMax figures used in the README. |

Both PowerShell scripts **force-close every running PasteMax (and, for `app_bench.ps1`, RepoCrate)
process** between runs. PasteMax always runs with an isolated `--user-data-dir` and a random local debug
port; repository paths are JSON-escaped before being written into the page.

Ground truth for ignore rules: `git check-ignore` on every file kept by only one of the tools.
