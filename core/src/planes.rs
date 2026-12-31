//! The floor and the ceiling (M6): `+0D4B4`'s halves of the view, each its rows cast onto its plane
//! (`+0D78C`), from the tables of each row's ends (`+0DA8E`, `+0DB78`) and of the light along it
//! (`+0DC67`), over the floor's background (`+0DEA8`: the water's or the lava's picture where a liquid was
//! seen, else the dark).

use crate::finer::{Finer, turned};
use crate::view::{Clip, Projection, WIDTH, rotate};

/// The light tables' offsets by level (DS:CCD2, which +0AAA2 fills): F010h + level × 100h, 15 of them.
fn level_table(level: u16) -> u16 {
    0xF010u16.wrapping_add(level.wrapping_mul(0x100))
}
/// The level the light starts from at a point (DS:CCEC: DS:CCD2's 13th).
const DARKEST: u16 = 13;
/// A table row: its left end's x and y, its right end's (world units halved, from the camera).
type Row = [i16; 4];
/// Where a row's cast begins on its plane, x and y, and how far a pixel goes there (16.16 of the units halved).
type Cast = [i32; 4];
/// A build of the tables (`+0DA8E`, and its `+0DB78`): the height, the angle and the walls' height it was made at, and
/// the view's bottom less the bob then (its rows' count).
pub type Build = (i16, u16, u16, i16);

/// The rows the tables' memory holds (DS:CD82's and DS:CD7E's blocks: `+0DB78` copies C8h dwords).
pub const TABLE_ROWS: usize = 100;

/// The floor's and the ceiling's tables as the original's memory holds them (DS:CD82's and DS:CD7E's 100 rows): a
/// build writes the rows it makes, the rest keep an earlier build's, or what the memory held (given at a
/// transplant). The ceiling cast at half the walls' height reads one row past the floor's build (row 0).
#[derive(Debug, Clone, Default)]
pub struct Tables {
    pub floor: Vec<Row>,
    pub ceiling: Vec<Row>,
}

impl Tables {
    /// The two blocks' bytes: 100 rows of four little-endian words each.
    pub fn from_bytes(floor: &[u8], ceiling: &[u8]) -> Tables {
        let row = |r: &[u8]| std::array::from_fn(|i| i16::from_le_bytes([r[2 * i], r[2 * i + 1]]));
        let rows = |b: &[u8]| b.chunks_exact(8).map(row).collect();
        Tables { floor: rows(floor), ceiling: rows(ceiling) }
    }
}

/// `rows` written over the first of `memory`'s (at least `TABLE_ROWS` of them).
fn write(memory: &mut Vec<Row>, rows: &[Row]) {
    memory.resize(memory.len().max(TABLE_ROWS).max(rows.len()), [0; 4]);
    memory[..rows.len()].copy_from_slice(rows);
}

/// What `+0DEA8` puts under the floor's rows: with a liquid seen (DS:CB5B), the water's or the lava's
/// picture (its frame, 320 wide), or nothing without the animation's page (DS:C8F2 negative); else the dark.
pub enum Background<'a> {
    Dark,
    Picture(&'a [u8]),
    Nothing,
}

/// The camera as the planes see it: where it is (`moved_position`), its angle (`player_angle`).
#[derive(Debug, Clone, Copy)]
pub struct Eye {
    pub x: i16,
    pub z: i16,
    pub y: i16,
    pub angle: u16,
}

