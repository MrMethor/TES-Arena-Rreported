//! What a picture between two passes is made of (Rrecreate D317, its `docs/plans/modern-mode.md`, B): where the view goes in a
//! pass, and the pass's screen drawn again with the view on its way. Nothing of the original's: it has no such pictures. The
//! core draws none by itself, a mod asks for them, and drawing one changes nothing of the game's.
//!
//! A pass draws its view first, from where the last one left the player, then moves them (`+0A2B7`). So once a pass has ended,
//! where the next one's view will be from is known, and the pictures up to it come no later than the original's.

use crate::drawn::Drawn;
pub use crate::movement::Held;
use crate::{Arena, Modal, Screen, Stage, planes, view};
use rrc_runtime::present::{Frame, Presentation, Shows};

/// Where a view is seen from, and what its floor and ceiling are cast from (`Tables`: a turn, a jump and a fall build them;
/// an eye raised without them keeps the old ones).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    camera: view::Camera,
    tables: Option<planes::Build>,
}

/// The way of the view through a pass: where the pass drew it from, and where the next will.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    pub from: Eye,
    pub to: Eye,
}

/// Half a turn of `player_angle`'s 512, and half the wilderness's grid: its 128 cells of 128 units go on from the middle as the
/// player comes near its edge, 64 cells of them put elsewhere.
const HALF_TURN: i32 = 256;
const GRID_MOVES: i32 = 64 * 128;
/// The furthest a pass moves the player, in the map's units: a cell. The fastest walk measured is a quarter of one.
const FURTHEST: i32 = 128;

/// `angle` as so many of `player_angle`'s units from -256 to 255.
fn turned(angle: i32) -> i32 {
    (angle + HALF_TURN).rem_euclid(2 * HALF_TURN) - HALF_TURN
}

impl Eye {
    /// Where the view looks, in `player_angle`'s units.
    pub fn angle(&self) -> u16 {
        self.camera.angle
    }

    /// The same looking `by` further round to the right.
    pub fn turned(mut self, by: i32) -> Eye {
        let to = |angle: u16| (i32::from(angle) + by).rem_euclid(2 * HALF_TURN) as u16;
        self.camera.angle = to(self.camera.angle);
        if let Some((_, angle, ..)) = &mut self.tables {
            *angle = to(*angle);
        }
        self
    }
}

impl Way {
    /// How far the pass turned the view, to the right.
    pub fn turns(&self) -> i32 {
        turned(i32::from(self.to.camera.angle) - i32::from(self.from.camera.angle))
    }

    /// The view so much of the way on, 0 to 1.
    pub fn at(&self, part: f64) -> Eye {
        let on = |by: i32| (f64::from(by) * part).round() as i32;
        let moved = |from: i16, to: i16| (i32::from(from) + on(i32::from(to) - i32::from(from))) as i16;
        let round = |from: u16, to: u16| {
            (i32::from(from) + on(turned(i32::from(to) - i32::from(from)))).rem_euclid(2 * HALF_TURN) as u16
        };
        let (from, to) = (self.from.camera, self.to.camera);
        let camera = view::Camera {
            x: moved(from.x, to.x),
            y: moved(from.y, to.y),
            z: moved(from.z, to.z),
            angle: round(from.angle, to.angle),
        };
        let tables = match (self.from.tables, self.to.tables) {
            (Some(from), Some(to)) if from != to => {
                Some((moved(from.0, to.0), round(from.1, to.1), to.2, moved(from.3, to.3)))
            }
            (from, _) => from,
        };
        Eye { camera, tables }
    }
}

impl Arena {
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
        (goes_on && same_walls)
            .then_some(Way { from: Eye { camera: from, tables: drawn }, to: Eye { camera: to, tables: left } })
    }
}

impl Screen {
    /// The screen of `state`'s last pass drawn again as it was then, seen from `eye`: `self` and `frame` are what the pass
    /// found. From where the pass saw it, it is the pass's own, pixel for pixel.
    pub fn seen_from(&self, frame: &Frame, state: &Arena, eye: &Eye) -> Frame {
        let (mut screen, mut frame) = (self.clone(), frame.clone());
        let mut scene = state.scene();
        scene.view_camera = Some(eye.camera);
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

    #[test]
    fn a_way_goes_from_where_the_pass_saw_to_where_the_next_will_by_the_shorter_turn() {
        let eye = |x, z, angle, tables| Eye { camera: view::Camera { x, y: 100, z, angle }, tables };
        let way =
            Way { from: eye(1000, 60, 506, Some((60, 506, 100, 98))), to: eye(1032, 70, 12, Some((60, 12, 100, 98))) };
        assert_eq!((way.turns(), way.at(0.0), way.at(1.0)), (18, way.from, way.to));
        assert_eq!(way.at(0.5), eye(1016, 65, 3, Some((60, 3, 100, 98))));
        assert_eq!(way.at(0.5).turned(-9), eye(1016, 65, 506, Some((60, 506, 100, 98))));
        // The planes' tables not built on the way: they stay as they were.
        let raised = Way { from: eye(0, 60, 0, None), to: eye(0, 70, 0, None) };
        assert_eq!(raised.at(0.5), eye(0, 65, 0, None));
    }
}
