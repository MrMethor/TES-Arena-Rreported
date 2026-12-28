# Working on the port in a Claude Code cloud session

The person's PC has 8 GB and is in use while the work runs; a cloud session (claude.ai/code: an Ubuntu 24.04 VM, about
4 vCPUs, 16 GB, 30 GB of disk) runs the censuses without taking it (the person, 2026-11-23; Rrecreate D221). This
note is how an agent works there, from the session's start to its end; Rrecreate's playbook says the same in general
("Working in a cloud session"), and `notes/handoff.md` what the last session left.

## What the session needs

- **The repositories attached to the session:** `MrMethor/TES-Arena-Rreported` (this one, public; `tes-arena-port` until
  2026-12-28: a session begun before goes on by that name), `MrMethor/arena-files`
  (private: the person's own copy of the game, CD 1.07 from Steam, as a release asset, never committed anywhere:
  Rrecreate D33, D82) and `MrMethor/Rrecreate` (public, cloned beside the port; attached so toolkit fixes can be
  pushed). The GitHub proxy serves only the repositories attached to the session, and only the person attaches them
  (an agent's own request to attach arena-files was refused, 2026-11-23).
- **GitHub's API:** the proxy refuses GraphQL from every cloud session, attached repositories included (403 "GitHub
  GraphQL is not available from Claude Code sessions"), so `gh release download` and other `gh` commands that use it
  fail; the REST API (`gh api repos/...`) works, and the setup script fetches the game through it. CI runs and other
  GitHub reads go through the session's GitHub tools (`actions_list` on `MrMethor/Rrecreate`, for example).
- **Network:** the environment's default (Limited, package managers allowed) has GitHub, crates.io, the Rust
  toolchain's hosts and Ubuntu's archives. Ghidra comes from GitHub's releases, and those are allowed (2026-11-23:
  github.com sends it to release-assets.githubusercontent.com, which serves it).
- **At the start of every session:** `bash tools/cloud-setup.sh`. It installs the libraries the platform links,
  clones and builds Rrecreate's `rrc` and `clockwork` (release), downloads and checks the game, fetches Ghidra, writes
  `rrc.local.toml`, says which version of the game it found (it must be "CD 1.07 (Steam)") and installs rrc's hooks
  (`rrc hooks`: the commit refused while `rrc check` fails, and `rrc rules` and `rrc status` at each start and after
  each summary). Then `export PATH=../Rrecreate/target/release:$PATH`.

## Starting a session (the person)

Attach the three repositories, and give the session its work and its permissions in the first message. One that
worked (2026-11-24), to adapt:

> Continue the Arena port (TES-Arena-Rreported) with the Rrecreate toolkit in this cloud session.
> 1. Read AGENTS.md, RULES.md, notes/cloud.md and notes/handoff.md, and work by RULES.md and the playbook.
> 2. Run `bash tools/cloud-setup.sh` (it must end with `rrc game` naming "CD 1.07 (Steam)") and put
>    ../Rrecreate/target/release on PATH.
> 3. In TES-Arena-Rreported: `rrc analyze`, `rrc work --run`, then `rrc progress`.
> 4. Work the loop item by item; commit by RULES.md and push it to origin main after each item. A toolkit
>    gap becomes a general feature in Rrecreate with its decision, tests and docs, pushed to main.
> 5. Don't stop to ask; ask only for what is mine (downloads, publishing, deleting, decisions marked "with the
>    person").
> 6. Before you stop for any reason, push both repositories, update notes/handoff.md and report in the hub's terms.

**Branches:** the session's own instructions name a development branch of its own (`claude/...`). The person's rules
here are different: the port to `main` of its `origin`, Rrecreate straight to `main` (RULES.md, Rrecreate's hub
rule 12). The person confirmed them for every cloud session on 2026-11-27: no start message needs to say it again.

## A session's work, step by step (the agent)

1. **Set up:** `bash tools/cloud-setup.sh`, then `export PATH=/home/user/Rrecreate/target/release:$PATH`. Each shell
   command of the session starts a new shell: put the `export` in every command that runs `rrc` (or call
   `../Rrecreate/target/release/rrc`).
2. **Where the work stands:** `rrc rules`, `rrc status` (the session hook runs both), `git pull` in both
   repositories (one writer at a time), then `notes/handoff.md`.
3. **Once per machine** (a new session is an empty machine): `rrc analyze` (42 s), then `rrc work --run`, which
   records every session first (the 107 in 21 minutes) and counts them (16 minutes). `rrc progress` takes 38 minutes;
   run it only when its numbers are wanted.
