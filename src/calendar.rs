//! The game's clock: `game_minutes` counts the game's minutes. The command keys (ACD.EXE+0481E) pass one
//! when the timer count is 90 past the last (ACD.EXE+04BB9); each minute is split into the date
//! (ACD.EXE+01570: years of 518400 minutes from 389, the months' lengths, days, hours, minutes), and a
//! part that changed runs its event: the minute's (ACD.EXE+01644) wears the player out (stamina -11) and
//! counts the minute timers down; the hour's and the day's do more.
//!
//! Ported: the minute, the hour's and day's dispatch, the time of day and the week; the random encounters'
//! rolls are the world's (`encounters.rs`, which `Arena::advance_minutes` runs where the events call them). Not
//! yet: the hour's and the day's own events, spell effects' durations, the auras, collapsing from fatigue.

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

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
    pub creatures: &'a [Creature],
    /// What spells' effects last (`spell_timers`), and the interface to draw again as one runs out.
    pub spell_timers: &'a mut Vec<u8>,
    pub interface_stale: &'a mut bool,
    /// The status effects' step is due (+2EE38, which needs the whole state).
    pub status_due: &'a mut bool,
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

    /// The day's event (ACD.EXE+01607).
    pub fn day(&mut self) {
        unported("the day's event (ACD.EXE+01607)");
    }

    /// The hour's event (ACD.EXE+01622): `+1B228`, then, unless the player tires not (`player_state` & 20h), in the
    /// wilderness or while peaceful (resting), a random encounter's roll (`+1A1BA`): true when it is due.
    pub fn hour(&mut self) -> bool {
        unported("the hour's event (ACD.EXE+1B228)");
        self.player.state & 0x20 == 0
            && (self.flags.world2 & 0x200 != 0 || self.level.peaceful != 0)
    }

    /// The minute's event (ACD.EXE+01644); at its end, which random encounters it rolls: the quests' (`+1A032`)
    /// and, where the location allows, `+1A1BA`.
    pub fn minute_event(&mut self) -> (bool, bool) {
        self.auras();
        // ACD.EXE+2D734: spell effects' durations, for the player and each enemy in use.
        self.spell_timers.resize(0x40 * 9, 0);
        let (own, others) = self.spell_timers.split_at_mut(0x40);
        if crate::spell_effects::spell_durations(&mut self.player.record.flags2, own) {
            *self.interface_stale = true;
        }
        let enemies = self.actors.iter().skip(15).take(8);
        let on_enemy = enemies
            .zip(others.chunks_exact_mut(0x40))
            .any(|(a, _)| {
                a.flags & 0x4000 == 0
                    && self
                        .creatures
                        .get(usize::from(a.data / 1054))
                        .is_some_and(|c| c.flags2 != 0)
            });
        if on_enemy {
            unported("spell effects' durations on an enemy (ACD.EXE+2D75A)");
        }
        // ACD.EXE+2EE38: the 16 entries at DS:0660: the caller's (`status_effects_step`), each minute.
        *self.status_due = true;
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
        if self.level.location_kind != 4
            && self.counts.enemies == 0
            && self.level.peaceful == 0
            && self.player.flags & 0x100 != 0
        {
            unported("ACD.EXE+26B38");
        }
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

    /// ACD.EXE+2A971: a monster with an aura (its race's DS:2DE6 entry FEh) within 200 hurts the player.
    /// The distance it takes is of the monster's own coordinates (the routine reads only AX and BX), so
    /// none is within 200 but at the map's corner: a quirk. The first in range without one ends it.
    fn auras(&self) {
        for actor in self.actors.iter().skip(15) {
            if actor.flags & 0x4000 != 0 || actor.state == 0xC5 {
                continue;
            }
            if crate::combat::distance(actor.x, actor.y) > 200 {
                continue;
            }
            let Some(c) = self.creatures.get(usize::from(actor.data / 1054)) else {
                return;
            };
            let aura = program().bytes(AURAS + u32::from(c.race.wrapping_sub(1)), 1)[0];
            if c.flags & 0x1000 == 0 || aura != 0xFE {
                return;
            }
            unported("an aura's damage (ACD.EXE+2A825)");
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
