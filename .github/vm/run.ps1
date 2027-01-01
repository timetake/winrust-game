# P0 (2026-12-25): what the test VM does after Windows 11 has installed itself, one phase per sign-in:
#   1  measure at rest (stock), rs-env install --yes, restart
#   2  measure with the whole environment after a real sign-in (what CI on the runner cannot do), rs-env restore --yes, restart
#   3  measure after restore, compare with phase 1; then ROADMAP 1: rs-vhd create --minimal (trim + every M3 service group
#      off) from the same install image into a VHDX, sign-in answers put in it, restart into it
#   vhd (in the minimal VHDX's own Windows) measure, list what is running, shut down
# Everything goes to \winrust-vm-results on the EFI system partition, which the Linux host reads after the VM is off:
# Windows 11 turns on device encryption by itself (12-28: C: came out BitLocker-encrypted), and the ESP stays FAT.
# The same ESP is there when the minimal VHDX boots. Runs as the VM's own admin.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$kit = Join-Path $here 'kit'
if (-not (Test-Path 'S:\EFI')) { mountvol S: /s | Out-Null }
$out = 'S:\winrust-vm-results\'
New-Item -ItemType Directory $out -Force | Out-Null
$phaseFile = 'C:\winrust-vm-phase.txt'
# 12-31 (v2.0 redeploy check): a second VM installed from the WIM that rs-vhd capture made in the first one starts at
# the minimal image's own phases
$phase = if (Test-Path $phaseFile) { "$(Get-Content $phaseFile)".Trim() } elseif (Test-Path "$here\redeploy.txt") { 'vhd' } else { '1' }
function Log($m) { Add-Content "$out\log.txt" "$(Get-Date -Format o) phase $phase $m" }
Log "run.ps1 started from $($MyInvocation.MyCommand.Path)"
function SetupState {
  $st = Get-ItemProperty 'HKLM:\SYSTEM\Setup' -ErrorAction SilentlyContinue
  $im = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Setup\State' -ErrorAction SilentlyContinue).ImageState
  "SystemSetupInProgress=$($st.SystemSetupInProgress) OOBEInProgress=$($st.OOBEInProgress) SetupType=$($st.SetupType) ImageState=$im"
}
function Bench($name) { & "$kit\rs-bench.exe" idle 60 --env vm --label $name --out "$out\idle-$name.json" *> "$out\bench-$name.txt"; Log "bench $name exit $LASTEXITCODE" }
function Shell { (Get-Process explorer, SearchHost, StartMenuExperienceHost, ShellHost, topbar, rust-explorer, rs-shell, reshell -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $([math]::Round($_.WorkingSet64/1MB,1)) MB" }) -join ', ' }
# 01-01 (goal: normal desktop use stays): open what a desktop user opens (two Store apps, Settings, a folder, Edge,
# Task Manager) and record which got a window within 20 s, with a picture of the screen
function DesktopUse($tag) {
  $open = [ordered]@{ Calculator = 'calc.exe'; Notepad = 'notepad.exe'; Settings = 'ms-settings:'; Folder = 'C:\Windows'; Edge = 'msedge.exe'; TaskManager = 'taskmgr.exe' }
  $before = @(Get-Process | Where-Object MainWindowHandle -ne 0 | ForEach-Object Id)
  foreach ($k in $open.Keys) { try { Start-Process $open[$k] } catch { Log "desktop use: $k did not start: $($_.Exception.Message)" }; Start-Sleep 3 }
  Start-Sleep 20
  $wins = @(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -notin $before } | ForEach-Object { "$($_.ProcessName): $($_.MainWindowTitle)" })
  $wins | Set-Content "$out\desktop-use$tag.txt"
  try {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    $b = [Windows.Forms.SystemInformation]::VirtualScreen; $bmp = [Drawing.Bitmap]::new($b.Width, $b.Height)
    [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); $bmp.Save("$out\desktop-use$tag.png", [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  } catch { Log "desktop use: no screen picture: $($_.Exception.Message)" }
  Log "desktop use$tag (new windows after 20 s): $($wins -join ' | ')"
  Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -notin $before -and $_.ProcessName -ne 'powershell' } | ForEach-Object { $_.CloseMainWindow() | Out-Null }
  Start-Sleep 5
}
# 12-30: back to the first Windows 11, which removes the minimal image (rs-vhd remove) and is measured again
function GoBack {
  $hostg = "$(Get-Content "$out\host-guid.txt" -ErrorAction SilentlyContinue)".Trim()
  Set-Content $phaseFile 'vhd-done'
  if ($hostg) {
    bcdedit /default $hostg *> "$out\back-bcd.txt"
    Log "back to the first Windows next: bcdedit /default $hostg exit $LASTEXITCODE"
    Restart-Computer -Force
    exit
  }
  Log 'no entry of the first Windows recorded'; Log 'done'; Stop-Computer -Force
  
}
# the next sign-in runs this script again (FirstLogonCommands runs only once)
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' -Name WinRustVM -Value "powershell -NoProfile -ExecutionPolicy Bypass -File `"$($MyInvocation.MyCommand.Path)`""
# 12-30 (v1.2 boot chain): how long after Windows started this sign-in's RunOnce ran (kernel start to a desktop that runs
# programs; firmware time not included), and Windows' own boot timing (Diagnostics-Performance event 100) when it is there
$sinceBoot = [int]((Get-Date) - (Get-CimInstance Win32_OperatingSystem).LastBootUpTime).TotalSeconds
$e = Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 100 } -MaxEvents 1 -ErrorAction SilentlyContinue
$bt = if ($e) { $x = [xml]$e.ToXml(); $d = @{}; $x.Event.EventData.Data | ForEach-Object { $d[$_.Name] = $_.'#text' }; "last event 100 ($($e.TimeCreated)): BootTime $($d.BootTime) ms, MainPathBootTime $($d.MainPathBootTime) ms, BootPostBootTime $($d.BootPostBootTime) ms" } else { 'no event 100 yet' }
# 12-31: with two systems in the boot configuration, Wininit waited about 31 s in this start (between its events 23 and 15),
# 0.1 s with one; the boot menu's timeout (3 s by --menu) did not change it
$wi = Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Wininit' } -MaxEvents 12 -ErrorAction SilentlyContinue
$w23 = $wi | Where-Object Id -eq 23 | Select-Object -First 1; $w15 = $wi | Where-Object Id -eq 15 | Select-Object -First 1
$wait = if ($w23 -and $w15) { [math]::Round(($w15.TimeCreated - $w23.TimeCreated).TotalSeconds, 1) } else { '?' }
Log "boot: this sign-in's script ran $sinceBoot s after Windows started; Wininit wait $wait s; $bt"
Start-Sleep 120  # let the first sign-in settle (Store app installs, indexing) before measuring
# phase 3's second half (also after the capture start): the VM's own answer file into the VHDX, boot entry, restart into it
function AfterCreate {
    $img = Mount-DiskImage -ImagePath 'V:\WinRustGame\game.vhdx' -PassThru
    $part = $img | Get-Disk | Get-Partition | Sort-Object Size -Descending | Select-Object -First 1
    if ("$($part.DriveLetter)" -notmatch '^[A-Z]$') { $part | Add-PartitionAccessPath -AssignDriveLetter; $part = $part | Get-Partition }
    $v = "$($part.DriveLetter):"
    New-Item -ItemType Directory "$v\Windows\Panther" -Force | Out-Null
    if (-not (Test-Path "$here\vhd-unattend.xml")) { Log "vhd-unattend.xml is not next to run.ps1"; Log 'done'; Stop-Computer -Force; exit }
    Copy-Item "$here\vhd-unattend.xml" "$v\Windows\Panther\unattend.xml"
    # also in Sysprep, the other place a first start looks for its answer file
    Copy-Item "$here\vhd-unattend.xml" "$v\Windows\System32\Sysprep\unattend.xml" -ErrorAction SilentlyContinue
    # 12-29: a file copied off a CD keeps its read-only flag, and Windows' setup writes to its answer file at the end of
    # oobeSystem (it takes the passwords out): "RunSMIPass for oobeSystem 0x80070005", then "could not complete the installation"
    foreach ($f in "$v\Windows\Panther\unattend.xml", "$v\Windows\System32\Sysprep\unattend.xml") {
        if (Test-Path $f) { (Get-Item $f).Attributes = 'Normal' }
    }
    Set-Content "$v\winrust-vm-phase.txt" 'vhd'
    # 01-01 (test harness only): the minimal image's first start sometimes ends in "the computer restarted unexpectedly";
    # its logs stop at a volume flush and the VM reset itself 10 minutes later. Keep a stop error on screen instead of
    # restarting (CrashControl AutoReboot = 0 in the VHDX), so the minute pictures show a stop code or a hang
    reg load HKLM\WRVHD "$v\Windows\System32\config\SYSTEM" *> $null
    reg add 'HKLM\WRVHD\ControlSet001\Control\CrashControl' /v AutoReboot /t REG_DWORD /d 0 /f *> $null
    Log "VHDX CrashControl AutoReboot = 0: exit $LASTEXITCODE"
    [gc]::Collect(); reg unload HKLM\WRVHD *> $null
    Log "VHDX mounted as $v; unattend.xml in its Panther: $(Test-Path "$v\Windows\Panther\unattend.xml") ($((Get-Item "$v\Windows\Panther\unattend.xml" -ErrorAction SilentlyContinue).Attributes)); Windows folder: $(Test-Path "$v\Windows\System32")"
    Dismount-DiskImage -ImagePath 'V:\WinRustGame\game.vhdx' | Out-Null
    & "$kit\rs-vhd.exe" next --yes *> "$out\vhd-next.txt"
    # 12-28: rs-vhd next is for one restart only, but a new Windows restarts once more during its own setup
    # (specialize), and that second start came back to this Windows. In the test VM the VHDX entry becomes the default.
    $g = [regex]::Match((Get-Content "$out\vhd-next.txt" -Raw), '\{[0-9a-f-]{36}\}').Value
    # 12-30: this Windows' own entry, to come back to after the minimal image (coexist and restore); this Windows runs
    # phase 'back' when it starts again
    $hostg = [regex]::Match((bcdedit /enum '{default}' /v | Out-String), 'identifier\s+(\{[0-9a-f-]{36}\})').Groups[1].Value
    Set-Content "$out\host-guid.txt" $hostg
    Set-Content $phaseFile 'back'
    if ($g) { bcdedit /default $g *>> "$out\vhd-next.txt" }
    # 12-31 experiment (test VM only, not something rs-vhd does): the text boot menu of the boot manager instead of
    # Windows' graphical one, on both entries, to see whether Wininit's 31 s wait with two systems is that menu
    if ("$(Get-Content "$here\vhd-args.txt" -Raw -ErrorAction SilentlyContinue)" -match 'legacy-menu-test') {
      bcdedit /set '{current}' bootmenupolicy legacy *>> "$out\vhd-next.txt"
      if ($g) { bcdedit /set $g bootmenupolicy legacy *>> "$out\vhd-next.txt" }
      Log "experiment: bootmenupolicy legacy on both entries"
    }
    bcdedit /enum *> "$out\bcd.txt"
    Log "rs-vhd next exit $LASTEXITCODE; default boot entry $g; restarting into the minimal image"
    Restart-Computer -Force
}
switch ($phase) {
  '1' {
    Log "Windows $([Environment]::OSVersion.Version), $(Get-CimInstance Win32_OperatingSystem | ForEach-Object Caption)"
    & "$kit\rs-tune.exe" check *> "$out\anti-cheat-1.txt"
    Bench 'stock'
    Log "shell before: $(Shell)"
    # the phase moves on first: a restart during install (12-28: once) then lands in phase 2, not in a second install
    Set-Content $phaseFile 2
    # 12-29: with rust-search too: WinRust (12-28 upstream) keeps SearchHost from running once its own search replaces Windows Search
    & "$kit\rs-env.exe" install --yes --search *> "$out\install.txt"; Log "install exit $LASTEXITCODE"
    Restart-Computer -Force
  }
  '2' {
    Bench 'installed'
    Log "shell after a real sign-in: $(Shell)"
    # 12-29: SearchHost stayed with rust-search installed; what WinRust's installer and its search block say
    Copy-Item "$env:ProgramData\plugin-launcher\install.log" "$out\plugin-install.log" -ErrorAction SilentlyContinue
    $ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe'
    Log "search: SearchHost IFEO Debugger '$((Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger)', KeepWindowsSearch '$((Get-ItemProperty 'HKLM:\SOFTWARE\plugin-launcher' -ErrorAction SilentlyContinue).KeepWindowsSearch)', WSearch $((Get-Service WSearch -ErrorAction SilentlyContinue).Status)/$((Get-Service WSearch -ErrorAction SilentlyContinue).StartType)"
    & "$kit\rs-session.exe" history *> "$out\history.txt"
    & "$kit\rs-tune.exe" check *> "$out\anti-cheat-2.txt"
    & "$kit\rs-env.exe" restore --yes *> "$out\restore.txt"; Log "restore exit $LASTEXITCODE"
    Set-Content $phaseFile 3
    Restart-Computer -Force
  }
  'vhd' {
    # the minimal image's own Windows: it booted and signed in by itself, which is the first thing to know
    Log "minimal image booted: Windows $([Environment]::OSVersion.Version)"
    # 12-31 (v2.0): installed from the captured WIM: do the image's trim, services and policies match what rs-vhd made?
    if (Test-Path "$here\redeploy.txt") { & "$kit\rs-vhd.exe" verify --here *> "$out\verify-redeployed.txt"; Log "installed from the captured WIM; rs-vhd verify exit $LASTEXITCODE" }
    # 12-30: the first sign-in right after setup is busy (133 processes, like stock's first sign-in), so this is only a
    # record; the numbers to compare come after one restart, as with "installed" and "restored"
    Bench 'minimal-first'
    # 12-30: after this restart the minimal image showed setup's "The computer restarted unexpectedly": record setup's
    # own state first, and wait (up to 10 minutes) for it to call itself complete before restarting
    for ($i = 0; $i -lt 20 -and (SetupState) -notmatch 'IMAGE_STATE_COMPLETE'; $i++) { Start-Sleep 30 }
    Log "setup state before restart (after $($i * 30) s): $(SetupState)"
    Set-Content $phaseFile 'vhd2'
    Restart-Computer -Force
  }
  'vhd2' {
    Log "minimal image after a restart; setup state: $(SetupState)"
    Bench 'minimal'
    Get-Service | Where-Object Status -eq Running | Sort-Object Name | ForEach-Object Name | Set-Content "$out\running-minimal.txt"
    Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 25 Name, @{n='MB'; e={[math]::Round($_.WorkingSet64 / 1MB, 1)}} | Format-Table -AutoSize | Out-String | Set-Content "$out\processes-minimal.txt"
    & "$kit\rs-bench.exe" diff "$out\idle-restored.json" "$out\idle-minimal.json" *> "$out\diff-minimal.txt"
    # 12-30: the trimmed image alone keeps the stock shell and most services (111 processes against restored stock's 116);
    # the whole product is the trimmed image with WinRust on it, measured after one restart as "installed" is
    # 12-30: an image made with --setup installs WinRust at its first sign-in by itself (rs-env firstlogon): then this is
    # the shipped path, and nothing is installed by hand
    if ((Shell) -match 'rs-shell|topbar') {
      Log "WinRust came with the image (rs-vhd create --setup): $(Shell)"
    } else {
      & "$kit\rs-env.exe" install --yes --search *> "$out\install-minimal.txt"
      Log "rs-env install in the minimal image exit $LASTEXITCODE"
    }
    Set-Content $phaseFile 'vhd3'
    Restart-Computer -Force
  }
  'vhd3' {
    Bench 'minimal-winrust'
    # 12-30 (v1.2 boot chain): the minimal image starts in about 60 s against stock's 30 (event 100); Windows' own list of
    # what slowed this start (Diagnostics-Performance events 101-110: programs, drivers, services that took long)
    Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 100..110 } -MaxEvents 40 -ErrorAction SilentlyContinue |
      ForEach-Object { "$($_.TimeCreated) $($_.Id) $($_.Message -replace '\s+', ' ')" } | Set-Content "$out\boot-slow-minimal.txt"
    Log "shell in the minimal image with WinRust: $(Shell)"
    & "$kit\rs-bench.exe" diff "$out\idle-installed.json" "$out\idle-minimal-winrust.json" *> "$out\diff-minimal-winrust.txt"
    & "$kit\rs-bench.exe" diff "$out\idle-stock.json" "$out\idle-minimal-winrust.json" *> "$out\diff-stock-to-product.txt"
    # 12-30 (ROADMAP 6): what still runs with WinRust's shell, who started it and with what command line, so the next
    # step rests on facts: StartMenuExperienceHost, ShellHost, ShellAppRuntime, CrossDeviceResume, OneDrive, widgets
    $all = Get-CimInstance Win32_Process
    $all | Where-Object Name -match 'StartMenuExperienceHost|ShellHost|ShellAppRuntime|CrossDeviceResume|OneDrive|Widget|PhoneExperience|msedgewebview2|RuntimeBroker|TextInputHost|sihost' | ForEach-Object {
      $p = $_; $pp = $all | Where-Object ProcessId -eq $p.ParentProcessId | Select-Object -First 1
      "{0} ({1} MB) <- {2}: {3}" -f $p.Name, [math]::Round($p.WorkingSetSize / 1MB, 1), $(if ($pp) { $pp.Name } else { "pid $($p.ParentProcessId), gone" }), $p.CommandLine
    } | Set-Content "$out\shell-parents.txt"
    Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue | Out-String | Add-Content "$out\shell-parents.txt"
    Get-ScheduledTask | Where-Object { $_.State -ne 'Disabled' -and $_.TaskName -match 'OneDrive|CrossDevice|Resume' } | ForEach-Object { "task $($_.TaskPath)$($_.TaskName)" } | Add-Content "$out\shell-parents.txt"
    # 12-30: the whole product during a game: rs-session --lean-shell --eco around a stand-in game (a copy of ping that
    # waits; no real game in this VM), measured while it runs. This is background left for a game, not game performance.
    Copy-Item "$env:SystemRoot\System32\PING.EXE" C:\wrgame.exe -Force
    $sess = Start-Process "$kit\rs-session.exe" -ArgumentList 'run', 'wrgame.exe', '--lean-shell', '--eco' -PassThru -WindowStyle Hidden -RedirectStandardOutput "$out\session-out.txt"
    Start-Sleep 5
    $game = Start-Process C:\wrgame.exe -ArgumentList '-n', '400', '127.0.0.1' -PassThru -WindowStyle Hidden
    Start-Sleep 30
    Bench 'in-game'
    Log "shell during the stand-in game: $(Shell)"
    Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue
    $sess.WaitForExit(60000) | Out-Null
    Start-Sleep 20
    Log "after the stand-in game: rs-session exited $($sess.HasExited); shell: $(Shell)"
    & "$kit\rs-bench.exe" diff "$out\idle-minimal-winrust.json" "$out\idle-in-game.json" *> "$out\diff-in-game.txt"
    DesktopUse ''
    # 01-01: who keeps the Start menu host (about 133 MB; WinRust has its own menu) running: not ShellAppRuntime (without
    # it an Explorer started instead, docs/vm-results.md). End the host alone and watch 3 minutes for it to come back
    Get-Process StartMenuExperienceHost -ErrorAction SilentlyContinue | Stop-Process -Force
    $t0 = Get-Date; $back = $null
    for ($i = 0; $i -lt 18; $i++) {
      Start-Sleep 10
      $p = Get-CimInstance Win32_Process -Filter "Name='StartMenuExperienceHost.exe'" | Select-Object -First 1
      if ($p -and -not $back) { $back = [int]((Get-Date) - $t0).TotalSeconds; $pp = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"; Log "Start menu host back after $back s, started by $($pp.Name) ($($pp.CommandLine))" }
    }
    if (-not $back) {
      Log 'Start menu host ended: not back within 180 s'
      Bench 'no-startmenu'
      & "$kit\rs-bench.exe" diff "$out\idle-minimal-winrust.json" "$out\idle-no-startmenu.json" *> "$out\diff-no-startmenu.txt"
      DesktopUse '-nostartmenu'
      Log "after opening the apps: Start menu host $(if (Get-Process StartMenuExperienceHost -ErrorAction SilentlyContinue) { 'running again' } else { 'still not running' })"
    }
    GoBack
  }
  'vhd-done' { Log 'the minimal image started again instead of the first Windows'; Log 'done'; Stop-Computer -Force }
  'back' {
    Log "first Windows again: Windows $([Environment]::OSVersion.Version); shell: $(Shell)"
    Bench 'host-back'
    Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 100..110 } -MaxEvents 40 -ErrorAction SilentlyContinue |
      ForEach-Object { "$($_.TimeCreated) $($_.Id) $($_.Message -replace '\s+', ' ')" } | Set-Content "$out\boot-slow-host.txt"
    & "$kit\rs-vhd.exe" remove --yes *> "$out\vhd-remove.txt"
    Log "rs-vhd remove exit $LASTEXITCODE"
    $left = @(bcdedit /enum all /v | Select-String -SimpleMatch 'WinRustGame\game.vhdx')
    Log "after remove: boot entry lines naming the VHDX $($left.Count); VHDX file there: $(Test-Path 'V:\WinRustGame\game.vhdx'); default entry: $([regex]::Match((bcdedit /enum '{default}' /v | Out-String), 'description\s+(.+)').Groups[1].Value.Trim())"
    Log "boot menu wait after remove: $([regex]::Match((bcdedit /enum '{bootmgr}' | Out-String), 'timeout\s+(\d+)').Groups[1].Value) s; this Windows' bootmenupolicy: $([regex]::Match((bcdedit /enum '{current}' | Out-String), 'bootmenupolicy\s+(\w+)').Groups[1].Value)"
    & "$kit\rs-vhd.exe" status *> "$out\vhd-status.txt"
    bcdedit /enum all /v *> "$out\bcd-after-remove.txt"
    & "$kit\rs-bench.exe" diff "$out\idle-restored.json" "$out\idle-host-back.json" *> "$out\diff-host-back.txt"
    Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' -Name WinRustVM -ErrorAction SilentlyContinue
    Log 'done'
    Stop-Computer -Force
  }
  default {
    Bench 'restored'
    Log "shell after restore: $(Shell)"
    & "$kit\rs-bench.exe" diff "$out\idle-stock.json" "$out\idle-installed.json" *> "$out\diff-installed.txt"
    & "$kit\rs-bench.exe" diff "$out\idle-stock.json" "$out\idle-restored.json" *> "$out\diff-restored.txt"
    # ROADMAP 1: the minimal image from the same install image, then into it
    $src = Get-PSDrive -PSProvider FileSystem | ForEach-Object { foreach ($n in 'install.wim', 'install.esd') { "$($_.Root)sources\$n" } } | Where-Object { Test-Path $_ } | Select-Object -First 1
    # our ISO splits an install.wim over 4 GB into install.swm parts: join them back into one WIM first
    $swm = Get-PSDrive -PSProvider FileSystem | ForEach-Object { "$($_.Root)sources\install.swm" } | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $src -and $swm) {
      $pattern = "/SWMFile:" + ($swm -replace 'install\.swm$', 'install*.swm')
      dism /English /Export-Image "/SourceImageFile:$swm" $pattern /SourceIndex:1 /DestinationImageFile:C:\install.wim /Compress:max *> "$out\swm-join.txt"
      Log "joined install.swm into C:\install.wim: exit $LASTEXITCODE"
      if (Test-Path C:\install.wim) { $src = 'C:\install.wim' }
    }
    if (-not $src) { Log 'no install image on the CDs: minimal step skipped'; Log 'done'; Stop-Computer -Force; exit }
    # 12-28: Windows 11 encrypts C: by itself, and native VHD boot needs an unencrypted host volume (rs-vhd refuses an
    # encrypted one and never turns BitLocker off), so the VHDX goes on a new 55 GB volume cut from the end of C: (30 GB VHDX + page file + 10 GB, as rs-vhd asks)
    $c = Get-Partition -DriveLetter C
    Resize-Partition -DriveLetter C -Size ($c.Size - 55GB) *> "$out\vhd-volume.txt"
    New-Partition -DiskNumber $c.DiskNumber -UseMaximumSize -DriveLetter V | Format-Volume -FileSystem NTFS -NewFileSystemLabel WRVHD -Confirm:$false *>> "$out\vhd-volume.txt"
    manage-bde -status V: *>> "$out\vhd-volume.txt"
    Log "volume V: for the VHDX: $(if (Test-Path V:\) { 'made' } else { 'not made' })"
    # 12-29: what create adds comes from vhd-args.txt (vm-test input vhd_args, default --minimal; empty = a plain image)
    $vargs = @((Get-Content "$here\vhd-args.txt" -Raw -ErrorAction SilentlyContinue) -split '\s+' | Where-Object { $_ -and $_ -notin 'legacy-menu-test', 'redeploy' })
    & "$kit\rs-vhd.exe" create --wim $src --index 1 --on V: --size 30 @vargs --name 'WinRust minimal' --yes *> "$out\vhd-create.txt"
    Log "rs-vhd create $($vargs -join ' ') exit $LASTEXITCODE"
    if ($LASTEXITCODE) { Log 'done'; Stop-Computer -Force; exit }
    # 12-31 (v2.0): with "redeploy" the never-started image is packed into a WIM first, in a start of its own: this evaluation
    # copy turns itself off about once an hour, and that cut the first capture short (a 208-byte WIM)
    if ("$(Get-Content "$here\vhd-args.txt" -Raw -ErrorAction SilentlyContinue)" -match '\bredeploy\b') {
      Set-Content $phaseFile 'cap'
      Log 'restarting to capture the image in a start of its own'
      Restart-Computer -Force
      exit
    }
    AfterCreate
  }
  'cap' {
    # the Linux host takes the WIM off V: (not encrypted) afterwards and installs a second VM from it; --fast so it fits
    # well inside one hour, and a line a minute on screen so the host does not take the still console for a stuck VM
    Remove-Item V:\capture.wim, V:\capture.wim.sha256 -Force -ErrorAction SilentlyContinue  # a start cut short before
    $cap = Start-Process "$kit\rs-vhd.exe" -ArgumentList 'capture', '--out', 'V:\capture.wim', '--fast', '--yes' -PassThru -NoNewWindow -RedirectStandardOutput "$out\capture.txt" -RedirectStandardError "$out\capture-err.txt"
    $t0 = Get-Date
    while (-not $cap.HasExited) { Start-Sleep 60; Write-Host "$(Get-Date -Format T) rs-vhd capture running $([int]((Get-Date) - $t0).TotalMinutes) min" }
    Log "rs-vhd capture exit $($cap.ExitCode) after $([int]((Get-Date) - $t0).TotalMinutes) min; V:\capture.wim $([math]::Round((Get-Item V:\capture.wim -ErrorAction SilentlyContinue).Length / 1GB, 2)) GB"
    AfterCreate
  }
}
