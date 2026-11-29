//! A journey's days (`+147A9`, for the destination's message and for the journey itself): the destination's and
//! the location's places on the world's map (`+14AC3`), their distance (`+148D4`: the larger difference and a
//! quarter of the smaller, × 20: DS:3FF9) and the line between them (`+14B0A`, from the one higher on the map,
//! each pixel but the last): each pixel's terrain (TERRAIN.IMG's colour, read with the file's header: the pixel 12
//! before, quirk `journey_terrain_header_read`; `+14BFB`: its place among DS:1920's 7, 7 for none) and weather's place (`+14970`: the province whose map's rectangle holds it, the record read last
//! looked at first, else the first of the nine (`+149C0`, each read in turn), × 4, and the quarter of that record's
//! rectangle). Then (`+14C72`) each pixel in turn: its month (the date's, `+14C16`, and one more each 3000 of the
//! sum so far, round 12), its speed (DS:349A, 12 a terrain), by its weather (DS:0A5A's at the place) changed
//! (DS:34EE, 8 a terrain: a hundredth, 0 none), 2000 over it (0 for none) summed; the days the sum / 100, its
//! minutes (DS:3FF2) the sum / 100 × 1440; the days 1 to 2000 (`+1488D`).

use crate::location::{CLIMATES, province_record, world_place};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The speeds by terrain and month, and their changes by terrain and weather.
const SPEEDS: u32 = DS + 0x349A;
const CHANGES: u32 = DS + 0x34EE;
/// TERRAIN.IMG's width; the provinces.
const WIDTH: u16 = 0x140;
const PROVINCES: u8 = 9;
/// A province record's rectangle on the world's map (its +14h: x, y, width, height).
const RECT: usize = 0x14;

/// The provinces' rectangles, from their records (CITYDATA).
fn rectangles(slot: u8) -> Vec<[u16; 4]> {
    (0..PROVINCES)
        .map(|p| {
            province_record(slot, p).map_or([0; 4], |r| {
                std::array::from_fn(|i| u16::from_le_bytes([r[RECT + 2 * i], r[RECT + 2 * i + 1]]))
            })
        })
        .collect()
}

/// `+149C0`'s test: (x, y) in the rectangle, its far edges in, signed.
fn holds(r: [u16; 4], x: u16, y: u16) -> bool {
    let (x, y) = (x as i16, y as i16);
    let [left, top, width, height] = r.map(|v| v as i16);
    x >= left && x <= left.wrapping_add(width) && y >= top && y <= top.wrapping_add(height)
}

/// `+14970` for the pixel at `x`, `y`, `loaded` the province whose record was read last (and is after).
fn weather_place(rects: &[[u16; 4]], loaded: &mut u8, x: u16, y: u16) -> u8 {
    let province = if holds(rects[usize::from(*loaded)], x, y) {
        u16::from(*loaded)
    } else {
        let mut found = 0xFFFF;
        for p in 0..PROVINCES {
            *loaded = p;
            if holds(rects[usize::from(p)], x, y) {
                found = u16::from(p);
                break;
            }
        }
        found
    };
    let [left, top, width, height] = rects[usize::from(*loaded)];
    let mut place = province << 2;
    if x as i16 >= left.wrapping_add(width >> 1) as i16 {
        place = place.wrapping_add(1);
    }
    if y as i16 >= top.wrapping_add(height >> 1) as i16 {
        place = place.wrapping_add(2);
    }
    place as u8
}

/// `+14B0A`: the line's pixels as offsets in the picture (y × 320 + x, a word), from the start (the end with the
/// lower y, the destination at equal ones), each before its step, the last not.
fn line(current: (u16, u16), destination: (u16, u16)) -> Vec<u16> {
    let (mut start, mut end) = (current, destination);
    if current.1 >= destination.1 {
        (start, end) = (destination, current);
    }
    let dy = end.1.wrapping_sub(start.1);
    let dx = end.0.wrapping_sub(start.0);
    let mut di = start.1.wrapping_mul(WIDTH).wrapping_add(start.0);
    let mut pixels = Vec::new();
    if dx == 0 && dy == 0 {
        return pixels;
    }
    let left = (dx as i16) < 0;
    let across = if left { dx.wrapping_neg() } else { dx };
    let x_step = |di: u16| if left { di.wrapping_sub(1) } else { di.wrapping_add(1) };
    if across >= dy {
        let mut si = across.wrapping_neg();
        for _ in 0..across {
            pixels.push(di);
            di = x_step(di);
            si = si.wrapping_add(dy);
            if (si as i16) >= 0 {
                si = si.wrapping_sub(across);
                di = di.wrapping_add(WIDTH);
            }
        }
    } else {
        let mut si = dy.wrapping_neg();
        for _ in 0..dy {
            pixels.push(di);
            di = di.wrapping_add(WIDTH);
            si = si.wrapping_add(across);
            if (si as i16) >= 0 {
                si = si.wrapping_sub(dy);
                di = x_step(di);
            }
        }
    }
    pixels
}

