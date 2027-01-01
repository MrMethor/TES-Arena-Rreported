//! What a picture between two passes is made of (Rrecreate D317, its `docs/plans/modern-mode.md`, B): where the view goes in a
//! pass, and the pass's screen drawn again with the view on its way. Nothing of the original's: it has no such pictures. The
//! core draws none by itself, a mod asks for them, and drawing one changes nothing of the game's.
//!
//! A pass draws its view first, from where the last one left the player, then moves them (`+0A2B7`). So once a pass has ended,
//! where the next one's view will be from is known, and the pictures up to it come no later than the original's.

use crate::drawn::Drawn;
use crate::finer::Finer;
pub use crate::movement::Held;
use crate::{Arena, Modal, Screen, Shown, Stage, movement, planes, view};
use rrc_runtime::present::{Frame, Presentation, Shows};

/// Where a view is seen from, and what its floor and ceiling are cast from (`Tables`: a turn, a jump and a fall build them;
/// an eye raised without them keeps the old ones).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    camera: view::Camera,
    tables: Option<planes::Build>,
    /// Where it is between whole units: none where a pass saw from.
    finer: Option<Finer>,
}

/// The way of the view through a pass: where the pass drew it from, and where the next will.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    pub from: Eye,
    pub to: Eye,
}

/// What else a pass moved: where the one before it drew each of what its view lists (creatures, people, what flies), by its place
/// in that list. A pass moves them and the doors before it draws them, so a picture between two passes has them on the way
/// to where this pass drew them, a pass behind the view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Others {
    from: Vec<Option<[f64; 3]>>,
    doors: bool,
}

/// Half a turn of `player_angle`'s 512, and half the wilderness's grid: its 128 cells of 128 units go on from the middle as the
/// player comes near its edge, 64 cells of them put elsewhere.
const HALF_TURN: i32 = 256;
const GRID_MOVES: i32 = 64 * 128;
/// The furthest a pass moves the player, in the map's units: a cell. The fastest walk measured is a quarter of one.
const FURTHEST: i32 = 128;
/// The furthest a pass moves anything else: in the sessions a creature 35 at most, an arrow or a spell 50; what was put elsewhere 128
/// and more.
const FURTHEST_ELSE: f64 = 96.0;

/// A record's place as the view has it: x, height, y.
fn place(shown: &Shown) -> [f64; 3] {
    let r = &shown.record;
    [(r.x as i16).into(), r.z.into(), (r.y as i16).into()]
}

/// `angle` as so many of `player_angle`'s units from -256 to 255.
fn turned(angle: i32) -> i32 {
    (angle + HALF_TURN).rem_euclid(2 * HALF_TURN) - HALF_TURN
}

/// `angle` as so many of `player_angle`'s units from half a turn left to half a turn right, and as one of its own.
fn signed(angle: f64) -> f64 {
    round(angle + f64::from(HALF_TURN)) - f64::from(HALF_TURN)
}
fn round(angle: f64) -> f64 {
    angle.rem_euclid(f64::from(2 * HALF_TURN))
}

impl Eye {
    /// Where the view looks, in `player_angle`'s units.
    pub fn angle(&self) -> f64 {
        self.finer().angle
    }

    /// Where it is, whole units and what is between them.
    fn finer(&self) -> Finer {
        self.finer.unwrap_or_else(|| {
            let view::Camera { x, y, z, angle } = self.camera;
            let built = self.tables.map_or((z, angle), |(z, angle, ..)| (z, angle));
            let built = (built.0.into(), built.1.into());
            Finer { x: x.into(), y: y.into(), z: z.into(), angle: angle.into(), built }
        })
    }

    /// The eye there, `tables` its walls' height and rows: what goes by whole units (a cell, a light) by those it is past.
    fn there(finer: Finer, tables: Option<(u16, i16)>) -> Eye {
        let whole = |v: f64| v.floor() as i16;
        let (x, y, z) = (whole(finer.x), whole(finer.y), whole(finer.z));
        let tables = tables.map(|(walls, rows)| (whole(finer.built.0), finer.built.1.floor() as u16, walls, rows));
        Eye { camera: view::Camera { x, y, z, angle: finer.angle.floor() as u16 }, tables, finer: Some(finer) }
    }

    /// The same looking `by` further round to the right.
    pub fn turned(self, by: f64) -> Eye {
        let mut finer = self.finer();
        finer.angle = round(finer.angle + by);
        finer.built.1 = round(finer.built.1 + by);
        Eye::there(finer, self.tables.map(|(.., walls, rows)| (walls, rows)))
    }
}

impl Way {
    /// How far the pass turned the view, to the right.
    pub fn turns(&self) -> i32 {
        turned(i32::from(self.to.camera.angle) - i32::from(self.from.camera.angle))
    }

