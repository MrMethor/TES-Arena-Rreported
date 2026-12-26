# Saved games

Found 2026-11-04 from the session `saveload` (from the cell session's tick 656: SAVE GAME into the third slot as
"test", then LOAD GAME of it) with `rrc files saveload --file NAME`; the original's files of that run are in
`.rrc/saves-original/slot2/` (`clockwork run ... --save-changes`; game-derived, never committed).

## Outside sources (checked 2026-11-04)

- `prior-art:OpenTESArena` (`OpenTESArena/src/Assets/ArenaTypes.h`, `SaveGame`, `SaveEngine`, `Names`): agrees on
  the sizes (166,631; 17,983; 480 as 10 × 48) and on SAVEGAME's order: a 320 × 200 screen, a 256 × 3 palette (the
  768 bytes at +FA00), the game state, then 128 × 128 × 3 words of level (the map, the floor, and a third layer,
  MAP2: our dungeon has none, so the original writes it from a null pointer). Its 1,054-byte record (`NPCData`)
  agrees with the knowledge's `creature`: seed, race +4, class +5, level +6, female +7, home city +8, a 32-byte
  name +9 (for a creature, its own data: the knowledge's damage at +9, +10), attributes +41, base attributes +49,
  16 derived values from +57 (`+14F61`'s), hp +89, its most +91, stamina +93, spell points +102, their most +104,
  face +107, 40 items from +110, the spells' count +870 and 160 ids, gold +1031, experience +1033. Its 19-byte
  item: slot id +0, weight +1, hands +3 (the knowledge's `hands`), two parameters +4, +5 (the damage), condition
  +6 and its most +8, price +10, flags +14, `x` +15, material +16, `y` +17, attribute +18 (the magic effect's
  bytes `item_wear` reads). It doesn't decrypt SAVEENGN's player block: the XOR (`save_crypt`, +26802) is the
  original's, confirmed on its slot.
- `prior-art:UESP` (Arena:Files): NAMES.DAT's names are 48 bytes padded with zeros, and nothing ties them to the
  files; a slot's files share its extension.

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
  | +2F3F | 5,600 | linear EA000 (the EMS page frame): the piles of gold and items (`pile_table`, EMS#1+6A000), 200 of 28 bytes |
  | +451F | 288 | ACD.EXE+3AAC0, below the data segment: not known yet |

- Copied between `*.64` and `*.0N`: `AUTOMAP` (131,136; the game menu writes `AUTOMAP.64` each time it opens,
  `+24055`), `CITYDATA` (11,052), `LOG`, `SPELLS` (2,720), `SPELLSG` (10,880), `STATES` (28,800), `IN*`, `RE*`,
  and `WILD001` to `WILD004` (saving copies the game's `WILD00N.RMD`).

Saving is refused in a tavern, store or temple (`location_kind` 4 with DS:0D48 4, 5 or 6): `+26001`'s message box, "You cannot save in a tavern, store or temple..." (DS:5ED1) in DS:102C's font, DS:1036's tiles and colour D4h, on the clip as it is, and the menu closes (`saving::save_release`; session `savestore`, from `shop`'s end, matches whole, lockstep too). NEW GAME
deletes `log.64`, `re*.64` and `in*.64` (`+166D1`); DROP TO DOS deletes `in*.64`, `re*.64`, `eq*.??`, `gl*.??` and
`*.$*` and leaves `log.64` (`+220CD` never returns to the menu's own deletions: `systems.md`).

Loading (`load_screen` +26212): the slot's files copied to `*.64`, `SAVEENGN` read (`+2631B`), `SAVEGAME`'s
blocks read (`+0A9A6`), `player_flags` |= 4000h, and a far call through DS:CD42 that leaves `world_loop` for the
location loop (+00CAD), which builds the level again from the game's files and the saved state.

## The port's design (decided 2026-11-04, with the person: saves loadable both ways)

- The port reads and writes these files with its own code, the layouts as `knowledge/types.toml` has them (the
  mapping stays the comparison's lens, not something the port depends on).
- The bytes of the saved blocks the port doesn't model are carried as they were (from the save it loaded), so a
  save of the original loads and saves again with those bytes unchanged; those the original doesn't read back
  (the screen's buffer, the null pointer's block) are written as well as the port can.
- What of those blocks nothing in the game reads is still written as the original writes it (2026-12-26): DS:05DE (`walk_direction`,
  the way `move_forward` and `move_back` last walked, +28801, +28856), DS:C294 (the level's name, its MIF's NAME chunk, +0EA67),
  DS:C8A7[n] (the place of `*TEXT n` among the INF's texts, +0EE6E), DS:C3C5 (1, `world_setup` +22A40) and DS:C3D6 (the view's
  middle, +0A5F2). Two lists there are scratch, ignored: `moving_lights_packed` (DS:BBCC) and `spell_targets` (DS:0D5A).
- Every field `mapping.toml` maps into the saved blocks is written over the carried bytes and read back from them
  (`saves::FIELDS`; the test `every_mapped_field_in_the_saved_blocks_is_saved` refuses one left out). Found by
  `hagglesave` (the store left, then a save): ten mapped fields were left out (the song playing, the INF's name, the
  weather, the status timer, the interface's redraw bit, the last cast's cost, the moving lights and walls, the walk's
  base speed), so the save had them as the transplant carried them; and two unmapped places the save holds: the
  camera's light (DS:C3DE, `camera_light`, x and y from `moved_position` at each pass's top, +0A2EC) and the INF's
  `@SOUND` numbers (DS:C867, `inf_sound_numbers`, +0EDAD), now the port's `sight.camera` and `level.sound_numbers`.
- A port started from a session's tick (`rrc start`) gets those bytes too: `rrc start` writes the original's saved
  blocks from its memory at the tick, and the port starts by loading them, as from a save.
- Loading needs the level built from the game's files and the saved state, as the location loop does: the same
  piece leaving the dungeon and NEW GAME need.
