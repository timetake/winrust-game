# rs-replay on the CI VM: records the screen while something moves on it, saves 30 s and 5 min replays and checks
# the files (length, frames, key frames, sound track), then stops it and checks the segment folder is gone.
# The VM has no sound device: the 30 s run records a test tone through the whole sound path (resample, AAC, segments,
# joining); the 5 min run uses the real loopback, which finds no device here and records silence.
# The VM has no GPU encoder (Media Foundation's software H.264 encoder runs instead), so CPU and memory here are not a
# performance result; they only show the numbers are collected. Real numbers come from docs/replay.md on a PC.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path target\release\rs-replay.exe).Path
$dir = "$env:RUNNER_TEMP\replays"
$ring = "$env:LOCALAPPDATA\WinRust\replay"

& $exe save 2>$null
if ($LASTEXITCODE -ne 1) { throw "save without rs-replay running: exit $LASTEXITCODE" }
# alpha.174: a screenshot with no recorder running: one frame, a PNG, and the program is gone again
$t = [Diagnostics.Stopwatch]::StartNew()
$one = & $exe shot --dir $dir
$oneMs = $t.ElapsedMilliseconds
if ($LASTEXITCODE -or "$one" -notmatch '^screenshot: (.+\.png)$') { throw "shot with no recorder: $one" }
$ob = [IO.File]::ReadAllBytes($Matches[1])
$ow = [int64]$ob[16] * 16777216 + $ob[17] * 65536 + $ob[18] * 256 + $ob[19]; $oh = [int64]$ob[20] * 16777216 + $ob[21] * 65536 + $ob[22] * 256 + $ob[23]
if ((($ob[0..7] | ForEach-Object { $_.ToString('x2') }) -join '') -ne '89504e470d0a1a0a' -or $ow -lt 640 -or $oh -lt 480) { throw "one-off screenshot is not a screen-sized PNG (${ow}x${oh})" }
if (Get-Process rs-replay -ErrorAction SilentlyContinue) { throw 'rs-replay shot left a process running' }
Add-Content $env:GITHUB_STEP_SUMMARY "rs-replay shot with no recorder (alpha.174): ${ow}x${oh} PNG, $([math]::Round($ob.Length / 1KB)) KB, $oneMs ms from start to exit, no process left"

# something that moves: a console window writing a line about every 16 ms
$anim = Start-Process pwsh -ArgumentList '-NoProfile', '-Command', 'while ($true) { Write-Host (Get-Random) (Get-Date -Format o); Start-Sleep -Milliseconds 16 }' -PassThru

function Probe($file) {
  $o = & $exe probe $file
  if ($LASTEXITCODE) { throw "probe $file failed" }
  Write-Host "probe: $o"
  $h = @{}
  foreach ($kv in ($o -split ' ')) { $k, $v = $kv -split '='; $h[$k] = $v }
  $h
}

