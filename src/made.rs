//! Made dungeons (roadmap phase 9): the main quest's and the wilderness's dungeons (`location_kind` 3), each level
//! put together from `random1.mif`'s 32 x 32 blocks by the dungeon's seed (notes/systems.md, "Made dungeons").

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::new_game::{PAGE_FRAME, chunks};
use crate::{Arena, header_word, unported};

/// The program's data segment's base in the image (DS:0).
const DS: u32 = 0x3BA00;
/// DS:6540: the blocks' MIF.
const BLOCKS_MIF: &str = "random1.mif";
/// DS:654C: the MIF load_level reads for a made dungeon's header and its first chunks.
const BLANK_MIF: &[u8] = b"blank.mif";
/// DS:1385: a made place's MIF's name for enter_level (load_level doesn't load it).
pub(crate) const MADE_MIF: &[u8] = b"#";
/// DS:4718: a made dungeon's INF (`rd1.inf`).
const MADE_INF: u16 = 0x4718;
/// DS:6564: the stairs' places, a word each (the map's byte offset: its row, its column times 2), four a row of
/// blocks.
const STAIRS: u32 = DS + 0x6564;
/// A map's row: 128 cells.
const ROW: usize = 128;
/// A block's side.
const BLOCK: usize = 32;
/// The way up's wall (`exit_walls`' first in rd1.inf) and the way down's, both bytes of their cells.
const UP: u8 = 0x1D;
const DOWN: u8 = 0x1C;
/// +02CC6: the made level's edge, a wall all round.
const EDGE: u16 = 0x7800;
/// `level_targets` holds 64.
const TARGETS: usize = 0x40;

/// A made dungeon's state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    /// DS:05FC: the seed the dungeon was made by (`+028BC`); a level's blocks are drawn with it plus the level's
    /// number (`+0299F`).
    pub seed: u32,
    /// DS:05E8..05FB: the stairs' places by level (`+028BC`), each an index of `STAIRS` (its byte offset): level n's
    /// way up at 2n, its way down at 2n + 1, the next level's way up the same place as its way down.
    pub stairs: Vec<u8>,
    /// DS:6596: the level's group of eight blocks in random1.mif (0, 8, 16 or 24), drawn as the level is made.
    pub group: u16,
    /// DS:0FE2..0FE5: the main quest's two dungeons (each its location's id & 1Fh, then its province), which have 4
    /// levels (`+23814`).
    pub quest_places: Vec<u8>,
}

impl Default for Made {
    fn default() -> Self {
        Made { seed: 0, stairs: vec![0; 20], group: 0, quest_places: vec![0; 4] }
    }
}

impl Made {
    fn sized(&mut self) {
        self.stairs.resize(20, 0);
        self.quest_places.resize(4, 0);
    }
}

impl Arena {
    /// `+00CAD`'s kind 3 (`+00DE6`): the dungeon's seed the location's (`location_global`'s second dword), a
    /// wilderness dungeon's (`player_state` & 80h) plus its window's place in the grid (DS:060A << 6 + DS:0608) and
    /// `player_state` | 4000h; `world_flags2` & FDFFh; its levels (`+23814`), made (`+028BC`: two blocks by two in the
    /// wilderness, by one for the main quest's), and entered (`+009FA`).
    pub(crate) fn enter_made(&mut self, tick: &Tick) {
        self.made.sized();
        let g = |i: usize| u32::from(self.location.global.get(i).copied().unwrap_or(0));
        let mut seed = g(2) | g(3) << 16;
        if self.player.state & 0x80 != 0 {
            let window = (self.wild.window[1] << 6).wrapping_add(self.wild.window[0]);
            seed = seed.wrapping_add(u32::from(window));
            self.player.state |= 0x4000;
        }
        self.random.seed = seed;
        self.flags.world2 &= 0xFDFF;
        let levels = self.made_levels();
        let deep = u16::from(self.player.state & 0x4000 != 0);
        self.make_dungeon(1, deep, levels);
        self.enter_made_level(tick);
    }

