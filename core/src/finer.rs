//! The view drawn finer than the original has it (Rrecreate D317), for the pictures a mod shows between two passes. Nothing of
//! the original's: its arithmetic keeps the view's place, and each corner as seen from it, in whole units of the map (128 a
//! cell) and the angle in 512ths of a turn. A pass moves the view by many of them; a picture between two passes by a few, so
//! rounded so, what should move evenly goes by jumps of up to some pixels. Here the view is anywhere between, and a corner is
//! kept to a sixteenth of a unit where it is near. A pass's own picture is drawn without it, as the original's.

/// Where a picture's view is, in the map's units and `player_angle`'s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    /// The height and the angle its floor and ceiling are cast from (`planes::Build`'s).
    pub built: (f64, f64),
}

/// The furthest a wall's or a flat's corner is kept at, and a cap's, whose clip adds four of them up (`+08839`): in 16 bits.
pub const FAR: f64 = 8000.0;
pub const CAP_FAR: f64 = 3500.0;
/// The most parts a unit is kept in.
const PARTS: i16 = 16;

/// Points as the view sees them (lateral, depth) and heights from it, `units` to a unit of the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen<const N: usize, const M: usize> {
    pub at: [(i16, i16); N],
    pub heights: [i16; M],
    pub units: i16,
}

/// (x, y) turned by `angle` as `view::rotate` turns them: less the unit its two products lose rounded down, half of one each,
/// so that nothing moves over as the view comes to rest.
pub fn turned(angle: f64, x: f64, y: f64) -> (f64, f64) {
    let (sin, cos) = (angle * std::f64::consts::TAU / 512.0).sin_cos();
    (x * cos - y * sin - 1.0, x * sin + y * cos - 1.0)
}

/// A swinging door's side (x, y) `ajar` steps open, 1 to 7 as `+0D344` turns it ((steps + 1) x 16): shut it is at no angle, so the
/// step from there is two steps' turn.
pub fn ajar(ajar: f64, (x, y): (i16, i16)) -> (i16, i16) {
    let angle = if ajar < 1.0 { ajar * 32.0 } else { (ajar + 1.0) * 16.0 };
    let (x, y) = turned(angle, x.into(), y.into());
    // The unit `turned` takes off comes with the turn.
    let less = 1.0 - ajar.min(1.0);
    ((x + less).round() as i16, (y + less).round() as i16)
}

impl Finer {
    /// `points` of the map and heights as the view sees them, kept as fine as they fit under `far`.
    pub fn seen<const N: usize, const M: usize>(
        &self,
        points: [(i16, i16); N],
        heights: [i16; M],
        far: f64,
    ) -> Seen<N, M> {
        let at = points.map(|(x, y)| turned(self.angle, f64::from(x) - self.x, f64::from(y) - self.y));
        let heights = heights.map(|z| f64::from(z) + self.z);
        let most = at.iter().flat_map(|(a, b)| [*a, *b]).chain(heights).fold(0.0, |most: f64, v| most.max(v.abs()));
        let mut units = PARTS;
        while units > 1 && most * f64::from(units) > far {
            units /= 2;
        }
        let kept = |v: f64| (v * f64::from(units)).round() as i16;
        Seen { at: at.map(|(a, b)| (kept(a), kept(b))), heights: heights.map(kept), units }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_moves_as_evenly_as_the_view_turns() {
        // A cell away, a pass of 18 units of angle shown in eight pictures, 160 pixels its depth's own width.
        let across = |angle: f64| {
            let view = Finer { x: 1000.25, y: 1000.5, z: 60.0, angle, built: (60.0, angle) };
            let seen = view.seen([(1040, 1128)], [0], FAR);
            let ((lateral, depth), units) = (seen.at[0], seen.units);
            assert_eq!((units, seen.heights), (16, [960]));
            f64::from(lateral) * 160.0 / f64::from(depth)
        };
        let places: Vec<f64> = (0..=8).map(|k| across(f64::from(k) * 18.0 / 8.0)).collect();
        let steps: Vec<f64> = places.windows(2).map(|two| two[1] - two[0]).collect();
        // Each step the next one's, but for what the turn itself changes.
        assert!(steps.windows(2).all(|two| (two[1] - two[0]).abs() < 0.35), "{steps:?}");
    }

    #[test]
    fn a_door_swings_evenly_from_shut_to_a_quarter_turn() {
        let side = (128, 0);
        assert_eq!(ajar(0.0, side), side);
        // As the original has it at its own steps: the last is a quarter of a turn.
        let (x, y) = ajar(7.0, side);
        assert!(x.abs() <= 1 && (y - 128).abs() <= 1, "{x} {y}");
        let heights: Vec<i16> = (0..=8).map(|k| ajar(f64::from(k) / 4.0, side).1).collect();
        assert!(heights.windows(2).all(|two| (1..=14).contains(&(two[1] - two[0]))), "{heights:?}");
    }

    #[test]
    fn far_corners_are_kept_in_whole_units() {
        let view = Finer { x: 0.0, y: 0.0, z: 60.0, angle: 0.0, built: (60.0, 0.0) };
        let seen = view.seen([(0, 100), (0, 9000)], [], FAR);
        assert_eq!((seen.units, seen.at), (1, [(-1, 99), (-1, 8999)]));
    }
}
