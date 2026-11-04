# The menus and systems: what was found (2026-11-04)

Everything learned while porting the game menu, saving, loading and the character sheet that the code's
comments, the knowledge's names and `saves.md` don't already hold: addresses, tables, variables, routines read
but not ported yet, and the tools' traps. IDs are `ACD.EXE+...`; `DS:XXXX` is `ACD.EXE+3BA00+XXXX`.

## Addresses and pointers

- **Far pointers to code in tables** (a button's handler, `[CD42]`): the segment as it is in memory is relocated
  by 118h: ID = (segment − 118h) × 16 + offset. `3271:0006` is +31596, `12AC:0D67` is +126A7.
- **Segments of data** loaded into a register (`mov ax,3276h`): ID = segment × 16 + offset, no relocation:
  3276:52B0 is +37A10. DS (3BA0h) is the same: DS:7A46 is +43446.
- **Ghidra's segments** for code are 1000h higher than the image's: the game menu's handlers "in segment 3542h"
  are at +25420 + offset (SAVE GAME 3542:0617 is +25A37).
- `rrc peek SESSION --tick N ID --len N` reads memory as the original ran; read tables there when unsure of an
  address (a wrong address gives plausible-looking garbage).

## The interface's tables

- **The bar's buttons** (DS:5BD2, 9 of 5 words: x0, y0, x1, y1, handler in segment 3542h):
  0 (91,153)-(114,170) +258A6 the crossed swords (ready); 1 (120,153)-(143,170) +257A0 the map (`world_map_key`
  with a button released, else `automap_key`); 2 (148,153)-(172,170) +25699 (`key_p`); 3 (178,153)-(202,170)
  +2579C (S, steal); 4 (91,177)-(114,195) +2568D (C, `cast_spell`); 5 (120,177)-(143,195) +256C3 (L, the
  logbook); 6 (148,177)-(172,195) +2576D (U, use); 7 (178,177)-(202,195) +25606 (R, rest); 8 (15,166)-(53,194)
  +254DE (`character_sheet`, the portrait). The port's `click_bar` (movement.rs) runs only the swords; the
  rest note `unported`. The bar's clicks run inside `input_frame` (move_player), before `command_keys`: a screen
  opened there opens mid-pass (the portrait's sheet isn't ported for that reason).
- **The hotkeys** (`hotkeys` +25520, scan codes): Esc 01h `game_menu`; A 1Eh (or the joystick's first button)
  ready; C 2Eh `cast_spell` unless `player_flags` & 8 (Shift C repeats the last spell, DS:5CAE); P 19h `key_p`;
  S 1Fh +2579C; U 16h `key_u`; M 32h `automap_key`, Shift M `world_map_key`; F1 3Bh `character_sheet`; F8 42h
  `player_state` ^= 2000h (the compass); L 26h `logbook_key`; R 13h `rest_key`. F2 and F3 are read after them
  (`function_keys`). `key_pressed` (+259D8) is true once per press: key_down down and `keys_seen` clear.
- **The game menu's buttons** (DS:5C2C): the port has them (`menus.rs`); NEW GAME +25A47 and DROP TO DOS +259FB
  aren't ported.

## Fonts, tiles and pictures the start-up loads (+21F51 on)

- Fonts: DS:1028 `font_b.dat`, DS:102C `arenafnt.dat` (the menus', the messages', the sheet's), DS:102E
  `teenyfnt.dat`. `+09AE6` makes one current (DS:B034/B036: its far pointer).
- Box tiles (`+0756C`, the file read whole, AX × BX each): DS:1034 `brass.cif` 8 × 8, DS:103E `brass2.cif`
  8 × 8, DS:1036 `marble.cif` 3 × 3 (the message boxes'), DS:103A `marble2.cif` 3 × 3 (the sheet's).
  `+09AF8` makes one current (DS:B038: width, height, segment).
- `+0742C` reads a file (the game's folder, else GLOBAL.BSA) to ES:DI (DI FFFFh: allocated). `+26814` builds a
  file's path from DS:1AB9.

## Saving and loading: variables

- DS:127A, DS:127C: the slot's row on the slot list (x 5, y 4 + 14 × slot).
- DS:1A6C `save_slot`, DS:1A80 `game_number` (40h: the running game's `*.64`; +15391 picks it at start-up),
  DS:191D `loaded_flag_80`, DS:9686 `save_names` (a buffer the world reuses), DS:1044 the edited name (and a
  file name buffer after), DS:C995 1 on the load screen (the SAVEGAME reader skips the screen's 64,000 bytes).
- Strings: DS:5E7B `loadsave.img`, 5E88 `names.dat`, 5E92 `savegame.00`, 5E9E `saveengn.00`, 5EAA `*.00`,
  5EBA/5EC6 `wild001.rmd`/`wild001.00`, 5ED1 the tavern's refusal, 5F01 `re*.00`, 5F08 `in*.00`, 5F26 Kindly
  waiteth, 5F0F No game saved here, 5CBD `in*.64`, 5CAF `log.64`, 5CB6 `re*.64`, 7D06 `states.00`; their digits
  are written over (DS:5E9B, 5EA7, 5ECE...).
- The save's order: `+25FD2` release; the refusal (location_kind 4, DS:0D48 4-6, a message box that waits);
  `+29C0E` STATES (only with DS:0A47 3 and DS:0A4C & 1Fh below 2: the main quest's dungeons); the slot list;
  the editor; Esc starts it all again; Kindly waiteth; input_flags 80h from DS:191D; `re*`/`in*` deleted;
  `+24055` the automap into AUTOMAP; `running_files_copy`; NAMES.DAT; SAVEGAME (`savegame_write`); SAVEENGN
  (the player's block encrypted, written, decrypted; the creatures; EMS page 6's 15E0h bytes; DS:1020's 120h);
  the four WILD files; save_slot back; a town's +03503; `+242AE` checks CITYDATA's names (a message if bad).
- The load's order (`load_screen`): `in*.64`, `log.64`, `re*.64` deleted; DS:061E and walk_accel 0; the heap
  checked (+23B32, an `int3` on a bad heap); the release (+2623B, sync `load_release`); the slot list; no
  SAVEGAME, the message and the release again; the music let go (+2FE28), the automap written (+2404C: +24088
  and DS:6636 0), +234CA (NORMAL.LGT), Kindly waiteth, `*.64` deleted (+261FA), `slot_files_copy`, +242AE;
  `savegame_read`, `saveengn_read`, player_flags | 4000h, `[CD42]` (`level_entered`); the pass goes on.
  `saveengn_read` also runs, not ported: +2F11C (DS:0660's 16 records of 3Ch), the spells (+2A381), the city
  data (+14754), +0E5C9 (outdoors), +0AAA2, the wilderness's files (world_flags2 & 200h), STATES (+29C5C),
  +00B4F/+00B15 (task lists by location), +264EF (a town's), +03503.
- `world_setup` (+22946) sets world_loop's task lists (DS:C3A4.., DS:CD1A.., DS:CD42.., far pointers): the
  port's passes run their tasks in its own order; a location other than a dungeon sets them otherwise.
- The interface's layout DS:883E: the view rectangle (0, 0, 13Fh, 92h) and the mouse's height 3Dh after a load.

## The screens of buttons

- `button_screen` (+17634) tables: the sheet's first page 3276:52B0 (+37A10): Next Page N (106,178,52,15)
  +126A7, Done Esc (0,170,31,17) +31596 (sets DS:B7C4 & 1). The equipment's page 3276:57D8 (+37F38): the list
  (14,50,142,77) +13406, up (12,128,8,8) key + +1338A, down (149,128,8,8) key − +133D4, Drop D (124,188,48,12)
  +13118, Exit Esc (0,188,47,12) +31596, Spellbook S (47,188,77,12) +13CA5. 3276:5312 (+37A72, 11 buttons: Esc,
  the eight attributes by their letters S I W A D E P L at x 7, y 52-108, +12E05; +12CCE; the name +12E68) is
  `+12B6F`'s, called from +143A9: probably the level-up screen that spends points.
- The equipment list: DS:1296 selected, 1297 the first shown, 129A the list (1 the items), 129D the items
  present (+18DB2), 126C entries after the items (+1BB46, +24B6D: not ported), 1270/1272, 1299; rows from y 61,
  11 apart, at most 7.
- Item flags: 40h present, 80h worn, bits 2-3 the category (0 armour or shield, 1 weapon, 2 other, 3 none to
  wear), bits 4-5 the hand, 1 magic. Item classes for kinds from 80h: DS:36DD. Class tables in segment 3276:
  3C25 the weapons each class may use, 3C71 the shields, 3CA4 the armour's most, 6150 the class's magic.
  `+16A5A`/`+169B4` add and remove a magic item's effect on an attribute (record +1CD on, the item's +0Fh, +11h,
  +12h; `+17447`/`+17474` scale by 100/256), `+2F1E7` after: not ported.

## The sheet's drawing (not ported)

- `character_sheet`: the screen black (+09A98), `sheet_backdrop`, the level away (+0A611: TEMPSAVE.$$$ the map
  and floor, SCREENSV.$$2 the screen and palette), `sheet_pages`, the level back (+0A6B5), +24D69.
- Without input_flags & 200h, `+12ECF` composes the figure (+12F5A, +146A0) and writes CHARSHET.$$$ (64,000) and
  SAVEFACE.$$$, then sets 200h (character creation does it once).
- The first page (+126CE): `+12F87` CHARSHET.$$$ drawn (+05B04); `+12FEA`: `+13662` (the clothes' file letters
  by sex and race), `+13D25` (pants unless armour worn, the shirt, each worn item from `<race>equip.cif`
  +138CD); CHARSTAT.IMG (+17619: `+056CC` with flags 14h); the stats (+12721: the gold DS:05C2 at (2Dh,90h), the
  name +9 at (0Bh,7), the race's name DS:2B94 at (0Bh,10h), the class's (+26EA5) at (0Bh,19h), the attributes
  at x 1Ah from y 34h, 8 apart (scaled by +17447 unless player_state & 10h), health +5Bh/+59h at (2Dh,7Fh),
  fatigue at (2Dh,87h), spell points +68h/+66h at (56h,3Ch), the level +6 at (2Dh,0A7h), experience +409h at
  (2Dh,9Eh), and +12848's derived values from +39h on); PAGE2.IMG; the screen copied; the palette (+12FD5:
  CHARSHT.COL, 8 bytes then 768 of 8-bit RGB, set by +09B4E).
- The equipment's page (+13020): EQUIP.IMG, the list (+13078, writes BACKMSG.$$$), the figure (+13CF1).
- `+056CC` draws an IMG file by flags in BX: 1 keeps what's under it, 2 to a given place, 4 read into EMS
  (DS:9030's segment).

## The automap (next)

`automap` (+02CFE, decompiled): DS:A866/A865 from `exit_walls`, DS:A888 & FDh, DS:A889 the level; the screen
saved (+0A69E), the view's place (DS:126C/126E from moved_position), +03796, +0377D, the palette cleared, its
pictures read (DS:A86C, A86E: +07508; A868, A88E: +0742C), +02F10 draws, then its loop: the screen copied,
update_mouse, +3F26:0445 (the arrows' keys?); on change +03796, +0377D, +02F10 again; Esc (key_down[1]), the
joystick, or a click at (F0h-120h, A4h-BBh) leaves: memory freed, the screen and palette back (+0A7A0), the
level number back; a click on one of five buttons (DS:66CA rectangles, DS:66F2 handlers) scrolls; elsewhere,
not in a town or the wilderness, +031FE (a note?). OpenTESArena has an automap panel; UESP an automap page.

## The tools' traps

- Bash heredocs with quotes or backslashes break in this shell: write a script with the Write tool and run it
  (`cat FILE | python -`).
- The Store Python can't read `%LOCALAPPDATA%`: copy traces from `rrc trace SESSION --path` to `.rrc/tmp` first.
- `cargo test -p rrc` uses the debug `clockwork.exe`: `cargo build -p clockwork` first after a Clockwork change.
- Adding a field to a port struct breaks the struct literals in tests (`attack.rs`): `..Default::default()`.
- A new sync point renumbers every session that passes it: `rrc record` the base, then the sessions on it
  (D128 finds their start by cycle and says the new tick).
- A Clockwork change invalidates every snapshot (the source hash): the first `rrc record` of each session runs
  it again (minutes; cell about 6).
- `rrc check` reports `gone_state overlaps level_flat_kinds`: an old, known overlap.
- `rrc compare --lockstep` lists every field's differences past the screen's; `--transplant` stops at the first
  difference, a screen's included.