/// What the halves draw with: the camera, the projection and the clip (`view_rect`'s), the walls' height
/// (DS:D80C), `world_flags` and `world_flags2`, the dark colour (DS:C3C6) and the ceiling's fill (C3C7), the
/// lights (x, y, radius; the camera's first) and the brightest level they reach (`light_levels`' first),
/// the floor (FLOR) and `floor_limit`, the page frame's page (the textures' first: floor textures by their
/// cell's high byte, E0h the first; the light tables), the ceiling's texture's offset in it (DS:CB64).
pub struct Planes<'a> {
    pub eye: Eye,
    /// Where they are between whole units, for a picture between two passes: none in the game's own.
    pub finer: Option<Finer>,
    /// The height and angle the tables were built at (`Tables`): the rows are cast from them, the light and the
    /// texels from the eye.
    pub built: Eye,
    /// The view's bottom less the bob they were built at (DS:C3A2 less DS:C3D8 then): their rows' count. None (a
    /// transplant), the drawing's.
    pub built_rows: Option<i16>,
    pub sines: &'a [i16],
    pub projection: Projection,
    pub clip: Clip,
    pub wall_height: i16,
    pub flags: u16,
    pub flags2: u16,
    pub dark: u8,
    pub ceiling_fill: u8,
    pub lights: &'a [(i16, i16, u16)],
    pub most: u16,
    pub floor: &'a [u16],
    pub floor_limit: u16,
    pub page: &'a [u8],
    pub ceiling: u16,
    /// Outdoors, the sky's dither (`+22C81`: 100 rows of 8 bytes).
    pub sky: Option<&'a [u8]>,
    /// Outdoors, `world_flags2` & 20h as the floor's half began (the sky's rows skipped), and what DS:CD1A's task
    /// then drew (`outdoors::sky_task`: 1 fogged, the rows above the horizon filled, `+2347C`; 2 nothing; 0 the
    /// horizon).
    pub fog: (bool, u8),
    /// The horizon's pictures, the clouds' first.
    pub horizon: &'a [OnHorizon],
    /// The volcano over Morrowind's horizon (`+294B1`), drawn before them.
    pub volcano: Option<Volcano>,
    /// The sky's objects (`+0E41A`), the game's state they're drawn by, and the sky's colours' table and offset.
    pub sky_objects: Option<(&'a crate::sky::Sky, crate::sky::Now, &'a [u8], usize)>,
    /// The tables' memory (the presentation's, kept across frames).
    pub tables: &'a std::cell::RefCell<Tables>,
}

/// A picture on the horizon as the presentation has it: its pixels (recoloured at a light step), its size, its place
/// (`outdoors::OnHorizon`) and a cloud's own row.
pub struct OnHorizon {
    pub pixels: Vec<u8>,
    pub size: (u16, u16),
    pub x: i16,
    pub z: i16,
    pub row: Option<u16>,
}

/// The volcano over Morrowind's horizon as the presentation has it (`outdoors::Horizon`'s `volcano`): its picture (a
/// DFA's frame or the IMG's pixels), its size, its place, and whether it is the IMG (`horizon_volcano` 3).
pub struct Volcano {
    pub pixels: Vec<u8>,
    pub size: (u16, u16),
    pub x: i16,
    pub z: i16,
    pub img: bool,
}

