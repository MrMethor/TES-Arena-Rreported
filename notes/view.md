# The 3D view: what it draws and how (M6)

The renderer the port is porting, function by function, as `rrc compare` names it at a frame that differs
(Rrecreate D107). Inventory: `rrc pass cell --tick 2 --in ACD.EXE+0C923
--functions` (and `--in ACD.EXE+0D4B4`), D109. The disassembly is read with `rrc show ID --asm`.

## The pass

In `world_loop`'s pass, after the actors (`rrc pass cell --tick 2`):

1. Set-up: `+0E12E`, `+0B4E8`, `+0A483` (`+0DFDB`), `+05C8A` (an EMS page mapped), `+0E106`.
2. `+0D4B4(0)` then `+0D4B4(-1)`: the floor half, then the ceiling half (the argument's sign), each side of
   the horizon `DS:C3D8`. The first also walks the cells (`+0C923`) and `+0B358`, `+0B4E8`. Each then draws
   its plane's rows (`+0DC67`, ×1300 `+0DD85`/`+0DDAA`) and columns (`+0D78C` ×65).
3. `+0C923` again (the cells), `+0B4F5`, `+0B358`.
4. ... `move_player`, the command keys ...
5. `+0A7B4`: the view's rectangle (`clip_rect`, DS:A914) copied from the off-screen buffer (its segment at
   DS:A900, which holds the whole screen: `ACD.EXE+50340`) to A000, rows through the table of row offsets at
   DS:A6A0 (y × 320). With `DS:CB68` nonzero, a scaled copy (a screen effect).

## What each function does (as read)

- `+0D4B4` (670 bytes), a half of the view: with `world_flags` & 40h, the half below the horizon filled with
  `C3C6` (`+09A72`: a rectangle filled with `DS:9288`); with `world_flags` & 4000h, the half above with
  `C3C7`; else the cells walked (`+0C923`) at twice the view distance `DS:C394` (a quarter, with the camera's
  height `moved_position[+2]` below 0, and `world_flags` | 20h), then the plane's rows.
- `+0C923`: the cells' walk set up: `player_cell` from `moved_position` (x >> 7, y >> 7), DS:CCA4/CCA6 the
  camera's cell, DS:CB92 = DS:CCCA = FFFFh, DS:CD14 = F830h; `+0C980`; then `map_cell` at the camera, its word
  into DS:CB6C.
- `+0C980`: the cells around the camera in square rings, from `DS:C394` cells out inward (for each ring r
  and each a in 0..=r: (±r, ±a) and (±a, ±r)), each through `+0C9FF`; the camera's own cell last; then, with
  `world_flags` & 20h, `+0D39B` at the camera's cell. Far to near: the painter's order.
- `+0C9FF` (dx, dy), a cell: skipped outside the map (`level_header` +21, +23) and if it is the last one done;
  its map word (`level_map_segment`, (y << 8) + 2x): `+0CB20` with DS:D7AC.. the wall's heights (DS:D80A,
  D80A + D80C), BP = D27A; with `world_flags` & 4 again with heights FF39h/FF9Dh (BP = D22B); its floor word
  (`floor_map_segment`): a flat on it (`+0CFBA`), water or lava from `floor_limit` (DS:CB5B); unless
  `world_flags` & 20h, `+0D0A1` with heights FFFEh/62h; else `+0C032`.
- `+0AB37`, a wall's face (SI: its record, the corners at +0, +4, +8, +0C (x, y each), the texture's offset
  at +10h): with DS:BA80 and BA82, the corners' y less 2; nothing if it is outside the clip's columns;
  `+0AFD6` sets it up (none: nothing); the column drawer CS:B1AB is `+0B835`, or `+0B96E` with DS:BB04;
  DS:BAEC = 0, DS:BB00 = 8AD0h, DS:BAF4 = F000h; with DS:CB38 >= 1 and DS:CCC4 (an animated texture?):
  `+0BAF3`, its 4 KB copied from DS:CCC2's segment to DS:BA56's at 1000h, DS:9030 = DS:BA56 for the face,
  [si+10h] = 0, DS:BAF4 = 1000h. Nearer than 500 (DS:BAC6 <= 1F4h): `+0BBB6` draws it; else column by
  column: `+0AE59` (CF: done), then the drawer with SI = [si+10h] + DS:BAEA, DX = DS:BAE6.
