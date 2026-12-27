//! Screens of regions (`region_screen`, ACD.EXE+3159C): a screen of buttons whose buttons (62h bytes each, as
//! `button_screen`'s: x, y, width, height, a key at +59h, a mask's far pointer at +5Ah, a far handler at +5Eh) may
//! have any shape: each its mask, a bit a pixel (its width in whole bytes), read from the screen's file after its
//! picture and the picture's palette (`+31A24`, which sets it up: `button_index` FFFFh, `button_flags` & FEh). The
//! race's provinces' map is one (`+14102`, its spec at DS:3FC7: tamriel.mnu, 8 provinces).
//!
//! Its loop (`+315C9`, the sync point `region_wait`): `button_flags` & 1 ends it (& FEh then, the key queue
//! emptied); else a key from the queue (in capitals) runs the region whose key it is (`+31701`; 20h none); the
//! region under the mouse found (`+3172A`: its rectangle, then its mask's bit) as `button_index`, and the buttons
//! (`+31683`: the right button alone is Esc's key, then let go; the left, over a region, is let go following the
//! mouse, `+319C2`, unless `button_flags` & 4, and the region then under it runs its handler, `+318B1`), twice
//! over, the screen's call each round (its spec's +1Ah, `+31627`) between them; update_mouse, the joystick, the
//! pointer, the screen; again. A region's handler (its +5Eh) is called by its address; one may run a screen of
//! its own (the world map's provinces, `+270E6`), whose loop runs inside it: the round stops there and goes on as
//! that screen ends (`Round::Nested`). Its second table of buttons (+0Ch) isn't ported, nor an end's call (+22h)
//! but the class's questions' (`+22580`: the question's copy let go, the heap's); its set-up's call (+16h) draws (the
//! presentation's).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
const NONE: u16 = 0xFFFF;
/// A region's entry, and its key's place.
const ENTRY: u32 = 0x62;
const NO_KEY: u8 = 0x20;
/// A round of no retrace (`+315C9`'s loop): the province map's about 1.5 refreshes (`questagamout`'s tick 34, 87
/// polls in 131), so 24 rounds at a place hold its picture past 35 refreshes.
const HELD_ROUNDS: u16 = 24;
const ESC: u8 = 0x1B;
/// `button_flags`: the screen ends; the left button runs a region without waiting for its release.
const CLOSE: u8 = 1;
const NO_RELEASE: u8 = 4;
/// `Buttons::pressed`: the button went down on no region, or before the screen opened.
const ELSEWHERE: u8 = 0xFF;
/// The race's provinces' map (`+14102`).
pub const PROVINCES: Screen = Screen { at: 0x3FC7 };
/// The world map (`world_map`, +26F70: tamriel.mnu) and a province's map (+270E6: mapbtns.mnu, its round's call
/// `+27595`).
pub const WORLD: Screen = Screen { at: 0x6C56 };
pub const PROVINCE_MAP: Screen = Screen { at: 0x6C7C };
/// A question of the class's (`+224CA`: startgam.mnu; its regions the scroll's two, then the answers', A, B and C).
pub const QUESTIONS: Screen = Screen { at: 0x4172 };
/// The handlers ported, by address.
const RACE_CHOSEN: u32 = 0x14236;
const PROVINCE_OPENED: u32 = 0x270E6;
const CLOSED: u32 = 0x31596;
const TRAVEL: u32 = 0x2773D;
const SEARCH: u32 = 0x27314;
const ANSWERED: u32 = 0x2292F;
const SCROLL_LOWER: u32 = 0x228D1;
const SCROLL_UPPER: u32 = 0x22900;

/// Where a round of the loop got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Round {
    /// The loop ended (`button_flags` & 1 at its top).
    Ended,
    /// Round to its wait again.
    Waits,
    /// A handler ran a screen of its own: the round goes on after the step given (1 the key, 2 the first buttons,
    /// 3 the second) once that screen ends (`regions_round` from there).
    Nested(u8),
}

/// A screen of regions: its spec's place in the data segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub at: u16,
}

