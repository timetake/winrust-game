# v0.15 on the CI VM: rs-vhd makes a fixed VHDX, writes an image into it with DISM and adds one boot entry, then
# removes exactly those. The VM cannot reboot into it, so booting and Vanguard stay physical-machine checks. A tiny
# image captured here stands in for a Windows 11 install.wim (the steps are the same, only the size differs).
$ErrorActionPreference = 'Stop'
$vhd = (Resolve-Path target\release\rs-vhd.exe).Path
# alpha.257 (ROADMAP 3): optional features and what sits under them, from this runner's servicing manifests
$fe = & $vhd features
if ($LASTEXITCODE -or "$($fe[0])" -notmatch '^(\d+) optional features in (\d+) manifests under .*; (\d+) sit under another feature$' -or [int]$Matches[1] -lt 100 -or [int]$Matches[3] -lt 10) { $fe; throw 'rs-vhd features' }
$fe | Write-Host
if ("$($fe[1])" -notmatch '^(\d+) packages; (\d+) sit under another package$' -or [int]$Matches[1] -lt 100 -or [int]$Matches[2] -lt 10) { throw 'rs-vhd features: package line (alpha.258)' }
$fa = & $vhd features --all
# alpha.260: --services ties each feature to the services its files run (COMPONENTS hive + the services' files)
$sw = [Diagnostics.Stopwatch]::StartNew()
$fs = & $vhd features --all --services
"features --all --services took $([math]::Round($sw.Elapsed.TotalSeconds)) s"
if ($LASTEXITCODE -or -not ($fs | Select-String '^services: \d+ services, \d+ deployments, \d+ with files$')) { $fs | Select-Object -First 5; throw 'rs-vhd features --services' }
$withSvc = @($fs | Select-String '; services: (?!none)(.+)$')
"features that run services: $($withSvc.Count)"
$withSvc | Select-Object -First 12 | ForEach-Object { '  ' + ($_.Line -split ':')[0] + ' -> ' + $_.Matches[0].Groups[1].Value }
if ($withSvc.Count -lt 3) { throw 'rs-vhd features --services: fewer than 3 features tied to a service' }
Add-Content $env:GITHUB_STEP_SUMMARY "rs-vhd features --services (CI runner, read-only): $($withSvc.Count) features tied to services, e.g. $(($withSvc | Select-Object -First 4 | ForEach-Object { ($_.Line -split ':')[0] + ' -> ' + $_.Matches[0].Groups[1].Value }) -join '; ')"
$deep = @($fa | Select-String '; under it: (\d+) ' | Sort-Object { -[int]$_.Matches[0].Groups[1].Value } | Select-Object -First 5 | ForEach-Object { ($_.Line -split ':')[0] + ' (' + $_.Matches[0].Groups[1].Value + ')' })
Add-Content $env:GITHUB_STEP_SUMMARY "rs-vhd features on the CI runner (Windows Server, not Windows 11; read-only): $($fe[0]); $($fe[1]). Most features under one: $($deep -join ', ')"
$rsvhdCopy = "$PWD\vhd-fake-launcher.exe" # stands in for WinRust's plugin-launcher.exe (--setup only copies it)
Copy-Item $vhd $rsvhdCopy
$record = "$env:ProgramFiles\WinRust Game\journal\game-vhd.txt"
# v1.1 step 2 reads DISM's feature and capability lists by their English labels; check those labels on a real Windows (read-only)
$feat = dism.exe /English /Online /Get-Features | Out-String
$caps = dism.exe /English /Online /Get-Capabilities | Out-String
if ($feat -notmatch '(?m)^Feature Name : \S+\r?\nState : (Enabled|Disabled)' -or $caps -notmatch '(?m)^Capability Identity : \S+~~~~\S*\r?\nState : (Installed|Not Present)') { throw 'DISM list format is not the one rs-vhd reads' }
Write-Host "DISM feature/capability list format: ok ($(([regex]::Matches($feat, 'Feature Name')).Count) features, $(([regex]::Matches($caps, 'Capability Identity')).Count) capabilities)"

function V([string[]]$a, $log) {
  & $vhd @a *>&1 | Tee-Object $log | Write-Host
  $LASTEXITCODE
}
function Boot { (bcdedit /enum | Out-String).Trim() }

