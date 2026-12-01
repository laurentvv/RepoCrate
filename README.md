<p align="center">
  <img src="docs/images/banner.svg" alt="RepoCrate — pick files, count tokens, paste into any LLM" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/made%20with-Rust-orange.svg?logo=rust">
  <img alt="GUI: egui" src="https://img.shields.io/badge/GUI-egui-4d9cd6.svg">
  <img alt="Platforms" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg">
  <img alt="No Electron" src="https://img.shields.io/badge/Electron-free-2ecc71.svg">
</p>

<p align="center">
  <b>RepoCrate</b> is a fast, native desktop app that turns any repository into clean, LLM-ready context.<br>
  Tick the files you need, watch the token count against your model's context window, and copy one
  well-structured block into Claude, ChatGPT, Gemini or any coding agent.
</p>

<p align="center">
  <img src="docs/images/demo.gif" alt="RepoCrate demo: search, select, pick a task and a model, preview, copy" width="100%">
</p>

---

## Why RepoCrate?

Pasting code into an LLM by hand is slow and error-prone: you forget a file, include `node_modules`,
blow past the context window, or lose the folder structure. RepoCrate fixes that in a few clicks:

- **See everything, pick precisely** — a `.gitignore`-aware file tree with tri-state checkboxes and
  per-file / per-folder token counts.
- **Know before you paste** — a live gauge compares the exact payload against the selected model's
  context window (over 400 models from the public OpenRouter catalogue).
- **Paste something the model understands** — files are wrapped in XML documents with their paths, a
  file map, and your instructions placed where current prompting guides recommend.
- **Native and instant** — a single executable written in Rust. It starts immediately and scans a
  typical repository in a fraction of a second, without Node.js or a bundled browser.

