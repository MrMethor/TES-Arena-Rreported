# The dungeon's state

Found by the method of Rrecreate's `docs/porting.md`, "How to work": the analysis first, outside sources
(expected, not relied upon), the game's files, runs to confirm. Each item's evidence is in the knowledge.

## The level

- `load_level` (ACD.EXE+0E880, from `world_loop`'s start) reads the level's MIF file in chunks
  (`rrc files cell --file START.MIF`): `MHDR` (61 bytes) into `level_header`, then `LEVL`'s sub-chunks
  `NAME` ("start level 1"), `INFO` ("start.inf"), `NUMF` (7), `TRIG` (160 bytes, 4 a trigger: the
  messages shown at places), `LOCK` (3 bytes: `04 17 0A`, the cell's gate at (4, 23), lock level 10),
  `MAP1` and `FLOR` (each 5000 bytes, 50 x 50 words, compressed; read through `MEM+E0000`).
- The map in memory: a 128 x 128 grid of words in the segment `level_map_segment` holds; `map_cell`
  (ACD.EXE+0F565) reads the cell at (x >> 7, y >> 7). The start level uses 50 x 50 of it; `E000` is outside.
  Walls are `18xx`-`1Dxx` (high byte = low byte); `B0xx` are doors, `B010` the cell's gate, which opening
  turns into `BE10` (the door's state is the high byte); `80xx` and `82xx` are flats (chains, a barrel,
  objects); `0F0F` one special cell. Opening the gate needs the ruby key (the walkthroughs: UESP,
  StrategyWiki); without it, lock-picking fails ("This lock has nothing to fear from you...").
- Coordinates: 128 units a cell; x grows west, y grows south (so the map printed by rows and columns is
  mirrored left to right); `player_angle` 0..511, 0 south, 128 west, 256 north, 384 east.

## The player

- `player_position` (ACD.EXE+47462): x, z (60: the eye height), y; the save format's GAMESTATE
  PlayerX/Z/Y at the same offset from what is otherwise not the save's layout in memory.
- `world_loop`'s step 10 copies it to `moved_position`, calls `move_player` (which calls the movement code
  through a far pointer, then the collision code `+0F9C4`, which uses `map_cell`), and copies it back.

## A pass, in order

`rrc pass cell --tick 404`: from the sync point (`+0A446`, `world_frame_count` + 1), `update_actors` (through
the first `+0A8EF` dispatch, `+047FD`), the 3D view (`+0D4B4` twice, `+0C923`), `move_player`, then the
command keys `+0481E` (through `+0A8EF` at `+0A3EB`), then the wait for the timer.

## Walking

- `input_frame` (`+28262`, the far pointer at `+47DB4`) runs `key_movement` (`+286D3`): an arrow key runs a
  mover with `mouse_x`/`mouse_y` put at the edge of the mover's zone. `move_zones` (static, `+433D8`) is a 3 x 3
  grid over the view: forward-left, forward, forward-right; turn left, none (`0x77E`), turn right; back-left,
  back, back-right.
- The movers: speed = (where the mouse is in the zone << 8) / the zone's size x `max_walk_speed` (30) >> 8;
  turning the same with `turn_speed` (18). Left turns by 18 but Right by 17: the right zone is 84 wide and the
  key puts the mouse at 316, not at its edge (319).
- In water (`world_flags2` 0x10, set by the floor code `+0F9C4`) the walk is a quarter and the turn a half,
  but Argonians (`player_race` 7) walk twice that and turn at full speed.
- `walk` (`+28F80`) scales by `walk_accel` (+0x20 a pass while a key moves, up to 0x100; the command keys take
  0x40 a pass with no movement), then `step_position` (`+0F8E1`): x += 2 x speed x sin(angle) >> 16, y with
  cos, from the sine table at `+46A3C` (640 words; no rounding of sin gives it, so the port loads it from the
  program), and `collide` (`+0F478`): the new position, new x with old y, old x with new y, or the old.
- Each arrow key is read where its own instruction reads it (`+286ED` Up, `+28713` Down, `+28737` Left,
  `+28777` Right, Ctrl at `+2873E`/`+2877E`): a key pressed during the pass is seen by the later reads only.

## Collisions

- `collide` (`+0F478`) tries the new position, the new x with the old y, the old x with the new y, else
  keeps the old. `test_position` (`+0F60A`) asks `creature_in_cell` (`+04009`, through the far pointer at
  DS:CD6A) whether an enemy stands in the cell (`actor_cells`, which `update_actors` fills), then builds
  `collision_grid`: the cell's 16 x 16 sub-cells (8 units) with the 3 x 3 cells' shapes stamped in, shifted
  11 sub-cells toward it (13 for creatures), so walls keep the player 40 units off. Walls are full squares,
  closed doors too, flats a diamond if their record (`flat_records` + `flat_base`) says solid, `Dxxx` the
  diagonals. The tables are static (`collision_neighbours`, `collision_shapes`).
- Quirk collision_stale_registers: `creature_in_cell` reads AX and BX as the previous test left them, so only the first candidate is
  checked against the creatures (the port keeps it).
- A wall in `exit_walls` changes the level; one in `special_walls`, faced (`+0F913`), acts (`cb6a`).

## The mouse

- `update_mouse` (`+08FC8`): INT 33h 03h (`read_mouse`, `+09012`): the buttons into `move_buttons`, x / 2 and
  y into `mouse_x`/`mouse_y`, kept in `mouse_bounds`. `mouse_buttons` (`+28FE5`) notes the buttons released
  this pass (`buttons_released`). The mouse at or below `view_bottom` is on the bar: a release there runs the
  button under it (9 rectangles at DS:5BD2); the crossed swords (`+258A6`) toggle `input_flags` 0x10.

## Combat

- The weapon code (`+038CE`, from the command keys): readied (`input_flags` 0x10), the fists animate
  30 to 32; a right-button drag of 64 mickeys or more starts a swing whose direction, of (x, -y), picks the
  first frame (DS:67CA for kinds 7 to 9); five frames, the fourth tries every actor within 191 units and
  48/512 of the facing, from the view's position (14 units behind the player, `+0A919`).
- A bow (`weapon_kind` 6, `arrowhlf.cfa`; `core/src/combat.rs` `bow`, session `bow`): readied, with the right button held
  and the mouse in no mover's zone (`input_flags` 0x40), an arrow each `bow_cooldown` ((100h - speed) / 16 + 4
  passes, `+0393D`): `arrow_launch` (`+2A06F`) takes the first missile record whose life is 0 (no bound past the
  12), flat 1Bh, +12h FFFEh (no spell record), +16h 400h (its pictures four times), at `moved_position` turned by
  the mouse's x as a thrown spell is, no light, sound 2. Its 200 ahead (+2A0E3) is written over by `record_listed`
  (`+0FDEA`, from the registers kept: quirk `arrow_start_ahead_lost`). It flies as a spell's missile without its
  light; stopped by an enemy in its cell (`missile_blocked`'s AX 1) the player attacks it as a swing does
  (`arrow_hit` `+2A258`, `+03B6D`), by a wall nothing. The bow is drawn (`weapon_draw` `+03B8E`: frame 0 at its CFA's
  place) only with the button let go and no arrow being readied; the interface drawn again puts it away and takes it
  again (`+04E07`).
- `player_flags` 0x10 is the boat (`boat_enter` `+23710`: a wilderness click on a flat numbered `water_flat` or the
  next within two cells, the record's `flags2` without 80h; `boat_leave` `+284A4`): the weapon's page holds
  `boatprol.img` (320 by 78 at (0, 69), its colour 0 left out), which the weapon code draws (`+03966` on the ground,
  `weapon_draw` in the water with `world_flags2` 4000h) instead of a weapon (`Weapon::prow`, the port's own).
  `boat_place` (DS:43CA) is where input_frame's end puts `moved_position` (+28415, its height FFECh), which there
  is the player's place move_player works on (the port's `player.position`). The boat's flat (record first byte 20,
  flags 1) is raised: the floor's walk draws it and its click is that walk's pick.
- The attack (`+2AA10`): location (word % 20), hit (% 256 against the chance), a critical's percentage
  (classes with 0x40), damage (the fists' range 2 to 3, + damage bonus). The side check's result is
  lost to an XOR (`+03B6D`): it reaches only DS:1298, which nothing reads, and its high byte (DS:1299, the level-up page's) is 0 either way, so it changes nothing; the immunity and halving checks read creature record 0 (checks_read_record_0).
- The player's record (DS:01A4) has the creatures' layout; `player_status` is its flags (+0x40D).

## The clock

- `game_minutes` + 1 when `timer_count` is 90 past `minute_start` (`+04BB9`, in the command keys after the
  weapon); split into `game_date` (`+01570`), each changed part running its event. The minute's (`+01644`):
  fatigue (stamina -11), `minute_timers`; the auras' check measures monsters' own coordinates (quirk
  aura_own_coordinates: never in range); random encounters wait while enemies are active (`active_enemies`).
  Fixed, the first active enemy within 200 of the player ends the check unless it is a monster whose race's DS:2DE6
  entry is FEh (races 17, 20, 22, 23), which harms the player 3 of element 4 (`+2A825`, a roll when it goes through)
  from its health; a third attribute of 78 or more takes the 3 whole. Session `auraharm` (questblackgateitem's fire
  daemon, the attribute 40 by an edit) shows the switch at tick 9.
- Creatures wake from flats the 3D view draws: `+25F11`, for each creature flat drawn within 800 units
  and on the level's list (DS:C954), spawns an actor (`+1A314`).

## The creatures

- `update_actors` (`+01854`, first in a pass): the actors' cells, then each actor in use: `update_actor`
  (a monster draws a wandering turn, chases the view's position if it sees the player, within 170 stops
  and one pass in eight starts an attack whose frame 10 bites), the range check (800), the animation
  (one in 32 an idle sound), the side the viewer sees into the state. Then the ambient sound's draw.
- `move_actor` steps twice the speed along the heading through `collide` in creature mode (DS:E3A1: 13
  sub-cells); stuck, it tries 100/512 to either side and picks by the candidates' own coordinates (quirk side_step_own_coordinates).
- The bite (`+2AAE8`): the same hit roll with the player defending (the week's bonus, class C9h's cut to
  an eighth times level + 1, at least 51), the rat's damage `damage_low` + word % range, a 5% disease roll.
- The hit roll takes the defender's armour where the blow lands (`+2B097`'s place, DS:129A; `+1945C`,
  `items::place_armour`): the +4 of the armour worn at that place (category 0, its class the place: 7 a shield's);
  a shield's share at other places (`+18E1A`) and rings' and magic items' (`+19498`) aren't ported, and noted where
  worn. The sheet's armour ratings take the same (`+19059`).
- Creatures wake from flats the 3D view draws (`+25F11`) and go back into them beyond 800 (`+025CE`):
  that needs the ray caster, so comparisons start after the last wake.
- The music (`+22E35`, in the command keys) clears `creature_near` each pass in a dungeon and draws a
  track on a new level.

## Clicks and the view's part in the game

- `core/src/clicks.rs`: a click in the view (ACD.EXE+289DE: the faced wall, the door with its lock and message box), the
  view's pick (ACD.EXE+22DBB) and the command keys' action on it (ACD.EXE+1F4AC, +2998C).
- The 3D view's part in the game is found by walking it in the step as the view does, unpainted
  (`Arena::view_walks`; `view::Walk` with `Painter::paint` false collects a `view::Found`): the floor half's walk's
  wakes (applied before the walls' walk: a wake takes the flat off the map), then the walls' walk's door steps
  (`+0CD89`), wakes (`+0CF96` → `+25F11`), picks (`+0C4BB` → `+22DBB`: `clicks::pick`), the renderer's writes to the
  records it draws (`+0C0F1`: a creature's look, a hit effect's frames and its end), the faced cell and the door found
  (`+0B1AD`: `view_faced`, `view_door`); then the camera cell's text (`+0D39B`: `cell_text_shown`,
  `cell_sound_played`). The last side's kind and facing carry from walk to walk and pass to pass (`side_kind`,
  `side_direction`, `diagonal_direction`: a pit's face takes the kind a door left, `+0B1AD` then keeps it as a door).
  The pictures it measures (sprites' sizes for picks) come from the game's files (`textures::picture`,
  `level_flats`). A message box empties the keyboard's queue with `tick.inputs.write` (D97).
- `hit_effects` is DS:5F6A. `flat_records` is 790 bytes: past them DS:D0B4 is the renderer's scratch and D0B8 the
  flats' pictures (`flat_pictures`, ignored).
