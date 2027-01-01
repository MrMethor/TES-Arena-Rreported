//! The 3D view (M6, Rrecreate D107): the original's renderer, ported function by function as `rrc compare`
//! names them (`notes/view.md`). It draws into an off-screen buffer of the whole screen, as the original does
//! (its segment at DS:A900), which `+0A7B4` copies the view's rectangle of to the screen.
//!
//! What it draws from that the simulation doesn't keep (the textures and the light tables in the EMS page
//! frame, DS:9030's segment) is the presentation's, loaded from the game's files.

use crate::finer::{self, Finer, Seen};
use crate::textures::TABLES;

/// The screen's width: a row of the buffer, and the step between a column's pixels.
pub const WIDTH: usize = 320;

/// The near plane's depth, which `+0B049` clips a quad at.
const NEAR: i16 = 2;

/// A wall quad as the camera sees it (`+0AC13`'s record after the rotation): four vertices (lateral, z,
/// depth), the top's two (v0, v1) and the bottom's (v2 under v1, v3 under v0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quad {
    pub v: [(i16, i16, i16); 4],
}

/// The part of the texture a face shows (DS:BAFC, BAFE: its span and first column, 1000h the whole).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Span {
    pub span: u16,
    pub first: u16,
}

/// `+0E045` (to depth 2) and `+0B145`: where the segment from `a` to `b` (lateral, depth) meets the near
/// plane, its lateral at least 35 either side (16-bit signed; a segment along the plane divides by 20). `units` to a
/// unit of the map, 1 the original's (`Finer`).
fn intersect(a: (i16, i16), b: (i16, i16), units: i16) -> (i16, i16) {
    let near = NEAR * units;
    let along = i32::from(b.0.wrapping_sub(a.0)) * i32::from(near.wrapping_sub(a.1));
    let mut across = b.1.wrapping_sub(a.1);
    if across == 0 {
        across = 20 * units;
    }
    let mut lateral = ((along / i32::from(across)) as i16).wrapping_add(a.0);
    if lateral < 0 {
        if lateral >= -35 * units {
            lateral = -35 * units;
        }
    } else if lateral <= 35 * units {
        lateral = 35 * units;
    }
    (lateral, near)
}

impl Quad {
    /// Its top edge's length as the clip measures it: the longer of the laterals' and the depths'
    /// differences.
    fn length(&self) -> u16 {
        let (a, b) = (self.v[0], self.v[1]);
        a.0.wrapping_sub(b.0)
            .unsigned_abs()
            .max(a.2.wrapping_sub(b.2).unsigned_abs())
    }

    /// `+0B049`: the quad clipped to the near plane (depth 2), and the part of the texture left: all of it
    /// in front of the plane; a corner behind it moved onto it, the texture cut in proportion (from its
    /// end if the first corner moved); none with both behind. `units` to a unit of the map.
    pub fn clip(&mut self, units: i16) -> Option<Span> {
        let near = NEAR * units;
        let (d0, d1) = (self.v[0].2, self.v[1].2);
        if d0 >= near && d1 >= near {
            return Some(Span {
                span: 0x1000,
                first: 0,
            });
        }
        let before = self.length();
        let part = |q: &Quad| ((((u32::from(q.length())) << 6) / u32::from(before)) as u16) << 6;
        if d1 > near {
            let (lateral, depth) = intersect((self.v[1].0, d1), (self.v[0].0, d0), units);
            (self.v[0].0, self.v[0].2, self.v[3].0, self.v[3].2) = (lateral, depth, lateral, depth);
            let span = part(self);
            Some(Span {
                span,
                first: 0x1000u16.wrapping_sub(span),
            })
        } else if d0 > near {
            let (lateral, depth) = intersect((self.v[0].0, d0), (self.v[1].0, d1), units);
            (self.v[1].0, self.v[1].2, self.v[2].0, self.v[2].2) = (lateral, depth, lateral, depth);
            Some(Span {
                span: part(self),
                first: 0,
            })
        } else {
            None
        }
    }
}

/// The view's rectangle (`clip_rect`, DS:A914): left, top, right, bottom, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

/// A texture's segment as the column drawer reads it (DS:9030's): the texels, a column's after another, and
/// the light tables, 256 bytes each, at their offsets in it.
pub struct Segment<'a> {
    pub bytes: &'a [u8],
}

impl Segment<'_> {
    fn at(&self, offset: u16) -> u8 {
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

/// What the column drawer keeps between columns: the light table it swaps with the column's each row
/// (DS:BAE8), so a column's last swap carries into the next column (a dither of two light levels).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dither {
    pub other: u16,
}

/// A column to draw (`+0B835`'s registers): x; the rows `top` to `bottom` (the face's, before the clip);
/// the texel it starts at (SI, the column's offset in the texture past `column`, CS:AAA0); the light table
/// (DX, an offset in the segment); the texture's height in texels (CS:AA9E).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub x: i16,
    pub top: i16,
    pub bottom: i16,
    pub start: u16,
    pub column: u16,
    pub light: u16,
    pub height: u16,
    /// DS:BB04: the texture repeated so many times over the column's rows (`+0B96E`), 0 none (`+0B835`).
    pub repeat: u16,
}

/// How a column is drawn: colour 0 left out (DS:BA7F), unlit (`world_flags` & 8000h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drawing {
    pub transparent: bool,
    pub unlit: bool,
}

/// `+0B835`: a wall's column into `buffer`, its texels stretched over its rows (16.16 fixed point: the
/// texture's height over the column's), clipped to `clip`'s rows, each through a light table, the column's
/// and `dither.other` swapped row by row, the first by the parity of x xor the first row. Done (CF) when the
/// column has no rows; clipped away, not done.
pub fn column(
    buffer: &mut [u8],
    texture: &Segment,
    c: &Column,
    clip: &Clip,
    how: Drawing,
    dither: &mut Dither,
) -> bool {
    let rows = c.bottom.wrapping_sub(c.top) as u16;
    if rows == 0 {
        return true;
    }
    if c.repeat != 0 {
        return tiled_column(buffer, texture, c, clip, how, dither, rows);
    }
    let step = ((u32::from(c.height) << 16) / u32::from(rows)) as u32;
    let mut v = u32::from(c.start) << 16;
    let mut top = c.top;
    if top < clip.top {
        let skipped = clip.top.wrapping_sub(top) as u16;
        v = v.wrapping_add(step.wrapping_mul(u32::from(skipped)));
        top = clip.top;
    }
    let bottom = if c.bottom > clip.bottom {
        clip.bottom
    } else {
        c.bottom
    };
    let count = bottom.wrapping_sub(top);
    if count <= 0 {
        return false;
    }
    crate::work::count(crate::work::Kind::Column, 1);
    crate::work::count(crate::work::Kind::WallPixel, count as usize);
    let mut light = c.light;
    if (c.x ^ top) & 1 != 0 {
        std::mem::swap(&mut light, &mut dither.other);
    }
    let mut at = (c.x as u16).wrapping_add((top as u16).wrapping_mul(WIDTH as u16));
    v = v.wrapping_add(u32::from(c.column) << 16);
    for _ in 0..count {
        let texel = texture.at((v >> 16) as u16);
        if !(how.transparent && texel == 0) {
            let colour = if how.unlit {
                texel
            } else {
                texture.at(light.wrapping_add(u16::from(texel)))
            };
            if let Some(p) = buffer.get_mut(usize::from(at)) {
                *p = colour;
            }
        }
        if !how.unlit {
            std::mem::swap(&mut light, &mut dither.other);
        }
        v = v.wrapping_add(step);
        at = at.wrapping_add(WIDTH as u16);
    }
    false
}

/// `+0B96E` (`+0AB37`'s with DS:BB04 set): as `column`, the texture's height times the repeats (a 16-bit product)
/// over the column's rows, from the texture's first row at the face's top, each row's texel the row & (height - 1)
/// from the column's offset (SI, without CS:AAA0), the light tables taken relative to it (BX, DS:BAE6 and BAE8 less
/// SI: the same tables while SI is a multiple of 16, as a texture's columns are).
fn tiled_column(
    buffer: &mut [u8],
    texture: &Segment,
    c: &Column,
    clip: &Clip,
    how: Drawing,
    dither: &mut Dither,
    rows: u16,
) -> bool {
    let product = c.height.wrapping_mul(c.repeat);
    let step = (u32::from(product) << 16) / u32::from(rows);
    let mut frac = 0u32;
    let mut top = c.top;
    if top < clip.top {
        frac = step.wrapping_mul(u32::from(clip.top.wrapping_sub(top) as u16));
        top = clip.top;
    }
    let bottom = c.bottom.min(clip.bottom);
    let count = bottom.wrapping_sub(top);
    if count <= 0 {
        return false;
    }
    crate::work::count(crate::work::Kind::Column, 1);
    crate::work::count(crate::work::Kind::WallPixel, count as usize);
    let mut light = c.light;
    if (c.x ^ top) & 1 != 0 {
        std::mem::swap(&mut light, &mut dither.other);
    }
    let mask = c.height.wrapping_sub(1);
    let mut at = (c.x as u16).wrapping_add((top as u16).wrapping_mul(WIDTH as u16));
    for _ in 0..count {
        let texel = texture.at(c.start.wrapping_add(((frac >> 16) as u16) & mask));
        if !(how.transparent && texel == 0) {
            let colour = if how.unlit { texel } else { texture.at(light.wrapping_add(u16::from(texel))) };
            if let Some(p) = buffer.get_mut(usize::from(at)) {
                *p = colour;
            }
        }
        if !how.unlit {
            std::mem::swap(&mut light, &mut dither.other);
        }
        frac = frac.wrapping_add(step);
        at = at.wrapping_add(WIDTH as u16);
    }
    false
}

/// A wall's face as `+0AB37` gets it: its corners (the top edge from 0 to 1, the bottom edge's rows from 3
/// to 2), the texture's offset (+10h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Face {
    pub corners: [(i16, i16); 4],
    pub texture: u16,
}

/// What `+0AFD6` sets up and `+0AE59` steps through, a column at a time: the step (DS:BAEC) and how many
/// (BAEE, BAF0), the edges (DS:CD08..CD12), x-major (`world_flags` & 2), the last x (BB00), the light's
/// level and its step (8.8: A85E, A860), the texture columns' span and first (BAFC, BAFE), the light tables'
/// offset (BAF4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stepper {
    pub step: u16,
    pub steps: u16,
    pub x0: i16,
    pub dx: i16,
    pub top0: i16,
    pub dtop: i16,
    pub bottom0: i16,
    pub dbottom: i16,
    pub x_major: bool,
    pub last_x: i16,
    pub light: u16,
    pub light_step: u16,
    pub span: u16,
    pub first: u16,
    pub tables: u16,
}

/// What a step gives: a column to draw (x, its rows, the texture column's offset, the light table), or one
/// to draw dark (`+0B7DC`, at the next-to-last level).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Column {
        x: i16,
        top: i16,
        bottom: i16,
        texture_column: u16,
        light: u16,
    },
    Dark {
        x: i16,
        top: i16,
        bottom: i16,
    },
}

impl Stepper {
    /// `+0AFD6`: a face's edges, its steps the longer of its top edge's width and rise; the light's step
    /// `span` (DX) over them. None: no steps.
    pub fn new(face: &Face, span: i16) -> Option<(Stepper, i16)> {
        let [(x0, top0), (x1, top1), (_, bottom1), (_, bottom0)] = face.corners;
        let (dx, dtop) = (x1.wrapping_sub(x0), top1.wrapping_sub(top0));
        let (ax, ay) = (dx.unsigned_abs(), dtop.unsigned_abs());
        let x_major = ax >= ay;
        let steps = ax.max(ay);
        let mut s = Stepper {
            steps,
            x0,
            dx,
            top0,
            dtop,
            bottom0,
            dbottom: bottom1.wrapping_sub(bottom0),
            x_major,
            last_x: 0x8AD0u16 as i16,
            ..Stepper::default()
        };
        if steps == 0 {
            return None;
        }
        s.light_step = ((i32::from(span) << 8) / i32::from(steps as i16)) as u16;
        Some((s, span))
    }

    /// `+0AE59`: the next column of the face, or none when it is done. Columns at an x already drawn, or out
    /// of `clip`'s columns, are passed over (the light moves on past the latter only); from level 14 on, too.
    pub fn next(&mut self, clip: &Clip, unlit: bool, transparent: bool) -> Option<Step> {
        loop {
            let i = self.step;
            if i > self.steps {
                return None;
            }
            self.step = i.wrapping_add(1);
            let mut column = ((u32::from(i) << 6) / u32::from(self.steps)) as u16;
            column = column.wrapping_mul(self.span >> 6) & 0xFC0;
            column = column.wrapping_add(self.first);
            if column >= 0x1000 {
                column = 0xFC0;
            }
            let t = ((u32::from(i) << 12) / u32::from(self.steps)) as i32;
            let along = |delta: i16| ((t * i32::from(delta)) >> 12) as i16;
            let signed = |delta: i16| {
                if delta < 0 {
                    (i as i16).wrapping_neg()
                } else {
                    i as i16
                }
            };
            let x = self.x0.wrapping_add(if self.x_major {
                signed(self.dx)
            } else {
                along(self.dx)
            });
            if x == self.last_x {
                continue;
            }
            self.last_x = x;
            if x < clip.left || x > clip.right {
                self.light = self.light.wrapping_add(self.light_step);
                continue;
            }
            let top = self.top0.wrapping_add(if self.x_major {
                along(self.dtop)
            } else {
                signed(self.dtop)
            });
            let bottom = along(self.dbottom).wrapping_add(self.bottom0);
            if unlit {
                return Some(Step::Column {
                    x,
                    top,
                    bottom,
                    texture_column: column,
                    light: 0,
                });
            }
            self.light = self.light.wrapping_add(self.light_step);
            let level = self.light >> 8;
            if level >= 14 {
                continue;
            }
            if level >= 13 && !transparent {
                return Some(Step::Dark { x, top, bottom });
            }
            return Some(Step::Column {
                x,
                top,
                bottom,
                texture_column: column,
                light: (level << 8).wrapping_add(self.tables),
            });
        }
    }
}

/// `+093BC`: (x, y), relative to the camera, as it sees them at `angle` (0 to 511): lateral and depth. The
/// sine table (ACD.EXE+46A3C, 640 words) gives the angle's sine and, a quarter turn on, its cosine; x and y
/// are doubled (16-bit), and each product's high word kept.
pub fn rotate(sines: &[i16], angle: u16, x: i16, y: i16) -> (i16, i16) {
    let a = usize::from(angle);
    let (sin, cos) = (sines[a], sines[a + 128]);
    let (x, y) = (x.wrapping_mul(2), y.wrapping_mul(2));
    let high = |a: i16, b: i16| ((i32::from(a) * i32::from(b)) >> 16) as i16;
    // `neg` of -8000h overflows, and the code makes it 7FFFh.
    let minus_sin = if sin == i16::MIN { i16::MAX } else { -sin };
    (
        high(x, cos).wrapping_add(high(y, minus_sin)),
        high(x, sin).wrapping_add(high(y, cos)),
    )
}

/// `+0B7A9`: which side of a face's midpoint a light at (x, y) is (CH C0h if its x is at or past the
/// midpoint's, else 40h; CL 0 if its y is, else 80h), matching the face's direction (0 to 3, × 40h): behind it.
fn faces(x: i16, y: i16, from: (i16, i16), direction: u8) -> bool {
    let ch: u8 = if x.wrapping_sub(from.0) < 0 {
        0x40
    } else {
        0xC0
    };
    let cl: u8 = if y.wrapping_sub(from.1) < 0 { 0x80 } else { 0 };
    ch == direction || cl == direction
}

/// `+0AE0D`: which side of the camera a face's midpoint (x, y) is, the other way round from `+0B7A9` (CH 40h
/// if its x is at or past the camera's, else C0h; CL 80h if its y is, else 0), matching the face's
/// direction: turned away.
fn turned_away(x: i16, y: i16, camera: (i16, i16), direction: u8) -> bool {
    let ch: u8 = if x.wrapping_sub(camera.0) < 0 {
        0xC0
    } else {
        0x40
    };
    let cl: u8 = if y.wrapping_sub(camera.1) < 0 {
        0
    } else {
        0x80
    };
    ch == direction || cl == direction
}

/// A quad's midpoint, as the code takes it ((a + b) >> 1, 16-bit).
fn midpoint(a: i16, b: i16) -> i16 {
    ((a as u16).wrapping_add(b as u16) >> 1) as i16
}

/// The level's lights and how they light a face (`+0B649` and below): the lights (x, y, radius) at DS:C3DE
/// and at DS:BBCC, the levels C8E7 (the most), C8E9 (one reaching it), C8EB (out of range), how much dimmer a
/// light behind a face is (DS:BB02: 8, 2 with `world_flags` & 4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lights {
    pub near: Vec<(i16, i16, u16)>,
    pub more: Vec<(i16, i16, u16)>,
    pub most: u16,
    pub reaching: u16,
    pub dark: u16,
    pub behind: u16,
}

impl Lights {
    /// `+0B777`: a light's level at `distance` within `radius`: 0 within half of it, else past it by steps
    /// of (half / 13, at least 1), from 1; dark beyond the radius or at the most.
    fn level(&self, distance: u16, radius: u16) -> u16 {
        if distance > radius {
            return self.dark;
        }
        let half = radius >> 1;
        let Some(past) = distance.checked_sub(half) else {
            return 0;
        };
        let step = (half / 13).max(1);
        let level = past / step + 1;
        if level >= self.most { self.dark } else { level }
    }

