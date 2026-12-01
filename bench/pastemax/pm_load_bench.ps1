# PasteMax: time from reload to a fully listed repository, and memory once loaded.
# WARNING: force-closes every running PasteMax process between runs.
# PasteMax runs with an isolated --user-data-dir and a random local debug port.
# Usage: pm_load_bench.ps1 -Work <dir holding pastemax\release-builds> -Repos <path>, <path>...
param([string]$Work, [string[]]$Repos)
$ErrorActionPreference = 'Stop'
$pm = "$Work\pastemax\release-builds\win-unpacked\PasteMax.exe"; $prof = "$Work\pm-profile"; $cdp = "$PSScriptRoot\cdp_eval.cjs"
$port = Get-Random -Minimum 20000 -Maximum 60000
$repos = [ordered]@{}
foreach ($r in $Repos) { $repos[(Split-Path -Leaf $r)] = $r.Replace('\', '/') }
# Visible file count in the stats line, digits only (the UI groups thousands with spaces).
$probe = "(() => { const m = document.body.innerText.match(/([\d\s\u202f\u00a0,.]+) Files \|/i); const folder = localStorage.getItem('pastemax-selected-folder'); return folder + '|' + (m ? m[1].replace(/\D/g,'') : ''); })()"
$rows = @()
foreach ($name in $repos.Keys) {
  $repo = $repos[$name]
  for ($i = 1; $i -le 3; $i++) {
    Get-Process PasteMax -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
    $p = Start-Process $pm -ArgumentList "--remote-debugging-port=$port", "--user-data-dir=`"$prof`"" -PassThru
    Start-Sleep 3
    node $cdp $port "localStorage.clear(); localStorage.setItem('pastemax-selected-folder', $(ConvertTo-Json $repo -Compress)); setTimeout(() => location.reload(), 50); 'ok'" | Out-Null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $last = ''; $stableSince = $null; $ready = $null
    while ($sw.ElapsedMilliseconds -lt 180000) {
      Start-Sleep -Milliseconds 100
      $r = (node $cdp $port $probe 2>$null) -replace '"', ''
      if ($r -notmatch [regex]::Escape($repo) + '\|([1-9]\d*)$') { $last = ''; continue }
      if ($r -ne $last) { $last = $r; $stableSince = $sw.ElapsedMilliseconds; continue }
      # Count unchanged for 1.5 s: listing is complete.
      if ($sw.ElapsedMilliseconds - $stableSince -ge 1500) { $ready = $stableSince; break }
    }
    Start-Sleep 3
    $ps = Get-Process PasteMax
    $rows += [pscustomobject]@{ repo = $name; run = $i; files = ($last -split '\|')[-1]; ready_ms = $ready
      ws_mb = [math]::Round(($ps | Measure-Object WorkingSet64 -Sum).Sum / 1MB); priv_mb = [math]::Round(($ps | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB); procs = @($ps).Count }
    Write-Host ("{0} run {1}: files={2} ready={3} ms ws={4} MB" -f $name, $i, $rows[-1].files, $ready, $rows[-1].ws_mb)
  }
}
Get-Process PasteMax -ErrorAction SilentlyContinue | Stop-Process -Force
$rows | ConvertTo-Json | Set-Content -Encoding utf8 "$Work\pm_load.json"