    /// The view so much of the way on, 0 to 1.
    pub fn at(&self, part: f64) -> Eye {
        let (from, to) = (self.from.finer(), self.to.finer());
        let on = |from: f64, to: f64| from + (to - from) * part;
        let turned = |from: f64, to: f64| round(from + signed(to - from) * part);
        let finer = Finer {
            x: on(from.x, to.x),
            y: on(from.y, to.y),
            z: on(from.z, to.z),
            angle: turned(from.angle, to.angle),
            built: (on(from.built.0, to.built.0), turned(from.built.1, to.built.1)),
        };
        let tables = match (self.from.tables, self.to.tables) {
            (Some((.., from)), Some((.., walls, to))) => Some((walls, on(from.into(), to.into()).round() as i16)),
            (from, _) => from.map(|(.., walls, rows)| (walls, rows)),
        };
        Eye::there(finer, tables)
    }
}

impl Others {
    /// Whether anything is on its way.
    pub fn any(&self) -> bool {
        self.doors || self.from.iter().any(Option::is_some)
    }

    /// Each of `shown` so much of its way on, 0 to 1: none where it is still, or wasn't there.
    fn at(&self, shown: &[Shown], part: f64) -> Vec<Option<[f64; 3]>> {
        let on = |from: [f64; 3], to: [f64; 3]| std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part);
        self.from.iter().zip(shown).map(|(from, shown)| from.map(|from| on(from, place(shown)))).collect()
    }
}

impl Arena {
    /// What the last pass moved besides the view, `before` the state it began with.
    pub fn others_way(&self, before: &Arena) -> Others {
        if self.level.inf_key() != before.level.inf_key() {
            return Others::default();
        }
        let same = |a: &Shown, b: &Shown| {
            (a.index, a.missile, a.effect, a.layer) == (b.index, b.missile, b.effect, b.layer)
                && (a.record.data, a.record.picture, a.race) == (b.record.data, b.record.picture, b.race)
        };
        let from = |now: &Shown| {
            let to = place(now);
            let mut from = place(before.shown.iter().rev().find(|then| same(then, now))?);
            // The wilderness's grid moved on under them.
            for i in [0, 2] {
                let by = to[i] - from[i];
                if (by.abs() - f64::from(GRID_MOVES)).abs() <= FURTHEST_ELSE {
                    from[i] += by.signum() * f64::from(GRID_MOVES);
                }
            }
            let near = from.iter().zip(to).all(|(from, to)| (to - from).abs() <= FURTHEST_ELSE);
            (near && from != to).then_some(from)
        };
        // A door on its way, as the view found it: its high byte's low bits, 0Eh for one that stands open. The step a click
        // gives it is one, from shut.
        let moves = |cell: &u16| cell >> 12 == 0xB && !matches!(cell >> 8 & 0x0F, 0 | 0x0E);
        Others { from: self.shown.iter().map(from).collect(), doors: self.scene().map.iter().any(moves) }
    }

    /// The way of the view through the last pass; none where the next goes on elsewhere (a level entered, a spell's place, a
    /// screen opened), or where the pass drew more than its view.
    pub fn view_way(&self) -> Option<Way> {
        let scene = self.scene();
        let plain = scene.stage == Stage::Game
            && scene.modal == Modal::World
            && !scene.live_show
            && !scene.for_vision
            && scene.cinematic.is_none()
            && scene.story.is_none()
            && scene.pass_shows.is_empty()
            && self.level_drawn.is_none()
            && !scene.drawn.iter().any(|d| matches!(d, Drawn::ViewStart { .. } | Drawn::Stops));
        let from = scene.view_camera.filter(|_| plain)?;
        let mut to = scene.camera;
        // The wilderness's grid moved on under the player.
        let along = |from: i16, to: &mut i16| {
            let by = i32::from(*to) - i32::from(from);
            if (by.abs() - GRID_MOVES).abs() <= FURTHEST {
                *to -= (by.signum() * GRID_MOVES) as i16;
            }
            i32::from(*to).abs_diff(i32::from(from)) <= FURTHEST as u32
        };
        let goes_on = along(from.x, &mut to.x) && along(from.y, &mut to.y) && along(from.z, &mut to.z);
        let built = |tables: Option<(i16, u16, u16)>, rows: Option<i16>| {
            tables.zip(rows).map(|((z, angle, walls), rows)| (z, angle, walls, rows))
        };
        let tables = &self.level.tables;
        let (drawn, left) = (built(tables.drawn, tables.drawn_rows), built(tables.built, tables.built_rows));
        let same_walls = match (drawn, left) {
            (Some(drawn), Some(left)) => drawn.2 == left.2,
            _ => true,
        };
        (goes_on && same_walls).then_some(Way {
            from: Eye { camera: from, tables: drawn, finer: None },
            to: Eye { camera: to, tables: left, finer: None },
        })
    }
}

