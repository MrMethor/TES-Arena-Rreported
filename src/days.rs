//! The clock's day and hour events that need the whole game (`calendar.rs` runs the minute's): the day's
//! (ACD.EXE+01607): the taverns' jobs past their time ended (`+1B338`), `input_flags` & FEFFh, each place's weather
//! rolled again (`roll_weather`, +148F3), and for a knight the worn things mended (`+0172E`); the hour's
//! (`+01622`'s `+1B228`): the palaces' jobs taken, by their kind, past their time.

use crate::jobs::{PALACE_JOB, TAVERN_JOB, state};
use crate::Arena;

/// A knight's class (`+01617`).
const KNIGHT: u8 = 0x11;
/// A tavern's job past its last minute: its template's key while resting (595h), else DS:6DAC's byte by its kind
/// plus 4FAh.
const RESTING_EXPIRED: u16 = 0x595;
const EXPIRED: u32 = 0x3BA00 + 0x6DAC;
const EXPIRED_KEYS: u16 = 0x4FA;
/// The player's items: 40 slots (`+18DB2`).
const SLOTS: usize = 0x28;

impl Arena {
    /// The day's event (ACD.EXE+01607).
    pub(crate) fn day_event(&mut self, tick: &rrc_runtime::Tick) {
        self.jobs_expired(tick);
        self.movement.input_flags &= 0xFEFF;
        self.weather();
        if self.player.record.class == KNIGHT {
            self.knight_mends();
        }
    }