function Test-Len($len, [int]$secs, [int]$wait, $sound) {
  $log = "replay-$len.txt"
  $p = Start-Process $exe -ArgumentList 'run', '--len', $len, '--sound', $sound, '--dir', "`"$dir`"" -PassThru -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError "$log.err"
  $t0 = Get-Date
  Start-Sleep 5
  & $exe run --len 30s 2>$null
  if ($LASTEXITCODE -ne 2) { throw "a second rs-replay was not refused (exit $LASTEXITCODE)" }
  # working set every 30 s, to tell steady use from growth
  $trace = @()
  for ($left = $wait - 5; $left -gt 0; $left -= 30) {
    Start-Sleep ([math]::Min(30, $left))
    $p.Refresh()
    $trace += [math]::Round($p.PrivateMemorySize64 / 1MB)
  }
  Write-Host "private MB every 30 s ($len, sound $sound): $($trace -join ' ')"
  $p.Refresh()
  if ($p.HasExited) { Get-Content $log, "$log.err" | Write-Host; throw "rs-replay ended early with $($p.ExitCode)" }
  $r = [ordered]@{ len = $len; sound = $sound }
  $r.ws_mb = [math]::Round($p.WorkingSet64 / 1MB, 1)
  $r.peak_ws_mb = [math]::Round($p.PeakWorkingSet64 / 1MB, 1)
  $r.private_mb = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
  $r.threads = $p.Threads.Count
  $r.cpu_pct = [math]::Round($p.TotalProcessorTime.TotalSeconds / ((Get-Date) - $t0).TotalSeconds / [Environment]::ProcessorCount * 100, 1)
  $segs = @(Get-ChildItem $ring -Filter 'seg-*.mp4')
  $r.ring_files = $segs.Count
  $r.ring_mb = [math]::Round(($segs | Measure-Object Length -Sum).Sum / 1MB, 1)
  $keep = [math]::Ceiling($secs / 10) + 1
  if ($segs.Count -gt $keep + 1) { throw "$($segs.Count) segment files kept, at most $($keep + 1) expected" }

  $s = & $exe save
  if ($LASTEXITCODE) { Get-Content $log, "$log.err" | Write-Host; throw 'save failed' }
  Write-Host "save: $s"
  if ("$s" -notmatch '^(.+\.mp4) \((\d+) ms; ([\d.]+) s of video, target <= ([\d.]+) s: (met|not met); (\d+) ms closing the newest segment, (\d+) ms joining at (\d+) MB/s\)$') { throw "unexpected save output: $s" }
  $file = $Matches[1]
  $r.save_ms = [int]$Matches[2]
  # alpha.50: the save line states METRICS.md section 4's save-time target, and the verdict agrees with the numbers
  if (($Matches[5] -eq 'met') -ne ([int]$Matches[2] -le [double]$Matches[4] * 1000)) { throw "save target disagrees: $s" }
  $r.save_target = $Matches[5]
  $r.save_close_ms = [int]$Matches[6]; $r.save_join_ms = [int]$Matches[7]
  # alpha.64: closing the newest segment and joining the older ones run side by side, so the save takes at least the
  # longer of the two and at most their sum (plus a little for opening the file and signalling)
  $longer = [Math]::Max($r.save_close_ms, $r.save_join_ms)
  if ($r.save_ms + 50 -lt $longer -or $r.save_ms -gt $r.save_close_ms + $r.save_join_ms + 500) { throw "save parts do not fit the total: $s" }
  $r.save_overlap_ms = $r.save_close_ms + $r.save_join_ms - $r.save_ms
  $r.file_mb = [math]::Round((Get-Item $file).Length / 1MB, 1)
  # alpha.54: the joining speed printed is file size / joining time
  $r.join_mbps = [int]$Matches[8]
  $want = if ($r.save_join_ms -gt 0) { $r.file_mb * 1000 / $r.save_join_ms } else { $r.file_mb * 1000 }
  if ([math]::Abs($r.join_mbps - $want) -gt 1 + $want * 0.02) { throw "joining speed $($r.join_mbps) MB/s, expected about $([math]::Round($want)): $s" }
  $pr = Probe $file
  $r.seconds = [double]$pr.seconds
  $r.frames = [int]$pr.frames
  $r.keyframes = [int]$pr.keyframes
  $r.size = $pr.size
  $r.audio_s = [double]$pr.audio_seconds
  $r.audio_peak = [double]$pr.audio_peak
  if ($secs -gt 30) {
    # a shorter save from the same buffer (alpha.37): only the last 30 s
    $s2 = & $exe save 30s
    if ($LASTEXITCODE -or "$s2" -notmatch '^(.+\.mp4) \((\d+) ms; ([\d.]+) s of video, target <= ([\d.]+) s: (met|not met); (\d+) ms closing the newest segment, (\d+) ms joining at (\d+) MB/s\)$') { throw "save 30s: $s2" }
    $p2 = Probe $Matches[1]
    if ([double]$p2.seconds -lt 29 -or [double]$p2.seconds -gt 33) { throw "save 30s from a $len buffer saved $($p2.seconds) s" }
    $r.short_save_s = [double]$p2.seconds
  }

  # alpha.173: a screenshot from the frames already captured (Game Bar's screenshot without Game Bar): a PNG of the
  # main screen at the captured size, written on its own thread; the recorder's memory before and after
  $p.Refresh(); $before = $p.PrivateMemorySize64
  $old = @(Get-ChildItem $dir -Filter 'shot-*.png' -ErrorAction SilentlyContinue).Count
  & $exe shot | Out-Null
  if ($LASTEXITCODE) { throw 'shot failed' }
  $png = $null
  for ($i = 0; $i -lt 50 -and -not $png; $i++) { Start-Sleep -Milliseconds 100; $all = @(Get-ChildItem $dir -Filter 'shot-*.png' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime); if ($all.Count -gt $old) { $png = $all[-1] } }
  if (-not $png) { Get-Content $log, "$log.err" | Write-Host; throw 'no screenshot within 5 s' }
  Start-Sleep 1
  $b = [IO.File]::ReadAllBytes($png.FullName)
  $sig = ($b[0..7] | ForEach-Object { $_.ToString('x2') }) -join ''
  $pw = [int64]$b[16] * 16777216 + $b[17] * 65536 + $b[18] * 256 + $b[19]; $ph = [int64]$b[20] * 16777216 + $b[21] * 65536 + $b[22] * 256 + $b[23]
  if ($sig -ne '89504e470d0a1a0a' -or "${pw}x${ph}" -ne $pr.size) { throw "screenshot $($png.Name): signature $sig, ${pw}x${ph}, recording $($pr.size)" }
  $p.Refresh()
  $r.shot = "$($png.Name) ${pw}x${ph} $([math]::Round($png.Length / 1KB)) KB, private memory $([math]::Round(($p.PrivateMemorySize64 - $before) / 1MB, 1)) MB after"

  & $exe stop
  if ($LASTEXITCODE) { throw 'stop failed' }
  if (-not $p.WaitForExit(60000)) { throw 'rs-replay did not stop' }
  Get-Content $log, "$log.err" | Write-Host
  if ($p.ExitCode -ne 0) { throw "rs-replay exited with $($p.ExitCode)" }
  if (Test-Path $ring) { throw 'segment folder left behind' }
  # the save starts at the last key frame at or before "len seconds ago", so it may run up to one segment longer
  if ($r.seconds -lt $secs - 1 -or $r.seconds -gt $secs + 11) { throw "saved $($r.seconds) s for a $secs s replay" }
  if ($r.frames -lt $secs) { throw "only $($r.frames) frames" }
  if ($r.keyframes -lt 1) { throw 'no key frame' }
  # v1.5: the cost per frame is reported when it stops
  $costLine = (Select-String 'frame cost \(hand-off to the encoder\): (\d+) frames, average ([\d.]+) ms, p99 (over 20|[\d.]+) ms' $log).Matches
  if (-not $costLine -or [int]$costLine[0].Groups[1].Value -lt $secs) { throw 'no frame cost line at stop' }
  $r.cost_avg_ms = [double]$costLine[0].Groups[2].Value
  $r.cost_p99_ms = $costLine[0].Groups[3].Value
  # v1.5: and what the recorder itself used, CPU and memory
  $own = (Select-String 'rs-replay itself: ([\d.]+) s CPU over \d+ s \(([\d.]+)% of one core\), memory (\d+) MB at stop, (\d+) MB at most' $log).Matches
  if (-not $own -or [int]$own[0].Groups[4].Value -lt 1) { throw 'no own-cost line at stop' }
  $r.own_cpu_pct = [double]$own[0].Groups[2].Value
  $r.own_peak_mb = [int]$own[0].Groups[4].Value
  # alpha.45: the same line says whether METRICS.md section 4's recorder targets were met, and must agree with its numbers
  $tg = (Select-String 'targets: CPU <= 5% (met|not met), memory <= 150 MB (met|not met)$' $log).Matches
  if (-not $tg) { throw 'own-cost line has no targets' }
  if (($tg[0].Groups[1].Value -eq 'met') -ne ($r.own_cpu_pct -le 5) -or ($tg[0].Groups[2].Value -eq 'met') -ne ($r.own_peak_mb -le 150)) { throw "targets disagree: $($tg[0].Value)" }
  $r.own_targets = "$($tg[0].Groups[1].Value)/$($tg[0].Groups[2].Value)"
  # the encoder line names the kind of each transform (the VM has only Microsoft's software encoder)
  if (-not (Select-String -Quiet 'encoder: .*video encoder \((software|hardware)\)' $log) -and -not (Select-String -Quiet 'encoder: .*\(hardware\)' $log)) { throw 'encoder line names no video encoder' }
  # v1.5: memory halfway through every segment, first minute against last (growth over a long run)
  $mt = (Select-String 'memory while recording \(private, every 10 s, (\d+) samples\): (\d+) MB in the first minute, (\d+) MB in the last, ([+-]\d+) MB; highest (\d+) MB' $log).Matches
  if (-not $mt -or [int]$mt[0].Groups[1].Value -lt [math]::Floor($secs / 10)) { throw 'no memory trend line at stop' }
  # alpha.90: the recorder's own GPU dedicated memory (the CI adapter may not report it)
  $gl = Select-String '^rs-replay GPU memory: (\d+ MB at most \(dedicated memory, this program only\)|not reported by the adapter)$' $log
  if (-not $gl) { throw 'no GPU memory line at stop (alpha.90)' }
  Write-Host $gl.Line
  $r.mem_first_mb = [int]$mt[0].Groups[2].Value
  $r.mem_last_mb = [int]$mt[0].Groups[3].Value
  $step = (Select-String 'largest rise \+(\d+) MB at about (\d+) s' $log).Matches
  if ($step) { $r.mem_rise = "+$($step[0].Groups[1].Value) MB at $($step[0].Groups[2].Value) s" }
  # v1.5: with a key frame every 2 s the save starts at most ~2 s before the chosen length
  $r.keys_2s = [bool](Select-String -Quiet 'key frames: every 2 s' $log)
  if ($r.keys_2s) {
    if ($r.seconds -gt $secs + 3) { throw "saved $($r.seconds) s for a $secs s replay with 2 s key frames" }
    if ($r.keyframes -lt [math]::Floor($r.seconds / 2) - 1) { throw "$($r.keyframes) key frames in $($r.seconds) s" }
  }
  if ($sound -ne 'off' -and [math]::Abs($r.audio_s - $r.seconds) -gt 1) { throw "sound track $($r.audio_s) s, video $($r.seconds) s" }
  if ($sound -eq 'off' -and $r.audio_s -ne 0) { throw 'sound track with --sound off' }
  if ($sound -eq 'tone' -and ($r.audio_peak -lt 0.3 -or $r.audio_peak -gt 0.7)) { throw "test tone peak $($r.audio_peak), 0.49 expected" }
  $r
}

$results = @()
try {
  $results += Test-Len '30s' 30 45 'tone'
  # 5 min with the loopback, which finds no device here and is retried every 2 s: up to alpha.30 private memory rose
  # by ~60 MB at about 3.5 min and stayed there in this run, and not in a 5 min run without sound (alpha.30)
  $results += Test-Len '5m' 300 320 'on'
  $results += Test-Len '2m' 120 150 'off'
  # 2026-12-26 (ROADMAP 11): --res records at a smaller height, the same shape, scaled by the encoder's colour
  # converter; the file must come out at that size and still save and play
  $cw, $chh = [int[]]($results[0].size -split 'x')
  $rh = [int]($chh * 3 / 4) -band -bnot 1
  $want = "$(([int][math]::Floor(($cw * $rh + [math]::Floor($chh / 2)) / $chh)) -band -bnot 1)x$rh"
  $rp = Start-Process $exe -ArgumentList 'run', '--len', '30s', '--sound', 'off', '--res', $rh, '--dir', "`"$dir`"" -PassThru -NoNewWindow -RedirectStandardOutput replay-res.txt -RedirectStandardError replay-res.err
  Start-Sleep 25
  $rs = & $exe save
  if ($LASTEXITCODE -or "$rs" -notmatch '^(.+\.mp4) \(') { Get-Content replay-res.txt, replay-res.err | Write-Host; throw "save with --res $rh failed: $rs" }
  $rpr = Probe $Matches[1]
  & $exe stop | Out-Null
  $null = $rp.WaitForExit(60000)
  Get-Content replay-res.txt | Write-Host
  if ($rpr.size -ne $want -or [int]$rpr.frames -lt 10) { throw "--res ${rh}: recorded $($rpr.size) with $($rpr.frames) frames, expected $want" }
  $resLine = "--res ${rh}: screen $($results[0].size), recorded $($rpr.size), $($rpr.frames) frames, $($rpr.seconds) s ($((Get-Content replay-res.txt | Select-String 'transforms|encoder' | Select-Object -First 1)))"
  Write-Host $resLine
} finally {
  Stop-Process -Id $anim.Id -Force -ErrorAction SilentlyContinue
}
$results | ForEach-Object { [pscustomobject]$_ } | Format-List | Out-String -Width 200 | Write-Host
$results | ConvertTo-Json | Set-Content replay-ci.json

