//! Arena's FLC player (`+0618F`, its chunks `+06257`), the presentation's: the format's chunks decoded as the game's
//! code decodes them (`rrc_runtime::flc` has the format's own), into its buffer and its palette (DS:929E). Its slips
//! only change pictures, the game going on the same (Rrecreate D163), and are reproduced as they are:
//! - a repeated word (DELTA_FLC) is filled by `+077CE`: a byte to an odd start, then doublewords, then the bytes left,
//!   the odd start's and the leftovers' all the word's low byte;
//! - a line's last byte (DELTA_FLC, `+063DA`) goes before the line's start: the line above's last pixel;
//! - a line's word of no packets (DELTA_FLC, `+063DF`) is passed over, not counted as a line;
//! - BLACK clears the screen (DS:A8FE), not the buffer.

use rrc_runtime::flc::{self, Flc};

/// An FLC being played: its frames, the buffer it decodes into, its palette and where its frames go on the screen.
#[derive(Clone)]
pub struct Player {
    pub flc: Flc,
    pub pixels: Vec<u8>,
    pub palette: Vec<u8>,
    pub place: (i16, i16),
}

impl Player {
    pub fn open(name: &str) -> Option<Player> {
        let file = rrc_runtime::original::file(name).ok()?;
        let flc = Flc::parse(file.clone()).ok()?;
        let size = flc.width * flc.height;
        let place = place(&file, flc.width, flc.height);
        Some(Player { flc, pixels: vec![0; size], palette: vec![0; 768], place })
    }

    /// Frame `n` decoded into the buffer and the palette. Whether it had chunks: a frame of none (`+061E9`) is
    /// neither decoded nor copied out.
    pub fn decode(&mut self, n: usize) -> bool {
        let Ok(chunks) = self.flc.chunks(n) else {
            crate::unported("an FLC's frame past its end (ACD.EXE+0618F)");
            return false;
        };
        let any = !chunks.is_empty();
        for (kind, body) in chunks {
            match kind {
                flc::COLOR_256 | flc::COLOR_64 => flc::colours(body, &mut self.palette, kind == flc::COLOR_256),
                flc::BRUN => self.flc.byte_run(body, &mut self.pixels),
                flc::SS2 => word_delta(body, &mut self.pixels, self.flc.width),
                flc::LC => self.flc.line_delta(body, &mut self.pixels),
                flc::COPY => {
                    let n = self.pixels.len().min(body.len());
                    self.pixels[..n].copy_from_slice(&body[..n]);
                }
                flc::BLACK | flc::PSTAMP => {}
                _ => crate::unported("an FLC chunk Arena's player doesn't know (ACD.EXE+062ED)"),
            }
        }
        any
    }
}

/// `+0603C`: where an FLC's frames go, (0, 0) but for a prefix chunk (F100h) first, whose first word after its
/// header's ten bytes is 3: its next two words a centre, the frame's half size taken from it (a CEL's, as the ten
/// questions' animations: WARRIOR.CEL's at (110, 1)).
fn place(file: &[u8], width: usize, height: usize) -> (i16, i16) {
    let word = |at: usize| file.get(at..at + 2).map_or(0, |w| u16::from_le_bytes([w[0], w[1]]));
    if word(132) != 0xF100 || word(138) != 3 {
        return (0, 0);
    }
    let x = word(142).wrapping_sub(width as u16 >> 1);
    let y = word(144).wrapping_sub(height as u16 >> 1);
    (x as i16, y as i16)
}

/// `+063B4`: DELTA_FLC as Arena decodes it (the module's slips).
fn word_delta(body: &[u8], pixels: &mut [u8], width: usize) {
    let byte = |at: usize| body.get(at).copied().unwrap_or(0);
    let word = |at: usize| usize::from(u16::from_le_bytes([byte(at), byte(at + 1)]));
    let lines = word(0);
    let mut at = 2;
    let mut line = 0usize;
    for _ in 0..lines {
        let packets = loop {
            let w = word(at);
            at += 2;
            if w & 0x8000 != 0 {
                if w & 0x4000 != 0 {
                    line = line.wrapping_add((0x10000 - w) * width);
                } else if let Some(p) = line.checked_sub(1).and_then(|i| pixels.get_mut(i)) {
                    *p = w as u8;
                }
                continue;
            }
            if w != 0 {
                break w;
            }
        };
        let mut x = usize::from(byte(at));
        at += 1;
        for k in 0..packets {
            let count = byte(at) as i8;
            at += 1;
            let start = line + x;
            if count < 0 {
                let n = usize::from(count.unsigned_abs()) * 2;
                fill(pixels, start, n, byte(at), byte(at + 1));
                at += 2;
                x += n;
            } else {
                let n = usize::from(count as u8) * 2;
                for i in 0..n {
                    if let Some(p) = pixels.get_mut(start + i) {
                        *p = byte(at + i);
                    }
                }
                at += n;
                x += n;
            }
            if k + 1 != packets {
                x += usize::from(byte(at));
                at += 1;
            }
        }
        line += width;
    }
}

/// `+077CE`: `n` bytes from `at` of the word `lo`, `hi` repeated: an odd start's byte `lo`, then doublewords of the
/// word twice, then the bytes left `lo`.
fn fill(pixels: &mut [u8], mut at: usize, mut n: usize, lo: u8, hi: u8) {
    let mut put = |at: usize, v: u8| {
        if let Some(p) = pixels.get_mut(at) {
            *p = v;
        }
    };
    if n == 0 {
        return;
    }
    if at & 1 != 0 {
        put(at, lo);
        at += 1;
        n -= 1;
    }
    for _ in 0..n >> 2 {
        for v in [lo, hi, lo, hi] {
            put(at, v);
            at += 1;
        }
    }
    for _ in 0..n & 3 {
        put(at, lo);
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_word_s_leftovers_are_its_low_byte() {
        let mut pixels = vec![0u8; 8];
        fill(&mut pixels, 0, 6, 5, 9);
        assert_eq!(pixels[..6], [5, 9, 5, 9, 5, 5]);
        let mut pixels = vec![0u8; 8];
        fill(&mut pixels, 1, 4, 5, 9);
        assert_eq!(pixels[..6], [0, 5, 5, 5, 5, 0], "an odd start, then the three left as bytes");
    }
}
