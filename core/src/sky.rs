//! The sky's objects outdoors (the presentation's; notes/view.md, "Outdoors"): what `+0E5C9` loads as an outdoor
//! level is read (the sun, the two moons, the stars' pictures, and the 40 stars made from a seed of the program's),
//! and what `+0E41A` draws each pass on a clear day, between the sky's rows and the horizon: the stars where the sky
//! is dark (`+0E6E9`), the sun by day (`+0E51B`, `+0E4D2`), and the moons by the day of the cycle (`+0E46D`).

use crate::view::{Clip, Projection, WIDTH, rotate};

/// The program's: the stars' seed (DS:CB6E) and the sky's tilt (DS:E052), which nothing writes; the files'
/// names (DS:D869 the sun, DS:D871 and DS:D87C the moons, DS:D890 the stars' pictures, a digit at +4).
const DS: u32 = 0x3BA00;
const STAR_SEED: u32 = DS + 0xCB6E;
const TILT: u32 = DS + 0xE052;
const SUN: u32 = DS + 0xD869;
const MOONS: [u32; 2] = [DS + 0xD871, DS + 0xD87C];
const STAR_PICTURES: u32 = DS + 0xD890;
/// The moons' tilts (`+0E56F`, `+0E5A4`) and their places before they are turned (`+0E55B`, `+0E591`).
const MOON_TILTS: [i16; 2] = [0x1E, 0x2D];
const MOON_PLACES: [(i16, i16); 2] = [(0xE0C0_u16 as i16, 0), (0xD120_u16 as i16, 0xBB8)];
/// The sun's place (`+0E43E`).
const SUN_PLACE: i16 = 0x3A98;
/// The points' table's room (DS:DA56 to DS:E032, 6 bytes a point).
const POINTS: usize = (0xE032 - 0xDA56) / 6;

/// A star of the 40 (DS:D8C6, 10 bytes): its place, and its points (2 to 5, each its offset and colour) or, alone,
/// its picture (0 to 7).
#[derive(Clone)]
pub struct Star {
    pub at: (i16, i16, i16),
    pub points: Vec<(i16, i16, u8)>,
    pub picture: u16,
}

/// What `+0E5C9` read, and the moons' frames for the day they were picked on (DS:CB36).
#[derive(Clone)]
pub struct Sky {
    pub sun: Vec<u8>,
    pub moons: [Vec<u8>; 2],
    pub pictures: Vec<Vec<u8>>,
    pub stars: Vec<Star>,
    pub frames: Option<(u8, [Vec<u8>; 2])>,
}

/// The game's state the sky is drawn by: `place_weather`, `time_of_day`, `place_latitude`, `day_cycle`, the player's
/// angle.
#[derive(Clone, Copy)]
pub struct Now {
    pub weather: u8,
    pub time_of_day: u16,
    pub latitude: u16,
    pub day: u16,
    pub angle: u16,
    /// The angle between two of its units, for a picture between two passes: none in the game's own.
    pub finer: Option<f64>,
}

impl Sky {
    /// `+0E5C9`'s reads, and `+0E77A`'s stars: the game's seed set to DS:CB6E (and put back after: the port's own
    /// generator here); for each star three words of `+0E83D` (a draw & FFFh + 800h, negated where its bit 1 is
    /// set), then a draw: & 3 none, a lone star, its picture a draw & 7 (those from 5 once each, DS:D89F on); else
    /// (& 3) + 2 points, each two draws >> 9 (signed) and a draw % 10 + 40h, while the table has room.
    pub fn load() -> Sky {
        let program = rrc_runtime::original::program();
        let file = |at: u32| {
            let name = crate::texts::name(program.bytes(at, 13));
            crate::texts::game_file(&name).unwrap_or_else(|e| {
                crate::unported(&format!("the sky's {name}: {e}"));
                Vec::new()
            })
        };
        let mut name = program.bytes(STAR_PICTURES, 13).to_vec();
        let pictures = (0..8u8)
            .map(|i| {
                name[4] = b'1' + i;
                let n = crate::texts::name(&name);
                crate::texts::game_file(&n).unwrap_or_default()
            })
            .collect();
        let mut random = crate::random::Random { seed: u32::from_le_bytes(program.bytes(STAR_SEED, 4).try_into().unwrap_or([0; 4])), ..Default::default() };
        let far = |r: &mut crate::random::Random| {
            let w = (r.word() & 0x0FFF).wrapping_add(0x800);
            if w & 2 != 0 { w.wrapping_neg() as i16 } else { w as i16 }
        };
        let (mut stars, mut used, mut lone) = (Vec::new(), 0usize, [false; 3]);
        for _ in 0..40 {
            let at = (far(&mut random), far(&mut random), far(&mut random));
            if random.word() & 3 == 0 {
                let picture = loop {
                    let k = random.word() & 7;
                    if k < 5 {
                        break k;
                    }
                    if !lone[usize::from(k - 5)] {
                        lone[usize::from(k - 5)] = true;
                        break k;
                    }
                };
                stars.push(Star { at, points: Vec::new(), picture });
                continue;
            }
            if used >= POINTS {
                crate::unported("the stars' points past their table (+0E7E0: int 3)");
                break;
            }
            let n = (random.word() & 3) + 2;
            let mut points = Vec::new();
            for _ in 0..n {
                let a = (random.word() as i16) >> 9;
                let b = (random.word() as i16) >> 9;
                let c = (random.word() % 10 + 0x40) as u8;
                points.push((a, b, c));
                used += 1;
                if used >= POINTS {
                    crate::unported("the stars' points past their table (+0E81D: int 3)");
                    break;
                }
            }
            stars.push(Star { at, points, picture: 0 });
        }
        Sky { sun: file(SUN), moons: MOONS.map(file), pictures, stars, frames: None }
    }

