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
$names0 = Get-Process | ForEach-Object Name
$b0 = Bench 'stock shell' shell-before.json

WinRust @('install', 'rust-search', 'topbar', 'rust-explorer', '--yes')
if ((Count topbar) -lt 1) { throw 'topbar.exe is not running after install' }
$ended = Wait 'Explorer ended' { (Count explorer) -eq 0 } 90
$mode = if ($null -ne $ended) { 'Explorer ended (full replacement)' } else { "Explorer still running ($(Count explorer) explorer.exe): overlay only" }
Write-Host $mode
Start-Sleep 40 # let rs.exe finish its first index and the installer's helpers exit
$names1 = Get-Process | ForEach-Object Name
$b1 = Bench "winrust shell: $mode" shell-winrust.json

# StartMenuExperienceHost and SearchHost were started at this sign-in and keep running after Explorer ends.
# At the next sign-in Explorer does not start them (and SearchHost is blocked), which the VM cannot show; ending them
# here and checking they stay gone is the closest it gets. Labelled as such.
Stop-Process -Name StartMenuExperienceHost, SearchHost -Force -ErrorAction SilentlyContinue
Start-Sleep 20
$back2 = @(Get-Process StartMenuExperienceHost, SearchHost -ErrorAction SilentlyContinue | ForEach-Object Name)
# who started them again (for the next step: keep them from coming back)
Get-CimInstance Win32_Process -Filter "Name='SearchHost.exe' OR Name='StartMenuExperienceHost.exe'" | ForEach-Object {
  $parent = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)" -ErrorAction SilentlyContinue
  Write-Host "respawned $($_.Name) pid $($_.ProcessId) by $($parent.Name) ($($parent.CommandLine)): $($_.CommandLine)"
}
$b1b = Bench 'winrust shell, leftover stock shell processes ended' shell-winrust-clean.json

# Experiment for v0.9.1: rs-shell starts ShellAppRuntime (immersive shell services, so Store apps work without Explorer).
# Does it bring StartMenuExperienceHost and SearchHost back? End it too and watch for 30 s.
$rt0 = Count ShellAppRuntime
Stop-Process -Name ShellAppRuntime -Force -ErrorAction SilentlyContinue
Start-Sleep 2
Stop-Process -Name StartMenuExperienceHost, SearchHost -Force -ErrorAction SilentlyContinue
Start-Sleep 30
$back3 = @(Get-Process StartMenuExperienceHost, SearchHost, ShellAppRuntime -ErrorAction SilentlyContinue | ForEach-Object Name)
$exp = "ShellAppRuntime was running: $rt0; after ending it and the two hosts, 30 s later: " + $(if ($back3) { $back3 -join ', ' } else { 'none came back' })
Write-Host $exp
Get-CimInstance Win32_Process -Filter "Name='SearchHost.exe' OR Name='StartMenuExperienceHost.exe' OR Name='ShellAppRuntime.exe'" | ForEach-Object {
  $parent = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)" -ErrorAction SilentlyContinue
  Write-Host "  $($_.Name) by $($parent.Name) ($($parent.CommandLine))"
}
$b1c = Bench 'winrust shell, ShellAppRuntime and the two hosts ended' shell-winrust-noruntime.json

# rs-session --lean-shell: the same, but only while a (fake) game runs, and ShellAppRuntime back afterwards.
$rs = (Resolve-Path target\release\rs-session.exe).Path
if ((Count ShellAppRuntime) -eq 0) { Start-Process "$env:SystemRoot\System32\ShellAppRuntime.exe"; Start-Sleep 10 }
Copy-Item "$env:SystemRoot\System32\PING.EXE" "$env:RUNNER_TEMP\game.exe"
$sess = Start-Process $rs -ArgumentList 'run', 'game.exe', '--lean-shell' -PassThru -NoNewWindow -RedirectStandardOutput lean.txt
Start-Sleep 3
$g = Start-Process "$env:RUNNER_TEMP\game.exe" -ArgumentList '-n', '45', '127.0.0.1' -PassThru -WindowStyle Hidden
Start-Sleep 8
$inGame = @(Get-Process StartMenuExperienceHost, SearchHost, ShellAppRuntime -ErrorAction SilentlyContinue | ForEach-Object Name)
$b1d = Bench 'winrust shell, rs-session --lean-shell during a game' shell-session.json
$g.WaitForExit()
if (-not $sess.WaitForExit(30000)) { Get-Content lean.txt; throw 'rs-session did not end after the game' }
Get-Content lean.txt
if ($sess.ExitCode) { throw "rs-session exited with $($sess.ExitCode)" }
if ($inGame) { throw "during the game still running: $($inGame -join ', ')" }
$rtBack = Wait 'ShellAppRuntime back after the game' { (Count ShellAppRuntime) -ge 1 } 20
if ($null -eq $rtBack) { throw 'ShellAppRuntime did not come back after the game' }
$lean = "rs-session --lean-shell: none of the three ran during the game; ShellAppRuntime back $([math]::Round($rtBack, 1)) s after it."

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

& $bench diff shell-before.json shell-winrust-clean.json
$added = (Compare-Object $names0 $names1 | Where-Object SideIndicator -eq '=>' | ForEach-Object InputObject | Sort-Object) -join ', '
$gone = (Compare-Object $names0 $names1 | Where-Object SideIndicator -eq '<=' | ForEach-Object InputObject | Sort-Object) -join ', '
$restarted = if ($back2) { "came back: $($back2 -join ', ')" } else { 'stayed gone' }
function Row($n, $j) { "| $n | $($j.shell_procs) | $($j.shell_ws_mb) MB | $($j.processes) | $($j.threads) | $($j.ram_used_mb) MB | $($j.commit_mb) MB | $($j.cpu_busy_pct)% |" }
@"

### Shell swap on the CI VM (Windows Server, no GPU): the tools work, not a performance result
$mode. Rollback put back every service start mode, Winlogon, the rs-overlay task, the SearchHost block and the folder handler.
| state | shell processes | shell working set | processes | threads | RAM used | commit | CPU busy |
|---|---|---|---|---|---|---|---|
$(Row 'stock shell' $b0)
$(Row 'WinRust shell' $b1)
$(Row 'WinRust shell, leftovers ended*' $b1b)
$(Row 'WinRust shell, ShellAppRuntime ended too**' $b1c)
$(Row 'WinRust shell, rs-session --lean-shell in game' $b1d)
$(Row 'after rollback' $b2)

Stock: $(($b0.shell | ForEach-Object { "$($_.name) $($_.ws_mb) MB" }) -join ', ').
\* StartMenuExperienceHost and SearchHost ended by hand ($restarted), standing in for the next sign-in.
\*\* $exp
$lean

Processes added with WinRust: $added. Gone: $gone.

WinRust: $(($b1.shell | ForEach-Object { "$($_.name) $($_.ws_mb) MB" }) -join ', ').
"@ | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
