//! Animations at the speed they were drawn for. The original goes on a picture with each of its passes, whatever it animates and
//! however many pictures that has: on a PC fast enough for 18.2 passes a second a barkeeper's two pictures change places nine
//! times a second, and a man's thirty-two take two seconds. The PCs of its time made five to ten passes a second.
//!
//! Here none goes on more often than every second of the clock's counts, 9.1 times a second, and a few pictures that come round
//! again and again are held longer, so that they take a second. That is near what two other programs found for the same kind of
//! pictures (`notes/view.md`, "Animations"). The passes, the walk and the blows are the game's: it goes by its own pictures, and
//! these are only seen. The weapon in the hand, a person's blow and a spell's pictures stay its own, as a blow is timed by them.

use arena_core::given::{Flat, Given};
use arena_core::{Arena, Screen, Shown};
use rrc_platform::mods::{About, Mod, Now};
use rrc_runtime::present::Frame;
use std::collections::BTreeMap;

/// The clock's counts (18.2 a second) that a picture of what goes by passes is held.
const HELD: u32 = 2;
/// The counts a few pictures take to come round: a second.
const ROUND: u32 = 18;
/// The water's and the lava's five pictures, held so many counts each.
const LIQUID: u32 = 3;
/// The volcano's six pictures.
const VOLCANO: u32 = 3;
/// A pass that took longer than so many counts (a screen was open over the world) moves the pictures on by these.
const LONGEST: u16 = 8;

/// The flats that burn or flow: they flicker, so each picture is held as short as any.
const FLOWING: [&str; 22] = [
    "brazier", "candle", "chaos1", "chaos2", "chaos3", "crystaff", "daltar1", "fire", "firepit1", "ndlamp", "nfount1d",
    "nfount1m", "nfount1t", "nlamp1", "skulcndl", "slamp1", "torchpst", "wcolumn1", "wcolumn2", "wstatue1", "wstatue2",
    "volcan1",
];

/// A creature's record's state: a creature's or a person's by its two high bits, the side it shows in the others. Facing the
/// player, as it is for a blow; and lying dead.
const FACING: u8 = 0xC0;
const DEAD: u8 = 0xC5;
/// A creature's blow, the pictures of its facing side.
const BLOW: std::ops::RangeInclusive<u8> = 8..=11;
/// A walk's pictures, and a fall's.
const STEPS: u32 = 6;
const FALL: u32 = 3;
/// A record's flags: the picture's mirrored, it is no person but a creature, it stands.
const MIRRORED: u16 = 2;
const CREATURE: u16 = 0x8000;
const STANDS: u16 = 1;

#[derive(Default)]
pub struct Animations {
    /// The counts gone by in the world, and the clock at the last pass.
    counts: u32,
    clock: Option<u16>,
    /// The level's flats, and each one's pictures with how long one is held.
    level: Option<&'static [Flat]>,
    flats: Vec<(Vec<u8>, u32)>,
    /// What is seen of each creature and person in view, by its place.
    seen: BTreeMap<usize, Seen>,
    /// The last pass's screen with them, by its number; none where something else is over it.
    drawn: Option<(u64, Option<Frame>)>,
}

/// What a creature or a person is seen at, and the game's picture of it a pass ago.
struct Seen {
    state: u8,
    frame: u8,
    does: Does,
}

enum Does {
    /// What the game has.
    Same,
    /// Walks, from a picture on, for so many counts.
    Walks(u8, u32),
    /// Strikes, the game perhaps done with it; and whether mirrored.
    Strikes(u8, u32, u16),
    /// Falls dead.
    Falls(u32),
}

/// How many counts each picture of a loop of `pictures` is held.
fn held(name: &str, pictures: usize) -> u32 {
    let name = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    if FLOWING.contains(&name.as_str()) { HELD } else { ROUND.div_ceil(pictures.max(1) as u32).max(HELD) }
}

