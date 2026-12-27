//! A cinematic (`+23040`): an FLC played in a loop (`+0654A`) with a callback at each frame (`+230AC`) that draws the
//! text under the picture, three lines at a time, and drives the narration (`narration.rs`). The loop decodes its
//! frames in turn (`+0618F`), the first of each round with the palette set (`+09B9B`); the callback draws; the frame
//! is shown (`+0946A`). Past its last frame, while DS:A902 has 200h (a new game's cinematic), it rewinds (`+064F0`:
//! the first frame decoded again, not shown) and goes round from the second: the ring frame closes each round. The
//! callback ends it (100h) once the narration has nothing left; a key ends it too (`+06697`).
//!
//! The simulation keeps where the loop and the callback are; what each frame showed is the presentation's to draw
//! (`Shown`). In a comparison the pass plays it whole, each frame's callback following the run: the driver asked
//! whether the chunk still plays (7Ch, a frame), and a chunk started after (7Bh, the chunk had ended).

use serde::{Deserialize, Serialize};

use crate::narration::Narration;
use crate::sound::Started;

/// What the callback drew into the buffer before the frame was shown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Draw {
    /// The text's lines from `first`, `count` of them (`+230E5`: at most 3, centred on 160 from y AAh, 10 apart).
    Lines { first: u16, count: u16 },
    /// The text's area cleared (`+2318C`: rows A7h on, 20h of them, in colour 0): a page turned.
    Cleared,
    /// Nothing (the cinematic ending).
    Nothing,
}

/// A frame the loop showed: the FLC's frames decoded since the last (after a rewind, the first then the second),
/// whether the palette was set before it (a round's first), and what the callback drew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub decoded: Vec<u16>,
    pub palette: bool,
    pub draw: Draw,
    /// The narration's chunk the callback started (`+2F82C`), whose page is copied into the draw buffer's memory.
    #[serde(default)]
    pub chunk: Option<String>,
    /// Decoded alone: a key or a button ended the loop before it was copied (`Cinematic::cut`).
    #[serde(default)]
    pub cut: bool,
}

/// A cinematic played live: where it is, and the song that played before it (`song_playing`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub cinematic: Cinematic,
    pub playing: u16,
    /// What follows it as it ends.
    #[serde(default)]
    pub after: After,
    /// The narration's first chunk, started with its first frame: what the pass did before, a load's black screen
    /// included, comes first (Rrecreate D274).
    #[serde(default)]
    pub begins: Vec<Started>,
}

/// What the original works at a cinematic, in instructions (Rrecreate D274): as it begins (its text, its song, its FLC and its
/// narration's first chunks read: 84 to 88 refreshes at 8 million instructions a second in roomvision, roomvisionheal and
/// the visions of the quest's sessions), as the vision's second part begins behind the black after its first (102 to 106:
/// vision, questvision4), and as one ends (its last picture's 76 to 80, the same in all of them, the new game's and the
/// death's); each less the 70 refreshes the song before it fades out in (`Driver::stop_song`). The others begin behind a black
/// screen, whose time is `pace.toml`'s.
pub(crate) const BEGUN: u64 = 1_600_000;
pub(crate) const BEGUN_AGAIN: u64 = 3_800_000;
pub(crate) const LEFT: u64 = 900_000;

/// What follows a cinematic played live: the new game's story's, the game; the main quest's vision's (`+1ECEF`),
/// its second cinematic (after the first vision's) or the rest's end at the site it was due (`rest.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum After {
    #[default]
    Story,
    Vision { first: bool, site: u8 },
    /// Jagar Tharn's taunt before an encounter's creatures (`+1F25C`): the encounter's kind, its level (the pieces and
    /// the player's).
    Taunt { kind: u16, level: u16 },
    /// The Imperial palace entered with the staff's eight pieces (`+0419B`): the song that played before it.
    Palace { playing: u16 },
    /// One of the main quest's ending's cinematics (`+1F2C6`): DS:9288 as it begins, whether it goes round (DS:A902
    /// 200h), and which of its three it is (1 to 3): played live, the ending goes on from it (`Arena::ending_from`).
    Ending { colour: u8, loops: bool, stage: u8 },
    /// The player's death as the loop over places goes round (`+00CE1`): DS:9288 as it begins; played live, the
    /// main menu follows (`Arena::main_menu_again`).
    Death { colour: u8 },
}

