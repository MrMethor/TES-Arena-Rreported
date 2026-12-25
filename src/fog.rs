//! The fog layer (`+05104`, `fog_layer`): in the command keys, with the fog's second flag (DS:0F81 & 2, the fog by
//! night: `+00FF4`) and `world_flags` without 8000h, a moving fog over the view, after it is drawn and before the
//! weapon. `+2CB48` (`fog_grid`) projects FOG.TXT's 128 × 128 words, a plane above and below the eye, into a grid of
//! 40 × 25 lights; `+2B394` (`fog_lights`) lights the view's pixels by it, each 8 × 8 block between its corners'
//! lights, through the light block (DS:CCC2). What the pass keeps is the simulation's (the drift, DS:194D and
//! DS:194F, 4 more each a pass, and DS:837A, whether the file is to be read); the rest is the presentation's.

use rrc_runtime::original::program;

const DS: u32 = 0x3BA00;
/// DS:837C: the plane's four corners (x, height, y), turned each pass (`+093BC`) into the words after each.
const CORNERS: u32 = DS + 0x837C;
/// DS:8378: the height's scale into the depth's divisor (FC00h, -1024).
const HEIGHT_SCALE: u32 = DS + 0x8378;
/// DS:834A: one 39th, as a 0.32 fraction (06906904h), the height's step across a row.
const THIRTY_NINTH: u32 = DS + 0x834A;
/// DS:83AE: the texture's file name (`fog.txt`).
const TEXTURE_NAME: u32 = DS + 0x83AE;
/// The EMS context `+2CB48` reads the file into (DS:837A while it holds it).
pub const CONTEXT: u16 = 0x11;
/// The grid: 40 lights a row (8 pixels each), 25 rows (8 pixel rows each).
pub const COLUMNS: usize = 40;
pub const ROWS: usize = 25;
/// The row `+2B394` clears before it lights the view (3A09:032A, 80 bytes).
const CLEARED_ROW: usize = 9;
/// What a cell where the plane has no depth (its divisor 0) holds: AH 0Ch over the AL of DS:833E (`+2CD86`).
const NO_DEPTH: u16 = 0x0C00;

/// What `+05104` read for its pass: the player's angle (`player_angle`), `moved_position`'s x and y, the drift; and
/// what the light tables' segment holds 64 KB on, its table FFh (hook `fog_far_table`), none where no run gave it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    pub angle: u16,
    pub moved: (u16, u16),
    pub drift: [u16; 2],
    #[serde(default)]
    pub far: Option<Vec<u8>>,
    /// The texture's first bytes as EMS holds them (`Town::fog_head`; empty, the file's).
    #[serde(default)]
    pub head: Vec<u8>,
}

/// FOG.TXT's first bytes that `mark_seen` can reach past the seen record (E000:4000 to 4203h, `fog_texture_head`).
pub const HEAD: usize = 0x208;

/// FOG.TXT's first `HEAD` bytes, as `+2CB48` reads the file into EMS.
pub fn head() -> Vec<u8> {
    let mut bytes: Vec<u8> = texture().iter().take(HEAD / 2).flat_map(|w| w.to_le_bytes()).collect();
    bytes.resize(HEAD, 0);
    bytes
}

/// FOG.TXT's words (DS:83AE's name), 128 × 128, x major.
pub fn texture() -> Vec<u16> {
    let name = crate::texts::name(program().bytes(TEXTURE_NAME, 13));
    let bytes = crate::texts::game_file(&name).unwrap_or_else(|e| panic!("the fog's texture: {e}"));
    bytes.chunks_exact(2).map(|w| u16::from_le_bytes([w[0], w[1]])).collect()
}

/// DS:833E: -(3000 + 60) << 18, the depth's dividend (`+2CBC2`).
fn dividend() -> i32 {
    -((0xBB8 + 0x3C) << 18)
}

/// DS:834E (`+2CBD7`): -(((-((300h + 3Ch) << 18)) << 31) / DS:833E), what a negative depth is scaled by.
fn below() -> i32 {
    let a = -(i64::from(0x300 + 0x3C) << 18);
    (-((a << 31) / i64::from(dividend()))) as i32
}