    /// `+0B720` over `lights`, their flags (behind the face) in turn: the least level, carried in `least`
    /// (DS:BAFA); returned, or C8E9 if it reaches the most.
    fn least(
        &self,
        lights: &[(i16, i16, u16)],
        behind: &[bool],
        x: i16,
        y: i16,
        least: &mut u16,
    ) -> u16 {
        crate::work::count(crate::work::Kind::WallLight, lights.len());
        for (&(lx, ly, radius), &back) in lights.iter().zip(behind) {
            let (dx, dy) = (
                x.wrapping_sub(lx).unsigned_abs(),
                y.wrapping_sub(ly).unsigned_abs(),
            );
            let (small, large) = if dx <= dy { (dx, dy) } else { (dy, dx) };
            let mut level = self.level((small >> 2).wrapping_add(large), radius);
            if back {
                level = level.wrapping_add(self.behind);
                if level >= self.most {
                    level = self.reaching;
                }
            }
            if *least > level {
                *least = level;
            }
        }
        if *least >= self.most {
            self.reaching
        } else {
            *least
        }
    }

    /// `+0B6EB`: the light at a point, the least over both lists (`+0B720`, the least carried from the first
    /// to the second, from 14).
    fn at(&self, flags: &[bool], x: i16, y: i16) -> u16 {
        let mut least = 14;
        let (near, more) = flags.split_at(self.near.len().min(flags.len()));
        let first = self.least(&self.near, near, x, y, &mut least);
        if self.more.is_empty() {
            return first;
        }
        first.min(self.least(&self.more, more, x, y, &mut least))
    }

    /// `+0B6EB` with no light behind (DS:C997 cleared): the light at a point, as a flat takes it (+0C861).
    pub fn plain(&self, x: i16, y: i16) -> u16 {
        self.at(&vec![false; self.near.len() + self.more.len()], x, y)
    }

    /// `+0B649` (its usual path): a face's light from its world corners (x0, y0) and (x1, y1) and its
    /// direction (DS:CCF8): the first corner's level (8.8) and the span to the second's. The lights behind it
    /// (`+0B6AB`, `+0B7A9`) are dimmer; with no direction (-1) or `no_sides` (DS:CB37 = 0Dh), none is.
    pub fn face(&self, corners: [(i16, i16); 2], direction: i16, no_sides: bool) -> (u16, i16) {
        let middle = (
            midpoint(corners[0].0, corners[1].0),
            midpoint(corners[0].1, corners[1].1),
        );
        let side = ((direction as u8) << 6) as u8;
        let behind = |&(x, y, _): &(i16, i16, u16)| {
            direction != -1 && !no_sides && faces(x, y, middle, side)
        };
        let flags: Vec<bool> = self.near.iter().chain(&self.more).map(behind).collect();
        let first = self.at(&flags, corners[0].0, corners[0].1);
        let second = self.at(&flags, corners[1].0, corners[1].1);
        (first << 8, second.wrapping_sub(first) as i16)
    }
}

/// How the view projects: the horizontal and vertical focal lengths (DS:CCF4, CCF6), the view's centre
/// column (DS:C3D6), the horizon's row (DS:C3D8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Projection {
    pub focal_x: i16,
    pub focal_y: i16,
    pub centre: i16,
    pub horizon: i16,
}

impl Projection {
    /// `+0E032`: a top and a bottom height at `depth`, as rows from the horizon (16-bit signed, as `imul`
    /// and `idiv` give them).
    pub fn heights(&self, top: i16, bottom: i16, depth: i16) -> (i16, i16) {
        let scale =
            |h: i16, focal: i16| ((i32::from(h) * i32::from(focal)) / i32::from(depth)) as i16;
        (scale(top, self.focal_x), scale(bottom, self.focal_y))
    }

    /// `+0E032` for a size: what is `width` wide and `height` high at `depth`, `units` of it to a unit of the map.
    fn size(&self, width: u16, height: u16, depth: i16, units: i16) -> (i16, i16) {
        let scale = |v: u16, focal: i16| {
            ((i32::from(v as i16) * i32::from(focal) * i32::from(units)) / i32::from(depth)) as i16
        };
        (scale(width, self.focal_x), scale(height, self.focal_y))
    }

    /// `+0ADD4`: a corner (lateral, z, depth) on the screen; none beyond 3500 either side. At the near
    /// plane (depth 30) a lateral within 30 is pushed out to 30 (-30 on the left). `units` to a unit of the map.
    pub fn corner(&self, lateral: i16, z: i16, depth: i16, units: i16) -> Option<(i16, i16)> {
        let mut lateral = lateral;
        if lateral >= 0 {
            if i32::from(lateral) >= 0xDAC * i32::from(units) {
                return None;
            }
            if depth == 30 * units && lateral <= 30 * units {
                lateral = 30 * units;
            }
        } else {
            if i32::from(lateral) < -3500 * i32::from(units) {
                return None;
            }
            if depth == 30 * units && lateral >= -30 * units {
                lateral = -30 * units;
            }
        }
        let (x, y) = self.heights(lateral, z, depth);
        Some((x.wrapping_add(self.centre), y.wrapping_add(self.horizon)))
    }
}

/// How a column's texture is placed (CS:AA9E, AAA0): its height in texels, and the row it starts at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Placing {
    pub height: u16,
    pub row: u16,
    /// DS:BB04: the texture repeated so many times up the face (a second layer's wall, `+0B96E`), 0 none.
    pub repeat: u16,
}

/// The light along a face: its level (8.8, A85E) and how far it goes over the face (BA98), the dither's
/// second level past it (BA86), the light tables' offset (BAF4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Light {
    pub level: u16,
    pub span: i16,
    pub dither: u16,
    pub tables: u16,
}

impl Light {
    /// The table at `level` (8.8), its level at most 13.
    fn table(&self, level: u16) -> u16 {
        (level & 0xFF00).min(0x0D00).wrapping_add(self.tables)
    }
}

/// A near face as `+0BBB6` places it: its corners' columns ([si], [si+4]), its texture's offset ([si+10h]),
/// its texture columns (BAFC, 64 a column), its first's lateral position and depth (BAC4, BAC6) and their
/// steps over the face (BAB8, BABA), its first texture column's offset and the step (BAAC, BAAE), its top's
/// and bottom's heights (BA9C, BA9E).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NearFace {
    pub left: i16,
    pub right: i16,
    pub texture: u16,
    pub span: u16,
    pub lateral: i16,
    pub lateral_step: i16,
    pub depth: i16,
    pub depth_step: i16,
    pub first: u16,
    pub column_step: u16,
    pub top: i16,
    pub bottom: i16,
    /// How many of its laterals, depths and heights make a unit of the map (`Finer`; 0 as 1, the original's).
    pub units: i16,
}

/// The entries of the table `+0BBB6` builds (DS:92A0, `collision_grid`'s bytes reused; `move_player`
/// rebuilds the grid later in the pass): each screen column's texture column, from the face's first placed
/// column; DS:929E before it 0, the rest FFFFh.
const TABLE: usize = 398;

/// An entry of the table set (`at` from the first placed column), and those before it still empty.
fn place(table: &mut [u16; TABLE + 1], at: i16, value: u16) {
    let mut i = at as usize + 1;
    if i >= table.len() {
        return;
    }
    table[i] = value;
    while table[i - 1] == 0xFFFF {
        i -= 1;
        table[i] = value;
    }
}

/// `+0BBB6`: a near face, perspective-correct. Its texture columns are placed on the screen by their
/// lateral position over their depth (30 nearer); each screen column gets the texture column placed at it
/// or the next, a table of them from the first placed (or the clip's left); the top and the bottom go from
/// the first placed column's depth to the last's (10.6, each a step in before the first column), the light
/// from `light.level` over the columns, two levels dithered. `kept` is the first placed column's depth
/// (DS:BAAA), which a face with none placed takes from the last.
#[allow(clippy::too_many_arguments)]
pub fn near_face(
    buffer: &mut [u8],
    texture: &Segment,
    face: &NearFace,
    p: &Projection,
    clip: &Clip,
    placing: Placing,
    how: Drawing,
    light: &mut Light,
    dither: &mut Dither,
    kept: &mut i16,
) {
    let columns = face.span >> 6;
    if columns == 0 || (columns as i16) <= 0 {
        return;
    }
    let mut table = [0xFFFFu16; TABLE + 1];
    table[0] = 0;
    let units = face.units.max(1);
    // The quotient's low word, which holds a cell's length in whole units and not in parts of them.
    let fixed = |v: i16| -> i32 {
        let step = (i32::from(v) << 12) / i32::from(columns as i16);
        if units == 1 { i32::from(step as i16) } else { step }
    };
    let (lateral_step, depth_step) = (fixed(face.lateral_step), fixed(face.depth_step));
    let mut lateral = i32::from(face.lateral) << 12;
    let mut depth = i32::from(face.depth.wrapping_add(30 * units)) << 12;
    let mut di = face.first;
    let mut start = face.left;
    let mut placed = false;
    // DS:BAAA: set by the first column placed; none placed, the last near face's.
    let mut near_depth = kept.saturating_mul(units);
    let mut length = 0i16;
    let mut past_right = false;
    for _ in 0..=columns {
        let (l, d) = ((lateral >> 12) as i16, (depth >> 12) as i16);
        let x =
            (((i32::from(l) * i32::from(p.focal_x)) / i32::from(d)) as i16).wrapping_add(p.centre);
        if x > clip.right {
            past_right = true;
            break;
        }
        if x >= clip.left {
            if !placed {
                start = if start < clip.left { clip.left } else { x };
                near_depth = d;
                placed = true;
            }
            let at = x.wrapping_sub(start);
            if at >= 0 {
                length = at;
                place(&mut table, at, di);
            }
        }
        lateral = lateral.wrapping_add(lateral_step);
        depth = depth.wrapping_add(depth_step);
        di = di.wrapping_add(face.column_step);
    }
    if past_right {
        let at = clip.right.wrapping_sub(start);
        if at > 0 {
            length = at.wrapping_add(2);
            place(&mut table, length, di);
        }
    } else {
        if start < clip.left {
            start = clip.left;
        }
        let at = face.right.wrapping_sub(start);
        if at > 0 {
            length = at;
            place(&mut table, at, di.wrapping_sub(face.column_step));
        }
    }
    if length <= 0 {
        return;
    }
    // The edges at the first placed column's depth and at the last's.
    *kept = near_depth / units;
    let (t0, b0) = p.heights(face.top, face.bottom, near_depth);
    let (top0, bottom0) = (t0.wrapping_add(p.horizon), b0.wrapping_add(p.horizon));
    let (t1, b1) = p.heights(face.top, face.bottom, (depth >> 12) as i16);
    let divisor = if (length as u16) > 1 { length } else { 2 };
    let slope = |a: i16, b: i16| {
        ((i32::from(b.wrapping_add(p.horizon).wrapping_sub(a)) << 6) / i32::from(divisor)) as i16
    };
    let (top_step, bottom_step) = (slope(top0, t1), slope(bottom0, b1));
    let light_step = if how.unlit {
        0
    } else {
        ((i32::from(light.span) << 8) / i32::from(length.wrapping_add(2))) as u16
    };
    let mut count = length;
    let over = count.wrapping_add(start).wrapping_sub(clip.right);
    if over > 0 {
        count = count.wrapping_sub(over).wrapping_add(1);
    }
    let mut table_light = light.table(light.level);
    dither.other = light.table(light.level.wrapping_add(light.dither));
    let (mut top_acc, mut bottom_acc) = (0i16, 0i16);
    let mut x = start;
    for i in 0..count.max(0) as usize {
        top_acc = top_acc.wrapping_add(top_step);
        bottom_acc = bottom_acc.wrapping_add(bottom_step);
        let mut texture_column = table.get(i + 1).copied().unwrap_or(0xFFFF);
        if texture_column >= 0x1000 {
            texture_column = 0xFC0;
        }
        let c = Column {
            x,
            top: top0.wrapping_add(top_acc >> 6),
            bottom: bottom0.wrapping_add(bottom_acc >> 6),
            start: texture_column.wrapping_add(face.texture),
            column: placing.row,
            light: table_light,
            height: placing.height,
            repeat: placing.repeat,
        };
        column(buffer, texture, &c, clip, how, dither);
        if !how.unlit {
            light.level = light.level.wrapping_add(light_step);
            table_light = light.table(light.level);
            dither.other = light.table(light.level.wrapping_add(light.dither));
        }
        x = x.wrapping_add(1);
    }
}

/// `+0B7DC`: a column too dark to see, `x`'s rows from `top` to `bottom` (inclusive, clipped) in `colour`
/// (DS:C3C6).
pub fn dark_column(buffer: &mut [u8], x: i16, top: i16, bottom: i16, clip: &Clip, colour: u8) {
    if bottom <= clip.top || top >= clip.bottom {
        return;
    }
    let (top, bottom) = (top.max(clip.top), bottom.min(clip.bottom));
    for y in top..=bottom {
        if let Some(p) = buffer.get_mut(y as usize * WIDTH + x as usize) {
            *p = colour;
        }
    }
}

/// A wall quad in the world as `+0AC13` gets it (DI): its first and second corners' x and y, its top's and
/// bottom's z.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorldQuad {
    pub x0: i16,
    pub y0: i16,
    pub x1: i16,
    pub y1: i16,
    pub top: i16,
    pub bottom: i16,
}

/// The camera: `moved_position` (x, z, y) and `player_angle`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    pub x: i16,
    pub z: i16,
    pub y: i16,
    pub angle: u16,
}

/// A wall ready for `+0B210`: its screen face (corners; its texture's offset in its EMS page), the page
/// (DS:BAF2), the part of the texture (BAFC, BAFE), the near face's placement (BAC4..BAAE, BA9C, BA9E), the
/// light (A85E and the span; none unlit).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wall {
    pub face: Face,
    pub page: u16,
    pub span: Span,
    pub near: NearFace,
    pub light: Option<(u16, i16)>,
}

/// What `+0AC13` sees the world through: the camera, the sine table, the projection and the clip, the
/// lights, the face's direction (DS:CCF8), DS:CB37 = 0Dh (no sides), `world_flags` & 4 (BB02 = 2) and &
/// 8000h (unlit), the textures' first EMS page (DS:C8F0), and a light given once (DS:CB59 bit 0, CB5A).
pub struct Eye<'a> {
    pub camera: Camera,
    /// Where it is between whole units, for a picture between two passes: none in the game's own.
    pub finer: Option<Finer>,
    pub sines: &'a [i16],
    pub projection: Projection,
    pub clip: Clip,
    pub lights: Lights,
    pub direction: i16,
    pub no_sides: bool,
    pub unlit: bool,
    pub pages: u16,
    pub given_light: Option<u8>,
}

impl Eye<'_> {
    /// Points of the map as the camera sees them, (lateral, depth) each, and heights from it: in whole units as `+093BC`
    /// makes them, or finer.
    fn seen<const N: usize, const M: usize>(
        &self,
        points: [(i16, i16); N],
        heights: [i16; M],
        far: f64,
    ) -> Seen<N, M> {
        if let Some(finer) = &self.finer {
            return finer.seen(points, heights, far);
        }
        let c = self.camera;
        let at = points.map(|(x, y)| rotate(self.sines, c.angle, x.wrapping_sub(c.x), y.wrapping_sub(c.y)));
        Seen { at, heights: heights.map(|z| z.wrapping_add(c.z)), units: 1 }
    }

    /// A listed record's place and height, as [`Eye::seen`].
    fn seen_within(&self, (x, z, y): (i16, i16, i16), within: [f64; 3]) -> Seen<1, 1> {
        match &self.finer {
            Some(f) => Finer { x: f.x - within[0], z: f.z + within[1], y: f.y - within[2], ..*f }.seen([(x, y)], [z], finer::FAR),
            None => self.seen([(x, y)], [z], finer::FAR),
        }
    }

    /// `+0AC13`: a world quad as the screen face it makes, with texture `texture`: none if it is turned
    /// away (`+0AE0D`), behind the near plane (`+0B049`), beyond the sides (`+0ADD4`), above the view, or
    /// edge on.
    pub fn wall(&mut self, q: &WorldQuad, texture: u16) -> Option<Wall> {
        crate::work::count(crate::work::Kind::Side, 1);
        let c = self.camera;
        let middle = (midpoint(q.x0, q.x1), midpoint(q.y0, q.y1));
        if self.direction > -1
            && !self.no_sides
            && turned_away(
                middle.0,
                middle.1,
                (c.x, c.y),
                ((self.direction as u8) << 6) as u8,
            )
        {
            return None;
        }
        // Each corner from the camera, turned with it, 30 nearer.
        let seen = self.seen([(q.x0, q.y0), (q.x1, q.y1)], [q.top, q.bottom], finer::FAR);
        let units = seen.units;
        let [top, bottom] = seen.heights;
        let [(l0, d0), (l1, d1)] = seen.at.map(|(lateral, depth)| (lateral, depth.wrapping_sub(30 * units)));
        let mut quad = Quad {
            v: [
                (l0, top, d0),
                (l1, top, d1),
                (l1, bottom, d1),
                (l0, bottom, d0),
            ],
        };
        let span = quad.clip(units)?;
        let p = self.projection;
        let (x0, top0) = p.corner(quad.v[0].0, quad.v[0].1, quad.v[0].2.wrapping_add(30 * units), units)?;
        let (x1, top1) = p.corner(quad.v[1].0, quad.v[1].1, quad.v[1].2.wrapping_add(30 * units), units)?;
        let low = |v: (i16, i16, i16)| {
            (((i32::from(v.1) * i32::from(p.focal_y)) / i32::from(v.2.wrapping_add(30 * units))) as i16)
                .wrapping_add(p.horizon)
        };
        let (bottom1, bottom0) = (low(quad.v[2]), low(quad.v[3]));
        if bottom1 <= self.clip.top && bottom0 <= self.clip.top {
            return None;
        }
        // The texture from the first corner, or from the second (backwards) where the face runs right to left.
        let (from, to, first, column_step) = match x0.cmp(&x1) {
            std::cmp::Ordering::Less => (quad.v[0], quad.v[1], span.first, 0x40u16),
            std::cmp::Ordering::Greater => (quad.v[1], quad.v[0], 0x1000, 0xFFC0),
            std::cmp::Ordering::Equal => return None,
        };
        let page = texture / 15 + self.pages;
        let offset = (texture % 15).wrapping_mul(0x1000);
        let face = Face {
            corners: [(x0, top0), (x1, top1), (x1, bottom1), (x0, bottom0)],
            texture: offset,
        };
        let near = NearFace {
            left: x0,
            right: x1,
            texture: offset,
            span: span.span,
            lateral: from.0,
            lateral_step: to.0.wrapping_sub(from.0),
            depth: from.2,
            depth_step: to.2.wrapping_sub(from.2),
            first,
            column_step,
            top: quad.v[0].1,
            bottom: quad.v[2].1,
            units,
        };
        let light = if self.unlit {
            None
        } else if let Some(level) = self.given_light.take() {
            Some((u16::from(level) << 8, 0))
        } else {
            Some(
                self.lights
                    .face([(q.x0, q.y0), (q.x1, q.y1)], self.direction, self.no_sides),
            )
        };
        Some(Wall {
            face,
            page,
            span,
            near,
            light,
        })
    }
}

