//! The wilderness (roadmap phase 7; notes/systems.md, "The wilderness"): a town's gate saves the town's four quarters
//! as chunks (`WILD001..004.RMD`), the place loop's kind 1 makes the world's grid of chunk numbers around them and
//! enters `wild.mif`, and the chunks the view is among are read into the map's four quarters as it walks.

use rrc_runtime::Tick;
use rrc_runtime::original::{program, save, saved};
use serde::{Deserialize, Serialize};

use crate::new_game::PAGE_FRAME;
use crate::{Arena, header_word, unported};

/// The program's data segment's base in the image (DS:0).
const DS: u32 = 0x3BA00;
/// A map's row: 128 cells.
const ROW: usize = 128;
/// A chunk's side, and the grid's: 64.
const SIDE: usize = 64;
/// A chunk's cells.
const CELLS: usize = SIDE * SIDE;
/// `wild_inf`'s bytes, an INF's name's as `inf_name` keeps it.
const INF: usize = 13;
/// DS:3963: the map's four quarters (in words): (0, 0), (64, 0), (0, 64), (64, 64).
const QUARTERS: [usize; 4] = [0, SIDE, SIDE * ROW, SIDE * ROW + SIDE];
/// DS:3900: the chunk lists, a threshold the first draw is counted down by and the list (its count, then its
/// numbers).
const LISTS: u32 = DS + 0x3900;
/// DS:392D: the chunks with people (the second list): the wilderness's citizens where the view's chunk is one.
const PEOPLED: u32 = DS + 0x392D;
/// DS:3882: by a coastal town's number, the grid's quarters that are water (a bit each), a city's from DS:3882, a
/// town's from DS:3885, a village's from DS:3887.
const COASTS: u32 = DS + 0x3882;
/// DS:38F8: the grid's four quarters (32 x 32 each).
const GRID_QUARTERS: [usize; 4] = [0, 0x20, 0x800, 0x820];
/// The water's chunk.
const WATER: u8 = 0x38;
/// DS:1319: the wilderness's MIF.
const WILD_MIF: &[u8] = b"wild.mif";

/// The wilderness's state (DS:0600..0617, DS:ACC2, and its grid in EMS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wild {
    /// The grid of chunk numbers (`wild_grid`, EMS page 11h's F000h): 64 rows of 64.
    pub grid: Vec<u8>,
    /// DS:0600/0602: the view's place when the chunks were last looked at (x, y).
    pub last: Vec<u16>,
    /// DS:0604..0607: the chunk in each quarter of the map.
    pub chunks: Vec<u8>,
    /// DS:0608/060A: the map's first chunk in the grid (x, y).
    pub window: Vec<u16>,
    /// DS:060C..0615 (`+21C8C`), as the wilderness is left: the window (x, y), the view (x, y) and its angle.
    pub kept: Vec<u16>,
    /// DS:0616: the grid's seed (the location's name's first four bytes).
    pub seed: u32,
    /// `wild_inf` (DS:3895, 13 bytes): `inf_name` as the wilderness was left (`+21C8C`), the INF it is made with
    /// again (DS:CB84 3895h).
    #[serde(default)]
    pub inf: Vec<u8>,
}

impl Default for Wild {
    fn default() -> Self {
        Wild {
            grid: vec![0; CELLS],
            last: vec![0; 2],
            chunks: vec![0; 4],
            window: vec![0; 2],
            kept: vec![0; 5],
            seed: 0,
            inf: vec![0; INF],
        }
    }
}

impl Wild {
    fn sized(&mut self) {
        self.grid.resize(CELLS, 0);
        self.last.resize(2, 0);
        self.chunks.resize(4, 0);
        self.window.resize(2, 0);
        self.kept.resize(5, 0);
    }
}

/// A chunk's file (DS:3889, its number's digits at DS:388D..388F).
fn chunk_name(number: u8) -> String {
    format!("WILD{number:03}.RMD")
}