# the volume with the most room
$vol = (Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' } | Sort-Object SizeRemaining -Descending | Select-Object -First 1)
$on = "$($vol.DriveLetter):"
Write-Host "using $on ($([int]($vol.SizeRemaining / 1GB)) GB free)"

New-Item -ItemType Directory payload\Windows\System32 -Force | Out-Null
Set-Content payload\Windows\System32\rs-vhd-marker.txt 'written by DISM through rs-vhd'
dism /English /Capture-Image /ImageFile:"$PWD\vhd-tiny.wim" /CaptureDir:"$PWD\payload" /Name:tiny
if ($LASTEXITCODE) { throw "capturing the test image failed: $LASTEXITCODE" }
$wim = "$PWD\vhd-tiny.wim"
$file = "$on\WinRustGame\game.vhdx"

if (Test-Path $record) { throw 'rs-vhd record exists before the test' }
$b0 = Boot
$default0 = (bcdedit /enum '{bootmgr}' | Select-String '^default').Line

$code = V @('check', '--on', $on, '--size', '2') vhd-check.txt
if ($code -ne 0) { throw "check --on $on exited with $code" }

$code = V @('create', '--wim', $wim, '--on', $on) vhd-index.txt
if ($code -ne 2) { throw "create without --index exited with $code (expected 2: lists editions)" }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2') vhd-dry.txt
if ($code -ne 2) { throw "create without --yes exited with $code (expected 2)" }
if ((Boot) -ne $b0 -or (Test-Path $file) -or (Test-Path $record)) { throw 'create without --yes changed something' }

# v1.1 --trim: the plan names the apps; DISM's list format on this Windows (read-only) is what rs-vhd parses
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--trim') vhd-trim-dry.txt
if ($code -ne 2 -or -not (Select-String -Path vhd-trim-dry.txt -Pattern '2b\. remove preinstalled apps' -Quiet)) { throw 'create --trim dry run did not list the apps' }
# alpha.121 --groups: the plan names each group and what stops working; an unknown name stops before anything changes
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--groups', 'Printing,fax-phone') vhd-groups-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet '2g\. turn off these service groups' vhd-groups-dry.txt) -or -not (Select-String -Quiet '^\s+printing: .*what stops working' vhd-groups-dry.txt) -or -not (Select-String -Quiet '^\s+fax-phone: ' vhd-groups-dry.txt)) { throw "create --groups dry run exited with $code or did not list the groups" }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--groups', 'printing,nosuch') vhd-groups-bad.txt
if ($code -eq 0 -or $code -eq 2 -or -not (Select-String -Quiet 'no group nosuch' vhd-groups-bad.txt)) { throw "create --groups with an unknown group exited with $code" }
if ((Boot) -ne $b0 -or (Test-Path $file) -or (Test-Path $record)) { throw 'create --groups dry run changed something' }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--groups', 'all') vhd-groups-all-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet '^\s+wifi-direct: ' vhd-groups-all-dry.txt) -or -not (Select-String -Quiet '^\s+hyperv-guest: ' vhd-groups-all-dry.txt)) { throw "create --groups all dry run exited with $code or did not list every group" }
if ((Boot) -ne $b0 -or (Test-Path $file) -or (Test-Path $record)) { throw 'create --groups all dry run changed something' }
# alpha.166: a bad --session stops before anything changes
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--setup', 'recommended', '--winrust', $rsvhdCopy, '--session', '--display 12x') vhd-bad-session.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'session: --display' vhd-bad-session.txt) -or (Boot) -ne $b0 -or (Test-Path $file)) { Get-Content vhd-bad-session.txt; throw "create with a bad --session exited with $code or changed something" }
# alpha.160 --minimal: the same as --trim --groups all
# alpha.182 --keep: planned after the groups; and it needs --groups
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--minimal', '--keep', 'Spooler,Fax') vhd-keep-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet '^\s+2h\. then put these back on, as an earlier build had them: Spooler, Fax$' vhd-keep-dry.txt)) { Get-Content vhd-keep-dry.txt; throw "create --keep (plan) exited with $code or did not plan it" }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--keep', 'Spooler') vhd-keep-alone.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'keep goes with --groups' vhd-keep-alone.txt)) { throw "create --keep without --groups exited with $code" }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--minimal') vhd-minimal-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet '^--minimal: --trim and --groups all' vhd-minimal-dry.txt) -or -not (Select-String -Quiet '^\s+2b\. remove preinstalled apps' vhd-minimal-dry.txt) -or -not (Select-String -Quiet '^\s+family-safety: ' vhd-minimal-dry.txt)) { throw "create --minimal dry run exited with $code or did not plan trim and every group" }
if ((Boot) -ne $b0 -or (Test-Path $file) -or (Test-Path $record)) { throw 'create --minimal dry run changed something' }
Write-Host 'create --groups: plan lists the groups, an unknown group refused: ok'
# v2.0 --like: the options of an earlier build.txt, only from the same official image
$wsha0 = (Get-FileHash $wim -Algorithm SHA256).Hash.ToLower()
# alpha.75: an older build with programs: --tools comes back too, and a note says the programs will differ
Set-Content like.txt "rs-vhd 0`ncommit 0000000000000000000000000000000000000000`nimage vhd-tiny.wim index 1`nsource $((Get-Item $wim).Length) $wsha0`ntrim yes`ntool rs-vhd.exe 1 00`n" -Encoding ascii -NoNewline
$code = V @('create', '--wim', $wim, '--on', $on, '--size', '2', '--like', 'like.txt') vhd-like-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet 'as in like.txt: --tools --index 1 --trim' vhd-like-dry.txt) -or -not (Select-String -Quiet "note: that build's programs came from commit 0000000000000000000000000000000000000000; this rs-vhd is commit $env:GITHUB_SHA" vhd-like-dry.txt) -or -not (Select-String -Quiet 'same image as that build' vhd-like-dry.txt) -or -not (Select-String -Quiet '2b\. remove preinstalled apps' vhd-like-dry.txt)) { throw "create --like dry run exited with $code or did not take the options" }
Set-Content like-groups.txt "image vhd-tiny.wim index 1`nsource $((Get-Item $wim).Length) $wsha0`ntrim no`ngroups printing,fax-phone`n" -Encoding ascii -NoNewline
$code = V @('create', '--wim', $wim, '--on', $on, '--size', '2', '--like', 'like-groups.txt') vhd-like-groups.txt
if ($code -ne 2 -or -not (Select-String -Quiet 'as in like-groups.txt: --index 1 --groups printing,fax-phone' vhd-like-groups.txt) -or -not (Select-String -Quiet '2g\. turn off these service groups' vhd-like-groups.txt)) { throw "create --like did not repeat the groups (exit $code)" }
Set-Content like-other.txt "image x index 1`nsource 1 00`n" -Encoding ascii
$code = V @('create', '--wim', $wim, '--on', $on, '--size', '2', '--like', 'like-other.txt') vhd-like-other.txt
if ($code -eq 0 -or $code -eq 2 -or -not (Select-String -Quiet 'is not the image that build was made from' vhd-like-other.txt)) { throw "create --like with another image's build.txt exited with $code" }
Write-Host 'create --like: options taken from build.txt, another image refused: ok'
# v2.0 --host-drivers / --drivers: plan line only (the test image is not a real Windows to add drivers to)
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--host-drivers') vhd-drv-dry.txt
if ($code -ne 2 -or -not (Select-String -Path vhd-drv-dry.txt -Pattern "2f\. this PC's third-party drivers" -Quiet)) { throw 'create --host-drivers dry run did not plan the drivers step' }
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--drivers', "$env:TEMP\no-such-folder") vhd-drv-bad.txt
if ($code -eq 0 -or -not (Select-String -Path vhd-drv-bad.txt -Pattern 'is not a folder' -Quiet)) { throw 'create --drivers with a missing folder was not refused' }
$apps = dism /English /Online /Get-ProvisionedAppxPackages | Out-String
Write-Host "provisioned apps on this VM: $(([regex]::Matches($apps, '(?m)^DisplayName : ')).Count)"
if ($apps -match '(?m)^DisplayName : ' -and $apps -notmatch '(?m)^PackageName : \S+_') { throw 'DISM list format is not DisplayName/PackageName' }
# the tiny image has no Windows in it, so --trim fails after the VHDX is made: no boot entry may be added, and
# remove must take the half-made VHDX away
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--trim', '--yes') vhd-trim-fail.txt
if ($code -ne 1) { throw "create --trim on an image without Windows exited with $code (expected 1)" }
if ((Boot) -ne $b0) { throw 'a failed create left a boot entry' }
if (-not (Test-Path $file) -or -not (Test-Path $record)) { throw 'failed create: VHDX or record missing (remove would not find it)' }
$code = V @('remove', '--yes') vhd-trim-remove.txt
if ($code -or (Test-Path $file) -or (Test-Path $record)) { throw "remove after a failed create: exit $code, VHDX or record left" }
Write-Host 'failed create cleaned up by remove: ok'

