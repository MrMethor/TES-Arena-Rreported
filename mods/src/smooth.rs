//! Smooth movement: the world shown as often as the display shows a picture, the player's walk and turning placed between
//! where one of the game's passes left them and where the next will (Rrecreate D317, its `docs/plans/modern-mode.md`, B). The
//! game goes on as it did, 18.2 passes a second; what it draws in steps (a creature's legs, a weapon, water) still steps.
//!
//! A pass draws its view, then looks at the keys and moves the player. The pictures after it go where it moved them, which is
//! known by then: they come no later than the original's own. What is left of the wait is from a key to the next pass, up to
//! 55 ms. Turning "at once" leaves that out too: the view turns from the picture after the key on, ahead of the game's, by what
//! the next pass will make of the keys as they are; and a key let go before that pass saw it is let go to the game after it, so
//! that the view needn't turn back. That changes when the game sees the key, by less than a pass, and nothing else.
//!
//! Creatures, people, what flies and the doors are moved by a pass before it draws them: where the next will have them isn't
//! known. They go from where the last pass but one drew them to where the last did, 55 ms behind the original's own pictures.
//!
//! Every picture is seen finer than the original's whole units and 512ths of a turn (`arena_core::between`), at rest too: rounded
//! to those, a view that moves by a few of them a picture jumped by up to some pixels, near walls most.
//!
//! The mouse's pointer is where the mouse is at every picture, with the arrow of the part of the view it is over; the original
//! draws it once a pass. The game has the mouse as it had: a pass reads it when it did.

use arena_core::between::{Eye, Held, Others, Way};
use arena_core::{Arena, Screen};
use rrc_platform::mods::{About, Mod, Now, Options};
use rrc_platform::{Host, KeyStates};
use rrc_runtime::present::Frame;

/// The rates the player can choose, the display's own first.
const RATES: [&str; 9] = ["Display", "30", "40", "60", "75", "90", "120", "144", "240"];
/// How the view turns.
const TURNS: [&str; 2] = ["With the game", AT_ONCE];
const AT_ONCE: &str = "At once";

/// The scan codes of the turning keys, which E0h comes before on a grey one.
const TURNING: [u8; 2] = [0x4B, 0x4D];
const GREY: u8 = 0xE0;

#[derive(Default)]
pub struct Smooth {
    /// The most pictures a second.
    rate: u32,
    /// The last pass seen.
    pass: Option<Pass>,
    /// The view's own turning, while it is at once.
    ahead: Option<Ahead>,
}

/// Where a picture is seen from, where the mouse is in it, and how much of their way on the others are.
type Sight = (Eye, Option<(u16, u16)>, Option<f64>);

/// A pass, and the pictures after it.
struct Pass {
    number: u64,
    /// The way of its view, where there are pictures between it and the next, and what else it moved.
    way: Option<Way>,
    others: Others,
    /// Its screen drawn again is what it was: found where it is first needed.
    again: Option<bool>,
    /// How it was last seen, and the picture.
    shown: Option<(Sight, Frame)>,
}

impl Smooth {
    /// The way of the view through the last pass, or none: it jumped, or it was another loop's.
    fn way(&mut self, now: &Now<Arena, Screen>) -> Option<Way> {
        let last = now.last?;
        if self.pass.as_ref().is_none_or(|pass| pass.number != last.number) {
            let way = if last.sync == "play" { now.state.view_way() } else { None };
            let others = if way.is_some() { now.state.others_way(&last.state) } else { Others::default() };
            self.pass = Some(Pass { number: last.number, way, others, again: None, shown: None });
        }
        self.pass.as_ref()?.way
    }

    /// The last pass's screen, `frame`, seen from `eye`, the pointer where the mouse is now and the others `part` of their way on;
    /// none where drawing it again doesn't make what it was, so that nothing drawn like it would belong after it.
    fn seen(&mut self, now: &Now<Arena, Screen>, frame: &Frame, way: &Way, eye: &Eye, part: f64) -> Option<Frame> {
        let (last, pass) = (now.last?, self.pass.as_mut()?);
        let from = |eye: &Eye, mouse, others| last.presentation.seen_from(&last.frame, now.state, eye, mouse, others);
        let again = *pass.again.get_or_insert_with(|| from(&way.from, None, None) == *frame);
        if !again {
            return None;
        }
        let mouse = now.pointer.map(|(x, y)| (x.max(0) as u16, y.max(0) as u16));
        // At rest one picture is all the pass's.
        let others = pass.others.any().then_some((&pass.others, part));
        let sight = (*eye, mouse, others.map(|(_, part)| part));
        if pass.shown.as_ref().is_none_or(|(shown, _)| *shown != sight) {
            pass.shown = Some((sight, from(eye, mouse, others)));
        }
        pass.shown.as_ref().map(|(_, seen)| seen.clone())
    }
}