impl Seen {
    /// The game has it at `state` and `frame` now, `by` counts after the last pass: what it is seen at.
    fn goes(was: Option<Seen>, (state, frame, flags): (u8, u8, u16), by: u32) -> Seen {
        let (walks, creature) = (frame < STEPS as u8 && flags & STANDS == 0, flags & CREATURE != 0);
        let does = match was {
            _ if state & FACING != FACING => Does::Same,
            None => Does::Same,
            Some(Seen { state: before, does, .. }) if state == DEAD => match does {
                _ if before != DEAD => Does::Falls(0),
                Does::Falls(at) => Does::Falls(at + by),
                _ => Does::Same,
            },
            Some(Seen { frame: last, does, .. }) if creature => match does {
                Does::Strikes(from, at, mirrored) if !(BLOW.contains(&frame) && frame < last) => {
                    let at = at + by;
                    if u32::from(from) + at / HELD <= u32::from(*BLOW.end()) {
                        Does::Strikes(from, at, mirrored)
                    } else {
                        Does::Same
                    }
                }
                _ if BLOW.contains(&frame) && !(BLOW.contains(&last) && frame > last) => {
                    Does::Strikes(frame, 0, flags & MIRRORED)
                }
                _ => Does::Same,
            },
            Some(Seen { frame: last, does, .. }) if walks => match does {
                Does::Walks(from, at) if frame != last && frame == (last + 1) % STEPS as u8 => {
                    Does::Walks(from, at + by)
                }
                Does::Walks(from, at) if frame == last => Does::Walks(from, at),
                _ => Does::Walks(frame, 0),
            },
            Some(_) => Does::Same,
        };
        Seen { state, frame, does }
    }

    /// As the view is to draw it.
    fn put(&self, shown: &mut Shown) {
        let r = &mut shown.record;
        match self.does {
            Does::Same => {}
            Does::Walks(from, at) => r.frame = ((u32::from(from) + at / HELD) % STEPS) as u8,
            Does::Strikes(from, at, mirrored) => {
                (r.state, r.frame) = (FACING, from + (at / HELD) as u8);
                r.flags = r.flags & !MIRRORED | mirrored;
            }
            Does::Falls(at) => r.frame = (at / HELD).min(FALL - 1) as u8,
        }
    }
}

impl Animations {
    /// The level's flats as they are now.
    fn flats(&mut self, state: &Arena) -> Vec<Option<u8>> {
        let flats = state.level_flats();
        if !self.level.is_some_and(|level| std::ptr::eq(level, flats)) {
            self.level = Some(flats);
            self.flats = flats
                .iter()
                .map(|flat| {
                    let pictures = flat.pictures();
                    let held = held(&flat.name, pictures.len());
                    (pictures, held)
                })
                .collect();
        }
        let at = |(pictures, held): &(Vec<u8>, u32)| {
            let now = (self.counts / held) as usize;
            now.checked_rem(pictures.len()).and_then(|i| pictures.get(i).copied())
        };
        self.flats.iter().map(at).collect()
    }

    /// What is listed for the view as it is seen now, `by` counts after the last pass.
    fn listed(&mut self, state: &Arena, by: u32) -> Vec<Shown> {
        let (mut shown, mut seen) = (state.shown.clone(), BTreeMap::new());
        for s in shown.iter_mut().filter(|s| !s.effect && !s.missile && s.layer.is_none()) {
            let r = &s.record;
            let now = Seen::goes(self.seen.remove(&s.index), (r.state, r.frame, r.flags), by);
            now.put(s);
            seen.insert(s.index, now);
        }
        self.seen = seen;
        shown
    }
}

impl Mod<Arena, Screen> for Animations {
    fn about(&self) -> About {
        About::new("animations", "Animations").either("Original", "Even").on().explains(
            "Original: one picture each game pass, 18 a second, however few an animation has. Even: 9 a second at most, and a \
             short one takes a second.",
        )
    }

    fn off(&mut self, _: &mut Arena) {
        *self = Animations { counts: self.counts, ..Animations::default() };
    }

