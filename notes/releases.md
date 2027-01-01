# The releases

How the port is given to the person: two Windows x64 packages, built by one script (`tools/package-windows.sh`) and
published by one workflow (`.github/workflows/windows-release.yml`). Rrecreate's playbook says the same in general
("Giving the person the port"); this note is Arena's.

## The two packages

| Package | What it is for | What it holds |
|---|---|---|
| `Arena-Rreported-NAME.zip` | Playing the port | `arena.exe`, `README.txt`, `licences\` |
| `arena-live-REV-windows-x64.zip` | The live comparison (Rrecreate M6.5): the person plays the original, the port is followed beside it | `bin\` (arena.exe, rrc.exe, clockwork.exe), `port\` (the port's books), `Live test (M6.5).bat`, `Resume a live test.bat`, `README.txt`, `licences\` |

`NAME` is the release's, given to the script (`"Alpha 2"`: `Arena-Rreported-Alpha-2.zip`), or this port's short commit; `README.txt`
in it says both commits. `REV` is this port's short commit and Rrecreate's: `e9b9cfa-rrecreate-ffbd1da`.

### The port to play: `arena.exe` alone (Rrecreate D226, the person's)

"A port means a standalone program that runs the Rust code and reads the assets from the original" (the person,
2026-11-25). Nothing goes beside it: no rrc, no Clockwork, no scripts, no start folder. Started with no arguments it:

1. finds the game's folder: `--game DIR`; else the one kept in `arena.toml` beside it; else its own folder or the
   current one; else Steam's libraries (the registry's SteamPath and InstallPath, the default Program Files folders,
   each library in `steamapps/libraryfolders.vdf`, two levels under `steamapps/common`); else it asks once on its
   console. The folder found is written to `arena.toml` (delete it to choose again);
2. checks the folder's ACD.EXE by its SHA-256 against the versions in `standalone.json` (CD 1.07, Steam's): another
   version is refused, never guessed;
3. unpacks ACD.EXE itself (the runtime's PKLITE 1.12 decompressor; its image is Clockwork's byte for byte);
4. starts from power-on: `Arena::start()` with the program's initial data read from the image by `standalone.json`
   (260 fields), the start-up's inputs in the image (the timer's count, the keyboard's arrays), and from the host the
   rest (`Live::power_on`: the mouse driver as a reset leaves it, the command line from the book's arguments, Steam's
   sound options `-Ssbpdig.adv ... -DMAM1`, the BIOS clock from the time of day);
5. plays in a window with sound; the games saved go to `saves\` beside it, never the game's folder.

What goes wrong stays on its console until Enter (a panic too). Options: `arena.exe play [--game DIR] [--no-sound |
--sound-buffer FRAMES] [--fix NAME]... [--settings FILE] [--loads] [--ips N]` (`NAME`: a switch in `quirks.toml`;
`--loads`: the loads take their time too, as on a PC of `N` instructions a second; without it the port plays at full
speed, by the game's own waits alone, Rrecreate D276, D279), `arena.exe play --actions`.

### The live comparison

`Live test (M6.5).bat` finds the game (Steam's registry record of app 1812290, Steam's folder, its default; else
asks), checks it with `rrc game` (kept in `port\rrc.local.toml`), then runs `rrc play live-YYYYMMDD-HHMM --ips
16000000`: the original in Clockwork's window, the port followed beside it, what differs said on the console. rrc
gives the port the program unpacked by Clockwork, cached once (Rrecreate D224); neither Rust nor Ghidra is needed.
`port\rrc.toml`'s port command is rewritten from `cargo run ...` to `arena-core.exe`, the core alone (the script refuses if that line
changed). `Resume a live test.bat NAME` goes on with a play cut short (`rrc play NAME --resume`).

**A play comes back as evidence:** the person copies `port\sessions\live-....session` and `.toml` into this
repository's `sessions\`, commits and pushes them; the cloud session follows the play again and works from it.

## Before a release

- **The name and the icon** (the person's, 2027-01-01; Rrecreate D322, D326): "The Elder Scrolls I: Arena" in the window's bar and under the app's icon; the icon is the
  one Steam shows for the game (the warrior in the horned helmet; not ARENA.ICO of the game's folder, another of the painting's figures). `tools/game-icon.sh` gives it to the
  packing scripts, made once on a machine by `tools/steam-icon.py` from Steam's own pictures (`~/.rrecreate/arena-steam.ico`; the host
  `shared.akamai.steamstatic.com` has to be allowed). It is in the releases at the person's word and never in the repository. A build without it (`cargo build`) has no icon.
- **The code is committed:** the script refuses changes in `core`, `mods`, `app`, `Cargo.toml`, `Cargo.lock`, `standalone.json` or
  `quirks.toml` (a release is of a commit).
- **The book is current:** after a change to the mapping or the knowledge, `rrc standalone` writes `standalone.json`
  again; `rrc check` (and so the commit hook) refuses it behind. A stale book starts the port with the wrong initial
  data without saying so.
- **What changed was compared and played:** the sessions the changes reach (`rrc unrun --at`), whole, and
  `--played --fast`; `cellfast` played (Rrecreate D279); the program itself in a window, each control of the screens that
  changed clicked and held (the playbook's "Pitfalls of a port as it is played").
- **The mods were played:** `rrc mods` (each switched on and off over and over in the core sessions), and one switched in the
  window by F12 (Rrecreate D303).
- **The release comes before the census, each time** (the person, 2026-12-25; `RULES.md`): build it, check it, give it,
  saying the census is still to run; then `rrc work --run --at HEAD`. What that finds goes into the next.
- **Rrecreate's `main` is pushed:** the live package's rrc and Clockwork, and the runtime both are built on, come from
  Rrecreate beside the port (the workflow clones its `main`).
- **Nothing of the game:** no game file and nothing extracted from it (Rrecreate D33, D82): no `.rrc\`, no start
  folder, no unpacked program, no cache. `standalone.json` holds names, offsets, types, the program's hash and the
  arguments only; `port\` is `git archive` of committed books.
- **Licences:** Rrecreate's MIT (the runtime and the platform in arena.exe, rrc), Nuked OPL3's LGPL 2.1 or later
  (the OPL3 in arena.exe; its licence copied from the crate), and in the live package Clockwork's GPL 2.0.

## Building one

In a cloud session (`notes/cloud.md`), once: `rustup target add x86_64-pc-windows-gnu` and `apt-get install
gcc-mingw-w64-x86-64 zip` (downloads: asked for first). Then `bash tools/package-windows.sh`: both zips in `dist/`
(git-ignored), about 40 seconds with the builds warm.

Checks before giving one:

- `unzip -l` it: the play package is the five files above, nothing more.
- `x86_64-w64-mingw32-objdump -p arena.exe | grep 'DLL Name'`: Windows' own DLLs only (DSOUND, GDI32, KERNEL32,
  USER32, ...).
- The sound (Rrecreate D327): `arena-stutter.txt` beside the program says what it goes out by (`sound by WASAPI`, `PulseAudio`, `ALSA`), when it ended and why there is
  none: the first thing to ask for where a player hears nothing. Here, over PipeWire with a null sink (`parec -d out.monitor` to hear it): stop the server as the
  program plays and start it again, start the program without one, and under Wine make another device the default
  (`HKCU\Software\Wine\Drivers\winepulse.drv`, `DefaultOutput`). Wine 9 finds its devices once: a program started without any stays silent there.
- The standalone start on Linux, as on 2026-11-25: copy `target/release/arena` into an empty folder, run it under
  `xvfb-run` with the game's folder on its standard input (it asks, then writes `arena.toml`), take screenshots with
  `import -window root` after 6, 14 and 30 seconds: the intro's quote and the story's scroll.

The session gives the zip to the person directly (the file sent in the chat).

## Publishing one

A GitHub release of this (private) repository: a pushed tag `windows-*` starts the workflow, which builds both
packages from source on Ubuntu (Rrecreate's `main` cloned beside) and makes the release with both zips and notes.
The cloud session's git proxy refuses pushing a tag (HTTP 403), and making the release from the session another way
is not allowed: **the person pushes the tag** from their machine:

```bash
git fetch origin
git tag windows-YYYY-MM-DD origin/master
git push origin windows-YYYY-MM-DD
```

Run by hand (Actions, "Windows release", with a Rrecreate commit or branch), the workflow keeps the zips with the
run instead of making a release. The repository and its releases stay private (RULES.md).

## Known limits

- Finding Steam on Windows (the registry, `libraryfolders.vdf`) was checked by reading only; on Linux the search and
  the question were run.
- `arena.exe` is a console program: its console opens beside the game's window (it asks there, and keeps errors).
- `arena.toml` and `saves\` are written beside `arena.exe`: unzip it where the person can write (not Program Files).
- The play package plays as far as the port goes (Rrecreate's hub, section 5; `rrc status`); where the port has
  nothing yet, it says so on its console (`unported`).

## How it came to this (2026-11-25)

The first play package ran the port through `rrc start` from a script ("Play Arena.bat") and recorded the session
`cell` first, minutes, only for its start-up's inputs. The person asked why a port records anything: D225 made the
start from power-on need no recording. The person then said what a port is, a standalone program reading the
original's files: D226 made the port unpack the program and start from its book itself, and the play package became
`arena.exe` alone.

## The Linux program

`Arena-Rreported-NAME-linux-x64.tar.gz` (Rrecreate D325), built by `tools/package-linux.sh` on Ubuntu 24.04: `arena` alone, as the Windows zip, with its licences and a
README. It needs glibc 2.34 (Ubuntu 22.04, Debian 12, Fedora 35, SteamOS 3 or later), ALSA's library (its sound goes to PulseAudio or PipeWire, by `libpulse-simple`, and to ALSA without one) and an X server (Xwayland on a Wayland desktop); the script refuses a
program that needs more. Tried under a window manager on a display of two monitors: the whole of the first, a window, the keys by their places under a French layout, the
wheel, the sound, a start with no terminal (the folder asked by `zenity` or `kdialog`), and with Ubuntu 22.04's own libraries. To try that again: its `ubuntu-base`
archive's `ld-linux-x86-64.so.2 --library-path ... ./arena`. Not tried: a graphical desktop on a real PC, and a Steam Deck.

## The Android app

`Arena-Rreported-NAME.apk` (Rrecreate D318), built by `tools/package-android.sh`, whose head says what it needs: Google's NDK (from
`dl.google.com`, which the environment has to allow) and Ubuntu's packages. For phones of 64 bits with Android 8.1 or later. It begins by asking for
the folder with the player's own copy of the game (the one with `ACD.EXE`, or one above it) and copies it into the app's own; the settings,
the saves, `log.txt`, `arena-stutter.txt` and a fault's `arena-crash` are in `Android/data/rrecreate.arena/files` on the phone. Nothing of
the game is in the app.

- **The key it is signed with** decides whether a phone takes the next one as an update: another key's has to be put on after the first is
  taken off, its saves with it. The test builds' key is this machine's (`~/.rrecreate/android-test.keystore`), made anew where it is missing;
  a release's is the person's to keep (`RRC_KEYSTORE`), never committed.
- **To try it here:** an emulator of Android without the machine's help takes 7 GB of disk and 2 minutes to begin
  (`ANDROID_I_WANT_MY_TCG=yes`, `-accel off -gpu swiftshader_indirect`), and `ABIS="aarch64-linux-android x86_64-linux-android"` builds for it. Touches
  go in by its console (`event mouse X Y 0 1`), at once; `adb shell input` takes seconds each. Its sound isn't heard here:
  `dumpsys media.audio_flinger` has its strength ("Signal power history"). It says nothing of a phone's pace.