impl Mod<Arena, Screen> for Smooth {
    fn about(&self) -> About {
        About::new("smooth", "Smooth movement")
            .one("fps", "FPS cap", &RATES)
            .explains("The most frames a second in the world. Display: as many as the screen shows.")
            .one("turning", "Turning", &TURNS)
            .explains(
                "With the game: the view turns once the game has read the key, up to 55 ms after it. At once: it turns with \
                 the key, and the game may see the key let go up to 55 ms later.",
            )
            .changing(AT_ONCE)
    }

    fn set(&mut self, options: &Options) {
        self.rate = options.one("fps").parse().unwrap_or(u32::MAX);
        match (&mut self.ahead, options.one("turning") == AT_ONCE) {
            (Some(ahead), at_once) => ahead.on = at_once,
            (none, at_once) => *none = at_once.then(|| Ahead { on: true, ..Ahead::default() }),
        }
    }

    fn off(&mut self, _: &mut Arena) {
        self.pass = None;
        if let Some(ahead) = &mut self.ahead {
            ahead.on = false;
        }
    }

    fn input(&mut self, state: &Arena, host: &mut Host) {
        if let Some(ahead) = &mut self.ahead {
            ahead.given(host, state.player.angle, |held| state.would_turn(held));
            if !ahead.on {
                self.ahead = None;
            }
        }
    }

    fn passed(&mut self, _: &mut Arena, _: &str) {
        if let Some(ahead) = &mut self.ahead {
            ahead.passed = true;
        }
    }

    fn rate(&self, now: &Now<Arena, Screen>) -> Option<u32> {
        now.last.filter(|last| last.sync == "play")?;
        Some(self.rate)
    }

    fn picture(&mut self, now: &Now<Arena, Screen>, frame: &mut Frame) {
        let (Some(way), Some(part)) = (self.way(now), now.between()) else {
            if let Some(ahead) = &mut self.ahead {
                ahead.shown = None;
            }
            return;
        };
        let mut eye = way.at(part);
        if let Some(ahead) = &mut self.ahead {
            let takes = now.last.zip(now.next).map_or(1, |(last, next)| next - last.us);
            let next = now.state.would_turn(&ahead.next().is());
            let to = ahead.goes(&Turning { end: way.to.angle(), by: way.turns(), part, next }, (now.us, takes));
            eye = eye.turned(to - eye.angle());
        }
        // At rest too: seen in whole units it would stand up to one of them aside.
        if let Some(seen) = self.seen(now, frame, &way, &eye, part) {
            *frame = seen;
        }
    }
}

/// What the player holds, as the game's handlers have it.
#[derive(Clone, Default)]
struct Holds {
    keys: KeyStates,
    buttons: u8,
    mouse: (u16, u16),
}

impl Holds {
    fn is(&self) -> Held<'_> {
        Held { keys: &self.keys.0, buttons: self.buttons, mouse: self.mouse }
    }
}

/// The game's turning at a picture, in `player_angle`'s units, to the right: the angle the last pass left, how far it turned to
/// it, how much of the time to the next pass is gone, and how far that one will turn with what is held now.
struct Turning {
    end: f64,
    by: i32,
    part: f64,
    next: i32,
}

/// The view's turning ahead of the game's.
#[derive(Default)]
struct Ahead {
    on: bool,
    held: Holds,
    /// Where the view looked at the last picture, and when that was.
    shown: Option<(f64, u64)>,
    /// How far a pass turns, or did last.
    speed: f64,
    /// It turned at the last picture.
    turns: bool,
    /// A pass ended since the devices were last looked at.
    passed: bool,
    /// The keys' bytes and the mouse kept back until the next pass has ended.
    kept: Option<(Vec<u8>, bool)>,
}

/// `angle` as so many units from half a turn left to half a turn right.
fn signed(angle: f64) -> f64 {
    (angle + 256.0).rem_euclid(512.0) - 256.0
}