/// A region: its rectangle (x, y, width, height), its key, its mask and its handler's address.
struct Region {
    rect: [u16; 4],
    key: u8,
    mask: Vec<u8>,
    handler: u32,
}

impl Screen {
    fn far(self, at: u32) -> u32 {
        let w = rrc_runtime::original::program().u16s(DS + u32::from(self.at) + at, 2);
        u32::from(w[1]) * 16 + u32::from(w[0])
    }

    /// The place of its file's name (the spec's +0, a far pointer).
    pub fn file(self) -> u32 {
        self.far(0)
    }

    /// Its regions (the spec's +4 a far pointer to them, +10h how many) and their masks, from the file the spec's
    /// +0 names: after its 12-byte header, its data (the header's +0Ah long) and, with flags & 100h, 768 bytes of
    /// palette, each region's mask in turn.
    fn regions(self) -> Vec<Region> {
        let program = rrc_runtime::original::program();
        let spec = DS + u32::from(self.at);
        if program.u16s(spec + 0x14, 1)[0] != 0
            || program.bytes(spec + 0x0C, 4).iter().any(|&b| b != 0)
        {
            unported("a screen of regions' second table of buttons (+3187C, +318CD)");
        }
        let name = crate::texts::name(program.bytes(self.far(0), 13));
        let file = crate::textures::picture(&name);
        let word = |at: usize| usize::from(u16::from_le_bytes([file[at], file[at + 1]]));
        let mut at = 12 + word(10) + if word(8) & 0x100 != 0 { 768 } else { 0 };
        let table = self.far(4);
        let count = program.u16s(spec + 0x10, 1)[0];
        (0..u32::from(count))
            .map(|i| {
                let e = table + ENTRY * i;
                let r = program.u16s(e, 4);
                let rect = [r[0], r[1], r[2], r[3]];
                let size = usize::from(r[2].wrapping_add(7) >> 3) * usize::from(r[3]);
                let mask = file.get(at..at + size).unwrap_or(&[]).to_vec();
                at += size;
                let h = program.u16s(e + 0x5E, 2);
                Region {
                    rect,
                    key: program.bytes(e + 0x59, 1)[0],
                    mask,
                    handler: u32::from(h[1]) * 16 + u32::from(h[0]),
                }
            })
            .collect()
    }
}

#[cfg(test)]
impl Screen {
    /// A point region `i` holds and no region after it does (`+3172A` takes the last), for a test's click.
    pub(crate) fn point_in(self, i: usize) -> Option<(u16, u16)> {
        let regions = self.regions();
        let r = regions.get(i)?;
        (0..r.rect[3])
            .flat_map(|dy| (0..r.rect[2]).map(move |dx| (r.rect[0] + dx, r.rect[1] + dy)))
            .find(|&(x, y)| {
                r.holds(x, y) && !regions[i + 1..].iter().any(|later| later.holds(x, y))
            })
    }
}

impl Region {
    /// `+3172A`'s test: the mouse in the rectangle (signed, its far edges in), and its bit in the mask (the
    /// row's bytes, (width + 7) / 8, the bit 80h >> (x % 8)).
    fn holds(&self, x: u16, y: u16) -> bool {
        let r = self.rect.map(|v| v as i16);
        let (xs, ys) = (x as i16, y as i16);
        if xs < r[0] || xs > r[0].wrapping_add(r[2]) || ys < r[1] || ys > r[1].wrapping_add(r[3]) {
            return false;
        }
        let (dx, dy) = (x.wrapping_sub(self.rect[0]), y.wrapping_sub(self.rect[1]));
        let row = usize::from(self.rect[2].wrapping_add(7) >> 3);
        let at = row * usize::from(dy) + usize::from(dx >> 3);
        self.mask
            .get(at)
            .is_some_and(|&b| b & (0x80u8 >> (dx % 8)) != 0)
    }
}