    /// `+0E46D`'s new day: DS:CB36 the day's low byte, each moon's frame (the first by it, the second 0Eh days on,
    /// & 1Fh) decoded from its DFA (`+0E6CB`, `+05656`).
    pub fn frames_for(&mut self, day: u16) {
        let day = day as u8;
        if self.frames.as_ref().is_some_and(|(d, _)| *d == day) {
            return;
        }
        let frame = |moon: &[u8], n: u16| crate::view::dfa_frame(moon, n).unwrap_or_default();
        let frames = [frame(&self.moons[0], u16::from(day)), frame(&self.moons[1], u16::from(day.wrapping_add(0x0E) & 0x1F))];
        self.frames = Some((day, frames));
    }

    /// `+0E41A`, on a clear day (`place_weather` 0): the stars, the sun from `time_of_day` 100h to below 300h, the
    /// moons. `sky` is the sky's colours' table and its offset (DS:43C0's block at DS:3C8B: a star shows only on a
    /// pixel whose colour's three bytes there are below 10h).
    pub fn draw(&self, buffer: &mut [u8], clip: &Clip, p: &Projection, sines: &[i16], now: Now, sky: (&[u8], usize)) {
        if now.weather != 0 {
            return;
        }
        let tilt = i16::from_le_bytes(rrc_runtime::original::program().bytes(TILT, 2).try_into().unwrap_or([0; 2]));
        let place = |at: (i16, i16, i16), tilt: i16| self::place(sines, p, now, at, tilt);
        // +0E6E9: the clip's bottom the horizon (`bob_height`).
        let sky_clip = Clip { bottom: p.horizon, ..*clip };
        let shown = |x: i16, y: i16| x > clip.left && x < clip.right && y > clip.top && y < p.horizon;
        for star in &self.stars {
            // +0E703: placed whether or not it was projected.
            let ((x, y), _) = match place(star.at, tilt) {
                Some(placed) => placed,
                None => continue,
            };
            let (x, y) = (x.wrapping_add(p.centre), y.wrapping_add(p.horizon));
            if star.points.is_empty() {
                if shown(x, y) && dark(buffer, sky, x, y) {
                    // +22D17: its picture at the place, in the clip, colour 0 left out.
                    if let Some(img) = self.pictures.get(usize::from(star.picture)) {
                        let size = (word(img, 4), word(img, 6));
                        crate::interface::raw_clipped(buffer, img.get(12..).unwrap_or(&[]), (x, y), size, &sky_clip);
                    }
                }
                continue;
            }
            for &(dx, dy, colour) in &star.points {
                let (px, py) = (x.wrapping_add(dx), y.wrapping_add(dy));
                // +22CE1: the pixel its colour where the sky is dark there.
                if shown(px, py) && dark(buffer, sky, px, py) {
                    if let Some(b) = buffer.get_mut(py as usize * WIDTH + px as usize) {
                        *b = colour;
                    }
                }
            }
        }
        if (0x100..0x300).contains(&now.time_of_day)
            && let Some(((x, y), true)) = place((0, SUN_PLACE, 0), tilt)
        {
            let size = (word(&self.sun, 4) as i16, word(&self.sun, 6) as i16);
            picture(buffer, clip, p, (x.wrapping_add(p.centre), y.wrapping_add(p.horizon)), size, self.sun.get(12..).unwrap_or(&[]));
        }
        // +0E557: each moon turned by the day (& 1Fh, × 16) about x (`+09388`: AX left the last product's low word),
        // placed with its tilt.
        let turn_by = (now.day & 0x1F) << 4;
        for (k, &(z, y)) in MOON_PLACES.iter().enumerate() {
            let (z, y, x) = turn(sines, turn_by, z, y);
            let Some(((mx, my), true)) = place((x as i16, z, y), MOON_TILTS[k]) else { continue };
            let (mx, my) = (mx.wrapping_add(p.centre), my.wrapping_add(p.horizon));
            if mx < 0 {
                continue;
            }
            let moon = &self.moons[k];
            let size = (word(moon, 6) as i16, word(moon, 8) as i16);
            if let Some((_, frames)) = &self.frames {
                picture(buffer, clip, p, (mx, my), size, &frames[k]);
            }
        }
    }
}

