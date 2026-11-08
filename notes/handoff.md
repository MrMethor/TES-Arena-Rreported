# Handoff: continuing the Arena port and the toolkit (2026-11-08: menus and systems under way)

What another agent needs to pick this up. The details of what Arena does are in `state.md` (same folder);
this file says where things are, how to work, what holds, and what is next.

## Pick up here (2026-11-08)

**The person's direction:** port the menus and systems' *logic* first, in this order, and draw their screens
later; compare in batches (a census of the recorded sessions after each system), not by playing. Order: the game
menu, save and load (done), the character sheet and inventory (logic done), the automap, the world map's refusals,
the logbook and the status (done), rest (done), use, steal and spells (their keys done as far as the sessions'
player reaches: see below), then the power-on stretch (title, main menu, load, the character's creation). Each finished system: commit (arena-port locally, never pushed, no remote); a toolkit
change in Rrecreate: a decision in `docs/decisions.md`, tests, clippy, then commit and push to `main`.

**Read `notes/systems.md` too:** the addresses, tables, variables and routines found in the menus and systems
(read but not all ported), and the tools' traps.

**Follow the playbook's rules every time** (Rrecreate `docs/porting.md` "How to work", D77, D32): the person asked
whether they were followed, and in the save/load/sheet work they partly weren't. For each system:
1. look in the knowledge first (`rrc show NAME`, `knowledge/formats.toml`: the picture format was already there);
2. read the decompiled code (`rrc show NAME --c`; a function Ghidra lacks: `rrc name` it, `rrc analyze`, then
   `--c`), the disassembly (`--asm`, `--listing`) only for what it gets wrong;
3. outside sources before working anything out: OpenTESArena's source (`gh api repos/afritz1/OpenTESArena/
   contents/OpenTESArena/src/...`; read it, ask the person before saving files) and UESP (WebFetch on
   `en.uesp.net/wiki/...` works; `content1.uesp.net` refuses), recorded as `prior-art:<source>` evidence;
4. the game's files (`rrc files SESSION`), then a scripted session (held keys: `{keydown K}`/`{keyup K}` 300 ms
   apart, since `key_pressed` reads `key_down` as a pass runs; clicks give x twice the game's);
5. name everything learned at once (`rrc name`, `rrc data`, with evidence); Recreate and tesa-decomp stay out.

**Where things are now:**
- Sessions: `cell` (750 ticks; its world from tick 95: `button_wait`, `list_wait`, `key`, `enter_release`,
  `choice_wait`, `region_wait` and `click` ticks before it); from cell's tick 750 (cycle 3717394295): `dungeon`,
  `saveload`, `automap` (M, the up arrow held, Esc), `travel` (Shift M refused in the dungeon, a click), `logbook`
  (L, More..., the bar's right closes it), `status` (S, a click); `sheet` (from cell's tick 695, cycle 3624050760:
  F1, Next Page, the shortsword worn, Exit, Done); from cell's tick 441 (cycle 3200684616: no keys held, no enemy
  active): `rest` (R, C, 3 hours: an encounter's rats interrupt the first), `healed` (R, U: an encounter again; the
  later R refused; Esc's game menu), `keys` (U, C, P, -, =, F4 twice, a click). From power-on, `mainload` (the main
  menu's Load game, the game folder's own slot 0: Custos, a level 4 caster with Fire Dart and Light Heal, in level 0
  of a two-level dungeon, 39699021.mif, STKEEP1.INF), and from its end `cast` (C, the panel's list, Down, Enter: Not
  enough spell points, a click), `heal` (the same with a scenario's spell points and hurt: Light Heal), `dart` (a
  scenario's spell points: C, Fire Dart, a click: it flies and bursts on a wall), `use` (U, Down, Enter: an item's
  Open). These five need that save in the game folder.
- Census (2026-11-08): `rrc compare cell --fields` (every field at all 750 ticks); `--transplant 95` (every field,
  frame and sound at all 656 ticks; about 30 s); `mainload --fields` (every field at all 30 ticks); `--lockstep` for
  `travel`, `keys`, `cast` and `heal` (every field, frame and sound), `saveload` (every field; 2 screens: the pointer
  around the interface's redraw at tick 67), `sheet` (every field; 13 screens), `automap` (4), `logbook` (5), `status`
  (1), `rest` (12), `healed` (5), `use` (4: the list's item names), `dart` (24: the missile and the hand), `spellbook`
  (every field; 247 screens: the effects' icons and a status message, see `Pick up` below): those screens not drawn yet;
  `dungeon` (4 fields left: `player.flags` at tick 143, the level-up check +26B38; `view.door`, `faced`, `side_direction`
  at tick 209). A session's mapped data must be in its trace: a new `[[map]]`
  or named item means `rrc record` for every session (about 15 minutes, cell first); name data before such a batch.
- Sync points (`knowledge/ticks.toml`): play, click (wait_for_click), save_release, slot_release, key,
  key_release, enter_release (the text editor), load_release, button_wait (screens of buttons, +17731),
  automap_wait (+02DB5), logbook_wait (+28032), choice_wait (+32658, the choice box). A screen's wait is gated (D48); the port asks `Gates::hit`
  whether a hit counts (D129), goes round as the original did (D130: `Inputs::more_rounds`, `Tick::spun`), and a
  gate compares what the pass last read (D132). Pattern to copy: `automap.rs`'s `run_automap` (the smallest:
  arrive, count or go round, poll). Waits with no redraw (the message box, the status) need no sync point: the
  pass waits in them, and the port reads on through the late reads until `read_out` (`clicks::message_box`,
  `status.rs`).
- Port modules added: `saving.rs` (save and load screens), `editor.rs` (the text editor), `setup.rs`
  (`world_setup` +22946, the creatures' class +19FBE), `sheet.rs` (screens of buttons, the sheet), `items.rs`
  (what a class may use, wearing, the derived numbers), `automap.rs`, `travel.rs` (the world map's key and its
  refusals), `logbook.rs`, `status.rs`, `rest.rs` (rest, the choice box), `encounters.rs` (the random encounters'
  rolls), `using.rs` (U). `Modal` has World, GameMenu, Save, Sheet, Automap, Logbook, Camp; `step` sends
  every non-play tick to `click()`, which dispatches by the modal. `interface_redraw` (+04DD6) is the port's own
  step now (the logbook's close sets `interface_stale`, the pass's command keys run it; a load's
  `level_entered` calls it).
- Toolkit (Rrecreate, pushed): D129 (gates), D130 (reads by round, `Tick::spun`), D131 (a comparison's saves
  folder with the original's changed files, `RRC_SAVES`; `saved`, `save`, `delete`, `saved_names`), D132, D133 (a
  program's own mouse driver calls: `rrc_runtime::mouse`, `MouseRanges` in the port's `Mouse::driver`, which
  `live.rs`'s `wrote` hands the platform's driver).
  Clockwork's protocol is 14, traces version 11, the port's inputs file version 3.

**Done 2026-11-05** (`notes/systems.md` has what each does): rest (R: its refusals, CAMP OPTIONS in the choice box,
the hours' editor, resting a pass at a time with an hour's recovery each third, until healed); the random
encounters' roll (`+1A1BA`, from the hour's event while resting and the minute's where the location allows; the
creatures `+1A314` makes for one); the status line's text (`status_text`, `status_timer`: drawn and counted down;
the speed keys', F4's, P's, a click mode's); U (nothing without a usable item); P (the stealing mode and its
text); C (nothing with `player_flags` & 8). The sessions' player is a warrior with no usable item, so for U and C
only their checks run. A rest at the cell session's end is refused (a rat is active): the rest sessions start
from cell's tick 431.

**The power-on stretch (2026-11-05):** `rrc compare cell --fields` (Rrecreate D136: the mapped fields alone,
not the screens the port doesn't draw yet) runs the port from power-on and matches every mapped field at all
750 ticks: the creation, the new game's start and the start dungeon's play (without `--fields` it stops at tick 2's screen; tick 1's screen and sound
match). Cell's ticks now (750: `list_wait` and `region_wait` added): 1 the main menu; 2-3 how the class is chosen;
4-9 the classes' list; 10-22 the name's keys, 23-24 Enter's release; 25-27 the gender; 28-31 the provinces' map
(`region_wait`); 32-34 the race's confirmation; 35-37 the attributes' screen (`button_wait`); 38-40 kept? (Yes,
with points left); 41-88 the screen again (the arrows); 89-91 kept?; 92-94 the face (`button_wait`); 95 on, the
world (`play`).
What it took:
- `start` is the base of every transplant's unmapped fields (the runtime overlays the mapped ones on it): keep it
  the game's default; what is power-on's alone goes in `power_on` (putting `Stage::MainMenu` in `start` made every
  transplanted session run as the main menu).
- The initial data is the image's (`INITIAL_DATA`, Rrecreate D135); `power_on` (D134) does the start-up's code:
  the seed from `bios_clock`; the command line (`command_line`, DOS's command tail at MEM+01100, read at +00126:
  `startup.rs`: the C start-up's split, +15391's `STA=` search over the PSP's 64K for the game's number, +11FAA's
  sound options, named and mapped); the game's files (+261FA, +261E9); the location 23h's map name
  (`location.rs`, `cityw3.mif`; the rest of the record isn't ported); the main menu's screen of buttons entered.
- The screens drawn (2026-11-05): from power-on cell's screens match the original's at ticks 1-95, the creation's
  every screen and the dungeon's first frame (the interface, `pal.col`, the view from the loop's top). The pass
  records what the original's code drew, in order (`drawn.rs`: pictures by `+056CC`'s flags, choice and text boxes
  kept and taken off, list boxes, the editor, the sheet's page and figure, the interface's redraw), and the
  presentation draws them (`Screen::drawn`). The sheet's page (`sheet_page.rs`) is the in-game sheet's too.
- The presentation: the main menu's picture (`menu.img`, LZHUF-packed, with its palette; `interface::img_pixels`
  decodes stored, LZSS and LZHUF IMGs); no pointer at the first poll's top (the sync point is before the poll draws
  it). From power-on the start-up's sound is the digital driver's two checks (SBPDIG.ADV detects and sets up the
  card each by playing 4 bytes at 11111 Hz: `sound::driver_check`; their bytes are the interrupt table's first
  entry, which the port plays as silence).
- General pieces made from Arena's: `buttons.rs` (screens of buttons, out of `sheet.rs`: `button_flags` DS:B7C4,
  `button_index` DS:B7C6 named and mapped), `choice.rs` (choice boxes, out of `rest.rs`: every box as wide as
  the widest text, flags & 8, made of the current tile set's tiles: parch.cif's 20 x 20 in the creation, marble's
  3 x 3 in the rest), `listbox.rs` (+17074's list boxes, their loop +31C30: arrows, the bar's thumb, the list,
  the keys; `class_list_rows` and `class_list_thumb` named and mapped), `editor::Running`/`edit_poll` (the text
  editor's three waits, for any caller; rest.rs and saving.rs still have their own copies).
- The creation (`creation.rs`): +13DD8's start (the record and blocks cleared, keys C5h; its fourth clear goes on
  from DI, not the SI it sets), how the class is chosen (+13EF9), the classes' list (+13FB8: the class DS:2AEE's
  of the row), the class's first weapon (+1401C: `+201F2`/`+20971`, the weapons' tables by the class's group;
  Ghidra calls it +101F2, wrongly), the name (+14051: the editor on the record from +9, whose first two bytes are
  the type's `damage_low`, `damage_high`), the gender (+140D1: the record's +7, carried).
- Not ported on the way: the intro (+01246) past its mouse read, the new game's intro (+01323: its music,
  scroll.flc, the story's scrolls), the drivers' loading, the free-disk check (+16E14), the creation's music, its
  screens' pictures, the class's ten questions (Generate).
- The race (`regions.rs`: `region_screen` +3159C, regions of any shape, each a mask from the screen's file after
  its picture; the provinces' handler +14236 sets the race), the home's roll (+14F3F: the record's +8, race x 32
  and a roll below 32) and the yes/no box until Yes, then +15428 with the home (the current location's province,
  kind and id named, mapped and kept by `set_location`). The story (`attributes.rs`: +14242's message boxes,
  +1431E: `minute_timers`' word the race's template, 581h and the race; `template.rs` reads TEMPLATE.DAT, whose
  keys are decimal, and `+1BF3E` rolls `range(0, the &s)` once; the code engine +2DA2A keeps the seed and puts it
  back). The attributes (+143A9, +14407): the gold, four dice of 0-5 and 1 an attribute (`+161D2`, `+161ED`), made
  0-255 and the race's base added (3276:3A63), shown 0-100, the record's numbers (+12D48, `record_derive`), the
  health (the class's die and `health_bonus`, 25 more), the bonus points; their screen of buttons (the arrows'
  button moves: `+12E05` writes its y into the table, so `buttons.rs` takes it from the state; DS:1296 is both
  the attribute picked and `+12D48`'s spell points' switch), kept? (+14610), +14668's end.
- Found on the way: a wait's arrival (`Arena::arrives`, all six loops, Rrecreate D139's `Gates::arrives`): the
  runtime gives each tick the next tick's sync point (`Tick::next`); a wait that isn't it is not the tick (the
  original's gate passed over the hit); at it, the gate or the original having gone round no more (`Tick::spun`): a
  button let go after the pass's last read counts in Clockwork's gate only. Only the wait's own sources' later
  rounds keep it going round (`more_rounds_of`: the cinematic's clock, read in later rounds, kept the keep box
  going round for ever). The creation's loop has a bound (`STEP_ROUNDS`): waits left as soon as entered consume
  no input, and a port that no longer follows the original went round them for ever (the keep box's No, the roll's
  screen's Done under the face's click, and again).
- The face (+14505: a message box, a screen of two buttons, the portrait for the next of ten, Done +14600; the
  record's +6Bh and DS:0FD4, carried), the caster's spells (+144EE), +13DD8's end (`player_state` & ~10h, the
  flags | 4000h, experience 700, `input_flags` | 200h).
- The new game's start (`new_game.rs`, the pass from tick 94 to 95): the cinematic's state (+1ED99: `minute_timers`'
  word 578h, template #1400's roll; its FLC is the presentation's, its waits have no sync point), the first game
  (+2204C: the creatures' 8 records of 40 items, the clock +013FC, `weapon_kind_follow`, the 36 places' `weather`
  +148F3, named and mapped; `flat_base` the start-up's flats' count, +22014), +261E9, then the game (+00C66:
  `level_file_name` start.mif, `location_kind` 2, `level_number` 0; +00997's defaults; +00AA9: the release,
  `world_setup`, the held items, the actors' flags +01776; world_loop's entry +0A26F: `timer_count` 0 written,
  `wall_height` 100, the view's height 60; +0A4ED: `floor_limit`, `liquid_seen`, `load_level` +0E880 reading the
  MIF's MHDR and its LEVL's chunks (LOCK, TRIG, MAP1, FLOR: LZHUF rows of the header's width, FLOR's words the page
  frame's offsets E000h on, the rest of the 128 x 128 E000h), DS:CD2A's task +04632 (`world_flags` 1, the
  minute's start); the INF; `level_entered` (DS:CD42's); the first pass from the loop's top (`from_top`: the
  frame is counted at the sync point, +0A446, so a level's first pass doesn't).
- The INF (`inf.rs`, +0EC03, for the logic): the platforms' heights (DS:CC04's), the flats' records (`@FLATS`'
  options), `*ITEM n` the next flat's kind (`level_flat_kinds`, `gone_state` its third, `level_creature_flats`
  from 32), the walls' keywords (the next texture's number, numbered through `@FLOORS` and `@WALLS`), `*CEILING`
  (the walls' height, the heights' scale, `noon_light` named and mapped: +016F7's noon); its end's task (+04531,
  +25EA0): the creatures' flats marked in the map (bit 9).
- Found on the way, in every pass: command_keys' camera light (+048FB: 320, a light spell's not ported) and
  `world_flags2` bit 0, the light levels indoors (+00390: 14, 13, 14), the no-spells flag (+295DA: `player_flags`
  8 for a class without 20h, in `interface_redraw` and each pass), the horizon (`bob_height`, +0A3F9: the view's
  middle row again). The transplanted sessions had them from the original; from power-on they had to be ported.
  `level_entered` does the start-up's flats' records (+3 | 4) and, in a dungeon, `walk_accel` 0 and +25EA0 again.
- The carried memory from power-on is the image's now (Rrecreate D137); `rrc watch --chain N` shows a write's
  callers deeper than three (a pass too big for `rrc pass`'s log, as the attributes' 15 million calls).
- `rrc compare` names each field that differs at a divergence, a line each with how many of its values do
  (Rrecreate D140): before, a map differing in 48 cells hid every other field behind it.

**Done 2026-11-08** (`notes/systems.md` has what each does): the main menu's Load game; saves' floor corrected both
ways; the level's INF read on every load; C (the spell list, the cast's refusals and cost, Light Heal, spells thrown:
missiles' flight, walls, bursts); U (the list, the item's magic by charges or condition, Open).

**Next:**
1. Spells and items, as far as sessions need: a missile striking an actor (`+2A6A8`, `spell_resisted` +2D808, effect 04h),
   the other targeted effects (00h, 01h, 06h, 09h, 0Dh, 15h), a potion (`+2A559`), an item breaking (`+2AC2B`), the use
   list's names (`+18CC8`, `+27CEC`); drawing: the missile's flat, its moving light in the view, the hand (`+2A718`).
2. Walking between levels (`wall_hit` +0F76F, the exit walls), which is what reaches the rest of `level_entered`
   (+29C5C, +0081A, +237D0, +1B8EC, +24330, +23ADC, +047D7). A new game and a load both set `player_flags` & 4000h and
   skip it, and **no session can reach it yet**: the start dungeon has one level, and the level slot 0 is saved in has
   only the wall up, which leaves the dungeon. It needs outdoors first, or a save on a level with a wall down.
3. Rest's untested paths, as a session reaches them: "You don't need to rest.", a click in the choice box, Esc in
   the hours' editor (all ported); a tavern's room (+15CBF, +16097: not ported); the main quest's vision as the
   player wakes (+1ECEF: due once, `+1EC80` sets DS:0F76; not ported: no rest here lasted to its end).
4. The screens' drawing (below), the world map itself (+26F70: a session in a town or the wilderness first).
   S is the status (done), not steal.

**Not ported yet in what was done:** the automap written into AUTOMAP (+24088) and its notes (`automap_note`
+031FE); the world map and travel; a log with entries (its pages); STATES (+29C0E, +29C5C); a save or load in a
town or outdoors; a save loaded in another level (its INF read again); the encounters' bookkeeping (+1A452,
+25CA0); a quest's monster encounter (+1A083); the spells (+2A381); the sheet's list arrows, Drop, the spellbook, an item's description, magic items'
effects, the bar's portrait and the bar's other buttons (they open screens inside move_player); NEW GAME and DROP
TO DOS. Drawing, later: the sheet (CHARSHET.$$$ and SAVEFACE.$$$ from the saves folder, CHARSTAT.IMG, PAGE2.IMG,
EQUIP.IMG, the clothes, 0EQUIP.CIF, the stats' text `+12721`, which reads record fields only `record_derive`
+14F61 gives: the port derives few of them; the palette CHARSHT.COL, 8 bytes then 768 of 8-bit RGB), the
automap, the logbook (`logbook.img`), the status's and message boxes' text boxes, the choice box and the hours'
editor, a formatted status text (DS:7979), and the interface's redraw (`interface_redraw` +04DD6).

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
- **M4 is done (Rrecreate D100):** `rrc compare cell --transplant 1 --feed level.flats,hit_effects` matches
  every mapped field (86, 78 KB) at all 650 ticks: the game menu Esc opens in tick 17 (its wait for a click),
  the click on Continue held into the next passes (the mouse movers, strafing), the walk, the ruby key picked
  up (tick 280's pass, as `rrc watch` numbers it) with its message box, the gate opened with it (339), the rats woken from their flats
  (376, 404, 445; one with an item), put back into their flats out of range, the fists, the rat's death,
  the bites, the clock and fatigue, the random generator.
- Session `dungeon` (`sessions/dungeon.inputs`, 2026-11-03, not compared yet): from the cell session's tick
  650 (`[from]`, D118), 775 ticks to 622 s. The second rat killed at (17, 26) (three swings), then the way
  to the exit at (46, 48) along rows 25, 31 and 39: rats woken from the flats on the way, fought in two
  places (hp 25 to 13). It stops at (46, 39) facing south, 8 cells short: what's left is south 8 cells to
  (46, 47) and the exit wall. Next: `rrc compare dungeon --transplant 1`, then port what it names.
  Steering it: one stretch at a time, recorded and read back (`rrc peek dungeon --tick N player_position
  player_angle`, `rrc start dungeon --tick N` for the creatures). A key turns 17 or 18 a pass and walking
  speeds up 4 a pass, but how many passes a hold covers varies by one; runs are deterministic, so tune a
  hold until it gives the count. Exact turns: the left button held in a turning zone (x 0-86 or 235-319,
  y 41-115) turns by how far into it the mouse is (`turn_speed` 18: 1 a pass 6 pixels in, 2 at 10, 17 at
  82). A wall keeps the player 40 units off, its corner too: at (28, 39) the walk west stuck 34 units into
  the row until a strafe south (Ctrl Left).
- Nothing is fed, and nothing of the original's run is read but its inputs (keyboard, mouse, timer, the
  joystick's): since 2026-11-03 the 3D view's part in the game is the step's own walk of it (below).
  `hit_effects` is DS:5F6A (ACD.EXE+4196A; its entry said 41F6A until 2026-11-02, so the feed gave the
  port other memory). `flat_records` is 790 bytes: past them DS:D0B4 is the renderer's scratch and D0B8 the
  flats' pictures (`flat_pictures`, ignored), which a 1280-byte entry had swept in (the old `level.flats`
  feed).

## The port

- `src/main.rs`: the state (mapped by `mapping.toml`) and `step`, one pass in the original's order (`rrc
  pass cell --tick N` shows it): frames + 1; `update_actors` (creatures); the player's cell (ACD.EXE+0C923,
  from the view's position the last pass left, 14 units behind the player); `move_player` (the input frame:
  mouse, keys, movers, walk, collide; a click in the view); the command keys (ACD.EXE+0481E, `commands.rs`):
  `key_pressed`'s keys, the walk's slowing, the music, the weapon, the hotkeys and the game menu, F2/F3, the
  view's pick acted on, the game minute; then the clock's `pass_start` (read late at ACD.EXE+0A2B7).
- `src/clicks.rs`: a click in the view (ACD.EXE+289DE: the faced wall, the door with its lock and message
  box), the view's pick (ACD.EXE+22DBB) and the command keys' action on it (ACD.EXE+1F4AC, +2998C).
- The 3D view's part in the game is found by walking it in the step as the view does, unpainted
  (`Arena::view_walks`; `view::Walk` with `Painter::paint` false collects a `view::Found`): the floor
  half's walk's wakes (applied before the walls' walk: a wake takes the flat off the map), then the walls'
  walk's door steps (`+0CD89`), wakes (`+0CF96` → `+25F11`), picks (`+0C4BB` → `+22DBB`: `clicks::pick`),
  the renderer's writes to the records it draws (`+0C0F1`: a creature's look, a hit effect's frames and its
  end), the faced cell and the door found (`+0B1AD`: `view_faced`, `view_door`, mapped); then the camera
  cell's text (`+0D39B`: `cell_text_shown`, `cell_sound_played`). The last side's kind and facing carry from
  walk to walk and pass to pass (`side_kind`, `side_direction`, `diagonal_direction`, mapped: a pit's face
  takes the kind a door left, `+0B1AD` then keeps it as a door). The pictures it measures (sprites' sizes for
  picks) come from the game's files (`textures::picture`, `level_flats`). A message box empties the
  keyboard's queue with `tick.inputs.write` (D97).
- `src/wake.rs`: creatures woken from the view's flats (+25F11 → +1A314: the record rolled from its race's
  tables, +1A62E, +150DF; the loot, +24FA6, an item +25164 checked by +190B2; the actor placed, +25D0A, its
  cell by +01B19's random tries). Quirks kept: a woken actor's speed is read from the floor map (FS left
  there), the speeds' pass (+23A65, main.rs `speeds`) covers only as many enemy slots as there are active
  enemies, every made creature's fight bonus is 50, a flat put back is the last woken one's (+025CE).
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

1. `rrc compare cell --transplant T [--feed <what isn't ported>]` → the first tick and field that differ, who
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

## M5: done (2026-10-30, Rrecreate D101-D106)

M5 is the game's data (DESIGN.md §12): the port reads the person's copy of the game's files.
- `knowledge/formats.toml` says what the files are: `GLOBAL.BSA` (a u16 count, the members one after another,
  the directory of 18-byte entries at its end, `+06A52`); `*.MIF` (chunks; `LEVL`'s chunks; `MAP1` and
  `FLOR` a u16 size and LZHUF, `+0EAE4` and `+3137D`); `*.IMG` (`img_header`; by the flags, bit 2 lzss.c's
  LZSS `+07608`, bit 3 LZHUF after a u16 size, none stored; a palette after when bit 8 is set; bits 0 and 1
  no IMG of the archive has); VOC sounds; XMIDI music.
- Checked against the cell session's memory (`rrc asset X --session cell`): `START.MIF/LEVL/MAP1` (50 rows
  of 100 bytes, 256 apart, in the level grid `ACD.EXE+72C70`), `TITLE.IMG`, `GLOBAL.BSA/QUOTE.IMG`,
  `BASH.VOC`, `GLOBAL.BSA/ARROWFR.VOC` and `GLOBAL.BSA/DUNGEON2.XMI` are equal to what the original loaded.
  Some `.IMG` members are headerless 64 x 64 textures (the walls'): the picture format doesn't fit them.
- The port reads its level's texts itself (`src/texts.rs`): the MIF's `INFO` names the INF, a member of
  GLOBAL.BSA encrypted for `.INF` and `.TXT` (each byte XORed with its position plus the key's byte, DS:91A4,
  `+0683A`; the extensions at DS:9188, `+069F1`), its `@TEXT` section's texts in order; `+006BE`'s lookup.
  The hooks `level_texts` and `cell_texts` are gone; the cell session still matches all 650 ticks.

## M6: under way (2026-11-02, Rrecreate D107, D108, D110)

The toolkit compares a port's frames with the original's screen at each sync point, and its sound with the
original's events (`docs/porting.md`, "Frames and sound"); the cell session is recorded with its screens
(`rrc frame cell --tick N --screen`). On a difference `rrc compare` writes
`.rrc/compare/cell/screen-N.png` (the original's, the port's, where they differ) and follows the pixel's
writes back through copies to the drawing code (D107). A transplant gives the presentation the original's
own drawing state (D110: `mapping.toml`'s `[[present]]`, the port's `Presentation::given`).

**Where it stands:** `rrc compare cell --transplant 85` (its first world tick since 2026-11-05: the ticks before are
the power-on and character creation's screens and waits, Rrecreate D128), with no feed, matches every mapped field and the
screen at all 650 ticks (M6's screen for the cell session; the view's part in the game the step's own) (about 20 s, measured 2026-11-03: the port builds in 7 s, runs the 650 ticks in 8 s, and a divergence's report adds 5-6 s; a full `rrc record cell`, when its hooks, inputs or sync points change, takes 2.5 to 5 minutes, most of it the 302 s of intro and menus before tick 1).
The port draws the floor (with the floor half's own walk and the pits' sides), ceiling, walls, doors on their
way (a swinging door turns), creatures and hit effects (CFAs), the fists, the bite's shake, the pointer over
the bar, still flats, raised platforms and their caps, the gauges, the keys carried, the
cell's message, the game menu, the compass and the pointer: `notes/view.md` has each function, the draw
order and what is left. The scene is the world as the view started (`Arena::seen`, `keys_drawn`): see
`notes/view.md`, "Tick 280".

**Playable from power-on (2026-11-05, Rrecreate D141):** the port plays the whole new game in a window, the
main menu, the character's creation and the start dungeon, without the original running:

```bash
cargo build --release
../Rrecreate/target/release/rrc.exe start cell --tick 0      # once: .rrc/start/cell-0 (the initial data, the command line)
target/release/arena.exe play --start .rrc/start/cell-0
```

From a dungeon snapshot instead: `rrc start cell --tick N` with N 95 or later (the world's ticks since the creation
is in the session; the old `cell-2` folder predates that and is still a dungeon). `live.rs`'s test
`played_live_from_power_on_a_new_game_reaches_the_dungeon` plays it with keys and clicks, as the platform runs it.
A message box drawn (`Arena::boxed_message`: the creation's, the province's question, the story's four, the first
roll's, points left, the face's) whose wait isn't answered in the pass (live: no later reads) marks it
(`Drawn::Wait`, `message_waits`): the pass goes on, the presentation draws its records to the mark and keeps the rest,
and the live platform gives a `message` tick only for a key or a press (`Arena::message_answered`: the click taken as
let go, the key queue emptied), which draws the rest; the logic after a box runs before its answer. In a comparison
the original's reads answer each box in the pass: no mark. Played live, a screen's tick is one poll (Rrecreate D143); the retraces a pass waited (`Arena::retraces`, +06BDE: the
attributes' arrows 20, the lists' rounds 2) hold the next tick back as long, and a held button keeps polling, so a
click on the arrows is a point and holding repeats as in the original; the host's cursor is kept on the driver's
pointer and no click between frames is lost (D145). A wait in a pass for the buttons' release (no sync point) that reads out, as it does live with the host's button
still down, takes them as let go and hides them from the program until they are (`Mouse::let_go`): clicking Start
New Game opens the class's box though the intro that let the button go isn't ported. What live play lacks: the new
game's intro (scroll.flc, the story's scrolls) and the cinematic before the dungeon
(+1ED99, an FLC with its sounds: the comparison from power-on stops at tick 95's sound); the world's message boxes
(a key found, a lock, the rest's end, the travel refusals: not drawn yet) don't wait; the main menu's Load Saved
Game (+0117E); Esc as the face's Done is still down as the dungeon's first pass looks (no cinematic between): the
game menu opens.

`src/live.rs` is the original's input handling as `rrc_platform::Live`: the BIOS timer at 18.2 Hz and
`world_loop`'s wait (past `clock.pass_start`), `keyboard_interrupt` (+0718A: key states, the character queue with
its F0h and overflow quirks), and the mouse as the driver reports it.

**Sound (2026-11-03, Rrecreate D121):** the digitized sounds are the port's (`src/sound.rs`): `play_sound`
(+23BCA) by the level's INF `@SOUND` list (a sound's number to its VOC) or, for 20h, the creatures' list
(DS:43D7) at `ambient_sound`; dropped while the driver still plays one, which a comparison gives through the
hook `sample_status` (ACD.EXE+23C2C) and a live platform from its mixer. Played by: the walk's steps (+0FCF6,
from the view's position), a door clicked open (+28CCF, `door_sounds`), the view's door steps (+0CDD7,
`door_moving_sounds`; +0CE0F, `door_shut_sounds`), a cell's sound (+0D3DE), the swing (+03D02), the attack's
hit and miss (+2AA52, +2AADB), a bite's hit (+2AB07), a monster's fall (+021C7), the ambient roll (+02846). The
presentation makes the `pcm` device (`SOUND_DEVICES`); the music isn't compared yet.

**Next, in order:**
1. The music: the OPL3 writes of Miles' XMIDI driver (SBP2FM.ADV, its instruments from SAMPLE.OPL, run from the
   timer interrupt), at 349 of the cell session's 651 ticks: port the driver faithfully (as a toolkit backend
   other AIL games share), then make `opl` one of the presentation's devices.
