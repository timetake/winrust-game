@echo off
rem WinRust Game: one read-only snapshot of this PC for the physical tests. It changes nothing.
rem Run it as administrator (the boot times need it) from the kit folder:
rem   baseline            -> folder and zip named "baseline"
rem   baseline after-tune -> another name, to compare with: rs-bench diff baseline after-tune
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
rem what the tools wrote after earlier tests, if any: game sessions, the last replay save
rs-session.exe history > "%name%\session-history-summary.txt"
for %%f in (session-report.txt session-history.txt replay\last.txt) do if exist "%LOCALAPPDATA%\WinRust\%%f" copy /y "%LOCALAPPDATA%\WinRust\%%f" "%name%\" > nul
if exist "%name%.zip" del "%name%.zip"
tar.exe -a -cf "%name%.zip" "%name%" || exit /b 1
echo.
echo done: %~dp0%name%.zip  (send this file; nothing on the PC was changed)
