//! The game's shows of pictures: the start-up's intro (`+01246`, before the main menu) and the new game's story
//! (`+01323`, after Start New Game). Each is a script of the same acts (`Act`): the buttons waited out (`+013ED`), an
//! FLC played once (`+0654A` with DS:A902's 200h clear: a key or a button ending it), the palette faded to black
//! (`+16EF2`), a picture put up (read, drawn with its palette, faded or dissolved in) and kept a number of retraces
//! (`+013BF`: a button or a key in the queue cutting it short), Esc stopping the show, and a run of pictures from a
//! table (`+01393`, a name's digit counted on, each kept its table's retraces). However a show stops, it ends with
//! the palette black (`+0131D`, `+0138D`).
//!
//! In a comparison a show plays whole in its pass, following the original's reads one by one (Rrecreate D93: the n-th
//! read at an instruction is the original's n-th there), so a key the person pressed ends it where it ended; played
//! live, it goes on at the ticks of a wait of its own (`show`), by the timer. What each step showed is the
//! presentation's to draw (`Step`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::Arena;

/// Whether the pass has a recorded run to follow (a comparison's), not a live platform's.
pub fn recorded(tick: &Tick) -> bool {
    let hooked = |hook: &str| hook == "music_service" || hook == "music_call";
    !tick.inputs.is_live() && tick.inputs.runs().iter().any(|(hook, _)| hooked(hook))
}

/// The data segment's place in the image.
const DS: u32 = 0x3BA00;
/// `key_queue`'s count of keys in it; `key_down`'s Esc.
const QUEUE_COUNT: usize = 0x6A;
const ESC: usize = 1;
/// The timer's ticks (18.2 a second) a retrace (70 a second) is, for live play.
const TICKS_PER_RETRACE: f64 = 18.2 / 70.0;

/// An act of a show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Release,
    Flc(&'static str),
    Black,
    /// A picture by its name, kept so many retraces.
    Kept(&'static str, u16),
    /// Esc down where `site` reads `key_down`: the show stops.
    Esc(&'static str),
    /// `count` pictures named at `name` in DS (its digit at `digit`, from '1'), each kept the word at `table` + 4n + 2
    /// in DS; Esc tested at `esc` after each.
    Pictures { name: u16, digit: usize, table: u16, count: u8, esc: &'static str },
}

/// Which show.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Show {
    Intro,
    Story,
}

impl Show {
    fn acts(self) -> &'static [Act] {
        match self {
            // +01259 on: intro.flc (+231D5, DS:914A's callback none), title.img (+05828, faded in, +05E3E),
            // quote.img (+056C8 with 64h), then the scrolls.
            Show::Intro => &[
                Act::Release,
                Act::Flc("INTRO.FLC"),
                Act::Black,
                Act::Kept("TITLE.IMG", 0x118),
                Act::Black,
                Act::Kept("QUOTE.IMG", 0x1A4),
                Act::Esc("ACD.EXE+012CD"),
                Act::Release,
                Act::Flc("SCROLL.FLC"),
                Act::Esc("ACD.EXE+012F0"),
                Act::Pictures { name: 0x4DC4, digit: 7, table: 0x4D94, count: 3, esc: "ACD.EXE+01314" },
            ],
            // +01336 on.
            Show::Story => &[
                Act::Release,
                Act::Flc("SCROLL.FLC"),
                Act::Esc("ACD.EXE+0135B"),
                Act::Pictures { name: 0x4DD1, digit: 6, table: 0x4DA0, count: 9, esc: "ACD.EXE+0137F" },
            ],
        }
    }
}

/// What a step of a show showed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// An FLC's frame decoded and shown, the palette set before it (the first): copied over the buffer in `clip`
    /// as `Decoded`'s, else the buffer cleared for it; the buffer then copied to the screen (`+0946A`).
    Flc {
        flc: String,
        frame: u16,
        palette: bool,
        #[serde(default)]
        clip: Option<[u16; 4]>,
    },
    /// A picture put up and its palette faded in (`+05828`, `+09466`, then `+05E3E` with 12 steps; `+056C8` with
    /// 64h), and the retraces it was held (in a comparison, as the run went: a wait cut short at once holds it none).
    Faded(String, u16),
    /// A run's picture (`+01393`): drawn into the buffer, dissolved to the screen unless F4's pixelation is off
    /// (`+16937`: whether it ran), copied; and the retraces it was held.
    Picture(String, u16, bool),
    /// The palette faded to black.
    Black,
    /// An FLC's frame decoded and copied into the buffer (`+0618F` with AX 2), not shown: a key or a button ended
    /// it before its show (`+065CD`, `+065F0`). Copied over the buffer with colour 0 left out in `clip` (x0, y0, x1,
    /// y1) where `pointer_drawn` has 400h (`+05A6A`), else the buffer cleared and the frame copied (`+0942A`,
    /// `+059D8`).
    Decoded { flc: String, frame: u16, clip: Option<[u16; 4]> },
}