/// `+23643`: words packed: their count, then runs, a positive count of words as they are or a negative count of a
/// word repeated. The run after the last word is decided against the word past the input's end, which is the
/// output's first (the count, 3000h for a chunk: changes nothing, as no chunk ends with it); a repeat found there is
/// written with the word compared before (`bx`).
pub(crate) fn rle_pack(input: &[u16]) -> Vec<u16> {
    let n = input.len();
    let mut out = vec![n as u16];
    let past = out[0];
    let at = |i: usize| input.get(i).copied().unwrap_or(past);
    let (mut si, mut mode, mut start, mut bx) = (0usize, 2u8, 0usize, 0u16);
    let mut cx: u16;
    'runs: loop {
        cx = 1;
        if si >= n {
            break 'runs;
        }
        mode = 2;
        let mut ax = input[si];
        si += 1;
        if at(si) != ax {
            start = si - 1;
            mode = 1;
        }
        loop {
            // +23705: the next word, or the end.
            if si >= n {
                break 'runs;
            }
            bx = ax;
            ax = input[si];
            si += 1;
            if ax != bx {
                if mode == 1 {
                    cx += 1;
                    continue;
                }
                out.push(cx.wrapping_neg());
                out.push(bx);
            } else {
                if mode == 2 {
                    cx += 1;
                    continue;
                }
                out.push(cx);
                out.extend_from_slice(&input[start..start + usize::from(cx)]);
            }
            si -= 1;
            continue 'runs;
        }
    }
    if mode == 2 {
        out.push(cx.wrapping_neg());
        out.push(bx);
    } else {
        out.push(cx);
        out.extend(input.iter().skip(start).take(usize::from(cx)));
    }
    out
}

/// `+235FD`: packed words (`rle_pack`'s) unpacked: the count, then the runs until it is used up.
pub(crate) fn rle_unpack(packed: &[u16]) -> Vec<u16> {
    let mut words = packed.iter().copied();
    let mut left = words.next().unwrap_or(0);
    let mut out = Vec::with_capacity(usize::from(left));
    while left != 0 {
        let Some(n) = words.next() else { break };
        if (n as i16) < 0 {
            let count = n.wrapping_neg();
            left = left.wrapping_sub(count);
            let w = words.next().unwrap_or(0);
            out.extend(std::iter::repeat_n(w, usize::from(count)));
        } else {
            left = left.wrapping_sub(n);
            out.extend(words.by_ref().take(usize::from(n)));
        }
    }
    out
}

/// A town's cell in its wilderness chunk (`+21A2A`): its MAP1 word and its MAP2 word (`next2`, the word the
/// original reads, which is the next cell's: quirk wild_town_walls_next_map2): a city wall 2Fh (3030h), a gate's
/// 2Dh (2F2Fh) or 2Eh (2E2Eh), with MAP2 3030h and the MAP2's 8080h bits; a raised wall Axh of 33h..35h 3030h and
/// MAP2 B0B0h, which never comes (quirk wild_town_raised_walls_lost: it is looked for only among words of two equal
/// bytes); else nothing.
fn town_cell(word: u16, next2: u16) -> (u16, u16) {
    let [al, ah] = word.to_le_bytes();
    let raised = |word: u16| word >> 12 == 0x0A && (0x33..=0x35).contains(&(word as u8 & 0x3F));
    if !rrc_runtime::keeps("wild_town_raised_walls_lost") && (word as i16) < 0 && raised(word) {
        return (0x3030, 0xB0B0);
    }
    if al != ah || word == 0 {
        return (0, 0);
    }
    if (word as i16) < 0 {
        return if raised(word) { (0x3030, 0xB0B0) } else { (0, 0) };
    }
    let map1 = match al {
        0x2F => 0x3030,
        0x2D => 0x2F2F,
        0x2E => 0x2E2E,
        _ => return (0, 0),
    };
    (map1, 0x3030 | (next2 & 0x8080))
}

impl Arena {
    /// `+043A0`, a town's gate (special walls 7 and 8): `world_flags` | 80h, `location_kind` 1, and the town kept as
    /// the wilderness's chunks 1 to 4 (`+21A2A`).
    pub(crate) fn gate_clicked(&mut self) {
        self.flags.world |= 0x80;
        self.level.location_kind = 1;
        self.town_chunks_saved();
    }