/// Where faces are drawn, as they come (DS:BA80 set; the list `+0B210` keeps them in otherwise, drawn by
/// `+0B358` after `+0B4F5` takes out those nearer faces hide, isn't ported): the off-screen buffer, the
/// textures' pages (from DS:C8F0's), the clip and the projection, the colour of a column too dark to see
/// (DS:C3C6), the light's dither (DS:BA86), unlit (`world_flags` & 8000h).
pub struct Painter<'a> {
    pub buffer: &'a mut [u8],
    pub pages: &'a [Vec<u8>],
    pub clip: Clip,
    pub projection: Projection,
    pub dark: u8,
    pub dither: u16,
    pub unlit: bool,
    /// The near face's first placed column's depth (DS:BAAA), kept between faces and passes.
    pub near_depth: &'a mut i16,
    /// False for the step's walk, which only finds what the view does to the game.
    pub paint: bool,
    /// DS:BAEE and DS:BAF0: the last face's steps, the longer of its top edge's width and rise (`+0B01D`, `+0B020`),
    /// which `+0AFD6` writes for every face `+0AB37` draws, painted or not.
    pub last_steps: u16,
    /// DS:C8F0: the EMS context `pages`' first is.
    pub first_page: u16,
    /// DS:8FA8 / 4: the context the page frame holds, as the view mapped it last (`+05C8A`); none while it holds
    /// what the port doesn't keep (a flat's picture) or before the frame's view maps one.
    pub mapped: Option<u16>,
}

/// A door on its way as `+0AB37` draws it: its kind (DS:CB38: 1 sliding, 2 raising, 3 splitting), how far open
/// (DS:CCC4; here in texels, 8 a step), and the light tables' block (DS:CCC2's) copied after its texture.
#[derive(Clone, Copy)]
pub struct Opened<'a> {
    pub kind: u8,
    pub texels: u16,
    pub lights: &'a [u8],
}

/// A texture's bytes: 64 columns of 64 texels.
const TEXTURE_SIZE: usize = 0x1000;

/// `+0BAF3`: a door's texture (`from`, 64 columns of 64 texels) as DS:BA54's buffer gets it, open by `texels`, 8 a step: kind 1
/// slides it 8 columns a step, those it leaves 0; kind 2 raises each column 8 texels a step, the texels below 0;
/// kind 3 parts its halves 4 columns a step each way, 0 between them. Kind 1 writes 30h more zeros past the
/// texture, which the light tables' copy then writes over (+0ABCA): nothing reads them, the slip changes nothing.
pub fn opened_texture(from: &[u8], kind: u8, texels: u16) -> Vec<u8> {
    let at = |i: usize| from.get(i).copied().unwrap_or(0);
    let mut out = vec![0u8; TEXTURE_SIZE];
    match kind {
        1 => {
            let shift = (usize::from(texels) << 6).min(TEXTURE_SIZE);
            for (i, b) in out[..TEXTURE_SIZE - shift].iter_mut().enumerate() {
                *b = at(shift + i);
            }
        }
        2 => {
            let shift = usize::from(texels).min(64);
            for column in 0..64 {
                for row in 0..64 - shift {
                    out[column * 64 + row] = at(column * 64 + shift + row);
                }
            }
        }
        _ => {
            let shift = (usize::from(texels / 2) << 6).min(0x800);
            for i in 0..0x800 - shift {
                out[i] = at(shift + i);
                out[0x800 + shift + i] = at(0x800 + i);
            }
        }
    }
    out
}

/// DS:9032: the EMS contexts there are, which `+05C8A` maps (`+21F15` asks 20h, and `+05CCE` keeps that with 128
/// pages free, as Clockwork's EMS has them).
pub const EMS_CONTEXTS: u16 = 0x20;

impl<'a> Painter<'a> {
    /// `+05C8A`: context `bx` mapped into the page frame (DS:8FA8), unless it is past the contexts there are
    /// (DS:9032), when the frame keeps the one it held. What the frame then holds, if it is one of the level's
    /// texture pages (none for another context: a flat's picture, or one not known).
    fn map(&mut self, bx: u16) -> Option<&'a [u8]> {
        if bx < EMS_CONTEXTS {
            self.mapped = Some(bx);
        }
        let pages = self.pages;
        let page = self.mapped?.checked_sub(self.first_page)?;
        pages.get(usize::from(page)).map(Vec::as_slice)
    }

    /// `+0B210` and `+0AB37` (DS:BA82 clear): a wall's face, unless it is out of the clip's columns; within 500
    /// deep perspective-correct (`+0BBB6`), else a column at a time, a column with no rows ending it. A door on its
    /// way (`opened`) is drawn from the texture `+0BAF3` builds in DS:BA54's buffer, the light tables of DS:CCC2's
    /// block copied after it (+0ABBA) and read there (DS:BAF4 1000h), DS:9030 its segment for the face.
    pub fn wall(&mut self, wall: &Wall, transparent: bool, placing: Placing, opened: Option<Opened>) {
        // +0AD99: its page mapped once the face is made, before the clip's columns are tested; past the contexts
        // there are, the frame keeps the page it held (a texture past the level's).
        let page = self.map(wall.page);
        let (a, b) = (wall.face.corners[0].0, wall.face.corners[1].0);
        let (least, most) = if a <= b { (a, b) } else { (b, a) };
        if most <= self.clip.left || least >= self.clip.right {
            return;
        }
        // +0AB6F: `+0AFD6`'s steps, kept whatever follows.
        let [(x0, top0), (x1, top1), ..] = wall.face.corners;
        self.last_steps = x1.wrapping_sub(x0).unsigned_abs().max(top1.wrapping_sub(top0).unsigned_abs());
        if !self.paint {
            return;
        }
        let (level, span) = wall.light.unwrap_or((0, 0));
        let Some((mut s, _)) = Stepper::new(&wall.face, span) else {
            return;
        };
        let Some(page) = page else {
            crate::unported("a texture past the level's: the page frame holding what the port doesn't keep");
            return;
        };
        let (built, tables, wall) = match opened {
            Some(o) => {
                let from = page.get(usize::from(wall.face.texture)..).unwrap_or(&[]);
                let mut bytes = opened_texture(from, o.kind, o.texels);
                bytes.extend(o.lights.iter().copied().chain(std::iter::repeat(0)).take(TEXTURE_SIZE));
                // +0ABDD: the face's texture at the buffer's start.
                let mut w = *wall;
                (w.face.texture, w.near.texture) = (0, 0);
                (Some(bytes), TEXTURE_SIZE as u16, w)
            }
            None => (None, TABLES, *wall),
        };
        let wall = &wall;
        let texture = Segment {
            bytes: built.as_deref().unwrap_or(page),
        };
        let how = Drawing {
            transparent,
            unlit: self.unlit,
        };
        if wall.near.depth as u16 <= 500 * wall.near.units.max(1) as u16 {
            let mut light = Light {
                level,
                span,
                dither: self.dither,
                tables,
            };
            let mut dither = Dither::default();
            let p = (&self.projection, &self.clip);
            near_face(
                self.buffer,
                &texture,
                &wall.near,
                p.0,
                p.1,
                placing,
                how,
                &mut light,
                &mut dither,
                self.near_depth,
            );
            return;
        }
        (s.span, s.first, s.tables, s.light) = (wall.span.span, wall.span.first, tables, level);
        while let Some(step) = s.next(&self.clip, self.unlit, transparent) {
            match step {
                Step::Dark { x, top, bottom } => {
                    dark_column(self.buffer, x, top, bottom, &self.clip, self.dark)
                }
                Step::Column {
                    x,
                    top,
                    bottom,
                    texture_column,
                    light,
                } => {
                    let start = wall.face.texture.wrapping_add(texture_column);
                    let c = Column {
                        x,
                        top,
                        bottom,
                        start,
                        column: placing.row,
                        light,
                        height: placing.height,
                        repeat: placing.repeat,
                    };
                    let mut dither = Dither { other: light };
                    if column(self.buffer, &texture, &c, &self.clip, how, &mut dither) {
                        break;
                    }
                }
            }
        }
    }
}

/// `+078A8` with `+07A2B`'s rows: a picture of `size` (its width's low byte the step's), `bits` a pixel,
/// scaled to `on` (width, height) at `at` (left, top) in the buffer, by 8.8 steps of the picture over the
/// screen (none at 4 or less: nothing drawn), clipped to `clip` (its right and bottom drawn), its colour 0 left
/// out when `transparent`, from the right when `mirrored`, through `light` (a table) when lit. A row's source
/// is the step's integer byte, its rows (bits × width + 7) >> 3 bytes (a byte). With 8 bits a column's
/// source moves by the steps' integer parts (a jump of 128 or more backwards, as `add si, imm8` takes it);
/// with fewer, it is the step's integer byte (from the right, the width less 1 less it), its pixel the field
/// at its bit, the first the high bits (a big-endian word shifted), 0 left out before `light` maps it.
#[allow(clippy::too_many_arguments)]
pub fn sprite(
    buffer: &mut [u8],
    pixels: &[u8],
    size: (u16, u16),
    at: (i16, i16),
    on: (i16, i16),
    clip: &Clip,
    transparent: bool,
    mirrored: bool,
    light: Option<&[u8]>,
    bits: u8,
) {
    let put = |texel: u8, _under: u8| light.map_or(texel, |t| t.get(usize::from(texel)).copied().unwrap_or(0));
    sprite_put(buffer, pixels, size, at, on, clip, transparent, mirrored, bits, &put);
}

/// `sprite` through `+0953E`'s rows (`+09546` assembles them at DS:929E): each pixel drawn over what is under it
/// through `blend`, the light tables' block (DS:CCC2's, FS): the table of the pixel's value, at what is under it.
#[allow(clippy::too_many_arguments)]
pub fn sprite_blended(
    buffer: &mut [u8],
    pixels: &[u8],
    size: (u16, u16),
    at: (i16, i16),
    on: (i16, i16),
    clip: &Clip,
    mirrored: bool,
    blend: &[u8],
    bits: u8,
) {
    let put = |texel: u8, under: u8| {
        blend.get(usize::from(texel) << 8 | usize::from(under)).copied().unwrap_or_else(|| {
            crate::unported("a blended sprite's pixel past the light tables' block (+09546's FS)");
            under
        })
    };
    sprite_put(buffer, pixels, size, at, on, clip, true, mirrored, bits, &put);
}

#[allow(clippy::too_many_arguments)]
fn sprite_put(
    buffer: &mut [u8],
    pixels: &[u8],
    size: (u16, u16),
    at: (i16, i16),
    on: (i16, i16),
    clip: &Clip,
    transparent: bool,
    mirrored: bool,
    bits: u8,
    put: &dyn Fn(u8, u8) -> u8,
) {
    let (stride, rows_in) = (size.0 & 0xFF, size.1 & 0xFF);
    let row_bytes = ((u16::from(bits) * stride + 7) >> 3) & 0xFF;
    let ((mut left, mut top), (mut width, mut height)) = (at, on);
    if width <= 0 || height <= 0 {
        return;
    }
    let x_step = ((u32::from(stride) << 8) / u32::from(width as u16)) as u16;
    if x_step <= 4 {
        return;
    }
    let y_step = ((u32::from(rows_in) << 8) / u32::from(height as u16)) as u16;
    if y_step <= 4 {
        return;
    }
    let (mut x0, mut y0) = (0u16, 0u16);
    if top < clip.top {
        let d = clip.top.wrapping_sub(top);
        height = height.wrapping_sub(d);
        if height <= 0 {
            return;
        }
        top = clip.top;
        y0 = (d as u16).wrapping_mul(y_step);
    }
    let over = top
        .wrapping_add(height)
        .wrapping_sub(1)
        .wrapping_sub(clip.bottom);
    if over > 0 {
        height = height.wrapping_sub(over);
        if height <= 0 {
            return;
        }
    }
    if left < clip.left {
        let d = clip.left.wrapping_sub(left);
        width = width.wrapping_sub(d);
        if width <= 0 {
            return;
        }
        left = clip.left;
        x0 = (d as u16).wrapping_mul(x_step);
    }
    let over = left
        .wrapping_add(width)
        .wrapping_sub(1)
        .wrapping_sub(clip.right);
    if over > 0 {
        width = width.wrapping_sub(over);
        if width <= 0 {
            return;
        }
    }
    let first = u16::from((x0 >> 8) as u8);
    let start = if mirrored {
        stride.wrapping_sub(first).wrapping_sub(1)
    } else {
        first
    } as i32;
    crate::work::count(crate::work::Kind::Sprite, 1);
    crate::work::count(crate::work::Kind::SpritePixel, usize::from(height as u8) * width as usize);
    let mut y_acc = y0;
    for r in 0..usize::from(height as u8) {
        let row = i32::from((y_acc >> 8) as u8) * i32::from(row_bytes);
        if bits != 8 {
            let to = (top as usize + r) * WIDTH + left as usize;
            let mask = 0xFFu8 >> (8 - bits.min(8));
            let mut x_acc = x0;
            for j in 0..width as usize {
                let mut column = (x_acc >> 8) as u8;
                if mirrored {
                    column = (stride as u8).wrapping_sub(column).wrapping_sub(1);
                }
                let bit = u16::from(column) * u16::from(bits);
                let at = row as usize + usize::from(bit >> 3);
                let byte = |i: usize| pixels.get(i).copied().unwrap_or(0);
                let window = u16::from_be_bytes([byte(at), byte(at + 1)]);
                let texel = (window >> ((16 - u16::from(bits) - (bit & 7)) & 0x0F)) as u8 & mask;
                if !(transparent && texel == 0)
                    && let Some(p) = buffer.get_mut(to + j)
                {
                    *p = put(texel, *p);
                }
                x_acc = x_acc.wrapping_add(x_step);
            }
            y_acc = y_acc.wrapping_add(y_step);
            continue;
        }
        let (mut column, mut x_acc) = (start, x0);
        let to = (top as usize + r) * WIDTH + left as usize;
        for j in 0..width as usize {
            let texel = pixels
                .get((row + column).max(0) as usize)
                .copied()
                .unwrap_or(0);
            if !(transparent && texel == 0)
                && let Some(p) = buffer.get_mut(to + j)
            {
                *p = put(texel, *p);
            }
            let before = (x_acc >> 8) as u8;
            x_acc = x_acc.wrapping_add(x_step);
            let moved = ((x_acc >> 8) as u8).wrapping_sub(before);
            let moved = if x_step < 0x100 || moved == 1 {
                i32::from(moved)
            } else {
                i32::from(moved as i8)
            };
            column += if mirrored { -moved } else { moved };
        }
        y_acc = y_acc.wrapping_add(y_step);
    }
}

/// The first of the enemies' actors' records (DS:0C57): the citizens' are before it.
const ENEMY_RECORDS: u16 = 0x0C57;

/// `+29324` and `+29439`, a citizen's light (DS:4A30's 512 bytes): the light table copied twice (unlit, two of 0 to
/// FFh); for each of the seed's 16 bits, rotated in from the top, that is set, the 10 colours from DS:7D10's entry of
/// the bit (by its place) taken from the second copy at DS:7D10's entry of the seed's low four bits (but colour 80h
/// when those are 0Bh); then the 10 skin colours DS:7D20 lists taken from the second copy at 134h (province 3), 174h
/// (7), 1C0h (4) or 194h (the others but 0, 2, 5 and 6, which keep theirs). The first 256 are the light it is drawn
/// through.
pub fn citizen_light(light: Option<&[u8]>, seed: u16, province: u8) -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let mut t = vec![0u8; 0x200];
    for i in 0..0x100 {
        let v = light.map_or(i as u8, |l| l.get(i).copied().unwrap_or(0));
        (t[i], t[0x100 + i]) = (v, v);
    }
    let starts = program.bytes(CITIZEN_RAMPS, 16);
    let mut dx = seed;
    for &start in starts {
        dx = dx.rotate_left(1);
        if dx & 1 == 0 || (start == 0x80 && dx & 0x0F == 0x0B) {
            continue;
        }
        let from = 0x100 + usize::from(starts[usize::from(dx & 0x0F)]);
        for k in 0..10 {
            t[usize::from(start) + k] = t[from + k];
        }
    }
    let skin: Option<u16> = match province {
        0 | 2 | 5 | 6 => None,
        7 => Some(0x174),
        3 => Some(0x134),
        4 => Some(0x1C0),
        _ => Some(0x194),
    };
    if let Some(from) = skin {
        for (k, &to) in program.bytes(CITIZEN_SKIN, 10).iter().enumerate() {
            // `inc bl`: the place's low byte steps.
            let at = (from & 0xFF00) | u16::from((from as u8).wrapping_add(k as u8));
            t[usize::from(to)] = t[usize::from(at) & 0x1FF];
        }
    }
    t.truncate(0x100);
    t
}

/// DS:7D10: the 16 colours a citizen's ramps of 10 start at; DS:7D20: its 10 skin colours.
const CITIZEN_RAMPS: u32 = 0x3BA00 + 0x7D10;
const CITIZEN_SKIN: u32 = 0x3BA00 + 0x7D20;