4. **The loop**, item by item (the playbook's stages 4 to 6):
   - `rrc work` ranks the items; `rrc work take ITEM --question TEXT --route TEXT --other TEXT` opens the card.
   - Read before changing: the analysis (`rrc show ID --c`), the outside sources `rrc` prints, the game's files, then
     runs (`rrc watch`, `rrc peek`, `rrc pass`) to confirm.
   - Change the port. Each bug of the original found on the way is registered at once (`rrc quirk NAME --at ID
     --what TEXT --fix TEXT`) and branched on (`rrc_runtime::keeps`). After a change to the mapping or the knowledge,
     `rrc standalone` writes the port's book again.
   - Check the touched files' formatting alone (never `cargo fmt` over the port: see below), build.
   - Close by the item's own comparison (`rrc compare SESSION --transplant T`, and the sessions it adds), `rrc work
     done`, then commit (the hook runs `rrc check`) and push to `origin master`. No census at the close (Rrecreate
     D245).
   - The census per batch: when `rrc work done` or `rrc status` says `census    due: 5 items since the last`, at a
     roadmap phase's end and before a stage's gate, `rrc work --run --at HEAD` in the background (below); the next item
     goes on meanwhile. Its `new` lines name the commits that reached a session newly differing (D246): take that
     item back first.
5. **A toolkit gap** (the work needs what `rrc`, the runtime or the platform don't have): fixed in `../Rrecreate` as
   a general feature, never an Arena workaround, by Rrecreate's hub (section 8) and its `CLAUDE.md`: the decision
   (`docs/decisions.md`, the next number), the design, the formats or the playbook it changes, the hub's section 5
   (its "decisions to Dn" and a line on what holds), a test of its own. Checks: `cargo fmt --all`, `cargo clippy -p
   CRATE --all-targets -j 2 -- -D warnings` and `cargo test -p CRATE -j 2 --lib` for each crate touched, `cargo test -p
   rrc -j 2 --test hub`, and of `rrc/tests/flow.rs` only the test that runs the part changed (about 4 minutes each;
   never the whole file). Commit, push to `main`, rebuild (`cargo build --release -p rrc -p clockwork`) before the port
   uses it, and look at CI's run after the push (the session's GitHub tools, `MrMethor/Rrecreate`, branch `main`).
6. **Before stopping:** both repositories pushed, `notes/handoff.md` updated (what was done, what is next, what
   waits for the person), `rrc check` passing, and the report (below).

## Long jobs

- **One census at a time;** a census runs its sessions side by side, 3 at once on this VM (Rrecreate D244: the cores
  less one, as free memory allows; `--jobs N` to say otherwise). Measured 2026-11-30: a session counted in 6.7 s and
  compared in 7.7 s on average, against 22 s and 23 s one at a time; a clean census stands for its comparison
  (D243), so `rrc work --run` over the whole scope is about 22 minutes, `--all` about 45.
- **In the background, on a copy:** a batch's census is `rrc work --run --at HEAD > LOG 2>&1` (D247): it counts the last
  commit's code in a copy of the port in the cache (its own build folder; the first build there takes a minute or
  two), so the code may change and commits go on in the working copy while it runs. Commit before starting it: it
  counts HEAD, not what is uncommitted. Wait for its notification, not by sleeping or polling. Its lines: `counted
  NAME`, `kept NAME` (a clean census standing for its comparison), `compared NAME`, `new NAME` (a difference new to it,
  with the commits that reached it), `taken` at the end.
- **A census of the working copy** (`rrc work --run` without `--at`, as at a day's end with `--all`): nothing changes
  the port's code while it runs (`core/`, `Cargo.toml`: "the port's code changed while it ran" stops it). Notes, the
  journal, scripts and CI's files aren't its code (D227). `rrc work --run` records what the knowledge left stale
  itself: never record sessions in a hand-made loop.
- **Other heavy jobs** (a recording, a build, a flow test) aren't run beside a census: the census takes 3 of the 4
  CPUs.

## What a cloud session can't do, and the ways around it

| Can't | Instead |
|---|---|
| Push a tag, make a GitHub release (the git proxy answers 403; making one another way was refused as overriding the person's control, 2026-11-25) | The person pushes the tag (`notes/releases.md`); the agent sends the built files in the chat meanwhile |
| Attach a repository, or reach one not attached | The person attaches it at the session's start |
| `gh` commands that use GraphQL | `gh api repos/...` (REST); the session's GitHub tools for CI, issues, pull requests |
| Show a window or play sound | A virtual display: `xvfb-run -a`, screenshots with `import -window root`, cropped with Python's PIL; "no sound: ..." from the port is expected (no sound device) |
| Run the person's Windows programs | Cross-build for Windows (`notes/releases.md`); the Linux build tries what Windows will do |
| Keep files after the session ends | Commit and push; the VM is reclaimed |
| Download, delete permanently | Ask the person first (RULES.md); move what is to go to the session's scratch folder instead of deleting |

Files meant for the person (a package, a screenshot) are sent in the chat; the person's app opens only files in the
working folder or the session's scratch folder.

## The hooks and the session's reminders

- **The commit hook** runs `rrc check` and refuses the commit while it fails: a book behind the mapping, an item the
  knowledge doesn't hold, or a line of the notes about one of the original's errors with no registered name near it
  (`rrc check` names the line; write the register's name there, or say on that line that it is not a bug or changes
  nothing). An options line with `--fix` and a placeholder was taken for one on 2026-11-25.
- **The session's stop hook** asks, when a turn ends, to commit and push what is changed: do so, except while a census
  of the working copy runs (then right after it); beside a census on a copy (`--at`), at once.
- **After a summary of the context:** `rrc rules` and `rrc status` again (AGENTS.md; the session hook runs them).
- **Commits:** as the person (RULES.md), each message ending with the co-author line and the session's line the
  session gives; no model's name in a commit, a file or a comment.

## Reporting to the person

Plain and factual, without flavour (the person's preference), in Rrecreate's hub's terms: which milestone the work
served, what holds now (with the census's numbers), what is next, and what waits for the person. Say what was checked
and what wasn't (a Windows behaviour seen only on Linux, a test left to CI). A command for the person goes in its own
code block. Ask only for what is theirs; otherwise keep working.

## What it costs

- The setup's first steps on a fresh VM (4 vCPUs, 16 GB, Rust 1.97 in the image), 2026-11-23: the libraries, the
  clone of Rrecreate and the release build of `rrc` and `clockwork` took 130 s together.
- Each new session is a fresh VM: the cache (`~/.cache/rrecreate`) starts empty. Clockwork is deterministic (the same
  bits on every host: Rrecreate's CI on Linux), so the cloud's recordings are the PC's, but they are made again:
  `rrc analyze` once (Ghidra), then `rrc work --run` records every session of the scope (bases first) and counts them,
  under an hour the first time (2026-11-24: 21 minutes to record, 16 to count; 2026-11-27, the 110: the whole setup
  1 min 45 s, `rrc analyze` 36 s, `rrc work --run` 33 minutes, 15 of them recording). Within one session the VM keeps its
  files between pauses: keep one session for a stretch of work rather than starting new ones.
- A fresh VM's first census (2026-12-25) showed why a recording made there must equal the PC's: a census built the
  sessions' folder in the cache from two threads at once (Rrecreate D270, fixed) and left it without six files, and
  every recording of it differed from the committed ones (the end's state hash; `questagamanus`'s original exited at
  tick 40 entering the temple whose level was missing). rrc now uses a built folder once it is whole and says when
  one wasn't (D272). On a new VM, the first recordings' traces should equal the committed hashes (`git diff
  sessions/` shows none for a session whose knowledge didn't change): a trace that differs is a toolkit or folder
  fault before it is anything of the port's.
- The person's plays (`rrc play` in Clockwork's window) stay on the PC: the VM has no window. A play recorded there
  can be followed in the cloud from its recording once pushed with its session.

## The rules that come from the person's PC

`RULES.md` has the person's rules; these are the ones an agent otherwise learns only on the PC:

- Commit as the person (`RULES.md`), push the port to its private `origin`; Rrecreate's changes go to its `main` as
  Rrecreate's `CLAUDE.md` says. A cloud session pushes to Rrecreate only when the person attached it: otherwise a
  toolkit gap is written in the port's notes and left to a session that can.
- Never run `cargo fmt` over the port (about 20 files were never formatted): check a touched file alone
  (`rustfmt --edition 2024 --config-path ../Rrecreate/rustfmt.toml --emit stdout < FILE | diff - FILE`, the
  differences before the change compared with those after), and judge clippy only on changed lines.
- One heavy job at a time (above).
- The game's files and anything made from them (the cache, extracted tables, start folders, the unpacked program) are
  never committed.

## The Windows releases

`notes/releases.md`: the two packages (`arena.exe` alone to play, and the live comparison), what must hold before
one, how it is built here (`bash tools/package-windows.sh`) and checked, and how it is published (a `windows-*` tag,
which the person pushes: this session's git proxy refuses tags).