    /// `+21A2A`: the map (MAP1) past the MIF's size cleared (its rows past the depth, then each row's cells past the
    /// width), then each quarter of the town (DS:3963) a chunk: its floor (less the page frame, & 0FFFh), its MAP1
    /// and MAP2 (`town_cell`), 6000h bytes packed (`+23643`) and saved as `WILD00n.RMD` (`+09DD2`, in the folder of
    /// the game's running files: `+26814`).
    fn town_chunks_saved(&mut self) {
        let width = usize::from(header_word(&self.level, 21)).min(ROW);
        let depth = usize::from(header_word(&self.level, 23)).min(ROW);
        let Some(map) = self.map.as_mut() else {
            unported("a town's gate clicked with no map");
            return;
        };
        map.resize(ROW * ROW, 0);
        if depth != ROW {
            map[depth * ROW..].fill(0);
        }
        if width != ROW {
            for row in 0..depth {
                map[row * ROW + width..(row + 1) * ROW].fill(0);
            }
        }
        let map = map.clone();
        let floor = self.floor.clone().unwrap_or_default();
        let map2 = self.map2.clone().unwrap_or_default();
        let next = rrc_runtime::keeps("wild_town_walls_next_map2");
        for (q, &quarter) in QUARTERS.iter().enumerate() {
            let mut chunk = vec![0u16; 3 * CELLS];
            for r in 0..SIDE {
                for c in 0..SIDE {
                    let m = quarter + r * ROW + c;
                    let i = r * SIDE + c;
                    // The MAP2 word past the map's last (quarter 3's last cell) is outside it: none here.
                    let m2 = map2.get(if next { m + 1 } else { m }).copied().unwrap_or(0);
                    let (map1, second) = town_cell(map[m], m2);
                    chunk[CELLS + i] = map1;
                    chunk[2 * CELLS + i] = second;
                    chunk[i] = floor.get(m).copied().unwrap_or(0).wrapping_sub(PAGE_FRAME) & 0x0FFF;
                }
            }
            let bytes: Vec<u8> = rle_pack(&chunk).iter().flat_map(|w| w.to_le_bytes()).collect();
            if let Err(e) = save(&chunk_name(q as u8 + 1), &bytes) {
                unported(&format!("a town's chunk saved: {e}"));
            }
        }
    }

    /// `+00CAD`'s kind 1, the wilderness: the location's record again (`+15428`), its weather (`+00F05`),
    /// `world_flags2` | 200h, its grid (`+21834`), then entered (`+0090A`).
    pub(crate) fn enter_wild(&mut self, tick: &Tick) {
        let id = if self.location.province == 8 {
            0x100
        } else {
            u16::from(self.location.id)
        };
        self.set_location(id);
        self.place_weather();
        self.flags.world2 |= 0x200;
        self.make_wild();
        // +0090A: walk_accel 0, player_state & F9FFh, world_flags2 | 200h, world_flags | 4, the INF (+00896: the
        // wilderness's by the climate's row and the weather), enter_level with wild.mif.
        self.movement.accel = 0;
        self.player.state &= 0xF9FF;
        self.flags.world2 |= 0x200;
        self.flags.world |= 4;
        self.town.inf_at = self.town_inf();
        self.level.set_mif(WILD_MIF);
        self.enter_level(tick);
    }

    /// `+21834`: the grid of chunks made with the location's name as the seed (or, back from inside with
    /// `world_flags2` & 2000h, the grid's seed kept, DS:CB84 3895h and `player_state` | 40h): each cell a draw from
    /// the lists (`+21CB6`), a coastal town's water (`+21CDC`), the town's four in the middle; then the window 31, 31
    /// with the view moved into its middle (`+21D3F`: and out of the gate), or the window, view and angle kept; the
    /// seed as it was, and the weather again (`+00F05`).
    fn make_wild(&mut self) {
        self.wild.sized();
        self.wild.chunks[0] = 0xFF;
        self.wild.chunks[1] = 0xFF;
        let kept_seed = self.random.seed;
        if self.flags.world2 & 0x2000 != 0 {
            self.town.inf_at = 0x3895;
            self.player.state |= 0x40;
            self.random.seed = self.wild.seed;
        } else {
            self.random.seed = self.location.name_seed();
            self.wild.seed = self.random.seed;
        }
        self.wild_grid();
        if self.flags.world2 & 0x2000 != 0 {
            self.flags.world2 &= 0xDFFF;
            let k = self.wild.kept.clone();
            self.wild.window = vec![k[0], k[1]];
            self.moved.x = k[2];
            self.moved.y = k[3];
            self.player.angle = k[4];
        } else {
            self.wild.window = vec![0x1F, 0x1F];
            if self.moved.x < 0x1000 {
                self.moved.x = self.moved.x.wrapping_add(0x2000);
                self.wild.window[0] -= 1;
            }
            if self.moved.x > 0x3000 {
                self.moved.x = self.moved.x.wrapping_sub(0x2000);
                self.wild.window[0] += 1;
            }
            if self.moved.y < 0x1000 {
                self.moved.y = self.moved.y.wrapping_add(0x2000);
                self.wild.window[1] -= 1;
            }
            if self.moved.y > 0x3000 {
                self.moved.y = self.moved.y.wrapping_sub(0x2000);
                self.wild.window[1] += 1;
            }
            self.out_of_gate();
        }
        self.random.seed = kept_seed;
        self.place_weather();
    }

