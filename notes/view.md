# The 3D view: what it draws and how (M6)

The renderer the port is porting, function by function, as `rrc compare cell --transplant 1 --feed
level.flats,hit_effects` names it (Rrecreate D107). Inventory: `rrc pass cell --tick 2 --in ACD.EXE+0C923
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
  (al >> 1) + CL, at most 7: the `view_doors` hook's writes, D98). Its plain walls from +0CE61: to read.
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
- `+0AE0D`, the facing test: the quad's midpoint (BAF6 = (x0 + x1) / 2, BAF8 = (y0 + y1) / 2); CH = C0h, or
  40h if the midpoint's x is east of the camera's; CL = 0, or 80h if its y is south; with the face's
  direction DS:CCF8 (0 to 3, × 40h) matching CH or CL: CF. Skipped with CCF8 = -1 or DS:CB37 = 0Dh.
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
- `+0B7A9` (a light's x, y): which side of the face's midpoint (BAF6, BAF8) it is, as `+0AE0D`; CF if a side
  matches BA7E (the face's direction << 6): a light behind the face, dimmer. No flag with CCF8 = -1 or CB37
  = 0Dh.
- The lights: DS:C3DE (count C3DC) and DS:BBCC (count BC8C), and the levels C8E7 (the most), C8E9 (one
  reaching it), C8EB (out of range): where they come from is to be found (`rrc show DS:C3DE` for writers).
- `+0E032` (ported, `Projection::heights`): AX × DS:CCF4 / CX, BX × DS:CCF6 / CX (16-bit signed).
- `+0B7DC` (ported, `view::dark_column`): x AX, rows BX to CX (inclusive, clipped; nothing past the clip)
  filled with DS:C3C6 through generated code (DS:CD8E: an unrolled store, cut short by a RET at 5 × rows).
- The texture segment (DS:9030, an EMS page frame: E000h) holds the textures and the light tables, which the
  presentation must load as the original does (the INF's textures, NORMAL.LGT): to be read.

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

## Status

- The presentation (`Screen`, `src/main.rs`) keeps the screen given at the transplant and draws nothing: the
  screen first differs at tick 2 (41105 pixels, the view).
- Ported (`src/view.rs`, ahead of its callers): the column drawer `+0B835`, a far face's set-up and columns
  `+0AFD6` and `+0AE59`, a near face `+0BBB6`, `+0E032`, `+0B7DC`, the copy `+0A7B4` (its plain path), the
  rotation `+093BC` (`rotate`), a corner's projection `+0ADD4` (`Projection::corner`), a face's light
  `+0B649` with `+0B6AB`, `+0B6EB`, `+0B720`, `+0B777`, `+0B7A9` (`Lights::face`), the near clip `+0B049`
  with `+0E045`, `+0B145` (`Quad::clip`).
  `collision_grid` (DS:929E) is the near face's scratch too; `move_player` rebuilds it after the view.
- Ported too: `+0AC13`, a world quad to a wall (`Eye::wall`, the facing test `+0AE0D` with it).
- Next: the rest of `+0CC63` (from +0CDFD: the plain walls' textures and heights, the doors' quads), then
  `+0CF96`, `+0CBFF` (a cap), `+0D344`, the deferred faces (`+0B327`, `+0B358`), and porting `+0D27A`,
  `+0CB20`, `+0CC63`, `+0D0A1`, `+0C9FF`, `+0C980`; the view's set-up in the pass (`+0E12E`: the lights'
  count; `world_loop` +0A2EF: the first light; `+0A5D1`: the centre and the horizon; `+00390`: the levels
  C8E7..); the textures' EMS pages (DS:C8F0, `+0EC03` loads them) and the light tables at F000h; then where a
  face's remaining globals are made (BAFC, BAFE, BA86, CS:AA9E/AAA0):
  `+0B210` / `+0B1AD` (the face records), `+0D27A`, `+0AC13`, `+0AE0D`, `+093BC`, `+0B049`, `+0ADD4`,
  `+0E032`, `+0B649`.. `+0B7A9` (`rrc pass cell --tick 2 --in ACD.EXE+0CC63 --depth 8` for the order), and
  what fills the texture segment.
