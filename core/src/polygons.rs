//! The view's textured polygons (M6): the caps of raised platforms and of pits (`+0FF26`), filled by
//! `+07C51`. A quad is cut into four octagons while its farthest corner is twice its nearest's depth or more;
//! each polygon is put in a frustum normalised to the clip (x × focal / half the clip's width, the same for
//! z), clipped there in Q15, projected back and filled row by row, its texture stepped linearly (affine).

use crate::view::WIDTH;

/// A polygon's corner as `+0FF74` makes it: lateral, height (z from the camera) and depth less 30; the
/// texture's u (8.8 columns) and v (bytes: 64 a row).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Vertex {
    pub x: i16,
    pub y: i16,
    pub d: i16,
    pub u: i16,
    pub v: i16,
}

/// How the polygons are put on the screen (`+0FF26`): the focal lengths (DS:CCF4, CCF6), half the clip's
/// width and height less 1 (DS:AF83, AF85), the view's centre and horizon (DS:AF87, AF89).
#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub focal_x: i16,
    pub focal_y: i16,
    pub half_w: i16,
    pub half_h: i16,
    pub centre: i16,
    pub horizon: i16,
    /// How many of the corners' own make a unit of the map (`finer::Finer`; the original's 1).
    pub units: i16,
}

/// A corner in the normalised frustum (`+085AE`'s 12-byte records): x, y, depth, its outcode, u, v.
#[derive(Debug, Clone, Copy, Default)]
struct Clipped {
    x: i16,
    y: i16,
    d: i16,
    code: u8,
    u: i16,
    v: i16,
}

/// The midpoint of two corners, each value's (a + b) >> 1.
fn midpoint(a: &Vertex, b: &Vertex) -> Vertex {
    let m = |p: i16, q: i16| ((i32::from(p) + i32::from(q)) >> 1) as i16;
    Vertex {
        x: m(a.x, b.x),
        y: m(a.y, b.y),
        d: m(a.d, b.d),
        u: m(a.u, b.u),
        v: m(a.v, b.v),
    }
}

/// `+07C51` with 4 corners: nothing with all of them behind the camera; drawn whole when the farthest's depth
/// is under twice the nearest's, else as four octagons, a corner's quarter each (its two edges' midpoints and
/// those between, the centre): v0's, v1's, v3's, v2's.
pub fn quad(buffer: &mut [u8], texture: &[u8], v: &[Vertex; 4], s: &Screen) {
    let depths = v.map(|c| c.d.wrapping_add(30 * s.units));
    let most = depths.iter().copied().fold(-32767i16, i16::max);
    let least = depths.iter().copied().fold(32767i16, i16::min);
    if most < 0 {
        return;
    }
    if least > 0 && (most as u16) / (least as u16) < 2 {
        polygon(buffer, texture, v, s);
        return;
    }
    let m01 = midpoint(&v[0], &v[1]);
    let m12 = midpoint(&v[1], &v[2]);
    let m23 = midpoint(&v[2], &v[3]);
    let m30 = midpoint(&v[3], &v[0]);
    let c = midpoint(&m01, &m23);
    let piece = |a: &Vertex, b: &Vertex, e: &Vertex, f: &Vertex| {
        // From the corner a round: a, a-b, b, b-c, c, c-f, f, f-a.
        [
            *a,
            midpoint(a, b),
            *b,
            midpoint(b, e),
            *e,
            midpoint(e, f),
            *f,
            midpoint(f, a),
        ]
    };
    polygon(buffer, texture, &piece(&v[0], &m01, &c, &m30), s);
    polygon(buffer, texture, &piece(&m01, &v[1], &m12, &c), s);
    polygon(buffer, texture, &piece(&m30, &c, &m23, &v[3]), s);
    polygon(buffer, texture, &piece(&c, &m12, &v[2], &m23), s);
}

