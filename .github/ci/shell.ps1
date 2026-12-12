# Shell swap on the CI VM: stock shell -> WinRust shell (topbar + rust-explorer, which ends Explorer; rust-search, which
# turns off Windows Search and blocks SearchHost.exe) -> rollback.
# Measures each state with rs-bench and checks that rollback puts back everything WinRust's install changed.
# CI VM numbers show the tools work and the direction of the change; they are not performance results.
$ErrorActionPreference = 'Stop'
$bench = (Resolve-Path target\release\rs-bench.exe).Path
$wr = (Resolve-Path winrust\target\release\plugin-launcher.exe).Path
$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'

function Bench($label, $out) {
  & $bench idle 20 --env ci --label $label --out $out
  if ($LASTEXITCODE) { throw "rs-bench idle exited with $LASTEXITCODE" }
  Get-Content $out -Raw | ConvertFrom-Json
}
function WinRust([string[]]$a) {
  # not -Wait: that also waits for the processes the installer starts (topbar, rs-shell), which never exit
  $p = Start-Process $wr -ArgumentList $a -PassThru
  if (-not $p.WaitForExit(300000)) { throw "plugin-launcher $a still running after 5 min" }
  Get-Content "$env:ProgramData\plugin-launcher\install.log" -Tail 25 -ErrorAction SilentlyContinue
  if ($p.ExitCode) { throw "plugin-launcher $a exited with $($p.ExitCode)" }
}
function Count($name) { @(Get-Process $name -ErrorAction SilentlyContinue).Count }
function State {
  [pscustomobject]@{
    services = (Get-CimInstance Win32_Service | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.StartMode)" }) -join ';'
    autorestart = (Get-ItemProperty $winlogon).AutoRestartShell
    shell = (Get-ItemProperty $winlogon).Shell
    usershell = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon' -ErrorAction SilentlyContinue).Shell
    task = [bool](Get-ScheduledTask -TaskName rs-overlay -ErrorAction SilentlyContinue)
    searchhost = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe' -ErrorAction SilentlyContinue).Debugger
    folders = (Get-ItemProperty 'HKCU:\Software\Classes\Directory\shell\open\command' -ErrorAction SilentlyContinue).'(default)'
  }
}
function Wait($what, [scriptblock]$ok, $secs) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  while (-not (& $ok)) {
    if ($t.Elapsed.TotalSeconds -gt $secs) { return $null }
    Start-Sleep -Milliseconds 500
  }
  Write-Host "$what after $([int]$t.Elapsed.TotalSeconds) s"
  $t.Elapsed.TotalSeconds
}

if ((Count explorer) -lt 1) { throw 'no explorer.exe before the swap' }
$s0 = State
$b0 = Bench 'stock shell' shell-before.json

WinRust @('install', 'rust-search', 'topbar', 'rust-explorer', '--yes')
if ((Count topbar) -lt 1) { throw 'topbar.exe is not running after install' }
$ended = Wait 'Explorer ended' { (Count explorer) -eq 0 } 90
$mode = if ($null -ne $ended) { 'Explorer ended (full replacement)' } else { "Explorer still running ($(Count explorer) explorer.exe): overlay only" }
Write-Host $mode
$b1 = Bench "winrust shell: $mode" shell-winrust.json

WinRust @('rollback', '--yes')
$back = Wait 'Explorer back' { (Count explorer) -ge 1 -and (Count topbar) -eq 0 -and (Count rs-shell) -eq 0 } 90
if ($null -eq $back) { throw "after rollback: explorer $(Count explorer), topbar $(Count topbar), rs-shell $(Count rs-shell)" }
$s2 = State
$b2 = Bench 'after rollback' shell-restored.json

$bad = @()
foreach ($k in 'autorestart', 'shell', 'usershell', 'task', 'searchhost', 'folders') {
  if ("$($s0.$k)" -ne "$($s2.$k)") { $bad += "$k`: '$($s0.$k)' -> '$($s2.$k)'" }
}
$a = $s0.services -split ';'; $b = $s2.services -split ';'
$bad += Compare-Object $a $b | ForEach-Object { "service $($_.InputObject) ($($_.SideIndicator))" }
if ($bad) { $bad; throw "rollback left $($bad.Count) difference(s)" }
Write-Host "rollback: services ($($a.Count)), Winlogon, rs-overlay task, SearchHost block and folder handler all as before"

& $bench diff shell-before.json shell-winrust.json
function Row($n, $j) { "| $n | $($j.shell_procs) | $($j.shell_ws_mb) MB | $($j.processes) | $($j.threads) | $($j.ram_used_mb) MB | $($j.commit_mb) MB | $($j.cpu_busy_pct)% |" }
@"

### Shell swap on the CI VM (Windows Server, no GPU): the tools work, not a performance result
$mode. Rollback put back every service start mode, Winlogon, the rs-overlay task, the SearchHost block and the folder handler.
| state | shell processes | shell working set | processes | threads | RAM used | commit | CPU busy |
|---|---|---|---|---|---|---|---|
$(Row 'stock shell' $b0)
$(Row 'WinRust shell' $b1)
$(Row 'after rollback' $b2)

Stock: $(($b0.shell | ForEach-Object { "$($_.name) $($_.ws_mb) MB" }) -join ', ').
WinRust: $(($b1.shell | ForEach-Object { "$($_.name) $($_.ws_mb) MB" }) -join ', ').
"@ | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