/// What a show's pass (or live tick) showed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Story {
    pub shown: Vec<Step>,
}

/// A show or a cinematic of a pass that plays several in turn (the main quest's ending, `+1F2C6`), each at its own
/// `Drawn::Show`, what the pass drew between them drawn between them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PassShow {
    Story(Story),
    Cinematic(crate::cinematic::Cinematic),
}

/// A run of pictures' n-th's name (from 0) and how long it is kept.
fn table_picture(name: u16, digit: usize, table: u16, n: u8) -> (String, u16) {
    let p = rrc_runtime::original::program();
    let mut bytes = crate::texts::name(p.bytes(DS + u32::from(name), 13)).into_bytes();
    if let Some(d) = bytes.get_mut(digit) {
        *d = b'1' + n;
    }
    let kept = p.bytes(DS + u32::from(table) + 4 * u32::from(n) + 2, 2);
    (String::from_utf8_lossy(&bytes).into_owned(), u16::from_le_bytes([kept[0], kept[1]]))
}

/// An FLC's frames (its header's count) and the timer's ticks each waits (its speed over 55 ms, at least 1).
fn flc_header(name: &str) -> (u16, u16) {
    let header = rrc_runtime::original::file(name).ok().and_then(|b| b.get(..20).map(<[u8]>::to_vec));
    let word = |at: usize| header.as_ref().map_or(0, |h| u32::from(u16::from_le_bytes([h[at], h[at + 1]])));
    let speed = word(16) | word(18) << 16;
    (word(6) as u16, (speed.max(0x37) / 0x37) as u16)
}

/// Esc down where the instruction `site` reads `key_down`.
fn esc(tick: &Tick, site: &str) -> bool {
    tick.inputs.at_site(site).bytes("key_down").get(ESC).is_some_and(|&k| k != 0)
}

/// A key in the queue where the instruction `site` reads it.
fn queued(tick: &Tick, site: &str) -> bool {
    tick.inputs.at_site(site).bytes("key_queue").get(QUEUE_COUNT..QUEUE_COUNT + 2).is_some_and(|w| w != [0, 0])
}

impl Arena {
    /// A show played whole in the pass, as the run went: what it showed.
    pub(crate) fn show(&mut self, show: Show, tick: &Tick) -> Story {
        let mut story = Story::default();
        'acts: for act in show.acts() {
            match *act {
                Act::Release => self.release_wait(tick),
                Act::Flc(name) => {
                    let over = self.show_over_clip();
                    self.flc_once(tick, name, &mut story, over);
                }
                Act::Black => story.shown.push(Step::Black),
                Act::Kept(name, retraces) => {
                    let held = self.kept_wait(tick, retraces);
                    story.shown.push(Step::Faded(name.to_owned(), held));
                }
                Act::Esc(site) => {
                    if esc(tick, site) {
                        break;
                    }
                }
                Act::Pictures { name, digit, table, count, esc: site } => {
                    for n in 0..count {
                        let (picture, retraces) = table_picture(name, digit, table, n);
                        let dissolved = crate::transitions::pixelated(self.player.flags);
                        let held = self.kept_wait(tick, retraces);
                        story.shown.push(Step::Picture(picture, held, dissolved));
                        if esc(tick, site) {
                            break 'acts;
                        }
                    }
                }
            }
        }
        if show == Show::Intro {
            story.shown.push(Step::Black);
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
        crate::unported("a button held down through a show's wait (ACD.EXE+013F0)");
    }

    /// The clip an FLC played once goes over the buffer in, where `pointer_drawn` has 400h (`flc_over`).
    pub(crate) fn flc_over_clip(&self) -> Option<[u16; 4]> {
        let c = |i: usize| self.clip.get(i).copied().unwrap_or(0);
        (self.flc_over != 0).then(|| [c(0), c(1), c(2), c(3)])
    }

    /// The same for a show's FLC: once a cinematic played, `pointer_drawn`'s 400h is never cleared for the intro after a
    /// death or the story of a game begun new, and the scroll unrolls over what the buffer had, the quote's text or the main
    /// menu, in its own palette (quirk `scroll_film_over_last_picture`). Fixed, the buffer is cleared for it, as for the
    /// first.
    fn show_over_clip(&self) -> Option<[u16; 4]> {
        self.flc_over_clip().filter(|_| rrc_runtime::keeps("scroll_film_over_last_picture"))
    }

