# Build the release executables and the MSI installer into dist/, with SHA256SUMS.txt.
# Requirements: Rust toolchain, WiX Toolset v5 CLI (`dotnet tool install --global wix`).
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9]+\.[0-9]+\.[0-9]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'could not read a x.y.z version from Cargo.toml' }

# --locked: build exactly the dependency versions recorded in Cargo.lock.
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

New-Item -ItemType Directory -Force dist | Out-Null
$exe = Join-Path $root 'target\release\repocrate.exe'
$cli = Join-Path $root 'target\release\repocrate-cli.exe'
$exeOut = "RepoCrate-$version-windows-x64.exe"
$cliOut = "repocrate-cli-$version-windows-x64.exe"
$msiOut = "RepoCrate-$version-windows-x64.msi"
Copy-Item $exe "dist\$exeOut" -Force
Copy-Item $cli "dist\$cliOut" -Force

Push-Location installer
wix build repocrate.wxs -arch x64 -d "Version=$version" -d "ExePath=$exe" -d "CliPath=$cli" -o "..\dist\$msiOut"
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw 'wix build failed' }
Remove-Item "dist\RepoCrate-$version-windows-x64.wixpdb" -ErrorAction SilentlyContinue

# Checksums in `sha256sum -c` format, for the release page.
$sums = foreach ($name in $exeOut, $cliOut, $msiOut) {
    '{0} *{1}' -f (Get-FileHash "dist\$name" -Algorithm SHA256).Hash.ToLower(), $name
}
# LF line endings: `sha256sum -c` on Linux/macOS/Git Bash rejects CRLF.
[IO.File]::WriteAllText((Join-Path $root 'dist\SHA256SUMS.txt'), (($sums -join "`n") + "`n"))

Get-Content dist\SHA256SUMS.txt
"wix $(wix --version) | $(rustc --version)"