/// A cinematic playing: its FLC and text, the loop's and the callback's state, its narration, and the frames the
/// pass showed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cinematic {
    pub flc: String,
    /// The text's lines (`+1EE80`), the first to draw (DS:43CE) and how many are left (DS:43D2).
    pub lines: Vec<Vec<u8>>,
    pub first: u16,
    pub left: u16,
    /// The FLC's frames (its header's count, cs:66D3), the timer's ticks a frame waits (its speed over 55 ms, at least
    /// 1), the round's frames left (CX), the next frame decoded, and whether the next shown is a round's first.
    pub frames: u16,
    pub delay: u16,
    pub round_left: u16,
    pub next: u16,
    pub round_first: bool,
    pub narration: Option<Narration>,
    pub ended: bool,
    pub shown: Vec<Shown>,
    /// DS:9288 as it began, the colour the callback draws the text in (`+231A4`): 2Fh, Jagar Tharn's taunt's F5h.
    #[serde(default = "story_colour")]
    pub colour: u8,
    /// Shown in its pass's order, the pass's drawing before it first and the rest over its last frame (the Imperial
    /// palace's, `+0419B`); else the vision's and the taunt's way, before the pass's own drawing.
    #[serde(default)]
    pub in_order: bool,
    /// Shown before its pass's show: the player's death's, the intro after it (`main_menu_again`).
    #[serde(default)]
    pub before_show: bool,
    /// DS:A902 & 200h as it played: the loop goes round from its second frame (`+0667F`) and the callback ends it
    /// (`+2317B`); without (the ending's first, `+1F2F6`), it ends past its last frame, a button ends it before the
    /// callback (`+065F0`), and the callback draws the text where it would have ended it.
    #[serde(default = "rounds")]
    pub loops: bool,
    /// The narration's first chunk, started as it set up (`+23040`'s `+2F82C`).
    #[serde(default)]
    pub first_chunk: Option<String>,
    /// The 16 bytes at the narration's block's FFE0h as `+2F75A`'s allocation left them (hook `narration_block_end`):
    /// the heap's header of the free block after it, over the draw buffer's row 142.
    #[serde(default)]
    pub block_end: Option<Vec<u8>>,
}

fn story_colour() -> u8 {
    0x2F
}

fn rounds() -> bool {
    true
}

impl Cinematic {
    /// `+23040` set up: the FLC `flc` (its frames' count from its header), the text's lines, the narration of
    /// template `key` (its first chunk started, `+2F82C`).
    pub fn start(flc: &str, text: &[u8], key: u16, started: &mut Vec<Started>) -> Cinematic {
        let header = rrc_runtime::original::file(flc).ok().and_then(|b| b.get(..20).map(<[u8]>::to_vec));
        let word = |at: usize| header.as_ref().map_or(0, |h| u32::from(u16::from_le_bytes([h[at], h[at + 1]])));
        let frames = word(6) as u16;
        let speed = word(16) | word(18) << 16;
        let delay = (speed.max(0x37) / 0x37) as u16;
        let mut narration = Narration::start(key);
        let mut first_chunk = None;
        if let Some(n) = narration.as_mut()
            && n.next(started)
        {
            first_chunk = started.last().map(|s| s.name.clone());
        }
        let text = text.split(|&b| b == 0).next().unwrap_or(&[]);
        let lines = text.split(|&b| b == b'\r' || b == b'\n').map(<[u8]>::to_vec).collect::<Vec<_>>();
        Cinematic {
            flc: flc.to_owned(),
            left: lines.len() as u16,
            lines,
            first: 0,
            frames,
            delay,
            round_left: frames,
            next: 0,
            round_first: true,
            narration,
            ended: false,
            shown: Vec::new(),
            colour: story_colour(),
            in_order: false,
            before_show: false,
            loops: true,
            first_chunk,
            block_end: None,
        }
    }

    /// The next frame's FLC frames, decoded (`+065BF`).
    fn decoded(&mut self) -> Vec<u16> {
        let mut decoded = Vec::new();
        if self.next > self.frames {
            // +064F0: the first frame decoded again, not shown; the round from the second.
            decoded.push(0);
            self.next = 1;
        }
        decoded.push(self.next);
        self.next += 1;
        decoded
    }

