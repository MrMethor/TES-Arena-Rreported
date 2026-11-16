//! The new game's story (`+01323`, after Start New Game): `scroll.flc` played once (`+0654A` with DS:A902's 200h
//! clear: no rounds, a key or a button ending it), then, unless Esc is down, `intro01.img` to `intro09.img` (DS:4DD1,
//! its digit DS:4DD7 counted on), each put up (`+01393`: read, drawn with its palette, dissolved to the screen,
//! `+16937`) and kept 350 retraces (`+013BF`), which a button or a key in the queue cuts short; Esc stops it.
//!
//! The simulation follows the original's reads one by one (Rrecreate D93: the n-th read at an instruction is the
//! original's n-th there), so a key the person pressed during a picture's wait ends it where it ended; what each step
//! showed is the presentation's to draw (`Step`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::Arena;

/// The story's FLC (DS:4DE7) and its pictures' name (DS:4DD1, the digit at +6), how many and how long each is kept.
const FLC: &str = "SCROLL.FLC";
const PICTURE: u32 = 0x3BA00 + 0x4DD1;
const PICTURES: u8 = 9;
const KEPT: usize = 350;
/// `key_queue`'s count of keys in it; `key_down`'s Esc.
const QUEUE_COUNT: usize = 0x6A;
const ESC: usize = 1;

/// What a step of the story showed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// An FLC frame decoded and shown, the palette set before it (the first).
    Flc { frame: u16, palette: bool },
    /// A picture put up, its palette with it.
    Picture(String),
}

/// The story as the pass showed it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Story {
    pub flc: String,
    pub shown: Vec<Step>,
}

impl Arena {
    /// `+01336` on: the buttons waited out, `scroll.flc`, the pictures; the steps it showed.
    pub(crate) fn story(&mut self, tick: &Tick) -> Story {
        let mut story = Story { flc: FLC.to_owned(), shown: Vec::new() };
        self.release_wait(tick);
        if self.flc_once(tick, &mut story) {
            return story;
        }
        if esc(tick, "ACD.EXE+0135B") {
            return story;
        }
        for n in 0..PICTURES {
            story.shown.push(Step::Picture(picture_name(n)));
            self.picture_wait(tick);
            if esc(tick, "ACD.EXE+0137F") {
                break;
            }
        }
        story
    }

    /// `+013ED`: the key queue emptied (`+07112`), then the mouse read until no button is down.
    fn release_wait(&mut self, tick: &Tick) {
        crate::editor::empty_key_queue(tick);
        for _ in 0..0x10000 {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons == 0 {
                return;
            }
        }
        crate::unported("a button held down through a story's wait (ACD.EXE+013F0)");
    }

    /// `+0654A`, DS:A902's 200h clear: each frame decoded, then a key in the queue (`+065CD`) or a button down
    /// (`update_mouse`, `+065E0`) ends it unshown; else shown, the first with the palette set. Whether it was ended so.
    fn flc_once(&mut self, tick: &Tick, story: &mut Story) -> bool {
        let frames = rrc_runtime::original::file(FLC)
            .ok()
            .and_then(|b| b.get(6..8).map(|w| u16::from_le_bytes([w[0], w[1]])))
            .unwrap_or(0);
        for frame in 0..frames {
            let queue = tick.inputs.at_site("ACD.EXE+065CD").bytes("key_queue").to_vec();
            self.mouse.update(&mut self.movement.buttons, tick);
            if queue.get(QUEUE_COUNT..QUEUE_COUNT + 2).is_some_and(|w| w != [0, 0]) || self.movement.buttons != 0 {
                crate::unported("a story's FLC ended by a key or a button (ACD.EXE+06697: the keys waited out)");
                return true;
            }
            story.shown.push(Step::Flc { frame, palette: frame == 0 });
        }
        false
    }

    /// `+013BF` with 350: each retrace a button down or a key in the queue (`+013CA`) ends it, and then the buttons
    /// are waited out unless Esc is down (`+013E2`); kept to its end, they are waited out (`+013DB`).
    fn picture_wait(&mut self, tick: &Tick) {
        for _ in 0..KEPT {
            self.mouse.update(&mut self.movement.buttons, tick);
            let queue = tick.inputs.at_site("ACD.EXE+013CA").bytes("key_queue").to_vec();
            if self.movement.buttons != 0 || queue.get(QUEUE_COUNT..QUEUE_COUNT + 2).is_some_and(|w| w != [0, 0]) {
                if !esc(tick, "ACD.EXE+013E2") {
                    self.release_wait(tick);
                }
                return;
            }
        }
        self.release_wait(tick);
    }
}

