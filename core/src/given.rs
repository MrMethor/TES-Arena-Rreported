//! What a mod shows in place of the pictures the game's animations are at: a flat's, the water's, a creature's. Nothing of the
//! original's. The game keeps its own pictures and goes by them (a creature's blow lands at one), and the core draws them; a mod
//! that is on gives others ([`Arena::give`]), and the pass's screen is drawn again with those ([`Screen::given`]), as every
//! picture between two passes is ([`Screen::seen_from`]).

pub use crate::textures::Flat;
use crate::{Arena, Scene, Screen, Shown, textures, view};
use rrc_runtime::present::{Frame, Presentation, Shows};

/// A pass's pictures. What isn't given is the game's own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Given {
    /// The level's flats' by their place in its list ([`Arena::level_flats`]); none for one that is still.
    pub flats: Vec<Option<u8>>,
    /// The water's or the lava's, 0 to 4.
    pub liquid: Option<u8>,
    /// What the volcano on the horizon goes by, in place of the world's passes: modulo its pictures.
    pub volcano: Option<u16>,
    /// The creatures, the people and what flies as the view draws them, all of them ([`Arena::shown`]'s, with other pictures).
    pub shown: Option<Vec<Shown>>,
}

impl Arena {
    /// The flats of the level the player is in, by their place in its list.
    pub fn level_flats(&self) -> &'static [Flat] {
        textures::level_flats(self.level.inf_key())
    }

    /// The pass that ended is drawn with these; the next with the game's own, unless it is given some again.
    pub fn give(&mut self, given: Given) {
        self.given = Some((self.clock.frames, given));
    }

    /// What was given for the pass that ended last.
    pub(crate) fn given(&self) -> Option<&Given> {
        self.given.as_ref().filter(|(pass, _)| *pass == self.clock.frames).map(|(_, given)| given)
    }
}

impl<'a> Scene<'a> {
    /// Its animations at the pictures a mod gave `state`, if one did.
    pub(crate) fn with_given(mut self, state: &'a Arena) -> Scene<'a> {
        self.given = state.given();
        self.shown = self.given.and_then(|g| g.shown.as_deref()).unwrap_or(self.shown);
        self
    }
}

impl Screen {
    /// The screen of `state`'s last pass drawn again, its animations at the pictures a mod gave: `self` and `frame` are what the
    /// pass found, `drew` what it made. None where drawing it again doesn't make what it was: something else came over it.
    pub fn given(&self, frame: &Frame, state: &Arena, drew: &Frame) -> Option<Frame> {
        let again = |scene: Scene| {
            let (mut screen, mut frame) = (self.clone(), frame.clone());
            screen.draw("play", &scene, &mut frame);
            // What it drew counts for no pass's time.
            drop(screen.work());
            frame
        };
        (again(state.scene()) == *drew).then(|| again(state.scene().with_given(state)))
    }
}

impl Flat {
    /// An animation's pictures that have anything on them, in their order; none of a still flat. Some of the game's files hold
    /// empty ones too (`guard1m.dfa`'s second to fourth).
    pub fn pictures(&self) -> Vec<u8> {
        let Some(bytes) = self.bytes.as_deref().filter(|_| self.animated()) else { return Vec::new() };
        let drawn = |&k: &u8| view::dfa_unpacked(bytes, k.into()).is_some_and(|p| p.iter().any(|&c| c != 0));
        (0..bytes.first().copied().unwrap_or(0)).filter(drawn).collect()
    }

    fn animated(&self) -> bool {
        self.name.rsplit_once('.').is_some_and(|(_, kind)| kind.eq_ignore_ascii_case("dfa"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DFA of 2 by 1: its first picture, then each next one's pieces over it.
    fn dfa(first: [u8; 2], next: &[[u8; 2]]) -> Vec<u8> {
        let mut bytes = vec![next.len() as u8 + 1, 0, 0, 0, 0, 0, 2, 0, 1, 0, 3, 0, 1, first[0], first[1]];
        for p in next {
            bytes.extend([8, 0, 1, 0, 0, 0, 2, 0, p[0], p[1]]);
        }
        bytes
    }

    #[test]
    fn an_animation_s_empty_pictures_are_left_out() {
        let flat = |name: &str, bytes| Flat { name: name.into(), bytes: Some(bytes) };
        let blinking = dfa([5, 6], &[[0, 0], [0, 7], [0, 0]]);
        assert_eq!(flat("guard1m.dfa", blinking.clone()).pictures(), [0, 2]);
        assert_eq!(flat("guard1m.img", blinking).pictures(), [0u8; 0], "a still flat's file isn't read as one");
        assert_eq!(Flat { name: "rat.dfa".into(), bytes: None }.pictures(), [0u8; 0]);
    }

    #[test]
    fn what_was_given_is_for_its_pass_alone() {
        let mut arena = Arena::default();
        arena.give(Given { liquid: Some(3), ..Given::default() });
        assert_eq!(arena.given().and_then(|g| g.liquid), Some(3));
        arena.clock.frames += 1;
        assert_eq!(arena.given(), None);
    }
}
