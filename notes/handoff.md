# Handoff: continuing the Arena port and the toolkit (2026-10-28)

What another agent needs to pick this up. The details of what Arena does are in `state.md` (same folder);
this file says where things are, how to work, what holds, and what is next.

## The goal, and what this repository is for

- The goal is **the toolkit**, Rrecreate (`C:\Users\me\Documents\Codes\Rrecreate`, GitHub
  `MrMethor/Rrecreate`): `rrc`, the Clockwork emulator and the `runtime` crate, which port DOS games without a
  source release by comparing a native port with the original tick by tick. Arena is only its test game
  (decisions D65, D70, D71). Every gap Arena shows is fixed **in the toolkit, as a general feature** (with a
  decision in `docs/decisions.md`, tests and docs), never as an Arena-only trick.
- Plan (DESIGN.md §12, D71): M4 a real game's logic (now) → M5 its data and assets → M6 faithful and
  playable (the renderer) → M7 modern mode → M8 32-bit games → M9 a blind acceptance port.
- This repository (`arena-port`) is the Arena port and its knowledge. It is **local only: no remote, never
  add one**.

## Rules the person set (keep them)

- Rrecreate: commit and push straight to `main` after each major feature, no PRs, no asking. arena-port:
  commit locally.
- Commit identity: `git -c user.name="Jakub Rosa" -c user.email="77550993+MrMethor@users.noreply.github.com" commit ...`; end
  messages with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Never commit game files or anything extracted from them (tables included: the port reads them from the
  person's copy, D82). Never delete things permanently; the person deletes. Ask before downloading.
- Recreate and tesa-decomp are disregarded (D66, D69): don't read or use them.
- How to work (`docs/porting.md`, "How to work", D77): the analysis first (decompiled code shows how it
  works, not how it runs), outside sources expected but not relied on, the game's files, then runs to
  confirm. Don't play the game to find things; use the whole toolkit.
- Fidelity first: as identical as possible, quirks and bugs included (named in comments and notes).
- Clockwork stays deterministic. Keep working through the plan without stopping to ask; report what holds.

## Setup on this machine

- Game: `C:\Program Files (x86)\Steam\steamapps\common\The Elder Scrolls Arena\ARENA` (`rrc.local.toml`).
  Program `ACD.EXE` (PKLITE-packed; Clockwork unpacks it). Data segment DS = 3BA0h: name data by its DS
  offset, as the code has it (`rrc data DS:7A46 NAME`, `rrc show DS:7A46`, Rrecreate D90), not by a sum done
  by hand (`ACD.EXE+3BA00+X`: a wrong address was named twice that way).
- Tools: Ghidra 12.1.4 and JDK 21 under `C:\Users\me\Tools` (in `rrc.local.toml`). Python for scripts:
  `C:\Users\me\AppData\Local\Python\pythoncore-3.14-64\python.exe`. Bash heredocs with Python sometimes
  fail on Windows: write the script with the editor, then run it.
- Build the toolkit: in Rrecreate, `cargo build --release -p rrc -p clockwork` (a running `rrc record` or
  `clockwork serve` locks the exes: wait or stop it). Tests: `cargo test --workspace --release` (the flow
  tests use the debug Clockwork: `cargo build -p clockwork` first), `cargo clippy --workspace --all-targets
  --release -- -D warnings`, `cargo fmt --all`.
- The port: `cargo build --release` here; `rrc compare` runs it (`[port] command` in `rrc.toml`).
  `cargo test --release`: tests that read the program's tables find it themselves (Rrecreate D91).

## What holds now

- Session `cell` (`sessions/cell.inputs`): power-on, a character, the start dungeon: the cell, its ruby key,
  the gate, west along the corridor, back east, the fists readied, nine swings; a rat dies at the ninth.
  650 ticks; the tick ends at `world_loop`'s wait (ACD.EXE+0A446).
- `rrc compare cell --transplant 450 --feed map,level.flats,hit_effects` matches every mapped field (69
  fields, 78 KB) at all 201 ticks to the end: walking, turning, collisions, the mouse, the weapon, the
  attacks, the rat's death, the rats' chasing and bites, the game's clock and fatigue, the random generator.
- From 410 the rats match until 446, where the 3D view wakes a rat again (see "Next"). From 400, a rat
  wakes at 405 for the same reason.

## The port

- `src/main.rs`: the state (mapped by `mapping.toml`) and `step`, one pass in the original's order (`rrc
  pass cell --tick N` shows it): frames + 1; `update_actors` (creatures); the player's cell (ACD.EXE+0C923,
  from the view's position the last pass left, 14 units behind the player); `move_player` (the input frame:
  mouse, keys, movers, walk, collide); the command keys (ACD.EXE+0481E): the walk's slowing, the music, the
  weapon, the game minute; then the clock's `pass_start`.
- `src/movement.rs` (input frame, movers, walking), `collision.rs` (collide, the 16 x 16 sub-cell grid, a
  creature mode), `combat.rs` (weapon, swings, reach), `attack.rs` (the player's attack, the hit roll for any
  attacker), `calendar.rs` (game minutes, date, minute's events, fatigue), `creatures.rs` (`update_actors`,
  `update_actor`, `move_actor`, animation, bite), `random.rs` (the generator: seed × 6D002Dh).
- Each function names the original's ID in its doc comment (`/// walk (ACD.EXE+28F80)`): `rrc compare` uses
  that to point at the port's code for a divergence (D73). Keep doing it.
- Paths not ported yet call `unported("...")` with the original's address: `grep -n 'unported("' src/*.rs`
  lists them (bows, spells, NPCs, doors opened by creatures, the hour's and day's events, random encounters,
  death, armor, weapons other than the fists, poison and disease's effects...). They do nothing; a
  comparison shows when one matters.
- Static tables come from the original program through `rrc_runtime::original::program()` (D82), at their
  image offsets (the sine table at +46A3C, the movement zones, collision shapes, combat tables).
- `knowledge/` (functions.tsv, data.tsv, types.toml, ticks.toml) is what `rrc` knows; `notes/state.md` is
  what each subsystem does, its quirks and how it was found.

## How to work (the loop that got here)

1. `rrc compare cell --transplant T --feed <what isn't ported>` → the first tick and field that differ, who
   wrote the original's value (the instruction and call chain; copies are followed to their source, D85),
   and the port's code for that function.
2. Read the writer: `rrc show ID --asm` (Clockwork's disassembly with the right segments and names, D86;
   don't run `clockwork listing` with a guessed segment, near calls wrap) and `rrc show ID --c` (Ghidra's C,
   with register contracts from `rrc analyze --session cell`, D81; it can still drop a carry when a
   function also returns AX). `rrc pass cell --tick N [--in FUNCTION]` shows what a pass runs, in order.
3. Values: `rrc peek cell --tick N ID...` reads any memory at a tick in seconds (D87); `rrc watch cell ID
   --tick N --ticks 1 [--reads]` shows every access with its chain.
4. Name what you learn (`rrc name`, `rrc data`, with `--evidence`; `rrc forget` takes a wrong name back),
   map the fields the port needs (`mapping.toml`; record types in `knowledge/types.toml`, new fields of an
   existing type need no new recording), then `rrc record cell` when new data items were named: seconds when
   they are all in the data segment (it reads the memory the last recording kept, D92), else 4 to 8 minutes
   (run it in the background).
5. Port the function faithfully, with its quirks; compare again. Feed what isn't ported (`--feed`, D84) and
   remove it from the list once it is.
6. Commit the port; fix toolkit gaps in Rrecreate (decision, docs, tests, push).

Traps met: a rebuilt Clockwork changes its source hash and invalidates the session's snapshots (the next
`rrc watch`/`pass`/`peek` starts from power-on, minutes; `rrc record cell` rebuilds them). The trace view
shows big records as hex: a transplant's `.rrc/compare/cell/start.json` has them decoded. Values at a sync
point can differ from what code sees mid-pass (the drawing clip DS:A91A is 146 during `move_player`, 199
at the sync point): watch the read, not the sync value. Late input reads: each key or mouse read uses
`tick.inputs.at_site("ACD.EXE+...")` at the instruction that reads it.

## Next, for M4

M4 is done when the cell session matches with nothing fed (DESIGN.md §12: walking, doors, a fight, from a
transplant). In order:

1. **The 3D view's logic hooks.** Creatures wake from the flats the view draws: for each creature flat it
   draws, ACD.EXE+25F11 (through ACD.EXE+0A8EF) wakes it within 800 units if its flat is on the level's list
   (DS:C954): ACD.EXE+1A2E7 → +1A314 makes the actor (with random draws for its stats, +1A4CD) and takes the
   flat out of the map (+25D0A). Beyond 800, ACD.EXE+025CE puts it back. This needs which flats the ray
   caster draws (ACD.EXE+0C923 → +0C980 in the view, ACD.EXE+0D4B4). Port the visibility the logic depends
   on (it overlaps M6's renderer); it removes `map` from `--feed` and lets the comparison start at 400.
2. **The view's other state:** the flats' animation (byte 2 of `flat_records`, ACD.EXE+0C0F1) and the hit
   effects' frames (they end in ACD.EXE+027BF; something in the renderer advances them).
3. **The earlier part of the session:** the cell, picking up the ruby key, the gate opening (map cell
   B010h → BE10h), so the comparison can start earlier, then from the session's first dungeon tick.
4. Paths the session doesn't reach but the dungeon has: the floor code after the input frame (ACD.EXE+0F9C4:
   water, falling), jumping (+284CA), strafing, the mouse movers with a button held, doors opened by
   creatures, the hour's and day's events, random encounters when no enemy is around.

## Toolkit gaps

The five this stretch listed are fixed in Rrecreate (2026-10-28):
- a function returning a register and the carry (or the zero flag) returns a structure of them in Ghidra's
  C: `collide` reads `r = test_position(...); if (!r.zf) { if (r.cf) ...` (D88);
- near calls through a table of handlers reach the caller's segment: `+25AEE`'s buttons call `+257A0` and
  `+258A6` (D89);
- `rrc show ID --asm` lists from inside a function, from the instruction the address is in; `--c` shows the
  function (no decision);
- `DS:OFF` names data as the code addresses it (D90);
- recording again after naming data in the data segment takes seconds, and the port's tests find the program
  without `RRC_PROGRAM` (D91, D92); contracts and file tracing are kept by the run, so a rebuilt rrc or a new
  name doesn't run the session again for them.

Decisions made in these stretches: D80 (segment pointers) to D92; see `docs/decisions.md`.
