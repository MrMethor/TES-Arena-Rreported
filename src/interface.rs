//! What the pass draws over the 3D view into the off-screen buffer before `+0A7B4` copies it out (M6): the
//! compass (command_keys' `+04D7C`) and the pointer (+04C8B).

use crate::texts::game_file;
use crate::view::{Clip, WIDTH};

/// The compass's pictures (DS:4376, DS:436A), which +22B31 reads whole (+0742C, not decoded): the slider,
/// headerless, 7 rows of 289; the frame, an IMG with its place (x, y, width, height) in its header and its
/// pixels stored after it.
const SLIDER: &str = "slider.img";
const FRAME: &str = "compass.img";
const SLIDER_ROW: usize = 289;
/// Where the slider's strip goes in the buffer (+04D94: DI = 950h), and its size.
const STRIP: (usize, usize) = (144, 7);
const STRIP_SIZE: (usize, usize) = (32, 7);

/// The compass's pictures, read once.
#[derive(Default)]
pub struct Compass {
    slider: Vec<u8>,
    frame: Vec<u8>,
}

impl Compass {
    pub fn load() -> Compass {
        let read = |name: &str| game_file(name).unwrap_or_else(|e| panic!("the compass: {e}"));
        Compass { slider: read(SLIDER), frame: read(FRAME) }
    }

    /// `+04D7C`: with `player_state` & 2000h, unless the level is peaceful, the slider's 32 columns from
    /// (angle + E0h) & 1FFh, halved, then the frame over it (`+05B08`: its colour 0 left out).
    pub fn draw(&self, buffer: &mut [u8], angle: u16, state: u16, peaceful: u8) {
        if state & 0x2000 == 0 || peaceful != 0 {
            return;
        }
        let from = usize::from((angle.wrapping_add(0xE0) & 0x1FF) >> 1);
        for row in 0..STRIP_SIZE.1 {
            let src = from + row * SLIDER_ROW;
            let dst = (STRIP.1 + row) * WIDTH + STRIP.0;
            if let (Some(s), Some(d)) = (self.slider.get(src..src + STRIP_SIZE.0), buffer.get_mut(dst..dst + STRIP_SIZE.0)) {
                d.copy_from_slice(s);
            }
        }
        blit(buffer, &self.frame);
    }
}

/// `+05B08`: an IMG's stored pixels at its header's place, its colour 0 left out.
fn blit(buffer: &mut [u8], img: &[u8]) {
    let word = |at: usize| usize::from(u16::from_le_bytes([img.get(at).copied().unwrap_or(0), img.get(at + 1).copied().unwrap_or(0)]));
    let (x, y, width, height) = (word(0), word(2), word(4), word(6));
    for row in 0..height {
        for column in 0..width {
            let texel = img.get(12 + row * width + column).copied().unwrap_or(0);
            if texel != 0 {
                if let Some(p) = buffer.get_mut((y + row) * WIDTH + x + column) {
                    *p = texel;
                }
            }
        }
    }
}

/// command_keys from +04C8B: the pointer (`pointer`, its pixels in ARROWS.CIF) through `+05A6A` (clipped
/// to `clip` with its bottom at 92h, colour 0 left out), unless its x is negative; then the buffer's row under
/// the view (`view_rect`'s bottom) cleared (+04CC6).
pub fn pointer(buffer: &mut [u8], arrows: &[u8], pointer: &[u16], clip: &Clip) {
    let at = |i: usize| pointer.get(i).copied().unwrap_or(0);
    if at(0) as i16 >= 0 {
        let clip = Clip { bottom: 0x92, ..*clip };
        blit_clipped(buffer, arrows, usize::from(at(4)), (at(0) as i16, at(1) as i16), (at(2) as i16, at(3) as i16), &clip);
    }
    let row = clip.bottom.max(0) as usize * WIDTH;
    if let Some(r) = buffer.get_mut(row..row + WIDTH) {
        r.fill(0);
    }
}

/// `+05A6A`: `size` pixels from `pixels[from..]` at `place`, clipped to `clip` (its bottom and right
/// inclusive), colour 0 left out.
fn blit_clipped(buffer: &mut [u8], pixels: &[u8], from: usize, place: (i16, i16), size: (i16, i16), clip: &Clip) {
    let (mut x, mut y) = place;
    let (mut width, mut height) = size;
    let mut from = from as isize;
    if y < clip.top {
        let skipped = clip.top - y;
        height -= skipped;
        from += isize::from(width) * isize::from(skipped);
        y = clip.top;
    }
    if y + height > clip.bottom {
        height = clip.bottom - y + 1;
    }
    let mut skip = 0i16;
    if x < clip.left {
        let skipped = clip.left - x;
        from += isize::from(skipped);
        width -= skipped;
        skip += skipped;
        x = clip.left;
    }
    if x + width > clip.right {
        let over = x + width - clip.right;
        width -= over - 1;
        skip += over - 1;
    }
    if width <= 0 || height <= 0 {
        return;
    }
    for row in 0..height as usize {
        let at = (y as usize + row) * WIDTH + x as usize;
        for column in 0..width as usize {
            let texel = pixels.get((from + column as isize) as usize).copied().unwrap_or(0);
            if texel != 0 {
                if let Some(p) = buffer.get_mut(at + column) {
                    *p = texel;
                }
            }
        }
        from += isize::from(width) + isize::from(skip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_s_strip_follows_the_angle() {
        let slider: Vec<u8> = (0..SLIDER_ROW * 7).map(|i| (i % SLIDER_ROW) as u8).collect();
        let frame = [&[0u8, 0, 0, 0, 2, 0, 1, 0, 0, 0, 2, 0][..], &[0, 9]].concat();
        let compass = Compass { slider, frame };
        let mut buffer = vec![0xFFu8; WIDTH * 200];
        compass.draw(&mut buffer, 0x120, 0x2000, 0);
        // (120h + E0h) & 1FFh = 0, halved: the strip from column 0.
        assert_eq!(&buffer[7 * WIDTH + 144..][..3], &[0, 1, 2]);
        assert_eq!(buffer[0], 0xFF, "the frame's colour 0 is left out");
        assert_eq!(buffer[1], 9);
        let mut untouched = vec![0xFFu8; WIDTH * 200];
        compass.draw(&mut untouched, 0, 0, 0);
        assert!(untouched.iter().all(|&p| p == 0xFF), "without player_state & 2000h, no compass");
    }

    #[test]
    fn the_pointer_is_clipped_to_the_view() {
        // A 3 x 2 picture after 2 bytes, at (318, 145): two columns and both rows inside (the clip's right and
        // bottom are drawn), and the row under the view cleared after.
        let pixels = [9, 9, 1, 2, 3, 4, 5, 6];
        let clip = Clip { left: 0, top: 0, right: 319, bottom: 146 };
        let mut buffer = vec![0xFFu8; WIDTH * 200];
        blit_clipped(&mut buffer, &pixels, 2, (318, 145), (3, 2), &clip);
        assert_eq!(&buffer[145 * WIDTH + 318..][..2], &[1, 2]);
        assert_eq!(&buffer[146 * WIDTH + 318..][..2], &[4, 5], "the next row skips what the clip left out");
        pointer(&mut buffer, &pixels, &[318, 145, 3, 2, 2], &clip);
        assert!(buffer[146 * WIDTH..147 * WIDTH].iter().all(|&p| p == 0));
        assert_eq!(buffer[145 * WIDTH + 318], 1);
    }
}
