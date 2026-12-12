# Component replacement 2 on the CI VM: the stock Task Manager and Settings against WinRust's rtaskmgr-win32 and
# rust-settings. Each is opened, left 8 s, then measured for 5 s (all processes of its name): working set, private memory,
# threads, handles, CPU while open, and how long until its window shows. Then each WinRust plugin is uninstalled and
# the system is checked to be as before. CI VM numbers show direction only; they are not performance results.
$ErrorActionPreference = 'Stop'
$wr = (Resolve-Path winrust\target\release\plugin-launcher.exe).Path
$ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
$cpus = [Environment]::ProcessorCount

function WinRust([string[]]$a) {
  $p = Start-Process $wr -ArgumentList $a -PassThru
  if (-not $p.WaitForExit(300000)) { throw "plugin-launcher $a still running after 5 min" }
  Get-Content "$env:ProgramData\plugin-launcher\install.log" -Tail 8 -ErrorAction SilentlyContinue
  if ($p.ExitCode) { throw "plugin-launcher $a exited with $($p.ExitCode)" }
}

function Procs($name) { @(Get-Process $name -ErrorAction SilentlyContinue) }

# start: scriptblock that opens the component; name: its process name
function Measure($label, $name, [scriptblock]$start) {
  Procs $name | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep 1
  $t = [Diagnostics.Stopwatch]::StartNew()
  & $start
  $window = $null
  while ($t.Elapsed.TotalSeconds -lt 20) {
    if (Procs $name | Where-Object { $_.MainWindowHandle -ne 0 }) { $window = [math]::Round($t.Elapsed.TotalMilliseconds); break }
    Start-Sleep -Milliseconds 50
  }
  if (-not (Procs $name)) { throw "$label`: no $name process after start" }
  Start-Sleep 8
  $c0 = (Procs $name | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
  Start-Sleep 5
  $ps = Procs $name
  $c1 = ($ps | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
  $r = [pscustomobject]@{
    component = $label
    process = $name
    count = $ps.Count
    window_ms = $window
    ws_mb = [math]::Round(($ps | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 1)
    private_mb = [math]::Round(($ps | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
    threads = ($ps | ForEach-Object { $_.Threads.Count } | Measure-Object -Sum).Sum
    handles = ($ps | Measure-Object HandleCount -Sum).Sum
    cpu_pct = [math]::Round(($c1 - $c0) / (5000 * $cpus) * 100, 2)
  }
  $ps | Stop-Process -Force -ErrorAction SilentlyContinue
  $r | Format-List | Out-String | Write-Host
  $r
}

$results = @()

# Task Manager
if ((Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger) { throw 'taskmgr.exe already has a Debugger before the test' }
$results += Measure 'Task Manager (stock)' 'Taskmgr' { Start-Process taskmgr.exe }
WinRust @('install', 'rtaskmgr-win32', '--yes')
$dbg = (Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger
if ($dbg -notmatch 'rtaskmgr') { throw "taskmgr.exe Debugger after install: $dbg" }
# launching taskmgr.exe is what Ctrl+Shift+Esc does; Windows runs the replacement instead
$results += Measure 'Task Manager (rtaskmgr-win32)' 'rtaskmgr-win32' { Start-Process taskmgr.exe }
WinRust @('uninstall', 'rtaskmgr-win32', '--yes')
if ((Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger) { throw 'taskmgr.exe Debugger left after uninstall' }
if (Get-ScheduledTask -TaskName rtaskmgr -ErrorAction SilentlyContinue) { throw 'rtaskmgr task left after uninstall' }
if (Test-Path "$env:ProgramFiles\rtaskmgr\rtaskmgr-win32.exe") { throw 'rtaskmgr-win32.exe left after uninstall' }

# Settings
$results += Measure 'Settings (stock)' 'SystemSettings' { Start-Process 'ms-settings:' }
WinRust @('install', 'rust-settings', '--yes')
$st = "$env:ProgramFiles\rust-settings\rust-settings.exe"
if (-not (Test-Path $st)) { throw 'rust-settings.exe missing after install' }
$results += Measure 'Settings (rust-settings)' 'rust-settings' { Start-Process $st }
WinRust @('uninstall', 'rust-settings', '--yes')
if (Test-Path $st) { throw 'rust-settings.exe left after uninstall' }

$results | ConvertTo-Json | Set-Content components-ci.json
$md = "`n### Component replacement on the CI VM (direction only, not performance results)`n`n"
$md += "| component | processes | window shown | working set | private | threads | handles | CPU while open ($cpus vCPU) |`n|---|---|---|---|---|---|---|---|`n"
foreach ($r in $results) {
  $w = if ($null -ne $r.window_ms) { "$($r.window_ms) ms" } else { 'no Win32 window' }
  $md += "| $($r.component) | $($r.count) | $w | $($r.ws_mb) MB | $($r.private_mb) MB | $($r.threads) | $($r.handles) | $($r.cpu_pct) % |`n"
}
$md += "`nAfter uninstall: no taskmgr.exe Debugger, no rtaskmgr task, no exes left.`n"
$md | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
