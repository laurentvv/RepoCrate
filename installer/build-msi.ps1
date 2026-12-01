# Build the release executable and the MSI installer into dist/.
# Requirements: Rust toolchain, WiX Toolset v5 CLI (`dotnet tool install --global wix`).
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

New-Item -ItemType Directory -Force dist | Out-Null
$exe = Join-Path $root 'target\release\repocrate.exe'
Copy-Item $exe "dist\RepoCrate-$version-windows-x64.exe" -Force

Push-Location installer
wix build repocrate.wxs -arch x64 -d "Version=$version" -d "ExePath=$exe" -o "..\dist\RepoCrate-$version-windows-x64.msi"
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw 'wix build failed' }

Get-ChildItem dist | ForEach-Object {
    '{0}  {1:N1} MB  {2}' -f $_.Name, ($_.Length / 1MB), (Get-FileHash $_.FullName -Algorithm SHA256).Hash
}