/// `+08950`: a normalised corner's outcode: 1 left of x = -d, 2 right of x = d, 4 below y = d, 8 above
/// y = -d; at or behind the eye (d <= 0) 80h with the planes of its side.
fn outcode(x: i16, y: i16, d: i16) -> u8 {
    let neg = d.wrapping_neg();
    if neg < 0 {
        // d > 0.
        if x < neg {
            return if y > d {
                5
            } else if y < neg {
                9
            } else {
                1
            };
        }
        if x > d {
            return if y > d {
                6
            } else if y < neg {
                0x0A
            } else {
                2
            };
        }
        return if y > d {
            4
        } else if y < neg {
            8
        } else {
            0
        };
    }
    if x >= neg {
        if y > d {
            return if y < neg { 0x8E } else { 0x86 };
        }
        return 0x8A;
    }
    if x > d {
        if y > d {
            return if y < neg { 0x8F } else { 0x87 };
        }
        return 0x8B;
    }
    if y > d {
        return if y < neg { 0x8D } else { 0x85 };
    }
    0x89
}

/// `idiv` of `dx << 15` by `cx`: a Q15 share; out of range (or by 0) `+087D4` makes it ±7FFFh, the sign of
/// the dividend's high word xor the divisor.
fn share(dx: i16, cx: i16) -> i16 {
    let dividend = i32::from(dx) << 15;
    match (cx != 0)
        .then(|| dividend / i32::from(cx))
        .filter(|q| i16::try_from(*q).is_ok())
    {
        Some(q) => q as i16,
        None if ((dx >> 1) ^ cx) < 0 => -0x7FFF,
        None => 0x7FFF,
    }
}

/// `imul` then `shl ax, 1` / `rcl dx, 1`: a value moved by its difference × t (Q15).
fn along(base: i16, other: i16, t: i16) -> i16 {
    let product = i32::from(other.wrapping_sub(base)) * i32::from(t);
    base.wrapping_add(((product as u32) << 1 >> 16) as i16)
}

/// The corner where the edge from `inside` to `outside` meets a plane (`+08839` y = d, `+0887B` y = -d,
/// `+088C0` x = d, `+08907` x = -d), its texture moved as far.
fn meet(plane: u8, inside: &Clipped, outside: &Clipped) -> Clipped {
    let (b, s) = (inside, outside);
    let (cx, dx) = match plane {
        4 => (
            s.y.wrapping_sub(b.y).wrapping_sub(s.d).wrapping_add(b.d),
            b.d.wrapping_sub(b.y),
        ),
        8 => (
            b.y.wrapping_add(b.d).wrapping_sub(s.d).wrapping_sub(s.y),
            b.d.wrapping_add(b.y),
        ),
        2 => (
            s.d.wrapping_sub(s.x).wrapping_add(b.x).wrapping_sub(b.d),
            b.x.wrapping_sub(b.d),
        ),
        _ => (
            b.x.wrapping_add(b.d).wrapping_sub(s.d).wrapping_sub(s.x),
            b.d.wrapping_add(b.x),
        ),
    };
    let t = share(dx, cx);
    let (x, y) = (along(b.x, s.x, t), along(b.y, s.y, t));
    let d = match plane {
        4 => y,
        8 => y.wrapping_neg(),
        2 => x,
        _ => x.wrapping_neg(),
    };
    let u = along(b.u, s.u, t);
    let v = if s.v == b.v { b.v } else { along(b.v, s.v, t) };
    Clipped {
        x,
        y,
        d,
        code: outcode(x, y, d),
        u,
        v,
    }
}

/// `+08755`: the polygon clipped against one plane (its outcode bit), from its second corner round to its
/// first: a corner inside kept; one outside gives where its edges to an inside neighbour meet the plane.
fn clip(list: &[Clipped], plane: u8) -> Vec<Clipped> {
    let n = list.len();
    let at = |i: usize| list[i % n];
    let mut out = Vec::new();
    for i in 1..=n {
        let cur = at(i);
        if cur.code & plane == 0 {
            out.push(cur);
            continue;
        }
        let before = at(i - 1);
        if before.code & plane == 0 {
            out.push(meet(plane, &before, &cur));
        }
        let after = at(i + 1);
        if after.code & plane == 0 {
            out.push(meet(plane, &after, &cur));
        }
    }
    out
}

