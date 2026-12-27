#!/usr/bin/env bash
# Builds the port's two Windows releases on a Linux machine (a cloud session: notes/cloud.md), into dist/:
#
#   arena-port-REV-windows-x64.zip  the port to play: arena.exe alone (Rrecreate D226), which finds the game, unpacks
#                                   its program and plays from power-on in a window with sound; and
#                                   arena-settings.exe, the display's settings and the bugs' switches (Rrecreate D284).
#   arena-live-REV-windows-x64.zip  the live comparison (Rrecreate M6.5): "Live test (M6.5).bat" plays the original
#                                   in Clockwork's window and follows the port alongside, as play-live.cmd does.
#
# The live one holds bin\ (arena-core.exe, the port's core alone, Rrecreate D303; rrc.exe; clockwork.exe) and port\ (the
# port's books, its rrc.toml running bin\arena-core.exe), so neither Rust nor Ghidra is needed: rrc gives the port the game's program as Clockwork
# unpacks it (Rrecreate D224). REV is this port's commit and Rrecreate's. Nothing of the game is in either (D33, D82):
# all of it is read from the person's own copy on their machine.
#
# Needs the x86_64-pc-windows-gnu target (rustup target add x86_64-pc-windows-gnu), MinGW (apt-get install
# gcc-mingw-w64-x86-64) and zip; Rrecreate beside the port.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
rrecreate="$(dirname "$here")/Rrecreate"
target=x86_64-pc-windows-gnu
dist="$here/dist"
say() { printf '%-10s%s\n' "$1" "$2"; }

if [ -n "$(git -C "$here" status --porcelain -- core mods app Cargo.toml Cargo.lock standalone.json quirks.toml)" ]; then
  say "refused" "the port's code has changes not committed: a release is of a commit"
  exit 1
fi
port_rev="$(git -C "$here" rev-parse --short HEAD)"
rrecreate_rev="$(git -C "$rrecreate" rev-parse --short HEAD)"
rev="$port_rev-rrecreate-$rrecreate_rev"

(cd "$rrecreate" && cargo build --release --target "$target" -p rrc -p clockwork -p rrc-settings --quiet)
(cd "$here" && cargo build --release --target "$target" -p arena-port -p arena-core --quiet)
bin_rr="$rrecreate/target/$target/release"
bin_port="$here/target/$target/release"
say "built" "rrc.exe, clockwork.exe, arena-settings.exe ($rrecreate_rev), arena.exe, arena-core.exe ($port_rev)"
# The OPL3 emulator arena.exe links (Nuked OPL3 in Rust, LGPL): its licence goes with it.
opl="$(cd "$here" && cargo metadata --format-version 1 --quiet | python3 -c '
import json, os, sys
m = json.load(sys.stdin)
print(next(os.path.dirname(p["manifest_path"]) for p in m["packages"] if p["name"] == "nuked-opl3"))')"
# What arena-settings.exe links: each crate and its licence, and its fonts' licences.
settings_crates() {
  (cd "$rrecreate" && cargo tree -p rrc-settings --target "$target" -e normal --prefix none -f '{p} {l}' --quiet) \
    | sed 's/ (\*)$//; s/ (\/[^)]*)//; s/ (proc-macro)//' | sort -u
}
fonts="$(cd "$rrecreate" && cargo metadata --format-version 1 --quiet | python3 -c '
import json, os, sys
m = json.load(sys.stdin)
print(next(os.path.dirname(p["manifest_path"]) for p in m["packages"] if p["name"] == "epaint_default_fonts"))')/fonts"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

# Windows text: CRLF line ends for what cmd.exe and Notepad read.
crlf() { sed 's/$/\r/' "$1" > "$2"; }