impl Planes<'_> {
    /// What the tables' builds count their rows from (`+0DAB4`, `+0DBAC`): the view's bottom less the bob as they
    /// were built, else as drawn.
    fn rows_base(&self, horizon: i16) -> i16 {
        self.built_rows.unwrap_or(self.clip.bottom.wrapping_sub(horizon))
    }

    /// `+0DA8E` (the floor's, with the camera's height over it) and `+0DB78` (the ceiling's, with the walls'
    /// height less the camera's: the product's high word dropped before the division): for each row r from
    /// 2 to `last` (exclusive), its depth (height × DS:CCF6 / r) and the clip's edges' laterals there (depth
    /// × (left - centre) / DS:CCF4, and its negative), each turned by 1FFh - the angle, halved.
    fn table(&self, height: u16, last: i16, low_word: bool) -> Vec<Row> {
        self.table_at(height, self.built.angle, last, low_word)
    }

    /// `+0DA8E` and its `+0DB78` as a build made them, into the tables' memory: the floor's rows 2 to its rows' count
    /// and 2 more; the ceiling's, at half the walls' height the floor's 100 copied, else its rows 2 to the count and 3
    /// more (102 past 100), unless filled (`world_flags2` & 8).
    pub fn apply(&self, (z, angle, walls, count): Build) {
        let mut tables = self.tables.borrow_mut();
        let floor = self.table_at(z as u16, angle, count.wrapping_add(2), false);
        write(&mut tables.floor, &floor);
        if self.flags2 & 8 != 0 {
            return;
        }
        if z == (walls >> 1) as i16 {
            tables.ceiling = tables.floor[..TABLE_ROWS].to_vec();
            return;
        }
        let mut last = count.wrapping_add(3);
        if last as u16 > 100 {
            last = 102;
        }
        let ceiling = self.table_at(walls.wrapping_sub(z as u16), angle, last, true);
        write(&mut tables.ceiling, &ceiling);
    }

    /// The height, the angle and the walls' height the tables' memory was last built at (a transplant gives the
    /// memory alone): the first whose floor's first rows `table_at` makes again, the eye's height tried first, then
    /// the walls' height (`walls`, then 100, a level's load's) whose ceiling's rows it makes again. None where no
    /// build made them (the memory before any).
    pub fn held_build(&self, walls: u16) -> Option<(i16, u16, u16)> {
        const ROWS: usize = 4;
        let tables = self.tables.borrow();
        let floor = tables.floor.get(..ROWS)?;
        if floor.iter().all(|r| *r == [0; 4]) {
            return None;
        }
        let last = (ROWS + 2) as i16;
        let heights = std::iter::once(self.eye.z).chain((1..=1000).filter(|&z| z != self.eye.z));
        for z in heights.filter(|&z| z > 0) {
            let Some(angle) = (0..0x200u16).find(|&a| self.table_at(z as u16, a, last, false)[..] == *floor) else {
                continue;
            };
            let ceiling = tables.ceiling.get(..ROWS);
            let walls = [walls, 100]
                .into_iter()
                .find(|&w| {
                    ceiling.is_some_and(|c| {
                        if z == (w >> 1) as i16 {
                            c == floor
                        } else {
                            self.table_at(w.wrapping_sub(z as u16), angle, last, true)[..] == *c
                        }
                    })
                })
                .unwrap_or(walls);
            return Some((z, angle, walls));
        }
        None
    }

    /// (x, y) as the view sees it (`+093BC`: lateral and depth), from the middle of the map's horizon.
    fn turned(&self, x: i16, y: i16) -> (i16, i16) {
        match &self.finer {
            Some(finer) => {
                let (lateral, depth) = turned(finer.angle, f64::from(x), f64::from(y));
                (lateral.round() as i16, depth.round() as i16)
            }
            None => rotate(self.sines, self.eye.angle, x, y),
        }
    }

    /// The cast of `row` over `width` pixels: from its left end, under the eye, to its right.
    fn cast(&self, row: Row, width: i16) -> Cast {
        let [x0, y0, x1, y1] = row;
        let from = |at: i16, eye: i16| (i32::from(at) << 16).wrapping_add(i32::from((eye as u16 >> 1) as i16) << 16);
        let step = |from: i16, to: i16| (i32::from(to.wrapping_sub(from)) << 16) / i32::from(width);
        [from(x0, self.eye.x), from(y0, self.eye.y), step(x0, x1), step(y0, y1)]
    }

    /// And of the table's row `i` of the floor or the ceiling (`way` as `rows` has it) made as `table_at` does, nothing of it
    /// rounded.
    fn finer_cast(&self, finer: &Finer, i: usize, way: i16, width: i16) -> Cast {
        let p = &self.projection;
        let ((z, angle), walls) = (finer.built, f64::from(self.wall_height));
        let height = if way > 0 || self.built.z == self.wall_height >> 1 { z } else { walls - z };
        let depth = height * f64::from(p.focal_y) / (i + 2) as f64;
        let lateral = depth * f64::from(self.clip.left.wrapping_sub(p.centre)) / f64::from(p.focal_x);
        let (left, right) = (turned(511.0 - angle, lateral, depth), turned(511.0 - angle, -lateral, depth));
        // Halved: 16.16 of two units, which their halves rounded down lose half of one of.
        let from = |at: f64, eye: f64| (((at + eye) / 2.0 - 0.5) * 65536.0) as i32;
        let step = |from: f64, to: f64| ((to - from) / 2.0 * 65536.0 / f64::from(width)) as i32;
        [from(left.0, finer.x), from(left.1, finer.y), step(left.0, right.0), step(left.1, right.1)]
    }

    /// The rows of a table built at `angle` (`table`).
    fn table_at(&self, height: u16, angle: u16, last: i16, low_word: bool) -> Vec<Row> {
        let p = &self.projection;
        let product = u32::from(height) * u32::from(p.focal_y as u16);
        let product = if low_word { product & 0xFFFF } else { product };
        let angle = 0x1FFu16.wrapping_sub(angle);
        (2..last.max(2))
            .map(|r| {
                let depth = (product / r as u32) as u16 as i16;
                let lateral = ((i32::from(depth)
                    * i32::from(self.clip.left.wrapping_sub(p.centre)))
                    / i32::from(p.focal_x)) as i16;
                let (x0, y0) = rotate(self.sines, angle, lateral, depth);
                let (x1, y1) = rotate(self.sines, angle, lateral.wrapping_neg(), depth);
                [x0 >> 1, y0 >> 1, x1 >> 1, y1 >> 1]
            })
            .collect()
    }

    /// `+0DD85`: the light's table at a point: from the 13th level, the least of each light's (`+0DDAA`: its
    /// distance max + min / 4; within half its radius the first table, and no more of its list; out to the
    /// radius (half - distance... ) × 13 / half), at most the brightest the lights reach.
    fn light(&self, x: i16, y: i16) -> u16 {
        let mut least = level_table(DARKEST);
        crate::work::count(crate::work::Kind::FloorLight, self.lights.len());
        for &(lx, ly, radius) in self.lights {
            let (dx, dy) = (
                x.wrapping_sub(lx).unsigned_abs(),
                y.wrapping_sub(ly).unsigned_abs(),
            );
            let (small, large) = if dx <= dy { (dx, dy) } else { (dy, dx) };
            let distance = (small >> 2).wrapping_add(large);
            if distance >= radius {
                continue;
            }
            let half = radius >> 1;
            let Some(past) = distance.checked_sub(half) else {
                least = level_table(0);
                break;
            };
            if half == 0 {
                crate::unported(
                    "a light of radius below 2: the original divides by zero and stops (ACD.EXE+0DDDA)",
                );
            }
            let level = (u32::from(past) * 13 / u32::from(half.max(1))) as u16;
            if level > 13 {
                continue;
            }
            least = least.min(level_table(level));
        }
        least.min(level_table(self.most))
    }

    /// `+0DC67`: the light along each of `count` rows of `table`, 8 stretches a row: the first's table, then
    /// each stretch's step (over its 20 pairs of pixels) and the table at its end; a row's last table is
    /// the next row's first (16 words a row).
    fn lights(&self, table: &[Row], count: usize) -> Vec<u16> {
        let mut out = Vec::new();
        let step = self.clip.right.wrapping_sub(self.clip.left) as u16 >> 4;
        for row in table.iter().take(count) {
            let [x0, y0, x1, y1] = row.map(|v| v.wrapping_add(v));
            let (dx, dy) = (
                i32::from(x1.wrapping_sub(x0)),
                i32::from(y1.wrapping_sub(y0)),
            );
            let (ox, oy) = (self.eye.x.wrapping_add(x0), self.eye.y.wrapping_add(y0));
            let mut before = self.light(ox, oy);
            // The last row's end is overwritten by the next row's start.
            out.pop();
            out.push(before);
            let (mut ax, mut ay) = (0i32, 0i32);
            for _ in 0..8 {
                ax = ax.wrapping_add(dx);
                ay = ay.wrapping_add(dy);
                // `shr ecx, 3` (not `sar`), its low word kept.
                let (sx, sy) = (((ax as u32) >> 3) as i16, ((ay as u32) >> 3) as i16);
                let level = self.light(ox.wrapping_add(sx), oy.wrapping_add(sy));
                out.push(
                    (i32::from(level.wrapping_sub(before) as i16) / i32::from(step.max(1) as i16))
                        as u16,
                );
                out.push(level);
                before = level;
            }
        }
        out
    }

    /// The floor's half (`+0D4B4` with 140h): its background (`+0DEA8`), `+0DFA2` (the half above dark with
    /// the camera under the floor); whether the cells' walk (`view::Walk::floor`) and the rows follow.
    pub fn floor_half(&self, buffer: &mut [u8], background: Background) -> bool {
        let flags = self.flags;
        if flags & 0x40 != 0 {
            crate::unported("the floor half filled (world_flags & 40h, +0D4BC)");
            return false;
        }
        let (horizon, clip) = (self.projection.horizon, self.clip);
        match background {
            Background::Picture(frame) => {
                let rows = (clip.bottom - horizon).max(0) as usize;
                let at = horizon.max(0) as usize * WIDTH;
                let n = (rows * WIDTH).min(frame.len());
                if let Some(to) = buffer.get_mut(at..at + n) {
                    to.copy_from_slice(&frame[..n]);
                }
            }
            Background::Dark => fill(
                buffer,
                clip.left,
                horizon,
                clip.right,
                clip.bottom,
                self.dark,
            ),
            Background::Nothing => {}
        }
        let outdoors = flags & 4 != 0;
        if outdoors {
            // +0D502: unless `world_flags2` & 20h (fogged), the sky's rows (`+0DF2F`) and its sun and moons
            // (`+0E41A`); then DS:CD1A's task (`+0A8EF`: the sky's horizon and the fog, `outdoors::sky_task`).
            if !self.fog.0 {
                if let Some(sky) = self.sky {
                    self.sky_rows(buffer, sky);
                }
                match self.sky_objects {
                    Some((sky, now, table, at)) => {
                        sky.draw(buffer, &self.clip, &self.projection, self.sines, now, (table, at));
                    }
                    None => crate::unported("the sky's objects without the sky's colours set (+0E41A)"),
                }
            }
            if self.fog.1 == 1 {
                self.fogged_rows(buffer, self.ceiling_fill);
            } else if self.fog.1 == 0 {
                self.volcano_drawn(buffer);
                self.horizon_drawn(buffer);
            }
        }
        if flags & 0x4000 != 0 {
            fill(
                buffer,
                clip.left,
                horizon,
                clip.right,
                clip.bottom,
                self.dark,
            );
            fill(
                buffer,
                clip.left,
                clip.top,
                clip.right,
                horizon,
                self.ceiling_fill,
            );
            return false;
        }
        // +0D52E: indoors, the half above dark with the camera under the floor (`+0DFA2`).
        if !outdoors && self.eye.z < 0 {
            fill(buffer, clip.left, clip.top, clip.right, horizon, self.dark);
        }
        true
    }

    /// `+294B1`, in the view's clip (not the horizon's pictures'): the volcano turned and projected as they are
    /// (`+2982F`), from x less half its width; a DFA's frame from the horizon less its height and 1 more, not drawn
    /// from the clip's right on or ending at its left or before (`+05A66`); the IMG from the horizon less its height
    /// and 2 more (`+05828`, its flags' 800h leaving colour 0 out).
    fn volcano_drawn(&self, buffer: &mut [u8]) {
        let Some(v) = &self.volcano else { return };
        let p = &self.projection;
        let (x, depth) = self.turned(v.x, v.z);
        if depth <= 100 {
            return;
        }
        let x = (((i32::from(x) * i32::from(p.focal_x)) / i32::from(depth)) as i16).wrapping_add(p.centre);
        let (width, height) = (v.size.0 as i16, v.size.1 as i16);
        let x = x.wrapping_sub(width >> 1);
        let y = if v.img {
            p.horizon - height + 2
        } else {
            if x >= self.clip.right || x.wrapping_add(width) <= self.clip.left {
                return;
            }
            p.horizon - height + 1
        };
        crate::interface::raw_clipped(buffer, &v.pixels, (x, y), v.size, &self.clip);
    }

    /// `+2339D`'s rest (`+233DD`), the clouds then the terrain: each turned by the view's angle (`+2982F`: none 100
    /// or less ahead), its x the projection's on the horizon (`+0E032`), drawn from x less half its width and the
    /// horizon less its height and 1 more (a cloud from its own row), in the clip with its bottom at the horizon less
    /// 1, colour 0 left out (its flags | 800h). The lightning (`+22EE6`) isn't ported.
    fn horizon_drawn(&self, buffer: &mut [u8]) {
        let p = &self.projection;
        let clip = Clip { bottom: p.horizon - 1, ..self.clip };
        for picture in self.horizon {
            let (x, depth) = self.turned(picture.x, picture.z);
            if depth <= 100 {
                continue;
            }
            let x = ((i32::from(x) * i32::from(p.focal_x)) / i32::from(depth)) as i16;
            let x = x.wrapping_add(p.centre);
            let (width, height) = (picture.size.0 as i16, picture.size.1 as i16);
            let y = match picture.row {
                Some(row) => row as i16,
                None => p.horizon - height + 1,
            };
            crate::interface::raw_clipped(buffer, &picture.pixels, (x - (width >> 1), y), picture.size, &clip);
        }
    }

    /// `+0DF2F`: the sky's rows, from the clip's top to the horizon, each its row of the dither (the last the
    /// dither's 100th; 8 bytes, two dwords) repeated over the clip's width in whole 8s (the routine DS:CD8A made,
    /// ended after (right - left + 7) >> 3 of them).
    fn sky_rows(&self, buffer: &mut [u8], sky: &[u8]) {
        let (clip, horizon) = (self.clip, self.projection.horizon);
        let rows = horizon.wrapping_sub(clip.top);
        if rows <= 0 {
            // With none, the original's `loop` would run 65536 times.
            return;
        }
        let chunks = (clip.right.wrapping_sub(clip.left) as u16).wrapping_add(7) >> 3;
        for r in 0..rows {
            let at = usize::from(100u16.wrapping_sub(rows as u16).wrapping_add(r as u16).wrapping_mul(8));
            let Some(pattern) = sky.get(at..at + 8) else { continue };
            let row = (clip.top + r) as usize * WIDTH + clip.left.max(0) as usize;
            for k in 0..usize::from(chunks) {
                if let Some(to) = buffer.get_mut(row + 8 * k..row + 8 * k + 8) {
                    to.copy_from_slice(pattern);
                }
            }
        }
    }

    /// The floor's rows (+0D5BB) with the camera over it, after the cells' walk: they cover what it drew but
    /// where the floor is a liquid.
    pub fn floor_rows(&self, buffer: &mut [u8]) {
        if self.eye.z <= 0 {
            return;
        }
        let horizon = self.projection.horizon;
        let last = self.rows_base(horizon).wrapping_add(2);
        let table = self.table(self.built.z as u16, last, false);
        let mut tables = self.tables.borrow_mut();
        write(&mut tables.floor, &table);
        let rows = self.clip.bottom.wrapping_sub(horizon);
        self.rows(buffer, &tables.floor, rows, 1);
    }

    /// The ceiling's half (`+0D4B4` with FEC0h): its rows (+0D5BB), or with `world_flags2` & 8 its fill.
    /// `+2347C`, DS:CD1A's task fogged (`outdoors::sky_task`): the rows above the horizon (0, 0 and 140h wide, within
    /// the clip) filled with the fog's colour (DS:C3C7, `+09A6E`).
    pub fn fogged_rows(&self, buffer: &mut [u8], colour: u8) {
        let clip = self.clip;
        fill(buffer, clip.left, clip.top, clip.right, self.projection.horizon - 1, colour);
    }

    pub fn ceiling_half(&self, buffer: &mut [u8]) {
        let horizon = self.projection.horizon;
        if self.flags2 & 8 != 0 {
            fill(
                buffer,
                self.clip.left,
                self.clip.top,
                self.clip.right,
                horizon,
                self.ceiling_fill,
            );
            return;
        }
        if self.eye.z <= 0 {
            return;
        }
        let half = (self.wall_height as u16 >> 1) as i16;
        // +0DB78, as it built them: at half the walls' height the floor's table copied.
        let mut tables = self.tables.borrow_mut();
        if self.built.z == half {
            // The floor's 100 rows, its build's and past them the memory's.
            let last = self.rows_base(horizon).wrapping_add(2);
            let table = self.table(self.built.z as u16, last, false);
            write(&mut tables.floor, &table);
            tables.ceiling = tables.floor[..TABLE_ROWS].to_vec();
        } else {
            let mut last = self.rows_base(horizon).wrapping_add(3);
            if last as u16 > 100 {
                last = 102;
            }
            let table = self.table(self.wall_height.wrapping_sub(self.built.z) as u16, last, true);
            write(&mut tables.ceiling, &table);
        }
        let rows = horizon.wrapping_sub(self.clip.top).wrapping_add(1);
        self.rows(buffer, &tables.ceiling, rows, -1);
    }

    /// +0D5BB: indoors (unless `world_flags` & 8000h; DS:C290 and C292, which move and widen it, are 0) the dark
    /// band of 16 rows about the horizon and each row from the 8th out, else each row from the first (down for the
    /// floor, up for the ceiling), cast onto the plane (`+0D78C`), its light from `+0DC67`'s.
    fn rows(&self, buffer: &mut [u8], table: &[Row], rows: i16, way: i16) {
        let horizon = self.projection.horizon;
        let mut first = 0;
        if self.flags & 0x8004 == 0 {
            let at = (horizon - 8).max(0) as usize * WIDTH;
            if let Some(band) = buffer.get_mut(at..at + 16 * WIDTH) {
                band.fill(self.dark);
            }
            first = 8;
        }
        if self.flags & 0x4000 != 0 {
            crate::unported("the floor and the ceiling's rows with world_flags & 4000h (+0D531)");
            return;
        }
        let cast = |i: usize, row: Row, width: i16| match &self.finer {
            Some(finer) => self.finer_cast(finer, i, way, width),
            None => self.cast(row, width),
        };
        // +0D7A3: the floor with `world_flags` & 8000h (a town by day) unlit.
        if self.flags & 0x8000 != 0 && way > 0 {
            let width = self.clip.right.wrapping_sub(self.clip.left).wrapping_add(1);
            let mut y = horizon + first as i16;
            for i in first..rows.max(first as i16) as usize {
                let Some(&row) = table.get(i) else { break };
                self.row_unlit(buffer, (y as usize) * WIDTH + self.clip.left as usize, cast(i, row, width), width);
                y += 1;
            }
            return;
        }
        let lights = self.lights(table, rows.max(0) as usize);
        let width = self.clip.right.wrapping_sub(self.clip.left).wrapping_add(1);
        let mut y = horizon + first as i16 * way;
        for i in first..rows.max(first as i16) as usize {
            let Some(&row) = table.get(i) else { break };
            let start = (y as usize) * WIDTH + self.clip.left as usize;
            self.row(
                buffer,
                start,
                cast(i, row, width),
                width,
                &lights[(i * 16).min(lights.len())..],
                way < 0,
            );
            y += way;
        }
    }

    /// `+0D7AD` (unlit): a row from its left end to its right, two pixels a texel, each its texture's texel as it is,
    /// from the texture of the cell under it (its high byte E0h + its place in the page frame), none at or past
    /// `floor_limit` (the background shows).
    fn row_unlit(&self, buffer: &mut [u8], start: usize, cast: Cast, width: i16) {
        crate::work::count(crate::work::Kind::PlainPixel, width as usize);
        let [mut u, mut v, du, dv] = cast;
        let (du2, dv2) = (du.wrapping_mul(2), dv.wrapping_mul(2));
        let mut at = start;
        for _ in 0..(width as u16 >> 1) {
            u = u.wrapping_add(du2);
            v = v.wrapping_add(dv2);
            let (ui, vi) = ((u >> 16) as i16, (v >> 16) as i16);
            let cell = (((vi >> 6) as u16) << 8).wrapping_add(((ui >> 6) as u16) << 1) & 0x7FFF;
            let high = self.floor.get(usize::from(cell / 2)).copied().unwrap_or(0) & 0xFF00;
            if high < self.floor_limit {
                if high < 0xE000 {
                    crate::unported("a floor texture outside the page frame");
                } else {
                    let texel_at = (((vi & 63) as usize) << 6) + (ui & 63) as usize;
                    let texel = self.page.get((usize::from(high - 0xE000) << 4) + texel_at).copied().unwrap_or(0);
                    if let Some(p) = buffer.get_mut(at..at + 2) {
                        p.fill(texel);
                    }
                }
            }
            at += 2;
        }
    }

    /// `+0D78C` (lit): a row from its left end to its right, two pixels a texel, its light per 40 pixels
    /// stepped along. The floor: each texel from the texture of the cell under it (its high byte E0h + its
    /// place in the page frame), or none at or past `floor_limit` (a liquid: the background shows). The
    /// ceiling: its one texture, a stretch that stays at the 13th level filled with 70h.
    fn row(
        &self,
        buffer: &mut [u8],
        start: usize,
        cast: Cast,
        width: i16,
        lights: &[u16],
        ceiling: bool,
    ) {
        let [mut u, mut v, du, dv] = cast;
        let (du2, dv2) = (du.wrapping_mul(2), dv.wrapping_mul(2));
        let stretch = (width as u16 >> 3) as usize;
        // A stretch filled dark moves u on by DS:D754, which +0D86F makes from EDX after loading DX with
        // `floor_limit` (+0D865): u's step with its fraction replaced, as the original draws it. A drawing slip that
        // changes nothing the game does (Rrecreate D163).
        let skip_u = (((du as u32) & 0xFFFF_0000) | u32::from(self.floor_limit)) as i32;
        let skip_u = skip_u.wrapping_mul(stretch as i32);
        let page = |at: usize| self.page.get(at).copied().unwrap_or(0);
        let mut at = start;
        let word = |i: usize| lights.get(i).copied().unwrap_or(0);
        for k in 0..8 {
            let (mut table, step) = (word(2 * k), word(2 * k + 1));
            let darkest = level_table(DARKEST);
            if ceiling && table == darkest && (word(2 * k + 2) == darkest || step == 0) {
                if let Some(p) = buffer.get_mut(at..at + stretch) {
                    p.fill(0x70);
                }
                u = u.wrapping_add(skip_u);
                v = v.wrapping_add(dv.wrapping_mul(stretch as i32));
                at += stretch;
                continue;
            }
            crate::work::count(crate::work::Kind::FloorPixel, stretch);
            for _ in 0..stretch / 2 {
                u = u.wrapping_add(du2);
                v = v.wrapping_add(dv2);
                let (ui, vi) = ((u >> 16) as i16, (v >> 16) as i16);
                let texel_at = (((vi & 63) as usize) << 6) + (ui & 63) as usize;
                let texture = if ceiling {
                    Some(usize::from(self.ceiling))
                } else {
                    let cell =
                        (((vi >> 6) as u16) << 8).wrapping_add(((ui >> 6) as u16) << 1) & 0x7FFF;
                    let high = self.floor.get(usize::from(cell / 2)).copied().unwrap_or(0) & 0xFF00;
                    if high >= self.floor_limit {
                        None
                    } else if high < 0xE000 {
                        crate::unported("a floor texture outside the page frame");
                        None
                    } else {
                        Some(usize::from(high - 0xE000) << 4)
                    }
                };
                if let Some(texture) = texture {
                    let texel = page(texture + texel_at);
                    let colour = page(usize::from(table & 0xFF00) | usize::from(texel));
                    if let Some(p) = buffer.get_mut(at..at + 2) {
                        p.fill(colour);
                    }
                }
                at += 2;
                table = table.wrapping_add(step);
            }
        }
    }
}