$t = [Diagnostics.Stopwatch]::StartNew()
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--name', 'WinRust Game CI', '--tools', '--setup', 'recommended', '--winrust', $rsvhdCopy, '--session', '--display VALORANT-Win64-Shipping.exe=game --replay 2m', '--yes') vhd-create.txt
$createSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "create exited with $code" }
$rec = Get-Content $record
Write-Host "record: $($rec -join ' | ')"
$g = ($rec | Select-String '^boot (\{.+\})$').Matches[0].Groups[1].Value
$entry = bcdedit /enum $g | Out-String
Write-Host $entry
if ($entry -notmatch [regex]::Escape("vhd=[$on]\WinRustGame\game.vhdx")) { throw 'boot entry does not point at the VHDX' }
if ((bcdedit /enum '{bootmgr}' | Select-String '^default').Line -ne $default0) { throw 'the default boot entry changed' }
# v2.0 next: one restart into the VHDX, default untouched; left set on purpose so remove has to clear it
$code = V @('next') vhd-next-dry.txt
if ($code -ne 2 -or (bcdedit /enum '{bootmgr}' | Select-String '^bootsequence')) { throw "next without --yes exited with $code or set something" }
$code = V @('next', '--yes') vhd-next.txt
$seq = (bcdedit /enum '{bootmgr}' | Select-String '^bootsequence').Line
if ($code -or $seq -notmatch [regex]::Escape($g)) { throw "next --yes exited with $code; bootsequence: $seq" }
if ((bcdedit /enum '{bootmgr}' | Select-String '^default').Line -ne $default0) { throw 'next changed the default boot entry' }
$null = V @('status') vhd-status-next.txt
if (-not (Select-String -Quiet 'the next restart goes into it once' vhd-status-next.txt)) { throw 'status does not show the one-time start' }
Write-Host "next: one-time start set ($seq), shown by status, default unchanged: ok"
$size = (Get-Item $file).Length
Write-Host "VHDX: $([math]::Round($size / 1GB, 2)) GB"
if ($size -lt 2GB) { throw "VHDX is $size bytes, expected a fixed 2 GB" }
$img = Mount-DiskImage -ImagePath $file -Access ReadOnly -PassThru
try {
  $letter = ($img | Get-Disk | Get-Partition | Get-Volume | Where-Object DriveLetter).DriveLetter
  if (-not (Test-Path "${letter}:\Windows\System32\rs-vhd-marker.txt")) { throw 'the image is not inside the VHDX' }
  Write-Host "image inside the VHDX: ok (${letter}:)"
  # v2.0 --tools: the programs and the build note are in the image
  if (-not (Test-Path "${letter}:\WinRustGame\rs-vhd.exe")) { throw '--tools: rs-vhd.exe not copied into the image' }
  $build = Get-Content "${letter}:\WinRustGame\build.txt"
  Write-Host "build.txt: $($build -join ' | ')"
  if (-not ($build -contains 'image vhd-tiny.wim index 1') -or -not ($build -match '^tool rs-vhd\.exe \d+ [0-9a-f]{64}$')) { throw "--tools: build.txt is wrong: $($build -join ' | ')" }
  # v2.0 --setup: the launcher, the task and the line in SetupComplete.cmd that registers it at the first start
  if (-not ($build -contains 'setup recommended')) { throw '--setup: build.txt has no setup line' }
  # alpha.72: the commit the programs were built from (this run's)
  if (-not ($build -contains "commit $env:GITHUB_SHA")) { throw "build.txt has no 'commit $env:GITHUB_SHA' line: $($build -join ' | ')" }
  # alpha.73: and the compiler, the same as this runner's
  $rustc = (rustc -V).Trim()
  if (-not ($build -contains "compiler $rustc")) { throw "build.txt has no 'compiler $rustc' line: $($build -join ' | ')" }
  if ((Get-Item "${letter}:\WinRustGame\plugin-launcher.exe").Length -ne (Get-Item $rsvhdCopy).Length) { throw '--setup: launcher not copied' }
  $sc = Get-Content "${letter}:\Windows\Setup\Scripts\SetupComplete.cmd" -Raw
  Write-Host "SetupComplete.cmd: $sc"
  if ($sc -notmatch [regex]::Escape('schtasks.exe /create /tn "\WinRust Game\First logon" /xml "%SystemDrive%\WinRustGame\first-logon.xml" /f')) { throw '--setup: SetupComplete.cmd is wrong' }
  Copy-Item "${letter}:\WinRustGame\first-logon.xml" vhd-first-logon.xml
  # alpha.166 --session: the options rs-env firstlogon passes to install, next to the programs
  if ((Get-Content "${letter}:\WinRustGame\session.txt" -Raw).Trim() -ne '--display VALORANT-Win64-Shipping.exe=game --replay 2m') { throw '--setup --session: session.txt missing or wrong' }
} finally { Dismount-DiskImage -ImagePath $file | Out-Null }
# the task XML from the image, registered here under another name: Task Scheduler must accept it as written
schtasks.exe /create /tn '\WinRust Game CI\First logon' /xml vhd-first-logon.xml /f
if ($LASTEXITCODE) { throw "schtasks refused the image's first-logon.xml ($LASTEXITCODE)" }
$task = Get-ScheduledTask -TaskPath '\WinRust Game CI\' -TaskName 'First logon'
$p = $task.Principal; $a = $task.Actions[0]; $tr = $task.Triggers[0]
Write-Host "task: trigger $($tr.CimClass.CimClassName) delay $($tr.Delay), group $($p.GroupId), run level $($p.RunLevel), $($a.Execute) $($a.Arguments)"
Unregister-ScheduledTask -TaskPath '\WinRust Game CI\' -TaskName 'First logon' -Confirm:$false
if ($tr.CimClass.CimClassName -ne 'MSFT_TaskLogonTrigger' -or $p.RunLevel -ne 'Highest' -or $p.GroupId -notmatch 'Administrators|S-1-5-32-544' -or $a.Arguments -notmatch 'rs-env\.exe" firstlogon recommended >') { throw 'first-logon task registered with the wrong settings' }
Write-Host 'first-logon task: accepted by Task Scheduler, logon trigger, administrators, elevated: ok'
# v2.0 verify: the image, read-only, against its build.txt (programs by size and SHA-256, the first-logon task)
$code = V @('verify') vhd-verify.txt
if ($code -or -not (Select-String -Quiet 'verified: [23] program\(s\) match build.txt' vhd-verify.txt)) { throw "verify of a fresh image exited with $code" }
if (-not (Select-String -Quiet '^tool rs-vhd\.exe \d+ [0-9a-f]{64}$' vhd-verify.txt)) { throw 'build.txt has no SHA-256 per program' }
if (-not (Select-String -Quiet -SimpleMatch "programs built from commit $env:GITHUB_SHA with $((rustc -V).Trim()):" vhd-verify.txt)) { throw 'verify: no rebuild commit line' }
$ver = & $vhd --version
if ("$ver" -ne "rs-vhd $((Select-String '^version = "(.+)"' Cargo.toml).Matches[0].Groups[1].Value) (commit $env:GITHUB_SHA, $((rustc -V).Trim()))") { throw "rs-vhd --version: $ver" }
Write-Host "commit and compiler in build.txt, verify and --version: ok ($ver)"
$sha = (Get-FileHash $vhd -Algorithm SHA256).Hash.ToLower()
if (-not (Select-String -Quiet "rs-vhd\.exe \d+ $sha" vhd-verify.txt)) { throw "build.txt SHA-256 of rs-vhd.exe differs from Get-FileHash ($sha)" }
Write-Host 'verify: fresh image matches build.txt, SHA-256 agrees with Get-FileHash: ok'
# v2.0 repeatable: build.txt records the source image; verify --wim checks the VHDX came from that very file
$wsha = (Get-FileHash $wim -Algorithm SHA256).Hash.ToLower()
if (-not (Select-String -Quiet "^source $((Get-Item $wim).Length) $wsha$" vhd-verify.txt)) { throw "build.txt source line differs from Get-FileHash of the WIM ($wsha)" }
$code = V @('verify', '--wim', $wim) vhd-verify-wim.txt
if ($code) { throw "verify --wim with the same image exited with $code" }
$code = V @('verify', '--wim', (Resolve-Path target\release\rs-vhd.exe).Path) vhd-verify-other.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'problem: made from another image' vhd-verify-other.txt)) { throw "verify --wim with another file exited with $code or did not say so" }
Write-Host 'verify --wim: same image accepted, another file refused: ok'

