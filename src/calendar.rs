//! The game's clock: `game_minutes` counts the game's minutes. The command keys (ACD.EXE+0481E) pass one
//! when the timer count is 90 past the last (ACD.EXE+04BB9); each minute is split into the date
//! (ACD.EXE+01570: years of 518400 minutes from 389, the months' lengths, days, hours, minutes), and a
//! part that changed runs its event: the minute's (ACD.EXE+01644) wears the player out (stamina -11) and
//! counts the minute timers down; the hour's and the day's do more.
//!
//! Ported: the minute, the hour's and day's dispatch, the time of day and the week; the random encounters'
//! rolls are the world's (`encounters.rs`, which `Arena::advance_minutes` runs where the events call them), and
//! the day's and the hour's own events too (`days.rs`).

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::random::Random;
use crate::{Actor, Counts, Creature, Flags, Level, Player};

/// The months' lengths in minutes (DS:4ECE), 12 doublewords.
const MONTHS: u32 = 0x408CE;
/// A monster race's aura (DS:2DE6): FEh hurts.
const AURAS: u32 = 0x3E7E6;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    /// The timer count when the pass began (and one more when it waits twice).
    pub pass_start: u16,
    /// Passes of the world loop.
    pub frames: u16,
    /// `game_minutes`.
    pub minutes: u32,
    /// `game_date`: year, month, day, hour, minute.
    pub date: Vec<u16>,
    /// `game_week`: the minutes / 10080, a byte.
    pub week: u8,
    /// `minute_start`: the timer count at the last minute.
    pub minute_start: u16,
    /// `day_cycle` (the moons') and `time_of_day` (1024ths of a day, for the light).
    pub day_cycle: u16,
    pub time_of_day: u16,
    /// `minute_timers`: counted down each minute.
    pub minute_timers: Vec<u8>,
}

/// What the clock's events see and change.
pub struct Calendar<'a> {
    pub clock: &'a mut Clock,
    pub player: &'a mut Player,
    pub flags: &'a Flags,
    pub level: &'a Level,
    pub counts: &'a Counts,
    pub actors: &'a [Actor],
    pub creatures: &'a mut [Creature],
    /// What spells' effects last (`spell_timers`), and the interface to draw again as one runs out.
    pub spell_timers: &'a mut Vec<u8>,
    pub interface_stale: &'a mut bool,
    /// The levels the minute's level check gained (the level-up's, `Arena::level_gained`).
    pub levels_gained: &'a mut u8,
    /// DS:137F not FFh: a service's door entered by day or its screen running (`places::Town::service`).
    pub service_open: bool,
    pub random: &'a mut Random,
    /// The player's chance against an aura's element (4: its record's +64h, DS:0208).
    pub aura_chance: u8,
}

/// `+26B93` with `+26BFE`: the level an experience makes: the class's number (3276:47AE) x 30/16 a level for the first 9,
/// then x 24/16 for each after.
fn level_reached(experience: u32, class: usize) -> u8 {
    let words = rrc_runtime::original::program().u16s(0x32760 + 0x47AE, 0x20);
    let mut needed = u32::from(words.get(class).copied().unwrap_or_else(|| {
        crate::unported(
            "a class past the table of levels' numbers: the original reads on (ACD.EXE+26B93)",
        );
        0
    }));
    let mut level = 0u32;
    while experience >= needed {
        level += 1;
        if level == 9 {
            break;
        }
        needed = needed.wrapping_mul(0x1E) >> 4;
    }
    if level >= 9 {
        needed = needed.wrapping_mul(0x18) >> 4;
        level = 9;
        while experience >= needed {
            level += 1;
            needed = needed.wrapping_mul(0x18) >> 4;
        }
    }
    level as u8
}

