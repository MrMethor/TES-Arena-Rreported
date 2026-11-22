//! The snow and the rain outdoors (DS:BB09, `place_weather`: 82h snow, 81h rain): DS:E05E's table, the snow's 100
//! flakes (a column, a row and a drift of 2 either way) or the rain's 60 drops. They are drawn into the view each pass
//! (the presentation's), and their falling draws on the game's seed, so the table is the game's state.

use crate::Arena;

/// The snow's flakes, three words each.
const FLAKES: usize = 100;
/// The whole screen's clip (x0, y0, x1, y1).
const SCREEN: [u16; 4] = [0, 0, 319, 199];
/// The flakes' fall a pass by their place in the table (DS:E2B6: the last 50, the 30 before, the first 20).
const FALLS: u32 = 0x3BA00 + 0xE2B6;

impl Arena {
    /// The drawing clip as the flakes are set or fall: the view's rectangle (x0, y0, x1, y1).
    fn snow_clip(&self) -> [u16; 4] {
        let r = &self.level.view_rect;
        let at = |i: usize| r.get(i).copied().unwrap_or(0);
        [at(0), at(1), at(2), at(3)]
    }

    /// `+0E322`: in the snow (DS:BB09 82h) the 100 flakes, each a row in the clip but its last 20 (a word), a column
    /// in it (another), a drift of 2, its sign by a third word's 20h; else the table none. The clip is the whole
    /// screen's then (the interface's drawing, a level's load), so the flakes below the view fall in it again.
    pub(crate) fn snow_set(&mut self) {
        self.drops.resize(3 * FLAKES, 0);
        if self.town.weather != 0x82 {
            self.drops.fill(0);
            return;
        }
        let [x0, y0, x1, y1] = SCREEN;
        for i in 0..FLAKES {
            let y = y0.wrapping_add(self.random.word() % y1.wrapping_sub(y0).wrapping_sub(0x14).max(1));
            let x = x0.wrapping_add(self.random.word() % x1.wrapping_sub(x0).max(1));
            let drift = if self.random.word() & 0x20 != 0 { 2u16.wrapping_neg() } else { 2 };
            self.drops[3 * i..3 * i + 3].copy_from_slice(&[x, y, drift]);
        }
    }

    /// `+0A8FB` (world_loop's `+0A3A2`, after move_player): outdoors, the snow's fall (`+0E26B`) or the rain's
    /// (`+0E1A2`, not ported).
    pub(crate) fn weather_step(&mut self) {
        if self.flags.world & 4 == 0 {
            return;
        }
        match self.town.weather {
            0x82 => self.snow_fall(),
            0x81 => crate::unported("the rain's fall (ACD.EXE+0E1A2)"),
            _ => {}
        }
    }

    /// `+0E26B`: each flake out of the clip (its column at or past either side, its row 4 above the bottom or below)
    /// set again, a word: its drift by its 20h, its column in the clip, its row the top (and looked at again);
    /// then drawn in colour 10h (a pixel, or 2 by 2 for a count left of 32h or more: the presentation's), down by its fall (4, 6 or 8 by its place; one set again 8, quirk
    /// `snow_respawn_falls_fastest`), across by its drift, the other way for a word below 3A98h.
    fn snow_fall(&mut self) {
        self.drops.resize(3 * FLAKES, 0);
        let [x0, y0, x1, y1] = self.snow_clip();
        let falls = rrc_runtime::original::program().u16s(FALLS, 3);
        for i in 0..FLAKES {
            // CX: the loop's count of flakes left, which chooses the fall.
            let mut left = (FLAKES - i) as u16;
            loop {
                let (x, y) = (self.drops[3 * i], self.drops[3 * i + 1]);
                if x > x0 && x < x1 && y < y1.wrapping_sub(4) {
                    break;
                }
                let w = self.random.word();
                let drift = if w & 0x20 != 0 { 2u16.wrapping_neg() } else { 2 };
                let x = x0.wrapping_add(w % x1.wrapping_sub(x0).max(1));
                self.drops[3 * i..3 * i + 3].copy_from_slice(&[x, y0, drift]);
                // +0E309: the column's divisor made in CX (quirk snow_respawn_falls_fastest: the fall then by it, 8).
                if rrc_runtime::keeps("snow_respawn_falls_fastest") {
                    left = x1.wrapping_sub(x0);
                }
            }
            // Drawn where it is, 2 by 2 but for the last 50 by the count (the presentation's).
            self.flakes.push((self.drops[3 * i], self.drops[3 * i + 1], left >= 0x32));
            let fall = match left {
                0x50.. => falls[2],
                0x32.. => falls[1],
                _ => falls[0],
            };
            let mut drift = self.drops[3 * i + 2];
            if self.random.word() < 0x3A98 {
                drift = drift.wrapping_neg();
            }
            self.drops[3 * i] = self.drops[3 * i].wrapping_add(drift);
            self.drops[3 * i + 1] = self.drops[3 * i + 1].wrapping_add(fall);
        }
    }
}