    /// `+217B4` (a game loaded in the wilderness): the grid made again from the location's name, as `+21834` makes
    /// it, the window and the view as the game kept them.
    pub(crate) fn wild_grid_again(&mut self) {
        self.wild.sized();
        self.wild.chunks[0] = 0xFF;
        self.wild.chunks[1] = 0xFF;
        let kept_seed = self.random.seed;
        self.random.seed = self.location.name_seed();
        self.wild.seed = self.random.seed;
        self.wild_grid();
        self.random.seed = kept_seed;
    }

    /// The grid's cells drawn (`+21CB6`), a coastal town's water (`+21CDC`), the town's four in the middle.
    fn wild_grid(&mut self) {
        for i in 0..CELLS {
            self.wild.grid[i] = self.wild_draw();
        }
        self.coast();
        for (at, number) in [(0x7DF, 1), (0x7E0, 2), (0x81F, 3), (0x820, 4)] {
            self.wild.grid[at] = number;
        }
    }

    /// `+21CB6`: a chunk drawn: a word counted down by the lists' thresholds (DS:3900) picks a list, a second draw's
    /// low byte modulo the list's count its number.
    fn wild_draw(&mut self) -> u8 {
        let p = program();
        let mut word = self.random.word();
        let mut at = LISTS;
        let list = loop {
            let [threshold, list] = [p.u16s(at, 2)[0], p.u16s(at, 2)[1]];
            match word.checked_sub(threshold) {
                Some(left) => {
                    word = left;
                    at += 4;
                }
                None => break DS + u32::from(list),
            }
        };
        let count = p.bytes(list, 1)[0];
        let low = self.random.word() & 0xFF;
        let index = if count == 0 { 0 } else { low % u16::from(count) };
        p.bytes(list + 1 + u32::from(index), 1)[0]
    }

    /// `+21CDC`: a coastal town's water: by its MIF's name (`level_file_name`: a city's `c` with `w` at +4, a town's
    /// `t` at +4, else a village's at +7), the number after the `w` picks DS:3882's mask, whose low four bits are the
    /// grid's quarters made water (chunk 38h), written below the grid (quirk `wild_coast_written_below_grid`).
    fn coast(&mut self) {
        let name = self.level.file_name.clone();
        let byte = |i: usize| name.get(i).copied().unwrap_or(0);
        let (table, at) = match byte(0) {
            b'c' => (COASTS, 4),
            b't' => (COASTS + 3, 4),
            _ => (COASTS + 5, 7),
        };
        if byte(at) != b'w' {
            return;
        }
        let index = byte(at + 1).wrapping_sub(b'1');
        // +21D21: DS:38F8's quarters from the frame's segment, not from the grid's F000h (quirk
        // wild_coast_written_below_grid): the water lands in the scratch below the grid (nothing mapped there), the
        // grid keeps its chunks.
        if rrc_runtime::keeps("wild_coast_written_below_grid") {
            return;
        }
        let mut mask = program().bytes(table + u32::from(index), 1)[0];
        for &quarter in &GRID_QUARTERS {
            if mask & 1 != 0 {
                for row in 0..32 {
                    let from = quarter + row * SIDE;
                    self.wild.grid[from..from + 32].fill(WATER);
                }
            }
            mask >>= 1;
        }
    }

