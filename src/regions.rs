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
//! over; update_mouse, the joystick, the pointer, the screen; again. Its second table of buttons (+0Ch) and its
//! calls (+16h on) aren't ported but the provinces' (a picture drawn: the presentation's).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
const NONE: u16 = 0xFFFF;
/// A region's entry, and its key's place.
const ENTRY: u32 = 0x62;
const NO_KEY: u8 = 0x20;
const ESC: u8 = 0x1B;
/// `button_flags`: the screen ends; the left button runs a region without waiting for its release.
const CLOSE: u8 = 1;
const NO_RELEASE: u8 = 4;
/// The race's provinces' map (`+14102`).
pub const PROVINCES: Screen = Screen { at: 0x3FC7 };

/// A screen of regions: its spec's place in the data segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub at: u16,
}

/// A region: its rectangle (x, y, width, height), its key and its mask.
struct Region {
    rect: [u16; 4],
    key: u8,
    mask: Vec<u8>,
}

impl Screen {
    fn far(self, at: u32) -> u32 {
        let w = rrc_runtime::original::program().u16s(DS + u32::from(self.at) + at, 2);
        u32::from(w[1]) * 16 + u32::from(w[0])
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
                Region {
                    rect,
                    key: program.bytes(e + 0x59, 1)[0],
                    mask,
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
        let calls = rrc_runtime::original::program().bytes(DS + u32::from(screen.at) + 0x1A, 12);
        if calls.iter().any(|&b| b != 0) {
            unported("a screen of regions' own calls each round or at its end (+31627, +3166F)");
        }
        crate::editor::empty_key_queue(tick);
        self.buttons.index = NONE;
        self.buttons.flags &= !CLOSE;
        crate::editor::empty_key_queue(tick);
    }

    /// One round of the loop from its poll (`region_wait`). True when it ended (`+319FE`: `button_flags` & FEh;
    /// the key queue emptied).
    pub(crate) fn regions_poll(&mut self, tick: &Tick, screen: Screen) -> bool {
        if self.buttons.flags & CLOSE != 0 {
            self.buttons.flags &= !CLOSE;
            crate::editor::empty_key_queue(tick);
            return true;
        }
        let regions = screen.regions();
        if let Some(key) = crate::editor::take_key(tick).filter(|&k| k != 0) {
            let key = if (0x61..0x80).contains(&key) {
                key - 0x20
            } else {
                key
            };
            self.region_key(screen, &regions, key);
        }
        self.under_mouse(&regions);
        self.region_buttons(tick, screen, &regions);
        self.under_mouse(&regions);
        self.region_buttons(tick, screen, &regions);
        self.mouse.update(&mut self.movement.buttons, tick);
        if self.keys.joystick != 0 {
            unported("the joystick in a screen of regions (ACD.EXE+2F501)");
        }
        // +3164E: the pointer, the buffer copied, the pointer off (as after the key and the buttons before).
        self.drawn
            .push(crate::drawn::Drawn::PointerPoll(self.mouse.x, self.mouse.y));
        false
    }

    /// `+31701`: the first region whose key is `key` (not 20h, none) runs its handler, `button_index` its place.
    /// True when one did.
    fn region_key(&mut self, screen: Screen, regions: &[Region], key: u8) -> bool {
        let Some(i) = regions.iter().position(|r| r.key == key && key != NO_KEY) else {
            return false;
        };
        self.buttons.index = i as u16;
        self.region_handler(screen);
        true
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
    /// let go following the mouse (`+319C2`, unless & 4) and the region then under it runs its handler.
    fn region_buttons(&mut self, tick: &Tick, screen: Screen, regions: &[Region]) {
        match self.movement.buttons {
            0 => {}
            2 => {
                if !self.region_key(screen, regions, ESC) {
                    let _ = self.release_buttons(tick, 0xFF);
                }
            }
            _ if self.buttons.index == NONE => {}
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
                }
                if self.buttons.index != NONE {
                    self.region_handler(screen);
                }
            }
        }
    }

    /// A region's handler (its +5Eh), by the screen: the provinces' (`+14236`): the race the region's place (the
    /// record's +4), and the screen closed (`+31596`).
    fn region_handler(&mut self, screen: Screen) {
        if screen == PROVINCES {
            self.player.record.race = self.buttons.index as u8;
            self.buttons.flags |= CLOSE;
        } else {
            unported("a screen of regions' handler");
        }
    }
}
