# Security policy

## Reporting a vulnerability

Please report security issues **privately** through GitHub:
[Security → Report a vulnerability](https://github.com/laurentvv/RepoCrate/security/advisories/new).
Do not open a public issue for a vulnerability. You can expect a first answer within a week.

Only the latest release is supported with security fixes.

## What RepoCrate does with your data

- Files are read locally and never uploaded. The only network request downloads the public model list from
  `https://openrouter.ai/api/v1/models` (HTTPS only, 20 s timeout); it sends no file, path or selection.
- Copied payloads go to the system clipboard. The copy history is stored in plain text in the settings
  file (last 20 copies, 1 MB per entry, 5 MB in total); it can be turned off in the history dialog, which
  also erases it.
- Files that usually hold secrets (`.env`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa`, `.npmrc`,
  anything under `.ssh/` or `.aws/`, …) are flagged as **Sensitive**: they are never selected
  automatically, and copying them asks for confirmation.
- In the structured output, file names are XML-escaped so a crafted name in an untrusted repository
  cannot inject markup. File **contents** are pasted verbatim inside an adaptive code fence: a file can
  still contain text meant to steer the model (prompt injection). Review untrusted repositories before
  pasting them into an assistant.
- Git selection (in the app and `repocrate-cli --changed*`) runs the local `git` command with read-only
  queries (`diff --name-only`, `ls-files`, `rev-parse`), `core.fsmonitor` disabled so a repository's own
  configuration cannot start a program, no index lock, and a base branch that cannot be passed as an
  option. The app runs it when a folder is opened (to detect the repository and its default branch) and
  when you ask for a git selection; nothing else uses it.
- `repocrate-cli` excludes sensitive files unless `--include-sensitive` is given, and says how many it left
  out.

## Verifying a release

Windows binaries are not code-signed yet, so SmartScreen may warn on first launch. Each release lists
SHA-256 checksums in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\RepoCrate-<version>-windows-x64.msi -Algorithm SHA256
```

The checksums are published on the same release page as the binaries, so they protect against corrupted
downloads, not against a compromised release. Building from source (`cargo build --release --locked`,
see the README) is the fully verifiable path. Code signing is planned.