    /// `+21D3F`: the view moved 300 out of the gate clicked: by `player_cell` less DS:0FD2 (signed: before the gate,
    /// out the other way), along a row (to 80h) x, a step of more than a row x and y the other way, one row y,
    /// more both.
    fn out_of_gate(&mut self) {
        let mut step: u16 = 300;
        let mut d = self.player.cell.wrapping_sub(self.town.door);
        if (d as i16) < 0 {
            step = step.wrapping_neg();
            d = d.wrapping_neg();
        }
        let (x, y) = (&mut self.moved.x, &mut self.moved.y);
        if d > 0x100 {
            *x = x.wrapping_sub(step);
            *y = y.wrapping_sub(step);
        } else if d == 0x100 {
            *y = y.wrapping_sub(step);
        } else if d > 0x80 {
            *x = x.wrapping_add(step);
            *y = y.wrapping_sub(step);
        } else {
            *x = x.wrapping_sub(step);
        }
    }

    /// `+21C8C`, the wilderness left: the view, its angle and the window kept (DS:0610..0614, DS:060C/060E), and
    /// `inf_name` (DS:C2B5) copied through its NUL to `wild_inf` (DS:3895, `+09CA0`), the rest as it was.
    pub(crate) fn wild_left(&mut self) {
        self.wild.sized();
        self.wild.kept = vec![
            self.wild.window[0],
            self.wild.window[1],
            self.moved.x,
            self.moved.y,
            self.player.angle,
        ];
        self.wild.inf.resize(INF, 0);
        let name = self.level.inf.clone();
        let end = name.iter().position(|&b| b == 0).map_or(name.len(), |n| n + 1);
        for (i, &b) in name.iter().take(end.min(INF)).enumerate() {
            self.wild.inf[i] = b;
        }
    }

    /// `+21934` (`+21A15`): unless DS:ACC2, the window moved with moved_position (`+21BE4`) and its chunks read
    /// (`+21B70`). At input_frame's end (`+2840D`) moved_position is the player's place, which move_player works on
    /// and copies back (`on_player`); as a level is loaded (`+04607`) the view's.
    pub(crate) fn wild_chunks(&mut self, on_player: bool) {
        self.wild.sized();
        let p = if on_player { &self.player.position } else { &self.moved };
        let (mut x, mut y) = (p.x, p.y);
        self.window_moved(&mut x, &mut y);
        let p = if on_player { &mut self.player.position } else { &mut self.moved };
        (p.x, p.y) = (x, y);
        self.chunks_read();
    }

    /// `+21BE4`: the view past the window's middle half (its x or y >> 12 0 or 3, and not as it was at the last look,
    /// DS:0600/0602): the view moved 2000h back in, the window a chunk on, and every actor (23 from DS:0AB3) with
    /// the view (DS:A836/A838).
    fn window_moved(&mut self, x: &mut u16, y: &mut u16) {
        let mut shift = [0u16; 2];
        for axis in 0..2 {
            let v = if axis == 0 { *x } else { *y };
            let part = v >> 12;
            let mut now = v;
            if part != self.wild.last[axis] >> 12 {
                if part == 0 {
                    shift[axis] = 0x2000;
                    now = v.wrapping_add(0x2000);
                    self.wild.window[axis] = self.wild.window[axis].wrapping_sub(1);
                } else if part == 3 {
                    shift[axis] = 0xE000;
                    now = v.wrapping_sub(0x2000);
                    self.wild.window[axis] = self.wild.window[axis].wrapping_add(1);
                }
            }
            if axis == 0 {
                *x = now;
            } else {
                *y = now;
            }
            self.wild.last[axis] = now;
        }
        for actor in self.actors.iter_mut().take(23) {
            actor.x = actor.x.wrapping_add(shift[0]);
            actor.y = actor.y.wrapping_add(shift[1]);
        }
    }

    /// `+21B70`: the window's 2 x 2 chunks (the grid's at DS:0608, DS:060A); any not as they were, or
    /// `player_state` & 40h: `player_state` & FFBFh, `player_flags` | 4, `water_flags` 0, each read into its quarter
    /// (`+21939`), and `player_state` & F9FFh.
    fn chunks_read(&mut self) {
        let (x, y) = (usize::from(self.wild.window[0]), usize::from(self.wild.window[1]));
        let cell = |i: usize| self.wild.grid.get(i).copied().unwrap_or(0);
        let at = (y << 6) + x;
        let now = [cell(at), cell(at + 1), cell(at + SIDE), cell(at + SIDE + 1)];
        let changed = now[..] != self.wild.chunks[..];
        self.wild.chunks = now.to_vec();
        if !changed && self.player.state & 0x40 == 0 {
            return;
        }
        self.player.state &= 0xFFBF;
        self.player.flags |= 4;
        self.water_flags = 0;
        for (quarter, &number) in now.iter().enumerate() {
            self.chunk_read(number, quarter);
        }
        self.player.state &= 0xF9FF;
    }

