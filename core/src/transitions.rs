//! The screen's transitions as the original's display showed them (Rrecreate D180, D205): the palette faded
//! (`+05E50`) and the buffer dissolved to the screen (`+16937`), each picture with the refreshes it was shown for.
//! What they draw is the presentation's; their pictures are what a comparison finds among the original's refreshes,
//! and what a played port's window shows before the tick's screen.

use rrc_runtime::present::{Frame, Shown};

/// `+09B56`: the DAC written in three parts of 85 colours, each after a vertical retrace began (`+09B74`). A part
/// outlasts the retrace's two lines on the PC the original runs on, so the next waits for the next retrace: a write
/// is whole on the screen from the third refresh after it began, and shown from there until the next.
const DAC_REFRESHES: u32 = 3;
/// `+16937`: 64000 of the buffer's pixels copied to the screen at places a generator picks, a retrace waited
/// (`+06BDE`, one) where the count left is a multiple of 400h: each wait's refresh shows the pixels copied so far.
const DISSOLVED: u32 = 0xFA00;

/// `+05E50`: the palette faded from the DAC's (`frame.palette`) to `target` in `steps`: each colour's step (its
/// distance × 100h over the steps, IDIV's, towards 0), added `steps - 1` times to the colour × 100h (a sum under 0
/// is 0), its high byte written to the DAC each time, each a picture; then `target` itself, which the caller shows
/// with what it draws next (a refresh catches it only where nothing is drawn within the frame after: the tick's
/// screen). With fewer than 2 steps, `target` at once. What was on the screen stays until the first is whole on it: a
/// fade lasts three refreshes a step, over a black screen too.
pub fn fade(frame: &mut Frame, target: &[u8], steps: i16, shown: &mut Vec<Shown>) {
    if steps > 1 {
        let mut level: Vec<i16> = frame.palette.iter().map(|&c| (u16::from(c) << 8) as i16).collect();
        let step: Vec<i16> =
            level.iter().zip(target).map(|(&l, &t)| ((u16::from(t) << 8) as i16).wrapping_sub(l) / steps).collect();
        shown.push(Shown::held(frame.clone(), DAC_REFRESHES));
        for _ in 1..steps {
            for ((l, s), c) in level.iter_mut().zip(&step).zip(frame.palette.iter_mut()) {
                *l = l.wrapping_add(*s).max(0);
                // The DAC keeps a value's low 6 bits.
                *c = ((*l as u16) >> 8) as u8 & 0x3F;
            }
            shown.push(Shown::held(frame.clone(), DAC_REFRESHES));
        }
    }
    for (c, t) in frame.palette.iter_mut().zip(target) {
        *c = t & 0x3F;
    }
}

/// Whether the buffer is dissolved to the screen: not while `player_flags` & 2 (F4's pixelation off). What a dissolve would
/// have taken is said left out, or a played port would hold its last picture for as long (Rrecreate D315).
pub fn pixelated(player_flags: u16) -> bool {
    let on = player_flags & 2 == 0;
    if !on {
        rrc_runtime::left_out(DISSOLVED >> 10);
    }
    on
}

/// `+16937` over the whole screen (most callers' AX 0, BX 0, CX 140h, DX C8h): for each of 64000 counts, the
/// generator (`+169A5`: DS:4B8E × 5E5h + 29h) picks a place (its value mod 64000: a row of 320, a column), whose
/// buffer pixel is copied to the screen; at a count left that is a multiple of 400h a retrace waited (`+06BDE`), the
/// screen shown so far. A place the generator doesn't reach keeps the screen's pixel: the caller copies the buffer
/// after it (`+09466`). Skipped while `player_flags` & 2 (F4's pixelation off): the caller's choice.
pub fn dissolve(frame: &mut Frame, buffer: &[u8], seed: &mut u16, shown: &mut Vec<Shown>) {
    dissolve_in(frame, buffer, seed, shown, [0, 0, 320, 200]);
}

/// `+16937` over a rectangle (x, y, width, height: AX, BX, CX, DX): the same 64000 counts, each place the generator's
/// value mod the rectangle's pixels (a word: `mul`'s low word), a row of its width and a column in it.
pub fn dissolve_in(frame: &mut Frame, buffer: &[u8], seed: &mut u16, shown: &mut Vec<Shown>, rect: [u16; 4]) {
    let [x, y, width, height] = rect;
    let pixels = width.wrapping_mul(height).max(1);
    let corner = usize::from(y) * 320 + usize::from(x);
    for left in (1..=DISSOLVED).rev() {
        *seed = seed.wrapping_mul(0x5E5).wrapping_add(0x29);
        let place = *seed % pixels;
        let at = corner + usize::from(place / width.max(1)) * 320 + usize::from(place % width.max(1));
        if let (Some(p), Some(&b)) = (frame.pixels.get_mut(at), buffer.get(at)) {
            *p = b;
        }
        if left & 0x3FF == 0 {
            shown.push(Shown::held(frame.clone(), 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_steps_each_colour_by_its_share_then_sets_the_target() {
        let mut frame = Frame::new(1, 1);
        frame.palette[..3].copy_from_slice(&[63, 0, 10]);
        let mut target = vec![0; 768];
        target[..3].copy_from_slice(&[0, 63, 10]);
        let mut shown = Vec::new();
        fade(&mut frame, &target, 8, &mut shown);
        // The screen before it, 7 steps of the way, then the target; each step -7E0h and +7E0h (3F00h / 8, towards 0).
        assert_eq!(shown.len(), 8);
        assert_eq!(&shown[0].frame.palette[..3], &[63, 0, 10]);
        assert_eq!(&shown[1].frame.palette[..3], &[55, 7, 10]);
        assert_eq!(&shown[7].frame.palette[..3], &[7, 55, 10]);
        assert_eq!(shown.iter().map(|s| s.refreshes).sum::<u32>(), 24, "three refreshes a step");
        assert_eq!(&frame.palette[..3], &[0, 63, 10]);
        // One step: the target at once.
        let mut shown = Vec::new();
        fade(&mut frame, &[1; 768], 1, &mut shown);
        assert_eq!((shown.len(), frame.palette[0]), (0, 1));
    }

    #[test]
    fn a_dissolve_turned_off_is_said_left_out() {
        rrc_runtime::left_out_made();
        assert!(pixelated(0) && rrc_runtime::left_out_made() == 0);
        assert!(!pixelated(2));
        assert_eq!(rrc_runtime::left_out_made(), 62, "the refreshes one shows");
    }

    #[test]
    fn a_dissolve_shows_62_pictures_and_moves_its_generator_64000_times() {
        let mut frame = Frame::new(320, 200);
        let buffer = vec![1u8; 64000];
        let (mut seed, mut shown) = (0u16, Vec::new());
        dissolve(&mut frame, &buffer, &mut seed, &mut shown);
        assert_eq!(shown.len(), 62);
        let copied = |f: &Frame| f.pixels.iter().filter(|&&p| p == 1).count();
        // 513 counts to the first wait, 1024 between waits; some places picked twice.
        assert!(copied(&shown[0].frame) <= 513 && copied(&shown[0].frame) > 400);
        assert!(copied(&frame) < 64000 && copied(&frame) > 60000, "the generator misses some places");
        let mut again = 0u16;
        for _ in 0..64000 {
            again = again.wrapping_mul(0x5E5).wrapping_add(0x29);
        }
        assert_eq!(seed, again);
    }
}
