@echo off
rem WinRust Game: the 4:3 Alt+Tab test on your monitors, in one command. It changes only the desktop size for parts B and C
rem and puts it back at the end (a restart or a monitor replug also puts it back). It does not touch the game.
rem   switchtest [size] [seconds]    defaults: 1280x960, 60 s per part
rem A: control, desktop as it is. B: rs-display set (stretched). C: rs-display set --keep-aspect (4:3 with bars).
rem D (alpha.259): rs-display prepare: the desktop keeps its own size, the game's 4:3 mode is stretched by the GPU.
rem In each part you Alt+Tab out of the game and back 5 times while rs-display watch logs every display change.
rem Film both screens with the phone the whole time: the recording is the acceptance test, the log says why.
rem Writes switch-report.txt (per part: which screen went black, Alt+Tab times) and switch-report.zip (send this).
setlocal
cd /d "%~dp0"
set "size=%~1"
if "%size%"=="" set "size=1280x960"
set "secs=%~2"
if "%secs%"=="" set "secs=60"
set "o=switch"
if not exist "%o%" md "%o%"
rs-display.exe status > "%o%\status-before.txt" || exit /b 1
echo Start the phone recording now: both screens in view, 120 or 240 fps, until the end.
echo In the game: %size%, fullscreen (not borderless), the same refresh rate as the desktop.
echo.
echo A/4 control, desktop as it is: get into the game, come back here and press any key,
echo     then go back in and Alt+Tab out and in 5 times, 3 s apart (%secs% s).
pause > nul
call :watch A
echo B/4 stretched: close the game, then press any key here
pause > nul
call :set B "" || goto back
echo     start the game with the same settings, come back and press any key, then Alt+Tab 5 times (%secs% s)
pause > nul
call :watch B
rs-display.exe restore > nul
echo C/4 4:3 kept with bars: close the game, then press any key here
pause > nul
call :set C --keep-aspect || goto back
echo     start the game with the same settings, come back and press any key, then Alt+Tab 5 times (%secs% s)
pause > nul
call :watch C
rs-display.exe restore > nul
echo D/4 desktop at its own size, game stretched by the GPU: close the game, then press any key here
pause > nul
rs-display.exe try %size% > "%o%\try-D-before.txt" 2>&1
rs-display.exe prepare %size% > "%o%\set-D.txt" 2>&1
type "%o%\set-D.txt"
findstr /b /c:"prepared" "%o%\set-D.txt" > nul || (echo     rs-display prepare failed, stopping here& goto back)
echo     start the game with the same settings, come back and press any key, then Alt+Tab 5 times (%secs% s)
pause > nul
call :watch D
rs-display.exe unprepare > "%o%\unprepare-D.txt" 2>&1
:back
rs-display.exe restore > nul 2>&1
if exist "%LOCALAPPDATA%\WinRust\display-prepared.txt" rs-display.exe unprepare > nul 2>&1
rs-display.exe status > "%o%\status-after.txt"
set "same=no"
fc "%o%\status-before.txt" "%o%\status-after.txt" > nul && set "same=yes"
set "r=switch-report.txt"
> "%r%" echo WinRust 4:3 Alt+Tab test at %size%: A control, B stretched, C 4:3 kept with bars, D desktop kept, game stretched
rs-display.exe --version >> "%r%"
for %%p in (A B C D) do if exist "%o%\watch-%%p.txt" (
  >> "%r%" echo.
  >> "%r%" echo == %%p
  if exist "%o%\set-%%p.txt" findstr /b /c:"primary desktop" /c:"prepared" "%o%\set-%%p.txt" >> "%r%"
  findstr /c:"went black" /c:"program switch" /c:"Alt+Tab: " /c:"second screen" /c:"picture after Alt+Tab" "%o%\watch-%%p.txt" >> "%r%"
)
>> "%r%" echo.
>> "%r%" echo display configuration back as before: %same%
type "%r%"
if exist switch-report.zip del switch-report.zip
tar.exe -a -cf switch-report.zip "%r%" "%o%" || exit /b 1
echo.
echo done: %~dp0switch-report.zip  (send it with the phone recording)
if "%same%"=="no" (echo the displays differ from the start: run rs-display restore, or restart& exit /b 1)
exit /b 0

:set
rs-display.exe set %size% %~2 > "%o%\set-%1.txt" 2>&1
type "%o%\set-%1.txt"
findstr /b /c:"primary desktop" "%o%\set-%1.txt" > nul || (echo     rs-display set failed, stopping here& exit /b 1)
exit /b 0

:watch
echo     watching the displays for %secs% s
rs-display.exe watch --secs %secs% > "%o%\watch-%1.txt"
echo     %1 done
exit /b 0