impl Calendar<'_> {
    /// The command keys' minute (ACD.EXE+04BB9): a game minute is due when the timer count is 90 past the last.
    pub fn minute_due(&mut self, tick: &Tick) -> bool {
        let now = tick.inputs.at_site("ACD.EXE+04BB9").u16("timer_count");
        if now.wrapping_sub(self.clock.minute_start) < 90 {
            return false;
        }
        self.clock.minute_start = tick.inputs.at_site("ACD.EXE+04BC5").u16("timer_count");
        true
    }

    /// ACD.EXE+01459's start: one minute more, and the date's parts (+01570) kept: those that changed, in order,
    /// whose events run next (`day`, `hour`, `minute_event`).
    pub fn next_minute(&mut self) -> Vec<usize> {
        self.clock.minutes = self.clock.minutes.wrapping_add(1);
        self.date()
    }

    /// ACD.EXE+01459's end: the light's time and the week.
    pub fn after_minute(&mut self) {
        light(self.clock, self.level.noon_light != 0);
        let m = self.clock.minutes;
        let week = (m / 10080) as u8;
        if week != self.clock.week {
            self.clock.week = week;
            // ACD.EXE+016F0.
            self.player.week_bonus = 0;
        }
    }

    /// ACD.EXE+01570: the date's parts; those that changed, each of which runs its event.
    fn date(&mut self) -> Vec<usize> {
        let minutes = self.clock.minutes;
        let year = (minutes / 518_400) as u16 + 389;
        let mut rest = minutes % 518_400;
        let lengths = program().bytes(MONTHS, 48);
        let mut month = 0u16;
        while let Some(length) = lengths.get(4 * usize::from(month)..4 * usize::from(month) + 4) {
            let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]);
            if rest < length {
                break;
            }
            rest -= length;
            month += 1;
        }
        let parts = [
            year,
            month,
            (rest / 1440) as u16,
            (rest % 1440 / 60) as u16,
            (rest % 60) as u16,
        ];
        let mut changed = Vec::new();
        for (i, part) in parts.into_iter().enumerate() {
            if self.clock.date[i] == part {
                continue;
            }
            self.clock.date[i] = part;
            // The year's and the month's events do nothing (ACD.EXE+01605, +01606).
            if i >= 2 {
                changed.push(i);
            }
        }
        changed
    }

    /// The hour's event (ACD.EXE+01622) after `+1B228` (`days.rs`): unless on a journey (`player_state` & 20h), in
    /// the wilderness or while peaceful (resting), a random encounter's roll (`+1A1BA`): true when it is due.
    pub fn hour(&mut self) -> bool {
        self.player.state & 0x20 == 0
            && (self.flags.world2 & 0x200 != 0 || self.level.peaceful != 0)
    }

    /// The minute's event (ACD.EXE+01644); at its end, which random encounters it rolls: the quests' (`+1A032`)
    /// and, where the location allows, `+1A1BA`.
    /// `+26B38`: a kill's flag off, and the level the experience makes (`+26B93`): above the record's, a new one (not
    /// ported: its health rolls and its screen, +12974).
    fn level_check(&mut self) {
        if self.player.state & 0x20 != 0 {
            return;
        }
        self.player.flags &= !0x100;
        let class = usize::from(self.player.record.class & 0x1F);
        let reached = level_reached(self.player.record.experience, class);
        if reached > self.player.record.level {
            // +26BEA: the record's level the new one, the levels gained for +26B50.
            *self.levels_gained = reached - self.player.record.level;
            self.player.record.level = reached;
        }
    }

    /// The minute's event's start (ACD.EXE+01644): the auras and the spell effects' durations; the status effects
    /// (`+2EE38`, the caller's `status_effects_step`) follow, then `minute_event`.
    pub fn minute_durations(&mut self) {
        self.auras();
        // ACD.EXE+2D734: spell effects' durations, for the player and each enemy in use.
        self.spell_timers.resize(0x40 * 9, 0);
        // +2D769 moves DI past the record's timers only if it has any flags2: with the player's 0, the enemies' are one
        // record lower than where a spell sets them (+2D7B0), and a timer set runs out at the next minute.
        // (quirk `enemy_timers_one_low`)
        let first = if rrc_runtime::keeps("enemy_timers_one_low") {
            usize::from(self.player.record.flags2 != 0)
        } else {
            1
        };
        let (own, _) = self.spell_timers.split_at_mut(0x40);
        if crate::spell_effects::spell_durations(&mut self.player.record.flags2, own) {
            *self.interface_stale = true;
        }
        let others = &mut self.spell_timers[first * 0x40..];
        for (a, timers) in self
            .actors
            .iter()
            .skip(15)
            .take(8)
            .zip(others.chunks_exact_mut(0x40))
        {
            if a.flags & 0x4000 != 0 {
                continue;
            }
            if let Some(c) = self.creatures.get_mut(usize::from(a.data / 1054))
                && crate::spell_effects::spell_durations(&mut c.flags2, timers)
            {
                *self.interface_stale = true;
            }
        }
    }

    /// The minute's event after the status effects: a zero attribute, the timers, the level check, the rest. None
    /// when a level was gained: the level-up runs before the rest (`minute_rest`).
    pub fn minute_event(&mut self) -> Option<(bool, bool)> {
        // ACD.EXE+26864: a zero attribute kills.
        if self.player.record.attributes.contains(&0) {
            unported("the player's death by a zero attribute (ACD.EXE+26B14)");
        }
        // ACD.EXE+1D5AA: the timers.
        let t = &mut self.clock.minute_timers;
        for i in 0..4 {
            if t[i] != 0 {
                t[i] -= 1;
                if t[i] == 0 && t[i + 1] != 0 {
                    t[i + 1] -= 1;
                }
            }
        }
        // +0165D: inside, only while no service's screen runs (DS:137F FFh).
        if (self.level.location_kind != 4 || !self.service_open)
            && self.counts.enemies == 0
            && self.level.peaceful == 0
            && self.player.flags & 0x100 != 0
        {
            self.level_check();
            if *self.levels_gained != 0 {
                return None;
            }
        }
        Some(self.minute_rest())
    }

    /// The minute's event after the level check: the fatigue, and which random encounters it rolls.
    pub fn minute_rest(&mut self) -> (bool, bool) {
        if self.player.state & 0x20 != 0 {
            return (false, false);
        }
        self.fatigue();
        if self.flags.world2 & 0x10 != 0 && self.flags.world2 & 0x4000 == 0 {
            let more = if self.player.record.race == 7 { 12 } else { 30 };
            for _ in 0..more {
                self.fatigue();
                if self.player.record.flags & 0x100 != 0 {
                    return (false, false);
                }
            }
        }
        let kind = self.level.location_kind;
        (
            true,
            kind == 0 || (self.flags.world & 4 == 0 && (kind == 4 || self.level.peaceful == 0)),
        )
    }

    /// ACD.EXE+2A971: a monster with an aura (its race's DS:2DE6 entry FEh) within 200 hurts the player: 3 of element
    /// 4 through `+2A825` on the player's record, taken from its health (DS:01FD) and no more. The distance it takes is
    /// of the monster's own coordinates (the routine reads only AX and BX), so none is within 200 but at the map's
    /// corner (quirk `aura_own_coordinates`). The first in range without one ends it.
    fn auras(&mut self) {
        for actor in self.actors.iter().skip(15) {
            if actor.flags & 0x4000 != 0 || actor.state == 0xC5 {
                continue;
            }
            let (x, y) = if rrc_runtime::keeps("aura_own_coordinates") {
                (actor.x, actor.y)
            } else {
                let at = &self.player.position;
                (actor.x.wrapping_sub(at.x), actor.y.wrapping_sub(at.y))
            };
            if crate::combat::distance(x, y) > 200 {
                continue;
            }
            let Some(c) = self.creatures.get(usize::from(actor.data / 1054)) else {
                return;
            };
            let aura = program().bytes(AURAS + u32::from(c.race.wrapping_sub(1)), 1)[0];
            if c.flags & 0x1000 == 0 || aura != 0xFE {
                return;
            }
            let harm = crate::spell_effects::elemental_rolled(&self.player.record, 3, 4, self.aura_chance, self.random);
            let r = &mut self.player.record;
            r.hp = r.hp.wrapping_sub(harm as u16);
        }
    }

    /// ACD.EXE+29012: 11 stamina a minute, unless peaceful; below 0, a collapse.
    fn fatigue(&mut self) {
        if self.level.peaceful != 0 {
            return;
        }
        let r = &mut self.player.record;
        r.stamina = r.stamina.wrapping_sub(11);
        if (r.stamina as i16) < 0 {
            unported("a collapse from fatigue (ACD.EXE+29024)");
        }
    }
}

/// A path the port doesn't have yet: the comparison shows where it matters.
/// ACD.EXE+016F7: the light's time from the minutes: the day in a cycle of 32, the time of the day in 1024ths; at a
/// level's `noon_light` (the INF's `*CEILING`), the first day's noon (720 minutes).
pub fn light(clock: &mut Clock, noon: bool) {
    let m = if noon { 720 } else { clock.minutes };
    clock.day_cycle = (m / 1440) as u16 & 0x1F;
    clock.time_of_day = (((m % 1440) << 10) / 1440) as u16;
}

fn unported(what: &str) {
    rrc_runtime::note(what);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_takes_more_and_more_experience() {
        let class = 0;
        assert_eq!(level_reached(0, class), 0);
        let mut last = 0;
        for experience in [1_000u32, 10_000, 100_000, 1_000_000, 10_000_000] {
            let level = level_reached(experience, class);
            assert!(level >= last, "at {experience}: {level} after {last}");
            last = level;
        }
        assert!(last > 9, "past the ninth, by the smaller step: {last}");
    }
}
