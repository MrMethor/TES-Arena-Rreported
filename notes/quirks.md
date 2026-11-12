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
| `aura_own_coordinates` | cell |
| `collision_stale_registers` | cell, dungeon |
| `flat_back_last_woken` | cell, dungeon |
| `editor_insert_keeps_zero` | cell, saveload |
| `template_last_part_unpicked` | cell |
| `checks_read_record_0` | bitten, strike, hit-42, dungeon, cell |
| `status_check_bits` | hit-30, heal, cure, cell |
| `armour_never_stops_disease` | bitten, hit-43 |
| `disease_table_overrun` | hit-43, h-20 |
| `item_level_table_overrun` | use, cure |

## Not reached by any session, or not ported

- `cell_text_kind_from_cell`, `single_spell_stale_row`, `renderer_moves_by_record`: the kept path is an `unported` note (the
  original's stale state isn't modelled). `renderer_moves_by_record`'s fix isn't written either: it notes too.
- `key_overflow_marks_last`: the live keyboard's, in `live.rs`; comparisons don't run it.
- `resist_last_spell_level`, `spell_drain_no_clamp`: no session has Spell Shield, Mirror or a spell point transfer that
  overflows; read from the code only.
- `ceiling_skip_fraction`: the renderer's, from before this file.

## Where the port gives way instead

A read the original would make past a table or map, which the port can't reproduce, leaves an `unported` note where it
happens (`crate::unported`), and so does a divide by zero the original would stop on. `rrc compare` shows them; no session has
reached one yet. Not looked through: writes through `.get_mut` that drop silently, and the drawing code's `.get`s, whose
failure shows on the screen wherever a session reaches them.
