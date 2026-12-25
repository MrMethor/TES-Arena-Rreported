# The original's bugs and their switches (`rrc quirk`, `quirks.toml`)

The register is `quirks.toml`; `rrc quirk` lists each with the port's code that branches on it. This file says how far each
switch has been checked (now also `shown` in `quirks.toml`, Rrecreate D160). A comparison keeps every quirk (`rrc quirk`), so it says nothing of a fix's code:
only `rrc compare SESSION --fix NAME` (Rrecreate D149) runs it. A player flips one with `arena play ... --fix NAME`
(repeatable; a name not in `quirks.toml` is refused). Saves don't record which are on, and there's no menu: Rrecreate's M7.

## Tried: the fix changes what it should

With `rrc compare SESSION --transplant 1 --fields --fix NAME` (`cell` without the transplant), at the first tick that differs:

| Quirk | Session | Tick | Field: original, with the fix |
|---|---|---|---|
| `speeds_by_count` | dungeon | 226 | `actors[16].speed`: 37, 25 |
| `logbook_click_stays` | logbook | 11 | `movement.buttons`: 1, 0 |
| `creature_levels_from_memory` | hit-42 | 53 | `creatures[2].resistance`: 224, 92 |
| `enemy_timers_one_low` | h-32 | 53 | `spells.timers[228]`: 32, 31 |
| `leech_toward_base` | hit-11 | 30 | `creatures[2].attributes[0]`: 51, 25 |
| `poison_period_element` | h-20 | 30 | `spells.status[4]`: 2, 1 |
| `burn_numbers_left_over` | hit-30 | 29 | `spells.status[2]`: 255, 15 |
| `status_second_from_dx` | h-20 | 30 | `spells.status[24]`: 0, 1 |
| `status_kill_stray_cell` | hit-30 | 32 | `floor[5139]`: 1, 58368 |
| `spell_chance_no_text` | cure | 66 | `status.text`: 32586, 31749 |
| `side_step_own_coordinates` | dungeon | 74 | `actors[15].x`: 2393, 2397 |
| `fight_bonus_fifty` | cell | 35 | `player.record.fight_bonus`: 50, 0 |
| `woken_speed_from_floor` | cell | 477 | `actors[15].speed`: 37, 25 |

## Tried: no difference, so the fix's code isn't shown to work

The kept path matches on these sessions; the fix made no difference on them, so either no session reaches the quirk (`rrc quirk`) or
what it changes isn't mapped. Each wants a scenario.

| Quirk | Sessions tried |
|---|---|
| `collision_stale_registers` | cell, dungeon |
| `flat_back_last_woken` | cell, dungeon |
| `editor_insert_keeps_zero` | cell, saveload |
| `template_last_part_unpicked` | cell |
| `checks_read_record_0` | bitten, strike, hit-42, dungeon, cell |
| `status_check_bits` | hit-30, heal, cure, cell |
| `disease_table_overrun` | hit-43, h-20 |

## Not reached by any session, or not ported

- `cell_text_kind_from_cell` (reproduced 2026-11-12): with no entry for the cell, `+00628` shows the text `+006BE` last placed
  (`level_text_place`, DS:7C60, mapped) for the cell's key from 4 on, and for 5 takes the word past `level_texts`; SI is
  `cell_text_entry` (DS:3D44, mapped). Two cases stay notes: a level with no texts (SI the view's) and cell 3 (BX the
  view's). No session reaches it, nor can one (2026-12-25): the view (`+0D39B`) calls `+00628` only for a camera
  cell (DS:CCA4, DS:CCA6) with an entry, and `player_cell` there is +0C960's, the same cell but from a cell x of 128
  on (x doubled in its low byte); no level can be that wide, the map's segment (+0E89E, 8000h bytes) holding
  128 cells a row. Shown by a port test
  (`a_cell_without_its_text_both_ways`); the port passes the text's task +0C960's form.
- `single_spell_stale_row`: the kept path is a note. The row is DS:1044's first byte (`text_buffer_first`, ignored), which
  about ten routines write their texts to: `interface_redraw`'s name (+1650C, a strcpy), the status's time (+01508),
  the creation's choice box (+13EF9) and name prompt (+17574), the story (+1431E), rest's question (+16140) and status
  line (+15F99), a place spell's clicks left (+28E12), a key's message (+248B3 on), the save screen's copy (+2603F), the
  sheet's stats (+12721), the automap's file read (+032FE), light_by_hour outdoors, `+26C83`'s item text, and the spell
  list's rows (+00C36). Reproducing it means the port keeps that byte through all of them (found with `rrc watch
  SESSION text_buffer_first`, 2026-11-12); most of their texts aren't made by the port yet.
- `renderer_moves_by_record` (ported 2026-11-23, shop's tick 11): `+0C29E` moves a record by the words at the sine
  table's place plus the record's address (DS:B03C + BX, DS:B13C + BX), not its angle's. For actors (DS:0AB3, 28
  bytes each) x reads DS:BAEF + 28i and y DS:BBEF + 28i: DS:BAEE..BAF1 is the last face's steps (`face_steps`,
  mapped, kept by the walk), the rest the game's block from DS:BB08 (the level's lights, the moving lights...), which
  the port makes from its state as a save does (`Arena::game_block`) when a record asks. Missiles' (DS:7DBC) and hit
  effects' (DS:5F6A) read places the port doesn't keep: a note. The fix moves by the sine of the record's angle.
- `citizen_release_clears_memory` (2026-11-23, the town sessions): an actor out of range is released (`+0269E`,
  `status_release` +2EC54) whatever it is; a citizen's data is a seed, so the low byte cleared at the creature
  segment (4E6Bh, ACD.EXE+4D530) + data + 40Dh lands elsewhere: below 20F0h in another creature record's bytes, to
  2E10h in what follows the records, then in the draw buffer (514C:0000). update_actors runs before the view is
  drawn, so a byte of the view's rows changes nothing; the interface's rows (data from E083h) and the records' other
  bytes are notes. No session showed a field it changed.
- `key_overflow_marks_last`: the live keyboard's, in `live.rs`; comparisons don't run it. Shown by a port test
  (`a_press_past_a_full_queue_both_ways`), from the ring's middle: from its start the overflow never comes, the full
  test comparing the pointer before it wraps (`key_ring_full_unwrapped`, found 2026-12-25 writing that test, shown by
  `a_full_ring_from_its_start_both_ways`).
- `resist_last_spell_level`, `spell_drain_no_clamp`: no session has Spell Shield, Mirror or a spell point transfer that
  overflows; read from the code only.

## Taken out of the register (2026-11-12, Rrecreate D163)

A bug of the original that changes nothing the game does is not registered: `side_check_lost` (a result only DS:1298
gets, which nothing reads), `ceiling_skip_fraction` (a texture step in the ceiling's drawing, drawn as the original
does) and `sample_format_wrong_segment` (what the sound driver is handed; the port plays the sample from its file).

## Where the port gives way instead

A read the original would make past a table or map, which the port can't reproduce, leaves an `unported` note where it
happens (`crate::unported`), and so does a divide by zero the original would stop on. `rrc compare` shows them; no session has
reached one yet. Not looked through: writes through `.get_mut` that drop silently, and the drawing code's `.get`s, whose
failure shows on the screen wherever a session reaches them.
