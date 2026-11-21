//! The clock's day and hour events that need the whole game (`calendar.rs` runs the minute's): the day's
//! (ACD.EXE+01607): the taverns' jobs past their time ended (`+1B338`), `input_flags` & FEFFh, each place's weather
//! rolled again (`roll_weather`, +148F3), and for a knight the worn things mended (`+0172E`); the hour's
//! (`+01622`'s `+1B228`): the palaces' jobs taken, by their kind, past their time (not ported: none is taken yet).

use crate::jobs::{PALACE_JOB, TAVERN_JOB, state};
use crate::{Arena, unported};

/// A knight's class (`+01617`).
const KNIGHT: u8 = 0x11;
/// The player's items: 40 slots (`+18DB2`).
const SLOTS: usize = 0x28;

impl Arena {
    /// The day's event (ACD.EXE+01607).
    pub(crate) fn day_event(&mut self) {
        self.jobs_expired();
        self.movement.input_flags &= 0xFEFF;
        self.weather();
        if self.player.record.class == KNIGHT {
            self.knight_mends();
        }
    }

    /// `+1B338`: each tavern's job whose last minute (+0Ch) is past: one taken (its state 1), its message by its
    /// kind (`+1B5D6`, a template's: not ported); its flags 0.
    fn jobs_expired(&mut self) {
        let minutes = self.clock.minutes;
        for i in 0..4 {
            let r = &self.jobs.tavern[i * TAVERN_JOB..(i + 1) * TAVERN_JOB];
            let end = u32::from_le_bytes([r[0x0C], r[0x0D], r[0x0E], r[0x0F]]);
            if minutes <= end {
                continue;
            }
            match state(r) {
                0 => continue,
                1 => unported("a tavern's job taken and not done in time: its message (ACD.EXE+1B362)"),
                _ => {}
            }
            self.jobs.tavern[i * TAVERN_JOB + 4..i * TAVERN_JOB + 6].fill(0);
        }
    }

    /// `+1B228`: the palaces' jobs taken (state 1), by their kind past their time: not ported.
    pub(crate) fn hour_jobs(&mut self) {
        if (0..4).any(|i| state(&self.jobs.palace[i * PALACE_JOB..]) == 1) {
            unported("a palace's job taken, its hour's check (ACD.EXE+1B24A)");
        }
    }

    /// `+0172E`: as many of the first item slots as items are held (`+18DB2`: flags & 40h), each but those of kind
    /// 2 or 3 (flags' bits 2-3) mended by up to (level + 1) × 10 toward its most.
    fn knight_mends(&mut self) {
        let most = (u16::from(self.player.record.level) + 1).wrapping_mul(0x0A);
        let items = &mut self.player.record.items;
        let held = items.iter().take(SLOTS).filter(|i| i.flags & 0x40 != 0).count();
        for item in items.iter_mut().take(held) {
            if matches!((item.flags & 0x0C) >> 2, 2 | 3) {
                continue;
            }
            let short = item.max_condition.wrapping_sub(item.condition);
            if short == 0 {
                continue;
            }
            item.condition = item.condition.wrapping_add(short.min(most));
        }
    }
}