    fn passed(&mut self, state: &mut Arena, sync: &str) {
        if sync != "play" {
            return;
        }
        let clock = state.clock.pass_start;
        let by = self.clock.replace(clock).map_or(1, |last| clock.wrapping_sub(last).clamp(1, LONGEST));
        let by = u32::from(by);
        self.counts = self.counts.wrapping_add(by);
        let given = Given {
            flats: self.flats(state),
            liquid: Some((self.counts / LIQUID % 5) as u8),
            volcano: Some((self.counts / VOLCANO) as u16),
            shown: Some(self.listed(state, by)),
        };
        state.give(given);
    }

    fn picture(&mut self, now: &Now<Arena, Screen>, frame: &mut Frame) {
        let Some(last) = now.last.filter(|last| last.sync == "play") else { return };
        if self.drawn.as_ref().is_none_or(|(number, _)| *number != last.number) {
            self.drawn = Some((last.number, last.presentation.given(&last.frame, now.state, frame)));
        }
        if let Some((_, Some(drawn))) = &self.drawn {
            *frame = drawn.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a creature is seen at, pass by pass, a count each: (the state's side, the picture).
    fn seen(passes: &[(u8, u8, u16)]) -> Vec<(u8, u8)> {
        let mut was = None;
        let mut all = Vec::new();
        for &(state, frame, flags) in passes {
            let now = Seen::goes(was.take(), (state, frame, flags), 1);
            let record = arena_core::Actor { state, frame, flags, ..Default::default() };
            let mut shown = Shown { record, ..Shown::default() };
            now.put(&mut shown);
            all.push((shown.record.state, shown.record.frame));
            was = Some(now);
        }
        all
    }

    #[test]
    fn a_short_loop_takes_a_second_and_a_long_one_two_counts_a_picture() {
        assert_eq!([2, 3, 4, 6, 8, 12, 32].map(|n| held("any.dfa", n)), [9, 6, 5, 3, 3, 2, 2]);
        assert_eq!(held("TORCHPST.DFA", 4), HELD);
        assert!(FLOWING.iter().all(|name| !name.contains('.') && *name == name.to_ascii_lowercase()));
    }

    #[test]
    fn a_person_walks_at_half_the_game_s_pictures_and_stands_as_the_game_has_it() {
        let walk: Vec<_> = (0..12).map(|i| (0xC1, i % 6, 0)).chain([(0xC1, 6, STANDS)]).collect();
        let frames: Vec<u8> = seen(&walk).iter().map(|s| s.1).collect();
        assert_eq!(frames, [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 0, 6]);
    }

    #[test]
    fn a_creature_s_blow_is_seen_to_its_end_facing_the_player_though_the_game_is_done_with_it() {
        let passes = [
            (0xC2, 3, CREATURE),
            (0xC0, 8, CREATURE),
            (0xC0, 9, CREATURE),
            (0xC0, 10, CREATURE),
            (0xC0, 11, CREATURE),
            (0xC2, 0, CREATURE | MIRRORED),
            (0xC2, 0, CREATURE | MIRRORED),
            (0xC2, 1, CREATURE | MIRRORED),
            (0xC2, 1, CREATURE | MIRRORED),
            (0xC2, 2, CREATURE | MIRRORED),
        ];
        let blow = [(0xC0, 8), (0xC0, 8), (0xC0, 9), (0xC0, 9), (0xC0, 10), (0xC0, 10), (0xC0, 11), (0xC0, 11)];
        assert_eq!(seen(&passes), [&[(0xC2, 3)], &blow[..], &[(0xC2, 2)]].concat());
    }

    #[test]
    fn a_fall_is_seen_slower_and_one_found_dead_lies() {
        let alive = (0xC0, 2, CREATURE);
        let falls = [
            alive,
            (DEAD, 0, CREATURE),
            (DEAD, 1, CREATURE),
            (DEAD, 2, CREATURE),
            (DEAD, 2, CREATURE),
            (DEAD, 2, CREATURE),
        ];
        assert_eq!(seen(&falls).iter().map(|s| s.1).collect::<Vec<_>>(), [2, 0, 0, 1, 1, 2]);
        assert_eq!(seen(&[(DEAD, 2, CREATURE), (DEAD, 2, CREATURE)]), [(DEAD, 2), (DEAD, 2)]);
    }
}