/// `+085AE`: a polygon normalised (x × focal_x / half_w, z × focal_y / half_h, depth + 30), dropped when all
/// its corners are out past one plane, clipped against those any is out past (y = d, y = -d, x = d, x = -d,
/// up to four rounds), projected back (× half / depth + the centre) and filled.
fn polygon(buffer: &mut [u8], texture: &[u8], corners: &[Vertex], s: &Screen) {
    let scale = |v: i16, focal: i16, half: i16| {
        ((i32::from(v) * i32::from(focal)) / i32::from(half)) as i16
    };
    let mut list: Vec<Clipped> = corners
        .iter()
        .map(|c| {
            let (x, y, d) = (
                scale(c.x, s.focal_x, s.half_w),
                scale(c.y, s.focal_y, s.half_h),
                c.d.wrapping_add(30 * s.units),
            );
            Clipped {
                x,
                y,
                d,
                code: outcode(x, y, d),
                u: c.u,
                v: c.v,
            }
        })
        .collect();
    let codes = |l: &[Clipped]| {
        l.iter()
            .fold((0u8, 0xFFu8), |(or, and), c| (or | c.code, and & c.code))
    };
    let (mut or, and) = codes(&list);
    if and != 0 {
        return;
    }
    let mut rounds = 4;
    while or != 0 {
        for plane in [4u8, 8, 2, 1] {
            if or & plane != 0 {
                list = clip(&list, plane);
                let (o, a) = codes(&list);
                or = o;
                if a != 0 || list.is_empty() {
                    return;
                }
            }
        }
        if or != 0 {
            rounds -= 1;
            if rounds == 0 {
                return;
            }
        }
    }
    let projected: Vec<[i16; 4]> = list
        .iter()
        .map(|c| {
            let back =
                |v: i16, half: i16| ((i32::from(v) * i32::from(half)) / i32::from(c.d)) as i16;
            [
                back(c.x, s.half_w).wrapping_add(s.centre),
                back(c.y, s.half_h).wrapping_add(s.horizon),
                c.u,
                c.v,
            ]
        })
        .collect();
    fill(buffer, texture, &projected);
}

/// An edge `+08A60` (the left, back through the corners) or `+089CE` (the right, on) walks: x, u, v in 16.16
/// and their steps a row, the row it ends at.
#[derive(Debug, Clone, Copy, Default)]
struct Edge {
    at: usize,
    end: i16,
    x: i32,
    u: i32,
    v: i32,
    dx: i32,
    du: i32,
    dv: i32,
}