/// `+05B65`: a CFA's frame unpacked into DS:BA54's buffer, `total` bytes (its rows' bytes × its height, a
/// 16-bit product): counted runs (`rrc_runtime::codecs::rle`; a byte under 80h, that many + 1 bytes copied,
/// `+07706`; else (& 7Fh) + 1 of the next, `+077CC`). A run past `total` would go on through 64K (+05B8F); no
/// frame of the game's 340 CFAs has one (all 2327 end at their size), and past their bytes the port reads 0.
pub fn unpack(data: &[u8], total: u16) -> Vec<u8> {
    crate::work::count(crate::work::Kind::Unpacked, usize::from(total));
    let mut out = rrc_runtime::codecs::rle(data, usize::from(total));
    out.resize(usize::from(total), 0);
    out
}

/// `+05656`: frame `frame` of a DFA (its frames at +0, its width and height at +6 and +8): none past its frames.
/// The first frame's runs at +0Ah, counted (`+0567A`: under 80h, as many bytes as it and one more copied; else
/// the next byte as many times as its low bits and one more); each next frame a block counted the same, from the
/// first frame: frame k is the first with the k-th block's pieces copied over it (`+056A8`: after the count,
/// how many pieces, each an offset, a length and its bytes).
pub fn dfa_frame(dfa: &[u8], frame: u16) -> Option<Vec<u8>> {
    let pixels = dfa_unpacked(dfa, frame)?;
    crate::work::count(crate::work::Kind::Unpacked, pixels.len());
    Some(pixels)
}

/// The same, as no work of the original's.
pub(crate) fn dfa_unpacked(dfa: &[u8], frame: u16) -> Option<Vec<u8>> {
    let word = |at: usize| {
        usize::from(u16::from_le_bytes([
            dfa.get(at).copied().unwrap_or(0),
            dfa.get(at + 1).copied().unwrap_or(0),
        ]))
    };
    if word(0) <= usize::from(frame) {
        return None;
    }
    let size = word(6) * word(8);
    let (mut pixels, _) = rrc_runtime::codecs::rle_counted(dfa.get(10..)?, size);
    pixels.resize(size, 0);
    if frame > 0 {
        let mut at = 10;
        for _ in 0..frame {
            at += word(at) + 2;
        }
        let mut piece = at + 4;
        for _ in 0..word(at + 2) {
            let (offset, length) = (word(piece), word(piece + 2));
            piece += 4;
            for i in 0..length {
                if let (Some(to), Some(&b)) = (pixels.get_mut(offset + i), dfa.get(piece + i)) {
                    *to = b;
                }
            }
            piece += length;
        }
    }
    Some(pixels)
}

/// The flats the walk draws: their records (`flat_records`, 5 bytes by flat number: its height offset, ...,
/// its flags), the level's first (`flat_base`), their pictures from it on, the tables they are lit through
/// (DS:CCC2's block); and what the renderer's lists hold.
pub struct Sprites<'a> {
    pub records: &'a [u8],
    pub base: u16,
    pub pictures: &'a [crate::textures::Flat],
    pub lights: &'a [u8],
    pub listed: &'a [Listed<'a>],
    /// `world_frame_count`'s low byte (DS:CCBC), which picks an animated flat's frame (`+0D1F5`).
    pub frames: u8,
    /// `flat_frames` (DS:CA97): each flat's frames by its number, as its load wrote them.
    pub counts: &'a [u8],
    /// The pictures a mod has for the level's flats in place of those by `frames`, by their place from `base` on; none of the
    /// game's own.
    pub given: &'a [Option<u8>],
    /// The data segment from DS:BB08 as the game keeps it (`Arena::game_block`), made when a word of it is asked
    /// for (`+0C2AA`'s moves: quirk `renderer_moves_by_record`).
    pub memory: Option<&'a dyn Fn() -> Vec<u8>>,
    /// `location_province` (DS:0A46): the citizens' skin (`+29439`).
    pub province: u8,
}

/// A record in the renderer's lists (DS:D330's by map column, `+0FE58`): the cell it was put in, and what
/// `+0C0F1` reads of it (an actor's or its hit effect's fields: its place, state, frame, look, flags,
/// speed, +14h and +16h), and its picture (a creature's CFA for the side it shows).
#[derive(Clone, Copy)]
pub struct Listed<'a> {
    pub cell: (u16, u16),
    /// +6: what a let-go record lets go of too (`+0E0F5`).
    pub pointer: u16,
    pub at: (i16, i16, i16),
    pub state: u8,
    pub frame: u8,
    pub look: u8,
    pub flags: u16,
    pub speed: u16,
    pub lateral: i16,
    pub scale: u16,
    pub picture: Option<&'a [u8]>,
    /// The record's place in the data segment (its table's, 28 bytes a record) and its angle (+0Ah): `+0C2AA` moves
    /// it by words found by the one, quirk `renderer_moves_by_record`, where the other was meant.
    pub address: u16,
    pub angle: u16,
    /// +12h: an actor's `data`, a citizen's seed (its colours, `+29324`).
    pub data: u16,
    /// How far past `at` it is, in a picture between two passes ([`Listed::on_its_way`]): nowhere in the game's own.
    pub within: [f64; 3],
    /// An earlier listing of the same record (a missile listed as it is thrown and again as it flies): the renderer
    /// writes the record itself, so this one finds what that one wrote.
    pub same_as: Option<usize>,
}

impl Listed<'_> {
    /// The record seen at `x`, `z`, `y`, on its way between two passes (`crate::between`): in the cell it is over, if it was
    /// listed in its own.
    pub(crate) fn on_its_way(&mut self, to: [f64; 3]) {
        let cell = |x: i16, y: i16| ((x as u16) >> 7, (y as u16) >> 7);
        let own = self.cell == cell(self.at.0, self.at.2);
        let whole = to.map(f64::floor);
        self.at = (whole[0] as i32 as i16, whole[1] as i32 as i16, whole[2] as i32 as i16);
        self.within = [to[0] - whole[0], to[1] - whole[1], to[2] - whole[2]];
        if own {
            self.cell = cell(self.at.0, self.at.2);
        }
    }
}

/// What the view's walk does to the game, found by the step's own walk (unpainted), for the step to apply
/// where the original's view does it: the mouse's x and the click kept for the view (its inputs); the faced
/// cell and the door found under the mouse (`+0B1AD`); the creatures' places met (`+0CF96`'s wakes); the
/// sprites under the click (`+0C4BB`); and the renderer's writes to the records it draws (`+0C0F1`).
#[derive(Debug, Default)]
pub struct Found {
    pub mouse_x: u16,
    pub click: (u16, u16),
    /// DS:CB92: the cell of the last face drawn whose columns hold the mouse's x (FFFFh none: `+0C923`).
    pub faced: u16,
    /// DS:CCB2..CCB8: the last door face's columns (x0, x1; `+0C923` clears them) and its cell (x, y).
    pub door: [u16; 4],
    /// `+0CF96`'s calls of the wake hook (DS:CD56): the creature flat's place, its number, its cell.
    pub wakes: Vec<(u16, u16, u8, u16)>,
    /// The hook DS:CD3A's calls (`+0C4BB`), in order.
    pub picks: Vec<Pick>,
    /// `+0C0F1`'s writes to a listed record: its index in the lists, its frame, flags and look then.
    pub records: Vec<(usize, u8, u16, u8)>,
    /// `+0C2AE` and `+0C2B5`: a listed record moved after it is drawn, by its index, x and y.
    pub moved: Vec<(usize, i16, i16)>,
    /// DS:D7DE's +0Eh (`view_flat_look`): the last animated flat's frames (`+0D1EC`), which a still flat's
    /// record keeps (nothing clears it). The walk starts from the view's and leaves it here.
    pub flat_look: u8,
}

/// What `+0C4BB` found under the click: a listed record (its index), or a flat (DS:D7DE's record: its place,
/// its height, its number, its frame (FFh still) and look, its scale (200h with its record's flag 40h)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Listed(usize),
    Flat {
        x: u16,
        z: i16,
        y: u16,
        number: u8,
        frame: u8,
        look: u8,
        scale: u16,
    },
}

/// DS:D434, an awake creature's height × /256 (`+0C539`; the game's start sets it, +229A1).
const AWAKE_HEIGHT: u32 = 0xC8;

/// How `+0C0F1` has a listed record drawn (DS:CD97 and D438): awake (bit 0, its height × DS:D434's), from
/// the right (bit 2), unlit (bit 1), its size at a quarter of its depth (bit 4), and its scale.
#[derive(Default)]
struct Look {
    /// Drawn through `+0953E`'s rows: blended with what is under it (`sprite_blended`).
    blended: bool,
    /// Its record's flag 2 (DS:CD97's 8): `reflection` after it is drawn.
    reflected: bool,
    awake: bool,
    mirrored: bool,
    unlit: bool,
    quarter: bool,
    scale: u16,
}

/// `+0D27A`'s table of a side's corners from its cell's origin (DS:D74A): x0, x1, y0, y1 for the sides 0 to
/// 3; the same for a face that faces no way (+20h); a diagonal's (+40h).
const SIDES: u32 = 0x4914A;
/// How a texture is placed unless a cell says otherwise (CS:AA9E, AAA0): all 64 rows, from the first.
const PLACED: Placing = Placing {
    height: 0x40,
    row: 0,
    repeat: 0,
};
/// The page frame's segment's high byte (DS:9031: the frame is at E000h).
const PAGE_FRAME_HIGH: u8 = 0xE0;
/// Raised platforms' textures' offsets (DS:CC74, words, & 3Fh) and heights (DS:CC94, bytes): nothing writes
/// them.
const BOX_OFFSETS: u32 = 0x48674;
const BOX_TEXTURE_HEIGHTS: u32 = 0x48694;
/// A cap's corners' texture places (DS:E8EE: u, v each) and how near its corners may all be (DS:E8EC).
const CAP_CORNERS: u32 = 0x4A2EE;
const CAP_NEAR: u32 = 0x4A2EC;

/// The level as the view walks it: its cells (MAP1 and FLOR, 128 a row), its size (`level_header` +21,
/// +23), the walls' height (`wall_height`: their top at its negative, DS:D80A), the raised platforms'
/// heights and textures (`box_heights`, `box_caps`, `box_sides`), how far the view reaches
/// (`view_distance`), `world_flags` and `world_flags2`.
pub struct Cells<'a> {
    pub map: &'a [u16],
    /// MAP2: a town's second layer (its upper storeys), none elsewhere.
    pub map2: &'a [u16],
    pub floor: &'a [u16],
    pub width: u16,
    pub height: u16,
    pub wall_height: i16,
    pub box_heights: &'a [u16],
    pub box_caps: &'a [u8],
    pub box_sides: &'a [u8],
    /// `floor_limit`: floor cells from it on are chasms (dry, water, lava), and their walls' textures.
    pub floor_limit: u16,
    pub chasm_walls: &'a [u8],
    /// `top_texture` (DS:CD06): a chasm's cap seen from under the floor, a wall's top from above.
    pub top_texture: u16,
    pub distance: u16,
    pub flags: u16,
    pub flags2: u16,
}

impl Cells<'_> {
    /// MAP2's word at a byte offset.
    pub fn word2(&self, at: u16) -> u16 {
        self.map2.get(usize::from(at / 2)).copied().unwrap_or(0)
    }

    /// The map's word at a byte offset in its segment ((y << 8) + 2x).
    fn word(&self, at: u16) -> u16 {
        self.map.get(usize::from(at / 2)).copied().unwrap_or(0)
    }

    /// `+0FCB9`: a raised platform's bottom and top by its map word's high byte: the bottom by bits 0 to 2
    /// (`box_heights`; +10h outdoors, +10h more with `world_flags2` & 200h), its thickness on it by bits 3 to 6
    /// (from `box_heights`' 24th, +20h with 200h); with the bottom's byte offset in the table.
    fn box_heights(&self, hi: u8) -> (usize, i16, i16) {
        let mut at = usize::from(hi & 7) * 2;
        if self.flags & 4 != 0 {
            at += 0x10;
            if self.flags2 & 0x200 != 0 {
                at += 0x10;
            }
        }
        let heights = |byte: usize| self.box_heights.get(byte / 2).copied().unwrap_or(0) as i16;
        let mut thick = 0x30 + usize::from((hi >> 3) & 0x0F) * 2;
        if self.flags2 & 0x200 != 0 {
            thick += 0x20;
        }
        (at, heights(at), heights(thick).wrapping_add(heights(at)))
    }
}

/// `+0C980`'s cells, from the camera's: in square rings from `distance` in (for a ring r and each a from 0
/// to r: (a - r, -r), (r - a, -r), (r - a, r), (a - r, r), then, but for a = 0, (-r, a - r), (r, a - r)
/// and, but for a = r, (r, r - a), (-r, r - a)), then the camera's own: the farthest first.
pub fn rings(distance: u16) -> Vec<(i16, i16)> {
    let mut cells = Vec::new();
    for r in (1..=distance as i16).rev() {
        for a in 0..=r {
            cells.extend([(a - r, -r), (r - a, -r), (r - a, r), (a - r, r)]);
            if a != 0 {
                cells.extend([(-r, a - r), (r, a - r)]);
                if a != r {
                    cells.extend([(r, r - a), (-r, r - a)]);
                }
            }
        }
    }
    cells.push((0, 0));
    cells
}

/// The liquid the view's walks last pass over (+0CAB6, DS:CB5B), unless they pass none: a floor cell at
/// or past `floor_limit`, 0 if its high byte is the limit's, 1 the next (or any, outdoors), else 2. The
/// floor half's walk (`+0D4B4`: twice the distance with the camera at or above the floor; a half, under it,
/// unless `world_flags` & 40h; none with `world_flags` & 4000h), then the walls' (the distance; twice it
/// under the floor).
pub fn liquid(cells: &Cells, camera: (u16, u16, i16), floor_limit: u16) -> Option<u8> {
    let (cx, cy, z) = ((camera.0 >> 7) as i16, (camera.1 >> 7) as i16, camera.2);
    let d = cells.distance;
    let first = if cells.flags & 0x4000 != 0 {
        None
    } else if z >= 0 {
        Some(d.wrapping_mul(2))
    } else if cells.flags & 0x40 == 0 {
        Some(d.wrapping_mul(2) >> 2)
    } else {
        None
    };
    let second = if z >= 0 { d } else { d.wrapping_mul(2) };
    let mut seen = None;
    for distance in first.into_iter().chain([second]) {
        for (dx, dy) in rings(distance) {
            let (x, y) = (dx.wrapping_add(cx), dy.wrapping_add(cy));
            if x < 0 || y < 0 || x as u16 >= cells.width || y as u16 >= cells.height {
                continue;
            }
            let at = ((y as u16) << 8).wrapping_add((x as u16) << 1);
            let word = cells.floor.get(usize::from(at / 2)).copied().unwrap_or(0);
            if word < floor_limit {
                continue;
            }
            let (high, limit) = ((word >> 8) as u8, (floor_limit >> 8) as u8);
            seen = Some(if high == limit {
                0
            } else if cells.flags & 4 != 0 || high == limit.wrapping_add(1) {
                1
            } else {
                2
            });
        }
    }
    seen
}

/// The view's walk of the cells (`+0C980` and below) and what it keeps as it goes: the camera's cell
/// (DS:CCA4, CCA6), the last cell done (CD14, D744), the cell's (A84A, A84E), the quad's top and bottom
/// (D7AC, D7B8), the height a cell's top is seen from above (D810), whether a cell's first side was its
/// only (D742), its kind (CB37), its face's transparency (BA7F) and direction (CCF8; D808 a diagonal's),
/// a door's kind and open amount (CB38, CCC4), how its texture is placed (CS:AA9E, AAA0).
pub struct Walk<'a, 'b> {
    /// `moving_walls`, this walk's copy, stepped when `steps` (the step's walks, not the picture's, the pass having done
    /// it); DS:D73C; the cell of the side being drawn.
    pub fading: Vec<u16>,
    pub steps: bool,
    stepped: bool,
    /// The renderer's writes to the listed records this walk: their listing, frame, flags and look.
    rewritten: Vec<(usize, u8, u16, u8)>,
    /// `Sprites::memory`'s block once asked for.
    memory: std::cell::OnceCell<Vec<u8>>,
    side_at: u16,
    pub cells: Cells<'a>,
    pub eye: Eye<'a>,
    pub painter: Painter<'b>,
    sides: Vec<i16>,
    camera_cell: (u16, u16),
    last: (u16, u16),
    cell: (u16, u16),
    top: i16,
    bottom: i16,
    cap: i16,
    handled: u8,
    /// DS:CB37, CCF8, D808: the last side's kind and facing, kept across walks and passes (`Side`).
    kind: u8,
    transparent: u8,
    direction: i16,
    diagonal: i16,
    door: u8,
    open: u16,
    placing: Placing,
    /// The flats, when the presentation has them.
    pub sprites: Option<Sprites<'a>>,
    /// What it does to the game, when the step walks it.
    pub found: Option<Found>,
    /// A raised platform's bottom and top heights (DS:D800, D802) and its caps' texture (D804).
    box_bottom: i16,
    box_top: i16,
    cap_texture: u16,
    /// DS:BA82: the face's corners 2 rows up (`+0AB37`, a pit's north or south side).
    raised: bool,
    /// How much of its last step a door on its way is seen gone, in a picture between two passes: all of it in the game's own.
    pub door_part: Option<f64>,
    /// How far open the door of this side is seen, in the steps of `open`.
    ajar: f64,
    /// `world_flags` & 1000h: the side is a door on its way (`+0D344`).
    moving: bool,
    /// The doors' high bytes the walk stepped (+0CE2D), the last one a cell's.
    pub doors: Vec<(u16, u8)>,
    /// The sounds its door steps played, in order: whether the door shut (else it goes its way, out of reach),
    /// and its cell.
    pub door_sounds: Vec<(bool, u16)>,
    /// The last sprite's height on the screen, which the original leaves in DS:A84C (`text_blink`, +0C628).
    pub sprite_height: Option<u16>,
}

/// What a walk leaves to the next (the original's globals): the last side's kind (DS:CB37), its facing
/// (CCF8) and a diagonal's kept facing (D808).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Side {
    pub kind: u8,
    pub direction: i16,
    pub diagonal: i16,
}