    /// `+21939`: chunk `number` read into the map's `quarter`: `WILDnnn.RMD` (1 to 4 the town's, from the running
    /// files' folder: `+26814`), unpacked (`+235FD`), its floor (the page frame added), MAP1 and MAP2.
    fn chunk_read(&mut self, number: u8, quarter: usize) {
        let name = chunk_name(number);
        let file = if number < 5 { saved(&name) } else { crate::texts::game_file(&name) };
        let bytes = match file {
            Ok(bytes) => bytes,
            Err(e) => {
                unported(&format!("a wilderness chunk: {e}"));
                return;
            }
        };
        let words: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&w| u16::from_le_bytes(w)).collect();
        let chunk = rle_unpack(&words);
        let word = |i: usize| chunk.get(i).copied().unwrap_or(0);
        let base = QUARTERS[quarter];
        for layer in 0..3 {
            let target = match layer {
                0 => &mut self.floor,
                1 => &mut self.map,
                _ => &mut self.map2,
            };
            let target = target.get_or_insert_with(|| vec![0; ROW * ROW]);
            target.resize(ROW * ROW, 0);
            let add = if layer == 0 { PAGE_FRAME } else { 0 };
            for r in 0..SIDE {
                for c in 0..SIDE {
                    target[base + r * ROW + c] = word(layer * CELLS + r * SIDE + c).wrapping_add(add);
                }
            }
        }
    }

    /// `+21808`: whether the chunk the view is in (its quarter by x and y against 2000h) has people (DS:392D's list).
    pub(crate) fn wild_peopled(&self) -> bool {
        let mut q = if self.moved.y >= 0x2000 { 2 } else { 0 };
        if self.moved.x >= 0x2000 {
            q += 1;
        }
        let chunk = self.wild.chunks.get(q).copied().unwrap_or(0);
        let p = program();
        let count = p.bytes(PEOPLED, 1)[0];
        p.bytes(PEOPLED + 1, usize::from(count)).contains(&chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_words_unpack_to_themselves() {
        let words: Vec<u16> = (0..0x3000u32).map(|i| ((i / 7) % 5) as u16 * 0x1111).collect();
        let packed = rle_pack(&words);
        assert_eq!(packed[0], 0x3000);
        assert_eq!(rle_unpack(&packed), words);
    }

    #[test]
    fn runs_and_literals_are_split_as_the_original_splits_them() {
        // a b c c c d: the literal takes the first c, the repeat the other two.
        let packed = rle_pack(&[1, 2, 3, 3, 3, 4]);
        assert_eq!(packed, vec![6, 3, 1, 2, 3, 0xFFFE, 3, 1, 4]);
        assert_eq!(rle_unpack(&packed), vec![1, 2, 3, 3, 3, 4]);
    }

    #[test]
    fn a_last_word_equal_to_the_count_is_written_as_the_word_before() {
        // The word past the end is the count (3): the last word, a run of its own, is taken for a repeat and written
        // with bx, the 1 compared before.
        let packed = rle_pack(&[1, 1, 3]);
        assert_eq!(packed, vec![3, 0xFFFE, 1, 0xFFFF, 1]);
        // Within a literal run it is copied as it is.
        assert_eq!(rle_pack(&[1, 2, 3]), vec![3, 3, 1, 2, 3]);
    }

    #[test]
    fn a_town_wall_keeps_its_kind_and_the_next_cells_upper_bits() {
        assert_eq!(town_cell(0x2F2F, 0x8000), (0x3030, 0xB030));
        assert_eq!(town_cell(0x2D2D, 0), (0x2F2F, 0x3030));
        assert_eq!(town_cell(0x2E2E, 0x0080), (0x2E2E, 0x30B0));
        assert_eq!(town_cell(0x2F2E, 0), (0, 0));
        assert_eq!(town_cell(0x1010, 0), (0, 0));
    }
}