/// `+2CB48`: the grid of lights (8.8: the light table, then the fraction) the view's `height` (DS:C3A2, the view's
/// bottom, in DS:A91A meanwhile) spreads over. The corners turned by 1FFh - the angle (`+093BC`, their height kept);
/// each row's ends between the top corners and the bottom ones by the row over `height` / 8; across a row 40 cells,
/// each a 39th of the way on: the depth the dividend over the height × -1024 (none where that is 0), scaled by DS:834E
/// where negative, the place under it the row's x and y by the depth (>> 24) plus `moved_position` and the drift, over
/// 64, its texture's word at x & 7Fh, y & 7Fh. The arithmetic is the original's: 16-bit ends, 32-bit steps, the
/// height's 64-bit.
pub fn grid(texture: &[u16], layer: &Layer, height: u16) -> Vec<u16> {
    let p = program();
    let sines = crate::movement::sines();
    let scale = i32::from(p.i16s(HEIGHT_SCALE, 1)[0]);
    let thirty_ninth = i64::from(i32::from_le_bytes(p.bytes(THIRTY_NINTH, 4).try_into().unwrap_or([0; 4])));
    let angle = 0x1FFu16.wrapping_sub(layer.angle);
    let turned: Vec<[i16; 3]> = (0..4)
        .map(|r| {
            let c = p.i16s(CORNERS + 12 * r, 3);
            let (lateral, depth) = crate::view::rotate(sines, angle, c[0], c[2]);
            [lateral, c[1], depth]
        })
        .collect();
    let rows = i32::from(height >> 3);
    let (dividend, below) = (dividend(), below());
    let at_x = i32::from(layer.moved.0.wrapping_add(layer.drift[0]) as i16);
    let at_y = i32::from(layer.moved.1.wrapping_add(layer.drift[1]) as i16);
    let mut grid = Vec::with_capacity(COLUMNS * ROWS);
    for row in 0..ROWS as i32 {
        // +2CC05: a row's ends, each component as `imul si; idiv bp` leaves it.
        let between = |a: i16, b: i16| {
            let d = i32::from(b.wrapping_sub(a)) * row;
            a.wrapping_add(if rows == 0 { 0 } else { (d / rows) as i16 })
        };
        let left: [i16; 3] = std::array::from_fn(|k| between(turned[0][k], turned[2][k]));
        let right: [i16; 3] = std::array::from_fn(|k| between(turned[1][k], turned[3][k]));
        // +2CC87: the steps across (the code's immediates), each a 39th of the ends' difference (16.16).
        let step = |k: usize| (i32::from(right[k].wrapping_sub(left[k])) << 16) / 39;
        let (step_x, step_y) = (step(0), step(2));
        let mut x = i32::from(left[0]) << 16;
        let mut y = i32::from(left[2]) << 16;
        // +2CCCC: the height × -1024, its step a 39th of the ends' difference in 32.32.
        let low = i32::from(left[1]) * scale;
        let high = i32::from(right[1]) * scale;
        let height_step = i64::from(high.wrapping_sub(low)) * thirty_ninth;
        let mut height_at = (i64::from(low) << 32) as u64;
        for _ in 0..COLUMNS {
            let divisor = (height_at >> 32) as i32;
            let word = if divisor == 0 {
                NO_DEPTH
            } else {
                let mut depth = dividend / divisor;
                if depth < 0 {
                    // +2CDCE: a depth below the eye scaled by DS:834E (its 64-bit product >> 31).
                    depth = ((i64::from(depth) * i64::from(below)) >> 31) as i32;
                }
                let along = |v: i32, at: i32| ((((i64::from(depth) * i64::from(v)) >> 24) as i32).wrapping_add(at)) >> 6;
                let (tx, ty) = (along(x, at_x), along(y, at_y));
                let index = ((tx & 0x7F) << 7 | (ty & 0x7F)) as usize;
                match layer.head.get(2 * index..2 * index + 2) {
                    Some(w) => u16::from_le_bytes([w[0], w[1]]),
                    None => texture.get(index).copied().unwrap_or(0),
                }
            };
            grid.push(word);
            height_at = height_at.wrapping_add(height_step as u64);
            x = x.wrapping_add(step_x);
            y = y.wrapping_add(step_y);
        }
    }
    grid
}