impl<'a, 'b> Walk<'a, 'b> {
    /// The last side as the walk begins.
    pub fn begin(&mut self, side: Side) {
        (self.kind, self.direction, self.diagonal) = (side.kind, side.direction, side.diagonal);
    }

    /// The last side as the walk left it.
    pub fn side_left(&self) -> Side {
        Side {
            kind: self.kind,
            direction: self.direction,
            diagonal: self.diagonal,
        }
    }

    pub fn new(cells: Cells<'a>, eye: Eye<'a>, painter: Painter<'b>) -> Walk<'a, 'b> {
        Walk {
            fading: Vec::new(),
            steps: false,
            stepped: false,
            side_at: 0,
            cells,
            eye,
            painter,
            sides: rrc_runtime::original::program().i16s(SIDES, 48),
            camera_cell: (0, 0),
            last: (0, 0),
            cell: (0, 0),
            top: 0,
            bottom: 0,
            cap: 0,
            handled: 0,
            kind: 0,
            transparent: 0,
            direction: 0,
            diagonal: 0,
            door: 0,
            open: 0,
            placing: PLACED,
            sprites: None,
            found: None,
            rewritten: Vec::new(),
            memory: std::cell::OnceCell::new(),
            box_bottom: 0,
            box_top: 0,
            cap_texture: 0,
            raised: false,
            door_part: None,
            ajar: 0.0,
            moving: false,
            doors: Vec::new(),
            door_sounds: Vec::new(),
            sprite_height: None,
        }
    }

    /// The map's word at a byte offset, with the doors' high bytes the walk stepped.
    fn word(&self, at: u16) -> u16 {
        let word = self.cells.word(at);
        match self.doors.iter().rev().find(|&&(door, _)| door == at) {
            Some(&(_, hi)) => (word & 0xFF) | (u16::from(hi) << 8),
            None => word,
        }
    }

    /// The walls' top and bottom (DS:D80A, D80A + D80C).
    fn heights(&self) -> (i16, i16) {
        let top = self.cells.wall_height.wrapping_neg();
        (top, top.wrapping_add(self.cells.wall_height))
    }

    /// world_loop's walk of the walls (+0A367 to +0A385): with the camera at or above the floor, at the
    /// view's distance and with `world_flags` | 20h (the walls drawn); under it, at twice the distance and without (the
    /// pits' sides and the doors); then `+0C923`: the camera's cell, the cells.
    pub fn walls(&mut self) {
        let c = self.eye.camera;
        let distance = self.cells.distance;
        if c.z < 0 {
            self.cells.distance = distance << 1;
        } else {
            self.cells.flags |= 0x20;
        }
        self.camera_cell = ((c.x as u16) >> 7, (c.y as u16) >> 7);
        self.last = (0xF830, 0);
        self.rings();
        // +0C97A: the walk over, `world_flags` & 20h cleared (the floor's half under the floor set it).
        self.cells.flags &= !0x20;
        self.cells.distance = distance;
    }

    /// `+0D4B4`'s walk under the floor's rows (+0D53D to +0D562): at twice the view's distance, with
    /// `world_flags` as the pass has them (20h clear: no walls; the pits' sides, `+0D0A1`, and some flats);
    /// with the camera under the floor a quarter of that, with the walls (none with `world_flags` & 40h).
    pub fn floor(&mut self) {
        let distance = self.cells.distance;
        self.cells.distance = distance << 1;
        let c = self.eye.camera;
        if c.z < 0 {
            if self.cells.flags & 0x40 != 0 {
                self.cells.distance = distance;
                return;
            }
            self.cells.distance = (distance << 1) >> 2;
            self.cells.flags |= 0x20;
        }
        self.camera_cell = ((c.x as u16) >> 7, (c.y as u16) >> 7);
        self.last = (0xF830, 0);
        self.rings();
        // +0C97A: the walk over, `world_flags` & 20h cleared (the floor's half under the floor set it).
        self.cells.flags &= !0x20;
        self.cells.distance = distance;
    }

    /// `+0C980` (then, with `world_flags` & 20h, `+0D39B` looks for the camera cell's text: the step's,
    /// `Arena::cell_text`).
    fn rings(&mut self) {
        for (dx, dy) in rings(self.cells.distance) {
            self.cell(dx, dy);
        }
    }

