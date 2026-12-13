# v0.15 on the CI VM: rs-vhd makes a fixed VHDX, writes an image into it with DISM and adds one boot entry, then
# removes exactly those. The VM cannot reboot into it, so booting and Vanguard stay physical-machine checks. A tiny
# image captured here stands in for a Windows 11 install.wim (the steps are the same, only the size differs).
$ErrorActionPreference = 'Stop'
$vhd = (Resolve-Path target\release\rs-vhd.exe).Path
$record = "$env:ProgramFiles\WinRust Game\journal\game-vhd.txt"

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

$t = [Diagnostics.Stopwatch]::StartNew()
$code = V @('create', '--wim', $wim, '--on', $on, '--index', '1', '--size', '2', '--name', 'WinRust Game CI', '--yes') vhd-create.txt
$createSecs = [math]::Round($t.Elapsed.TotalSeconds, 1)
if ($code) { throw "create exited with $code" }
$rec = Get-Content $record
Write-Host "record: $($rec -join ' | ')"
$g = ($rec | Select-String '^boot (\{.+\})$').Matches[0].Groups[1].Value
$entry = bcdedit /enum $g | Out-String
Write-Host $entry
if ($entry -notmatch [regex]::Escape("vhd=[$on]\WinRustGame\game.vhdx")) { throw 'boot entry does not point at the VHDX' }
if ((bcdedit /enum '{bootmgr}' | Select-String '^default').Line -ne $default0) { throw 'the default boot entry changed' }
$size = (Get-Item $file).Length
Write-Host "VHDX: $([math]::Round($size / 1GB, 2)) GB"
if ($size -lt 2GB) { throw "VHDX is $size bytes, expected a fixed 2 GB" }
$img = Mount-DiskImage -ImagePath $file -Access ReadOnly -PassThru
try {
  $letter = ($img | Get-Disk | Get-Partition | Get-Volume | Where-Object DriveLetter).DriveLetter
  if (-not (Test-Path "${letter}:\Windows\System32\rs-vhd-marker.txt")) { throw 'the image is not inside the VHDX' }
  Write-Host "image inside the VHDX: ok (${letter}:)"
} finally { Dismount-DiskImage -ImagePath $file | Out-Null }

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

@"

### rs-vhd on the CI VM (mode B, without the reboot)

check, dry runs, create (2 GB fixed VHDX + DISM + one boot entry) in $createSecs s, the image found inside the VHDX, the
default boot entry unchanged, a second create refused, remove in $removeSecs s: boot configuration identical to before,
VHDX and record gone. Booting into it and Vanguard need a real PC.
"@ | Add-Content $env:GITHUB_STEP_SUMMARY