impl Arena {
    /// `+31A24`, then `+3159C` to its loop: the key queue emptied, `button_index` FFFFh, `button_flags` & FEh (its
    /// set-up's call: the presentation's), the key queue emptied again.
    pub(crate) fn open_regions(&mut self, tick: &Tick, screen: Screen) {
        let program = rrc_runtime::original::program();
        let round = program.bytes(DS + u32::from(screen.at) + 0x1A, 4).iter().any(|&b| b != 0);
        let other = program.bytes(DS + u32::from(screen.at) + 0x1E, 4).iter().any(|&b| b != 0);
        let end = program.bytes(DS + u32::from(screen.at) + 0x22, 4).iter().any(|&b| b != 0);
        if (round && screen != PROVINCE_MAP) || other || (end && screen != QUESTIONS) {
            unported("a screen of regions' own calls each round or at its end (+31627, +3166F)");
        }
        crate::editor::empty_key_queue(tick);
        self.buttons.index = NONE;
        self.buttons.flags &= !CLOSE;
        self.buttons.pressed = if self.movement.buttons == 0 { 0 } else { ELSEWHERE };
        crate::editor::empty_key_queue(tick);
    }

    /// One round of the loop from its poll (`region_wait`). True when it ended (`+319FE`: `button_flags` & FEh;
    /// the key queue emptied).
    pub(crate) fn regions_poll(&mut self, tick: &Tick, screen: Screen) -> bool {
        match self.regions_round(tick, screen, 0) {
            Round::Ended => true,
            Round::Waits => false,
            Round::Nested(_) => {
                unported("a screen of regions run from a handler of a screen that has none");
                false
            }
        }
    }

    /// A round of the loop from its top (`from` 0) or, a handler's own screen ended, after the step `from`.
    pub(crate) fn regions_round(&mut self, tick: &Tick, screen: Screen, from: u8) -> Round {
        self.regions_round_in(tick, screen, screen, from)
    }

    /// `regions_round` with the regions of `table` (DS:B7D4, the table `+31A24` set last: another screen's after a
    /// screen run from a handler that didn't set it up again).
    pub(crate) fn regions_round_in(&mut self, tick: &Tick, screen: Screen, table: Screen, from: u8) -> Round {
        let regions = table.regions();
        // Played live, a question's scroll's end still held: its handler's next step, and where it ended the round goes on.
        let mut from = from;
        if let Some(lower) = self.asking.held {
            self.question_scrolls(tick, lower);
            from = 2;
        }
        if from == 0 {
            if self.buttons.flags & CLOSE != 0 {
                self.buttons.flags &= !CLOSE;
                crate::editor::empty_key_queue(tick);
                return Round::Ended;
            }
            if let Some(key) = crate::editor::take_key(tick).filter(|&k| k != 0) {
                let key = if (0x61..0x80).contains(&key) { key - 0x20 } else { key };
                if self.region_key(tick, &regions, key) == Some(true) {
                    return Round::Nested(1);
                }
            }
        }
        if from <= 1 {
            self.under_mouse(&regions);
            if self.region_buttons(tick, &regions) {
                return Round::Nested(2);
            }
        }
        if from <= 2 && self.asking.held.is_none() {
            self.under_mouse(&regions);
            // +31618: the screen's call each round.
            if screen == PROVINCE_MAP {
                self.province_round(tick);
            }
            if self.region_buttons(tick, &regions) {
                return Round::Nested(3);
            }
        }
        if self.asking.held.is_some() {
            return Round::Waits;
        }
        let at = (self.mouse.x, self.mouse.y);
        self.mouse.update(&mut self.movement.buttons, tick);
        if self.keys.joystick != 0 {
            unported("the joystick in a screen of regions (ACD.EXE+2F501)");
        }
        // +3164E: the pointer, the buffer copied, the pointer off (as after the key and the buttons before).
        self.round_pointer(at, HELD_ROUNDS);
        Round::Waits
    }

    /// `+31701`: the first region whose key is `key` (not 20h, none) runs its handler, `button_index` its place.
    /// None when none did, else whether the handler ran a screen of its own.
    fn region_key(&mut self, tick: &Tick, regions: &[Region], key: u8) -> Option<bool> {
        let i = regions.iter().position(|r| r.key == key && key != NO_KEY)?;
        self.buttons.index = i as u16;
        Some(self.region_handler(tick, regions[i].handler))
    }