    /// `+1B338`, DS:8A56 0 while it runs: each tavern's job whose last minute (+0Ch) is past: one taken (its state 1)
    /// told by its kind (`+1B5D6`): while `peaceful` (resting) but of kind 2, 595h; else DS:6DAC's entry for it + 4FAh;
    /// a kind 3's companion out of the party (`+1B5B4`); its flags 0, whatever its state but free.
    fn jobs_expired(&mut self, tick: &rrc_runtime::Tick) {
        let kept = std::mem::replace(&mut self.jobs.done_kept, 0);
        let minutes = self.clock.minutes;
        for i in 0..4 {
            let r = &self.jobs.tavern[i * TAVERN_JOB..(i + 1) * TAVERN_JOB];
            let end = u32::from_le_bytes([r[0x0C], r[0x0D], r[0x0E], r[0x0F]]);
            if minutes <= end {
                continue;
            }
            match state(r) {
                0 => continue,
                1 => {
                    let kind = (u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9;
                    let key = if kind != 2 && self.level.peaceful != 0 {
                        RESTING_EXPIRED
                    } else {
                        let table = rrc_runtime::original::program().bytes(EXPIRED, 8);
                        u16::from(table[usize::from(kind)]) + EXPIRED_KEYS
                    };
                    self.job_expired_message(tick, key, i);
                    if kind == 3 {
                        self.companion_leaves(false, i);
                    }
                }
                _ => {}
            }
            self.jobs.tavern[i * TAVERN_JOB + 4..i * TAVERN_JOB + 6].fill(0);
        }
        self.jobs.done_kept = kept;
    }

    /// `+1B5D6` from the day's check: DS:137E 0, DS:137A `key`, its template's text (`+1BCB4` with AX 2, DS:101C 0: a
    /// variant drawn, its codes filled, lines of 60) in a message box (`+1730C`) in DS:102C's font, colour 60h; with
    /// `player_state` & 20h (a journey) DS:1038's tiles and colour EEh. Its codes take DS:0F72's record, which the day's
    /// check doesn't set (quirk `day_job_message_last_record`; fixed, the job's).
    fn job_expired_message(&mut self, tick: &rrc_runtime::Tick, key: u16, job: usize) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = if rrc_runtime::keeps("day_job_message_last_record") {
            self.recorded_job_codes(true)
        } else {
            self.job_codes(false, job)
        };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        self.texts_made(&text);
        let look = if self.player.state & 0x20 != 0 {
            (crate::sheet_page::FONT, crate::interface::PARCHMENT, 0xEE)
        } else {
            (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60)
        };
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1B228`, each hour, DS:8A56 0 while it runs: the palaces' jobs taken (state 1), by their kind (DS:1244)
    /// against the minutes: a kind 3 (an escort) within the day before its last minute, 1Ah (its companion leaves)
    /// and the job ended, past it 19h ("...tomorrow") once (flags | 1) and the job kept (quirk
    /// `palace_escort_warning_inverted`); a 4 from a day after it, a 5 and a 1 from it, done (flags & 20h) 1Bh,
    /// 1Dh or 1Eh and else nothing, the job ended; a 6 slain (flags & 20h) kept, and it unslain and the rest from
    /// it ended (`+1B3A5`). A message is `+1B5DB`'s (`hour_job_message`), before the job ends.
    pub(crate) fn hour_jobs(&mut self, tick: &rrc_runtime::Tick) {
        let kept = self.jobs.done_kept;
        self.jobs.done_kept = 0;
        let minutes = self.clock.minutes;
        for i in 0..4 {
            let at = i * PALACE_JOB;
            let r = &self.jobs.palace[at..at + PALACE_JOB];
            if state(r) != 1 {
                continue;
            }
            let flags = u16::from_le_bytes([r[4], r[5]]);
            let end = u32::from_le_bytes([r[0x0C], r[0x0D], r[0x0E], r[0x0F]]);
            let kind = (flags & 0xE00) >> 9;
            let done = flags & 0x20 != 0;
            let (message, ended) = match kind {
                3 if minutes < end.wrapping_sub(0x5A0) => (None, false),
                3 => {
                    // +1B26E: `jae` where the time past the last minute is meant (quirk
                    // `palace_escort_warning_inverted`).
                    let late = minutes > end;
                    let leaves = if rrc_runtime::keeps("palace_escort_warning_inverted") { !late } else { late };
                    match (leaves, flags & 1 != 0) {
                        (true, _) => (Some(0x1A), true),
                        (false, true) => (None, false),
                        (false, false) => (Some(0x19), false),
                    }
                }
                4 if minutes < end.wrapping_add(0x5A0) => (None, false),
                4 => (done.then_some(0x1B), true),
                1 | 5 if minutes < end => (None, false),
                5 => (done.then_some(0x1D), true),
                1 => (done.then_some(0x1E), true),
                6 if done => (None, false),
                _ => (None, minutes >= end),
            };
            if let Some(key) = message {
                self.hour_job_message(tick, key, i);
                if key == 0x19 {
                    self.jobs.palace[at + 4] |= 1;
                }
            }
            if ended {
                self.palace_job_ended(i, kind);
            }
        }
        self.jobs.done_kept = kept;
    }

    /// `+1B5DB` (DS:137E 32h): DS:137A `key`, its template's text (`+1BCB4` with AX 2, DS:101C 0: a variant drawn,
    /// its codes filled, lines of 50) in a message box (`+1730C`) in DS:102C's font, colour 60h; with `player_state`
    /// & 20h (a journey) DS:1038's tiles and colour EEh. The codes take DS:0F72's record, the job dealt with last,
    /// not `job`, the one the hour's check is at (quirk `hour_job_message_last_record`; fixed, `job`'s).
    fn hour_job_message(&mut self, tick: &rrc_runtime::Tick, key: u16, job: usize) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = if rrc_runtime::keeps("hour_job_message_last_record") {
            self.recorded_job_codes(true)
        } else {
            self.job_codes(true, job)
        };
        let text = self.template_filled(tick, &variant, &codes, 0x32);
        self.texts_made(&text);
        let look = if self.player.state & 0x20 != 0 {
            (crate::sheet_page::FONT, crate::interface::PARCHMENT, 0xEE)
        } else {
            (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60)
        };
        self.boxed_message_over_view(tick, text, look);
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
