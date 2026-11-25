# Working on the port in a Claude Code cloud session

The person's PC has 8 GB and is in use while the work runs; a cloud session (claude.ai/code: an Ubuntu 24.04 VM, about
4 vCPUs, 16 GB, 30 GB of disk) runs the censuses without taking it (the person, 2026-11-23).

## What the session needs

- **The repositories attached to the session:** `MrMethor/arena-port` (this one, private) and `MrMethor/arena-files`
  (private: the person's own copy of the game, CD 1.07 from Steam, as a release asset, never committed anywhere:
  Rrecreate D33, D82). The GitHub proxy serves only the repositories attached to the session: the person attaches
  arena-files when starting it (an agent's own request to attach it was refused, 2026-11-23). Rrecreate is public and
  is cloned beside the port.
- **GitHub's API:** the proxy refuses GraphQL from every cloud session, attached repositories included (403 "GitHub
  GraphQL is not available from Claude Code sessions"), so `gh release download` and other `gh` commands that use it
  fail; the REST API (`gh api repos/...`) works, and the setup script fetches the game through it.
- **Network:** the environment's default (Limited, package managers allowed) has GitHub, crates.io, the Rust
  toolchain's hosts and Ubuntu's archives. Ghidra comes from GitHub's releases, and those are allowed (2026-11-23:
  github.com sends it to release-assets.githubusercontent.com, which serves it).
- **At the start of every session:** `bash tools/cloud-setup.sh`. It installs the libraries the platform links,
  clones and builds Rrecreate's `rrc` and `clockwork` (release), downloads and checks the game, fetches Ghidra, writes
  `rrc.local.toml` and says which version of the game it found (it must be "CD 1.07 (Steam)"). Then
  `export PATH=../Rrecreate/target/release:$PATH`.

## What it costs

- The setup's first steps on a fresh VM (4 vCPUs, 16 GB, Rust 1.97 in the image), 2026-11-23: the libraries, the
  clone of Rrecreate and the release build of `rrc` and `clockwork` took 130 s together.
- Each new session is a fresh VM: the cache (`~/.cache/rrecreate`) starts empty. Clockwork is deterministic (the same
  bits on every host: Rrecreate's CI on Linux), so the cloud's recordings are the PC's, but they are made again:
  `rrc analyze` once (Ghidra), then `rrc work --run` records every session of the scope (bases first) and counts them,
  an hour or two the first time. Within one session the VM keeps its files between pauses: keep one session for a
  stretch of work rather than starting new ones.
- The person's plays (`rrc play` in Clockwork's window) stay on the PC: the VM has no window. A play recorded there
  can be followed in the cloud from its recording once pushed with its session.

## The rules that come from the person's PC

`RULES.md` has the person's rules; these are the ones an agent otherwise learns only on the PC:

- Commit as the person (`RULES.md`), push the port to its private `origin`; Rrecreate's changes go to its `main` as
  Rrecreate's `CLAUDE.md` says. A cloud session can't push to Rrecreate unless the person attached it: if a toolkit
  gap needs fixing, say so in the port's notes and leave it to a session that can.
- Never run `cargo fmt` over the port (about 20 files were never formatted): check a touched file alone
  (`rustfmt --edition 2024 --config-path ../Rrecreate/rustfmt.toml --emit stdout < FILE | diff - FILE`), and judge
  clippy only on changed lines.
- One heavy job at a time (a recording, a census, a build, a test run). `rrc work --run` records what the knowledge
  left stale itself: never record sessions in a hand-made loop.
- The game's files and anything made from them (the cache, extracted tables) are never committed.

## The Windows releases

`bash tools/package-windows.sh` (after `rustup target add x86_64-pc-windows-gnu` and `apt-get install
gcc-mingw-w64-x86-64 zip`: downloads, asked for first) builds into `dist/` (git-ignored) the port's two Windows
packages of the commits as they are. `arena-port-...zip` is the port to play: `arena.exe` alone, with a README and
the licences (Rrecreate D226, the person's: a port is the program alone, reading the game's files). Started, it finds
the game where Steam put it (or asks once, kept in `arena.toml` beside it), checks ACD.EXE is CD 1.07's, unpacks it
itself and plays from power-on by its book, `standalone.json` (`rrc standalone` writes it again when the mapping
changes; `rrc check` refuses it behind). `arena-live-...zip` is the live comparison ("Live test (M6.5).bat", as
`play-live.cmd`): `bin\` (arena.exe, rrc.exe, clockwork.exe) and `port\` (the port's books, its `rrc.toml` running
`bin\arena.exe`), with neither Rust nor Ghidra needed (Rrecreate D224). Nothing of the game is in either. A play
recorded with the live package is in its `port\sessions\`: copy it into this repository's `sessions\` and push it.

A release on GitHub: push a tag `windows-*` (`git tag windows-YYYY-MM-DD && git push origin windows-YYYY-MM-DD`);
`.github/workflows/windows-release.yml` builds both packages from source with this script (Rrecreate's `main`
cloned beside) and publishes them as that tag's release. Run by hand (workflow_dispatch, a Rrecreate commit to
choose), it keeps them with the run instead.
