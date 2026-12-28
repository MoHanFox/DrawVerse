@echo off
setlocal
set "DV_AIRBRUSH_DEMO=1"
set "DV_STROKE_LATENCY=1"
set "DV_RAW_MOUSE=0"
set "report=%TEMP%\DrawVerse-Airbrush-%RANDOM%-%RANDOM%.json"
set "app=%~dp0..\build\bin\Release\drawverse.exe"
echo Engine demo - 2000px airbrush - 10 rounds
echo Report: "%report%"
if not exist "%app%" goto failed
start "" /wait "%app%" --benchmark "%report%"
if not exist "%report%" goto failed
type "%report%"
pause
exit /b
:failed
echo Demo stopped without a report. Check the Release build.
pause
exit /b 1