    /// `+0C9FF`: a cell (dx, dy) from the camera's, if it is in the map and not the last one done: its walls.
    fn cell(&mut self, dx: i16, dy: i16) {
        let x = dx.wrapping_add(self.camera_cell.0 as i16);
        let y = dy.wrapping_add(self.camera_cell.1 as i16);
        if x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as u16, y as u16);
        if x >= self.cells.width || y >= self.cells.height || (x, y) == self.last {
            return;
        }
        crate::work::count(crate::work::Kind::Cell, 1);
        (self.last, self.cell) = ((x, y), (x, y));
        self.stepped = false;
        let at = (y << 8).wrapping_add(x << 1);
        (self.top, self.bottom) = self.heights();
        self.walls_of(at);
        // +0CA7B, outdoors: the second layer (MAP2, `world_flags2` | 4), its sides (`+0CB20` with BP 0D22Bh: only
        // in the walls' walk, `world_flags` & 20h); the heights the face routine sets (`+0D22B`).
        if self.cells.flags & 4 != 0 {
            self.cells.flags2 |= 4;
            (self.top, self.bottom) = (-199, -99);
            if self.cells.flags & 0x20 != 0 {
                self.upper_walls_of(at);
            }
            self.cells.flags2 &= !4;
        }
        let floor = self
            .cells
            .floor
            .get(usize::from(at / 2))
            .copied()
            .unwrap_or(0);
        if floor & 0xFF != 0 {
            self.floor_flat(at, floor);
        }
        if self.cells.flags & 0x20 == 0 {
            self.pits(at);
        } else {
            // +0C032: the records the renderer's lists hold at this cell, in their order (+0B2A7 with
            // CX FFFFh, DS:BA80 set: drawn as they come, +0C0CE).
            let listed = self.sprites.as_ref().map_or(&[][..], |s| s.listed);
            for (k, l) in listed.iter().enumerate().filter(|(_, l)| l.cell == (x, y)) {
                self.listed(k, l);
            }
        }
    }

    /// `+0D0A1` (the floor's walk), a pit's sides: a floor cell under `floor_limit` whose neighbour towards the
    /// camera, east or west then north or south, is at or past it (a chasm: dry, water or lava): the side
    /// between them, from 2 over the floor to 98 under it (DS:D7AC.., FFFEh and 62h), its texture
    /// `chasm_walls`' (the neighbour's floor's high byte less the page frame's, DS:9031, less 0Ch), colour 0
    /// left out (unless outdoors without `world_flags2` & 200h), the north or south one 2 rows up (DS:BA82).
    /// The floor's rows then cover the sides but where the floor is a chasm.
    fn pits(&mut self, at: u16) {
        let limit = self.cells.floor_limit;
        let floor = |at: u16| {
            self.cells
                .floor
                .get(usize::from(at / 2))
                .copied()
                .unwrap_or(0)
        };
        if floor(at) >= limit {
            let word = self.cells.word(at);
            let [lo, hi] = word.to_le_bytes();
            if self.eye.camera.z < 0 && word as i16 > 0 && lo == hi {
                // +0D17F: the chasm's cap seen from under the floor: at 0, from below, its texture `top_texture`.
                self.cap_texture = self.cells.top_texture;
                self.cap(0, true);
            }
            return;
        }
        let east_west = if self.cell.0 < self.camera_cell.0 {
            (1, 2)
        } else {
            (3, 0xFFFE)
        };
        let north_south = if self.cell.1 < self.camera_cell.1 {
            (2, 0x100)
        } else {
            (0, 0xFF00)
        };
        for (raised, (side, step)) in [(false, east_west), (true, north_south)] {
            let next = floor(at.wrapping_add(step));
            if next < limit {
                continue;
            }
            let chasm = ((next >> 8) as u8)
                .wrapping_sub(PAGE_FRAME_HIGH)
                .wrapping_sub(0x0C);
            let Some(&texture) = self.cells.chasm_walls.get(usize::from(chasm)) else {
                crate::unported("a chasm past the three (+0D0D4 reads on past DS:C92F)");
                continue;
            };
            if self.cells.flags & 4 == 0 || self.cells.flags2 & 0x200 != 0 {
                self.transparent = 1;
            }
            (self.top, self.bottom) = (-2, 0x62);
            self.raised = raised;
            self.quad(texture, side);
            self.raised = false;
        }
    }

    /// `+0CB20` for the second layer: with a MAP2 word, its sides towards the camera as the first layer's, the
    /// second unless the first was its only (no caps: its top is never under the camera).
    fn upper_walls_of(&mut self, at: u16) {
        self.cap = 10000;
        if self.cells.word2(at) == 0 {
            return;
        }
        let (side, step) = if self.cell.1 < self.camera_cell.1 { (2, 0x100) } else { (0, 0xFF00) };
        self.handled = 0;
        self.side(at, step, side);
        if self.handled != 1 {
            let (side, step) = if self.cell.0 < self.camera_cell.0 { (1, 2) } else { (3, 0xFFFE) };
            self.side(at, step, side);
        }
    }

    /// `+0CC76`, a side in the second layer: none without a MAP2 word; its storeys (bits 7 and 15: 0 to 3) and the
    /// neighbour's (towards the camera): one as tall or taller hides it, else it shows above the neighbour's; its
    /// texture the low byte's & 3Fh (with bits 6 or 7, `fading_cell`); `+0D22B`: its bottom 99 per storey under it
    /// up, its top 99 per storey of it more, the texture repeated once a storey (DS:BB04), then `+0D27A`.
    fn upper_side(&mut self, at: u16, step: u16, side: u16) {
        let word = self.cells.word2(at);
        if word == 0 {
            return;
        }
        let storeys = |w: u16| (((w >> 7) & 1) | (((w >> 15) & 1) << 1)) as u8;
        let mine = storeys(word);
        let (mut under, mut count) = (0u8, mine);
        let next = self.cells.word2(at.wrapping_add(step));
        if next != 0 {
            let theirs = storeys(next);
            under = theirs.wrapping_add(1);
            if theirs >= mine {
                return;
            }
            count = mine - theirs - 1;
        }
        let lo = word as u8;
        if lo & 0xC0 != 0 {
            self.fading_cell();
        }
        let repeat = u16::from(count) + 1;
        let bottom = (-99i16).wrapping_mul(i16::from(under)).wrapping_sub(99);
        self.top = bottom.wrapping_sub(99i16.wrapping_mul(repeat as i16));
        self.bottom = bottom;
        self.placing = Placing { repeat, ..PLACED };
        self.quad(lo & 0x3F, side);
        self.placing = PLACED;
    }

    /// `+0CB20` (the first layer's): a cell's sides towards the camera, north or south (2, +100h when the
    /// cell is north of the camera's), then, unless the first was its only, east or west (1, +2 when it is
    /// east of it); a cell's top seen from above.
    fn walls_of(&mut self, at: u16) {
        self.cap = 10000;
        let word = self.word(at);
        if word != 0 {
            let (side, step) = if self.cell.1 < self.camera_cell.1 {
                (2, 0x100)
            } else {
                (0, 0xFF00)
            };
            self.handled = 0;
            self.side(at, step, side);
            if self.handled != 1 {
                let (side, step) = if self.cell.0 < self.camera_cell.0 {
                    (1, 2)
                } else {
                    (3, 0xFFFE)
                };
                self.side(at, step, side);
                if self.handled as i8 > 1 {
                    // +0CB9D: a raised platform's top seen from above, or its bottom from below.
                    let z = self.eye.camera.z;
                    if z > self.box_top {
                        self.cap(self.box_top, false);
                    } else if z < self.box_bottom {
                        self.cap(self.box_bottom.wrapping_add(2), true);
                    }
                    return;
                }
            }
        }
        let [lo, hi] = word.to_le_bytes();
        if self.eye.camera.z > self.cap && word as i16 > 0 && lo == hi {
            crate::unported("a wall's top seen from above (+0CBEC, +0CBFF)");
        }
    }

    /// `+0CC63`: a cell's side, `step` bytes on to its neighbour, unless the neighbour hides it (a wall or a
    /// diagonal): a wall; a cell with bit 15, by its kind (>> 12): 9 see-through, 8 a creature's (its wake,
    /// `Found::wakes`; nothing more of the cell), 0Ah a raised piece, 0Bh a door, 0Dh a
    /// diagonal (its only face).
    fn side(&mut self, at: u16, step: u16, side: u16) {
        (self.direction, self.kind) = (0, 0);
        self.side_at = at;
        if self.cells.flags2 & 4 != 0 {
            return self.upper_side(at, step, side);
        }
        let word = self.word(at);
        let next = self.word(at.wrapping_add(step));
        let [next_lo, next_hi] = next.to_le_bytes();
        if next_lo == next_hi && (next as i16 > 0 || next >> 12 == 0xD) {
            return;
        }
        let [lo, hi] = word.to_le_bytes();
        let walls = self.cells.flags & 0x20 != 0;
        if word as i16 >= 0 {
            if !walls {
                return;
            }
            if lo != hi {
                return self.box_side(lo, hi, side);
            }
            return self.texture(lo, hi, side);
        }
        match word >> 12 {
            9 => {
                if !walls {
                    return;
                }
                (self.kind, self.transparent) = (9, 1);
                if self.cells.flags2 & 0x200 != 0 && next == word {
                    return;
                }
            }
            8 => {
                self.handled = 1;
                if hi & 2 != 0
                    && let Some(f) = &mut self.found
                {
                    let middle = |c: u16| (c << 7).wrapping_add(0x40);
                    f.wakes
                        .push((middle(self.cell.0), middle(self.cell.1), lo, at));
                }
                // +0CF96: a creature's place (bit 1: its wake, above), else a flat.
                if hi & 2 == 0 {
                    self.flat(lo, lo, 0);
                }
                return;
            }
            _ if !walls => return,
            0xA => {
                (self.kind, self.handled, self.transparent) = (0xA, 1, 3);
                self.direction = i16::from(lo >> 6);
            }
            0xB => {
                (self.kind, self.transparent, self.door, self.open) = (0xB, 1, lo >> 6, 0);
                self.ajar = 0.0;
                if hi & 0x0F != 0 {
                    self.open = self.door_step(at, hi);
                }
            }
            0xD => {
                (self.kind, self.handled) = (0xD, 1);
                let side = if hi & 1 != 0 { 2 } else { 0 };
                (self.diagonal, self.direction) = (self.direction, -2);
                return self.texture(lo, hi, side);
            }
            _ => return,
        }
        self.texture(lo, hi, side)
    }

    /// `+0B210`'s `+0B1AD` for a face inside the clip's columns: a door's columns and cell kept (DS:CCB2..);
    /// with the mouse's x within its columns, its cell is the faced one (DS:CB92; a raised piece's only with
    /// its map word's bit 8).
    fn found_face(&mut self, wall: &Wall) {
        let Some(f) = &mut self.found else { return };
        let (a, b) = (wall.face.corners[0].0, wall.face.corners[1].0);
        let (least, most) = if a <= b { (a, b) } else { (b, a) };
        let clip = self.painter.clip;
        if most <= clip.left || least >= clip.right {
            return;
        }
        if self.kind == 0xB {
            f.door = [least as u16, most as u16, self.cell.0, self.cell.1];
        }
        let x = f.mouse_x as i16;
        if least > x || most < x {
            return;
        }
        let at = (self.cell.1 << 8).wrapping_add(self.cell.0 << 1);
        if self.kind == 0xA && self.cells.word(at) & 0x100 == 0 {
            return;
        }
        f.faced = at;
    }

    /// `+0C4BB`, with a click kept for the view (`world_flags2` & 80h, or 1000h): a sprite whose rectangle
    /// (left, top, width, height) holds it, strictly (its x only, with 1000h), is a pick, the hook DS:CD3A's.
    fn pick_test(&mut self, (left, top, width, height): (i16, i16, i16, i16), pick: Pick) {
        let flags2 = self.cells.flags2;
        let Some(f) = &mut self.found else { return };
        if flags2 & 0x1080 == 0 {
            return;
        }
        let (x, y) = (f.click.0 as i16, f.click.1 as i16);
        if left >= x || x >= left.wrapping_add(width) {
            return;
        }
        if flags2 & 0x1000 == 0 && (top >= y || y >= top.wrapping_add(height)) {
            return;
        }
        f.picks.push(pick);
    }

    /// `+0CD89` to `+0CE2D`: a door on its way (its high byte's low bits) stepped as the view meets it (the
    /// step's walk writes the map, `doors`; its sounds, `door_sounds`: one going its way out of reach, not
    /// closing, plays its moving sound (+0CDD7), one shut its shut sound (+0CE0F)): within 2 cells of the camera it
    /// opens, else it goes its way (bit 0: closing); its open amount ((hi & 0Fh) >> 1, 1 more or less) at most
    /// 7, where one away from the camera turns to closing, and at 0 it stops. The cell's high byte becomes
    /// B0h | amount << 1 | closing; the side is drawn opened by the amount (DS:CCC4), whichever way it faces.
    fn door_step(&mut self, at: u16, hi: u8) -> u16 {
        self.moving = true;
        let (x, y) = ((at >> 1) & 0x7F, at >> 8);
        let c = self.eye.camera;
        let near = ((c.x as u16) >> 7).abs_diff(x) <= 2 && ((c.y as u16) >> 7).abs_diff(y) <= 2;
        let state = hi & 0x0F;
        let (step, mut closing) = if !near && state & 1 != 0 {
            (-1i8, 1u8)
        } else {
            (1, 0)
        };
        if !near && state & 1 == 0 {
            self.door_sounds.push((false, at));
        }
        let mut amount = ((state >> 1) as i8).wrapping_add(step);
        if amount >= 7 {
            amount = 7;
            if !near {
                closing = 1;
            }
        } else if amount <= 0 {
            (amount, closing) = (0, 0);
            self.door_sounds.push((true, at));
        }
        self.doors.push((at, 0xB0 | (amount as u8) << 1 | closing));
        let before = f64::from(state >> 1);
        self.ajar = before + (f64::from(amount) - before) * self.door_part.unwrap_or(1.0);
        amount as u16
    }

    /// `+0D3F9`: a cell with bits C0h in its low byte. In the first 16 `moving_walls`, its light is given (DS:CB59, CB5A); the
    /// first such side of the cell (DS:D73C, `+0C9FF` clears it), if it's one, gets a step further, in the step's walk.
    fn fading_cell(&mut self) {
        let at = self.side_at;
        if let Some(i) = self.fading.iter().take(16).position(|&w| w == at)
            && let Some(&word) = self.fading.get(i + 32)
        {
            let [mode, mut progress] = word.to_le_bytes();
            if mode <= 1 {
                if !self.stepped && self.steps {
                    progress = if mode == 0 {
                        progress.wrapping_add(1).min(0x0D)
                    } else if progress == 0 || progress > 0x80 {
                        0
                    } else {
                        progress - 1
                    };
                }
                self.fading[i + 32] = u16::from_le_bytes([mode, progress]);
                self.eye.given_light = Some(progress);
            }
        }
        self.stepped = true;
    }

    /// `+0CC63` from +0CF20: the side's texture (the cell's low byte's bits 0 to 5, 1 the first), the walls'
    /// heights (a raised piece's lowered by its high byte's bits 1 to 3, × 8), its quad.
    fn texture(&mut self, lo: u8, hi: u8, side: u16) {
        if lo & 0xC0 != 0 {
            self.fading_cell();
        }
        (self.top, self.bottom) = self.heights();
        if self.transparent == 3 {
            self.transparent = 2;
            let mut lower = i16::from(((hi & 0x0F) >> 1) << 3);
            if self.cells.flags & 4 != 0 {
                lower = lower.wrapping_mul(4).wrapping_sub(8);
            }
            (self.top, self.bottom) = (
                self.top.wrapping_sub(lower),
                self.bottom.wrapping_sub(lower),
            );
        }
        self.quad(lo & 0x3F, side);
        self.placing = PLACED;
    }

    /// `+0D27A`: a side's quad, its corners the cell's origin and the side's from the table (side 1 the y's
    /// swapped, side 2 the x's), facing the side's way (a raised piece its own way, a diagonal none), then
    /// `+0AC13` (the face's texture `texture` - 1) and `+0B210`.
    fn quad(&mut self, texture: u8, side: u16) {
        let mut by = side;
        if self.direction != -2 {
            if self.transparent == 2 {
                self.transparent = 1;
                by = self.direction as u16;
                self.direction = -1;
            } else {
                self.direction = side as i16;
            }
        }
        let mut at = usize::from(by) * 4;
        if self.direction < 0 {
            at += 16;
            if self.direction == -2 {
                self.direction = self.diagonal;
                at += 16;
            }
        }
        let t = |i: usize| self.sides.get(at + i).copied().unwrap_or(0);
        let (ox, oy) = ((self.cell.0 << 7) as i16, (self.cell.1 << 7) as i16);
        let (mut x0, mut x1) = (ox.wrapping_add(t(0)), ox.wrapping_add(t(1)));
        let (mut y0, mut y1) = (oy.wrapping_add(t(2)), oy.wrapping_add(t(3)));
        match side {
            1 => std::mem::swap(&mut y0, &mut y1),
            2 => std::mem::swap(&mut x0, &mut x1),
            _ => {}
        }
        self.cap = self.top.wrapping_neg();
        if self.moving {
            // +0D344: a swinging door (kind 0) turned on its first edge by (amount + 1) x 16.
            if self.door == 0 {
                let angle = (self.open + 1) << 4;
                let (dx, dy) = (x1.wrapping_sub(x0), y1.wrapping_sub(y0));
                let (dx, dy) = match self.door_part {
                    Some(_) => finer::ajar(self.ajar, (dx, dy)),
                    None => rotate(self.eye.sines, angle, dx, dy),
                };
                (x1, y1) = (x0.wrapping_add(dx), y0.wrapping_add(dy));
            }
            (self.moving, self.direction) = (false, -1);
        }
        self.eye.direction = self.direction;
        self.eye.no_sides = self.kind == 0xD;
        let q = WorldQuad {
            x0,
            y0,
            x1,
            y1,
            top: self.top,
            bottom: self.bottom,
        };
        if let Some(mut wall) = self.eye.wall(&q, u16::from(texture.wrapping_sub(1))) {
            self.found_face(&wall);
            if self.raised {
                for corner in &mut wall.face.corners {
                    corner.1 = corner.1.wrapping_sub(2);
                }
            }
            // +0ABA4: a door on its way that doesn't swing (DS:CB38 1 to 3) and is open some (DS:CCC4): its
            // texture built (`+0BAF3`) and drawn through DS:CCC2's tables.
            let texels = (self.ajar * 8.0).round() as u16;
            let opened = (self.kind == 0xB && self.door >= 1 && texels != 0).then(|| Opened {
                kind: self.door,
                texels,
                lights: self.sprites.as_ref().map_or(&[][..], |s| s.lights),
            });
            self.painter
                .wall(&wall, self.transparent != 0, self.placing, opened);
        }
        self.transparent = 0;
    }

    /// `+0CC63` from +0CE76: a raised platform's side (a cell without bit 15 whose bytes differ): its bottom
    /// and top by the high byte (`+0FCB9`'s reading); its texture's height
    /// by the thickness (DS:CC94) and its first row 40h less that and the offset (DS:CC74); the side's texture
    /// by the low byte's bits 0 to 3 (`box_sides`), its caps' by bits 4 to 7 (`box_caps`); colour 0 left out.
    fn box_side(&mut self, lo: u8, hi: u8, side: u16) {
        let program = rrc_runtime::original::program();
        let (at, bottom, top) = self.cells.box_heights(hi);
        let offset = program.u16s(BOX_OFFSETS + at as u32, 1)[0] & 0x3F;
        let thickness = u32::from((hi >> 3) & 0x0F);
        let height = u16::from(program.bytes(BOX_TEXTURE_HEIGHTS + thickness, 1)[0]);
        self.placing = Placing {
            height,
            row: 0x40u16.wrapping_sub(height.wrapping_add(offset)),
            repeat: 0,
        };
        (self.box_bottom, self.box_top) = (bottom, top);
        (self.top, self.bottom) = (top.wrapping_neg(), bottom.wrapping_neg());
        let byte = |table: &[u8], i: u8| table.get(usize::from(i)).copied().unwrap_or(0);
        self.cap_texture = u16::from(byte(self.cells.box_caps, (lo >> 4) & 0x0F));
        self.transparent = 1;
        self.handled = 2;
        self.quad(byte(self.cells.box_sides, lo & 0x0F), side);
        self.placing = PLACED;
    }

    /// `+0CBFF`, `+0B2E5` and `+0FF26`: a cell's top or bottom at `height` (its corners' z its negative),
    /// wound to be seen from above or from below, its texture DS:D804 (its EMS page and place as a wall's);
    /// nothing with its corners all nearer than DS:E8EC past 30 (`+0FF74`); filled by `+07C51` with the clip's
    /// bottom a row down.
    fn cap(&mut self, height: i16, below: bool) {
        if !self.painter.paint {
            return;
        }
        let program = rrc_runtime::original::program();
        let z = height.wrapping_neg();
        let (x0, y0) = ((self.cell.0 << 7) as i16, (self.cell.1 << 7) as i16);
        let (ya, yb) = if below {
            (y0, y0.wrapping_add(128))
        } else {
            (y0.wrapping_add(128), y0)
        };
        let corners = [
            (x0, ya),
            (x0.wrapping_add(128), ya),
            (x0.wrapping_add(128), yb),
            (x0, yb),
        ];
        // +0B2E5: the page by the texture's fifteens, DS:C8F0 added to their low byte alone (`add bl`): the texture 0
        // of a level without `*TOP` asks for context 1111h, which there isn't, so the cap takes the page the frame held.
        let index = self.cap_texture.wrapping_sub(1);
        let fifteens = index / 15;
        let page = (fifteens & 0xFF00) | u16::from((fifteens as u8).wrapping_add(self.eye.pages as u8));
        let offset = usize::from(index % 15) * 0x1000;
        let Some(texture) = self.painter.map(page).and_then(|p| p.get(offset..)) else {
            crate::unported("a cap's texture past the level's: the page frame holding what the port doesn't keep");
            return;
        };
        let seen = self.eye.seen(corners, [z], finer::CAP_FAR);
        let units = seen.units;
        let places = program.i16s(CAP_CORNERS, 8);
        let near = program.i16s(CAP_NEAR, 1)[0].wrapping_mul(units);
        let mut all_near = true;
        let mut vertices = [crate::polygons::Vertex::default(); 4];
        for (i, &(lateral, depth)) in seen.at.iter().enumerate() {
            let d = depth.wrapping_sub(30 * units);
            if d.wrapping_sub(near) >= 0 {
                all_near = false;
            }
            vertices[i] = crate::polygons::Vertex {
                x: lateral,
                y: seen.heights[0],
                d,
                u: places[2 * i],
                v: places[2 * i + 1],
            };
        }
        if all_near {
            return;
        }
        let (p, clip) = (self.painter.projection, self.painter.clip);
        let half = |a: i16, b: i16| {
            ((b.wrapping_sub(a).wrapping_add(1) as u16 >> 1) as i16).wrapping_sub(1)
        };
        let screen = crate::polygons::Screen {
            focal_x: p.focal_x,
            focal_y: p.focal_y,
            half_w: half(clip.left, clip.right),
            half_h: half(clip.top, clip.bottom.wrapping_add(1)),
            centre: p.centre,
            horizon: p.horizon,
            units,
        };
        crate::polygons::quad(self.painter.buffer, texture, &vertices, &screen);
    }

    /// `+0C0F1` with a record from the renderer's lists; its flags 2 mirror it. A creature's (its state from
    /// C0h on, a side in its low bits; flags 8000h, a monster's, a side a page): awake. Else its state is a
    /// flat's number (a hit effect's: `+0C118`), its record's flags: 8 (or the record's flags 200h) unlit, 4
    /// its size at a quarter of its depth, 40h its scale 200h; the record's flags 4 awake. Then by its look's
    /// bit 7 `+0C539`. The renderer writes the record (the step's walk finds it): a creature's not awake has
    /// its look set to FFh first; after drawing, unless flags & 2004h, its frame steps (past its look's count
    /// back to 0, and with flags 100h the record let go, flags 4000h); with a speed and not flags 8 it moves
    /// (not ported).
    fn listed(&mut self, k: usize, l: &Listed) {
        let mut l = *l;
        if let Some(j) = l.same_as
            && let Some(&(_, frame, flags, look)) = self.rewritten.iter().rev().find(|r| r.0 == j)
        {
            (l.frame, l.flags, l.look) = (frame, flags, look);
        }
        let mut wrote = false;
        let mut look = Look {
            mirrored: l.flags & 2 != 0,
            scale: l.scale,
            ..Look::default()
        };
        if l.state & 0xC0 != 0xC0 {
            let records = self.sprites.as_ref().map_or(&[][..], |s| s.records);
            let flags = records
                .get(5 * usize::from(l.state) + 3)
                .copied()
                .unwrap_or(0);
            // +0C128: DS:CD97's 8, `+0E37F` after it is drawn (+0C725).
            look.reflected = flags & 2 != 0;
            look.unlit = flags & 8 != 0 || l.flags & 0x200 != 0;
            look.quarter = flags & 4 != 0;
            if flags & 0x40 != 0 {
                look.scale = 0x200;
            }
            look.blended = l.flags & 0x20 != 0 || flags & 0x10 != 0;
            if (l.frame as i8) < 0 {
                // +0C26E: a still flat; no frame step, then the move by its speed as the others' (+0C28F).
                if let Some(picture) = l.picture {
                    self.still(k, &l, picture, &look, flags);
                }
                self.moved_by_speed(k, &l);
                return;
            }
            look.awake = l.flags & 4 != 0;
        } else {
            if l.flags & 4 == 0 {
                (l.look, wrote) = (0xFF, true);
            }
            look.blended = l.flags & 0x20 != 0;
            look.awake = true;
            // +0C1D0: a person's picture (flags without 8000h) is its listing's, by its picture and side.
        }
        if l.look & 0x80 == 0 {
            crate::unported("a listed animation through +0C2CE (a DFA)");
            return;
        }
        if let Some(picture) = l.picture {
            self.cfa(k, &l, picture, &look);
        }
        if l.flags & 0x2004 == 0 {
            // +0C241
            (l.frame, wrote) = (l.frame.wrapping_add(1), true);
            if l.frame > l.look & 0x7F {
                if l.flags & 0x100 != 0 {
                    l.flags = 0x4000;
                    if l.pointer != 0 {
                        crate::unported("a let-go record's +6 (+0E0F5)");
                    }
                }
                l.frame = 0;
            }
        }
        self.moved_by_speed(k, &l);
        if wrote {
            self.rewritten.push((k, l.frame, l.flags, l.look));
            if let Some(f) = &mut self.found {
                f.records.push((k, l.frame, l.flags, l.look));
            }
        }
    }

    /// `+0C290`: a listed record with a speed and without flags 8 moves (the step's walk alone: what it finds the step
    /// applies; the picture's moves nothing).
    fn moved_by_speed(&mut self, k: usize, l: &Listed) {
        if l.speed != 0 && l.flags & 8 == 0 && self.found.is_some() {
            // +0C29E: the speed times 2 times a word, its high word added to x (+0C2AE) and y (+0C2B5). The words
            // are found by BX, the record's own place, less 4FC4h and 4EC4h, where SI, its angle times 2, was meant
            // (the sine table at DS:B03C and its cosines a quarter turn on): quirk `renderer_moves_by_record`.
            let by = |w: i16| ((i32::from(l.speed.wrapping_mul(2) as i16) * i32::from(w)) >> 16) as i16;
            let words = if rrc_runtime::keeps("renderer_moves_by_record") {
                let (sx, sy) = (l.address.wrapping_sub(0x4FC4), l.address.wrapping_sub(0x4EC4));
                match (self.renderer_word(sx), self.renderer_word(sy)) {
                    (Some(x), Some(y)) => Some((x, y)),
                    _ => {
                        crate::unported(&format!(
                            "the renderer moving a record by the words at DS:{sx:04X} and DS:{sy:04X} (+0C2AA): memory \
                             the port doesn't keep there; the record left where it is"
                        ));
                        None
                    }
                }
            } else {
                let sines = crate::movement::sines();
                let at = |i: u16| sines.get(usize::from(i)).copied().unwrap_or(0);
                Some((at(l.angle), at(l.angle.wrapping_add(0x80))))
            };
            if let Some((sx, sy)) = words {
                let (dx, dy) = (by(sx), by(sy));
                if dx != 0 || dy != 0 {
                    if let Some(f) = &mut self.found {
                        f.moved.push((k, dx, dy));
                    }
                    if l.pointer != 0 {
                        crate::unported("the renderer moving a record's light with it (+0C2BF: its +6)");
                    }
                }
            }
        }
    }

    /// `+0C26E` then `+0C746`: a still flat from the renderer's lists (its frame's bit 7: a person dead and gone,
    /// `+022A6`, its body the level's corpse flat, `*ITEM 2`). At the record's own place (+0, +2, +4) with no height
    /// raising it and nothing aside, turned and projected (`+0E032`: its foot); none 20 or nearer; its picture's
    /// width and height (an IMG's +4, +6) × the record's scale (DS:D438: its +16h, 200h by its flat's flag 40h, +0C153)
    /// / 256, projected at its depth (a quarter of it by its flat's flag 4), centred and standing on its foot; culled
    /// at the clip (its left less its width against the right, +0C805); the click test on the record (`+0C4BB`); lit
    /// at its place (`+0B6EB`) unless unlit, 8 bits a pixel from +0Ch, colour 0 left out, never mirrored (+0C889); its
    /// flat's flag 2 the reflection after (+0C8DD).
    fn still(&mut self, k: usize, l: &Listed, picture: &[u8], look: &Look, flags: u8) {
        if flags & 0x40 != 0 {
            // +0C153 wrote 200h into the record's +16h, which +0C234 puts back on the other paths and this one
            // doesn't. The corpse's flat is deadbody.img in every INF, with no flags: nothing writes it.
            crate::unported("a still listed flat of flag 40h: the record's +16h left at 200h (+0C26E)");
        }
        if look.blended {
            crate::unported("a still listed flat drawn through +0953E's rows (+0C16D, +0C746)");
            return;
        }
        let word = |at: usize| {
            u16::from_le_bytes([
                picture.get(at).copied().unwrap_or(0),
                picture.get(at + 1).copied().unwrap_or(0),
            ])
        };
        let (x, z, y) = l.at;
        let Seen { at: [(lateral, depth)], heights: [rz], units } = self.eye.seen_within((x, z, y), l.within);
        if depth <= 20 * units {
            return;
        }
        let p = self.painter.projection;
        let (sx, sy) = p.heights(lateral, rz, depth);
        let (mut left, mut top) = (sx.wrapping_add(p.centre), sy.wrapping_add(p.horizon));
        let depth = if look.quarter {
            ((depth as u16) >> 2) as i16
        } else {
            depth
        };
        let size = (word(4), word(6));
        let (mut w, mut h) = size;
        if look.scale != 0 {
            let scaled = |v: u16| ((u32::from(v) * u32::from(look.scale)) >> 8) as u16;
            (w, h) = (scaled(w), scaled(h));
        }
        let (sw, sh) = p.size(w, h, depth, units);
        if sw <= 0 || sh <= 0 {
            return;
        }
        left = left.wrapping_sub(((sw as u16) >> 1) as i16);
        top = top.wrapping_sub(sh);
        let clip = self.painter.clip;
        if left.wrapping_add(sw) <= clip.left
            || left.wrapping_sub(sw) >= clip.right
            || top >= clip.bottom
            || top.wrapping_add(sh) <= clip.top
        {
            return;
        }
        self.sprite_height = Some(sh as u16);
        self.pick_test((left, top, sw, sh), Pick::Listed(k));
        if !self.painter.paint {
            return;
        }
        // Its picture's EMS context mapped (`+0C746`): the page frame holds a flat's, not a texture page.
        self.painter.mapped = None;
        let lights = self.sprites.as_ref().map_or(&[][..], |s| s.lights);
        let light = if self.eye.unlit || look.unlit {
            None
        } else {
            let level = usize::from(self.eye.lights.plain(x, y));
            lights.get(level * 256..level * 256 + 256)
        };
        sprite(
            self.painter.buffer,
            picture.get(12..).unwrap_or(&[]),
            size,
            (left, top),
            (sw, sh),
            &clip,
            true,
            false,
            light,
            8,
        );
        if look.reflected {
            reflection(self.painter.buffer, (left, top), (sw, sh), &self.painter.clip, p.horizon);
        }
    }

    /// A word of the data segment at DS:`at` where the port keeps it: the last face's steps (DS:BAEE, DS:BAF0, so
    /// DS:BAEF their bytes swapped), and the game's block from DS:BB08 (the level's lights, the moving lights, ...).
    /// None for any other place.
    fn renderer_word(&self, at: u16) -> Option<i16> {
        let s = self.painter.last_steps.to_le_bytes();
        let kept = [s[0], s[1], s[0], s[1]];
        if (0xBAEE..=0xBAF0).contains(&at) {
            let i = usize::from(at - 0xBAEE);
            return Some(i16::from_le_bytes([kept[i], kept[i + 1]]));
        }
        let from = crate::saves::GAME_BLOCK_AT;
        let memory = self.sprites.as_ref().and_then(|s| s.memory)?;
        let block = self.memory.get_or_init(memory);
        let i = usize::from(at.checked_sub(from)?);
        Some(i16::from_le_bytes([*block.get(i)?, *block.get(i + 1)?]))
    }

    /// `+0C539`: a CFA's frame standing at a place. Its height (+2) × the scale (× /256, none at 0) and,
    /// awake, × DS:D434's (× /256) raises it from its foot; its width (+0) × the scale; turned and projected
    /// (`+0E032`), moved aside by +14h, centred (its size at a quarter of its depth when `quarter`); culled
    /// at the clip (its left against the right less its width, as a still flat); the frame (its offset at
    /// +0Ch + 2 × frame) unpacked (`+05B65`, +4 bytes a row), +0Ah bits a pixel through its colours (+4Ch) and,
    /// unless unlit, the light at its place (`+0B6EB`), colour 0 left out (`+078A8`).
    fn cfa(&mut self, k: usize, l: &Listed, picture: &[u8], look: &Look) {
        let word = |at: usize| {
            u16::from_le_bytes([
                picture.get(at).copied().unwrap_or(0),
                picture.get(at + 1).copied().unwrap_or(0),
            ])
        };
        let scaled = |v: u16, by: u32| ((u32::from(v) * by) >> 8) as u16;
        let mut height = word(2);
        if look.scale != 0 {
            height = scaled(height, u32::from(look.scale));
        }
        if look.awake {
            height = scaled(height, AWAKE_HEIGHT);
        }
        let (x, z, y) = l.at;
        let Seen { at: [(lateral, depth)], heights: [rz], units } =
            self.eye.seen_within((x, z.wrapping_sub(height as i16), y), l.within);
        if depth <= 20 * units {
            return;
        }
        let p = self.painter.projection;
        let (sx, sy) = p.heights(lateral.wrapping_add(l.lateral.wrapping_mul(units)), rz, depth);
        let (mut left, top) = (sx.wrapping_add(p.centre), sy.wrapping_add(p.horizon));
        let depth = if look.quarter {
            ((depth as u16) >> 2) as i16
        } else {
            depth
        };
        let mut width = word(0);
        if look.scale != 0 {
            width = scaled(width, u32::from(look.scale));
        }
        let (sw, sh) = p.size(width, height, depth, units);
        if sw <= 0 || sh <= 0 {
            return;
        }
        left = left.wrapping_sub(((sw as u16) >> 1) as i16);
        let clip = self.painter.clip;
        if left.wrapping_add(sw) <= clip.left
            || left.wrapping_sub(sw) >= clip.right
            || top >= clip.bottom
            || top.wrapping_add(sh) <= clip.top
        {
            return;
        }
        self.sprite_height = Some(sh as u16);
        self.pick_test((left, top, sw, sh), Pick::Listed(k));
        if !self.painter.paint {
            return;
        }
        // Its picture's EMS context mapped (`+0C2CE`, `+0C539`): the page frame holds a flat's, not a texture page.
        self.painter.mapped = None;
        let data = usize::from(word(0x0C + 2 * usize::from(l.frame)));
        if data == 0 {
            // A frame its file doesn't have: a monster's attack in the citizens' pictures (quirk
            // load_citizens_over_guards), whose sixth is their last.
            crate::unported(
                "a picture's frame past its file's (quirk load_citizens_over_guards): the original unpacks the \
                 file's head over the memory after its buffer (+05B65 ends only at a count of 0) and goes astray",
            );
        }
        let total = word(4).wrapping_mul(word(2));
        let pixels = unpack(picture.get(data..).unwrap_or(&[]), total);
        let bits = picture.get(0x0A).copied().unwrap_or(8);
        let lights = self.sprites.as_ref().map_or(&[][..], |s| s.lights);
        let light = if self.eye.unlit || look.unlit {
            None
        } else {
            let level = usize::from(self.eye.lights.plain(x, y));
            lights.get(level * 256..level * 256 + 256)
        };
        // +0C6AF: `+0A8EF` runs the hook world_setup puts at DS:CD5A (`+292D8`): a citizen's record (an actor's before
        // the enemies' at DS:0C57, in a state from C0h) is drawn through the light remade by its seed (+12h & 7FFFh).
        let citizen = (l.state & 0xC0 == 0xC0 && l.address < ENEMY_RECORDS).then(|| {
            let province = self.sprites.as_ref().map_or(0, |s| s.province);
            citizen_light(light, l.data & 0x7FFF, province)
        });
        let light = citizen.as_deref().or(light);
        // +078A8: with fewer than 8 bits, its colours through the light (CS:781E), or its colours unlit.
        let table: Option<Vec<u8>> = if bits == 8 {
            light.map(<[u8]>::to_vec)
        } else {
            let colours = picture.get(0x4C..0x4C + (1usize << bits)).unwrap_or(&[]);
            Some(
                colours
                    .iter()
                    .map(|&c| light.map_or(c, |t| t.get(usize::from(c)).copied().unwrap_or(0)))
                    .collect(),
            )
        };
        let size = (word(0), word(2));
        if look.blended {
            sprite_blended(self.painter.buffer, &pixels, size, (left, top), (sw, sh), &clip, look.mirrored, lights, bits);
        } else {
            sprite(
                self.painter.buffer,
                &pixels,
                size,
                (left, top),
                (sw, sh),
                &clip,
                true,
                look.mirrored,
                table.as_deref(),
                bits,
            );
        }
        if look.reflected {
            reflection(self.painter.buffer, (left, top), (sw, sh), &self.painter.clip, self.painter.projection.horizon);
        }
    }

    /// `+0CFBA` from `+0C9FF` (ES the floor): a flat on the floor, its record tested by the map's low byte (as
    /// the code reads it), drawn by the floor's: on a wall's cell one less and the walls' height up, on a
    /// raised platform's one less and on its top (`+0FCB9`).
    fn floor_flat(&mut self, at: u16, floor: u16) {
        let map = self.cells.word(at);
        let [lo, hi] = map.to_le_bytes();
        let (index, height) = if map as i16 > 0 {
            let height = if lo != hi {
                self.cells.box_heights(hi).2
            } else {
                self.cells.wall_height
            };
            ((floor as u8).wrapping_sub(1), height)
        } else {
            (floor as u8, 0)
        };
        self.flat(lo, index, height);
    }

    /// `+0CFBA` (in the walls' walk, `world_flags` & 20h, a flat whose record's first byte isn't positive; in the
    /// floor's, one whose is), then `+0D18E`, `+0C0F1` and `+0C746`: flat `index` (from `flat_base`) at its cell's middle,
    /// `height` up; none 20 or nearer, or 3000 aside and nearer than 500. Its record's first byte raises it (a
    /// flag 20h hangs it from the walls' top); flag 4 makes it 4 times bigger, 40h twice (not a DFA), 8 unlit.
    /// Drawn standing on its place, centred, through the light there (`+0B6EB`), colour 0 left out, the clip's
    /// bottom a row up (+0D21B). A DFA's frame is the world's frame count's (`+0C2CE`).
    fn flat(&mut self, tested: u8, index: u8, height: i16) {
        // +0CFBA: the side's kind is a flat's (DS:CB37, which the next walks see).
        self.kind = 8;
        let Some(s) = &self.sprites else { return };
        let (records, base, pictures, lights, frames, counts) =
            (s.records, s.base, s.pictures, s.lights, s.frames, s.counts);
        let given = s.given.get(usize::from(index)).copied().flatten();
        let record = |n: u16, i: usize| records.get(5 * usize::from(n) + i).copied().unwrap_or(0);
        // +0CFBF: the floor's walk (`world_flags` without 20h) takes the flats whose record's first byte is positive
        // (+0CFEB), the walls' walk the others (+0D014).
        let raised = record(u16::from(tested).wrapping_add(base), 0) as i8 > 0;
        if raised != (self.cells.flags & 0x20 == 0) {
            return;
        }
        let (x, y) = (
            ((self.cell.0 << 7) + 0x40) as i16,
            ((self.cell.1 << 7) + 0x40) as i16,
        );
        let Seen { at: [(lateral, depth)], units, .. } = self.eye.seen([(x, y)], [], finer::FAR);
        if depth <= 20 * units || (lateral.unsigned_abs() / units as u16 >= 3000 && depth as u16 / (units as u16) < 500) {
            return;
        }
        // +0D18E
        let n = u16::from(index).wrapping_add(base);
        let Some(picture) = pictures
            .get(usize::from(n.wrapping_sub(base)))
            .filter(|_| n >= base)
        else {
            return;
        };
        let flags = record(n, 3);
        let mut z = height
            .wrapping_neg()
            .wrapping_add(i16::from(record(n, 0) as i8));
        if flags & 0x20 != 0 {
            z = z.wrapping_sub(self.cells.wall_height);
        }
        // +0D1E1: an animated flat's frames (DS:CA97 by its number, as +0BED8 read them: a DFA's first byte, a
        // CFA's +0Bh | 80h; a still flat's 0) go to DS:D7DE's +0Eh, and its frame is the world's frame count's
        // low byte modulo them (+0D1F5); a still flat's frame is FFh (+0D1A0), its +0Eh the last animated one's.
        let count = counts.get(usize::from(n as u8)).copied().unwrap_or(0);
        let (frame, look) = if count == 0 {
            (0xFF, self.found.as_ref().map_or(0, |f| f.flat_look))
        } else {
            let Some(frame) = frames.checked_rem(count & 0x7F) else {
                crate::unported("an animated flat of no frames (+0D1FD divides by 0)");
                return;
            };
            if let Some(f) = &mut self.found {
                f.flat_look = count;
            }
            (given.filter(|&g| g < count & 0x7F).unwrap_or(frame), count)
        };
        let Some(bytes) = &picture.bytes else {
            crate::unported("a flat whose file isn't there (not loaded: +0F25E)");
            return;
        };
        if flags & 0x10 != 0 {
            crate::unported("a flat drawn by +09546's rows (+0C166)");
            return;
        }
        if count & 0x80 != 0 {
            crate::unported("an animated flat of a CFA (+0C539)");
            return;
        }
        // +0C746, a still flat; +0C2CE, a DFA's (`+0C1E0`): placed alike, but for what is said.
        let animated = count != 0;
        let Seen { at: [(lateral, mut depth)], heights: [rz], units } = self.eye.seen([(x, y)], [z], finer::FAR);
        if depth <= 20 * units {
            return;
        }
        let p = self.painter.projection;
        let (sx, sy) = p.heights(lateral, rz, depth);
        let (mut left, mut top) = (sx.wrapping_add(p.centre), sy.wrapping_add(p.horizon));
        // +0C331: a DFA whose middle is at the clip's right or past it isn't drawn.
        if animated && left >= self.painter.clip.right {
            return;
        }
        if flags & 4 != 0 {
            depth = ((depth as u16) >> 2) as i16;
        }
        let word = |at: usize| {
            u16::from_le_bytes([
                bytes.get(at).copied().unwrap_or(0),
                bytes.get(at + 1).copied().unwrap_or(0),
            ])
        };
        // A DFA's size at +6 and +8 (+0C360), unscaled; an IMG's at +4 and +6, × DS:D438 / 256 (+0C7B8: 200h with
        // its record's flag 40h, +0C14C).
        let (mut w, mut h) = if animated {
            (word(6), word(8))
        } else {
            (word(4), word(6))
        };
        let size = (w, h);
        if !animated && flags & 0x40 != 0 {
            let scaled = |v: u16| ((u32::from(v) * 0x200) >> 8) as u16;
            (w, h) = (scaled(w), scaled(h));
        }
        let (sw, sh) = p.size(w, h, depth, units);
        if sw <= 0 || sh <= 0 {
            return;
        }
        left = left.wrapping_sub(((sw as u16) >> 1) as i16);
        top = top.wrapping_sub(sh);
        let clip = Clip {
            bottom: self.painter.clip.bottom.wrapping_sub(1),
            ..self.painter.clip
        };
        // A still flat's culled at the right by its left less its width (+0C805), a DFA's not (+0C39F).
        if left.wrapping_add(sw) <= clip.left
            || (!animated && left.wrapping_sub(sw) >= clip.right)
            || top >= clip.bottom
            || top.wrapping_add(sh) <= clip.top
        {
            return;
        }
        // +0C3B5, +0C827: its width and height kept (DS:A844, DS:A84C: `text_blink`), as a listed record's.
        self.sprite_height = Some(sh as u16);
        // +0C4BB: a flat (DS:D7DE's record) only if its record's flags bit 0 or its +1 byte.
        if self.cells.flags2 & 0x400 != 0 || flags & 1 != 0 || record(n, 1) != 0 {
            let number = n as u8;
            self.pick_test(
                (left, top, sw, sh),
                Pick::Flat {
                    x: x as u16,
                    z,
                    y: y as u16,
                    number,
                    frame,
                    look,
                    scale: if flags & 0x40 != 0 { 0x200 } else { 0 },
                },
            );
        }
        if !self.painter.paint {
            return;
        }
        // Its picture's EMS context mapped (`+0C2CE`, `+0C539`): the page frame holds a flat's, not a texture page.
        self.painter.mapped = None;
        let light = if self.eye.unlit || flags & 8 != 0 {
            None
        } else {
            let level = usize::from(self.eye.lights.plain(x, y));
            lights.get(level * 256..level * 256 + 256)
        };
        let decoded;
        let pixels = if animated {
            // +0C3C7: the frame decoded into DS:BA54's buffer (`+05656`).
            let Some(d) = dfa_frame(bytes, u16::from(frame)) else {
                crate::unported("a DFA's frame past its frames (+05658: the buffer as it was)");
                return;
            };
            decoded = d;
            &decoded[..]
        } else {
            bytes.get(12..).unwrap_or(&[])
        };
        sprite(
            self.painter.buffer,
            pixels,
            size,
            (left, top),
            (sw, sh),
            &clip,
            true,
            false,
            light,
            8,
        );
        // +0C49A, +0C8DD: DS:CD97's 8, its record's flag 2, before the clip's bottom is put back (+0D222): the view's
        // last row of it isn't mirrored (`loadfar`, a puddle at the player's feet).
        if flags & 2 != 0 {
            reflection(self.painter.buffer, (left, top), (sw, sh), &clip, p.horizon);
        }
    }
}

