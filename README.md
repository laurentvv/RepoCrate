# RepoCrate

> Select repository files, count tokens, copy everything formatted — ready to paste into your LLM.

A native **100 % Rust** port of [PasteMax](https://github.com/kleneway/pastemax) (Electron/React/TypeScript):
same mission — sharing code with AI assistants — without Node or Chromium. Single executable, starts instantly.

## Features

- **File tree** with tri-state checkboxes (recursive folder selection), per-file and per-folder token counts,
  live search (Ctrl+F), expand/collapse all, select/deselect all.
- **Token counting** with tiktoken `o200k_base` (embedded, offline) on the final clipboard payload, shown as an
  estimate (≈): Claude and Gemini use their own tokenizers and will report different counts.
- **Context gauge** against the selected model's context window (OpenRouter catalogue, cached 1 h, offline fallback).
- **Formatted copy**, two output styles:
  - *Structured XML* (default): `<task>` recall of the first instruction line, optional `<file_map>` ASCII
    tree, one `<document index="n"><source>path</source><document_content>…</document_content></document>`
    per file (fenced code, fence lengthened when the file itself contains backticks), optional
    `<binary_files>`, then the full `<user_instructions>` last — long content first, query at the end, as
    the Gemini and OpenAI long-context guides recommend.
  - *PasteMax classic*: byte-compatible with PasteMax (`File: path` blocks inside `<file_contents>`).
- **Smart exclusions**: PasteMax default patterns, two modes — *Automatic* (every `.gitignore` in the repo,
  nested ones included) or *Global* (static list + your custom patterns). Binary detection by extension
  **and** by content sniffing; files over 5 MB are listed but skipped.
- **Live reload**: debounced file watcher, incremental rescans (unchanged files are not re-read).
- **Preview** with syntax highlighting, per-file copy.
- **Task types** (Feature, Refactor, Question, Debug + your own) that pre-fill the instructions.
- **Workspaces**, recent folders, **copy history** (last 20), light / dark / system theme.
- Drag & drop a folder onto the window, or pass it on the command line: `repocrate <folder>`.

## Shortcuts

| Keys | Action |
|---|---|
| Ctrl+O | Open folder |
| Ctrl+F | Search the tree |
| Ctrl+Shift+C | Copy all selected |
| F5 | Refresh |
| Esc | Cancel a running scan |

## Stack

Rust 1.100 (edition 2024) · egui / eframe 0.37 · ignore 0.4 · tiktoken-rs 0.12 · notify 9 · rayon · rfd ·
egui_extras (syntect highlighting) · ureq 3. Icons: [Phosphor](https://phosphoricons.com) (MIT, see
`assets/fonts/PHOSPHOR-LICENSE.txt`).

## Layout

```
src/
  lib.rs          core library (no GUI)
  core/           scan, ignore rules, tokens, tree, copy format, models, tasks, watcher
  app.rs          application state: scans, selection, copy
  settings.rs     persisted settings
  ui/             egui panels, dialogs, theme, widgets
```

## Build & test

```sh
cargo test
cargo clippy --all-targets
cargo build --release   # target/release/repocrate(.exe)
```

## Reference

Reference behaviour: `D:\GIT_EXT\pastemax` (read-only clone, project no longer maintained).

## License

MIT
