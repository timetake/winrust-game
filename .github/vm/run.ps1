# P0 (2026-12-25): what the test VM does after Windows 11 has installed itself, one phase per sign-in:
#   1  measure at rest (stock), rs-env install --yes, restart
#   2  measure with the whole environment after a real sign-in (what CI on the runner cannot do), rs-env restore --yes, restart
#   3  measure after restore, compare with phase 1, shut down
# Everything goes to the RESULTS disk (a FAT volume the Linux host reads after the VM is off). Runs as the VM's own admin.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$kit = Join-Path $here 'kit'
$res = (Get-Volume | Where-Object FileSystemLabel -eq 'RESULTS' | Select-Object -First 1).DriveLetter
if (-not $res) { shutdown /s /t 0; exit 1 }
$out = "${res}:\"
$phaseFile = 'C:\winrust-vm-phase.txt'
$phase = if (Test-Path $phaseFile) { [int](Get-Content $phaseFile) } else { 1 }
function Log($m) { Add-Content "$out\log.txt" "$(Get-Date -Format o) phase $phase $m" }
function Bench($name) { & "$kit\rs-bench.exe" idle 60 --env vm --label $name --out "$out\idle-$name.json" *> "$out\bench-$name.txt"; Log "bench $name exit $LASTEXITCODE" }
function Shell { (Get-Process explorer, SearchHost, StartMenuExperienceHost, ShellHost, topbar, rust-explorer, rs-shell, reshell -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $([math]::Round($_.WorkingSet64/1MB,1)) MB" }) -join ', ' }
# the next sign-in runs this script again (FirstLogonCommands runs only once)
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' -Name WinRustVM -Value "powershell -NoProfile -ExecutionPolicy Bypass -File `"$($MyInvocation.MyCommand.Path)`""
Start-Sleep 120  # let the first sign-in settle (Store app installs, indexing) before measuring
switch ($phase) {
  1 {
    Log "Windows $([Environment]::OSVersion.Version), $(Get-CimInstance Win32_OperatingSystem | ForEach-Object Caption)"
    & "$kit\rs-tune.exe" check *> "$out\anti-cheat-1.txt"
    Bench 'stock'
    Log "shell before: $(Shell)"
    & "$kit\rs-env.exe" install --yes *> "$out\install.txt"; Log "install exit $LASTEXITCODE"
    Set-Content $phaseFile 2
    Restart-Computer -Force
  }
  2 {
    Bench 'installed'
    Log "shell after a real sign-in: $(Shell)"
    & "$kit\rs-session.exe" history *> "$out\history.txt"
    & "$kit\rs-tune.exe" check *> "$out\anti-cheat-2.txt"
    & "$kit\rs-env.exe" restore --yes *> "$out\restore.txt"; Log "restore exit $LASTEXITCODE"
    Set-Content $phaseFile 3
    Restart-Computer -Force
  }
  default {
    Bench 'restored'
    Log "shell after restore: $(Shell)"
    & "$kit\rs-bench.exe" diff "$out\idle-stock.json" "$out\idle-installed.json" *> "$out\diff-installed.txt"
    & "$kit\rs-bench.exe" diff "$out\idle-stock.json" "$out\idle-restored.json" *> "$out\diff-restored.txt"
    Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' -Name WinRustVM -ErrorAction SilentlyContinue
    Log 'done'
    Stop-Computer -Force
  }
}