/// `+09A72`: a rectangle, `left` to `right` and `top` to `bottom` inclusive, filled.
fn fill(buffer: &mut [u8], left: i16, top: i16, right: i16, bottom: i16, colour: u8) {
    for y in top.max(0)..=bottom.max(-1) {
        let at = y as usize * WIDTH;
        if let Some(r) = buffer.get_mut(at + left.max(0) as usize..=at + right.max(0) as usize) {
            r.fill(colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planes<'a>(lights: &'a [(i16, i16, u16)], sines: &'a [i16]) -> Planes<'a> {
        Planes {
            eye: Eye {
                x: 0,
                z: 60,
                y: 0,
                angle: 0,
            },
            finer: None,
            built: Eye {
                x: 0,
                z: 60,
                y: 0,
                angle: 0,
            },
            built_rows: None,
            sines,
            projection: Projection {
                focal_x: 160,
                focal_y: 160,
                centre: 159,
                horizon: 73,
            },
            clip: Clip {
                left: 0,
                top: 0,
                right: 319,
                bottom: 146,
            },
            wall_height: 100,
            flags: 0,
            flags2: 0,
            dark: 0x70,
            ceiling_fill: 0x70,
            lights,
            most: 14,
            floor: &[],
            floor_limit: 0xEC00,
            page: &[],
            ceiling: 0,
            sky: None,
            fog: (false, 0),
            horizon: &[],
            volcano: None,
            sky_objects: None,
            tables: Box::leak(Box::new(std::cell::RefCell::new(Tables::default()))),
        }
    }

    #[test]
    fn the_sky_s_rows_are_the_dither_s_last_rows_repeated_in_eights() {
        let sines = vec![0i16; 640];
        let p = planes(&[], &sines);
        // 73 rows above the horizon: the dither's rows 27 to 99.
        let dither: Vec<u8> = (0..800).map(|i| (i / 8) as u8).collect();
        let mut buffer = vec![0u8; WIDTH * 200];
        p.sky_rows(&mut buffer, &dither);
        assert_eq!(buffer[0], 27);
        assert_eq!(buffer[319], 27);
        assert_eq!(buffer[72 * WIDTH + 100], 99);
        assert_eq!(buffer[73 * WIDTH], 0, "the horizon's row is the floor's");
    }

    #[test]
    fn the_light_on_the_floor_falls_off_with_distance() {
        let sines = vec![0i16; 640];
        let lights = [(0, 0, 320)];
        let p = planes(&lights, &sines);
        assert_eq!(
            p.light(100, 0),
            0xF010,
            "within half the radius: the brightest"
        );
        // 160 past half of 320: 13 × 80 / 160 = 6 (the integer part of 6.5).
        assert_eq!(p.light(240, 0), 0xF610);
        assert_eq!(p.light(400, 0), 0xFD10, "out of reach: the 13th");
    }

    #[test]
    fn a_row_s_depth_is_the_height_over_its_distance_from_the_horizon() {
        // The angle 0: sin 0, cos a half (16384), so a point turns to its own half; halved again.
        let mut sines = vec![0i16; 640];
        for s in &mut sines[128..384] {
            *s = 16384;
        }
        let p = planes(&[], &sines);
        let table = p.table(60, 5, false);
        assert_eq!(table.len(), 3, "rows 2, 3, 4");
        // Row 2: depth 60 × 160 / 2 = 4800; the left edge's lateral 4800 × -159 / 160 = -4770.
        let (x, y) = rotate(&sines, 0x1FF, -4770, 4800);
        assert_eq!(
            table[0],
            [
                x >> 1,
                y >> 1,
                rotate(&sines, 0x1FF, 4770, 4800).0 >> 1,
                rotate(&sines, 0x1FF, 4770, 4800).1 >> 1
            ]
        );
    }
}
