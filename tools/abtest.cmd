@echo off
rem WinRust Game: Windows 11 against WinRust on the same PC, in three commands. It measures only and changes nothing.
rem   abtest stock                  on your normal Windows 11 (run as administrator)
rem   abtest winrust                the same on WinRust (the rs-vhd image, or after rs-env install)
rem   abtest compare stock winrust  -> ab-report.txt and ab-report.zip (send the zip)
rem One side: 1) the idle machine (rs-bench all: boot, idle use, DPC/interrupts, drivers, services, startup, power plan),
rem the anti-cheat prerequisites and the displays; 2) N PresentMon runs of the game without recording; 3) N runs while
rem rs-replay records, plus one run that traces DPC/ISR run times and memory paging only. Every run: same route, same settings, about the same moment in the game.
rem   abtest <side> [runs] [game.exe] [seconds]   defaults: 3 runs, VALORANT-Win64-Shipping.exe, 60 s; 0 runs = idle only
rem Needs frames.cmd next to it (as in the kit); PresentMon is optional from alpha.154 (DXGI events otherwise). WINRUST_IDLE sets the idle seconds (default 60).
setlocal
cd /d "%~dp0"
if /i "%~1"=="compare" goto compare
set "side=%~1"
if "%side%"=="" (echo usage: abtest ^<side^> [runs] [game.exe] [seconds]  ^|  abtest compare ^<side A^> ^<side B^>& exit /b 2)
set "runs=%~2"
if "%runs%"=="" set "runs=3"
set "app=%~3"
if "%app%"=="" set "app=VALORANT-Win64-Shipping.exe"
set "secs=%~4"
if "%secs%"=="" set "secs=60"
set "idle=60"
if defined WINRUST_IDLE set "idle=%WINRUST_IDLE%"
set "out=ab\%side%"
if not exist "%out%" md "%out%"
echo 1/3 %side%: measuring the idle machine for %idle% s, leave it alone
rs-bench.exe all %idle% --out "%out%\system" --label "%side%" > nul || exit /b 1
rs-tune.exe check > "%out%\system\anti-cheat.txt"
rs-display.exe status > "%out%\system\displays.txt"
rs-bench.exe --version > "%out%\version.txt"
if "%runs%"=="0" (echo %side%: idle only, no game runs& goto done)
echo 2/3 %side%: %runs% runs of %app% without recording
for /l %%i in (1,1,%runs%) do call :play %%i off || exit /b 1
rem a run of its own, so the kernel trace does not touch the frame runs
echo   DPC/ISR run: get into the game on the same route, then press any key here
pause > nul
rem memory and hard page faults over the same seconds, alongside (one PDH sample a second)
start "" /b rs-bench.exe memory %secs% --out "%out%\memory-game.json" 2> nul
rem and what the desktop compositor (dwm.exe) uses meanwhile: CPU and its GPU 3D engine
start "" /b rs-bench.exe dwm %secs% --out "%out%\dwm-game.json" 2> nul
rs-bench.exe dpc %secs% --out "%out%\dpc-game.json" || exit /b 1
rem let the memory and dwm samplers write their files
ping -n 4 127.0.0.1 > nul
echo 3/3 %side%: %runs% runs while rs-replay records (5 min buffer)
start "rs-replay" /min rs-replay.exe run --len 5m
rem give the recorder a few seconds to start capturing
ping -n 6 127.0.0.1 > nul
for /l %%i in (1,1,%runs%) do call :play %%i on || (rs-replay.exe stop >> "%out%\replay-stop.txt" 2>&1& exit /b 1)
rs-replay.exe stop > "%out%\replay-stop.txt" 2>&1
:done
echo done: %~dp0%out%  (now the other side, then: abtest compare ^<side A^> ^<side B^>)
exit /b 0

:play
echo   run %1 (recording %2): get into the game on the same route, then press any key here
pause > nul
call frames.cmd "ab-%side%\%2%1" "%app%" %secs% > nul || (echo   frames.cmd failed: is the game running, and the prompt an administrator one?& exit /b 1)
echo   run %1 (recording %2): saved frames\ab-%side%\%2%1.json
exit /b 0