    /// A key (`+065CD`) or a button (`+065F0`) ended it: past the next frame's decoding, before its palette, its callback
    /// and its copy. With a narration what is drawn goes to the screen (`+2F75A`: DS:A900 A000h, the draw buffer's memory
    /// being the chunks'), so the frame is its last picture, the text under it as it was; without one, to the buffer alone.
    pub fn cut(&mut self) {
        let decoded = self.decoded();
        self.shown.push(Shown { decoded, palette: false, draw: Draw::Nothing, chunk: None, cut: true });
        self.ended = true;
    }

    /// One frame of `+0654A`: the next frame decoded, the callback (`ended`: the driver said the chunk no longer
    /// plays; `held`: a mouse button down, DS:AFF9 & 3), the frame shown; the round's end rewinding. Ends where the
    /// callback says so.
    pub fn frame(&mut self, ended: bool, held: bool, started: &mut Vec<Started>) {
        let decoded = self.decoded();
        // A button down: +2317B (with DS:A902 200h the cinematic ends, the frame shown as it was decoded).
        let before = started.len();
        let draw = if held {
            self.callback_end()
        } else {
            self.callback(ended, started)
        };
        let chunk = started.get(before..).and_then(|s| s.last()).map(|s| s.name.clone());
        self.shown.push(Shown { decoded, palette: self.round_first, draw, chunk, cut: false });
        self.round_first = false;
        self.round_left = self.round_left.saturating_sub(1);
        if self.round_left == 0 && !self.loops {
            // +0667F: without 200h, the loop's end.
            self.ended = true;
        } else if self.round_left == 0 {
            // +0667F: a new game's cinematic (DS:A902 200h) goes round again.
            self.round_left = self.frames;
            self.round_first = true;
            self.next = self.frames + 1;
        }
    }

    /// The callback would start another chunk if the one playing ended now.
    pub fn speaks_on(&self) -> bool {
        self.narration.as_ref().is_some_and(|n| n.goes_on() && (n.odd() || self.left >= 3))
    }

    /// `+230AC`, with the digital driver there (DS:8F62): the chunk still playing, the text drawn; ended, an odd
    /// count's second chunk played, or an even one's page turned and the next pair's first played while 3 lines are
    /// left, or the cinematic ended (`+2317B`, DS:A902 200h: 100h).
    fn callback(&mut self, ended: bool, started: &mut Vec<Started>) -> Draw {
        if !ended {
            return self.text();
        }
        let Some(narration) = self.narration.as_mut() else {
            return self.callback_end();
        };
        if narration.odd() {
            if narration.next(started) {
                return self.text();
            }
        } else if self.left >= 3 {
            // +2318C: three lines on, the area cleared, the next pair's first.
            self.first += 3;
            self.left -= 3;
            narration.next(started);
            return Draw::Cleared;
        }
        self.callback_end()
    }

    /// `+2317B`: with DS:A902 200h the cinematic ends (100h); without, the text is drawn (`+230E5`).
    fn callback_end(&mut self) -> Draw {
        if !self.loops {
            return self.text();
        }
        self.ended = true;
        Draw::Nothing
    }

    /// `+230E5`: the lines left from the first, at most 3.
    fn text(&self) -> Draw {
        if self.left == 0 || (self.left as i16) < 0 {
            return Draw::Nothing;
        }
        Draw::Lines { first: self.first, count: self.left.min(3) }
    }
}

/// `+1BCB4`'s text with AX 2, a cinematic's: lines of 60 at most (DS:137E 0, made 3Ch: `template_text`).
pub fn text(variant: &[u8], name: &[u8]) -> Vec<u8> {
    template_text(variant, name, 0x3C)
}

/// `+1BCB4`'s text with AX 2: the variant through `+1BF83` (`filtered`), its codes filled (`+2DA2A`): `%pcn` the
/// character's `name` (DS:01AD, `+2E5B9`), `%pcf` its first name (to a space, `+2E59D`); runs of spaces squeezed
/// (`squeezed`), then broken into lines of DS:137E's `width` at most (`+1633F`: `break_lines`). The game's own texts
/// have their codes filled by `Arena::template_filled`'s engine.
pub fn template_text(variant: &[u8], name: &[u8], width: usize) -> Vec<u8> {
    let kept = filtered(variant);
    // +2DA2A: the codes filled.
    let mut filled = Vec::new();
    let mut at = 0;
    while at < kept.len() {
        if kept[at..].starts_with(b"%pcf") {
            filled.extend(name.iter().take_while(|&&b| b != b' '));
            at += 4;
        } else if kept[at..].starts_with(b"%pcn") {
            filled.extend_from_slice(name);
            at += 4;
        } else {
            if kept[at] == b'%' {
                crate::unported("a template's code other than %pcf and %pcn in a text (ACD.EXE+2DA2A)");
            }
            filled.push(kept[at]);
            at += 1;
        }
    }
    let mut squeezed = squeezed(&filled);
    break_lines(&mut squeezed, width);
    squeezed
}

