@echo off
rem WinRust Game: one read-only snapshot of this PC for the physical tests. It changes nothing.
rem Run it as administrator (the boot times need it) from the kit folder:
rem   baseline            -> folder and zip named "baseline"
rem   baseline after-tune -> another name; its zip also holds diff-vs-baseline.txt (rs-bench diff baseline after-tune)
rem A second argument sets the idle measurement in seconds (default 60). Leave the PC alone while it runs.
setlocal
cd /d "%~dp0"
set "name=%~1"
if "%name%"=="" set "name=baseline"
set "secs=%~2"
if "%secs%"=="" set "secs=60"
rs-bench.exe all %secs% --out "%name%" --label "%name%" || exit /b 1
rs-tune.exe check > "%name%\anti-cheat.txt"
rs-display.exe status > "%name%\displays.txt"
rs-vhd.exe status > "%name%\vhd.txt"
rs-bench.exe --version > "%name%\version.txt"
rem the kit itself against KIT.txt (sha256 of every program, written when CI built it): a broken download shows here
rem (plain .NET only: cmdlets can fail to load when this runs from a PowerShell 7 window)
powershell -NoProfile -Command "$k='KIT.txt'; if (-not [IO.File]::Exists($k)) { 'no KIT.txt next to baseline.cmd'; exit }; $sha=[Security.Cryptography.SHA256]::Create(); $bad=@(); $n=0; foreach ($l in [IO.File]::ReadAllLines($k)) { if ($l -match '^([0-9a-f]{64})\s+\*?(\S+\.exe)$') { $n++; $f=$Matches[2]; if (-not [IO.File]::Exists($f) -or [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($f))).Replace('-','') -ne $Matches[1].ToUpper()) { $bad += $Matches[2] } } }; if ($bad) { 'kit: does NOT match KIT.txt: ' + ($bad -join ', ') } else { 'kit: all ' + $n + ' programs match KIT.txt' }" > "%name%\kit-check.txt"
type "%name%\kit-check.txt"
rem what the tools wrote after earlier tests, if any: game sessions, the last replay save
rs-session.exe history > "%name%\session-history-summary.txt"
for %%f in (session-report.txt session-history.txt display-watch.txt replay\last.txt) do if exist "%LOCALAPPDATA%\WinRust\%%f" copy /y "%LOCALAPPDATA%\WinRust\%%f" "%name%\" > nul
rem a later snapshot next to the first one: put the comparison in the zip too, nothing to type
if /i not "%name%"=="baseline" if exist "baseline\idle.json" rs-bench.exe diff baseline "%name%" > "%name%\diff-vs-baseline.txt"
if exist "%name%\diff-vs-baseline.txt" (echo.& rs-bench.exe targets baseline "%name%") >> "%name%\diff-vs-baseline.txt"
if exist "%name%\diff-vs-baseline.txt" echo compared with the first snapshot: %name%\diff-vs-baseline.txt
rem frames.cmd runs (frames\a1.json ..., or frames\replay\a1.json for a second test): packed, and in each folder the
rem runs a* against the runs b* compared (ab.txt, ab-replay.txt) when both exist
if exist frames\ (
  xcopy /q /y /i /s frames "%name%\frames" > nul
  call :ab frames "%name%\ab.txt"
  for /d %%d in (frames\*) do call :ab "%%d" "%name%\ab-%%~nxd.txt" %%~nxd
)
if exist "%name%.zip" del "%name%.zip"
tar.exe -a -cf "%name%.zip" "%name%" || exit /b 1
echo.
echo done: %~dp0%name%.zip  (send this file; nothing on the PC was changed)
exit /b 0

:ab
setlocal enabledelayedexpansion
set "a=" & set "b="
for %%f in ("%~1\a*.json") do set "a=!a! "%%~f""
for %%f in ("%~1\b*.json") do set "b=!b! "%%~f""
rem the replay folder also gets METRICS section 4's verdicts (recording costs at most 3%% FPS, 5%% 1%% Low; alpha.71)
set "t="
if /i "%~3"=="replay" set "t=--replay"
if defined a if defined b (rs-bench.exe ab !t! !a! vs !b! > "%~2" && echo %~1: & type "%~2")
endlocal
exit /b 0