:compare
set "a=%~2"
set "b=%~3"
if "%b%"=="" (echo usage: abtest compare ^<side A^> ^<side B^>& exit /b 2)
if not exist "ab\%a%\system\idle.json" (echo no ab\%a%: run abtest %a% first& exit /b 1)
if not exist "ab\%b%\system\idle.json" (echo no ab\%b%: run abtest %b% first& exit /b 1)
set "r=ab-report.txt"
> "%r%" echo WinRust A/B: %a% (A) against %b% (B), measured on this PC
>> "%r%" type "ab\%a%\version.txt"
>> "%r%" echo.
>> "%r%" echo == 1. idle machine (METRICS.md section 1)
rs-bench.exe targets "ab\%a%\system" "ab\%b%\system" >> "%r%"
>> "%r%" echo.
rs-bench.exe diff "ab\%a%\system" "ab\%b%\system" >> "%r%"
>> "%r%" echo.
>> "%r%" echo == 2. game frames without recording: %a% (A) against %b% (B)
call :ab "frames\ab-%a%\off*.json" "frames\ab-%b%\off*.json" "" >> "%r%"
>> "%r%" echo.
>> "%r%" echo == 3. game frames while recording: %a% (A) against %b% (B)
call :ab "frames\ab-%a%\on*.json" "frames\ab-%b%\on*.json" "" >> "%r%"
for %%s in ("%a%" "%b%") do (
  >> "%r%" echo.
  >> "%r%" echo == 4. what recording costs on %%~s: without ^(A^) against with ^(B^) rs-replay, METRICS.md section 4
  call :ab "frames\ab-%%~s\off*.json" "frames\ab-%%~s\on*.json" --replay >> "%r%"
  if exist "ab\%%~s\replay-stop.txt" type "ab\%%~s\replay-stop.txt" >> "%r%"
)
>> "%r%" echo.
>> "%r%" echo == 5. DPC/ISR run times while playing, against Microsoft's 100 us / 25 us limits
for %%s in ("%a%" "%b%") do if exist "ab\%%~s\dpc-game.json" (
  >> "%r%" echo %%~s:
  rs-bench.exe dpc "ab\%%~s\dpc-game.json" >> "%r%"
)
if exist "ab\%a%\dpc-game.json" if exist "ab\%b%\dpc-game.json" rs-bench.exe diff "ab\%a%\dpc-game.json" "ab\%b%\dpc-game.json" >> "%r%"
>> "%r%" echo.
>> "%r%" echo == 6. memory and hard page faults while playing (disk reads that can stall a frame)
for %%s in ("%a%" "%b%") do if exist "ab\%%~s\memory-game.json" (
  >> "%r%" echo %%~s:
  rs-bench.exe memory "ab\%%~s\memory-game.json" >> "%r%"
)
if exist "ab\%a%\memory-game.json" if exist "ab\%b%\memory-game.json" rs-bench.exe diff "ab\%a%\memory-game.json" "ab\%b%\memory-game.json" >> "%r%"
>> "%r%" echo.
>> "%r%" echo == 7. desktop compositor (DWM) while playing (exclusive fullscreen or independent flip leaves the game's frames out of it)
for %%s in ("%a%" "%b%") do if exist "ab\%%~s\dwm-game.json" (
  >> "%r%" echo %%~s:
  rs-bench.exe dwm "ab\%%~s\dwm-game.json" >> "%r%"
)
if exist "ab\%a%\dwm-game.json" if exist "ab\%b%\dwm-game.json" rs-bench.exe diff "ab\%a%\dwm-game.json" "ab\%b%\dwm-game.json" >> "%r%"
>> "%r%" echo.
>> "%r%" echo == 8. in-game targets (METRICS.md section 2): %b% may not page or compose more than %a%
rs-bench.exe game-targets "ab\%a%" "ab\%b%" >> "%r%"
type "%r%"
if exist ab-report.zip del ab-report.zip
set "f="
if exist "frames\ab-%a%\" set "f=%f% frames\ab-%a%"
if exist "frames\ab-%b%\" set "f=%f% frames\ab-%b%"
tar.exe -a -cf ab-report.zip "%r%" "ab\%a%" "ab\%b%" %f% || exit /b 1
echo.
echo done: %~dp0ab-report.zip  (send this file)
exit /b 0

:ab
setlocal enabledelayedexpansion
set "x=" & set "y="
for %%f in ("%~1") do set "x=!x! "%%~f""
for %%f in ("%~2") do set "y=!y! "%%~f""
if not defined x (echo no runs for A: %~1& exit /b 0)
if not defined y (echo no runs for B: %~2& exit /b 0)
rs-bench.exe ab %~3 !x! vs !y!
endlocal
exit /b 0