impl Ahead {
    /// The host's devices before the game has them, which looks at `angle`: what held the turn and is let go while the view is
    /// ahead is kept back until a pass has turned as far.
    fn given(&mut self, host: &mut Host, angle: u16, would_turn: impl Fn(&Held) -> i32) {
        if (std::mem::take(&mut self.passed) || !self.on)
            && let Some((bytes, _)) = self.kept.take()
        {
            host.scancodes.splice(0..0, bytes);
        }
        let mouse = host.mouse.map_or(self.held.mouse, |(x, y)| (x.max(0.0) as u16, y.max(0.0) as u16));
        let mut now = Holds { keys: self.held.keys.clone(), buttons: host.buttons, mouse };
        now.keys.take(&host.scancodes);
        let was = would_turn(&self.held.is());
        // Turned past the game as far as a picture shows.
        let past = self.shown.filter(|_| self.on).map_or(0.0, |(shown, _)| signed(shown - f64::from(angle)));
        let ends = past * f64::from(was.signum()) >= 0.5 && would_turn(&now.is()) == 0;
        if let Some((bytes, button)) = &mut self.kept {
            // Kept still: what comes meanwhile of the same key or button is as if it hadn't been let go.
            bytes.append(&mut keep_back(&mut host.scancodes));
            if *button {
                (host.buttons, host.mouse) = (host.buttons | 1, Some(at(self.held.mouse)));
            }
        } else if ends {
            let button = self.held.buttons & 1 != 0;
            let bytes = if button { Vec::new() } else { keep_back(&mut host.scancodes) };
            if button {
                (host.buttons, host.mouse) = (host.buttons | 1, Some(at(self.held.mouse)));
            }
            self.kept = Some((bytes, button));
        } else {
            self.held = now;
            return;
        }
        self.held.keys.take(&host.scancodes);
        self.held.buttons = host.buttons;
    }

    /// What the next pass will see held: what is kept back it has once a pass has ended.
    fn next(&self) -> Holds {
        let mut held = self.held.clone();
        if let Some((bytes, button)) = self.kept.as_ref().filter(|_| self.passed) {
            held.keys.take(bytes);
            held.buttons &= !u8::from(*button);
        }
        held
    }

    /// The view turns on to the picture at `us`, `takes` the time between two passes: the angle it looks at then.
    fn goes(&mut self, game: &Turning, (us, takes): (u64, u64)) -> f64 {
        let end = game.end;
        // The game's own by now, from where the pass left it.
        let own = -f64::from(game.by) * (1.0 - game.part);
        let (mut past, since) = match self.shown.filter(|_| self.on) {
            Some((angle, at)) => (signed(angle - end), us.saturating_sub(at)),
            None => (own, 0),
        };
        let speeds = [game.next.unsigned_abs(), game.by.unsigned_abs()].map(f64::from);
        let fastest = speeds[0].max(speeds[1]);
        if fastest > 0.0 {
            self.speed = fastest;
        }
        // To where the next pass will turn, never slower than the game's own.
        let left = f64::from(game.next) - past;
        let gone = since as f64 / takes.max(1) as f64;
        // As it begins, no more than since the pass: the view would come to where the next pass turns before that is made.
        let gone = if self.turns { gone } else { gone.min(game.part) };
        let by = left.clamp(-self.speed * gone, self.speed * gone);
        self.turns = by != 0.0;
        past += by;
        let angle = (end + past).rem_euclid(512.0);
        self.shown = Some((angle, us));
        angle
    }
}

/// Where the mouse is, as a host gives it.
fn at((x, y): (u16, u16)) -> (f32, f32) {
    (f32::from(x), f32::from(y))
}