- `+0CB20` (ES:DI the cell's map word, BP the side's callback: D27A for walls, D22B for the second pass with
  `world_flags` & 4 and 20h), a map cell's walls: DS:D810 = 10000; an empty cell: only its cap (below); else
  its north/south side towards the camera (DX = 2 and the neighbour +100h if the cell's y is less than the
  camera cell's, else DX = 0 and -100h; D742 = D743 = 0) through `+0CC63`; with D742 = 1 nothing more; its
  east/west side (DX = 1, +2 if the cell's x is less, else 3, -2; D743 = 1) through `+0CC63`; with D742 > 1
  (and BP = D27A) its top or bottom cap (`+0CBFF`) by the camera's z against D802 / D800; then (0CBCF), with
  the camera's z above D810 (-D7AC, set by `+0D27A`), the cap of a solid cell (word > 0, both bytes equal) or
  of DS:D748's layer, at D810's height.
- `+0CC63` (ES:DI the cell, BX the neighbour's offset, DX the side), a side, read to +0CDFD: CCF8 = 0, CB37 =
  0. With `world_flags2` & 4 (the second layer): an empty cell: nothing; the heights from the words' bits
  8080h (D741 the cell's, D73F the neighbour's + 1, D740 the difference) decide. Else: a solid neighbour
  (both bytes equal, positive) or one of type (>> 12) 0Dh hides the side. A cell with bit 15 (type >> 12):
  9, see-through (CB37 = 9, BA7F = 1; with `world_flags` & 20h only; with `world_flags2` & 200h, not
  against the same); 8, a flat (D742 = 1, `+0CF96`: the creatures' wake, `+25F11` through `+0A8EF`); 0Ah
  (`world_flags` & 20h), a raised piece (CB37 = 0Ah, D742 = 1, CCF8 = the word's bits 6-7, BA7F = 3); 0Bh, a
  door (CB37 = 0Bh, BA7F = 1, CB38 = its bits 6-7, CCC4 = 0; with the high byte's low bits (it is opening,
  `world_flags` | 1000h): within 2 cells of the camera, CX = 8001h; else CX = 1, or -1 with bit 0 (DL = 1),
  and otherwise the hook slot DS:CD46 through `+0A8EF` (a sound) with DS:C3C8[bits 6-7]; the open amount
  (al >> 1) + CL, at most 7 (at 7 and far, DL = 1: closing; at 0, DL = 0 and the hook with DS:C3BC); CCC4 =
  it, the high byte B0h | it << 1 | DL: the `view_doors` hook's writes, D98; a door seen on two sides moves
  twice a pass); 0Dh (`world_flags` & 20h), a diagonal (CB37 = 0Dh, D742 = 1, the side 2 if the high byte's
  bit 0, else 0; D808 = CCF8, CCF8 = -2); other kinds: nothing. A cell without bit 15 (+0CE61, `world_flags`
  & 20h only): both bytes equal, a wall; else a raised platform: the high byte's bits 0-2 index the words
  DS:CB94 (its bottom, D800; the loader's copy of DS:CC04, scaled with `world_flags2` & 200h) and CC74 (& 3Fh:
  D80E), bits 3-6 the bytes CC94 (the texture's height, CS:AA9E; AAA0 = 40h - it - D80E) and the words CBC4
  (its thickness: D802 = it + D800); the heights -D802 and -D800; the low byte's bits 4-7 the cap's texture
  (DS:CB39, D804: the INF's `*BOXCAP`), bits 0-3 the side's (DS:CB49: `*BOXSIDE`); D742 = 2. Then (+0CF20):
  with the low byte's bits 6-7, `+0D3F9` (a cell's own light: DS:C2C2 lists 16 cells, their levels at +40h step
  towards 13 or 0 once a pass, and the next face takes it: CB59 | 1, CB5A); the texture the low byte & 3Fh;
  the heights D80A, D80A + D80C (a raised piece's lowered by ((high & 0Fh) >> 1) << 3, × 4 - 8 with
  `world_flags` & 4); BX = the side, `call bp`; CS:AA9E = 40h, AAA0 = 0 again.
- `+0D27A` (AL the texture + 1, BX the side 0 to 3), a cell side's quad: the face's direction DS:CCF8 = the
  side (unless CCF8 = -2; with BA7F = 2, BA7F = 1 and CCF8 = -1: no facing test); D7D2 = the texture (the
  screen face's [si+10h], SI = D7C2); the corners: the cell's origin (A84A, A84E × 128) plus the side's
  offsets, 4 words at DS:D74A + side × 8 (+20h with CCF8 < 0; with CCF8 = -2, CCF8 = D808 and +40h):
  ACD.EXE+4914A in the program; side 1 swaps the y's, side 2 the x's; the world quad DI = D7AA: (x0, D7AC
  top z, y0), (x1, D7B2, y1), (x1, D7B8 bottom z, y1), (x0, D7BE, y0), the heights set by the caller; D810 =
  -D7AC; with `world_flags` & 1000h, `+0D344` first (then cleared, CCF8 = -1); `+0AC13`.
- `+0D0A1` (ES:DI the floor word), a pit's sides: a floor cell under `floor_limit` with a neighbour (towards
  the camera, east/west then north/south) at or over it (water, lava): the neighbour's side, its texture
  from the table DS:C92F at (its floor's high byte - DS:9031 - 0Ch), BA7F = 1 (unless `world_flags` & 4
  without `world_flags2` & 200h), heights FFFEh / 62h (the second with BA82 = 1), through `+0D27A`; at or
  over the limit itself, with the camera below 0 and a solid map cell over it: its cap (`+0CBFF`, D804 =
  CD06).
- `+0B835`, a column (ported, `view::column`): AX = x, BX = the top row, CX = the bottom (exclusive), SI = the
  first texel, DX = the light table; the texture's height CS:AA9E, its column's offset CS:AAA0. The step is
  (height << 16) / rows; rows above the clip's top skipped (v += step × rows), the bottom clipped to
  `clip_rect[+6]` (that row isn't drawn). Each texel from DS:9030's segment through a light table in the same
  segment (`xlat`), the tables DX and DS:BAE8 swapped every row (BAE8 keeps the last: it carries into the next
  column), the first by the parity of x xor the first row. DS:BA7F: colour 0 left out; `world_flags` &
  8000h: unlit (no tables). No rows: CF (the face is done).
- `+0AFD6`, a face set up (ported, `Stepper::new`): the top edge from corner 0 to 1 (DS:CD08 x0, CD0A dx,
  CD0C top0, CD0E dtop), the bottom edge's rows from corner 3 to 2 (CD10, CD12); its steps (BAEE, BAF0) the
  longer of |dx| and |dtop|, `world_flags` & 2 when x is (x-major); the light's step A860 = (DX << 8) / steps,
  DX the caller's (and BA98 = DX). None: AX = 0.
- `+0AE59`, the next column (ported, `Stepper::next`): step i (BAEC) to steps; the texture column BAEA =
  ((i << 6) / steps × (BAFC >> 6)) & FC0h + BAFE (FC0h past 1000h; a face over the whole texture ends on
  column 0: 64 × 64 wraps); t = (i << 12) / steps; x = x0 + (i, or t × dx >> 12); passed over at the last x
  (BB00) or out of the clip's columns (the light moves on there only); the top likewise, the bottom t × dbottom
  >> 12 + bottom0; the light A85E += A860, its level (>> 8): 14 and up passed over, 13 (not transparent) drawn
  dark (`+0B7DC`), else the tables BAE6 = BAE8 = level × 256 + BAF4 (F000h: 13 tables at the segment's top).
- `+0BBB6`, a near face (read to +0BD50): perspective-correct. DS:92A0.. (`collision_grid`'s bytes, reused as
  scratch: 199 dwords set to FFFFFFFFh) becomes a table of each screen column's texture column; DS:BA81 = 1
  (the first column not placed yet). For each of the face's texture columns (BAFC >> 6 of them, +1): its
  lateral position BA90:BA92 (BAC4 << 12, stepped by BA88 = (BAB8 << 12) / columns) and depth BA94 ((BAC6 +
  30) << 12, stepped by BA8C = (BABA << 12) / columns) give the screen x = (lateral >> 12) × DS:CCF4 /
  (depth >> 12) + DS:C3D6; the first placed (BAA8, clipped to the clip's left) keeps the depth in BAAA; from
  there each x's entry (x - BAA8) is DI, the texture column (from BAAC, + BAAE each), gaps filled back to the
  last entry; past the clip's right, the table runs to its edge; at the end, to the face's right corner
  ([si+4]). BAB0: the table's length (none: done). Then (ported, `view::near_face`): the top and bottom
  heights BA9C, BA9E projected (`+0E032`) at the first placed column's depth (BAAA) and at the last's (BA94),
  plus the horizon; their steps over the columns ((delta << 6) / BAB0, at least 2; 10.6, accumulated before
  each column's use); the light's step (BA98 << 8) / (BAB0 + 2); the columns clipped at the clip's right;
  the tables BAE6 = min(A85E & FF00h, D00h) + BAF4, BAE8 the same at A85E + BA86 (a dither of two levels),
  again after each column; each column's texture column from the table (FC0h past 1000h) + BA9A, drawn
  through CS:B1AB (its CF unread).
- `+0B210`, a face (SI: its record; DX: the light's span, kept in A860): nothing if its columns ([si],
  [si+4]) are all left of the clip's left or right of its right; `+0B1AD`; with DS:BA80, drawn now
  (`+0AB37`); else recorded for later at the far pointer DS:CD7A (`+0B327` after): its 16 bytes of corners,
  AX, BB04 << 8 | BAF2, BAFE, BAFC (| 8000h if transparent, BA7F), A85E, A860, CB38 | CCC4 << 8, BA9C,
  BA9E, BAC4, BAC6, BAB8, BABA, BAAC, BAAE, CS:AA9E, CS:AAA0. (`+0B358` draws the list, presumably.)
- `+0B1AD`, the view's pick: with DS:CB37 = 0Bh, the face's columns (CCB2, CCB4), its cell (A84A, A84E to
  CCB6, CCB8) and map offset (CCCA to CCC8); else CB38 = FFh. If the mouse's x (`mouse_x`) is in the face's
  columns (and with CB37 = 0Ah, its map word has bit 100h): DS:CB92 = the cell's map offset. This is the
  renderer feeding the logic (the `view_*` inputs today, D96): the port's view splits into its geometry (the
  faces, the pick, the creatures woken: logic, in the step) and its pixels (the presentation).
- The face pipeline for a wall (`rrc pass cell --tick 2 --in ACD.EXE+0D27A --depth 4`): `+0D27A` (from
  `+0D0A1`) → `+0AC13`: `+0AE0D`, `+093BC` ×2, `+0B049`, `+0ADD4` ×2 (`+0E032`), `+05C8A`, `+0B649` (`+0B6AB`,
  `+0B6EB` ×2), `+0B210`.
- `+0AC13`, a wall quad to a screen face (DI: the quad in the world, SI: the screen face): `+0AE0D` (CF:
  turned away, done); DS:BB02 = 8 (2 with `world_flags` & 4); the world corners kept ([si+18h] x0, [si+1Ah]
  x1, [si+14h] y0, [si+16h] y1); each corner relative to the camera (x - `moved_position`, z +
  `moved_position[+2]`, y - `moved_position[+4]`), rotated by `player_angle` (`+093BC`), 30 nearer: the quad
  becomes four vertices of (lateral, z, depth), 6 bytes each: v0 (top, first), v1 (top, second), v2 (bottom,
  second), v3 (bottom, first), the input's [di+2] the top's z and [di+0Eh] the bottom's; `+0B049` (CF: done)
  clips it to the near plane; the tops projected by `+0ADD4` (CF: done) to [si] (x0, top0) and [si+4] (x1,
  top1), the bottoms by z × CCF6 / (depth + 30) + horizon to [si+0Ah] (bottom1), [si+0Eh] (bottom0), [si+8]
  = x1, [si+0Ch] = x0; nothing if both bottoms are at or above the clip's top; BA9C, BA9E the top's and
  bottom's z; the texture from BAFE by +40h (BAAC, BAAE), or, if x0 > x1, from v1 back, from 1000h by -40h;
  x0 = x1: done; BAC4/BAB8 the lateral and its delta, BAC6/BABA the depth and its; the texture [si+10h]:
  index / 15 + DS:C8F0 the EMS page (BAF2, mapped by `+05C8A`), index % 15 × 1000h its offset (15 textures of
  64 × 64 a page, the light tables from F000h); lit (`world_flags` & 8000h clear): `+0B649` (CF: done; AX:
  the light's span); `+0B210`; DS:BA7F = 0.
- `+0AE0D`, the facing test: the quad's midpoint (BAF6 = (x0 + x1) / 2, BAF8 = (y0 + y1) / 2); CH = 40h if
  the midpoint's x less the camera's is not negative, else C0h; CL = 80h if its y's is not, else 0; with the
  face's direction DS:CCF8 (0 to 3, × 40h) matching CH or CL: CF (turned away). Skipped with CCF8 <= -1 or
  DS:CB37 = 0Dh. (`+0B7A9`'s test is the other way round: a light's position less the midpoint's.)
- `+093BC`, a rotation (DI the angle, doubled: T[a] is the word at DS:B03C + 2a = ACD.EXE+46A3C, the port's
  sine table already; T[a + 128] a quarter turn on): x, y doubled; x' = hi(2x × T[a + 128]) + hi(2y × -T[a])
  (-8000h negated is 7FFFh), y' = hi(2x × T[a]) + hi(2y × T[a + 128]); 16-bit `imul` high words.
- `+0B049`, the near clip (ported, `Quad::clip`), at depth 2: both top corners at 2 or beyond: the whole
  texture (BAFE 0, BAFC 1000h); else, the length L = max(|lateral0 - lateral1|, |depth0 - depth1|); with
  depth1 > 2, v0 (and v3) moved onto the plane from v1 (`+0E045`, `+0B145`), BAFC = ((L' << 6) / L) << 6,
  BAFE = 1000h - BAFC; with depth0 > 2, v1 (and v2) from v0, BAFE 0, BAFC the same; else none (CF).
- `+0E045` (DI = 2): the lateral where a to b meets the plane, a + (b - a)(2 - a.depth) / (b.depth -
  a.depth), 20 for a zero denominator; `+0B145`: pushed out to at least 35 either side (ported, `intersect`).
- `+0ADD4`, a corner projected: lateral outside -3500..3500: CF; at depth 30, the lateral clamped to ±30;
  `+0E032`, + DS:C3D6, + DS:C3D8.
- `+0B649`, a face's light: DS:CB59 bit 0 (cleared): A85E = CB5A << 8, the span 0; else BA7E = CCF8 << 6,
  the midpoint (BAF6, BAF8), `+0B6AB` (which lights reach it: flags at DS:C997, one for each of the lights
  at DS:C3DE (count C3DC, 6 bytes each) and at DS:BBCC (count BC8C), from `+0B7A9`'s CF); the first corner's
  level (`+0B6EB`, CF: done) into A85E (<< 8), the span the second's less the first's.
- `+0B6EB`, the light at a point: the least of `+0B720` over the lights at C3DE and at BBCC (BAFA = 14, the
  darkest).
- `+0B720`, over the lights from SI (6 bytes each: x, y, radius), CX of them, their flags from DI: each
  light's distance max(|dx|, |dy|) + min / 4 (`shr 2`), its level `+0B777`; with its flag, + DS:BB02 (8; 2
  with `world_flags` & 4), C8E9 if that reaches C8E7; the least into BAFA; returned: BAFA, or C8E9 if it
  reaches C8E7 (CF never set).
- `+0B777` (AX the distance, CX the radius): beyond the radius: C8EB (CF); less half the radius: below 0,
  level 0; else (d - r/2) / max((r/2) / 13, 1) + 1, C8EB (CF) if it reaches C8E7.
- `+0B7A9` (a light's x, y): which side of the face's midpoint (BAF6, BAF8) it is (CH C0h if the light's x
  less the midpoint's is not negative, else 40h; CL 0 if its y's is not, else 80h); CF if a side matches
  BA7E (the face's direction << 6): a light behind the face, dimmer. No flag with CCF8 = -1 or CB37 = 0Dh.
- The lights: DS:C3DE (count C3DC) and DS:BBCC (count BC8C, not found yet), and the levels C8E7 (the most),
  C8E9 (one reaching it), C8EB (out of range) (`light_levels`, set by `+00390`). The first light is the
  camera's: world_loop sets its x, y (`camera_light`, the port's `sight.camera`) from `moved_position` each pass (+0A2EF), command_keys its radius
  (`light_radius`, +048FB: 140h, or with `player_record` +1050 & 100h from a far record's +22h). `+0E12E`, when
  the camera's 512-unit block ((x >> 9) + (y >> 9), DS:C8ED) changes: C3DC = 1, then each of the level's
  lights (`level_light_count` at DS:BC90: the MIF's LITE chunk, or `+0081A`) whose distance (max + min / 4)
  from the camera is under DS:C396 (800h), its radius less a quarter and an eighth.
- `+0E032` (ported, `Projection::heights`): AX × DS:CCF4 / CX, BX × DS:CCF6 / CX (16-bit signed).
- `+0B7DC` (ported, `view::dark_column`): x AX, rows BX to CX (inclusive, clipped; nothing past the clip)
  filled with DS:C3C6 through generated code (DS:CD8E: an unrolled store, cut short by a RET at 5 × rows).
- The texture segment (DS:9030, an EMS page frame: E000h) holds the textures and the light tables. The INF
  loader (`+0EC03`, at a level's start) reads the INF's lines (`+0F1DE`: blanks and `#` comments skipped):
  `@` a section (its 4th character: `A` FLATS, `U` SOUND, `X` TEXT each read to the next section; `O` FLOORS
  and `L` WALLS set and clear DS:C8EF bit 7, which `+0F0BC` reads with its low bits, never set: no effect); `*`
  a keyword (DS:E35B, 10: CEILING, DRYCHASM, WETCHASM, LAVACHASM, LEVELUP, LEVELDOWN, MENU, BOXSIDE, BOXCAP,
  TOP), most marking the next texture (DS:A29D) and keeping its number (C92F.., exit_walls, CB49, CB39, CD06);
  any other line names a texture file, which `+0F0BC` reads 4 KB at a time, each a texture, turned to columns
  (`+0B15B`), 15 a page from DS:C8F0's (A86A counts them from 1, A868 the offset). With `world_flags2` & 400h
  only the marked ones are read; the others keep what EMS held. `+0B174` puts the light tables in each page at
  F000h: NORMAL.LGT's 13 (DS:1A6D's file, which `+00B89` reads and `+0AAA2` copies to DS:CCC2's block), then 3
  all of DS:C3C6. The port's `core/src/textures.rs`.
- The faces' list (`+0B210`, `+0B327`, ring of 50-byte records at DS:CD76's far pointer, DS:CB8C long, BAC8
  of them from BB06) is off in the cell session: DS:CB8C = 0 (`+0A561` allocates none) and DS:BA80 = 1, so
  each face is drawn as it comes. Otherwise `+0B4F5` takes out faces the nearer ones cover (each corner
  inside a nearer wall's sure rectangle sets a bit of its +12h; all four: gone) and `+0B358` draws them,
  walls through `+0AB37`, flats (8765h at +16h) through `+0C0CE` / `+0D18E`, caps (8766h at +1Ah) `+0FF26`.
- The floor and the ceiling (`core/src/planes.rs`): `+0D4B4`'s halves. The floor's: `+0DEA8` first (with
  `liquid_seen` nonzero and DS:C8F2 not negative, the frame `water_frame` (one on, of 5, each such pass; a door's
  way out draws the building's view at the loop's top and the level's first, so two: `ViewStart`'s `before`,
  questagamanus's tick 17) of `+0DFDB`'s animation, waterani.rci for liquid 1 or outdoors, else lavaani.rci, into the half's rows; with
  it zero, the half dark), `+0DFA2` (the half above dark with the camera under the floor), the cells' walk
  without 20h (pits, flats: not ported), then the rows (+0D5BB) with the camera above the floor. The
  ceiling's (unless `world_flags` & 44h or DS:CB5C, the INF's `*CEILING`'s third number): with
  `world_flags2` & 8 the half filled with C3C7, else its rows. +0D5BB: 16 rows about the horizon dark (unless
  `world_flags` & 8004h), then from the 8th row out each row cast (`+0D78C`) from a table of the rows' ends
  (`+0DA8E` the floor's, with the camera's height; `+0DB78` the ceiling's, with the walls' height less it, the
  product's high word dropped; both for rows r = 2.. from the horizon: depth = height × CCF6 / r, the clip's
  edges' laterals depth × (edge - centre) / CCF4, turned by 1FFh - the angle, halved), which the turns and
  moves rebuild (`input_frame` +283F8, `turn_left`, `+0F9C4`: so the view draws with the last pass's). The
  light along a row (`+0DC67`): 8 stretches of 40 pixels, the table at each end (`+0DD85`: from the 13th,
  the least of each light's (max + min / 4 within the radius; within half of it the first, else (d - half)
  × 13 / half), at most `light_levels`' first; tables DS:CCD2 = F010h + level × 100h) and the step between
  ((end - start) / ((right - left) >> 4)), 32 bytes a row, a row's last end its next's start. `+0D78C`
  (lit): u, v in 16.16 (halved units, from the camera's halved place), stepped two pixels a texel; the
  floor: the cell under it (FLOR's high byte the texture's segment in the page frame, E0h the first) or
  nothing at or past `floor_limit` (the background shows); the ceiling: DS:CB64's texture (`ceiling_texture`: the INF's
  `*CEILING`'s next texture; an INF without the line, 16 of the game's, leaves the last level's, at power-on the frame's
  first, +21F34: quirk `ceiling_texture_kept_past_its_level`), a stretch at the 13th level at both ends (or
  with no step) filled with 70h and u moved on by DS:D754, which `floor_limit` loaded into DX spoils (drawn
  so; it changes nothing the game does, so no switch: Rrecreate D163). `*CEILING`'s first number is also the walls' height (`wall_height`, over 32).
- The compass (command_keys' `+04D7C`, after the view, before `+0A7B4`): with `player_state` & 2000h and not
  `peaceful`, 32 × 7 of SLIDER.IMG (headerless, rows of 289; read whole, `+22B31`) from ((`player_angle` +
  E0h) & 1FFh) >> 1, at (144, 7) in the buffer; then COMPASS.IMG over it (`+05B08`: an IMG's stored pixels at
  its header's x, y; colour 0 left out). The port's `core/src/interface.rs`.
- `flat_frames` (2026-11-22, crypt's lockstep): the start-up's flats write theirs (`+22014`), world_loop's end
  clears it from `flat_base` (`+0A460`), and `read_inf` writes each flat it loads (`+0BED8`; `DS:CCC0` counts every
  flat). Reading a level again (`world_flags2` & 400h) it loads only the flats `+0F366` marked (DS:A2DE on: the
  first two, a town's 1Dh and 1Eh, a floor cell's low byte less 1, a kind 8 wall cell's low byte; all in the
  wilderness) and not named with a `-`: the others keep what they held (0 after world_loop's end), so an animated flat no map cell uses draws still and
  leaves `view_flat_look` as the last one set it. Mapped: a transplant brings it.
- The flats (`core/src/view.rs`, `Walk::flat`): a map cell of kind 8 (`+0CC63` → `+0CF96`: with its high byte's bit
  1 a creature's place, the wake hook, nothing drawn) or a floor cell with a low byte (`+0C9FF` → `+0CFBA`, ES
  the floor: the record tested by the map's low byte, the flat the floor's, one less with a wall above and
  the walls' height up; a raised platform's `+0FCB9`). `+0CFBA`: in the walls' walk a record whose first
  byte is positive is skipped (the floor's walk draws those); the cell's middle turned (`+093BC`), none 20
  or nearer, or 3000 aside and nearer than 500. `+0D18E`: flat number = index + `flat_base`, under DS:D432
  (the flats loaded); its height the record's first byte (signed), less the walls' height with flag 20h;
  an animated one (`flat_frames`, DS:CA97 + number, 158 bytes: a DFA's first byte, a CFA's +0Bh | 80h, as the
  flat's load wrote it) takes `world_frame_count` mod its count; the clip's bottom a row up; `+0C0F1`: DS:CD97 from the record's flags (2: `+0E37F` after; 8:
  unlit; 4: depth >> 2, 4 times bigger; 40h: × 200h >> 8; 10h: `+0953E`'s other row code), then a still one
  (`+0C746`): its picture at DS:D0B8 + 4 × number (offset, EMS page), turned and projected (`+0E032`: its
  foot), the picture's width and height projected at the depth, centred and standing on its foot; culled at
  the clip; lit at its place with no light behind (`+0B6EB`, level × 100h into DS:CCC2's block); the click
  hook (`+0C4BB`, `view_click`: the step's); `+078A8`: 8.8 steps of the picture ((size & FFh) << 8 / screen
  size, none at 4 or less), clipped, each row through code `+07A2B` writes into `collision_grid` for the
  sprite's width (a source column per screen column by the steps' integer parts; colour 0 left out; the
  light table by `xlat`). For an actor (`+0C0CE`) `+0C0F1` also steps its animation and moves it (logic in
  the renderer: to port with the creatures). The INF's `@FLATS` lines are the flats in order (`+0F22D`:
  options Y, H, N, F, and another, into the record; `*` keywords mark the next), their files read whole
  into EMS (`+0BED8`); some name no file (`rat.dfa`).
- Raised platforms (`Walk::box_side`, `Walk::cap`, `core/src/polygons.rs`): a cell without bit 15 whose bytes
  differ (`+0CE76`). Its bottom `box_heights`[high & 7] (+10h bytes outdoors, +10h more with `world_flags2` &
  200h), its top that plus `box_heights`[24 + ((high >> 3) & 0Fh)] (+20h bytes with 200h): `box_heights` is
  DS:CB94, the INF loader's copy of DS:CC04 (scaled by `*CEILING`'s second number / 256, and × C0h / 256 with
  200h); the side's texture's height DS:CC94[thickness], its first row 40h - that - (DS:CC74[...] & 3Fh); its
  texture `box_sides`[low & 0Fh] (DS:CB49, the INF's `*BOXSIDE n`), its caps' `box_caps`[low >> 4] (DS:CB39,
  `*BOXCAP n`); colour 0 left out; DS:D742 = 2. Then `+0CB20`: with the camera over its top, the top
  (`+0CBFF`: 4 corners at z = -height, wound for above), under its bottom, the bottom (at bottom + 2, wound
  for below). `+0B2E5` (DS:BA80): the texture's page and place as a wall's, but DS:C8F0 is added to
  the page's low byte alone (`add bl`), and the page is mapped through `+05C8A` (below); the clip's bottom a row down;
  `+0FF26`: the frustum's numbers (half the clip's width and height less 1, the centre, the horizon, the focal
  lengths); `+0FF74`: each corner turned, its depth less 30, its texture's place from DS:E8EE (u 0 to 3FFFh,
  v 0 to FFFh); nothing with all corners within DS:E8EC (10) of that; `+07C51`: the quad whole when its
  farthest corner's depth is under twice its nearest's, else four octagons (the corners' quarters with their
  edges' midpoints); `+085AE`: normalised (x × CCF4 / half the width, z × CCF6 / half the height, depth + 30),
  outcodes (`+08950`: 1 x < -d, 2 x > d, 4 y > d, 8 y < -d; 80h at or behind the eye), dropped when all share
  one, clipped (`+08755`, from the second corner round; `+08839` y = d, `+0887B` y = -d, `+088C0` x = d,
  `+08907` x = -d: t = (inside's distance << 15) / both's in Q15, an overflow ±7FFFh by the INT 0 handler
  `+087D4`; values moved by (difference × t) >> 15) up to four rounds, projected (× half / depth + centre);
  `+08AF2`: filled unlit (DS:AFEE 0: `+08B80`) from the top corner, edges `+08A60` (back) and `+089CE` (on)
  in 16.16, each row xL to xR with u, v stepped by their spans / width, the texel (v & FFC0h) + (u >> 8); a
  row with xR < xL leaves the row pointer at xL (the next rows shift); the last row isn't drawn.
- The near face's first placed column's depth (DS:BAAA, `near_face_depth`) is set only when a column is
  placed: a face with none placed (a platform's side at the left edge) projects its edges at the last
  face's. It is the presentation's own state (`[[present]]`).
- The game menu (`game_menu` +2542A, in the hotkeys, before the compass): the font DS:102C's (`+09AE6`; the
  start-up's third, arenafnt.dat), OP.IMG read whole (DS:5B49, +25447) and drawn (`+0582C`: stored, at its
  header's (0, 0), 320 x 147; the clip is the whole screen then, `+0A606` having restored it); the volumes
  (`+25C28`): `sound_volume` in the box at DS:5C9A, `music_volume` at DS:5C92, each box filled with 70h and its
  number (`+07028`) in A5h centred on the box's middle a row down (`+05368`: x less half its width,
  `+066F6`; drawn by `+09E0A`: a font is its height, the characters' widths from '!' (a space '!''s + 1),
  then from 5Fh each character's 16-bit rows, the top bit leftmost); the detail's bar (`+25C68`): 100 x 3 at
  (203, 94) in 70h, then (`detail` - 6) x 5 of it in A5h. The click wait draws the pointer and puts back what
  it covered (`+0541E`); the menu ends copying the whole buffer to the screen (`+0946A`). The step says the pass
  showed it (`menu_shown`, the hotkeys' answer).
- The gauges (`+290B8`, from `input_frame`'s start, and from the bar's redraw `+04DD6`): health
  (`player_record` +89 of +91, colour 1Ah, x 57), fatigue (+93 of (+41 + +46) << 6, 9Fh, x 67), magic (+102
  of +104, 3Eh, x 77); each 4 wide and 26 high from row 168 (`+290F4`: the value at least 0 and at most its
  most, (value << 8) / most × 26 >> 8 rows from the bottom in its colour, black above; all black with a most
  of 0), on the screen and in the buffer. The step keeps the values as `input_frame` saw them (`gauges`).
- The pointer (command_keys +04C8B, after the compass): `pointer` (DS:7A48: x, y, width, height, offset; the
  segment after), which `input_frame` clears (x FFFFh, +28262) and the mouse zones set (+2866D: the mouse's
  place, the zone's entry of ARROWS.CIF, 9 stored pictures); drawn with `+05A6A` (clipped to the clip with
  its bottom at 92h, colour 0 left out); then the buffer's row under the view cleared (+04CC6). With the
  mouse under the view, the zones draw the plain pointer on the screen itself (+28693, `+077EC`): not ported. (`rrc asset` takes SLIDER.IMG for an
  IMG with a header: the format's files are too wide.)

## The functions (tick 2, beneath `+0C923`; × how many times)

`+0C980` ×2, `+0C9FF` ×2182, `+0CB20` ×1154, `+0D0A1` ×902, `+0CC63` ×1500, `+0CF96` ×59, `+0A8EF` ×22,
`+25F11` ×20 (the creatures' wake, ported), `+0D27A` ×158, `+0AC13` ×158, `+0AE0D` ×158, `+093BC` ×335,
`+0B049` ×156, `+0ADD4` ×174, `+0E032` ×186, `+05C8A` ×92, `+0B649` ×87, `+0B6AB` ×87, `+0B7A9` ×87,
`+0B6EB` ×175, `+0B720` ×175, `+0B777` ×175, `+0B210` ×87, `+0B1AD` ×57, `+0AB37` ×57, `+0AFD6` ×57,
`+0AE59` ×504, `+0B835` ×770, `+0CFBA` ×2, `map_cell` ×2, `+0C032` ×252, `+0B7DC` ×305, `+704A0` ×305,
`+0B2A7` ×3, `+0D18E` ×3, `+0C0F1` ×3, `+0C2CE` ×3, `+078A0` ×3, `+0CBFF` ×2, `+0B2E5` ×2, `+0FF26` ×2,
`+0FF74` ×2, `+0E045` ×3, `+0B145` ×3, `+292D8` ×1, `+0C4BB` ×1, `+078A8` ×1, `+07A2B` ×1, `+44C9E` ×18,
`+0BBB6` ×3, `+0D39B` ×1. Beneath `+0D4B4` besides: `+0DEA8`, `+0DFA2`, `+0B358`, `+0B4E8`, `+0DC67` ×2,
`+0DD85` ×1323, `+0DDAA` ×1323, `+0D78C` ×131.

## What the presentation draws

- The presentation (`Screen`, `core/src/lib.rs`) draws, in the original's order: the floor's half (`core/src/planes.rs`,
  `+0D4B4`: its background, then the cells' walk under its rows, `view::Walk::floor`, at twice the view's
  distance with `world_flags` & 20h clear, which draws the pits' sides, `Walk::pits` = `+0D0A1` with the
  level's `chasm_walls`, then its rows, which cover them but where the floor is a chasm), the ceiling's half,
  the walls' walk (with doors on their way: `Walk::door_step` = `+0CD89`, the step's `view_doors` taken
  again as the view meets each side, and a swinging door's turn, `+0D344`) (`view::Walk::walls`: `+0C923`, `+0C980`, `+0C9FF`, `+0CB20`,
  `+0CC63`, `+0D27A`, `+0AC13`, `+0B210`, `+0AB37`), the still flats in it (`Walk::floor_flat` and
  `Walk::flat`: `+0CFBA`, `+0CF96`, `+0D18E`, `+0C0F1`, `+0C746`, `view::sprite` = `+078A8` with `+07A2B`'s
  rows), raised platforms' sides and caps (`Walk::box_side`, `Walk::cap`; `core/src/polygons.rs` = `+07C51`,
  `+085AE`, `+08950`, `+08755`, `+08AF2`, `+08A60`, `+089CE`), then the gauges (`+290B8`, `+290F4`), the
  pointer on the screen itself over the bar (`interface::ScreenPointer`: the mouse zones, `+28542`, move it
  to the mouse on the bar, `+077F0`, `+05458`, `+054AB`, `+08F2A`, or take it off with the mouse in the view,
  `+0541E`; `arenarw.img`, the screen under it kept; given at a transplant: `screen_pointer`,
  `pointer_under`, `pointer_drawn`, `bar_pointer_shown`), the weapon (`interface::weapon`: `+038CE` notes
  each `+03B8E` with its kind and frame, `Weapon::drawn`; the kind's file from DS:674E's list, `hand.cif` for
  the fists; the frame's entry, `+03C94`, less 14h from 1Eh for kinds 7 to 9; drawn by rows, `+0582C` with
  flags 2, `+05B9A`, unclipped), the keys carried (`interface::KeyPictures`: `+04D2F`, keys.cif's pictures read whole, at (8, 16) and 10 rows
  down for each next one; a key 0 would overflow its division by 12, not ported), the cell's message (`interface::message`: `+00550`, `+005B5`, `+00605`), the game menu (`+2542A`), the compass
  (`+04D7C`) and the pointer (`+04C8B`, `+05A6A`), and copies the view out (`+0A7B4`; with `view_shift`, a
  bite's shake, in staggered blocks: `view::copy_shaken`. The shake is the logic's, `Shake`: a bite begins it,
  `+007F7`, its table DS:3C42 for 15 or more, else 3C62; command_keys steps it, `+04BD6`, by F3's mode in
  `options`).
- The view's part in the game is the step's (2026-11-03): `Arena::view_walks` walks it unpainted
  (`Painter::paint` false; `view::Found`: the faced cell and door found, `+0B1AD`; wakes, `+0CF96`; picks,
  `+0C4BB`; the renderer's writes to the listed records, `+0C0F1`; door steps, `Walk::doors`), then
  `+0D39B`. The last side's kind and facing (DS:CB37, CCF8, D808) carry across walks and passes
  (`view::Side`): the screen's walks begin with what the step's began with (`Arena::side_start`).
- The presentation's own state given at a transplant (`[[present]]`, Rrecreate D110): `view_buffer`
  (ACD.EXE+50340), `water_frame`, `near_face_depth` (DS:BAAA, kept across faces and passes).
- A flat on a raised platform stands on the platform's top (`Cells::box_heights` = `+0FCB9`, shared with the
  platform's sides).

### Tick 280: the view saw the floor before the pass changed it (fixed)

113 pixels differed in (77, 113)-(106, 122): the original draws the ruby key (flat 33: index 5 + `flat_base`
28, on the raised platform at cell (3, 20), map 1808h, its top 25) and the port doesn't. Found with:
- `rrc watch cell ACD.EXE+491DE --tick 280 --len 14`: `+0D18E`'s record at DS:D7DE (x*128+64 = 01C0h,
  height FFE7h, y*128+64 = 0A40h, the flat 21h), called from `+0CFBA` (the floor's flat) via `+0FCB9`;
- `rrc peek cell --tick 280 moved_position --len 8`: the camera is (379, 2723), cell (2, 21), next to it;
- `rrc watch cell MEM+7D206 --tick 279 --ticks 2 --len 2` (`floor_map_segment` 7BE0h, + (20 << 8) + 3*2):
  in pass 280, `+2998C` < `+1F4AC` < `command_keys` (the view's pick acted on: `clicks.rs`, ported) clears the
  floor's low byte, 06h to 00h: the key is picked up.

The view runs in the pass before `command_keys`, so it draws the key; the port drew its scene after the
step, from a floor the pick already changed. The fix: the step copies the map and floor where the view
starts (before its `view_doors` writes: the presentation steps the doors itself as it draws each side, so a
door seen on two sides moves twice, as in the original), and at its end keeps the cells changed since, with
the values the view started with (`Arena::seen`, an unmapped `#[serde(default)]` field: feeds re-transplant the state each tick, so a
`#[serde(skip)]` one would be lost); the scene puts them back (`as_seen`). Every later writer (the pick,
doors, ...) is caught without marking each. The same holds for the rest of what the pass draws: whatever is
drawn mid-pass is the scene's as it was there. Tick 281's key picture is one: `+04D2F` draws `player_keys`
before the pick (`+049D1`) gives the key, so the scene keeps the keys right after the weapon (`keys_drawn`).

### Tick 488: the first creature drawn (ported)

657 pixels differed in (21, 106)-(52, 139): a rat, which the original draws through `+0C539` < `+0C0F1`, its
rows by `+44C9E` (the code `+07A2B` generates at DS:929E, through `+078A8`). Ported: `update_actors` fills the
renderer's lists (`creatures::Listing`, `+01B7F`, `+027BF`), the step keeps their records as the view draws
them (`Arena::shown`), the walls' walk draws them at their cells (`Walk::listed` = `+0C032`, `+0C0F1`'s
creature path, `Walk::cfa` = `+0C539`, `view::unpack` = `+05B65`, `view::sprite` with fewer bits a pixel), each
kind's CFAs read by name (`creature_picture`: DS:2DFE's list by race, `@` the side's file). The actor's +11h
(`picture`), +14h (`lateral`) and +16h (`scale`, its kind's DS:2C3A word, `wake.rs`) are mapped. What was
read:
- The renderer's lists by column (DS:D330 + 2x: the first node of map column x): nodes of 6 bytes from
  DS:D43C (128; +0 the next, +2 the cell's y, +4 the record drawn, 0 a free node: `+0C005` takes the first).
  `clear_pass_tables` (+0C019) empties them each pass; `update_actors` adds each actor in range (`+01B7F` <
  `+0FE58` < `+0BFC0`: at its cell, x >> 7, y >> 7, the list's end) and, unless `peaceful`, each record of
  DS:627C's list (28 bytes, its end at DS:627A). The port's `creatures.rs` marks the place (`+01B7F`).
- The walls' walk (`world_flags` & 20h), at each cell after its walls and flats: `+0C032` (column x, row y):
  each node of the column at row y (the first node's +4 alone tested for zero) through `+0B2A7` (CX FFFFh;
  DS:BA80 set: at once) to `+0C0CE`, which finds the node again and calls `+0C0F1` with its record.
- `+0C0F1` with an actor's record (`actor`: +0 x, +2 z, +4 y, +0Ch state, +0Dh frame, +0Eh look, +0Fh
  flags, +11h, +14h, +16h; the port maps none of +6, +11h, +14h, +16h yet): DS:CD97 from its flags (2:
  mirrored, | 4) and, for a state under C0h, the flat record of number `state` (DS:CDA1 + 5 × state: 2 → 8,
  8 or flags 200h → 2 unlit, 4 → 10h, 40h → +16h = 200h, 10h or flags 20h → 20h and `+0953E`); the
  creatures' flats are 0 to 27 (`flat_base` 28 on): a rat's state is its flat. A negative frame: still
  (`+0C26E`, CD96 = 0). Flags 4 (a creature awake): CD97 | 1 (its depth × 1.5). Then DS:D436 = +14h,
  D438 = +16h (its scale, × /256), BP the frame; look's bit 7: `+0C539`, else `+0C2CE`; both from the
  picture of DS:D0B8 + 4 × number (offset, EMS page; for a state from C0h on, number FFFFh: DS:D0B4/D0B6,
  set from +11h and the side, `+0C1A7`). After drawing, unless flags & 2004h, the frame steps (+0Dh + 1,
  past look & 7Fh back to 0; with flags 100h the record freed, flags = 4000h, `+0E0F5`); with +8 a speed
  and not flags 8, it moves (+0 and +4 by the sines at +0Ah: quirk renderer_moves_by_record, indexed by BX, the record,
  not SI: notes/quirks.md says what those words are).
  The rat at tick 377: actors[15] = (5C0h, 0, 940h), state 0, frame 0, look 0, flags 800Ch, +11h 34h,
  +16h 12Ch.
- `+0C2CE` (CD96 = 1, an animation, DFA): the picture (+6, +8 its width and height) through `+05656`: [si] its
  frames (a frame past them: nothing decoded), 0Ah of header, the first frame (`+0567A`), each next a delta
  (`+056A8`) of [si] + 2 bytes, into DS:BA54's buffer; placed as a still flat (`+0E032`, the depth / 4 with
  CD97 & 10h, × 1.5 with & 1), culled at the clip, lit (`+0B6EB`) unless unlit, the click (`+0C4BB`), then
  `+078A8` with (1 | 2 mirrored, 8, height, width, ...), `+0A8EF` (DS:CD3E), with CD97 & 8 `+0E37F`.
- `+0C539` (look's bit 7, a CFA): its height ([si+2]) scaled by D438 and, with CD97 & 1, DS:D434, raises it;
  D436 moves it aside; its width [si] scaled the same; frame BP's data at +0Ch + 2 × frame, decoded by
  `+05B65` (CX [si+4], DX [si+2]) into DS:BA54's buffer, its colours at +4Ch, [si+0Ah] bits a pixel; lit
  through DS:CCC2 + 10h unless unlit or CD97 & 20h; `+0A8EF` (DS:CD5A); `+078A8`.
- Flats 0 to 27 aren't creatures: start-up effects (`+22014` loads DS:3B08's list, `exp_ab.cfa`,
  `exp_ad.cfa`, ...: explosions, `+0BED8`, into EMS from page 0Fh), so `flat_base` is 28. A creature's state
  is C0h on (the rats at tick 487: state C0h, look FFh, flags 804Ch and 805Ch, +11h 34h, +16h 118h): its
  picture is a CFA read whole into EMS page (+11h >> 1) + its side (flags 8000h; side 5 at 8000h in page
  (+11h >> 1) - 1), offset 0, drawn by `+0C539` (look's bit 7). `+01A5C` (in `update_actors`) reads a
  creature's six CFAs from GLOBAL.BSA when one first wakes (`rrc files cell --file GLOBAL.BSA`: in the passes
  to ticks 377 and 446, 6 reads each through `+07428`, the last to E8000h).
- `+01A5C` (from `+25CA0` when the first enemy is made): the name with `@` as 1 to 5 read whole into pages
  34h >> 1 on (DS:0FFF 1: a page each), the sixth at 8000h in page 19h; the name from `+1A452` (DS:2DFE's
  list, an empty name first, by race). Every monster draws from those pages (its +11h, `+0C1A7`), whatever its record's
  race says after: the port keeps the kind loaded (`Level::creature_kind`: set where `+1A452` runs, `wake::made` and
  `creature_class`, and after a transplant the first monster in use's), so `bittenrace`'s rats edited to race 0Dh are
  still drawn as rats (the port had drawn race 0Dh's pictures). A CFA: +0 width, +2 height, +4 bytes a row packed, +0Ah bits a pixel,
  +0Ch the frames' offsets (2 bytes each), +4Ch its colours. `+078A8` for fewer than 8 bits: its colours
  through the light table into CS:781E (unlit: its colours), the generated rows read each column's field
  (`mov ax,[si+n]`, `xchg al,ah`, `shr ax,k`, `and al,mask`; a field in the first byte `mov al` alone), 0
  left out before the table.
- Hit effects (ported): a state under C0h is a flat's number (`+0C118`): its record's flags (8 unlit, 4 a
  quarter of the depth, 40h scale 200h), the actor's flags 4 awake; flats under `flat_base` are the start-up
  ones (DS:3B08's names: `bloodexp.cfa` is 24, the punch's blood at tick 606). The renderer steps their
  frames (`+0C241`): in the logic, the step's own walk of the view makes them (`view::Found`).
- Not ported: people's pictures (half pages, +01B93), DFAs (`+0C2CE`), colours remapped (flags 20h,
  `+0953E`), a still flat in the lists (`+0C26E`), the renderer's own steps of a frame or a move, DS:627C's
  list.

### The dungeon's tick 199: the planes' tables (2026-11-12)

The original doesn't build the planes' row tables every frame: `+0DA8E` (the floor's, DS:CD82; its end `+0DB78`, the
ceiling's, DS:CD7E) runs when the logic calls it, and a pass draws the view (+0A325, +0A356) before `move_player`
(+0A3B3) (`rrc pass dungeon --tick 199`), so a frame is cast from the tables the passes before left. They're built at
`input_frame`'s end (+283EA) whenever DS:127C is set, which is every pass: `+0A8EF`'s stack check (+047FD) leaves its
caller's segment (0118h) there; but a turn (+28954) clears it and builds them itself, and the falling and jumping
path (+28436) ends past the check. A climb out of a chasm builds them at the raised height (+0F9A5) and puts the eye
back at 60: tick 198's pass built them at 80, which tick 199's frame shows. Also a fall (+0FAD6), a level's load
(+0A523) and a save's (+0AA54). The port keeps them as `Tables` (the presentation's, unmapped; a transplant takes the
camera's) and draws from them as the pass began. The dungeon matches to tick 208 since.

### The dungeon's tick 209: inside the water's chasm (2026-11-12)

The eye at -20, in the water's chasm: the original draws the pits' sides around it in the walls' walk, as a band of
stone across the view. The port drew none: its floor half under the floor sets `world_flags` 20h for its walk
(+0D55A) and kept it, so the walls' walk that follows skipped the pits; `+0C923` clears 20h as its walk ends
(+0C97A). (Not the sides' heights: `+0C9FF` sets DS:D7AC.. to -2 and 62h before the pits, +0CAEB.) Found by
counting the sides the port drew there against the original's 186 (`rrc pass dungeon --tick 209 --in
ACD.EXE+0D0A1 --functions`). The same tick's sound was the splash into the water (`+03F7E`, `water_step`).
The dungeon session matches in state, frames and sound at all 775 ticks since.

The chasm's cap seen from under the floor (+0D17F) is drawn now: at 0, from below, with `top_texture` (DS:CD06, the
INF's `*TOP`).

### The bar's spell button after a spell's effect (2026-11-12; drawn since 2026-11-13)

Six sessions' first frame difference is 99 pixels of the bar's spell button, (94, 177)-(115, 195) (h-11 at tick
30, a-26, hit-11, hit-30, h-32, t-31). A spell's transfer (`+2D39E`, `spell_effects` from `missiles_step` in
`+0A8EF`) sets `interface_state` 80h (+2D3BE), and `interface_redraw` in the same pass's command keys copies the
bar's picture back (+094A7 in +0946A, from P1.IMG as read: (113, 177) is B2h); the port's frame keeps 70h there,
though its step also redraws in that pass (`interface.stale`, `Drawn::Interface`). The class has 20h (no no-spells
icon either side). The port's presentation drew a play pass's `Drawn` records only for the spell list, so the
redraw never reached its screen; it draws the pass's `Drawn::Interface` now, after the hotkeys, as +04C83 does.
h-11 matches in state, frames and sound since.

### A status effect's text (2026-11-13)

"You are Diseased." over the view's bottom (hit-43 at tick 40, and cure, hit-63, bitten) is `+05011` (command_keys,
+04C7B, just before the interface's redraw): while no cell message shows (`message_timer` 0), `effect_text` (DS:1405,
35 bytes) in DS:102C's font centred on x A0h at the view's bottom less 0Bh, in FDh then a column right in FCh; then
`effect_text_timer` (DS:1428) counted down, and at 0 the 35 bytes cleared. `+2EDD2`, in `status_add` after its record
is made, writes them: "You are %s." (3276:481A) for the player, "%s is %s." (3276:4826) for a creature (its name by
`+26EA5`), the kind's name from 3276:4830 by the record's +3Ah (9 none, from 10 the first), the timer 15. Both are
mapped; `status_new` writes them for every caller (a spell's, a bite's poison or disease).

### Levitating's planes

Levitating moves the eye by its bob (`+282B4`) and asks `input_frame` for the tables (DS:127C, `+282C4`), but the
pass goes on to `floor_step`, which puts the height back to `floor_target` and builds the tables there (`+0FAE3`,
`+0FAE7`): the view stays cast from the ground's height while the bob is under way (spellbook from tick 100;
`rrc watch spellbook moved_position.z --tick 101` shows the three writes).

### Screens' pointers, the liquid, a load's first view (2026-11-13)

- A screen's poll draws the pointer into the buffer (`+077EC`: `+077F0` takes it off, `+05458` draws it, what is
  under it kept), and the buffer is copied (`+09466`): a copy before it is taken off shows it (a load's slot release,
  then "Kindly waiteth": saveload). The world's bar pointer is on the screen itself (`+28693`).
  `interface::ScreenPointer` keeps which. A message box that doesn't wait (`+17308` with input_flags & 800h)
  clears `pointer_drawn`'s bit 0, so the take-off after it (`+0541E`) leaves the pointer in the buffer.
- The liquid's animation (`+0A483`, before the view): the water's with `world_flags` & 4 or `liquid_seen` 1, else
  the lava's, by `liquid_seen` as the pass begins (a load sets it; the view's walk sets it again, `+0CAB6`).
- A game loaded from the main menu: the load screen runs world_loop (`+0D4B4 < load_screen`); its first view is
  from where its first pass began, not where a level's entry puts the player (the main menu's load: `+01188` clears
  the buffer and copies it, `pal.col` given before the load screen).

### Left to draw

What the renderer still leaves out is an `unported` note where it would draw (`grep -n 'unported("' core/src/view.rs core/src/interface.rs`), so it is counted where a session reaches it (`rrc work`); this file keeps no list of its own.

## The renderer's lists' other flats (2026-12-22)

`+0C0F1` draws a record of the lists (from `+0C0CE`) or a map flat (from `+0D18E`, BX = D7DE). A flat's state sets
DS:CD97's bits from its INF flags (DS:CDA1 + 5n: 2 reflected, 8 unlit, 4 quarter, 40h the scale 200h written into the
record's +16h, 10h blended). Then the frame's bit 7 is a still picture (`+0C26E`, drawn by `+0C746`, no frame step);
otherwise the look's bit 7 a CFA (`+0C539`), clear a DFA (`+0C2CE`). All then move by their speed (`+0C290`).

- **Still** (ported, `view.rs` `still`): a dead person's record (frame FFh, `person_animated`) shows the
  corpse's flat, `*ITEM 2` (deadbody.img in all 93 INFs, no options). Session `personkilled`: a guard of
  `stealseen` killed by edits (its health 1, the player's strength) and four swings.
- **A map flat from a CFA, or flag 10h** (`+0C539`, `+09546`'s rows): no INF flat is a CFA (397 IMG, 181 DFA), no
  F value has 10h (1, 4, 5, 10, 65 only), and the records are written by `+0EC45` (cleared) and `+0F23D` (the INF)
  alone. Unreachable with the game's files; the notes stay where the code would draw.
- **A listed DFA** (`+0C2CE`): `record_listed` (`+0FDEA`) gives a CFA's look its bit 7, and the start-up flats 0 to
  27 are all CFAs. Only a creature's missile listed at its throw (update_actors) that bursts in the same pass's
  `missiles_step` reaches it: `+2A231` sets the look as (frames & 7Fh) - 1, bit 7 clear, and the view reads the
  burst's CFA as a DFA, its sizes the CFA's +6 and +8 (EXP_AB 63x82, EXP_AD 101x82, EXP_EB 113x68; the others 0, so
  nothing drawn). A caster just past 170 units with the player at its cell's far edge, or the player below, may do
  it; no session has. Noted.
- `+0C2BF` (a light moved with its record: an actor's +6, which the port never sets but from a transplant) and
  `+0CBEC` (a wall's top from above: a jump stops at the walls' height, Levitate bobs): no run reaches them.
- `+0D4BC` (the floor half filled, `world_flags` & 40h): no instruction of the program sets 40h (its writes set 1,
  4, 20h, 80h, 100h, 200h, 800h, 1000h, 2000h and 8000h, by a scan of the image for every form that writes
  DS:C398); a save's copy of the word (SAVEENGN, masked FFFDh) would carry it, and a save the game writes never
  has it. Unreachable but by an edited save.

## Outdoors (2026-11-22; `core/src/planes.rs`, `core/src/lib.rs`)

- The floor's half outdoors (`+0D4B4` with `world_flags` & 4): its background (`+0DEA8`: the water picture with a
  liquid seen, else the dark fill), then unless `world_flags2` & 20h the sky's rows (`+0DF2F`: from the clip's top
  to the horizon, each row the dither's (100 rows of 8 bytes, the last row the 100th) repeated over the clip's
  width in whole 8s by a routine DS:CD8A made) and the sun, the moons and the stars (`+0E41A`, below); then DS:CD1A's task
  (`+0A8EF`: `outdoors::sky_task`); fogged (`+2347C`) the rows above the horizon filled with the fog's colour
  (DS:C3C7); not fogged its horizon (`+233DD`; the palace `+294B1` and the lightning `+22EE6` not ported). Then as indoors from `+0D531`,
  without `+0DFA2`: the cells' walk and the floor's rows (the ground).
- The sky's rows go by `world_flags2` & 20h as the floor's half begins, the fog's fill by what the sky's task then
  finds (`+23441`: fogged, the fill and 20h set; else 20h cleared, no fill): after a fog clears (a journey's arrival
  by day: questback's tick 47), the first pass draws neither. The model keeps both for the presentation
  (`view_fog`).
- The floor's rows (`+0D5BB`): indoors (`world_flags` & 8004h none, DS:C290 0) the dark band of 16 rows about the
  horizon and the rows from the 8th; outdoors no band and the rows from the first (`+0D5CF`, DS:D83C 0).
- By day without fog (`world_flags` & 8000h) the floor's rows are unlit (`+0D7AD`: two pixels a texel, the texel as
  it is, none at or past `floor_limit`). `light_by_hour` sets 8000h in command_keys, after the view: the first pass
  by day still draws them lit, so the presentation takes `world_flags` as the view drew (`view_world`): for the
  floor's half and, since 2026-11-26, the eye's unlit test too (questgive's tick 22: the walls drawn unlit by the
  tick's end flags were one light level off). The near lights are taken as the view drew them as well
  (`view_near_lights`, after the pass's `+0E12E`): a later pass in the tick lists them again.
- The fog layer (`+05104`, `fog_layer`, in command_keys after `+0492C` and before the weapon; `core/src/fog.rs`): with the
  fog's second flag (DS:0F81 & 2, set by `+00FF4` with the fog when `day_cycle` & 8) and `world_flags` without 8000h,
  the drift (DS:194D, DS:194F, `fog_drift`) 4 more each, then `+2CB48` (`fog_grid`): FOG.TXT (DS:83AE, 128 × 128
  words, x major) read into EMS context 11h while DS:837A (`fog_texture`) is FFFFh (`+00FF4`, a new AUTOMAP entry's
  `+03639` and `+24098`'s packing under the same context set it so); the four corners at DS:837C ((x, height, y):
  (±1030, ±1030, 1000)) turned by 1FFh - `player_angle` (`+093BC`, `view::rotate`), each of 25 rows' ends between the
  top corners and the bottom ones by the row over the view's height / 8 (DS:C3A2 in DS:A91A, 146: 18), each of 40
  cells a 39th further across: the depth DS:833E (-(3060 << 18)) over the height × -1024 (DS:8378; its step in 32.32
  by DS:834A, a 39th), negative ones scaled by DS:834E, none where the height is 0 (the cell 0C00h); else the
  texture's word at ((x × depth >> 24) + `moved_position`.x + drift) >> 6 & 7Fh, the same for y (into 3B21:005A, the
  image's 3A09). Then `+2B394` (`fog_lights`): the grid's tenth row (the horizon's, 0C00h) cleared to 0; over each
  block of 8 pixel rows (the last of 2: 146 is 18 × 8 + 2) each column's light goes down by (below - it) >> 3 a line
  and across by (next - it) >> 3 a pixel (the last column toward the next row's first: changes nothing the game does,
  a drawing slip); a pixel's table is the high byte of its light plus the low byte carried from the pixel before
  (0 at a row's start), its colour that table's entry for the pixel through the light block (DS:CCC2, FOG.LGT's). The
  view is drawn first through FOG.LGT at the place's levels as always; the layer lights it again. `questblackgateout`'s
  arrival in Ebonheart (fog 3 at 16:30) showed it (its ticks 42 to 60). Two things past the texture and the block,
  which `questebongive` (from that arrival, at (8, 126) by the palace's door) showed:
  - a light a little below zero (the last column's step) takes table FFh: the light segment's FF00h on, 64 KB past
    the block, the heap's free memory (after the block, the song's XMIDI, then the free block): its tick 18, (135, 7)
    at FF86h, 0 there. Hook `fog_far_table` (at `+2B394`, `fs:FF00:100`) gives the port those 256 bytes each pass;
    a drawing slip, changes nothing the game does (suspects `+2BD25`, `+2BDD9` judged so).
  - FOG.TXT shares EMS context 11h with the seen record: the record is page 44h (E000:0000, 16 KB), FOG.TXT pages
    45h and 46h (E000:4000). `mark_seen` (`+03491`) marks 9 by 9 cells around the view with offsets in one register,
    so at the map's last rows (y 124 to 127) it writes past the record into FOG.TXT's first bytes (up to E000:4203),
    raising them, and the fog layer draws by them until the file is read again (DS:837A FFFFh): `questebongive`'s
    tick 3 wrote E000:4089 07h, the texel (0, 68) then 074Fh, not the file's 014Fh, reached at its tick 21 (the
    grid's (14, 3)). The port keeps those bytes (`town.fog_head`, carried from `fog_texture_head`, EMS#1+114000:
    the page's other writer, `+24088`'s packing of the automap record, isn't modelled). Only the picture changes: a
    drawing slip, not registered.
- The windows' colour, the palette's 71h (`light_by_hour`, `+09B5B`): by night (3Fh, 29h, 0) as DS:3C87 becomes
  A00h; at dawn and dusk DS:3D66's by the step as it changes; by day once (with `player_state` & 200h) the fog's
  (22h, 22h, 25h), else (0, 0, 0).
- The horizon (`+231F9`, made with the place's own seed: the location's `global` +4 as a dword, then the seed put
  back): by the climate 2 to 5 of the terrain's pictures (1 or 4 mount0NN.img of 11, 3 or 5 desertN.img of 4, else
  tempNN.img of 10), and without weather, from that seed plus `day_cycle`, 7 clouds (cloudNN.img of 17, each its own
  row a draw & 3Fh); each at a drawn angle (10000 times its sine and cosine). Made at a level's load outdoors, by day
  (`+0033D`) and at each light step while it has pictures (`+0027A`, recoloured through DS:CCC2's tables at the
  step). Drawn by the sky's task when clear (`+2339D`: the clouds then the terrain, `+233DD`): turned by the view's
  angle, none 100 or less ahead, at the projection's x on the horizon less half its width, its bottom on the horizon
  (a cloud at its row), clipped above the horizon, colour 0 left out. Not yet: the Imperial City's palace from the
  third province (`+2954A`, `+294B1`), the lightning (`+22EE6`).
- The horizon's counts: DS:42B9 the terrain's, DS:438C the clouds' (both mapped; `dungeon_loaded` clears the first,
  `+0464A`); `+0027A` makes the pictures again at a light step only while one isn't 0. Each picture's file is read
  into EMS (`+07428` with DI FFFDh): `+05C26` takes the file's size (`+06D56`, its end) from the first entry of
  DS:8FAA's table (a word of free bytes for each of DS:9032's 64 KB contexts, the place at FFFFh less the free) with
  that many free; none, and the picture is skipped, its name's draw spent (`+2333E` jumps past the row's and the
  angle's). `+231F9` sets the horizon's own entry (DS:C8F8's) all free (`+2326A`: FFFFh) and keeps the others full
  while it makes them (`+0FEF4`, put back by `+0FECE`), so the terrain's and then the clouds' files share 65535
  bytes: after large terrain pictures some clouds don't fit (questgrove's tick 48: 4 of 7; questweb's tick 10 and
  questpalace: 6 of 7, the clouds after the skipped one shifted). The port counts the room the same way
  (`horizon_pictures`). The pictures themselves are in EMS: at the transplant the port makes them again for the
  place, recoloured at the light step held (`horizon_given`), and keeps them when that gives both counts the original
  holds (questgive's tick 2, 2026-11-26); else the original's counts are kept and the presentation draws the pictures
  the transplant gives (2026-11-27): `[[present]]` `horizon_pictures` (EMS#1+E0000, context 0Eh, `horizon_context`:
  its map at @60EE:00E0 is handle 1's pages 38h to 3Bh) and the records `horizon_cloud_places` (DS:4396) and
  `horizon_terrain_places` (DS:42BA), 6 bytes each, the picture's offset in the page frame then its angle's x and z;
  a picture is its file as read (a 12-byte header, then the pixels, recoloured in place), a cloud's row its header's
  y. The presentation drops them once the port makes its own (`outdoors::HorizonGiven`). The clouds' seed adds `day_cycle`, so pictures made on another day differ: questgrove's 7 clouds were
  made at tick 19 by day, and made again for the same place at the night's light step (tick 48) only 4 fit; a
  transplant between the two (lockstep's, at tick 46) would make the 4.
- The sky's dither (the rows `+0DF2F` draws above the horizon) is the file `+22C81` read last into DS:CD04's segment:
  in light_by_hour, outdoors, dither.img before noon (`time_of_day` below 200h), dither2.img after, read as DS:3C89
  (`sky_dither_file`, mapped) changes; `+0068A` sets it FFFFh, the segment keeping the file. So after a journey the
  view is drawn with the dither of the hour before it until light_by_hour runs again, in that pass's command keys
  (questpalace's tick 27: dither2 at a morning). The port keeps DS:3C89 (`Town::sky_dither`), takes it as the
  view's floor half begins (`view_dither`), and the screen holds the last file named (`dither_held`; by the time
  when none was named since a transplant).
- With a noon light (the INF's `*CEILING`, DS:CB5C), world_loop runs the sky's task again after the floor's half
  (`+0A337`), indoors too, and skips the ceiling's half: always fogged (`+23441`), the rows above the horizon filled
  with the fog's colour (`+2347C`, 64h). Elden Grove is fogged so from its first pass, whose floor's half is drawn
  before the fog is put on (NORMAL.LGT's tables, the dark colour 70h) and its walls and flats after (FOG.LGT's, 64h,
  the fog's light): the port's `Scene::walls_lit` (questgrove's tick 49 showed it, past a wall's edge). Every pass
  the floor's half is drawn before that task, with the light `command_keys` left for it (`+048FB`: radius 140h; the
  task makes it 280h for the walls), so the port draws a noon-light pass's floor's half with the sight before the task
  (`Arena::noon_before`) and its walls and flats with the task's; a level reached by the stairs has its fog put on in
  its first pass that way (the dark colour 70h and NORMAL.LGT's tables for its floor's half): `questgroveout`'s ticks
  10 to 12 showed both, through a gate.
- The stairs change the level in move_player, after the view: that pass's frame is the old level's (the port keeps
  its record, map and floor for the scene, `LevelDrawn`). It is serialized: lockstep's feed between the pass and its
  drawing goes through the state's serialization, and lost it (a black view at questgrovepiece's tick 15; Rrecreate
  D230 has `rrc check` name such fields).
- A creature or flat with flags 20h (or its record's 10h) is drawn through `+0953E`'s rows (`+09546` assembles them at
  DS:929E): each pixel over what is under it through the light tables' block (DS:CCC2's): the table of the pixel's
  value at what is under it. `+0AAA2` fills that block's 14th and 15th tables (16 zeros, then the dark colour);
  the 16th it leaves. A creature placed (`+25D0A`) of a kind with colours (DS:0F74 and 0F75: 9Eh, 9Eh for kind 0Ch,
  9Eh, 9Fh for 0Fh) is given flags 20h and fills the 15th and 16th tables with them (`+25DCE`), so its pixels of
  value 14 and 15 draw those colours whatever is under them (questgrovepiece's tick 24, at the view's right edge).
  The port: `Drawn::BlendColours`, the screen's `light_block_blend` (for the level it was filled in; its load fills
  the 15th again) and `light_block_last`, given at a transplant (`[[present]]` through `light_tables_segment`).
- The snow's flakes (`+0E26B`, world_loop's `+0A3A2` after move_player, before command_keys): each in the clip drawn
  where it is in colour 10h, 2 by 2 for a count left of 32h or more (the first 50), else one pixel; then it falls.
  They are drawn over their own pass's view: a tick whose pass enters a level shows that level's first view without
  the last pass's flakes (questback's tick 53), so the port keeps them per pass (cleared at the loop's top).
- The dither: `light_by_hour`'s `+22C81` reads dither.img before noon (`time_of_day` below 200h), dither2.img after
  (the files raw, 800 bytes), and sets eight of the palette's colours from 1 by the hour (DS:43C0's table, not
  ported).
- The fog's light (camera light 280h, levels 14, 13, 14) is set in the floor's half, before the walls are drawn:
  the view's light is taken after the sky task. With the fog put on `+23576` reads fog.lgt into the light tables'
  buffer and remakes the flats' block (`+0AAA2`, which copies the block's tables into the textures' pages too: DS:C8F1
  of them from DS:C8F0's); the walls are drawn through fog.lgt's tables then too, until normal.lgt is read again: the
  fog cleared (`+234CA`, the stairs' `+051B8` too, after the view), a level's defaults (`+00B89`), the places' round
  (`+00D44`). The tables follow the buffer (`light_tables_buffer`, 3AAC:0240), not the flags: a noon light kept from
  the last level (quirk `noon_light_kept_past_its_level`) has its 80h with the buffer normal.lgt's, as Corinth's after
  Elden Grove (questcorinth's tick 19). The port: `Drawn::LightTables` at each read, the presentation's `light_fog`
  (given from the buffer at a transplant), the reads before the view's floor half and before its walls
  (`Arena::view_drawn`) taken for each. A level's first pass fogged by its own sky task draws with
  the fog's light and dark colours, and with the flags the task left (`world_flags` & 7FFFh, `world_flags2` | 20h):
  the town by day's 8000h is cleared before the floor's cells and the walls, so they are lit and a far column is the
  dark colour 64h (exit's tick 14, the town after the start dungeon: the port had drawn its walls unlit).
- The second layer outdoors (`+0C9FF`'s second `+0CB20`, BP 0D22Bh, MAP2, `world_flags2` | 4): only in the walls'
  walk (which sets `world_flags` | 20h); a side (`+0CC76`) only with a MAP2 word, its storeys its bits 7 and 15 (0
  to 3), hidden by a neighbour as tall, else shown above the neighbour's; `+0D22B` sets its bottom -99 a storey
  under it and its top 99 a storey of it higher, the texture repeated once a storey (DS:BB04), so `+0AB37` draws
  its columns with `+0B96E` (the texture's row & (height - 1), the light tables relative to the column's offset).
  The logic's walk walks it too (its faces can be the faced cell). The wilderness's chunks read at input_frame's end
  (`+21B70`) rewrite MAP2 after the view: the scene keeps MAP2 as the view walked it (`Seen::map2`), as the map and
  the floor (boat's tick 3: the new window's upper walls had been drawn with the old window's cells).
- The floor's walk outdoors (2026-12-11, boat): `+0D531` skips it only with `world_flags` & 4000h, so the logic's
  walk runs it outdoors too: its pits' sides (a shore's, water below the land) set `face_steps`, and a raised flat
  (its record's first byte positive: the boat's, 20) is drawn and picked only there; its picks go before the walls'
  walk's (boat's ticks 5 and 67).
- The sky's colours (the palette's 1 to 8): `+22D68`, each pass of the command keys outdoors and at the world's
  set-up (`+0068A`, which first makes DS:3C85, 3C89, 3C8B FFFFh), reads dreary.col (any weather) or daytime.col
  as its file changes and sets them from DS:3C8B; `light_by_hour`'s `+22C81` sets DS:3C8B by `time_of_day` (past
  100h, halved, 3 bytes a step; 0 by night) and the colours again as it changes. The fog put on (`+23576`) sets
  colour 71h to (22h, 22h, 25h). Exit's first village frame now has the original's palette.
- The sky's objects (2026-11-23, ported: `sky.rs`; `+0E5C9` at an outdoor level's load, `+0E41A` from `+0D4B4` each
  pass, on a clear day, `place_weather` 0): the load (outdoors, the EMS page DS:C8F3 not negative) makes DS:CB36 FFh,
  reads sun.img (DS:D869) at 9030:8000 (DS:CD92 its pointer), moon01.dfa and moon02.dfa (DS:D871, D87C: `+0E6AF`,
  their sizes to DS:E04A/E04C and E04E/E050, their frames' buffers DS:CCAA and CCAE), lglit01..06.cfa (DS:D8A2, digit
  at D8A8; pointers from DS:D8AE, 4 bytes each, +2 FFFFh) and star1..8.img (DS:D890, digit at +4; offsets from
  DS:E032), then `+0E77A` the 40 stars (DS:D8C6, 10 bytes each) from the seed DS:CB6E, the game's own seed kept
  around it: each three words by `+0E83D` (DL 2), then a draw: one in four a lone star (+6 0, +8 a draw of 8, the
  ones from 5 at most once each, DS:D89F..A1), else 2 to 5 points (+6) at DS:DA56 on (6 bytes each, two words of a
  draw >> 9 and a word of 40h to 49h). Each pass: the stars (`+0E6E9`, the clip's bottom `bob_height`), the sun from
  `time_of_day` 100h to below 300h (`+0E51B`: turned by the time of day / 2 (`+093F0`), by -(latitude + DS:E052)
  (`+09388`), by the player's angle (`+093BC`), nearer than 1000 not shown; projected `+0E032`; placed + DS:C3D6 and
  `bob_height`, drawn `+0E4D2` with sun.img's size +4/+6), then the moons (`+0E46D`: `+0E557` places them by
  `day_cycle` & 1Fh × 16 (E052 1Eh and 2Dh); a new day (DS:CB36) picks their frames, `+0E6CB` (the second 0Eh days
  on); each drawn where placed (DS:E042, E046 not negative)).
  A star shows only on a pixel whose colour is dark in the sky's colours' table at DS:3C8B's step (`+22CF7`), read
  as the view drew (2026-12-24, kaeltavern: `light_by_hour`'s `+22C81` steps the colours after the view in the same
  pass, so the port's test at the pass's end had shown a star at tick 331 the original's step hadn't; the port
  keeps the file and step as the view drew, `view_sky_file`). The step's sum is a word's: at FFFFh (the colours to
  be set again: the fog cleared, a vision's end) it reads a byte before the colour's place, so on that pass the
  stars show by the table's first rows (kaeltavern's tick 354: three stars). It changes nothing the game does: a
  drawing slip the game goes on the same through.
- Not yet: the view's pixels outdoors still differ (the walls' light in fog one
  level darker in the port, and the upper walls' texels: questheartgive's tick 63, scattered wall texels one off).
- The floor half's background is the liquid's animation as the EMS pages hold it (2026-11-26; questback's tick 47,
  three pixels where far rows show it): `+0DFDB` reads `waterani.rci` or `lavaani.rci` into DS:C8F2's contexts
  only when DS:CD00 doesn't name it already (each pass `+0A483`: the water outdoors or with `liquid_seen` 1, else
  the lava; a level's load, `+0A513`, the water); `light_by_hour` reads the water anew as it is once a day
  (`+003E5`) and at each night or dawn/dusk light step `+002F2` reads it anew and recolours all its bytes through
  DS:CCC2's tables at the step (`+22C6E`, as the horizon's pictures, `+0027A`); DS:CD00 is set FFFFh by
  `first_game`, the sheet's end (`+126A0`), the level-up's end and the world map's. The port keeps that state
  (`LiquidPages`, the logic's, as the view drew: `view_liquid_pages`) and the presentation draws the frame from it
  (`sprite_lights` at the step). A transplant starts with none named, so its first pass reads the file plain.

## A building's first frame (shop, tavern, temple tick 11; 2026-11-25)

The three sessions entered a building at tick 11 and differed in the view's last column. What the original does there,
found with `rrc watch` of the screen and the buffer at (319, 0..62), (223, 78), (154, 1) and (150, 101) by cycle:

- **The door's fade** (`+04054`'s `+16EF2` = `+16EF6`): the palette faded to black in 8 steps, then the buffer and the
  screen cleared (`+16F19`, `+09426`): `Drawn::Darkened`. The port had pushed `Drawn::Black`, so the town's last
  view stayed in the buffer.
- **The first frame's ceiling:** world_loop's entry sets `wall_height` 100 before the level's load (`+0A523`) builds
  the planes' tables, and the INF gives 120 after. So the first frame's ceiling is `+0DB78`'s own rows cast for 100 -
  60 = 40 (clip bottom - horizon + 1 rows: 74 at horizon 73), not the floor's copied. `Tables` keeps the walls'
  height of its build.
- **From the next build on** (camera 60, walls 120: half), `+0DB78` copies 100 entries (200 dwords) from the floor's
  table (DS:CD82), which `+0DA8E` built for clip bottom - horizon rows (73 at horizon 73). The ceiling's loop runs 74
  rows (from horizon - 8 to the clip's top, `+0D5BB`), so its top row reads entry 73, past what was built: what the
  buffer held before. In shop's run the building's load put the tables at 7278:0000, where the town's floor map had
  been (E000h four times, written by `+0F321` in exit's tick 14). A drawing slip that changes nothing the game does
  (only that row's pixels, where no wall covers them). The port keeps the two tables' memory (`planes::Tables`, the
  screen's `plane_tables`): each build writes its rows, the rest keep an earlier build's, and a transplant gives both
  blocks (`[[present]]` `floor_table_rows`, `ceiling_table_rows` through DS:CD82 and DS:CD7E): `store` matches whole
  (its row 0 from tick 3, 2026-11-27).
- **The first view's lights:** the view's start (`Drawn::ViewStart`) is recorded before the first pass, whose
  `+0A303` lists the level's lights near the camera (`+0E12E`) before its view; the first view takes those from the
  scene's sight, the rest of the light as the start recorded it (the radius 640 the town left: command_keys sets 320
  after the view).
- **The greeting** (`+04903`: `+1BCAC` → `+1730C`, flags 4007h): centred on `clip_rect`, which in the command keys
  is the view's rectangle (0, 0, 319, 146), not the screen; drawn into the buffer after the view and the rest's text
  and before the weapon (`+0493A`), the hotkeys and the compass (`+04957`): its dissolves show the view under the
  box, without the weapon and the compass. The port marks the compass's place in the pass's records
  (`Drawn::Compass`, where the pass's rest begins), and a message box taken off in the pass is drawn by it: before
  the weapon when it comes before the mark, after the compass otherwise (the holiday's, `+04A23`). The holiday's
  box is centred on the view too. A box a hotkey showed (`+25520`, after the weapon `+0493A`: R's refusal, W's) is
  marked by `Drawn::Hotkeys` and drawn over the weapon, as the weapon's blow's after `Drawn::Weapon`.
- Not looked at yet: `+1730C` in a building (`location_kind` 4) ends by mapping a context (`+05C86`) and filling
  DS:902E's 16 KB with 15h; what reads it after.

## The planes' tables' memory (2026-11-28; session `nodigital`)

- Each build (`+0DA8E` and its `+0DB78`) writes rows 2 to the view's bottom (`view_rect`'s) less `bob_height` at the
  build, 2 more for the floor's, 3 for the ceiling's (102 past 100), at the camera's height, angle and walls then; a
  later build at another bob leaves the rows past its own. Walking down a slope (`nodigital`'s ticks 26 to 31) moves
  the camera each pass. The simulation records each build (`Tables::builds`, their rows' count) and the presentation
  applies them in order before the view (`planes::Planes::apply`), the blocks' allocation among them (`+0A561`: hooks
  `planes_floor_memory`, `planes_ceiling_memory` keep the heap's memory there, which rows past every build read).
- The main menu's load (`+0A232`): `wall_height` 100, the camera at 60, view_clip (the main menu's view, to row 199,
  no bob), then `+0A49C`: the blocks allocated and built (angle 0 before the game's read): the floor's 199 rows of its
  100, the 99 past its block written into the next one, the ceiling's: its header (rows 100 and 101: the heap's links,
  size and flags, which the free, `+06C36`, walks) and its rows 0 to 96, which the ceiling's build writes again. The
  header overwritten changes nothing the game does that any session shows (the port has no heap: one that did would
  differ). The ceiling
  cast at half the walls' height reads the floor's row 73, past the walk's builds: this build's.
- The port's `+0AA54` build came before its INF read: the build's walls are the INF's (the level's before).

## The page frame's context (`+05C8A`)

`+05C8A` maps EMS context BX into the page frame (E000h, DS:9030) with INT 67h 4E02h (the old map saved at
DS:9036 + DS:8FA8, the new set from DS:9036 + BX × 4; DS:8FA8 = BX × 4), unless EMS is off (DS:8FA6), BX is past
the contexts there are (DS:9032), or BX is mapped already. DS:9032 is set at the start: `+21F15` asks 20h, and
`+05CCE` keeps the least of that, the free pages / 4 and 40h (32 with Clockwork's EMS). Past the count nothing is
mapped, so a texture there is read from the context the frame held. The view maps a wall's page (`+0AC13` at
+0AD99, once the face is made, before the clip's columns are tested: the page by `movzx` of DS:C8F0, a word add),
a cap's (`+0B2E5`, the byte add), a flat's picture (`+0C2CE`, `+0C539`), the liquid's frame (`+0DEA8`). In
dungeon's tick 209 (`rrc watch dungeon 4BA0:8FA8 --tick 209 --cycles`) the liquid's frame maps context 5, the walls
1, the box caps (texture 1) 0, the flats 8 and 25; then the pits' sides map 3, and the chasms' caps seen from under the
floor (`+0D17F`, texture DS:CD06 = 0: the level's INF has no `*TOP`) ask for context 1111h ((0 - 1) / 15, with C8F0
0 added to the low byte), so they take the first 4 KB of context 3, the last pits' side's page. The port keeps the
context the frame holds (`view::Painter::mapped`, `map`), unknown after a flat's picture. Drawing from whatever page
is mapped is a drawing slip of the original that changes nothing the game does: the game goes on the same, and
the frames show it as the original's.

## Animations (2027-01-01; `mods/src/animations.rs`, `core/src/given.rs`)

The original goes on a picture with each pass of the world's loop, whatever it animates. Nothing holds them: the loop waits for one of the clock's
counts a pass (54.9 ms, 18.2 passes a second), and for a second one only where `world_flags2` & 400h is off, which the shipped game always sets
(+22B11). So on a fast PC all go at 18.2 pictures a second; on one of 8 MIPS a pass took about 200 ms and on one of 16 about 100 ms, so 5 to 10.

| What | Pictures | The original, a fast PC | With the mod |
|---|---|---|---|
| Flats (people who stand, fires, fountains, signs) | 2 to 32, the count in the DFA | one a pass: 2 pictures change places 9 times a second, 32 take 1.8 s | each held 2 counts, or longer so that they come round in a second (18 counts) |
| Flats that burn or flow (`FLOWING`) | 4 to 6 | one a pass | 2 counts |
| Water, lava | 5 | one a pass | 3 counts |
| The volcano outdoors | 6 | one a pass | 3 counts |
| A creature's walk | 6 | one every second pass | the same |
| Townspeople's and persons' walk | 6 | one a pass | 2 counts |
| A creature's blow (pictures 8 to 11), a fall (3) | 4, 3 | one a pass, the bite at 10 | 2 counts, seen to its end |
| The weapon in the hand, a person's blow, spells' pictures | | one a pass | left: a blow is timed by them |

Measured in the window (60 pictures a second filmed, without and with the mod): the tavern's barkeeper 18.2 and 2.0 changes a second, its torch 18.2 and 9.2,
the harbour's water 18.2 and 6.0, a rat's bite 55 and 110 ms a picture, a man crossing the street in the same places at the same moments with half as many
steps. The same with the smooth movement on.

**What others chose** for the same pictures: Daggerfall Unity 5 a second for people and animals, 12 for lights, 6 for a creature's walk, 10 for its blow;
OpenTESArena 12 for all, 3 for townspeople who stand, 14 for a blow.

**How:** the core's state, its passes and its own picture stay as they were. The mod has the pass just drawn drawn again (`Screen::given`) with the
pictures it names (`Given`), only where drawing it again without them is that pass's picture, pixel for pixel; the smooth movement's pictures
have them too (`Scene::with_given`). `rrc mods animations` over the 117 sessions with people, creatures or water: the game is the core's.

Some files have empty pictures (GUARD1M's second to fourth of five, CRYSBALL, one or two of NCART1): a guard blinks away in the original. It changes nothing the
game does, a drawing slip; the mod leaves the empty ones out (`Flat::pictures`).