/// The row table's word `k` (DS:A6A0, 140h a row for the 200 rows) as `+0E37F` reads it: before the table, DS:A69E
/// (DS:9030's copy, the page frame's segment, since the game's start: `+23076`), then the program's zeros, which
/// nothing addresses, for 127 words more; none past those.
fn table_row(k: i16) -> Option<u16> {
    match k {
        0..200 => Some((k as u16).wrapping_mul(0x140)),
        -1 => Some(crate::new_game::PAGE_FRAME),
        -128..-1 => Some(0),
        _ => None,
    }
}

/// `+0E37F`, after a flat whose record's flag 2 is set: over its placed rectangle (`left`, `top`, `width`, `height`:
/// DS:A836, A838, A844, A84C) clipped on the left, the right and the bottom (not the top: `clip_rect` +0, +4, +6), a
/// row at a time from the top, each pixel of colour 1Eh takes the one `mirror` on, then each of 67h the one a row
/// above that. `mirror` is the row table's word at `top - horizon` twice, negated (the row mirrored about the
/// horizon, 2h - y), and 280h less each row on; above the horizon the table's words before it make it E000h's or
/// none (the row itself), so a flat whose top is above the horizon is mirrored about its own top (changes nothing
/// the game does: a drawing slip, the frames have it).
pub(crate) fn reflection(buffer: &mut [u8], (left, top): (i16, i16), (width, height): (i16, i16), clip: &Clip, horizon: i16) {
    let (mut x, mut w, mut h) = (left, width, height);
    if x < clip.left {
        w = w.wrapping_add(x.wrapping_sub(clip.left));
        if w <= 0 {
            return;
        }
        x = clip.left;
    }
    let over = x.wrapping_add(w).wrapping_sub(clip.right);
    if over > 0 {
        w = w.wrapping_sub(over);
        if w <= 0 {
            return;
        }
    }
    let over = top.wrapping_add(h).wrapping_sub(clip.bottom);
    if over > 0 {
        h = h.wrapping_sub(over);
        if h <= 0 {
            return;
        }
    }
    let (Some(start), Some(mirrored)) = (table_row(top), table_row(top.wrapping_sub(horizon))) else {
        crate::unported("a reflection's rows before the row table's known words (+0E3B2, +0E3C6: DS:A6A0 less 100h)");
        return;
    };
    let (mut row, mut mirror) = (start.wrapping_add(x as u16), mirrored.wrapping_mul(2).wrapping_neg());
    for _ in 0..h {
        // +0E3DF: the colour 1Eh's, from the mirrored row; +0E3F3: 67h's, from the row above it.
        for (colour, above) in [(0x1Eu8, 0u16), (0x67, 0x140)] {
            for i in 0..w as u16 {
                let at = usize::from(row.wrapping_add(i));
                let Some(&here) = buffer.get(at) else {
                    crate::unported("a reflection's row past the buffer (+0E3DF: its segment on)");
                    return;
                };
                if here != colour {
                    continue;
                }
                let from = usize::from((at as u16).wrapping_add(mirror).wrapping_sub(above));
                let Some(&pixel) = buffer.get(from) else {
                    crate::unported("a reflection's pixel past the buffer (+0E3E3: its segment on)");
                    return;
                };
                buffer[at] = pixel;
            }
        }
        row = row.wrapping_add(0x140);
        mirror = mirror.wrapping_sub(0x280);
    }
}