/// `month_of_year` (+14C16): the minutes' month, 0 past 12.
fn month_of_year(minutes: u32) -> u16 {
    let month = (minutes % 0x7E900 / 0xA8C0) as u16;
    if month > 12 { 0 } else { month }
}

impl Arena {
    /// `+147A9` (see the module's top): the journey to the world map's destination's days, kept with its minutes
    /// and distance.
    pub(crate) fn journey_days(&mut self) -> u16 {
        let Some(w) = &self.world_map else { return 0 };
        let d = &w.destination;
        let (days, minutes, distance) = self.journey_to(d.x, d.y, d.province);
        if let Some(w) = &mut self.world_map {
            w.days = days;
            w.minutes = minutes;
            w.distance = distance;
        }
        days
    }

    /// `+147A9` to the place `x`, `y` on `province`'s map: its days (DS:1927), minutes (DS:3FF2) and distance
    /// (DS:3FF9); DS:191E the province whose record the line's last pixel read (`+14970`).
    pub(crate) fn journey_to(&mut self, x: u16, y: u16, province: u8) -> (u16, u32, u16) {
        let slot = self.games.slot;
        let to = world_place(slot, x, y, province);
        let from = world_place(slot, self.location.x, self.location.y, self.location.province);
        // +148D4.
        let ax = (from.0.wrapping_sub(to.0) as i16).unsigned_abs();
        let bx = (from.1.wrapping_sub(to.1) as i16).unsigned_abs();
        let (small, large) = if ax < bx { (ax, bx) } else { (bx, ax) };
        let distance = (small >> 2).wrapping_add(large).wrapping_mul(0x14);
        // TERRAIN.IMG as `+0742C` reads it, the whole file: its pixels after the IMG's 12-byte header, which the line's
        // offsets don't skip (quirk `journey_terrain_header_read`: each pixel's colour the one 12 before).
        let terrain = match crate::texts::game_file("TERRAIN.IMG") {
            Ok(file) if rrc_runtime::keeps("journey_terrain_header_read") => file,
            Ok(file) => crate::interface::img_pixels(&file).unwrap_or_default(),
            Err(e) => {
                unported(&format!("a journey's terrain: {e}"));
                Vec::new()
            }
        };
        let rects = rectangles(slot);
        // +14AC3 read the location's province's record last.
        let mut loaded = self.location.province.min(PROVINCES - 1);
        let colours = rrc_runtime::original::program().bytes(CLIMATES, 7);
        let mut kinds = Vec::new();
        let mut places = Vec::new();
        for di in line(from, to) {
            let colour = terrain.get(usize::from(di)).copied().unwrap_or(0);
            let kind = colours.iter().position(|&c| c == colour).unwrap_or(7) as u16;
            kinds.push(kind);
            places.push(weather_place(&rects, &mut loaded, di % WIDTH, di / WIDTH));
        }
        self.province_loaded = loaded;
        if kinds.is_empty() {
            unported("a journey of no pixels: the original goes round 65536 times (ACD.EXE+14CCA)");
        }
        // +14C72.
        let program = rrc_runtime::original::program();
        let first = month_of_year(self.clock.minutes);
        let (mut total, mut sum) = (0u32, 0u32);
        for (&kind, &place) in kinds.iter().zip(&places) {
            let mut month = first.wrapping_add((sum / 0xBB8) as u16);
            if month as i16 >= 12 {
                month %= 12;
            }
            let speed = u16::from(program.bytes(SPEEDS + u32::from(kind) * 12 + u32::from(month), 1)[0]);
            let weather = match self.weather.get(usize::from(place)) {
                Some(&w) => w,
                None => {
                    unported("a journey's pixel out of the provinces: its weather read past DS:0A5A's");
                    0
                }
            };
            let change = u16::from(program.bytes(CHANGES + u32::from(kind) * 8 + u32::from(weather), 1)[0]);
            let speed = if change != 0 {
                (u32::from(speed) * u32::from(change) / 100) as u16
            } else {
                speed
            };
            let part = if speed != 0 { u32::from(0x7D0 / speed) } else { 0 };
            total = total.wrapping_add(part);
            sum = sum.wrapping_add(part);
        }
        let days = (total / 100) as u16;
        let minutes = u32::from((sum / 100) as u16) * 0x5A0;
        let days = (days as i16).clamp(1, 0x7D0) as u16;
        (days, minutes, distance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_takes_each_pixel_but_the_last_from_the_higher_end() {
        // Down and right, x the major: (0,0) to (3,1).
        assert_eq!(line((0, 0), (3, 1)), vec![0, 1, 2]);
        // The destination higher: from it.
        assert_eq!(line((3, 1), (0, 0)), vec![0, 1, 2]);
        // Left, y the major.
        assert_eq!(line((2, 0), (0, 3)), vec![2, WIDTH + 2, 2 * WIDTH + 1]);
        assert!(line((5, 5), (5, 5)).is_empty());
    }
}
