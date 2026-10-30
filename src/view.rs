//! The 3D view (M6, Rrecreate D107): the original's renderer, ported function by function as `rrc compare`
//! names them (`notes/view.md`). It draws into an off-screen buffer of the whole screen, as the original does
//! (its segment at DS:A900), which `+0A7B4` copies the view's rectangle of to the screen.
//!
//! What it draws from that the simulation doesn't keep (the textures and the light tables in the EMS page
//! frame, DS:9030's segment) is the presentation's, loaded from the game's files.

/// The screen's width: a row of the buffer, and the step between a column's pixels.
pub const WIDTH: usize = 320;

/// The view's rectangle (`clip_rect`, DS:A914): left, top, right, bottom, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

/// A texture's segment as the column drawer reads it (DS:9030's): the texels, a column's after another, and
/// the light tables, 256 bytes each, at their offsets in it.
pub struct Segment<'a> {
    pub bytes: &'a [u8],
}

impl Segment<'_> {
    fn at(&self, offset: u16) -> u8 {
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

/// What the column drawer keeps between columns: the light table it swaps with the column's each row
/// (DS:BAE8), so a column's last swap carries into the next column (a dither of two light levels).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dither {
    pub other: u16,
}

/// A column to draw (`+0B835`'s registers): x; the rows `top` to `bottom` (the face's, before the clip);
/// the texel it starts at (SI, the column's offset in the texture past `column`, CS:AAA0); the light table
/// (DX, an offset in the segment); the texture's height in texels (CS:AA9E).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub x: i16,
    pub top: i16,
    pub bottom: i16,
    pub start: u16,
    pub column: u16,
    pub light: u16,
    pub height: u16,
}

/// How a column is drawn: colour 0 left out (DS:BA7F), unlit (`world_flags` & 8000h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drawing {
    pub transparent: bool,
    pub unlit: bool,
}

/// `+0B835`: a wall's column into `buffer`, its texels stretched over its rows (16.16 fixed point: the
/// texture's height over the column's), clipped to `clip`'s rows, each through a light table, the column's
/// and `dither.other` swapped row by row, the first by the parity of x xor the first row. Done (CF) when the
/// column has no rows; clipped away, not done.
pub fn column(buffer: &mut [u8], texture: &Segment, c: &Column, clip: &Clip, how: Drawing, dither: &mut Dither) -> bool {
    let rows = c.bottom.wrapping_sub(c.top) as u16;
    if rows == 0 {
        return true;
    }
    let step = ((u32::from(c.height) << 16) / u32::from(rows)) as u32;
    let mut v = u32::from(c.start) << 16;
    let mut top = c.top;
    if top < clip.top {
        let skipped = clip.top.wrapping_sub(top) as u16;
        v = v.wrapping_add(step.wrapping_mul(u32::from(skipped)));
        top = clip.top;
    }
    let bottom = if c.bottom > clip.bottom { clip.bottom } else { c.bottom };
    let count = bottom.wrapping_sub(top);
    if count <= 0 {
        return false;
    }
    let mut light = c.light;
    if (c.x ^ top) & 1 != 0 {
        std::mem::swap(&mut light, &mut dither.other);
    }
    let mut at = (c.x as u16).wrapping_add((top as u16).wrapping_mul(WIDTH as u16));
    v = v.wrapping_add(u32::from(c.column) << 16);
    for _ in 0..count {
        let texel = texture.at((v >> 16) as u16);
        if !(how.transparent && texel == 0) {
            let colour = if how.unlit { texel } else { texture.at(light.wrapping_add(u16::from(texel))) };
            if let Some(p) = buffer.get_mut(usize::from(at)) {
                *p = colour;
            }
        }
        if !how.unlit {
            std::mem::swap(&mut light, &mut dither.other);
        }
        v = v.wrapping_add(step);
        at = at.wrapping_add(WIDTH as u16);
    }
    false
}

/// `+0A7B4` (its plain copy, DS:CB68 zero): the view's rectangle copied from the buffer to the screen.
pub fn copy(buffer: &[u8], screen: &mut [u8], clip: &Clip) {
    for y in clip.top.max(0) as usize..=clip.bottom.max(0) as usize {
        let (from, to) = (y * WIDTH + clip.left.max(0) as usize, y * WIDTH + clip.right.max(0) as usize + 1);
        if let (Some(src), Some(_)) = (buffer.get(from..to), screen.get(from..to)) {
            screen[from..to].copy_from_slice(src);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_stretches_its_texels_through_two_light_tables() {
        // A texture of 4 texels from 0 (1, 2, 3, 4), light tables at 0x100 (adds 0x10) and 0x200 (adds 0x20).
        let mut bytes = vec![0u8; 0x300];
        bytes[..4].copy_from_slice(&[1, 2, 3, 4]);
        for i in 0..256 {
            bytes[0x100 + i] = (i as u8).wrapping_add(0x10);
            bytes[0x200 + i] = (i as u8).wrapping_add(0x20);
        }
        let mut buffer = vec![0u8; WIDTH * 8];
        let clip = Clip { left: 0, top: 0, right: 319, bottom: 7 };
        let c = Column { x: 2, top: 0, bottom: 8, start: 0, column: 0, light: 0x100, height: 4 };
        let mut dither = Dither { other: 0x200 };
        assert!(!column(&mut buffer, &Segment { bytes: &bytes }, &c, &clip, Drawing::default(), &mut dither));
        let drawn: Vec<u8> = (0..7).map(|y| buffer[y * WIDTH + 2]).collect();
        assert_eq!(drawn, [0x11, 0x21, 0x12, 0x22, 0x13, 0x23, 0x14], "two rows a texel, the tables taking turns");
        assert_eq!(buffer[7 * WIDTH + 2], 0, "the clip's bottom row isn't drawn");
        assert_eq!(dither.other, 0x100, "seven swaps: the column's first table is the other one now");
    }
}