/// `+0A7B4`: the view's rectangle copied from the buffer to the screen; with a shift (`view_shift`, a hit's
/// shake) in blocks, 2^|shift| a side (each row of a block its width / 4 dwords), the whole moved by half a
/// block aside and as many rows down (up when negative), each next block in a row a row up (down), each next
/// block row a pixel aside; a block row's blocks from where one would start past the view's last row on are
/// left out.
pub fn copy(buffer: &[u8], screen: &mut [u8], clip: &Clip, shift: i16) {
    if shift != 0 {
        return copy_shaken(buffer, screen, clip, shift);
    }
    for y in clip.top.max(0) as usize..=clip.bottom.max(0) as usize {
        let (from, to) = (
            y * WIDTH + clip.left.max(0) as usize,
            y * WIDTH + clip.right.max(0) as usize + 1,
        );
        if let (Some(src), Some(_)) = (buffer.get(from..to), screen.get(from..to)) {
            screen[from..to].copy_from_slice(src);
        }
    }
}

/// `+0A7B4` with DS:CB68 nonzero (+0A7BE to +0A8B9).
fn copy_shaken(buffer: &[u8], screen: &mut [u8], clip: &Clip, shift: i16) {
    let cl = u32::from(shift.unsigned_abs());
    let half = (1u16.checked_shl(cl).unwrap_or(0) >> 1) as i16;
    let (offset, block_step, row_shift) = if shift < 0 {
        (-half, 320u16, 0xFFFFu16)
    } else {
        (half, 0xFEC0, 1)
    };
    let shr = |v: i16| (v as u16).checked_shr(cl).unwrap_or(0);
    let rows = shr(clip.bottom.wrapping_sub(clip.top).wrapping_add(1));
    let bytes = usize::from(shr(clip.right.wrapping_sub(clip.left).wrapping_add(1)) >> 2) * 4;
    let blocks = 1u16.checked_shl(cl).unwrap_or(0) as u8;
    let row = |y: i16| (y as u16).wrapping_mul(WIDTH as u16);
    let end = row(clip.bottom.wrapping_add(1));
    let mut si = row(clip.top).wrapping_add(clip.left as u16);
    let mut di = si.wrapping_sub(offset as u16).wrapping_add(row(offset));
    for _ in 0..blocks {
        for _ in 0..rows {
            let (row_di, row_si) = (di, si);
            for _ in 0..blocks {
                if di < end {
                    for i in 0..bytes {
                        let from = usize::from(si.wrapping_add(i as u16));
                        if let (Some(&p), Some(to)) = (
                            buffer.get(from),
                            screen.get_mut(usize::from(di.wrapping_add(i as u16))),
                        ) {
                            *to = p;
                        }
                    }
                    (di, si) = (
                        di.wrapping_add(bytes as u16).wrapping_add(block_step),
                        si.wrapping_add(bytes as u16),
                    );
                    if di >= end {
                        break;
                    }
                } else {
                    di = di.wrapping_add(bytes as u16).wrapping_add(block_step);
                    si = si.wrapping_add(bytes as u16);
                }
            }
            (di, si) = (
                row_di.wrapping_add(WIDTH as u16),
                row_si.wrapping_add(WIDTH as u16),
            );
        }
        di = di.wrapping_add(row_shift);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `+0BAF3`: a sliding door moves its texels 200h a step toward the start, a raising one each column's 8 a step
    /// up, a splitting one its halves 100h a step apart; what they leave is 0.
    #[test]
    fn an_opening_door_moves_its_texture() {
        let from: Vec<u8> = (0..0x1000).map(|i| (i % 251) as u8 + 1).collect();
        let slid = opened_texture(&from, 1, 2 * 8);
        assert_eq!(slid[..0xC00], from[0x400..]);
        assert!(slid[0xC00..].iter().all(|&b| b == 0));
        let raised = opened_texture(&from, 2, 3 * 8);
        assert_eq!(raised[64 * 5..64 * 5 + 40], from[64 * 5 + 24..64 * 6]);
        assert!(raised[64 * 5 + 40..64 * 6].iter().all(|&b| b == 0));
        let parted = opened_texture(&from, 3, 8);
        assert_eq!(parted[..0x700], from[0x100..0x800]);
        assert!(parted[0x700..0x900].iter().all(|&b| b == 0));
        assert_eq!(parted[0x900..], from[0x800..0xF00]);
    }

    /// `+0E37F` below the horizon (row 100): colour 1Eh takes the pixel of the row mirrored about it, 67h the one a
    /// row above that; other colours stay; the clip's right cuts the rectangle.
    #[test]
    fn a_reflection_takes_the_mirrored_rows() {
        let mut buffer = vec![0u8; 320 * 200];
        let at = |x: usize, y: usize| y * 320 + x;
        buffer[at(10, 80)] = 7;
        buffer[at(11, 78)] = 9;
        buffer[at(12, 79)] = 5;
        buffer[at(10, 120)] = 0x1E;
        buffer[at(11, 121)] = 0x67;
        buffer[at(12, 121)] = 0x1E;
        buffer[at(13, 121)] = 0x1E;
        let clip = Clip { left: 0, top: 0, right: 13, bottom: 200 };
        reflection(&mut buffer, (10, 120), (4, 2), &clip, 100);
        assert_eq!(buffer[at(10, 120)], 7, "row 120 from row 80");
        assert_eq!(buffer[at(11, 121)], 9, "67h: a row above row 79");
        assert_eq!(buffer[at(12, 121)], 5, "row 121 from row 79");
        assert_eq!(buffer[at(13, 121)], 0x1E, "past the clip's right");
    }

    /// Above the horizon the row table's words before it (none) mirror the flat about its own top.
    #[test]
    fn a_reflection_above_the_horizon_mirrors_about_the_top() {
        let mut buffer = vec![0u8; 320 * 200];
        let at = |x: usize, y: usize| y * 320 + x;
        buffer[at(20, 50)] = 0x1E;
        buffer[at(20, 51)] = 0x1E;
        buffer[at(20, 49)] = 3;
        reflection(&mut buffer, (20, 50), (1, 2), &Clip { left: 0, top: 0, right: 320, bottom: 200 }, 100);
        assert_eq!(buffer[at(20, 50)], 0x1E, "the top row from itself");
        assert_eq!(buffer[at(20, 51)], 3, "the next from the row above the top");
    }

    #[test]
    fn a_repeated_column_tiles_its_texture() {
        // A texture column of 4 texels 1, 2, 3, 4 at offset 0 drawn twice over 8 rows, unlit.
        let mut bytes = vec![0u8; 0x1000];
        bytes[..4].copy_from_slice(&[1, 2, 3, 4]);
        let texture = Segment { bytes: &bytes };
        let mut buffer = vec![0u8; WIDTH * 10];
        let clip = Clip { left: 0, top: 0, right: 319, bottom: 9 };
        let c = Column { x: 0, top: 0, bottom: 8, start: 0, column: 0, light: 0, height: 4, repeat: 2 };
        let how = Drawing { transparent: false, unlit: true };
        column(&mut buffer, &texture, &c, &clip, how, &mut Dither::default());
        let drawn: Vec<u8> = (0..8).map(|r| buffer[r * WIDTH]).collect();
        assert_eq!(drawn, [1, 2, 3, 4, 1, 2, 3, 4]);
    }

    #[test]
    fn a_quad_behind_the_near_plane_is_cut_there() {
        // Its first corner 10 behind the plane, its second 10 in front, 20 to the right: cut at lateral 10,
        // pushed out to 35, leaving 15 of the 20: 48/64 of the texture, its end.
        let mut q = Quad {
            v: [(0, -50, -8), (20, -50, 12), (20, 50, 12), (0, 50, -8)],
        };
        let span = q.clip(1).unwrap();
        assert_eq!(q.v[0], (35, -50, 2), "the cut corner pushed out to 35");
        assert_eq!(q.v[3], (35, 50, 2));
        assert_eq!(
            span,
            Span {
                span: 0xC00,
                first: 0x400
            }
        );
        let mut whole = Quad {
            v: [(0, 0, 5), (20, 0, 9), (20, 0, 9), (0, 0, 5)],
        };
        assert_eq!(
            whole.clip(1),
            Some(Span {
                span: 0x1000,
                first: 0
            })
        );
        let mut behind = Quad {
            v: [(0, 0, 1), (20, 0, 2), (20, 0, 2), (0, 0, 1)],
        };
        assert_eq!(behind.clip(1), None);
    }

    #[test]
    fn a_point_turns_with_the_camera() {
        // A sine table of 640 words: sin at 0 is 0, cos (a quarter turn on) 16384 (a half).
        let mut sines = vec![0i16; 640];
        sines[128] = 16384;
        sines[256] = 0;
        // At angle 0: x' = hi(2x × cos) = x / 2, y' = hi(2y × cos) = y / 2.
        assert_eq!(rotate(&sines, 0, 100, -60), (50, -30));
        let p = Projection {
            focal_x: 160,
            focal_y: 160,
            centre: 160,
            horizon: 73,
        };
        assert_eq!(
            p.corner(10, -50, 30, 1),
            Some((160 + 160, 73 - 266)),
            "pushed out to 30 at the near plane"
        );
        assert_eq!(p.corner(4000, 0, 100, 1), None);
    }

    #[test]
    fn a_face_turned_from_the_camera_is_left_out() {
        // A cell's north side (0) faces north: from a camera north of it, seen; from one south of it, not.
        assert!(!turned_away(64, 1000, (64, 500), 0));
        assert!(turned_away(64, 1000, (64, 1500), 0));
        // Its side at its least x (3, × 40h: C0h) faces the lesser x: seen from a camera there, not from past it.
        assert!(!turned_away(0, 1000, (-100, 1000), 0xC0));
        assert!(turned_away(0, 1000, (100, 1000), 0xC0));
        // The lights' test is the other way round: a light north of a north side is in front of it.
        assert!(!faces(64, 500, (64, 1000), 0));
        assert!(faces(64, 1500, (64, 1000), 0));
    }

    #[test]
    fn a_flat_is_scaled_by_its_steps() {
        // A 2 x 2 picture (1, 0 / 3, 4) at 4 x 4: each texel 2 x 2 (8.8 steps of 128), its 0 left out; from
        // the right when mirrored; through a light table that adds 16.
        let clip = Clip {
            left: 0,
            top: 0,
            right: 319,
            bottom: 145,
        };
        let mut buffer = vec![9u8; WIDTH * 8];
        sprite(
            &mut buffer,
            &[1, 0, 3, 4],
            (2, 2),
            (10, 1),
            (4, 4),
            &clip,
            true,
            false,
            None,
            8,
        );
        let row = |b: &[u8], y: usize| b[y * WIDTH + 10..y * WIDTH + 14].to_vec();
        assert_eq!(
            (row(&buffer, 1), row(&buffer, 3)),
            (vec![1, 1, 9, 9], vec![3, 3, 4, 4])
        );
        let table: Vec<u8> = (0..=255u8).map(|t| t.wrapping_add(16)).collect();
        let mut mirrored = vec![9u8; WIDTH * 8];
        sprite(
            &mut mirrored,
            &[1, 0, 3, 4],
            (2, 2),
            (10, 1),
            (4, 4),
            &clip,
            true,
            true,
            Some(&table),
            8,
        );
        assert_eq!(row(&mirrored, 4), vec![20, 20, 19, 19]);
        // Clipped at the left: the steps start where the clip cuts.
        let mut clipped = vec![9u8; WIDTH * 8];
        sprite(
            &mut clipped,
            &[1, 2, 3, 4],
            (2, 2),
            (-1, 1),
            (4, 4),
            &clip,
            true,
            false,
            None,
            8,
        );
        assert_eq!(clipped[WIDTH..WIDTH + 3].to_vec(), vec![1, 2, 2]);
    }

    #[test]
    fn a_cfa_frame_is_unpacked_by_runs() {
        // 2 bytes copied (01h: 1 + 1), then 3 of 7 (82h: 2 + 1).
        assert_eq!(
            unpack(&[0x01, 0xAA, 0xBB, 0x82, 0x07], 5),
            vec![0xAA, 0xBB, 7, 7, 7]
        );
    }

    #[test]
    fn a_packed_picture_reads_its_pixels_high_bits_first() {
        // 3 x 1 at 3 bits a pixel: 101 000 011 (then 0000000): pixels 5, 0, 3; through colours that add 40.
        let clip = Clip {
            left: 0,
            top: 0,
            right: 319,
            bottom: 145,
        };
        let colours: Vec<u8> = (0..8u8).map(|c| c + 40).collect();
        let mut buffer = vec![9u8; WIDTH * 4];
        sprite(
            &mut buffer,
            &[0b1010_0001, 0b1000_0000],
            (3, 1),
            (0, 0),
            (3, 1),
            &clip,
            true,
            false,
            Some(&colours),
            3,
        );
        assert_eq!(buffer[..3].to_vec(), vec![45, 9, 43], "its 0 left out");
        let mut mirrored = vec![9u8; WIDTH * 4];
        sprite(
            &mut mirrored,
            &[0b1010_0001, 0b1000_0000],
            (3, 1),
            (0, 0),
            (3, 1),
            &clip,
            true,
            true,
            Some(&colours),
            3,
        );
        assert_eq!(mirrored[..3].to_vec(), vec![43, 9, 45]);
    }

    #[test]
    fn a_face_is_lit_by_the_nearest_light() {
        let lights = Lights {
            near: vec![(0, 0, 1300)],
            more: vec![],
            most: 13,
            reaching: 13,
            dark: 14,
            behind: 8,
        };
        // Within half the radius: level 0; 650 + 50 × 2 past it at steps of 50: level 3.
        assert_eq!(lights.level(600, 1300), 0);
        assert_eq!(lights.level(750, 1300), 3);
        assert_eq!(lights.level(1301, 1300), 14, "out of range");
        let (level, span) = lights.face([(0, 100), (0, 750)], -1, false);
        assert_eq!((level, span), (0, 3));
    }

    #[test]
    fn a_face_s_columns_follow_its_edges() {
        // A face 4 columns wide from x 10, its top falling from 0 to 4, its bottom 20; the light 2 levels on.
        let face = Face {
            corners: [(10, 0), (14, 4), (14, 20), (10, 20)],
            texture: 0,
        };
        let (mut s, _) = Stepper::new(&face, 2).unwrap();
        (s.span, s.first, s.tables, s.light) = (0x1000, 0, 0xF000, 0);
        let clip = Clip {
            left: 0,
            top: 0,
            right: 319,
            bottom: 145,
        };
        let first = s.next(&clip, false, false).unwrap();
        assert_eq!(
            first,
            Step::Column {
                x: 10,
                top: 0,
                bottom: 20,
                texture_column: 0,
                light: 0xF000
            }
        );
        let columns: Vec<Step> = std::iter::from_fn(|| s.next(&clip, false, false)).collect();
        assert_eq!(columns.len(), 4, "x 11 to 14");
        // The last step's column: 64 × 64 = 1000h, which `and 0FC0h` wraps to column 0 (as the original).
        assert_eq!(
            columns[3],
            Step::Column {
                x: 14,
                top: 4,
                bottom: 20,
                texture_column: 0,
                light: 0xF200
            }
        );
    }

    #[test]
    fn a_column_stretches_its_texels_through_two_light_tables() {
        // A texture of 4 texels from 0 (1, 2, 3, 4), light tables at 0x100 (adds 0x10) and 0x200 (adds 0x20).
        let mut bytes = vec![0u8; 0x300];
        bytes[..4].copy_from_slice(&[1, 2, 3, 4]);
        for i in 0..256 {
            bytes[0x100 + i] = (i as u8).wrapping_add(0x10);
            bytes[0x200 + i] = (i as u8).wrapping_add(0x20);
        }
        let mut buffer = vec![0u8; WIDTH * 8];
        let clip = Clip {
            left: 0,
            top: 0,
            right: 319,
            bottom: 7,
        };
        let c = Column {
            x: 2,
            top: 0,
            bottom: 8,
            start: 0,
            column: 0,
            light: 0x100,
            height: 4,
            repeat: 0,
        };
        let mut dither = Dither { other: 0x200 };
        assert!(!column(
            &mut buffer,
            &Segment { bytes: &bytes },
            &c,
            &clip,
            Drawing::default(),
            &mut dither
        ));
        let drawn: Vec<u8> = (0..7).map(|y| buffer[y * WIDTH + 2]).collect();
        assert_eq!(
            drawn,
            [0x11, 0x21, 0x12, 0x22, 0x13, 0x23, 0x14],
            "two rows a texel, the tables taking turns"
        );
        assert_eq!(
            buffer[7 * WIDTH + 2],
            0,
            "the clip's bottom row isn't drawn"
        );
        assert_eq!(
            dither.other, 0x100,
            "seven swaps: the column's first table is the other one now"
        );
    }
}