# alpha.117: group on the made VHDX (attached for the one command, detached again); the CI image has no Windows in it,
# so it must say so, and the VHDX must be detached afterwards (verify attaches it again)
$code = V @('group', 'vhd') vhd-group-vhd.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'attached as [A-Z]: \(read-only\)' vhd-group-vhd.txt) -or -not (Select-String -Quiet 'not a Windows image' vhd-group-vhd.txt)) { throw "group vhd exited with $code or did not attach read-only and refuse the image" }
$code = V @('verify') vhd-verify-after-group.txt
if ($code) { throw "verify after group vhd exited with $code (VHDX left attached?)" }
Write-Host 'group vhd: attached read-only, refused an image without Windows, detached: ok'

# v2.0 capture: the never-started image into a WIM that create --wim can deploy elsewhere
$cap = "$PWD\vhd-capture.wim"
$code = V @('capture', '--out', $cap) vhd-cap-dry.txt
if ($code -ne 2 -or (Test-Path $cap)) { throw "capture without --yes exited with $code or wrote a file" }
$t = [Diagnostics.Stopwatch]::StartNew()
$code = V @('capture', '--out', $cap, '--yes') vhd-cap.txt
$capSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "capture exited with $code" }
$wi = Get-WindowsImage -ImagePath $cap
if (@($wi).Count -ne 1 -or $wi.ImageName -ne 'WinRust Game') { throw "captured WIM: $(@($wi).Count) image(s), name $($wi.ImageName)" }
$files = dism /English /List-Image /ImageFile:$cap /Index:1 | Out-String
if ($files -notmatch 'rs-vhd-marker\.txt' -or $files -notmatch 'build\.txt') { throw 'captured WIM lacks the image or the build note' }
# alpha.77: the WIM's SHA-256 next to it, in sha256sum's format
$capSha = (Get-FileHash $cap -Algorithm SHA256).Hash.ToLower()
if ((Get-Content "$cap.sha256" -Raw).Trim() -ne "$capSha  vhd-capture.wim") { throw "vhd-capture.wim.sha256: $(Get-Content "$cap.sha256" -Raw)" }
Write-Host "capture: ok in $capSecs s, $([math]::Round((Get-Item $cap).Length / 1MB, 1)) MB, sha256 file matches"
# alpha.272: rs-vhd usb puts the captured WIM on an installer stick: a FAT32 VHD stands in for the stick and a folder
# with the files Setup starts from stands in for the opened ISO; --part-mb 1 makes it split even this small WIM
$media = "$PWD\vhd-media"
New-Item -ItemType Directory "$media\sources", "$media\efi\boot" -Force | Out-Null
'boot' | Set-Content "$media\sources\boot.wim"; 'efi' | Set-Content "$media\efi\boot\bootx64.efi"; 'setup' | Set-Content "$media\setup.exe"
'old image' | Set-Content "$media\sources\install.wim"
$stick = "$PWD\vhd-stick.vhd"
@("create vdisk file=`"$stick`" maximum=512 type=expandable", "select vdisk file=`"$stick`"", 'attach vdisk', 'create partition primary', 'format fs=fat32 quick label=STICK', 'assign') | Set-Content "$PWD\vhd-stick.txt"
diskpart /s "$PWD\vhd-stick.txt" | Out-Null
$sl = (Get-DiskImage -ImagePath $stick | Get-Disk | Get-Partition | Get-Volume | Where-Object DriveLetter).DriveLetter
if (-not $sl) { throw 'no drive letter for the stand-in stick' }
try {
  $code = V @('usb', '--wim', $cap, '--media', $media, '--on', "${sl}:") vhd-usb-dry.txt
  if ($code -ne 2 -or (Get-ChildItem "${sl}:\" -Force | Where-Object Name -ne 'System Volume Information')) { throw "usb without --yes exited with $code or wrote files" }
  # the test image's WIM is under 1 MB: copied whole as install.wim
  $code = V @('usb', '--wim', $cap, '--media', $media, '--on', "${sl}:", '--part-mb', '1', '--yes') vhd-usb.txt
  if ($code) { throw "usb exited with $code" }
  if (-not (Test-Path "${sl}:\setup.exe") -or -not (Test-Path "${sl}:\efi\boot\bootx64.efi") -or -not (Test-Path "${sl}:\sources\install.wim") -or (Get-FileHash "${sl}:\sources\install.wim").Hash -ne (Get-FileHash $cap).Hash) { throw "usb: stick content wrong ($((Get-ChildItem "${sl}:\" -Recurse | ForEach-Object Name) -join ', '))" }
  $code = V @('usb', '--wim', $cap, '--media', $media, '--on', "${sl}:", '--yes') vhd-usb-again.txt
  if (-not $code) { throw 'usb wrote onto a stick that was not empty' }
  # a WIM over the part size (6 MB of random data, stored uncompressed) is split into .swm parts that DISM reads back
  Format-Volume -DriveLetter $sl -FileSystem FAT32 -NewFileSystemLabel STICK -Force | Out-Null  # the test's own stand-in stick
  New-Item -ItemType Directory "$PWD\vhd-big" -Force | Out-Null
  1..3 | ForEach-Object { $b = [byte[]]::new(2MB); [Random]::new($_).NextBytes($b); [IO.File]::WriteAllBytes("$PWD\vhd-big\r$_.bin", $b) }
  dism /English /Capture-Image "/ImageFile:$PWD\vhd-big.wim" "/CaptureDir:$PWD\vhd-big" /Name:big /Description:big /Compress:none | Out-Null
  $code = V @('usb', '--wim', "$PWD\vhd-big.wim", '--media', $media, '--on', "${sl}:", '--part-mb', '1', '--yes') vhd-usb-split.txt
  if ($code) { throw "usb (split) exited with $code" }
  $swm = @(Get-ChildItem "${sl}:\sources\install*.swm")
  if ($swm.Count -lt 2 -or (Test-Path "${sl}:\sources\install.wim")) { throw "usb: expected .swm parts ($((Get-ChildItem "${sl}:\sources" | ForEach-Object Name) -join ', '))" }
  $info = dism /English /Get-ImageInfo "/ImageFile:${sl}:\sources\install.swm" | Out-String
  if ($info -notmatch 'Name : big') { throw "usb: DISM does not read the split image back: $info" }
  Write-Host "usb: ok; a small WIM copied whole, a 6 MB one split into $($swm.Count) .swm parts that DISM reads back; refuses a stick that is not empty"
} finally {
  @("select vdisk file=`"$stick`"", 'detach vdisk') | Set-Content "$PWD\vhd-stick.txt"
  diskpart /s "$PWD\vhd-stick.txt" | Out-Null
}
# a signed-in profile in the image: capture must refuse
$img = Mount-DiskImage -ImagePath $file -PassThru
try {
  $letter = ($img | Get-Disk | Get-Partition | Get-Volume | Where-Object DriveLetter).DriveLetter
  New-Item -ItemType Directory -Force "${letter}:\Users\someone" | Out-Null
  Add-Content "${letter}:\WinRustGame\rs-vhd.exe" 'x'
} finally { Dismount-DiskImage -ImagePath $file | Out-Null }
$code = V @('capture', '--out', "$PWD\vhd-capture2.wim", '--yes') vhd-cap-used.txt
if ($code -ne 1 -or (Test-Path "$PWD\vhd-capture2.wim")) { throw "capture of a signed-in image exited with $code (expected 1, no file)" }
if (-not (Select-String -Quiet 'signed in to \(someone\)' vhd-cap-used.txt)) { throw 'capture refusal does not name the profile' }
# a program changed inside the image (one byte added above): verify names it and exits 1
$code = V @('verify') vhd-verify-bad.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'problem: rs-vhd\.exe changed' vhd-verify-bad.txt)) { throw "verify of a changed image exited with $code or did not name rs-vhd.exe" }
Write-Host 'verify: changed program found: ok'

$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--yes') vhd-again.txt
if ($code -ne 1) { throw "second create exited with $code (expected 1)" }

$code = V @('remove') vhd-remove-dry.txt
if ($code -ne 2 -or -not (Test-Path $file)) { throw "remove without --yes exited with $code or changed something" }
$t = [Diagnostics.Stopwatch]::StartNew()
$code = V @('remove', '--yes') vhd-remove.txt
$removeSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "remove exited with $code" }
if (Test-Path $file) { throw 'VHDX left after remove' }
if (Test-Path $record) { throw 'record left after remove' }
$b1 = Boot
if ($b1 -ne $b0) { Compare-Object ($b0 -split "`n") ($b1 -split "`n") | Out-String | Write-Host; throw 'boot configuration differs after remove' }

# alpha.77: deploying the captured WIM checks it against its .sha256 first; a damaged copy is refused before anything changes
$code = V @('create', '--wim', $cap, '--on', $on, '--size', '2') vhd-deploy-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet -SimpleMatch 'vhd-capture.wim: matches' vhd-deploy-dry.txt)) { throw "create from the captured WIM exited with $code or did not check its .sha256" }
$bad = "$PWD\vhd-damaged.wim"
Copy-Item $cap $bad; Copy-Item "$cap.sha256" "$bad.sha256"
$fs = [IO.File]::Open($bad, 'Open', 'ReadWrite'); $fs.Seek(-1, 'End') | Out-Null; $last = $fs.ReadByte(); $fs.Seek(-1, 'End') | Out-Null; $fs.WriteByte($last -bxor 0xff); $fs.Close()
$code = V @('create', '--wim', $bad, '--on', $on, '--size', '2') vhd-deploy-bad.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'does not match .*the copy is damaged' vhd-deploy-bad.txt) -or (Test-Path $record)) { throw "create from a damaged copy exited with $code or went on" }
Write-Host 'deploy check: captured WIM matches its .sha256, a damaged copy refused: ok'

# v1.2 tune-image: rs-tune's service start modes and policies written into an offline image's hives. The image here is
# a copy of this VM's own SYSTEM and SOFTWARE hives; the running system must not change.
New-Item -ItemType Directory img\Windows\System32\config -Force | Out-Null
reg save HKLM\SYSTEM img\Windows\System32\config\SYSTEM /y | Out-Null
reg save HKLM\SOFTWARE img\Windows\System32\config\SOFTWARE /y | Out-Null
$svcs = 'dmwappushservice', 'edgeupdate', 'edgeupdatem', 'RemoteRegistry', 'MapsBroker', 'TrkWks', 'wisvc'
$live0 = $svcs | ForEach-Object { "$_=$((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$_" -Name Start -ErrorAction SilentlyContinue).Start)" }
$code = V @('tune-image', "$PWD\img") vhd-tune-dry.txt
if ($code -ne 2) { throw "tune-image without --yes exited with $code (expected 2)" }
$code = V @('tune-image', "$PWD\img", '--yes') vhd-tune.txt
if ($code) { throw "tune-image exited with $code" }
reg load HKLM\CHK_SYS "$PWD\img\Windows\System32\config\SYSTEM" | Out-Null
reg load HKLM\CHK_SOFT "$PWD\img\Windows\System32\config\SOFTWARE" | Out-Null
try {
  $want = @{ MapsBroker = 4; TrkWks = 3; wisvc = 4 }
  # alpha.133: Microsoft marks these "Don't disable"; tune-image must leave them as the image had them
  foreach ($n in 'edgeupdate', 'edgeupdatem', 'RemoteRegistry', 'dmwappushservice') {
    $v = (Get-ItemProperty "HKLM:\CHK_SYS\ControlSet001\Services\$n" -Name Start -ErrorAction SilentlyContinue).Start
    $l = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$n" -Name Start -ErrorAction SilentlyContinue).Start
    if ($v -ne $l) { throw "offline $n Start is $v, the image had $l (rs-tune has no source to change it)" }
  }
  foreach ($n in $want.Keys) {
    $v = (Get-ItemProperty "HKLM:\CHK_SYS\ControlSet001\Services\$n" -Name Start -ErrorAction SilentlyContinue).Start
    Write-Host "offline $n Start = $v"
    if ($null -ne $v -and $v -lt $want[$n]) { throw "offline $n Start is $v, expected $($want[$n]) or quieter" }
  }
  foreach ($p in 'Microsoft\Edge|StartupBoostEnabled', 'Microsoft\Edge|BackgroundModeEnabled', 'Microsoft\Dsh|AllowNewsAndInterests') {
    $k, $n = $p -split '\|'
    $v = (Get-ItemProperty "HKLM:\CHK_SOFT\Policies\$k" -Name $n -ErrorAction SilentlyContinue).$n
    if ($v -ne 0) { throw "offline policy $p is '$v', expected 0" }
  }
} finally {
  [gc]::Collect(); reg unload HKLM\CHK_SOFT | Out-Null; reg unload HKLM\CHK_SYS | Out-Null
}
$live1 = $svcs | ForEach-Object { "$_=$((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$_" -Name Start -ErrorAction SilentlyContinue).Start)" }
if (($live0 -join ';') -ne ($live1 -join ';')) { throw "the running system changed: $($live0 -join ';') -> $($live1 -join ';')" }
if (Test-Path HKLM:\WRG_SYSTEM) { throw 'rs-vhd left the image hive loaded' }
$tuned = @(Get-Content vhd-tune.txt | Select-String '^\s+(service|policy) ').Count
Write-Host "tune-image: $tuned change(s) in the offline image, running system unchanged"

# alpha.111 (M3): one group of services off in the same offline copy, then back on one service and the rest; the
# running system must not change
$live = (Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Services\vmicheartbeat -Name Start).Start
$code = V @('group', "$PWD\img") vhd-group-list.txt
if ($code -or -not (Select-String -Quiet '^hyperv-guest\s+on ' vhd-group-list.txt)) { throw "group list exited with $code or lacks hyperv-guest" }
foreach ($n in 'mixed-reality', 'mobile-broadband', 'hotspot-media', 'backup-sync', 'bluetooth', 'wifi-direct', 'family-safety') { if (-not (Select-String -Quiet "^$n\s" vhd-group-list.txt)) { throw "group list lacks $n (alpha.136)" } }
$code = V @('group', "$PWD\img", 'off', 'hyperv-guest') vhd-group-dry.txt
if ($code -ne 2 -or (Test-Path img\Windows\WinRust\groups.txt)) { throw "group off without --yes exited with $code or wrote a record" }
# alpha.140: every group's plan on this image, with what else would stop (services that need one in the group)
foreach ($g in (Get-Content vhd-group-list.txt | ForEach-Object { ($_ -split '\s+')[0] } | Where-Object { $_ })) {
  $code = V @('group', "$PWD\img", 'off', $g) "vhd-group-plan-$g.txt"
  if ($code -ne 2 -and $code -ne 0) { throw "group off $g (plan only) exited with $code" }  # 0: nothing to change here
  Select-String -SimpleMatch 'also stops:' "vhd-group-plan-$g.txt" | ForEach-Object { Write-Host "$g -> $($_.Line.Trim())" }
}
if (Test-Path img\Windows\WinRust\groups.txt) { throw 'a plan-only group off wrote a record' }
Write-Host 'group plans for all groups: ok'
# alpha.143: why, read-only, for the two services left out of the groups until a physical check, and one kept one
foreach ($n in 'SharedAccess', 'DeviceAssociationService', 'RpcSs') {
  $code = V @('group', "$PWD\img", 'why', $n) "vhd-why-$n.txt"
  if ($code -or -not (Select-String -Quiet 'minimum set: ' "vhd-why-$n.txt")) { throw "group why $n exited with $code" }
}
if (-not (Select-String -Quiet 'minimum set: kept' vhd-why-RpcSs.txt)) { throw 'group why RpcSs: not shown as kept' }
if (-not (Select-String -Quiet 'WinRust keeps it: Hyper-V' vhd-why-SharedAccess.txt)) { throw 'group why SharedAccess: no reason from NOT_TAKEN (alpha.145)' }
Write-Host 'group why: ok'
$code = V @('group', "$PWD\img", 'off', 'hyperv-guest', '--yes') vhd-group-off.txt
if ($code) { throw "group off exited with $code" }
$rec = @(Get-Content img\Windows\WinRust\groups.txt)
if ($rec.Count -lt 2 -or -not ($rec -match '^hyperv-guest vmicheartbeat \d$')) { $rec; throw 'group off: record' }
function OfflineStart($n) {
  reg load HKLM\CHK_GRP "$PWD\img\Windows\System32\config\SYSTEM" | Out-Null
  try { (Get-ItemProperty "HKLM:\CHK_GRP\ControlSet001\Services\$n" -Name Start).Start } finally { [gc]::Collect(); reg unload HKLM\CHK_GRP | Out-Null }
}
if ((OfflineStart vmicheartbeat) -ne 4) { throw 'group off: vmicheartbeat not disabled in the image' }
$code = V @('group', "$PWD\img") vhd-group-list2.txt
if (-not (Select-String -Quiet '^hyperv-guest\s+OFF \(' vhd-group-list2.txt)) { throw 'group list does not show hyperv-guest off' }
$code = V @('group', "$PWD\img", 'off', 'hyperv-guest', '--yes') vhd-group-again.txt
if ($code -or -not (Select-String -Quiet 'already off' vhd-group-again.txt) -or -not (Select-String -Quiet 'nothing to change' vhd-group-again.txt)) { throw "second group off exited with $code or changed something" }
$was = [int](($rec -match '^hyperv-guest vmicheartbeat ')[0] -split ' ')[2]
# alpha.182: with a build.txt in the image (as rs-vhd create --tools writes), a service put back is recorded there as
# `back <service>`, which --like turns into --keep for the next build
New-Item -ItemType Directory -Force img\WinRustGame | Out-Null
Set-Content img\WinRustGame\build.txt "built by rs-vhd CI`r`ngroups hyperv-guest" -Encoding ascii
$code = V @('group', "$PWD\img", 'on', 'vmicheartbeat', '--yes') vhd-group-on1.txt
if ($code -or (OfflineStart vmicheartbeat) -ne $was -or (Select-String -Quiet 'vmicheartbeat' img\Windows\WinRust\groups.txt)) { throw "group on vmicheartbeat exited with $code or did not put back Start $was" }
if (-not (Select-String -Quiet '^back vmicheartbeat$' img\WinRustGame\build.txt) -or -not (Select-String -Quiet 'recorded as put back' vhd-group-on1.txt)) { Get-Content img\WinRustGame\build.txt; throw 'group on: no back line in build.txt (alpha.182)' }
Remove-Item -Recurse -Force img\WinRustGame
$code = V @('group', "$PWD\img", 'on', 'hyperv-guest', '--yes') vhd-group-on.txt
if ($code -or (Get-Content img\Windows\WinRust\groups.txt -Raw)) { throw "group on exited with $code or left the record non-empty" }
$code = V @('group', "$PWD\img", 'off', 'no-such-group', '--yes') vhd-group-bad.txt
if ($code -ne 1) { throw "group off with an unknown name exited with $code" }
# alpha.141: the minimal start, every group at once, then all of it back; each Start must be what it was
reg load HKLM\CHK_ALL "$PWD\img\Windows\System32\config\SYSTEM" | Out-Null
$before = @{}; Get-ChildItem HKLM:\CHK_ALL\ControlSet001\Services | ForEach-Object { $before[$_.PSChildName] = $_.GetValue('Start') }
[gc]::Collect(); reg unload HKLM\CHK_ALL | Out-Null
$code = V @('group', "$PWD\img", 'off', 'all') vhd-group-all-dry.txt
if ($code -ne 2 -or -not (Select-String -Quiet '^\s+backup-sync: ' vhd-group-all-dry.txt) -or -not (Select-String -Quiet '^\s+printing: ' vhd-group-all-dry.txt)) { throw "group off all (plan) exited with $code or did not list every group" }
$code = V @('group', "$PWD\img", 'off', 'all', '--yes') vhd-group-all.txt
if ($code) { throw "group off all exited with $code" }
$nAll = @(Get-Content img\Windows\WinRust\groups.txt).Count
if ($nAll -lt 10) { throw "group off all: only $nAll in the record" }
# alpha.175: what the minimal start leaves, on this copy of the VM's own Windows: services by start type before and
# after, and the dependency check: an automatic service that needs a turned-off one would fail at every boot
reg load HKLM\CHK_ALL "$PWD\img\Windows\System32\config\SYSTEM" | Out-Null
$svcAfter = @{}; $deps = @{}
Get-ChildItem HKLM:\CHK_ALL\ControlSet001\Services | Where-Object { $null -ne $_.GetValue('Type') -and ($_.GetValue('Type') -band 0x30) } | ForEach-Object { $svcAfter[$_.PSChildName] = $_.GetValue('Start'); $deps[$_.PSChildName] = @($_.GetValue('DependOnService')) }
[gc]::Collect(); reg unload HKLM\CHK_ALL | Out-Null
$count = { param($h, $v) @($h.Keys | Where-Object { $svcAfter.ContainsKey($_) -and $h[$_] -eq $v }).Count }
$auto0 = & $count $before 2; $auto1 = & $count $svcAfter 2; $dis0 = & $count $before 4; $dis1 = & $count $svcAfter 4
$broken = @($svcAfter.Keys | Where-Object { $svcAfter[$_] -eq 2 } | ForEach-Object { $n = $_; $deps[$n] | Where-Object { $_ -and $svcAfter[$_] -eq 4 } | ForEach-Object { "$n needs $_" } })
$minLine = "minimal start on this VM's Windows (alpha.175, a copy of its hives): automatic services $auto0 -> $auto1, disabled $dis0 -> $dis1; automatic services that need a turned-off one: $(if ($broken) { $broken -join ', ' } else { 'none' })"
Write-Host $minLine
if ($broken) { throw "the minimal start turns off a service an automatic one needs: $($broken -join ', ')" }
$code = V @('group', "$PWD\img", 'on', 'all', '--yes') vhd-group-all-on.txt
if ($code -or (Get-Content img\Windows\WinRust\groups.txt -Raw)) { throw "group on all exited with $code or left the record non-empty" }
reg load HKLM\CHK_ALL "$PWD\img\Windows\System32\config\SYSTEM" | Out-Null
$diff = @(Get-ChildItem HKLM:\CHK_ALL\ControlSet001\Services | Where-Object { $before[$_.PSChildName] -ne $_.GetValue('Start') } | ForEach-Object PSChildName)
[gc]::Collect(); reg unload HKLM\CHK_ALL | Out-Null
if ($diff) { throw "group on all left Start changed: $($diff -join ', ')" }
Write-Host "group off all / on all: $nAll service(s) off, every Start back as it was: ok"
if ((Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Services\vmicheartbeat -Name Start).Start -ne $live -or (Test-Path HKLM:\WRG_GRP)) { throw 'group changed the running system or left the hive loaded' }
$grpLine = "group (M3): hyperv-guest $($rec.Count) service(s) off in the offline copy, one put back alone, then the rest; running system unchanged"
Write-Host $grpLine
Add-Content $env:GITHUB_STEP_SUMMARY $minLine

# alpha.109 (M1): the inventory of this VM's Windows: DISM lists and every service and driver with its dependencies
$code = V @('inventory', '--out', 'vhd-inventory.json') vhd-inventory.txt
if ($code) { throw "rs-vhd inventory exited with $code" }
$inv = Get-Content vhd-inventory.json -Raw | ConvertFrom-Json
if ($inv.packages -lt 50 -or $inv.features -lt 50 -or $inv.services -lt 100 -or $inv.drivers -lt 100 -or $inv.drivers_boot_or_system -lt 10) { $inv | Select-Object packages, features, capabilities, services, drivers, drivers_boot_or_system | Format-List | Out-String | Write-Host; throw 'rs-vhd inventory: counts too low' }
# against Windows' own view: the service count, and RpcSs depends on RpcEptMapper and DcomLaunch
$own = @(Get-CimInstance Win32_Service).Count
if ([math]::Abs($own - $inv.services) -gt 0.1 * $own) { throw "rs-vhd inventory: $($inv.services) services, Windows lists $own" }
$rpc = $inv.service_list | Where-Object name -eq 'RpcSs'
if (-not $rpc -or $rpc.depends -notcontains 'RpcEptMapper' -or $rpc.depends -notcontains 'DcomLaunch') { $rpc | ConvertTo-Json; throw 'rs-vhd inventory: RpcSs dependencies' }
if (-not (($inv.service_list | Where-Object name -eq 'RpcEptMapper').needed_by -contains 'RpcSs')) { throw 'rs-vhd inventory: RpcEptMapper needed_by' }
# alpha.110 (M2): the starting minimum set; rs-tune's keep list is in it, and what a kept service needs is kept with the reason
if (-not ($inv.must_keep -gt 50 -and $inv.candidates -gt 0)) { throw "rs-vhd inventory: must_keep $($inv.must_keep), candidates $($inv.candidates)" }
$kept = @{}; foreach ($k in $inv.must_keep_list) { $kept[$k[0]] = $k[1] }
if ($kept['RpcSs'] -ne 'system' -or $kept['RpcEptMapper'] -notmatch "^needed by |Don't disable" -or $kept['Audiosrv'] -ne 'audio') { $inv.must_keep_list | ConvertTo-Json -Compress | Write-Host; throw 'rs-vhd inventory: keep reasons' }
if ($inv.candidate_list -contains 'RpcSs' -or ($inv.must_keep + $inv.candidates) -ne ($inv.services + $inv.drivers)) { throw 'rs-vhd inventory: kept and candidates do not add up' }
# alpha.124: Microsoft's "Don't disable" services are in the minimum set with that reason
if ($kept['EventLog'] -notmatch "Don't disable|^needed by " -or $inv.untested_automatic_list -contains 'EventLog' -or $inv.untested_automatic_list -contains 'CryptSvc') { throw "rs-vhd inventory: EventLog kept as '$($kept['EventLog'])'" }
# alpha.123: automatic candidates no group covers yet; Spooler is in the printing group, so it is never listed
if ($inv.candidates_automatic_untested -ne @($inv.untested_automatic_list).Count -or $inv.untested_automatic_list -contains 'Spooler' -or $inv.untested_automatic_list -contains 'RpcSs' -or $inv.untested_automatic_list -contains 'AppXSvc' -or $inv.untested_automatic_list -contains 'MDCoreSvc') { throw "rs-vhd inventory: untested list ($($inv.candidates_automatic_untested))" }
Write-Host "automatic services no group has tested yet: $($inv.untested_automatic_list -join ', ')"
$invLine = "inventory of this VM: $($inv.packages) packages, $($inv.features) features ($($inv.features_enabled) on), $($inv.capabilities) capabilities, $($inv.services) services, $($inv.drivers) drivers ($($inv.drivers_boot_or_system) at boot/system); $($inv.missing_dependencies) dependencies point at nothing; minimum set to start from: $($inv.must_keep) kept, $($inv.candidates) candidates ($($inv.candidates_automatic_untested) automatic services in no group yet)"
Write-Host $invLine

# alpha.185 asked from this Windows: another image's own System log (here a copy of this VM's, exported after a
# disabled test service was asked for) read offline; the add-back command is the one to run from here
sc.exe create WrgVhdAskA binPath= "C:\Windows\System32\cmd.exe" start= disabled DisplayName= "WinRust vhd asked A" | Out-Null
sc.exe create WrgVhdAskB binPath= "C:\Windows\System32\cmd.exe" start= demand depend= WrgVhdAskA DisplayName= "WinRust vhd asked B" | Out-Null
sc.exe start WrgVhdAskB | Out-Null
Start-Sleep 2
New-Item -ItemType Directory -Force asked-img\Windows\System32\winevt\Logs | Out-Null
wevtutil epl System "$PWD\asked-img\Windows\System32\winevt\Logs\System.evtx" /ow:true
$code = V @('asked', "$PWD\asked-img") vhd-asked.txt
sc.exe delete WrgVhdAskB | Out-Null; sc.exe delete WrgVhdAskA | Out-Null
if ($code -or -not (Select-String -Quiet '^WrgVhdAskA \(not in a WinRust group\): asked for \d+ time\(s\) while disabled, needed by WinRust vhd asked B; to add it back: rs-tune restore WrgVhdAskA if rs-tune turned it off here, or from the other Windows: rs-vhd group vhd on WrgVhdAskA --yes$' vhd-asked.txt)) { throw "rs-vhd asked exited with $code or did not find the test service" }
$code = V @('asked', "$PWD\no-such-img") vhd-asked-none.txt
if ($code -ne 1 -or -not (Select-String -Quiet 'System.evtx not found' vhd-asked-none.txt)) { throw "rs-vhd asked without a log exited with $code" }
$global:LASTEXITCODE = 0  # that refusal exits 1 on purpose; the script must not end on it
Remove-Item -Recurse -Force asked-img
$askedLine = "rs-vhd asked (alpha.185): $((Get-Content vhd-asked.txt | Select-String '^WrgVhdAskA ').Line)"
Add-Content $env:GITHUB_STEP_SUMMARY $askedLine

@"

### rs-vhd on the CI VM (mode B, without the reboot)

check, dry runs (with --trim listing the apps), a create that fails halfway cleaned up by remove, create (2 GB fixed VHDX + DISM + one boot entry) in $createSecs s, the image found inside the VHDX, the
default boot entry unchanged, capture into a WIM in $capSecs s (refused once a profile exists), a second create refused, remove in $removeSecs s: boot configuration identical to before,
VHDX and record gone. tune-image (v1.2) wrote $tuned service/policy change(s) into an offline copy of this VM's hives
and left the running system unchanged. Booting into it and Vanguard need a real PC.
$invLine (alpha.109, M1).
$grpLine (alpha.111).
"@ | Add-Content $env:GITHUB_STEP_SUMMARY