/// `+2B394`: the view's pixels (`buffer`, 320 a row from its top) lit by the grid (its tenth row cleared first), its
/// rows over (`height` + 7) / 8 blocks of 8 pixel rows (the last of 2, whatever the height): within a block each
/// column's light goes down by an eighth of the difference to the row below (`sar 3`), and across a pixel row by an
/// eighth of the difference to the next column (the last column's to the next row's first); each pixel's table the
/// high byte of the light and the fraction carried from the pixel before (0 at a row's start), its colour that table's
/// entry for the pixel's in `lights` (DS:CCC2's block). A light a little below zero (the last column's step to the
/// next row's first) takes table FFh, 64 KB into the segment, past the block: `far`, what the run held there. A
/// drawing slip of the original: it changes nothing the game does.
pub fn light(buffer: &mut [u8], grid: &mut [u16], lights: &[u8], far: Option<&[u8]>, height: u16) {
    if let Some(row) = grid.get_mut(CLEARED_ROW * COLUMNS..(CLEARED_ROW + 1) * COLUMNS) {
        row.fill(0);
    }
    let blocks = (height.wrapping_add(7) >> 3) as usize;
    crate::work::count(crate::work::Kind::FogBlock, blocks * COLUMNS);
    let mut at = 0usize;
    let mut beyond = false;
    for block in 0..blocks {
        let (row, next) = (block * COLUMNS, (block + 1) * COLUMNS);
        let word = |grid: &[u16], i: usize| grid.get(i).copied().unwrap_or(0);
        let down: Vec<u16> =
            (0..COLUMNS).map(|c| ((word(grid, next + c).wrapping_sub(word(grid, row + c)) as i16) >> 3) as u16).collect();
        let lines = if block + 1 == blocks { 2 } else { 8 };
        for _ in 0..lines {
            let mut carried: u16 = 0;
            for (c, &down) in down.iter().enumerate() {
                let mut light = word(grid, row + c);
                let across = (word(grid, row + c + 1).wrapping_sub(light) as i16) >> 3;
                if let Some(w) = grid.get_mut(row + c) {
                    *w = light.wrapping_add(down);
                }
                for _ in 0..8 {
                    carried = carried.wrapping_add(light);
                    if let Some(pixel) = buffer.get_mut(at) {
                        let index = usize::from(carried & 0xFF00) | usize::from(*pixel);
                        let far = far.filter(|_| index >> 8 == 0xFF).and_then(|f| f.get(index & 0xFF));
                        match lights.get(index).or(far) {
                            Some(&c) => *pixel = c,
                            None => beyond = true,
                        }
                    }
                    carried &= 0xFF;
                    light = light.wrapping_add(across as u16);
                    at += 1;
                }
            }
        }
    }
    if beyond {
        crate::unported("the fog layer's light past the light block (+2B394: a table past DS:CCC2's 16, not FFh's given)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_are_the_original_s() {
        assert_eq!(dividend() as u32, 0xD030_0000);
        assert_eq!(below() as u32, 0xDD5D_5D5E);
    }

    #[test]
    fn a_block_s_lights_go_down_and_across_by_eighths_with_the_fraction_carried() {
        // One block of 2 lines (the last), a grid whose first row is 0100h then 0200h, the second all 0100h: table 1
        // or 2 by the pixel's light; a light block of three tables, each the table's number + 1 for any colour.
        let mut grid = vec![0u16; COLUMNS * ROWS];
        grid[0] = 0x0100;
        grid[1] = 0x0200;
        for c in 0..COLUMNS {
            grid[COLUMNS + c] = 0x0100;
        }
        let lights: Vec<u8> = (0..3u8).flat_map(|t| std::iter::repeat_n(t + 1, 256)).collect();
        let mut buffer = vec![0u8; 320 * 2];
        light(&mut buffer, &mut grid, &lights, None, 2);
        // The first cell: 100h stepping by (200h - 100h) >> 3 = 20h, each pixel's light added to the low byte the
        // pixel before left: 100h, 120h, 160h, 1C0h, 240h (table 2), 1E0h, 2A0h, 280h.
        assert_eq!(&buffer[..8], &[2, 2, 2, 2, 3, 2, 3, 3]);
        // The second cell: 200h, the 80h carried: 280h, table 2.
        assert_eq!(buffer[8], 3);
        // Down a line, the first cell's light by (100h - 100h) >> 3 = 0, the second's by -20h, at each of the 2.
        assert_eq!(grid[0], 0x0100);
        assert_eq!(grid[1], 0x01C0);
    }

    #[test]
    fn a_light_below_zero_takes_the_table_64_kb_on() {
        // The first cell's light FFF8h (a little below zero): each pixel's table FFh, the given far table's entry
        // for the pixel's colour; none given, the pixel is left as it was.
        let mut grid = vec![0u16; COLUMNS * ROWS];
        grid[0] = 0xFFF8;
        grid[1] = 0xFFF8;
        grid[COLUMNS] = 0xFFF8;
        let lights = vec![1u8; 16 * 256];
        let far: Vec<u8> = (0..=255u8).map(|c| c ^ 0x55).collect();
        let mut buffer = vec![7u8; 320 * 2];
        light(&mut buffer, &mut grid.clone(), &lights, Some(&far), 2);
        assert_eq!(buffer[0], 7 ^ 0x55);
        let mut buffer = vec![7u8; 320 * 2];
        light(&mut buffer, &mut grid, &lights, None, 2);
        assert_eq!(buffer[0], 7);
    }
}