# alpha.230: tidy keeps the folder under a size, oldest first, and deletes only with --yes
$td = Join-Path $env:RUNNER_TEMP 'tidy'; New-Item -ItemType Directory -Force $td | Out-Null
foreach ($n in 'replay-1.mp4', 'replay-2.mp4', 'shot-3.png', 'keep-me.txt') {
  [IO.File]::WriteAllBytes((Join-Path $td $n), (New-Object byte[] (600KB)))
  Start-Sleep -Milliseconds 1100
}
$dry = & $exe tidy --keep 1m --dir $td
if ($LASTEXITCODE -or -not ($dry -match '^would delete replay-1.mp4$') -or -not (Test-Path (Join-Path $td 'replay-1.mp4'))) { $dry; throw 'rs-replay tidy dry run' }
$wet = & $exe tidy --keep 1m --dir $td --yes
$left = @(Get-ChildItem $td | ForEach-Object Name)
if ($LASTEXITCODE -or ($left -contains 'replay-1.mp4') -or ($left -contains 'replay-2.mp4') -or -not ($left -contains 'shot-3.png') -or -not ($left -contains 'keep-me.txt')) { $wet; $left; throw 'rs-replay tidy --yes' }
Write-Host "rs-replay tidy: $($wet -join ' | ')"

$md = "### rs-replay on the CI VM (software encoder, not a performance result)`n`n"
$md += "| length | sound | saved s | sound s | peak | frames | key frames | size | save ms | closing ms | joining ms | side by side ms | joining MB/s | target | file MB | WS MB | peak WS MB | private MB | threads | CPU % | ring files | ring MB |`n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|`n"
foreach ($r in $results) { $md += "| $($r.len) | $($r.sound) | $($r.seconds) | $($r.audio_s) | $($r.audio_peak) | $($r.frames) | $($r.keyframes) | $($r.size) | $($r.save_ms) | $($r.save_close_ms) | $($r.save_join_ms) | $($r.save_overlap_ms) | $($r.join_mbps) | $($r.save_target) | $($r.file_mb) | $($r.ws_mb) | $($r.peak_ws_mb) | $($r.private_mb) | $($r.threads) | $($r.cpu_pct) | $($r.ring_files) | $($r.ring_mb) |`n" }
foreach ($r in $results) { $md += "`nscreenshot during the $($r.len) run (alpha.173): $($r.shot)" }
$md += "`n`noutput resolution (functional check only): $resLine"
Add-Content $env:GITHUB_STEP_SUMMARY $md