/// `+08AF2`: a projected polygon (x, y, u, v a corner) filled from its top corner (the first at the least
/// row) down: two edges, each to the next corner below the current row; each row from the left edge's x to
/// the right's, u and v stepped by their spans over its width (the integer parts), a texel `(v & FFC0h) +
/// (u >> 8)`, unlit. A row whose right is left of its left draws nothing and leaves the row pointer at its
/// left (the next rows shift: the original's), and the last row isn't drawn.
fn fill(buffer: &mut [u8], texture: &[u8], corners: &[[i16; 4]]) {
    let n = corners.len();
    if n == 0 {
        return;
    }
    let (mut top, mut y) = (0usize, 0x500i16);
    for (i, c) in corners.iter().enumerate() {
        if y > c[1] {
            (y, top) = (c[1], i);
        }
    }
    let mut left_count = n as i32 + 1;
    // +08A60 and +089CE share the count of corners left.
    let next = |from: usize, back: bool, y: i16, count: &mut i32| -> Option<Edge> {
        let mut si = from;
        loop {
            let bx = si;
            si = if back { (si + n - 1) % n } else { (si + 1) % n };
            *count -= 1;
            if *count <= 0 {
                return None;
            }
            let end = corners[si][1];
            if end <= y {
                continue;
            }
            let dy = i32::from(y.wrapping_sub(end));
            let step = |a: i16, b: i16| (i32::from(a.wrapping_sub(b) as u16) << 16) / dy;
            let (b, s) = (corners[bx], corners[si]);
            return Some(Edge {
                at: si,
                end,
                x: i32::from(b[0]) << 16,
                u: i32::from(b[2]) << 16,
                v: i32::from(b[3]) << 16,
                dx: step(b[0], s[0]),
                du: step(b[2], s[2]),
                dv: step(b[3], s[3]),
            });
        }
    };
    let Some(mut left) = next(top, true, y, &mut left_count) else {
        return;
    };
    let Some(mut right) = next(top, false, y, &mut left_count) else {
        return;
    };
    let texel = |at: u16| texture.get(usize::from(at)).copied().unwrap_or(0);
    let (mut du, mut dv) = (0i16, 0i16);
    loop {
        if left_count <= 0 {
            return;
        }
        let rows = (left.end.wrapping_sub(y)).min(right.end.wrapping_sub(y));
        let mut di = (y as i32) * WIDTH as i32;
        y = y.wrapping_add(rows);
        for _ in 0..rows.max(0) {
            let (xl, xr) = ((left.x >> 16) as i16, (right.x >> 16) as i16);
            let (mut u, mut v) = ((left.u >> 16) as i16, (left.v >> 16) as i16);
            di += i32::from(xl);
            let width = xr.wrapping_sub(xl);
            if width >= 0 {
                crate::work::count(crate::work::Kind::CapPixel, width as usize + 1);
                if width > 0 {
                    let span = |r: i32, l: i16| {
                        i32::from(((r >> 16) as i16).wrapping_sub(l)) / i32::from(width)
                    };
                    (du, dv) = (span(right.u, u) as i16, span(right.v, v) as i16);
                }
                for _ in 0..=width {
                    let at = ((v as u16) & 0xFFC0).wrapping_add(u16::from((u as u16 >> 8) as u8));
                    if let Some(p) = usize::try_from(di).ok().and_then(|i| buffer.get_mut(i)) {
                        *p = texel(at);
                    }
                    di += 1;
                    v = v.wrapping_add(dv);
                    u = u.wrapping_add(du);
                }
                di = di - i32::from(xr) + 0x13F;
            }
            left.u = left.u.wrapping_add(left.du);
            left.v = left.v.wrapping_add(left.dv);
            right.u = right.u.wrapping_add(right.du);
            right.v = right.v.wrapping_add(right.dv);
            right.x = right.x.wrapping_add(right.dx);
            left.x = left.x.wrapping_add(left.dx);
        }
        if left.end == y {
            match next(left.at, true, y, &mut left_count) {
                Some(e) => left = e,
                None => return,
            }
        }
        if right.end == y {
            match next(right.at, false, y, &mut left_count) {
                Some(e) => right = e,
                None => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_s_outcode_names_the_planes_it_is_past() {
        assert_eq!(outcode(0, 0, 10), 0);
        assert_eq!(
            (
                outcode(-11, 0, 10),
                outcode(11, 11, 10),
                outcode(0, -11, 10)
            ),
            (1, 6, 8)
        );
        assert_eq!(outcode(0, 0, 0), 0x8A, "at the eye");
    }

    #[test]
    fn a_share_out_of_range_is_saturated() {
        assert_eq!(share(1, 2), 0x4000);
        assert_eq!((share(1, 0), share(-4, 1)), (0x7FFF, -0x7FFF));
        assert_eq!(along(0, 100, 0x4000), 50);
    }

    #[test]
    fn a_square_is_filled_from_its_texture() {
        // A 4 x 2 square on the screen, its texture's rows 0 and 1 (64 bytes a row: v 0 and 64).
        let mut texture = vec![0u8; 4096];
        for (i, t) in texture.iter_mut().enumerate() {
            *t = (i % 64 + (i / 64) * 100) as u8;
        }
        let mut buffer = vec![0xFFu8; WIDTH * 4];
        let corners = [
            [10, 0, 0, 0],
            [14, 0, 4 << 8, 0],
            [14, 2, 4 << 8, 128],
            [10, 2, 0, 128],
        ];
        fill(&mut buffer, &texture, &corners);
        assert_eq!(
            &buffer[10..15],
            &[0, 1, 2, 3, 4],
            "the left edge to the right, both drawn"
        );
        assert_eq!(
            &buffer[WIDTH + 10..WIDTH + 15],
            &[100, 101, 102, 103, 104],
            "v a row on"
        );
        assert_eq!(buffer[2 * WIDTH + 10], 0xFF, "the last row isn't drawn");
    }
}