/// `+1BF83`: carriage returns dropped, a line feed a space (none first), a space dropped first or before another,
/// letters, digits, `%` and `!.?',_-:` kept, the rest dropped.
pub fn filtered(variant: &[u8]) -> Vec<u8> {
    let mut kept: Vec<u8> = Vec::new();
    for (i, &b) in variant.iter().enumerate() {
        if b == 0 {
            break;
        }
        let b = match b {
            b'\n' if kept.is_empty() => continue,
            b'\n' => b' ',
            other => other,
        };
        match b {
            b'%' | b'!' | b'.' | b'?' | b'\'' | b',' | b'_' | b'-' | b':' => kept.push(b),
            b' ' => {
                if !kept.is_empty() && variant.get(i + 1) != Some(&b' ') {
                    kept.push(b);
                }
            }
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => kept.push(b),
            _ => {}
        }
    }
    kept
}

/// `+1BE99`: a space with one or two more after it, one.
pub fn squeezed(filled: &[u8]) -> Vec<u8> {
    let mut squeezed = Vec::new();
    let mut at = 0;
    while at < filled.len() {
        if filled[at] == b' ' && filled.get(at + 1) == Some(&b' ') {
            at += 1;
            if filled.get(at + 1) == Some(&b' ') {
                at += 1;
            }
        }
        squeezed.push(filled[at]);
        at += 1;
    }
    squeezed
}

/// `+1633F`: while more than `width` are left, back from `width` on to a space, which ends the line (a line feed).
pub fn break_lines(text: &mut [u8], width: usize) {
    let mut start = 0;
    while text.len() - start > width {
        let mut i = start + width;
        while i > start && text[i] != b' ' {
            i -= 1;
        }
        if text[i] != b' ' {
            break;
        }
        text[i] = b'\n';
        start = i + 1;
    }
}

/// How long before a chunk of the speech ends the next is asked for, where they are joined: more than a frame of the
/// cinematic (55 ms) and what the sound's output takes at once.
const SPEECH_AHEAD_MS: u32 = 150;

/// Whether the next chunk of a speech is asked for while the last still plays (`left` ms of it to come), to go on where
/// that ends. The speech is one recording cut into chunks, and the callback asks for the next at a frame after the last
/// ended (`+230AC`): up to a frame's 112 ms of silence between them, in a word's middle too (quirk `speech_gaps`).
/// Fixed, the next is asked for at the last frame before the end.
pub(crate) fn joins(left: Option<u32>, speaks_on: bool) -> bool {
    speaks_on && left.is_some_and(|ms| ms < SPEECH_AHEAD_MS) && !rrc_runtime::keeps("speech_gaps")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `speech_gaps` both ways: kept, no chunk is asked for while the last plays; fixed, the next is, at the last frame
    /// before the end, if the speech goes on.
    #[test]
    fn a_speech_s_next_chunk_both_ways() {
        assert!(!joins(Some(100), true));
        rrc_runtime::fix("speech_gaps");
        assert!(joins(Some(100), true));
        assert!(!joins(Some(200), true), "a frame more to come before the end");
        assert!(!joins(Some(100), false), "the last chunk");
        assert!(!joins(None, true), "ended: the callback's own next");
    }

    #[test]
    fn a_cinematic_s_text_is_one_paragraph_broken_at_60() {
        let t = text(b"\r\nDo not fear.\r\n%pcf, listen  to me.\r\n", b"Ann");
        assert_eq!(t, b"Do not fear. Ann, listen to me. ", "the last line feed a space too");
        let long = text(&[b"word ".repeat(20), b"end".to_vec()].concat(), b"");
        let first = long.split(|&b| b == b'\n').next().unwrap();
        assert!(first.len() <= 60 && first.ends_with(b"word"), "{:?}", String::from_utf8_lossy(&long));
    }
}
