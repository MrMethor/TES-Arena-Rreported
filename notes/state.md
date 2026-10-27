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

## Creatures

- `actors` (ACD.EXE+3C4B3): 23 records of 28 bytes, as the save format's NPCs[15] and Enemies[8]:
  [0..14] NPCs, [15..22] enemies. x, z, y at +0, +2, +4; a state byte at +12 (`0xC5`: dead), a frame
  at +13, flags at +15 (`0x4000`: unused), and at +18 the offset of its record in the creature data.
- The creature data: 8 records of 1054 bytes in the segment `creature_data_segment` holds (the save
  format's NPCDATA): hit points at +89, their maximum at +91. The start dungeon's two rats have 4 and 6.
- `update_actors` (ACD.EXE+01854) runs once a pass (through `+0A8EF`, which `world_loop` calls), calls
  `update_actor` for each one in use, which moves it (`move_actor`).

## The random generator

- `random_seed` (ACD.EXE+44BF6), advanced by `random_advance` (×7143469, the high word the result: as
  OpenTESArena's ArenaRandom, and the code multiplies by `0x6D` and `0x2D` in halves; a run: 75 draws in
  3 s). `random_word` hands out words from `random_pool` (on the heap, `random_pool_left` of them) while it
  has some, else advances the seed; `random_reseed` seeds from `+09D64` and fills the pool.

## Combat

- With the fists readied (the crossed swords, at mouse 206,160), a swing is the right button dragged down
  (Clockwork's `{mouse X Y 2}` steps). In `cell`, the ninth swing kills `actors[16]`, a rat of 6 hit points
  (hits at the fifth and ninth: the hit chance is `rnd(256)` against the levels and attributes, per the
  OpenTESArena wiki's Combat page).
