@echo off
rem The live comparison (Rrecreate M6.5, step 7): you play the original from power-on in Clockwork's window (the
rem intro, the menus, a new character, into the first dungeon), and rrc follows the play as it goes: the port runs
rem beside it and what differs is said here within a second or two. At the end, the play's census and the port's own
rem input handling checked against it (rrc play, D192, D197). Each play is a new session, named by when it began
rem (sessions\live-YYYYMMDD-HHMM). Close the game's window to stop.
title Arena: the live comparison
cd /d "%~dp0"
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmm"') do set "NAME=live-%%t"
echo Playing as the session %NAME%. Close the game's window to stop.
echo If this window or the machine stops before the end, go on with, in %CD%:
echo   ..\Rrecreate\target\release\rrc.exe play %NAME% --resume
echo.
..\Rrecreate\target\release\rrc.exe play %NAME% %*
echo.
pause