2. Port what the person's plays name (below, "Play-testing"), most passes first. The dungeon session's
   census (`rrc compare dungeon --lockstep`, 2026-11-03) already names the random encounters (ACD.EXE+1A032,
   +1A1BA, and +26B38 whose `player.flags` differ at tick 143), a position the port's collision leaves 16 off
   at tick 197 with `flags.world`, `movement.accel` and the bite's `shake.shift`, the frames at 13 ticks, a
   digitized sound at tick 209, raised blocks and a cell's own light.

**Menus and systems (from 2026-11-04, the person's order):** port everything first, compare in batches after
(a lockstep census of the recorded sessions at each batch's end, no manual testing until the scope is in). Order:
0. Ticks: each screen's waits are sync points of their own (`click`, `save_release`, `slot_release`, `key`,
   `key_release`, `enter_release` so far), so a session that passes through one numbers its ticks otherwise: the cell session's
   world starts at its tick 14 now, and the sessions based on it keep their base tick's cycle (Rrecreate D128),
   which `rrc record` finds again. Older notes' tick numbers of the cell session are 13 lower than now.
1. Done: screens over the world. `wait_for_click`'s poll (ACD.EXE+16F91) is the sync point `click`, gated on the
   mouse and `key_down` (D48); the world's pass stops where the hotkeys open a screen (`Modal`, its rest in
   `Rest`), each click tick is one poll (`menus.rs`), the pass goes on after the hotkeys when it closes. The
   presentation draws the screen into the buffer and each poll copies it to the screen with the pointer. Live
   play gives a click tick when the mouse or a key changed. The cell session matches all 656 ticks (6 click).