RepoCrate is a ground-up Rust port of [PasteMax](https://github.com/kleneway/pastemax) (Electron/React,
no longer maintained). It keeps PasteMax's workflow and its exact output format as an option. See
[RepoCrate vs PasteMax](#repocrate-vs-pastemax) for what changed.

## Screenshots

| Dark | Light |
|:---:|:---:|
| <img src="docs/images/screenshot-dark.png" alt="RepoCrate, dark theme" width="100%"> | <img src="docs/images/screenshot-light.png" alt="RepoCrate, light theme" width="100%"> |

<p align="center">
  <img src="docs/images/screenshot-preview.png" alt="File preview with syntax highlighting" width="85%">
  <br><sub>Preview any file with syntax highlighting before adding it to the selection.</sub>
</p>

## RepoCrate vs PasteMax

RepoCrate keeps everything that made PasteMax useful: the file tree, token counts, task presets,
workspaces, copy history, the OpenRouter model list and the PasteMax output format. The figures below
were **measured, not estimated**: both apps on the same Windows 11 machine, on the same four
repositories, with PasteMax 1.1.1 built from its latest source (Electron 40, its own electron-builder
configuration) and RepoCrate 0.1.0. The engine benchmarks run **PasteMax's own scanner and formatter
code** next to RepoCrate's; the harness is in [`bench/pastemax`](bench/pastemax).

### Footprint

| | PasteMax 1.1.1 | RepoCrate 0.1.0 |
|---|---:|---:|
| Installer download | 103 MB | **6.4 MB** |
| Portable executable | 103 MB | **17.4 MB** |
| Installed on disk | 386 MB, 131 files | **17.4 MB**, 1 executable |
| Processes | 4 | **1** |
| Window created after launch | ≈ 330 ms | **≈ 30 ms** |
| Memory, no folder open | 431 MB | **103 MB** |
| Memory, 45-file repository | 510 MB | **153 MB** |
| Memory, 117-file repository | 543 MB | **155 MB** |
| Memory, 2,400-file repository | 1,641 MB | **188 MB** |
| Memory, 8,000-file repository | 1,808–1,970 MB | **297 MB** |

Memory is the total working set of all the app's processes, median of three launches.

### Scanning speed

Walk the folder, apply ignore rules, read and tokenize every file. Median of five runs after a warm-up.

| Repository | PasteMax | RepoCrate | Speed-up |
|---|---:|---:|---:|
| 43 files | 199 ms | **80 ms** | 2.5× |
| 117 files | 171 ms | **95 ms** | 1.8× |
| 2,400 files | 4,320 ms | **506 ms** | 8.5× |
| 8,000 files | 8,044 ms | **1,598 ms** | 5.0× |

Inside the app, PasteMax needed 0.6 s, 0.7 s, 2.7 s and 8.5–11.9 s to display the complete file list of
these repositories.

### Correctness

- **Ignore rules.** RepoCrate kept 17 files that PasteMax dropped; `git check-ignore` confirms Git keeps all
  17. PasteMax loses the root anchor of patterns (`/config.ts` also hides `src/harness/config.ts`) and
  mishandles re-include chains such as `/img/*` → `!/img/readme/` → `!/img/readme/*.webp`. No file was
  kept by PasteMax and dropped by RepoCrate.
- **Binary files.** PasteMax detects binaries by extension only: on one repository it read two binary
  data files (`.i8`, `.f32`) as text, **428,091 tokens of noise** in the prompt. RepoCrate also inspects the
  content and lists them as binary.
- **Paths sent to the model.** PasteMax writes the absolute path of every file (`File: C:/Users/you/...`),
  which leaks local folder names into every prompt. RepoCrate's structured format uses
  repository-relative paths.
- **Compatibility.** RepoCrate's *PasteMax classic* style was compared with PasteMax's real formatter on
  the four repositories: **byte-identical** output, from 380 KB to 38 MB of text.
- **Token counts** match PasteMax file for file, except files containing the literal `<|endoftext|>`, which
  PasteMax strips before counting and RepoCrate counts as text.
- **Cost of the structured format.** One XML `<document>` per file adds 0.06–0.4 % tokens compared with the
  PasteMax layout for the same files.

### Security

RepoCrate went through a security audit (dependencies, data handling, injections, packaging) and the
findings were fixed. Each PasteMax cell below was checked against its source code, and the secret-file row
was reproduced with both scanners on a test repository.

| | PasteMax | RepoCrate |
|---|---|---|
| **Secret files** (`.env`, `*.pem`, `*.key`, `id_rsa`, `.npmrc`, `.ssh/`, `.aws/`…) not listed in `.gitignore` | Selected on first open and copied into the prompt | Flagged **Sensitive**, never selected automatically, confirmation before copying them |
| **Copy history** | Last 20 full payloads kept in plain text, no size limit, cannot be turned off | 1 MB per entry, 5 MB in total, can be turned off (which erases it) |
| **File names in the output** | Written verbatim: a crafted name can forge lines such as `<user_instructions>` | XML-escaped, control characters neutralised (structured format) |
| **Paths sent to the model** | Absolute, revealing local folder names | Relative to the repository (structured format) |
| **Binary detection** | Extension only: binary data can reach the prompt as text | Extension and content |
| **Model-list request** | No timeout | HTTPS only, 20 s timeout, at most 3 redirects |
| **Large file preview** | Whole file rendered | Truncated at 400 KB, so a crafted file cannot freeze the window |
| **Vulnerability reporting** | No policy | [`SECURITY.md`](SECURITY.md) with private reporting |

Dependency check: the 457 crates in `Cargo.lock` have no known vulnerability in the OSV database.

### Feature differences

| | PasteMax | RepoCrate |
|---|---|---|
| **Runtime** | Electron (bundled Chromium + Node.js), React UI | Native Rust executable, egui UI, no web runtime |
| **Output format** | `File: <absolute path>` blocks in `<file_contents>`, instructions at the end | **Structured XML** by default (one `<document>` per file with its relative `<source>`, task recalled at the top, full instructions at the end), or **PasteMax classic**, byte-identical |
| **Ignore engine** | `.gitignore` files rewritten into prefixed patterns | The [`ignore`](https://crates.io/crates/ignore) crate (ripgrep's engine): Git semantics, nested `.gitignore`, `.ignore`, `.git/info/exclude` |
| **Changing the ignore mode** | Reloads the whole window | Rescans in place, keeping your selection |
| **Rescans** | File cache cleared on every reload | Unchanged files (same size and mtime) are reused, only modified files are re-read |
| **File preview** | Plain text | Syntax highlighting, copy, add/remove from selection |
| **Remembered between sessions** | One global selection; instructions and "include file tree" are reset | Selection and folded folders **per repository**, instructions, task, output style, model and toggles |
| **Model list offline** | Cached for 1 hour, then an error and no context gauge | Last cached list whatever its age, then generic 32K–1M context sizes |
| **Opening a folder** | Folder picker, workspaces | Folder picker, workspaces, recent folders, **drag & drop**, `repocrate <folder>` (the MSI adds it to `PATH`) |
| **Keyboard** | <kbd>Esc</kbd> to cancel a scan | <kbd>Ctrl</kbd>+<kbd>O</kbd>, <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>, <kbd>F5</kbd>, <kbd>Esc</kbd> |
| **Sorting** | Tokens or name | Tokens, name or path |
| **Status** | Unmaintained | Actively developed |

**Where PasteMax is still ahead:** it ships prebuilt macOS (`.dmg`) and Linux (AppImage, `.deb`, `.rpm`)
packages and checks for updates. RepoCrate currently publishes Windows builds only (macOS and Linux build
from source) and has no update checker yet.

## Features

**Selection**
- File tree with tri-state checkboxes: selecting a folder selects everything below it.
- Token count for each file and folder, with a share bar on every selected file card.
- Live search (<kbd>Ctrl</kbd>+<kbd>F</kbd>), expand/collapse all, select/deselect all, sorting by tokens, name or path.
- Selection and folded folders are remembered per repository.

**Exclusions**
- *Automatic* mode: honours every `.gitignore` in the repository, nested ones included.
- *Global* mode: a curated list of build outputs, lock files, caches and secrets, plus your own patterns.
- Built-in defaults always skip `.git`, `node_modules`, `target`, `dist`, minified bundles and similar.
- Binary files are detected by extension **and** by content; files over 5 MB are listed but never read.

**Output**
- Exact token count of the final clipboard payload (tiktoken `o200k_base`, embedded, works offline).
- Context gauge for the selected model, with warnings at 75 %, 90 % and over the limit.
- Two output styles (see below), optional file map, optional list of binary files.
- Task presets (*Feature*, *Refactor*, *Question*, *Debug*) and your own custom presets fill in the instructions.
- Copy history of the last 20 payloads (bounded in size, can be turned off).

**Safety**
- Files that usually hold secrets (`.env`, keys, certificates, `.npmrc`, `.ssh/`, `.aws/`…) are flagged
  **Sensitive**, never selected automatically, and copying them asks for confirmation.
- File names are XML-escaped in the structured output, so a crafted name cannot inject markup.
- Large files are previewed truncated; the model-list request uses HTTPS only, with a timeout.
- See [`SECURITY.md`](SECURITY.md) to report a vulnerability.

**Workflow**
- Live reload: a debounced file watcher rescans on change and re-reads only modified files.
- Workspaces and recent folders, drag & drop a folder onto the window, or launch `repocrate <folder>`.
- Light, dark and system themes.

## Output format

The default **Structured XML** style puts long content first and the request last, with a short recall of
the task at the top. Gemini's and OpenAI's long-context guides both recommend putting the question after
the documents, and OpenAI also suggests stating the instructions at both ends:

````xml
<task>
Refactor the scanner to stream results.
(The complete instructions are in <user_instructions> at the end, after the files.)
</task>

<file_map>
/path/to/repo
├── src
│   ├── core
│   │   └── scan.rs
│   └── main.rs
└── Cargo.toml

</file_map>

<documents>
<document index="1">
<source>src/core/scan.rs</source>
<document_content>
```rust
pub fn scan(req: &ScanRequest) -> Result<Vec<FileEntry>> { … }
```
</document_content>
</document>
…
</documents>

<user_instructions>
Refactor the scanner to stream results.
Keep the public API unchanged.
</user_instructions>
````

The **PasteMax classic** style reproduces PasteMax's output byte for byte (`<file_map>`, then
`File: <absolute path>` blocks inside `<file_contents>`, then `<user_instructions>`), verified against
PasteMax's own formatter, so existing prompts and habits keep working.

> **About token counts.** Counts use OpenAI's `o200k_base` tokenizer and are shown as estimates (≈).
> Claude and Gemini use their own tokenizers, so their counts will differ; recent Claude models count
> roughly 30 % more tokens for the same text.

## Installation

### Windows

Download the latest build from the [Releases page](https://github.com/laurentvv/RepoCrate/releases/latest):

- **`RepoCrate-<version>-windows-x64.msi`**: installer. Adds a Start menu shortcut and puts `repocrate`
  on your `PATH`; uninstall from *Settings → Apps*.
- **`RepoCrate-<version>-windows-x64.exe`**: portable single executable, nothing to install.

The binaries are not code-signed yet, so Windows SmartScreen may warn on first launch:
choose *More info → Run anyway*. Each release lists SHA-256 checksums.

### From source (Windows, macOS, Linux)

RepoCrate builds with a recent Rust toolchain (1.100 or newer):

```sh
git clone https://github.com/laurentvv/RepoCrate.git
cd RepoCrate
cargo build --release
```

The executable is `target/release/repocrate` (`repocrate.exe` on Windows). Copy it anywhere on your
`PATH`; it has no runtime dependencies.

<details>
<summary>Linux build dependencies</summary>

eframe needs the usual windowing and OpenGL development packages. On Debian/Ubuntu:

```sh
sudo apt install libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
  libgl1-mesa-dev
```
</details>

## Usage

1. Open a folder with **Open folder** (<kbd>Ctrl</kbd>+<kbd>O</kbd>), drag it onto the window, or run `repocrate path/to/repo`.
2. Tick the files and folders you want. Everything usable is selected the first time you open a repository.
3. Optionally pick a **task type** and write your instructions.
4. Choose the target **model** to check the context gauge.
5. Press **Copy all selected** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>) and paste into your assistant.

| Shortcut | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | Open a folder |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Search the file tree |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> | Copy all selected files |
| <kbd>F5</kbd> | Rescan the folder |
| <kbd>Esc</kbd> | Cancel a running scan |

## Privacy

RepoCrate is offline-first. Your files never leave your machine: the only network request downloads the
public model list from `openrouter.ai/api/v1/models` over HTTPS (cached for one hour, with an offline
fallback); it sends no file, path or selection. Settings are stored locally in the OS-standard application
data directory, including the copy history, which can be turned off. Details in [`SECURITY.md`](SECURITY.md).

## Architecture

```
src/
├── lib.rs             core library, no GUI dependency
├── core/
│   ├── scan.rs        parallel walk, ignore rules, binary sniffing, incremental reuse
│   ├── ignore_rules.rs  default / global patterns, .gitignore collection
│   ├── tokens.rs      o200k_base counting
│   ├── tree.rs        folder tree with aggregated token counts
│   ├── format.rs      Structured XML and PasteMax output styles
│   ├── pastemax_lang.rs  PasteMax's language table, generated from its source
│   ├── models.rs      OpenRouter catalogue and context gauge levels
│   ├── tasks.rs       task presets
│   └── watcher.rs     debounced file watcher
├── app.rs             application state: scans, selection, copy
├── settings.rs        persisted settings
└── ui/                egui panels, dialogs, theme and widgets
```

`examples/bench_scan.rs` and `examples/bench_format.rs`, with the scripts in `bench/pastemax`, reproduce the
PasteMax comparison.

Built with [egui/eframe](https://github.com/emilk/egui), [ignore](https://crates.io/crates/ignore),
[tiktoken-rs](https://crates.io/crates/tiktoken-rs), [notify](https://crates.io/crates/notify),
[rayon](https://crates.io/crates/rayon), [rfd](https://crates.io/crates/rfd) and
[syntect](https://crates.io/crates/syntect) (via `egui_extras`).

## Development

```sh
cargo test                     # unit tests: scanning, ignore rules, output formats, tokens
cargo clippy --all-targets     # lints, expected to be clean
cargo run -- path/to/repo      # run in debug mode on a folder
```

Windows packages are built locally with `installer/build-msi.ps1` (needs the
[WiX Toolset](https://wixtoolset.org) CLI: `dotnet tool install --global wix`); the output lands in `dist/`.
The app icon is generated by `assets/icons/make_icon.py`.

## Roadmap

- Prebuilt binaries for macOS and Linux, code-signed Windows builds
- Per-vendor token counting (Claude and Gemini count endpoints, opt-in)
- Content search and saved selection presets

## Acknowledgements

- [PasteMax](https://github.com/kleneway/pastemax) by kleneway and contributors, the original app this
  project ports.
- [Phosphor Icons](https://phosphoricons.com) (MIT), bundled in `assets/fonts/`.

## License

[MIT](LICENSE)
