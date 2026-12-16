@echo off
rem WinRust Game: one PresentMon run of the game, saved as <name>.csv, with its frame-time numbers in <name>.json.
rem   frames a1                         -> 60 s of VALORANT-Win64-Shipping.exe into frames\a1.csv and frames\a1.json
rem   frames b1 game.exe 90             -> another game, 90 s
rem   frames replay\a1                  -> a second test in its own folder (frames\replay), compared on its own
rem Name the runs without a change a1, a2, a3 and with it b1, b2, b3: baseline.cmd then packs them and their A/B (ab.txt).
rem PresentMon (github.com/GameTechDev/PresentMon, console version) goes next to this file or on PATH; the game must be
rem running. Reads only; it changes nothing.
setlocal
cd /d "%~dp0"
set "name=%~1"
if "%name%"=="" (echo usage: frames ^<name^> [game.exe] [seconds]& exit /b 2)
set "app=%~2"
if "%app%"=="" set "app=VALORANT-Win64-Shipping.exe"
set "secs=%~3"
if "%secs%"=="" set "secs=60"
set "pm="
for %%p in (PresentMon*.exe) do set "pm=%%~fp"
if not defined pm for %%p in (PresentMon.exe) do set "pm=%%~$PATH:p"
if not defined pm (echo no PresentMon*.exe next to frames.cmd or on PATH: download the console version from github.com/GameTechDev/PresentMon& exit /b 1)
tasklist /fi "imagename eq %app%" | find /i "%app%" > nul || (echo %app% is not running: start the game first& exit /b 1)
set "name=frames\%name%"
for %%d in ("%name%") do if not exist "%%~dpd" md "%%~dpd"
echo recording %app% for %secs% s with %pm%: play the same route each time
"%pm%" --process_name "%app%" --timed %secs% --terminate_after_timed --output_file "%name%.csv" --no_console_stats > nul
if not exist "%name%.csv" (echo PresentMon wrote no %name%.csv& exit /b 1)
rem --plan-now: the power plan this run was recorded on goes into the JSON; ab warns when the runs differ (alpha.104)
rs-bench.exe frames "%name%.csv" --app "%app%" --plan-now --out "%name%.json" || exit /b 1
type "%name%.json"