impl Screen {
    /// The screen of `state`'s last pass drawn again as it was then, seen from `eye`, the pointer at the `mouse` where that is
    /// given, and the `others` so much of their way on (0 to 1) where that is: `self` and `frame` are what the pass found. From
    /// where the pass saw it, with its own pointer and the others where it drew them, it is the pass's own, pixel for pixel, but
    /// for the animations a mod gave other pictures ([`crate::given`]).
    pub fn seen_from(
        &self,
        frame: &Frame,
        state: &Arena,
        eye: &Eye,
        mouse: Option<(u16, u16)>,
        others: Option<(&Others, f64)>,
    ) -> Frame {
        let (mut screen, mut frame) = (self.clone(), frame.clone());
        let mut scene = state.scene().with_given(state);
        let on_their_way = others.map(|(others, part)| (others.at(&state.shown, part), part));
        scene.on_their_way = on_their_way.as_ref().map(|(to, part)| (to.as_slice(), *part));
        scene.view_camera = Some(eye.camera);
        if let Some(finer) = eye.finer {
            // The compass and the fog go by the view too, not by the player a pass on.
            scene.finer = Some(finer);
            scene.angle = eye.camera.angle;
            if let Some(fog) = &mut scene.fog_layer {
                (fog.angle, fog.moved) = (eye.camera.angle, (eye.camera.x as u16, eye.camera.y as u16));
            }
        }
        // A pass whose mouse zones didn't run (a jump, a fall) moves no pointer.
        let mut pointer = [0xFFFF; 5];
        if let Some(mouse) = mouse.filter(|_| scene.bar.0 != 0) {
            let on_bar = mouse.1 >= scene.level.view_rect[3];
            if !on_bar {
                pointer = movement::zone_pointer(mouse).unwrap_or(pointer);
            }
            (scene.bar.0, scene.bar_at, scene.pointer) = (if on_bar { 1 } else { 2 }, mouse, &pointer);
        }
        let mut builds = scene.table_builds.to_vec();
        if let Some(build @ (z, angle, walls, rows)) = eye.tables
            && (scene.tables, scene.tables_rows) != (Some((z, angle, walls)), Some(rows))
        {
            builds.push(build);
            (scene.tables, scene.tables_rows) = (Some((z, angle, walls)), Some(rows));
        }
        scene.table_builds = &builds;
        screen.draw("play", &scene, &mut frame);
        // What it drew counts for no pass's time.
        drop(screen.work());
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Actor;

    #[test]
    fn the_others_go_from_where_the_pass_before_drew_them_and_what_was_put_elsewhere_doesnt() {
        let at = |x: u16, index: usize| Shown {
            record: Actor { x, y: 640, z: -4, ..Actor::default() },
            index,
            ..Shown::default()
        };
        let mut before = Arena::default();
        before.shown = vec![at(1000, 16), at(1000, 17), at(1000, 18), at(9300, 19)];
        let mut now = Arena::default();
        // One that stands, one that walks, one put elsewhere, one on the wilderness's grid that moved on, one that wasn't there.
        now.shown = vec![at(1000, 16), at(1010, 17), at(1400, 18), at(1100, 19), at(1000, 20)];
        let others = now.others_way(&before);
        assert!(others.any());
        let half = others.at(&now.shown, 0.5);
        assert_eq!(half, [None, Some([1005.0, -4.0, 640.0]), None, Some([1104.0, -4.0, 640.0]), None]);
        assert_eq!(others.at(&now.shown, 1.0)[1], Some([1010.0, -4.0, 640.0]));
        assert!(!now.others_way(&now.clone()).any());
    }

    #[test]
    fn a_way_goes_from_where_the_pass_saw_to_where_the_next_will_by_the_shorter_turn() {
        let eye = |x, z, angle, tables| Eye { camera: view::Camera { x, y: 100, z, angle }, tables, finer: None };
        let way =
            Way { from: eye(1000, 60, 506, Some((60, 506, 100, 98))), to: eye(1032, 71, 12, Some((60, 12, 100, 98))) };
        assert_eq!((way.turns(), way.at(0.0).camera, way.at(1.0).camera), (18, way.from.camera, way.to.camera));
        let half = way.at(0.5);
        // Whole units for what goes by them, and where it is between them.
        assert_eq!((half.camera, half.tables), (eye(1016, 65, 3, None).camera, Some((60, 3, 100, 98))));
        assert_eq!(half.finer, Some(Finer { x: 1016.0, y: 100.0, z: 65.5, angle: 3.0, built: (60.0, 3.0) }));
        assert_eq!(way.at(0.25).angle(), 510.5);
        let back = half.turned(-9.25);
        assert_eq!((back.angle(), back.camera.angle, back.tables), (505.75, 505, Some((60, 505, 100, 98))));
        // The planes' tables not built on the way: they stay as they were.
        let raised = Way { from: eye(0, 60, 0, None), to: eye(0, 70, 0, None) };
        assert_eq!((raised.at(0.5).camera, raised.at(0.5).tables), (eye(0, 65, 0, None).camera, None));
    }
}