    /// `+3172A`: `button_index` the last region holding the mouse, else FFFFh.
    fn under_mouse(&mut self, regions: &[Region]) {
        let (x, y) = (self.mouse.x, self.mouse.y);
        self.buttons.index = regions
            .iter()
            .rposition(|r| r.holds(x, y))
            .map_or(NONE, |i| i as u16);
    }

    /// `+31683`: the right button alone, Esc's key (a region's, else the buttons let go); the left, over a region,
    /// let go following the mouse (`+319C2`, unless & 4) and the region then under it runs its handler. True when
    /// that handler ran a screen of its own.
    fn region_buttons(&mut self, tick: &Tick, regions: &[Region]) -> bool {
        // The region a press began on, and whether this round began it (`region_acts_where_let_go` fixed).
        let on = if self.buttons.index == NONE { ELSEWHERE } else { self.buttons.index as u8 + 1 };
        let begun = self.buttons.pressed == 0;
        if self.movement.buttons == 0 {
            self.buttons.pressed = 0;
        } else if begun {
            self.buttons.pressed = on;
        }
        match self.movement.buttons {
            0 => false,
            2 => match self.region_key(tick, regions, ESC) {
                Some(nested) => nested,
                None => {
                    let _ = self.release_buttons(tick, 0xFF);
                    false
                }
            },
            _ if self.buttons.index == NONE => false,
            // Pressed elsewhere and moved onto a region, or already answered and still held: nothing.
            _ if !begun && !rrc_runtime::keeps("region_acts_where_let_go") => false,
            _ => {
                if self.buttons.flags & NO_RELEASE == 0 {
                    // +319C2: while a button is down, update_mouse and the region under the mouse.
                    loop {
                        self.mouse.update(&mut self.movement.buttons, tick);
                        // +319DF: the pointer drawn at the mouse, the driver put there.
                        self.mouse.pointer_drawn(tick);
                        self.under_mouse(regions);
                        if self.movement.buttons == 0 {
                            break;
                        }
                        if tick.inputs.read_out("ACD.EXE+09017") {
                            unported(
                                "a region's button's release read out (live: taken as let go)",
                            );
                            self.mouse.let_go(&mut self.movement.buttons, 0xFF);
                            break;
                        }
                    }
                    self.buttons.pressed = 0;
                    // The region it is let go on acts, whichever it was pressed on (quirk `region_acts_where_let_go`;
                    // fixed, only the one it was pressed on).
                    if u16::from(on) != self.buttons.index.wrapping_add(1)
                        && !rrc_runtime::keeps("region_acts_where_let_go")
                    {
                        return false;
                    }
                }
                match regions.get(usize::from(self.buttons.index)) {
                    Some(r) => self.region_handler(tick, r.handler),
                    None => false,
                }
            }
        }
    }

    /// A region's handler (`+318B1`: its +5Eh, none none), by its address: the provinces' (`+14236`): the race the
    /// region's place (the record's +4), and the screen closed (`+31596`); a question's answers' (`+2292F`): DS:129E
    /// the region's place less 2, and the screen closed; the world map's (`worldmap.rs`). True when it ran a screen of
    /// its own.
    fn region_handler(&mut self, tick: &Tick, handler: u32) -> bool {
        match handler {
            0 => {}
            RACE_CHOSEN => {
                self.player.record.race = self.buttons.index as u8;
                self.buttons.flags |= CLOSE;
            }
            CLOSED => self.buttons.flags |= CLOSE,
            ANSWERED => {
                self.asking.answer = self.buttons.index.wrapping_sub(2);
                self.buttons.flags |= CLOSE;
            }
            PROVINCE_OPENED => {
                self.province_opened(tick);
                return true;
            }
            SCROLL_LOWER => self.question_scrolls(tick, true),
            SCROLL_UPPER => self.question_scrolls(tick, false),
            TRAVEL => return self.travel(tick),
            SEARCH => return self.search(tick),
            _ => unported(&format!("a screen of regions' handler (ACD.EXE+{handler:05X})")),
        }
        false
    }
}