# What the live comparison holds: bin\, port\ and the licences.
kit() {
  local into="$1"
  mkdir -p "$into/bin" "$into/port" "$into/licences"
  cp "$bin_rr/rrc.exe" "$bin_rr/clockwork.exe" "$bin_port/arena-core.exe" "$into/bin/"
  git -C "$here" archive HEAD -- rrc.toml mapping.toml quirks.toml suspects.toml sources.toml knowledge sessions \
    notes RULES.md AGENTS.md .gitattributes .gitignore | tar -x -C "$into/port"
  # The port's command: the built arena-core.exe beside rrc.exe (found there, and on PATH), not cargo. Its mods aren't here.
  local cargo='^command = \["cargo", "run", "--quiet", "--release", "-p", "arena-core", "--"\]$'
  grep -q "$cargo" "$into/port/rrc.toml" || {
    say "refused" "rrc.toml's [port] command isn't the one this script rewrites"
    exit 1
  }
  sed -i "s/$cargo/command = [\"arena-core.exe\"]/; /^app = /d" "$into/port/rrc.toml"
  cp "$rrecreate/clockwork/LICENSE" "$into/licences/clockwork-GPL-2.0.txt"
  cp "$rrecreate/LICENSE" "$into/licences/rrecreate-MIT.txt"
  cp "$opl/LICENSE" "$into/licences/nuked-opl3-LGPL-2.1.txt"
  printf '%s\n' \
    "bin\\clockwork.exe is Clockwork, Rrecreate's emulator, under the GNU GPL version 2 (clockwork-GPL-2.0.txt)." \
    "Its source: https://github.com/MrMethor/Rrecreate (clockwork/), commit $rrecreate_rev; what came from other" \
    "emulators is listed in that repository's THIRD_PARTY.md. rrc.exe, and the runtime arena-core.exe is built on, are" \
    "MIT (rrecreate-MIT.txt); its OPL3 sound is Nuked OPL3 in Rust, LGPL 2.1 or later (nuked-opl3-LGPL-2.1.txt)." \
    > "$work/notice.txt"
  crlf "$work/notice.txt" "$into/licences/README.txt"
}

# The game's folder, found where Steam put it or asked, and checked by rrc game (kept in port\rrc.local.toml): the
# live comparison's shortcuts' start.
cat > "$work/game.bat" <<'EOF'
cd /d "%~dp0port"
set "PATH=%~dp0bin;%PATH%"
set "RRC_CLOCKWORK=%~dp0bin\clockwork.exe"
rem rrc game keeps the game's folder in port\rrc.local.toml: delete it to choose again.
if exist "rrc.local.toml" goto ready
goto search
rem The first of the folders given (quoted) that holds ACD.EXE.
:try
if defined GAME exit /b 0
if "%~1"=="" exit /b 0
if exist "%~1\ACD.EXE" set "GAME=%~1"
exit /b 0
:search
rem Your copy where Steam put it: Steam's record of Arena's install (app 1812290), Steam's own folder, its default.
set "GAME="
set "ARENA=steamapps\common\The Elder Scrolls Arena\ARENA"
set "FOUND="
for /f "tokens=2,*" %%a in ('reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 1812290" /v InstallLocation 2^>nul ^| find "InstallLocation"') do set "FOUND=%%b"
if defined FOUND call :try "%FOUND%\ARENA"
set "FOUND="
for /f "tokens=2,*" %%a in ('reg query "HKCU\Software\Valve\Steam" /v SteamPath 2^>nul ^| find "SteamPath"') do set "FOUND=%%b"
if defined FOUND set "FOUND=%FOUND:/=\%"
if defined FOUND call :try "%FOUND%\%ARENA%"
call :try "%ProgramFiles(x86)%\Steam\%ARENA%"
call :try "%ProgramFiles%\Steam\%ARENA%"
if not defined GAME goto ask
echo Your copy of Arena: %GAME%
goto found
:ask
echo Where is your copy of Arena: the folder with ACD.EXE? For Steam's:
echo   C:\Program Files (x86)\Steam\steamapps\common\The Elder Scrolls Arena\ARENA
set "GAME="
set /p "GAME=Folder: "
if not defined GAME goto ask
rem A path pasted with its quotes.
set "GAME=%GAME:"=%"
if exist "%GAME%\ACD.EXE" goto found
echo There is no ACD.EXE in "%GAME%".
goto ask
:found
rrc game "%GAME%"
if not errorlevel 1 goto ready
echo That copy isn't one rrc knows (the port is of CD 1.07, Steam's): choose another.
goto ask
:ready
EOF

