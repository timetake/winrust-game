# v1.0 on the CI VM: the whole environment with one command (rs-env install: rs-tune recommended, then WinRust's shell,
# Task Manager and Settings) and back with one command (rs-env restore). Checks that the dry run changes nothing, that
# everything is in place after install, and that after restore every service, task, policy and shell value is as before.
# CI VM numbers show the direction only; they are not performance results.
$ErrorActionPreference = 'Stop'
$rsenv = (Resolve-Path target\release\rs-env.exe).Path
# alpha.255 (ROADMAP 7): rs-env changes prints exactly docs/what-changes.md (every change by kind, with its undo)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ch = (& $rsenv changes | Out-String).Replace("`r", '').TrimEnd()
if ($LASTEXITCODE -or $ch -ne (Get-Content -Raw -Encoding utf8 docs\what-changes.md).Replace("`r", '').TrimEnd()) { $ch | Select-Object -First 5; throw 'rs-env changes differs from docs/what-changes.md' }
$bench = (Resolve-Path target\release\rs-bench.exe).Path
$wr = (Resolve-Path winrust\target\release\plugin-launcher.exe).Path
$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
$ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
$record = "$env:ProgramFiles\WinRust Game\journal\game-env.txt"

function Env([string[]]$a, $log) {
  # not '&': the installer starts programs that never exit (topbar, rs-shell) and they hold an inherited pipe open
  $p = Start-Process $rsenv -ArgumentList ($a + @('--winrust', $wr)) -PassThru -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError "$log.err"
  if (-not $p.WaitForExit(900000)) { throw "rs-env $a still running after 15 min" }
  Get-Content $log, "$log.err" | Write-Host
  $p.ExitCode
}
function Bench($label, $out) {
  & $bench idle 20 --env ci --label $label --out $out
  if ($LASTEXITCODE) { throw "rs-bench idle exited with $LASTEXITCODE" }
  Get-Content $out -Raw | ConvertFrom-Json
}
function Count($name) { @(Get-Process $name -ErrorAction SilentlyContinue).Count }
# the shell Explorer is the one started with no arguments; folder windows and the COM host are other explorer.exe processes
function ShellExplorers { @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe'" | Where-Object { $_.CommandLine -match 'explorer\.exe"?\s*(/nouaccheck)?\s*$' }).Count }
# plugin-launcher list with no --lang (that would change WinRust's language); the word for installed in each language
$installed = 'installed', 'установлен', 'インストール済み', 'instalado', '已安装'
$ours = 'rust-search', 'rtaskmgr-win32', 'topbar', 'rust-explorer', 'rust-settings'
# names are padded to 16 columns and a longer one (rust-explorer-app) runs into its state, so match our names only
function Plugins {
  $lines = & $wr list | ForEach-Object { $_.Trim() }
  ($ours | Where-Object { $n = $_; $lines | Where-Object { $_.StartsWith($n) -and $installed -contains $_.Substring($n.Length).Trim() } }) -join ','
}
function State {
  [ordered]@{
    services = (Get-CimInstance Win32_Service | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.StartMode)" }) -join ';'
    tasks = (Get-ScheduledTask | Sort-Object TaskPath, TaskName | ForEach-Object { "$($_.TaskPath)$($_.TaskName)=$($_.State -ne 'Disabled')" }) -join ';'
    policies = ('Microsoft\Edge|StartupBoostEnabled', 'Microsoft\Edge|BackgroundModeEnabled', 'Microsoft\Dsh|AllowNewsAndInterests', 'Microsoft\Windows\GameDVR|AllowGameDVR' | ForEach-Object {
        $k, $n = $_ -split '\|'
        "$k\$n=$((Get-ItemProperty "HKLM:\SOFTWARE\Policies\$k" -Name $n -ErrorAction SilentlyContinue).$n)"
      }) -join ';'
    shell = (Get-ItemProperty $winlogon).Shell
    autorestart = (Get-ItemProperty $winlogon).AutoRestartShell
    taskmgr = (Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger
    settings = Test-Path "$env:ProgramFiles\rust-settings\rust-settings.exe"
    plugins = Plugins
    replace = (Get-ItemProperty HKCU:\Software\rs-shell -Name ReplaceExplorer -ErrorAction SilentlyContinue).ReplaceExplorer
  }
}
# not "Diff": that is a built-in alias of Compare-Object, and an alias wins over a function of the same name
function StateDiff($a, $b) {
  foreach ($k in $a.Keys) {
    $x = $a[$k] -split ';'; $y = $b[$k] -split ';'
    Compare-Object $x $y | ForEach-Object { "$k $($_.InputObject) ($($_.SideIndicator))" }
  }
}
function Wait($what, [scriptblock]$ok, $secs) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  while (-not (& $ok)) {
    if ($t.Elapsed.TotalSeconds -gt $secs) { throw "$what not after $secs s" }
    Start-Sleep -Milliseconds 500
  }
  Write-Host "$what after $([int]$t.Elapsed.TotalSeconds) s"
}

if (Test-Path $record) { throw 'rs-env record exists before the test' }
if (Plugins) { throw "plugins installed before the test: $(Plugins)" }
$s0 = State
$b0 = Bench 'stock' env-before.json

# alpha.158: a bad --session value stops install before anything changes
$code = Env @('install', 'recommended', '--session', '--display', 'nope') env-bad-session.txt
if ($code -ne 1 -or -not (Select-String -Quiet -- '--session: ' env-bad-session.txt, env-bad-session.txt.err) -or (Test-Path $record)) { throw "install with a bad --session exited with $code or changed something" }
$code = Env @('install', 'recommended') env-dry.txt
if ($code -ne 2) { throw "install without --yes exited with $code (expected 2)" }
$d = StateDiff $s0 (State)
if ($d -or (Test-Path $record)) { $d; throw 'install without --yes changed something' }

$t = [Diagnostics.Stopwatch]::StartNew()
Remove-Item "$env:LOCALAPPDATA\WinRust\idle-before-install.json" -ErrorAction SilentlyContinue
$code = Env @('install', 'recommended', '--baseline-secs', '3', '--yes') env-install.txt
$installSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "rs-env install exited with $code" }
# alpha.191: the system at rest was measured before anything changed
$bj = Get-Content "$env:LOCALAPPDATA\WinRust\idle-before-install.json" -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json
if (-not $bj -or $bj.processes -lt 10) { throw 'rs-env install: no idle-before-install.json (alpha.191)' }
Add-Content $env:GITHUB_STEP_SUMMARY "rs-env install measured the VM at rest before changing anything (alpha.191): $($bj.processes) processes, $($bj.threads) threads, $($bj.commit_mb) MB committed"
Wait 'topbar up' { (Count topbar) -ge 1 } 60
# rs-shell ends the shell Explorer once its autostart is done (the shell step above saw it after 18 s, in a fresh
# session). Here Explorer was restarted by that step's rollback, so this is recorded, not required: the real switch
# happens at sign-in, which the VM cannot do.
$t = [Diagnostics.Stopwatch]::StartNew()
while ((ShellExplorers) -gt 0 -and $t.Elapsed.TotalSeconds -lt 150) { Start-Sleep 1 }
$mode = if ((ShellExplorers) -eq 0) { "shell Explorer ended after $([int]$t.Elapsed.TotalSeconds) s ($(Count explorer) other explorer.exe left)" } else { 'shell Explorer still running after 150 s (same session, no sign-in)' }
Write-Host $mode
Write-Host "ReplaceExplorer = $((Get-ItemProperty HKCU:\Software\rs-shell -Name ReplaceExplorer -ErrorAction SilentlyContinue).ReplaceExplorer)"
Get-Content "$env:LOCALAPPDATA\rs-shell\log.txt" -Tail 15 -ErrorAction SilentlyContinue
$s1 = State
$changed = @(StateDiff $s0 $s1)
Write-Host "changed by install: $($changed.Count) line(s)"
$changed | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
if ($s1.plugins -ne 'rtaskmgr-win32,topbar,rust-explorer,rust-settings') { throw "plugins after install: $($s1.plugins)" }
if ($s1.taskmgr -notmatch 'rtaskmgr') { throw "taskmgr.exe Debugger after install: $($s1.taskmgr)" }
if (-not $s1.settings) { throw 'rust-settings.exe missing after install' }
if (($s1.policies -split ';' | Where-Object { $_ -notmatch '=0$' })) { throw "policies after install: $($s1.policies)" }
# alpha.199: rs-session history puts the at-rest measurement before install next to one taken now (the numbers are the CI
# VM's, shown for the wiring only)
$ia = "$env:LOCALAPPDATA\WinRust\idle-auto.json"
& $bench idle 3 --env ci --label 'CI after rs-env install' --out $ia | Out-Null
$hist = & (Resolve-Path target\release\rs-session.exe).Path history
$since = @($hist | Where-Object { $_ -match '^since rs-env install|^  (processes|threads|services no longer running|services running now|WinRust''s own)' })
$since | ForEach-Object { Write-Host $_ }
if (-not ($since -match "^  WinRust's own background tools now: \d+ process")) { throw 'idle JSON: no winrust_tools (alpha.200)' }
if (-not ($since -match '^  processes: \d+ -> \d+ \([+-]\d+%; target 60% or less: (met|not met)\)$')) { throw 'since-install processes line without its target (alpha.251)' }
if (-not ($hist -match '^to look at: ')) { throw 'rs-session history: no to-look-at line (alpha.203)' }
if (-not ($hist -match '^anti-cheat prerequisites now: ')) { throw 'rs-session history: no anti-cheat line (alpha.201)' }
$hist | Where-Object { $_ -match '^anti-cheat prerequisites now' } | ForEach-Object { Add-Content $env:GITHUB_STEP_SUMMARY "rs-session history (CI VM): $_" }
if (-not ($hist -match '^  scheduled tasks enabled: \d+ -> \d+')) { $hist; throw 'rs-session history: no scheduled tasks line since install (alpha.219)' }
$hist | Where-Object { $_ -match '^  scheduled tasks enabled' } | ForEach-Object { Add-Content $env:GITHUB_STEP_SUMMARY "rs-session history since install (CI VM): $($_.Trim())" }
if ($since.Count -lt 5) { throw 'rs-session history: no since-install lines (alpha.191/195)' }
Add-Content $env:GITHUB_STEP_SUMMARY ("rs-session history since install (CI VM, wiring only): " + (($since | Select-Object -Skip 1 | ForEach-Object { $_.Trim() }) -join '; '))
Remove-Item $ia -ErrorAction SilentlyContinue
$rec = Get-Content $record
Write-Host "record: $($rec -join ' | ')"
# alpha.156: the measuring task (rs-session auto at sign-in, highest rights) is registered, recorded and already running
if (-not ($rec -contains 'measure') -or -not (Get-ScheduledTask -TaskPath '\WinRust Game\' -TaskName 'session auto' -ErrorAction SilentlyContinue)) { throw 'install: no measuring task' }
Wait 'rs-session auto running' { (Count rs-session) -ge 1 } 30
$b1 = Bench 'whole environment' env-installed.json

$code = Env @('install', 'recommended', '--yes') env-again.txt
if ($code -ne 1) { throw "second install exited with $code (expected 1: already installed)" }
# v2.0 firstlogon: deletes the one-time task before it installs anything, so the task never runs twice
schtasks.exe /create /tn '\WinRust Game\First logon' /sc once /st 23:59 /tr 'cmd.exe /c exit' /ru SYSTEM /f | Out-Null
if ($LASTEXITCODE) { throw 'could not register a stand-in first-logon task' }
$code = Env @('firstlogon', 'recommended') env-firstlogon.txt
if ($code -ne 1) { throw "firstlogon on an installed system exited with $code (expected 1: already installed)" }
if (-not (Select-String -Quiet 'First logon deleted' env-firstlogon.txt)) { throw 'firstlogon did not delete its task' }
if (Get-ScheduledTask -TaskPath '\WinRust Game\' -TaskName 'First logon' -ErrorAction SilentlyContinue) { throw 'first-logon task still there' }
Write-Host 'firstlogon: task deleted first, then install (refused here, already installed): ok'

$t = [Diagnostics.Stopwatch]::StartNew()
$code = Env @('restore', '--yes') env-restore.txt
$restoreSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "rs-env restore exited with $code" }
if (Get-ScheduledTask -TaskPath '\WinRust Game\' -TaskName 'session auto' -ErrorAction SilentlyContinue) { throw 'restore left the measuring task' }
Wait 'rs-session auto ended' { (Count rs-session) -eq 0 } 30
try { Wait 'Explorer back, WinRust shell gone' { (Count explorer) -ge 1 -and (Count topbar) -eq 0 -and (Count rs-shell) -eq 0 } 90 }
catch {
  Get-CimInstance Win32_Process -Filter "Name='explorer.exe'" | ForEach-Object { Write-Host "explorer: $($_.CommandLine)" }
  throw "after restore: explorer $(Count explorer), topbar $(Count topbar), rs-shell $(Count rs-shell)"
}
# WinRust starts the shell Explorer again on uninstall; whether it is the shell (no arguments) or only the COM host is
# recorded. The Winlogon shell value is checked below, so the next sign-in starts Explorer either way.
Start-Sleep 15
$shellBack = ShellExplorers
Get-CimInstance Win32_Process -Filter "Name='explorer.exe'" | ForEach-Object { Write-Host "explorer after restore: $($_.CommandLine)" }
if (Test-Path $record) { throw 'rs-env record left after restore' }
$bad = StateDiff $s0 (State)
if ($bad) { $bad; throw "restore left $(@($bad).Count) difference(s)" }
$b2 = Bench 'after restore' env-restored.json
& $bench diff env-before.json env-installed.json
# alpha.247: which shell processes ran before and with WinRust's shell (names, working set), so a count that goes up is
# explained (CI VM only; the shell plugins replace Explorer's taskbar, Start and Explorer windows)
foreach ($f in 'env-before.json', 'env-installed.json') {
  $j = Get-Content $f -Raw | ConvertFrom-Json
  Write-Host "shell processes in ${f}: $(($j.shell | ForEach-Object { "$($_.name) $($_.ws_mb) MB" }) -join ', ')"
}

$svc = @($changed | Where-Object { $_.StartsWith('services ') -and $_.EndsWith('(=>)') }).Count
$tsk = @($changed | Where-Object { $_.StartsWith('tasks ') -and $_.EndsWith('(=>)') }).Count
function Row($n, $j) { "| $n | $($j.processes) | $($j.threads) | $($j.ram_used_mb) MB | $($j.commit_mb) MB | $($j.shell_ws_mb) MB | $($j.cpu_busy_pct)% |" }
@"

### rs-env on the CI VM (Windows Server, no GPU): one command each way, not a performance result

$mode. install recommended --yes: $installSecs s ($svc services, $tsk tasks, 4 policies, 4 plugins). restore --yes: $restoreSecs s; shell Explorer processes 15 s later: $shellBack (0 = it comes back at the next sign-in); every
service ($(($s0.services -split ';').Count)), task ($(($s0.tasks -split ';').Count)), policy, Winlogon shell value, the taskmgr.exe redirect and the plugin list as before.

| state | processes | threads | RAM used | commit | shell working set | CPU busy |
|---|---|---|---|---|---|---|
$(Row 'stock' $b0)
$(Row 'whole environment (no sign-out on CI)' $b1)
$(Row 'after restore' $b2)

The "whole environment" row still has an explorer.exe, Start and search running beside WinRust's shell (CI cannot sign
out and in again; the Winlogon shell value takes effect at the next sign-in). Start and search also come back after a
sign-in (docs/shell-swap.md), so the shell saves memory more than processes; the count after a restart needs the PC.
"@ | Tee-Object -Append $env:GITHUB_STEP_SUMMARY
