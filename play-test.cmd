@echo off
rem Play-tests the Arena port: you play the original in Clockwork's window, from where the cell session ends,
rem and rrc compares the port with your play as it goes (rrc play, Rrecreate D124). Each play is a new session,
rem named by when it began (sessions\play-YYYYMMDD-HHMM). Close the game's window to stop.
cd /d "%~dp0"
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmm"') do set "NAME=play-%%t"
..\Rrecreate\target\release\rrc.exe play %NAME% --from cell --tick 650 %*
echo.
pause