# 1. The port to play (Rrecreate D226): arena.exe alone. Started, it finds the game where Steam put it or asks once,
# unpacks its program and plays from power-on; nothing beside it is needed, and it makes only arena.toml (the game's
# folder, and what arena-settings.exe sets) and saves\ beside itself.
one="$work/arena-port-$rev"
mkdir -p "$one/licences"
cp "$bin_port/arena.exe" "$one/"
cp "$bin_rr/rrc-settings.exe" "$one/arena-settings.exe"
settings_crates > "$work/crates.txt"
crlf "$work/crates.txt" "$one/licences/arena-settings-crates.txt"
for licence in "$fonts"/*.txt; do crlf "$licence" "$one/licences/arena-settings-fonts-$(basename "$licence")"; done
cp "$rrecreate/LICENSE" "$one/licences/rrecreate-MIT.txt"
cp "$opl/LICENSE" "$one/licences/nuked-opl3-LGPL-2.1.txt"
printf '%s\n' \
  "arena.exe is built on Rrecreate's runtime and platform, MIT (rrecreate-MIT.txt):" \
  "https://github.com/MrMethor/Rrecreate, commit $rrecreate_rev. Its OPL3 sound is Nuked OPL3 in Rust," \
  "nuked-opl3 0.1, LGPL 2.1 or later (nuked-opl3-LGPL-2.1.txt): https://github.com/tgies/nuked-opl3-rs." \
  "arena-settings.exe is Rrecreate's too, built on egui; arena-settings-crates.txt has what it links, each with its" \
  "licence, and arena-settings-fonts-*.txt its fonts'." \
  > "$work/notice1.txt"
crlf "$work/notice1.txt" "$one/licences/README.txt"
printf '%s\n' \
  "The Elder Scrolls: Arena, ported (arena-port $port_rev, Rrecreate $rrecreate_rev), for Windows x64." \
  "" \
  "arena.exe            the game" \
  "arena-settings.exe   fullscreen, resolution, the picture's shape, mods, the original's bugs (F12 opens it in the game)" \
  "" \
  "It needs your copy of Arena (CD 1.07, as on Steam) and asks for its folder once if it can't find it. Your saves" \
  "are in saves\\, your settings in arena.toml: delete it to start over." \
  "" \
  "More options: arena.exe play [--game DIR] [--no-sound | --sound-buffer FRAMES] [--fix QUIRK]... [--mod MOD]... [--loads]" \
  "[--ips N] [--controls FILE]; arena.exe play --actions lists the actions for a controls file." \
  > "$work/readme1.txt"
crlf "$work/readme1.txt" "$one/README.txt"
rm -f "$dist/arena-port-$rev-windows-x64.zip"
(cd "$work" && zip -q -r -X "$dist/arena-port-$rev-windows-x64.zip" "arena-port-$rev")
say "release" "$dist/arena-port-$rev-windows-x64.zip"

# 2. The live comparison.
two="$work/arena-live-$rev"
kit "$two"
{
  cat <<'EOF'
@echo off
rem The live comparison (Rrecreate M6.5): you play the original from power-on in Clockwork's window, and rrc follows the
rem play as it goes: the port runs beside it and what differs is said here within a second or two. At the end, the
rem play's census and the port's own input handling checked against it (rrc play, D192, D197). Each play is a new
rem session, named by when it began (port\sessions\live-YYYYMMDD-HHMM). Close the game's window to stop.
setlocal
title Arena: the live comparison
rem The emulated PC's instructions a second (Rrecreate D203): the game's frames a second follow it. 8000000 is
rem Clockwork's default; past about 14000000 the comparison falls behind the play (it says so, and catches up after).
set "IPS=16000000"
EOF
  cat "$work/game.bat"
  cat <<'EOF'
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmm"') do set "NAME=live-%%t"
echo Playing as the session %NAME%, on a PC of %IPS% instructions a second. Close the game's window to stop.
echo If this window or the machine stops before the end, go on with: "Resume a live test.bat" %NAME%
echo.
rrc play %NAME% --ips %IPS% %*
echo.
echo The play: port\sessions\%NAME%.*; its census and log: port\.rrc\play\%NAME%\.
pause
exit /b 0
:failed
echo.
pause
exit /b 1
EOF
} > "$work/live.bat"
crlf "$work/live.bat" "$two/Live test (M6.5).bat"
cat > "$work/resume.bat" <<'EOF'
@echo off
rem Follows a live test cut short to its end again (rrc play NAME --resume): "Resume a live test.bat" live-YYYYMMDD-HHMM
setlocal
title Arena: the live comparison, resumed
if not "%~1"=="" goto named
echo Name the play: "Resume a live test.bat" live-YYYYMMDD-HHMM (port\sessions has them).
pause
exit /b 1
:named
cd /d "%~dp0port"
set "PATH=%~dp0bin;%PATH%"
set "RRC_CLOCKWORK=%~dp0bin\clockwork.exe"
rrc play %* --resume
echo.
pause
EOF
crlf "$work/resume.bat" "$two/Resume a live test.bat"
cat > "$work/readme2.txt" <<EOF
The live comparison of the Arena port (Rrecreate M6.5), for Windows x64: arena-port $port_rev, Rrecreate $rrecreate_rev.

Run "Live test (M6.5).bat". You play the original from power-on in Clockwork's window; rrc follows the play as it
goes, runs the port beside it and says in the console what differs, within a second or two. Close the game's window
to stop: the play's census and the port's input handling are judged at the end.

The first time it finds your copy of the game where Steam put it, else asks (the folder with ACD.EXE; Steam's is
C:\\Program Files (x86)\\Steam\\steamapps\\common\\The Elder Scrolls Arena\\ARENA) and checks it is the CD 1.07
version (rrc game, kept in port\\rrc.local.toml: delete it to choose again). rrc unpacks its ACD.EXE once with
Clockwork for the port, which reads the original program's tables (in rrc's cache, %USERPROFILE%\\.cache\\rrecreate).
Neither Rust nor Ghidra is needed: bin\\ has rrc.exe, clockwork.exe and the port's core, arena-core.exe; port\\ has the
port's books (its mapping, knowledge, sessions and quirks), its rrc.toml running bin\\arena-core.exe.

Each play is a new session, port\\sessions\\live-YYYYMMDD-HHMM.session and .toml, with its census and follow.log in
port\\.rrc\\play\\NAME\\. A play is evidence (the playbook's rules 15 to 17): copy those two session files into the
port's repository (sessions\\), commit and push them, so the cloud session can follow the play again and work from
it. A play cut short: "Resume a live test.bat" NAME. More options after the .bat's name: --ips N (the emulated PC's
instructions a second, 16000000 here), --sound-buffer FRAMES; from a session's tick: --from SESSION --tick N (it
records that session once first, minutes).

Nothing of the game is in this package: everything reads your copy.
EOF
crlf "$work/readme2.txt" "$two/README.txt"
rm -f "$dist/arena-live-$rev-windows-x64.zip"
(cd "$work" && zip -q -r -X "$dist/arena-live-$rev-windows-x64.zip" "arena-live-$rev")
say "release" "$dist/arena-live-$rev-windows-x64.zip"
