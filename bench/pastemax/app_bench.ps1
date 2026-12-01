# Launch-time and memory benchmark: packaged PasteMax vs RepoCrate, same repositories.
# WARNING: force-closes every running PasteMax and RepoCrate process between runs.
# PasteMax runs with an isolated --user-data-dir and a random local debug port.
# Usage: app_bench.ps1 -Work <dir holding pastemax\release-builds> -Out <file.json> -Repos <path>, <path>...
param([string]$Work, [string]$Out, [string[]]$Repos)
$ErrorActionPreference = 'Stop'
$pmExe = "$Work\pastemax\release-builds\win-unpacked\PasteMax.exe"
$rcExe = Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'target\release\repocrate.exe'
$prof = "$Work\pm-profile"   # isolated PasteMax profile: the user's own profile is never touched
$empty = "$Work\empty-folder"; New-Item -ItemType Directory -Force $empty | Out-Null
$cdp = "$PSScriptRoot\cdp_eval.cjs"
$port = Get-Random -Minimum 20000 -Maximum 60000
$repos = [ordered]@{ 'idle' = $null }
foreach ($r in $Repos) { $repos[(Split-Path -Leaf $r)] = $r.Replace('\', '/') }
$runs = 3

function Get-Mem($name) {
  $ps = Get-Process $name -ErrorAction SilentlyContinue
  [pscustomobject]@{ procs = @($ps).Count; ws = ($ps | Measure-Object WorkingSet64 -Sum).Sum / 1MB; priv = ($ps | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB }
}
function Wait-Window($p) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($p.MainWindowHandle -eq 0 -and $sw.ElapsedMilliseconds -lt 30000) { Start-Sleep -Milliseconds 10; $p.Refresh() }
}
function Stop-All { Get-Process PasteMax, repocrate -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 1500 }
function Set-PmFolder($folder) {
  Stop-All
  $p = Start-Process $pmExe -ArgumentList "--remote-debugging-port=$port", "--user-data-dir=`"$prof`"" -PassThru
  Wait-Window $p; Start-Sleep -Seconds 2
  if ($folder) { $js = "localStorage.clear(); localStorage.setItem('pastemax-selected-folder', $(ConvertTo-Json $folder -Compress)); 'ok'" }
  else { $js = "localStorage.clear(); 'ok'" }
  node $cdp $port $js | Out-Null
  Start-Sleep -Seconds 2
  Stop-All
}

$results = @()
foreach ($name in $repos.Keys) {
  $repo = $repos[$name]
  for ($i = 1; $i -le $runs; $i++) {
    # ---- PasteMax
    Set-PmFolder $repo
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $pmExe -ArgumentList "--remote-debugging-port=$port", "--user-data-dir=`"$prof`"" -PassThru
    Wait-Window $p; $win = $sw.ElapsedMilliseconds
    $ready = $null
    if ($repo) {
      while ($sw.ElapsedMilliseconds -lt 120000) {
        $t = node $cdp $port "(document.body.innerText.match(/(\d[\d,]*) Files \|/i)||[])[1]||''" 2>$null
        if ($t -match '"([1-9][\d,]*)"') { $ready = $sw.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 100
      }
    }
    Start-Sleep -Seconds 4
    $m = Get-Mem 'PasteMax'
    $results += [pscustomobject]@{ app = 'PasteMax'; repo = $name; run = $i; window_ms = $win; ready_ms = $ready; procs = $m.procs; ws_mb = [math]::Round($m.ws); priv_mb = [math]::Round($m.priv) }
    Stop-All
    # ---- RepoCrate
    $target = if ($repo) { $repo } else { $empty }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $rcExe -ArgumentList "`"$target`"" -PassThru
    Wait-Window $p; $win = $sw.ElapsedMilliseconds
    Start-Sleep -Seconds 4
    $m = Get-Mem 'repocrate'
    $results += [pscustomobject]@{ app = 'RepoCrate'; repo = $name; run = $i; window_ms = $win; ready_ms = $null; procs = $m.procs; ws_mb = [math]::Round($m.ws); priv_mb = [math]::Round($m.priv) }
    Stop-All
    Write-Host ("{0} run {1} done" -f $name, $i)
  }
}
$results | ConvertTo-Json | Set-Content -Encoding utf8 $Out
$results | Group-Object app, repo | ForEach-Object {
  $g = $_.Group
  $med = { param($v) $s = @($v | Sort-Object); $s[[int][math]::Floor($s.Count / 2)] }
  [pscustomobject]@{
    app = $g[0].app; repo = $g[0].repo
    window_ms = & $med ($g.window_ms)
    ready_ms = & $med (@($g.ready_ms | Where-Object { $_ }))
    procs = & $med ($g.procs); ws_mb = & $med ($g.ws_mb); priv_mb = & $med ($g.priv_mb)
  }
} | Format-Table -AutoSize | Out-String -Width 200
