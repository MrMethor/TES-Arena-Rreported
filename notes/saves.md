# Saved games

Found 2026-11-04 from the session `saveload` (from the cell session's tick 656: SAVE GAME into the third slot as
"test", then LOAD GAME of it) with `rrc files saveload --file NAME`; the original's files of that run are in
`.rrc/saves-original/slot2/` (`clockwork run ... --save-changes`; game-derived, never committed).

## What a slot is

Slot N (0 to 9) is the files `*.0N` in the game's folder, and its name in `NAMES.DAT`. The running game keeps its
own state in `*.64` files: saving copies them to `*.0N` (`+2653F`/`+26575`, a file copy), loading copies them back.

- `NAMES.DAT`: 480 bytes, the 10 slots' names, 48 bytes each (DS:9686 + slot × 30h in memory, ACD.EXE+45086 as
  read). The save screen edits the slot's name in a copy (DS:1044) and copies it back.
- `SAVEGAME.0N`, 166,631 bytes, written whole from memory by `+0A94E` (and `+0A665`):

  | offset | bytes | from | loaded back |
  |---|---|---|---|
  | +0 | 64,000 | `view_buffer` (the screen's buffer) | no |
  | +FA00 | 768 | DS:? (`collision_grid`'s address: a palette's size) | no |
  | +FD00 | 3,559 | ACD.EXE+47508 (DS:BB08): the level's and world's state, 22 mapped fields | yes, by `+0A9A6` |
  | +10AE7 | 32,768 | the level's map (`level_map_segment`) | yes, by `+0A72E` |
  | +18AE7 | 32,768 | the floor (`floor_map_segment`) | yes |
  | +20AE7 | 32,768 | linear 0 (a null far pointer: the interrupt table) | no |

- `SAVEENGN.0N`, 17,983 bytes, written by `save_screen` through `+06DDC`, loaded back by `+2631B`:

  | offset | bytes | from |
  |---|---|---|
  | +0 | 3,663 | `player_record` (DS:01A4) on: the record and the world's state after it, 24 mapped fields |
  | +E4F | 8,432 | ACD.EXE+6A360: the 8 enemies' records (`creature_data_segment`) |
  | +2F3F | 5,600 | linear EA000 (the EMS page frame): not known yet |
  | +451F | 288 | ACD.EXE+3AAC0, below the data segment: not known yet |

- Copied between `*.64` and `*.0N`: `AUTOMAP` (131,136; the game menu writes `AUTOMAP.64` each time it opens,
  `+24055`), `CITYDATA` (11,052), `LOG`, `SPELLS` (2,720), `SPELLSG` (10,880), `STATES` (28,800), `IN*`, `RE*`,
  and `WILD001` to `WILD004` (saving copies the game's `WILD00N.RMD`).

Saving is refused in a tavern, store or temple (`location_kind` 4 with DS:0D48 4, 5 or 6). NEW GAME and DROP TO DOS
delete `log.64`, `re*.64` and `in*.64` (`+166D1`).

Loading (`load_screen` +26212): the slot's files copied to `*.64`, `SAVEENGN` read (`+2631B`), `SAVEGAME`'s
blocks read (`+0A9A6`), `player_flags` |= 4000h, and a far call through DS:CD42 that leaves `world_loop` for the
location loop (+00CAD), which builds the level again from the game's files and the saved state.

## The port's design (decided 2026-11-04, with the person: saves loadable both ways)

- The port reads and writes these files with its own code, the layouts as `knowledge/types.toml` has them (the
  mapping stays the comparison's lens, not something the port depends on).
- The bytes of the saved blocks the port doesn't model are carried as they were (from the save it loaded), so a
  save of the original loads and saves again with those bytes unchanged; those the original doesn't read back
  (the screen's buffer, the null pointer's block) are written as well as the port can.
- A port started from a session's tick (`rrc start`) gets those bytes too: `rrc start` writes the original's saved
  blocks from its memory at the tick, and the port starts by loading them, as from a save.
- Loading needs the level built from the game's files and the saved state, as the location loop does: the same
  piece leaving the dungeon and NEW GAME need.
