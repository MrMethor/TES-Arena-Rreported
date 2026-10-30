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

/// A wall's face as `+0AB37` gets it: its corners (the top edge from 0 to 1, the bottom edge's rows from 3
/// to 2), the texture's offset (+10h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Face {
    pub corners: [(i16, i16); 4],
    pub texture: u16,
}

/// What `+0AFD6` sets up and `+0AE59` steps through, a column at a time: the step (DS:BAEC) and how many
/// (BAEE, BAF0), the edges (DS:CD08..CD12), x-major (`world_flags` & 2), the last x (BB00), the light's
/// level and its step (8.8: A85E, A860), the texture columns' span and first (BAFC, BAFE), the light tables'
/// offset (BAF4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stepper {
    pub step: u16,
    pub steps: u16,
    pub x0: i16,
    pub dx: i16,
    pub top0: i16,
    pub dtop: i16,
    pub bottom0: i16,
    pub dbottom: i16,
    pub x_major: bool,
    pub last_x: i16,
    pub light: u16,
    pub light_step: u16,
    pub span: u16,
    pub first: u16,
    pub tables: u16,
}

/// What a step gives: a column to draw (x, its rows, the texture column's offset, the light table), or one
/// to draw dark (`+0B7DC`, at the next-to-last level).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Column { x: i16, top: i16, bottom: i16, texture_column: u16, light: u16 },
    Dark { x: i16, top: i16 },
}

impl Stepper {
    /// `+0AFD6`: a face's edges, its steps the longer of its top edge's width and rise; the light's step
    /// `span` (DX) over them. None: no steps.
    pub fn new(face: &Face, span: i16) -> Option<(Stepper, i16)> {
        let [(x0, top0), (x1, top1), (_, bottom1), (_, bottom0)] = face.corners;
        let (dx, dtop) = (x1.wrapping_sub(x0), top1.wrapping_sub(top0));
        let (ax, ay) = (dx.unsigned_abs(), dtop.unsigned_abs());
        let x_major = ax >= ay;
        let steps = ax.max(ay);
        let mut s = Stepper {
            steps,
            x0,
            dx,
            top0,
            dtop,
            bottom0,
            dbottom: bottom1.wrapping_sub(bottom0),
            x_major,
            last_x: 0x8AD0u16 as i16,
            ..Stepper::default()
        };
        if steps == 0 {
            return None;
        }
        s.light_step = ((i32::from(span) << 8) / i32::from(steps as i16)) as u16;
        Some((s, span))
    }

    /// `+0AE59`: the next column of the face, or none when it is done. Columns at an x already drawn, or out
    /// of `clip`'s columns, are passed over (the light moves on past the latter only); from level 14 on, too.
    pub fn next(&mut self, clip: &Clip, unlit: bool, transparent: bool) -> Option<Step> {
        loop {
            let i = self.step;
            if i > self.steps {
                return None;
            }
            self.step = i.wrapping_add(1);
            let mut column = ((u32::from(i) << 6) / u32::from(self.steps)) as u16;
            column = column.wrapping_mul(self.span >> 6) & 0xFC0;
            column = column.wrapping_add(self.first);
            if column >= 0x1000 {
                column = 0xFC0;
            }
            let t = ((u32::from(i) << 12) / u32::from(self.steps)) as i32;
            let along = |delta: i16| ((t * i32::from(delta)) >> 12) as i16;
            let signed = |delta: i16| if delta < 0 { (i as i16).wrapping_neg() } else { i as i16 };
            let x = self.x0.wrapping_add(if self.x_major { signed(self.dx) } else { along(self.dx) });
            if x == self.last_x {
                continue;
            }
            self.last_x = x;
            if x < clip.left || x > clip.right {
                self.light = self.light.wrapping_add(self.light_step);
                continue;
            }
            let top = self.top0.wrapping_add(if self.x_major { along(self.dtop) } else { signed(self.dtop) });
            let bottom = along(self.dbottom).wrapping_add(self.bottom0);
            if unlit {
                return Some(Step::Column { x, top, bottom, texture_column: column, light: 0 });
            }
            self.light = self.light.wrapping_add(self.light_step);
            let level = self.light >> 8;
            if level >= 14 {
                continue;
            }
            if level >= 13 && !transparent {
                return Some(Step::Dark { x, top });
            }
            return Some(Step::Column { x, top, bottom, texture_column: column, light: (level << 8).wrapping_add(self.tables) });
        }
    }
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
    fn a_face_s_columns_follow_its_edges() {
        // A face 4 columns wide from x 10, its top falling from 0 to 4, its bottom 20; the light 2 levels on.
        let face = Face { corners: [(10, 0), (14, 4), (14, 20), (10, 20)], texture: 0 };
        let (mut s, _) = Stepper::new(&face, 2).unwrap();
        (s.span, s.first, s.tables, s.light) = (0x1000, 0, 0xF000, 0);
        let clip = Clip { left: 0, top: 0, right: 319, bottom: 145 };
        let first = s.next(&clip, false, false).unwrap();
        assert_eq!(first, Step::Column { x: 10, top: 0, bottom: 20, texture_column: 0, light: 0xF000 });
        let columns: Vec<Step> = std::iter::from_fn(|| s.next(&clip, false, false)).collect();
        assert_eq!(columns.len(), 4, "x 11 to 14");
        // The last step's column: 64 × 64 = 1000h, which `and 0FC0h` wraps to column 0 (as the original).
        assert_eq!(columns[3], Step::Column { x: 14, top: 4, bottom: 20, texture_column: 0, light: 0xF200 });
    }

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