    /// `+0654A`, DS:A902's 200h clear: each frame decoded and copied into the buffer, then a key in the queue
    /// (`+065CD`) or a button down (`update_mouse`) ends it unshown (`Step::Decoded`); else shown, the first with the
    /// palette set. `over`: the clip a frame is copied over the buffer in where `pointer_drawn` has 400h (`+05A6A`);
    /// none, the buffer cleared for it (`+0942A`).
    pub(crate) fn flc_once(&mut self, tick: &Tick, name: &str, story: &mut Story, over: Option<[u16; 4]>) {
        let (frames, _) = flc_header(name);
        for frame in 0..frames {
            let key = queued(tick, "ACD.EXE+065CD");
            self.mouse.update(&mut self.movement.buttons, tick);
            if key || self.movement.buttons != 0 {
                // +065BF: the frame was decoded and copied into the buffer before the key's test.
                story.shown.push(Step::Decoded { flc: name.to_owned(), frame, clip: over });
                flc_ended(tick);
                return;
            }
            story.shown.push(Step::Flc { flc: name.to_owned(), frame, palette: frame == 0, clip: over });
        }
    }

    /// `+013BF`: each retrace a button down or a key in the queue (`+013CA`) ends it, and then the buttons are
    /// waited out unless Esc is down (`+013E2`); kept to its end, they are waited out (`+013DB`). The retraces it
    /// waited.
    fn kept_wait(&mut self, tick: &Tick, retraces: u16) -> u16 {
        for held in 0..retraces {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons != 0 || queued(tick, "ACD.EXE+013CA") {
                if !esc(tick, "ACD.EXE+013E2") {
                    self.release_wait(tick);
                }
                return held;
            }
        }
        self.release_wait(tick);
        retraces
    }
}

/// `+06697`, an FLC ended by a key or a button: closed (`+06154`, its memory, which the port doesn't keep), the keys
/// waited out, the key queue emptied (`+07112`). The wait scans `key_down`'s 32 dwords for one that is zero (`repne
/// scasd`, quirk `flc_key_wait_any_key_up`), so it goes on at once unless a key is down in each group of four; fixed,
/// it waits for every key let go.
pub(crate) fn flc_ended(tick: &Tick) {
    let down = tick.inputs.at_site("ACD.EXE+066A8").bytes("key_down").to_vec();
    if keys_waited(&down) {
        crate::unported("a key down through an FLC's end (ACD.EXE+066A8: the keys waited out)");
    }
    crate::editor::empty_key_queue(tick);
}

/// Whether `+066A8`'s scan of `key_down` (its 128 bytes) waits: kept, while no dword of them is zero; fixed, while
/// any key is down.
fn keys_waited(down: &[u8]) -> bool {
    if rrc_runtime::keeps("flc_key_wait_any_key_up") {
        down.chunks(4).all(|d| d.iter().any(|&b| b != 0))
    } else {
        down.iter().any(|&b| b != 0)
    }
}

/// The timer's ticks from the intro's song to its first picture: the original starts the song (`+2FA0F`) some 60 ms before
/// it, and a sound output plays what it is given a buffer later.
const SONG_LEADS: u16 = 2;

/// A show played live: its act, and where in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub show: Show,
    /// The timer's count at its first step.
    #[serde(default)]
    pub since: Option<u16>,
    pub act: usize,
    pub at: At,
}

/// Where in an act a live show is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum At {
    Start,
    /// An FLC's next frame, and the timer's count when the last was shown.
    Flc { next: u16, frames: u16, delay: u16, shown: u16 },
    /// A run's next picture.
    Next(u8),
    /// A picture (a run's n-th) kept so many retraces, from the timer's count at the first poll after it was shown (none
    /// yet: a load, a fade or a dissolve comes first).
    Kept { n: u8, since: Option<u16>, retraces: u16 },
    /// The buttons waited out after a picture cut short, then the run's n-th (or the next act).
    Released(u8),
}

impl Live {
    pub fn new(show: Show) -> Live {
        Live { show, since: None, act: 0, at: At::Start }
    }

    /// The show stopped: to its end.
    fn stop(&mut self) {
        self.act = usize::MAX;
        self.at = At::Start;
    }

    fn next_act(&mut self) {
        self.act += 1;
        self.at = At::Start;
    }
}