2. The game menu (`game_menu` +2542A; buttons DS:5C2C, handlers in segment 3542h = +25420): the volumes
   (+25BA5, +25BBC, +25BE6, +25BFE) and the detail (+25A73) are in; NEW GAME +25A47, LOAD +25A3E, SAVE +25A37,
   DROP TO DOS +259FB not yet. A handler answers in its carry whether the menu closes. Open question: a held
   button may run its handler on every poll, with no tick between (the comparison will say).
3. The hotkeys' screens (`hotkeys` +25520): C +2568D (opens +2598A only with `player_flags` & 8 clear: the
   cell session's end has it set, so C does nothing there), P +25699 (sets DS:061E/61A/61C and
   `player_flags` |= 1), S +2579C (+258D1), U +2576D (an item at DS:01A4), M +2587A (the automap, +02CFE),
   Shift M +257DF (the world map), L +256C3 (the logbook), R +25606 (rest, +15B8E), F1 +254DE. Ghidra has no
   functions for most: name each entry (`rrc name`) and `rrc analyze` before reading them with `--c`.
3a. Saved games (the person: loadable both ways; `notes/saves.md`): `saves.rs` writes and reads a slot's
   SAVEENGN and SAVEGAME (carried blocks, `[[carry]]`, under the modeled fields; SAVEENGN's first block
   encrypted, +26802), checked against the original's slot. Done (2026-11-04): the save screen (`saving.rs`,
   `editor.rs`): its waits are gated sync points the pass ends at when the hit counts and goes round as the
   original did when it doesn't (Rrecreate D129, D130: `Gates::hit`, `Tick::spun`, `Inputs::more_rounds`); the
   slot list, the editor (its cursor's blink is the presentation's `text_blink`, DS:A84C, which the view's last
   sprite also sets), Esc starting it again, "Kindly waiteth" (the text box, `interface::TextBox`, +0965A), and
   the slot's files: the town files deleted, the running game's `*.64` copied, NAMES.DAT, SAVEGAME, SAVEENGN,
   the wilderness's. A comparison gives the port the original's files where it starts (D131, its own saves
   folder). Loading (2026-11-04): LOAD GAME's `load_screen` shares the slot list (`saving::Kind::Load`), copies
   the slot's files to the running game's, reads SAVEGAME and SAVEENGN into the state (`saves::read_files`), runs
   `+2631B`'s bits, the creatures' class (`+19FBE`), the world's setup (`setup.rs`, `+22946`) and the level's entry
   (`+0468B`'s `+04DD6`: the interface's layout, the mouse at the view's middle), then the pass goes on after the
   hotkeys (the load doesn't leave world_loop). `moved_position` is mapped (`moved`): the save writes the player's
   position there, the load takes it back. saveload matches every field at all 105 ticks and the screen but at
   tick 67 (the pointer around the interface's redraw). Not yet: the automap (+24088), STATES (+29C0E, +29C5C),
   the tavern's refusal and the no-such-game message (message boxes that wait), a save or load in a town or
   outdoors, the level's INF read again (a save loaded in another level), the encounters' bookkeeping
   (+1A452, +25CA0), the spells (+2A381), the interface's redraw (+04DD6's drawing).
3b. The character sheet (2026-11-04, `sheet.rs`, `items.rs`): F1 opens `character_sheet` (+254DE; C is cast,
   `cast_spell`). Screens of buttons (+17634) poll at `button_wait` (+17731) and wait for the release with no sync
   point (+17761: the late reads, Rrecreate D132). The equipment's page (Next Page) wears and takes off items
   (what a class may use, what's in the way, the derived numbers, the weapon's type). The session `sheet` (F1,
   Next Page, the shortsword worn, Exit, Done; from cell's tick 671, cycle 3624050760) matches every field in all
   its passes. Not yet: the sheet's drawing (CHARSHET.$$$ and SAVEFACE.$$$ the original wrote at character
   creation, in the saves folder; CHARSTAT.IMG, PAGE2.IMG, EQUIP.IMG, the clothes MPANTS/MSSHIRT, 0EQUIP.CIF's
   worn items: IMG flags 4 LZSS, 8 LZHUF, both in the runtime's codecs; the stats' text +12721 reads record fields
   the port doesn't model: +14F61's whole derivation; the palette CHARSHT.COL, 8 bytes then 768 of 8-bit RGB),
   the list's arrows, Drop, the spellbook, an item's description (right click), magic items' effects, the bar's
   portrait (it opens the sheet inside move_player).
4. Then the power-on stretch: the title, the main menu, loading a game, the character's creation (793
   functions run before the cell session's tick 1). The location loop that enters `world_loop` is +00CAD.

**Play-testing (2026-11-03, Rrecreate D124):** the person plays the original, rrc compares the port with the
play as it goes:

```bash
../Rrecreate/target/release/rrc.exe play first --from cell --tick 650
```

(`play-test.cmd` does it, under a name from the time: the desktop's "Arena play-test" shortcut runs it)
opens Clockwork's window where the cell session ends (`--tick 2` for the cell at the start; without `--from`,
power-on and the character's creation). Each minute of play becomes a part (`sessions/first/1`, ...), recorded
and compared in lockstep: `new differs`, `new note` as they are first found, the whole play's census at the end
(`.rrc/play/first/census.json`). Recording runs at about the speed of play, so the follower is a part or so
behind and catches up when the window closes. Commit the play (`sessions/first.session`, `first.toml`,
`first/`): it is a session to compare against from then on.

**Watch out:**
- Give `rrc data`, `peek`, `watch` and `show` data as `DS:XXXX` (D90), not an ID worked out by hand: DS:5F6A
  written as ACD.EXE+41F6A (for +4196A) fed the port wrong memory for weeks unnoticed.
- A newly named data item needs `rrc record cell` before comparing: seconds when it is in the data segment
  (D92); a mapping or a type alone needs none (`kept`, D111). Changing inputs, hooks or sync points runs the
  session again (about 5 minutes).
- The port's `unported()` functions note what they leave out (`rrc_runtime::note`, Rrecreate D115): where a
  comparison diverges it lists the notes of that pass, and `rrc compare cell --notes` every note of the run
  (in 600-650, while everything matches: a right click, `+28542`, and a corpse maybe in a door's cell,
  `+02858`). Other values the port computes still need a temporary log to a file (stderr isn't shown).
- Per-pass scene data (`menu_shown`, `message_shown`, `gauges`) must be serialized, unmapped,
  `#[serde(default)]` fields: feeds re-transplant the state from its serialization each tick and drop
  `#[serde(skip)]` ones.
- `rrc pass cell --tick N --in ID --functions` counts calls; a function entered by a jump (`+0CF96` falls
  into `+0CFBA`) isn't counted as called. `rrc watch` folds repeated writes ("(5 times)").
- Peek with IDs (`ACD.EXE+...`, `MEM+...`), not Ghidra's segments (its 3BA0 is the image's 2BA0).
- arena-port has 32 older clippy warnings (precedence, `chunks_exact`, ...); its code was never formatted:
  run rustfmt (`--config-path ../Rrecreate/rustfmt.toml`) only on lines you change.

Also: paths the session doesn't reach but the dungeon has (unported, `grep -n 'unported("' src/*.rs`): the
floor code after the input frame (ACD.EXE+0F9C4: water, falling), jumping (+284CA), doors opened by
creatures, the hour's and day's events, random encounters, a locked door's message (+23775), lockpicking
(+28D4E), the other hotkeys, a weapon or armor carried (+2522F, +201C9), people woken (+1A553).

## Toolkit gaps

Found and fixed going back to the session's start (Rrecreate, 2026-10-29):
- a late read is kept for each read of an instruction, the n-th call of `at_site` gets the n-th read (D93);
  a mouse driver call's own changes are what the program expects next, not the whole state;
- a polling loop asks `read_out` instead of polling forever (D94);
- a mapped field can be some bits of its item: `world_flags`' bit 1 is the ray caster's (D95);
- what a part not ported writes in the pass is an input read where the ported code reads it (D96);
- the port makes the program's own writes to an input, and late reads carry their bytes (D97);
- the calls a part not ported makes into ported code are given the port, with their registers (D98), and a
  hook where a call into such a part returns gives its results (D99); a hook on its writing instruction, its
  writes (D100);
- `rrc pass` folds a loop's rounds; `rrc trace` caps long arrays and hook calls; `rrc record` says why it
  runs.

Decisions made in these stretches: D80 (segment pointers) to D100; see `docs/decisions.md`.