/// A word of a file's header.
fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes.get(at).copied().unwrap_or(0), bytes.get(at + 1).copied().unwrap_or(0)])
}

/// `+093F0` and `+09388`: (a, b) turned by `angle`: (a cos + b sin, -a sin + b cos), each the high word of a
/// doubled value's product (`neg` of the sine 8000h made 7FFFh); and the last product's low word (AX after
/// `+09388`).
fn turn(sines: &[i16], angle: u16, a: i16, b: i16) -> (i16, i16, u16) {
    let i = usize::from(angle & 0x1FF);
    let (sin, cos) = (sines.get(i).copied().unwrap_or(0), sines.get(i + 128).copied().unwrap_or(0));
    let (a, b) = (a.wrapping_mul(2), b.wrapping_mul(2));
    let high = |x: i16, y: i16| ((i32::from(x) * i32::from(y)) >> 16) as i16;
    let minus_sin = if sin == i16::MIN { i16::MAX } else { -sin };
    let last = i32::from(b) * i32::from(cos);
    (high(a, cos).wrapping_add(high(b, sin)), high(a, minus_sin).wrapping_add((last >> 16) as i16), last as u16)
}

/// `+0E51B`: a point of the sky (x, z, y: AX, BX, CX) turned by `time_of_day` / 2 about the vertical, by -(latitude
/// + `tilt`) about x, by the player's angle (`+093BC`: lateral and depth); nearer than 1001 its turned x and z as
/// they are (CF), else projected (`+0E032`: by the focal lengths, over the depth). None where the projection
/// overflows (the original's `idiv` faults).
fn place(sines: &[i16], p: &Projection, now: Now, (x, z, y): (i16, i16, i16), tilt: i16) -> Option<((i16, i16), bool)> {
    let (x, z, _) = turn(sines, (now.time_of_day >> 1) & 0x1FF, x, z);
    let (z, y, _) = turn(sines, (now.latitude.wrapping_add(tilt as u16)).wrapping_neg() & 0x1FF, z, y);
    let (lateral, depth) = match now.finer {
        Some(angle) => {
            let (lateral, depth) = crate::finer::turned(angle, f64::from(x), f64::from(y));
            (lateral.round() as i16, depth.round() as i16)
        }
        None => rotate(sines, now.angle & 0x1FF, x, y),
    };
    if depth <= 1000 {
        return Some(((lateral, z), false));
    }
    let scale = |v: i16, f: i16| {
        let q = i32::from(v) * i32::from(f) / i32::from(depth);
        i16::try_from(q).ok()
    };
    match (scale(lateral, p.focal_x), scale(z, p.focal_y)) {
        (Some(a), Some(b)) => Some(((a, b), true)),
        _ => {
            crate::unported("a sky object's projection past a word (+0E036: idiv faults)");
            None
        }
    }
}

/// `+0E4D2`: a picture at (x, y), unless it is wholly right of the clip, left of it, above it or at the horizon or
/// below (`bob_height`); drawn in the clip with the horizon its bottom (`+05A6A`, colour 0 left out).
fn picture(buffer: &mut [u8], clip: &Clip, p: &Projection, (x, y): (i16, i16), (w, h): (i16, i16), pixels: &[u8]) {
    let (right, bottom) = (x.wrapping_add(w), y.wrapping_add(h));
    if x >= clip.right || right <= clip.left || bottom <= clip.top || y >= p.horizon {
        return;
    }
    let sky_clip = Clip { bottom: p.horizon, ..*clip };
    crate::interface::raw_clipped(buffer, pixels, (x, y), (w as u16, h as u16), &sky_clip);
}

/// `+22CE1`'s test: the colour of the buffer's pixel at (x, y), its three bytes of the sky's table at its offset
/// (DS:3C8B + 3 × colour) each below 10h. Past the table, memory the port doesn't keep: not dark (noted).
fn dark(buffer: &[u8], (table, at): (&[u8], usize), x: i16, y: i16) -> bool {
    let Some(&c) = buffer.get(y as usize * WIDTH + x as usize) else { return false };
    // +22CF7: a word's sum, so the step FFFFh (the colours to be set again: `fog_cleared`, a vision's end) reads a
    // byte before the colour's place in the table's first row, and the stars show by the night's colours on that
    // pass's view: a drawing slip the game goes on the same through (it changes nothing the game does).
    let i = (at + 3 * usize::from(c)) & 0xFFFF;
    let rgb = [i, (i + 1) & 0xFFFF, (i + 2) & 0xFFFF].map(|k| table.get(k).copied());
    match rgb {
        [Some(r), Some(g), Some(b)] => r < 0x10 && g < 0x10 && b < 0x10,
        _ => {
            crate::unported("a star's test past the sky's colours' table (+22CFF: DS:43C0's block on)");
            false
        }
    }
}