    /// `+23814`: a dungeon's levels, 1 or 2 (a draw), or 4 for the main quest's two (DS:0FE2..0FE5: the location's
    /// id & 1Fh and province).
    fn made_levels(&mut self) -> u16 {
        let levels = self.random.range(1, 3);
        let (id, province) = (self.location.id & 0x1F, self.location.province);
        let q = &self.made.quest_places;
        if (province == q[1] && id == q[0]) || (province == q[3] && id == q[2]) {
            return 4;
        }
        levels
    }

    /// `+028BC`: the dungeon's size, `wide` + 1 blocks by `deep` + 1 (three wide where both are 0), `world_flags` &
    /// 7FFBh, `world_flags2` | 800h, DS:05FC the seed, the header's width, depth and levels (+21, +23, +19), level 0;
    /// each level's stairs drawn (`+02939`, the way down never where the way up is); then blank.mif loaded
    /// (`load_level`), the header's three kept.
    fn make_dungeon(&mut self, wide: u16, deep: u16, levels: u16) {
        let (mut w, h) = (wide + 1, deep + 1);
        if w + h == 2 {
            w += 1;
        }
        self.flags.world &= 0x7FFB;
        self.flags.world2 |= 0x800;
        self.made.seed = self.random.seed;
        let header = &mut self.level.header;
        header.resize(header.len().max(61), 0);
        header[21..23].copy_from_slice(&(w << 5).to_le_bytes());
        header[23..25].copy_from_slice(&(h << 5).to_le_bytes());
        header[19..21].copy_from_slice(&levels.to_le_bytes());
        self.level.number = 0;
        let mut at = 0;
        let first = self.stairs_drawn(w, h);
        self.made.stairs[at] = first;
        at += 1;
        let mut n = levels;
        loop {
            let mut place = self.stairs_drawn(w, h);
            while place == self.made.stairs[at - 1] {
                place = self.stairs_drawn(w, h);
            }
            self.made.stairs[at] = place;
            at += 1;
            if n == 1 {
                break;
            }
            self.made.stairs[at] = place;
            at += 1;
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        let kept: Vec<u8> = self.level.header[19..25].to_vec();
        self.load_level_named(BLANK_MIF);
        self.level.header.resize(self.level.header.len().max(61), 0);
        self.level.header[19..25].copy_from_slice(&kept);
    }

    /// `+02939`: a block drawn for a way up or down: a draw modulo the blocks down times 8, plus a draw modulo the
    /// blocks across times 2 (an index of `STAIRS`, in bytes).
    fn stairs_drawn(&mut self, across: u16, down: u16) -> u8 {
        let row = (self.random.word() % down.max(1)) as u8;
        let column = (self.random.word() % across.max(1)) as u8;
        (row << 3).wrapping_add(column.wrapping_mul(2))
    }

    /// `+009FA`, a made dungeon entered: the light's table (`+00B89`, the presentation's), the fog none, DS:C8FC 0Dh
    /// and DS:C8FD 2, `player_state` | 800h, `world_flags` & 7FFBh, `world_flags2` & FDFFh, the dark colours 70h, the
    /// tasks (`+00B15`, or with `player_state` & 80h `+00B4F`: DS:CD32 the made level's, `+02957`; DS:CD4E the
    /// leaving), DS:CB84 rd1.inf, the music's level none, DS:430E 0; enter_level with DS:1385's `#`.
    fn enter_made_level(&mut self, tick: &Tick) {
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: false });
        self.town.fog = 0;
        self.player.state |= 0x800;
        self.flags.world &= 0x7FFB;
        self.flags.world2 &= 0xFDFF;
        self.sight.dark = vec![0x70, 0x70];
        self.town.leave_task = if self.player.state & 0x80 != 0 {
            crate::places::START_LEAVE
        } else {
            crate::places::DUNGEON_LEAVE
        };
        self.town.cell_text_task = crate::places::CELL_TEXT_TASK;
        self.town.inf_at = MADE_INF;
        self.music.level = 0xFF;
        self.music.hold = 0;
        self.level.set_mif(MADE_MIF);
        self.enter_level(tick);
    }

    /// `+02974`, DS:CD2A's task in a made dungeon (`world_flags2` & 800h) as it is entered: the level made
    /// (`+02957`), and the view south of level 0's way up (half a cell east, a cell and a half south).
    pub(crate) fn made_settled(&mut self) {
        self.made_level();
        self.made.sized();
        let place = self.stairs_place(self.made.stairs[0]);
        let [column2, row] = place.to_le_bytes();
        self.moved.x = (u16::from(column2 >> 1) << 7).wrapping_add(0x40);
        self.moved.y = (u16::from(row) << 7).wrapping_add(0xC0);
    }

    /// A stairs' place (`STAIRS` at the byte offset `index`).
    fn stairs_place(&self, index: u8) -> u16 {
        let b = program().bytes(STAIRS + u32::from(index), 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    /// `+02957`, DS:CD32's task in a made dungeon: DS:C765 0 (the targets), the level made (`+0299F`), its lights
    /// from the map (`+0081A`), `walk_accel` 0, DS:CB84 rd1.inf.
    pub(crate) fn made_level(&mut self) {
        self.level.target_count = 0;
        self.blocks_put(self.level.number);
        self.lights_from_map();
        self.movement.accel = 0;
        self.town.inf_at = MADE_INF;
    }

    /// `+0299F`: level `number` put together: random1.mif opened, the map all 0101h, the seed DS:05FC + the number
    /// (the seed as it was after), the group of blocks (a draw & 3, times 8), each block (`+02A54`); the way up's
    /// cell 1D1Dh and, but on the last level, the way down's 1C1Ch; the edge (`+02CC6`).
    fn blocks_put(&mut self, number: u8) {
        self.made.sized();
        self.level.number = number;
        let mif = match crate::texts::game_file(BLOCKS_MIF) {
            Ok(mif) => mif,
            Err(e) => {
                unported(&format!("a made dungeon's blocks: {e}"));
                return;
            }
        };
        let blocks: Vec<Vec<u8>> =
            chunks(&mif).into_iter().filter(|(tag, _)| tag == b"LEVL").map(|(_, body)| body).collect();
        let map = self.map.get_or_insert_with(Vec::new);
        map.clear();
        map.resize(ROW * ROW, 0x0101);
        let kept = self.random.seed;
        self.random.seed = self.made.seed.wrapping_add(u32::from(number));
        self.made.group = (self.random.word() & 3) << 3;
        let (width, depth) = (header_word(&self.level, 21), header_word(&self.level, 23));
        for row in 0..usize::from(depth >> 5) {
            for column in 0..usize::from(width >> 5) {
                // +02A54: past the MHDR (43h), the block's LEVL a draw & 7 into the group.
                let which = usize::from((self.random.word() & 7) + self.made.group);
                let at = row * BLOCK * ROW + column * BLOCK;
                match blocks.get(which) {
                    Some(block) => self.block_read(block, at),
                    None => unported("a made dungeon's block past random1.mif's LEVLs"),
                }
            }
        }
        self.random.seed = kept;
        let at = 2 * usize::from(number);
        let up = usize::from(self.stairs_place(self.made.stairs[at]) >> 1);
        let map = self.map.get_or_insert_with(Vec::new);
        map[up] = u16::from_le_bytes([UP, UP]);
        let last = header_word(&self.level, 19).wrapping_sub(1) as u8;
        if last != number {
            let down = usize::from(self.stairs_place(self.made.stairs[at + 1]) >> 1);
            let map = self.map.get_or_insert_with(Vec::new);
            map[down] = u16::from_le_bytes([DOWN, DOWN]);
        }
        // +06766: random1.mif's file let go (its handle, or a GLOBAL.BSA member's flag ACD.EXE+06839): the port holds
        // no handle (`new_game::load_level`).
        self.made_edge();
    }

    /// `+02A73`: a block's chunks read into the map at `at` (its first cell): LOCK appended to `level_locks` and TRIG
    /// to `level_texts`, both as they are (the block's own places: quirk made_blocks_locks_and_texts_unplaced); TARG
    /// appended to the targets (64 at most), each moved by the block's place; LITE into the lights from the first
    /// (`level_light_count` 0 at each block: only the last block's kept, and those from the map after,
    /// `+0081A`); FLOR (the page frame added) and MAP1, 32 rows of 32; the rest skipped.
    fn block_read(&mut self, block: &[u8], at: usize) {
        let placed = !rrc_runtime::keeps("made_blocks_locks_and_texts_unplaced");
        let (block_x, block_y) = ((at % ROW) as u8, (at / ROW) as u8);
        self.level.light_count = 0;
        for (tag, body) in chunks(block) {
            match &tag {
                b"LOCK" => {
                    let count = (body.len() / 3) as u8;
                    // +02AB9: the place a byte (3 times the count, wrapping).
                    let from = usize::from(self.level.lock_count.wrapping_mul(3));
                    self.level.lock_count = self.level.lock_count.wrapping_add(count);
                    for (i, &b) in body.iter().enumerate() {
                        let b = if placed && i % 3 < 2 {
                            b.wrapping_add(if i % 3 == 0 { block_x } else { block_y })
                        } else {
                            b
                        };
                        if let Some(lock) = self.level.locks.get_mut(from + i) {
                            *lock = b;
                        }
                    }
                }
                b"TARG" => {
                    let count = body.len() / 2;
                    let from = usize::from(self.level.target_count);
                    if count + from > TARGETS {
                        continue;
                    }
                    self.level.target_count = (from + count) as u8;
                    self.level.targets.resize(TARGETS, 0);
                    let shift = u16::from_le_bytes([block_x, block_y]);
                    for (i, w) in body.as_chunks::<2>().0.iter().enumerate() {
                        self.level.targets[from + i] = u16::from_le_bytes(*w).wrapping_add(shift);
                    }
                }
                b"TRIG" => {
                    let count = body.len() / 4;
                    let from = 2 * usize::from(self.level.text_count);
                    self.level.text_count = self.level.text_count.wrapping_add(count as u8);
                    for (i, w) in body.as_chunks::<2>().0.iter().enumerate() {
                        let mut w = u16::from_le_bytes(*w);
                        if placed && i % 2 == 0 {
                            w = w.wrapping_add(u16::from_le_bytes([block_x, block_y]));
                        }
                        if let Some(t) = self.level.texts.get_mut(from + i) {
                            *t = w;
                        }
                    }
                }
                b"LITE" => {
                    let from = 3 * usize::from(self.level.light_count);
                    self.level.light_count = self.level.light_count.wrapping_add((body.len() / 6) as u16);
                    for (i, w) in body.as_chunks::<2>().0.iter().enumerate() {
                        if let Some(l) = self.level.lights.get_mut(from + i) {
                            *l = u16::from_le_bytes(*w);
                        }
                    }
                }
                b"FLOR" | b"MAP1" => {
                    let size = usize::from(u16::from_le_bytes([
                        body.first().copied().unwrap_or(0),
                        body.get(1).copied().unwrap_or(0),
                    ]));
                    let bytes = rrc_runtime::codecs::lzhuf(body.get(2..).unwrap_or(&[]), size);
                    let words: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&w| u16::from_le_bytes(w)).collect();
                    let floor = &tag == b"FLOR";
                    let target = if floor { &mut self.floor } else { &mut self.map };
                    let target = target.get_or_insert_with(|| vec![PAGE_FRAME; ROW * ROW]);
                    target.resize(ROW * ROW, 0);
                    let add = if floor { PAGE_FRAME } else { 0 };
                    for r in 0..BLOCK {
                        for c in 0..BLOCK {
                            let w = words.get(r * BLOCK + c).copied().unwrap_or(0);
                            target[at + r * ROW + c] = w.wrapping_add(add);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `+02CC6`: the level's first and last rows and each row's first and last cells 7800h.
    fn made_edge(&mut self) {
        let (width, depth) = (usize::from(header_word(&self.level, 21)), usize::from(header_word(&self.level, 23)));
        let Some(map) = self.map.as_mut() else { return };
        let (width, depth) = (width.min(ROW), depth.min(ROW));
        if width == 0 || depth == 0 {
            return;
        }
        map[..width].fill(EDGE);
        let last = (depth - 1) * ROW;
        map[last..last + width].fill(EDGE);
        for row in 0..depth {
            map[row * ROW] = EDGE;
            map[row * ROW + width - 1] = EDGE;
        }
    }

    /// `+00ED5`'s `+00E35`, a made dungeon left: `location_kind` 1 with `player_state` & 80h (back to the
    /// wilderness, `world_flags2` | 2000h and DS:0FCE 0), else 0 for 1, else as it is; `player_state` & BF7Fh and
    /// `world_flags2` & F7FFh; first `+009FA`'s end: the tasks none, `player_state` & F7FFh.
    pub(crate) fn made_left(&mut self) {
        self.town.leave_task = 0;
        self.town.cell_text_task = 0;
        self.player.state &= 0xF7FF;
        let kind = if self.player.state & 0x80 != 0 {
            1
        } else if self.level.location_kind == 1 {
            0
        } else {
            self.level.location_kind
        };
        self.level.location_kind = kind;
        self.player.state &= 0xBF7F;
        self.flags.world2 &= 0xF7FF;
        if kind == 1 {
            self.flags.world2 |= 0x2000;
            self.town.back.resize(2, 0);
            self.town.back[0] = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dungeons a job goes to are the provinces' own, 34 to 47 (`+27CA2`), each level two of random1.mif's blocks
    /// of one group side by side (`make_dungeon`, not the wilderness's), its last with a way up alone: beside every
    /// target of theirs at least one of the eight cells is empty, so the search for the one to rescue's place (`+1BACE`,
    /// `rescue_cell`) never reads past its table. Skipped without the game's files.
    #[test]
    fn a_target_of_a_job_s_dungeon_has_a_cell_free_beside_it() {
        const WIDE: usize = 2 * BLOCK;
        if rrc_runtime::original::game_dir().is_none() || rrc_runtime::original::try_program().is_err() {
            return;
        }
        let mif = crate::texts::game_file(BLOCKS_MIF).unwrap();
        let mut blocks = Vec::new();
        for (_, level) in chunks(&mif).into_iter().filter(|(tag, _)| tag == b"LEVL") {
            let (mut map, mut targets) = (Vec::new(), Vec::new());
            for (tag, body) in chunks(&level) {
                match &tag {
                    b"MAP1" => {
                        let size = usize::from(u16::from_le_bytes([body[0], body[1]]));
                        let words = rrc_runtime::codecs::lzhuf(&body[2..], size);
                        map = words.as_chunks::<2>().0.iter().map(|&w| u16::from_le_bytes(w)).collect();
                    }
                    b"TARG" => targets = body.as_chunks::<2>().0.to_vec(),
                    _ => {}
                }
            }
            blocks.push((map, targets));
        }
        assert_eq!(blocks.len(), 32);
        let mut least = 8;
        for pair in 0..4 * 64 {
            let group = pair / 64 * 8;
            let pair = [&blocks[group + pair % 64 / 8], &blocks[group + pair % 8]];
            for up in 0..2 {
                let cell = |x: usize, y: usize| -> u16 {
                    if x == 0 || y == 0 || x == WIDE - 1 || y == BLOCK - 1 {
                        return EDGE;
                    }
                    let stairs = program().bytes(STAIRS + 2 * up, 2);
                    if (x, y) == (usize::from(stairs[0] >> 1), usize::from(stairs[1])) {
                        return u16::from_le_bytes([UP, UP]);
                    }
                    pair[x / BLOCK].0[y * BLOCK + x % BLOCK]
                };
                for (side, block) in pair.iter().enumerate() {
                    for target in &block.1 {
                        let (x, y) = (usize::from(target[0]) + side * BLOCK, usize::from(target[1]));
                        if cell(x, y) != 0 {
                            continue;
                        }
                        let around = (y - 1..=y + 1).flat_map(|b| (x - 1..=x + 1).map(move |a| (a, b)));
                        let free = around.filter(|&at| at != (x, y) && cell(at.0, at.1) == 0).count();
                        least = least.min(free);
                    }
                }
            }
        }
        assert_eq!(least, 1);
    }
}