impl Arena {
    /// Played live, a show's next step at its wait's tick: its acts in turn, an FLC's frame at its delay, a picture
    /// kept for its retraces by the timer or cut short. Whether it ended (its last black shown).
    pub(crate) fn show_step(&mut self, live: &mut Live, tick: &Tick) -> bool {
        let count = tick.inputs.u16("timer_count");
        let mut story = Story::default();
        let since = *live.since.get_or_insert(count);
        if live.show == Show::Intro && count.wrapping_sub(since) < SONG_LEADS {
            self.story = Some(story);
            return false;
        }
        let acts = live.show.acts();
        // As `+065CD` finds the queue: one this very step emptied (`Act::Release`) is empty.
        let key = |tick: &Tick| queued(tick, "ACD.EXE+065CD");
        let esc_down = |tick: &Tick| tick.inputs.bytes("key_down").get(ESC).is_some_and(|&k| k != 0);
        let ended = loop {
            let Some(&act) = acts.get(live.act) else {
                // The story's comes after its song was let go (+01388): `after_story_scroll`.
                if live.show == Show::Intro {
                    story.shown.push(Step::Black);
                }
                break true;
            };
            match (act, live.at.clone()) {
                (Act::Release, _) | (_, At::Released(_)) => {
                    self.mouse.update(&mut self.movement.buttons, tick);
                    if self.movement.buttons != 0 {
                        break false;
                    }
                    crate::editor::empty_key_queue(tick);
                    match (act, live.at.clone()) {
                        (Act::Pictures { .. }, At::Released(n)) => live.at = At::Next(n),
                        _ => live.next_act(),
                    }
                }
                (Act::Flc(name), At::Start) => {
                    let (frames, delay) = flc_header(name);
                    live.at = At::Flc { next: 0, frames, delay, shown: count };
                }
                (Act::Flc(name), At::Flc { next, frames, delay, shown }) => {
                    if next >= frames {
                        live.next_act();
                        continue;
                    }
                    if next > 0 && count.wrapping_sub(shown) < delay {
                        break false;
                    }
                    self.mouse.update(&mut self.movement.buttons, tick);
                    if key(tick) || self.movement.buttons != 0 {
                        crate::editor::empty_key_queue(tick);
                        live.next_act();
                        continue;
                    }
                    let clip = self.show_over_clip();
                    story.shown.push(Step::Flc { flc: name.to_owned(), frame: next, palette: next == 0, clip });
                    live.at = At::Flc { next: next + 1, frames, delay, shown: count };
                    break false;
                }
                (Act::Black, _) => {
                    story.shown.push(Step::Black);
                    live.next_act();
                }
                (Act::Esc(_), _) => {
                    if esc_down(tick) {
                        live.stop();
                    } else {
                        live.next_act();
                    }
                }
                (Act::Kept(name, retraces), At::Start) => {
                    story.shown.push(Step::Faded(name.to_owned(), retraces));
                    live.at = At::Kept { n: 0, since: None, retraces };
                    break false;
                }
                (Act::Pictures { .. }, At::Start) => live.at = At::Next(0),
                (Act::Pictures { name, digit, table, count: pictures, .. }, At::Next(n)) => {
                    if n >= pictures {
                        live.next_act();
                        continue;
                    }
                    let (picture, retraces) = table_picture(name, digit, table, n);
                    let dissolved = crate::transitions::pixelated(self.player.flags);
                    story.shown.push(Step::Picture(picture, retraces, dissolved));
                    live.at = At::Kept { n, since: None, retraces };
                    break false;
                }
                (_, At::Kept { n, since, retraces }) => {
                    self.mouse.update(&mut self.movement.buttons, tick);
                    let cut = key(tick) || self.movement.buttons != 0;
                    let since = since.unwrap_or(count);
                    live.at = At::Kept { n, since: Some(since), retraces };
                    let due = f64::from(count.wrapping_sub(since)) >= f64::from(retraces) * TICKS_PER_RETRACE;
                    if !cut && !due {
                        break false;
                    }
                    // +013BF: cut short with Esc down, no wait for the buttons; then the run's test of Esc.
                    if esc_down(tick) {
                        if matches!(act, Act::Pictures { .. }) {
                            live.stop();
                        } else {
                            live.next_act();
                        }
                        continue;
                    }
                    live.at = At::Released(n + 1);
                }
                (_, At::Flc { .. }) | (_, At::Next(_)) => live.at = At::Start,
            }
        };
        self.story = Some(story);
        ended
    }
}

#[cfg(test)]
mod tests {
    /// `flc_key_wait_any_key_up` both ways: kept, a key down (Enter, 1Ch) waits only while every group of four
    /// keys has one down; fixed, any key down waits.
    #[test]
    fn an_flc_s_key_wait_both_ways() {
        let mut down = [0u8; 128];
        assert!(!super::keys_waited(&down));
        down[0x1C] = 1;
        assert!(!super::keys_waited(&down));
        let all: [u8; 128] = std::array::from_fn(|i| u8::from(i % 4 == 0));
        assert!(super::keys_waited(&all));
        rrc_runtime::fix("flc_key_wait_any_key_up");
        assert!(super::keys_waited(&down));
        assert!(!super::keys_waited(&[0u8; 128]));
    }
}