/// Esc down where the instruction `site` reads `key_down`.
fn esc(tick: &Tick, site: &str) -> bool {
    tick.inputs.at_site(site).bytes("key_down").get(ESC).is_some_and(|&k| k != 0)
}

/// Where a story played live is (Rrecreate D176): its FLC's next frame, or its picture shown at the timer's count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Live {
    /// `+013ED`: the buttons waited out, then the FLC.
    Release { frames: u16, delay: u16 },
    Flc { next: u16, frames: u16, delay: u16, at: u16 },
    Picture { n: u8, at: Option<u16> },
}

/// A picture's 350 retraces in the timer's ticks (18.2 a second): live play's time for it.
const KEPT_TICKS: u16 = 91;

impl Arena {
    /// Played live: the story begun, the key queue emptied (`+07112`), the buttons to be waited out.
    pub(crate) fn story_live(&mut self, tick: &Tick) -> Live {
        crate::editor::empty_key_queue(tick);
        let header = rrc_runtime::original::file(FLC).ok().and_then(|b| b.get(..20).map(<[u8]>::to_vec));
        let word = |at: usize| header.as_ref().map_or(0, |h| u32::from(u16::from_le_bytes([h[at], h[at + 1]])));
        let speed = word(16) | word(18) << 16;
        Live::Release { frames: word(6) as u16, delay: (speed.max(0x37) / 0x37) as u16 }
    }

    /// Played live, the story's next step at its wait's tick: an FLC frame (a key or a button ending it), or a
    /// picture put up, then kept until its time is up or a button or a key cuts it short (Esc ending the story).
    /// Whether the story ended.
    pub(crate) fn story_step(&mut self, live: &mut Live, tick: &Tick) -> bool {
        let count = tick.inputs.u16("timer_count");
        let mut story = Story { flc: FLC.to_owned(), shown: Vec::new() };
        let cut = |arena: &mut Arena| {
            let queue = tick.inputs.bytes("key_queue").to_vec();
            arena.mouse.update(&mut arena.movement.buttons, tick);
            arena.movement.buttons != 0 || queue.get(QUEUE_COUNT..QUEUE_COUNT + 2).is_some_and(|w| w != [0, 0])
        };
        let ended = match live {
            Live::Release { frames, delay } => {
                self.mouse.update(&mut self.movement.buttons, tick);
                if self.movement.buttons == 0 {
                    *live = Live::Flc { next: 0, frames: *frames, delay: *delay, at: count };
                }
                false
            }
            Live::Flc { next, frames, at, .. } => {
                if cut(self) {
                    crate::editor::empty_key_queue(tick);
                    true
                } else {
                    story.shown.push(Step::Flc { frame: *next, palette: *next == 0 });
                    *next += 1;
                    *at = count;
                    if *next >= *frames {
                        let esc = tick.inputs.bytes("key_down").get(ESC).is_some_and(|&k| k != 0);
                        *live = Live::Picture { n: 0, at: None };
                        esc
                    } else {
                        false
                    }
                }
            }
            Live::Picture { n, at } => match *at {
                None => {
                    story.shown.push(Step::Picture(picture_name(*n)));
                    *at = Some(count);
                    false
                }
                Some(shown) => {
                    let esc = tick.inputs.bytes("key_down").get(ESC).is_some_and(|&k| k != 0);
                    if cut(self) || count.wrapping_sub(shown) >= KEPT_TICKS {
                        crate::editor::empty_key_queue(tick);
                        *n += 1;
                        *at = None;
                        esc || *n >= PICTURES
                    } else {
                        false
                    }
                }
            },
        };
        self.story = Some(story);
        ended
    }
}

/// The n-th picture's name (from 0): DS:4DD1's with its digit.
fn picture_name(n: u8) -> String {
    let mut name = crate::texts::name(rrc_runtime::original::program().bytes(PICTURE, 13)).into_bytes();
    if let Some(digit) = name.get_mut(6) {
        *digit = b'1' + n;
    }
    String::from_utf8_lossy(&name).into_owned()
}