/// The turning keys' bytes taken out of `bytes`, a grey key's E0h with its own.
fn keep_back(bytes: &mut Vec<u8>) -> Vec<u8> {
    let (mut kept, mut left, mut grey) = (Vec::new(), Vec::new(), false);
    for byte in bytes.drain(..) {
        if byte == GREY {
            grey = true;
            continue;
        }
        let to = if TURNING.contains(&(byte & 0x7F)) { &mut kept } else { &mut left };
        to.extend(std::mem::take(&mut grey).then_some(GREY));
        to.push(byte);
    }
    left.extend(grey.then_some(GREY));
    *bytes = left;
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pass's time (µs), and how far it turns.
    const PASS: u64 = 54_925;
    const TURN: i32 = 18;

    /// The right turning key held from `down` to `up` (µs), `rate` pictures a second, a pass made in a frame of the window's of
    /// its own or `with` the next picture's: the view's angles at the pictures, with their times, and the game's angle in the
    /// end.
    fn turned((down, up): (u64, u64), rate: u64, on: bool, with: bool) -> (Vec<(u64, f64)>, u16) {
        let mut ahead = Ahead { on, ..Ahead::default() };
        let (mut keys, mut angle, mut by, mut last) = (KeyStates::default(), 500u16, 0, 0);
        let turns = |held: &Held| if held.keys[0x4D] != 0 { TURN } else { 0 };
        let mut shown = Vec::new();
        let (mut picture, mut pass, mut was) = (0, PASS, 0);
        while picture < 12 * PASS {
            let us = if with { picture } else { picture.min(pass) };
            let mut host = Host { us, ..Host::default() };
            for (at, bytes) in [(down, [GREY, 0x4D]), (up, [GREY, 0xCD])] {
                if (was..us).contains(&at) {
                    host.scancodes.extend(bytes);
                }
            }
            was = us;
            ahead.given(&mut host, angle, turns);
            keys.take(&host.scancodes);
            if us >= pass {
                by = turns(&Held { keys: &keys.0, buttons: 0, mouse: (0, 0) });
                angle = (angle + by as u16) % 512;
                (last, pass) = (pass, pass + PASS);
                ahead.passed = true;
            }
            if us == picture {
                let part = (us - last) as f64 / PASS as f64;
                let next = turns(&ahead.next().is());
                shown.push((us, ahead.goes(&Turning { end: angle.into(), by, part, next }, (us, PASS))));
                picture += 1_000_000 / rate;
            }
        }
        (shown, angle)
    }

    /// The steps of the view from one picture to the next, with the time each ends at.
    fn steps(shown: &[(u64, f64)]) -> Vec<(u64, f64)> {
        shown.windows(2).map(|two| (two[1].0, signed(two[1].1 - two[0].1))).collect()
    }

    #[test]
    fn turning_at_once_begins_at_the_next_picture_goes_evenly_and_ends_where_the_game_is() {
        for rate in [60, 144] {
            let frame = 1_000_000 / rate;
            let each = f64::from(TURN) * frame as f64 / PASS as f64;
            for (from, with) in (0..22).map(|n| (n / 2, n % 2 == 1)) {
                for held in [10_000, 40_000, 90_000, 222_000, 300_500] {
                    let (down, up) = (2 * PASS + from * 5_000, 2 * PASS + from * 5_000 + held);
                    let (shown, angle) = turned((down, up), rate, true, with);
                    let steps = steps(&shown);
                    let shows: Vec<_> = steps.iter().filter(|(_, by)| *by != 0.0).collect();
                    let case = format!("{rate} Hz, down {down}, up {up}, with {with}: {shows:.2?}");
                    assert!(steps.iter().all(|(_, by)| *by >= 0.0), "a picture back, {case}");
                    // What no picture shows apart.
                    let turns: Vec<_> = steps.iter().filter(|(_, by)| by.abs() > 0.5).collect();
                    if turns.len() < 2 {
                        // Tapped between two looks at the keys: nobody saw it, the game neither.
                        assert!(held < frame && angle == 500 && turns.is_empty(), "{case}");
                        continue;
                    }
                    assert!(turns.iter().all(|(_, by)| *by > 0.0 && *by <= each + 0.01), "a jump, {case}");
                    // Even, but for the first and the last.
                    let on = &turns[1..turns.len() - 1];
                    assert!(on.iter().all(|(_, by)| (by - each).abs() < 0.01), "uneven, {case}");
                    assert!(turns[0].0 <= down + 2 * frame, "late, {case}");
                    assert!(turns[turns.len() - 1].0 <= up + PASS + 2 * frame, "on and on, {case}");
                    assert!((shown[shown.len() - 1].1 - f64::from(angle)).abs() < 0.001, "{case}");
                }
            }
        }
    }

    #[test]
    fn turning_with_the_game_is_its_own_with_the_pictures_between() {
        let (shown, angle) = turned((3 * PASS + 20_000, 7 * PASS + 20_000), 60, false, false);
        // Four passes saw the key; the first of them at 4, and the view goes on from it to the fifth.
        assert_eq!(angle, (500 + 4 * TURN as u16) % 512);
        let turns: Vec<_> = steps(&shown).into_iter().filter(|(_, by)| by.abs() > 0.001).collect();
        assert!(turns[0].0 >= 4 * PASS && turns[0].0 <= 4 * PASS + 34_000, "{turns:?}");
        assert!(turns.iter().all(|(at, by)| *by > 0.0 && *at <= 8 * PASS + 17_000), "{turns:?}");
    }

    #[test]
    fn a_key_kept_back_is_the_turning_key_alone_and_comes_back_whole() {
        let mut bytes = vec![0x1E, GREY, 0xCD, GREY, 0xC8, 0x9E];
        assert_eq!(keep_back(&mut bytes), [GREY, 0xCD]);
        assert_eq!(bytes, [0x1E, GREY, 0xC8, 0x9E]);
    }
}
