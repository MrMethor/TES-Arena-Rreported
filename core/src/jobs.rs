//! The day's jobs (roadmap phase 10; notes/systems.md, "Jobs"): as a town is entered (`level_entered`'s +046CE), on
//! a new day (`day_cycle` not DS:0FC8), `+1AC98` clears the jobs not taken (`+1AD5F`) and makes new ones from a seed of
//! the BIOS's clock (`+09D60`), the game's random state kept: by a draw below 20 under the player's level a palace's
//! (DS:0E6E, 4 of 34h bytes: not ported), else up to 4 taverns' (DS:0DCA, 4 of 29h: `+1B6A4`), each from a tavern of
//! the town's list to a tavern, a store, a temple or the mages' guild (`+1B728`), its reward and its time.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// A tavern's job's record, and a palace's.
pub const TAVERN_JOB: usize = 0x29;
pub const PALACE_JOB: usize = 0x34;
/// "You sense the %qmn is nearby." (`+04BA4`).
const SENSED: u16 = 0x5A6;
/// DS:6D0B: the palaces' jobs' pairs of a level and a value (`+1B1A7`).
const LEVELS: u32 = 0x3BA00 + 0x6D0B;
/// The tables a palace's job of kind 0 is drawn from: DS:6CE2 (what is delivered, +6) and DS:6CE8 (the faction it
/// goes to, +2Eh), NUL-ended thresholds (`+1B597`); DS:6CF1, pairs of a draw's most and where it goes; DS:6D67,
/// seven kinds of store it isn't sent to; DS:6DA4 (3) and DS:6DA7 (5, for faction 7), thresholds of a draw below 20;
/// DS:6DB0, three factions against each (+22h).
const VALUE_DRAW: u32 = 0x3BA00 + 0x6CE2;
const FACTION_DRAW: u32 = 0x3BA00 + 0x6CE8;
const WHERE_DRAW: u32 = 0x3BA00 + 0x6CF1;
const STORES_LEFT_OUT: u32 = 0x3BA00 + 0x6D67;
const AGAINST_DRAW: u32 = 0x3BA00 + 0x6DA4;
const AGAINST_DRAW_7: u32 = 0x3BA00 + 0x6DA7;
const AGAINST: u32 = 0x3BA00 + 0x6DB0;
/// An escort's (kind 3): DS:6CFB, the level's thresholds (15 9 4 0); DS:6CFF, three values for each.
const ESCORT_LEVELS: u32 = 0x3BA00 + 0x6CFB;
const ESCORT_VALUES: u32 = 0x3BA00 + 0x6CFF;
/// The enemies' actors' first (DS:0C57, 1Ch an actor from DS:0AB3).
const ENEMY_ACTORS: usize = 15;
/// DS:82E6: a captured one's words ("%nc gives up his fight, ...").
const CAPTURED: u32 = 0x3BA00 + 0x82E6;
/// DS:6E0A: a rescued one's words ("%oth, a rescuer from %tq %fq! ...").
const RESCUED: u32 = 0x3BA00 + 0x6E0A;
/// DS:6DF4: the offsets of the cells around one in the map (words: -258, -256, -254, -2, 2, 254, 256, 258).
const BESIDE: u32 = 0x3BA00 + 0x6DF4;
/// DS:0A7E: 8 entries of 6 bytes (a place's id, a byte, the minute it ends) whose palace's jobs `+1B42E` clears.
const ENDINGS: usize = 8;

/// The jobs: DS:0FC8, DS:0DCA and DS:0E6E (mapped), DS:0A7E (read).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Jobs {
    /// DS:0FC8: the `day_cycle` the jobs were made on.
    pub day: u16,
    /// The seed they were made from (DS:A836, a scratch other code shares: not mapped).
    pub seed: u32,
    /// DS:0DCA: the taverns' 4 records: +0 the seed, +4 the flags (bits 6-7 its state: 0 free, 2 offered, 1 and 3
    /// taken; 9-11 its kind; 12-15 where it goes), +6 a draw, +8 its time (the day's noon), +0Ch a day after, +10h
    /// the tavern it is offered at (the list's entry), +14h where it goes, +18h the reward, +1Ch FFh, +1Eh the seed
    /// then (<< 2, its low bit a draw), +24h and +25h the place's id, +26h to +28h the third kind's.
    pub tavern: Vec<u8>,
    /// DS:0E6E: the palaces' 4 records.
    pub palace: Vec<u8>,
    /// DS:0A7E: the palaces' jobs' endings.
    pub endings: Vec<u8>,
    /// DS:0F3E: a job done outside its town, kept (`+1A996`: 34h bytes from its record, a tavern's past it into the
    /// next), which the codes take while DS:8A56 is 1 (`+2EAA3`); DS:8A56: 1 once one was (`+1A9A3`).
    #[serde(default = "done_record")]
    pub done: Vec<u8>,
    #[serde(default)]
    pub done_kept: u8,
    /// DS:0F72: the record the codes take a job's from (`+2EAA3`), the job dealt with last: the one made (`+1ACF2`,
    /// `+1AD41`), offered or done (`+1A8A8`, `+1AA66`), ended at its palace (`+1AA18`), tried by a quest's encounter
    /// (`+1A08B`), found by a rumor (`+200B2`), or each looked at on a dungeon's last level (`+1B91F`). A data
    /// segment offset: the taverns' records from DS:0DCA, the palaces' from DS:0E6E; the program's DS:0DCA at first, 0
    /// from a new game (`+13E21` clears it).
    #[serde(default = "first_record")]
    pub record: u16,
}

fn done_record() -> Vec<u8> {
    vec![0; PALACE_JOB]
}

fn first_record() -> u16 {
    TAVERN_RECORDS
}

/// Where the taverns' and the palaces' records are in the data segment (DS:0F72's values).
pub(crate) const TAVERN_RECORDS: u16 = 0x0DCA;
pub(crate) const PALACE_RECORDS: u16 = 0x0E6E;

/// Job `job`'s record's place in the data segment, a palace's or a tavern's.
pub(crate) fn record_of(palace: bool, job: usize) -> u16 {
    if palace {
        PALACE_RECORDS + (job * PALACE_JOB) as u16
    } else {
        TAVERN_RECORDS + (job * TAVERN_JOB) as u16
    }
}

impl Jobs {
    /// The record DS:0F72 points at (`record`), a tavern's or a palace's; from a new game, DS:0's own bytes.
    pub(crate) fn current(&self) -> Vec<u8> {
        let from = |records: &[u8], first: u16| records.get(usize::from(self.record - first)..).map(<[u8]>::to_vec);
        let found = match self.record {
            TAVERN_RECORDS..PALACE_RECORDS => from(&self.tavern, TAVERN_RECORDS),
            PALACE_RECORDS.. => from(&self.palace, PALACE_RECORDS),
            at => Some(rrc_runtime::original::program().bytes(0x3BA00 + u32::from(at), PALACE_JOB).to_vec()),
        };
        let mut job = found.unwrap_or_default();
        job.resize(job.len().max(PALACE_JOB), 0);
        job
    }
}

impl Default for Jobs {
    fn default() -> Self {
        Jobs {
            day: 0,
            seed: 0,
            tavern: vec![0; 4 * TAVERN_JOB],
            palace: vec![0; 4 * PALACE_JOB],
            endings: vec![0xFF; ENDINGS * 6],
            done: done_record(),
            done_kept: 0,
            record: TAVERN_RECORDS,
        }
    }
}

/// DS:6D99: the template of a job done, by its kind (another town's seven, then the town's own seven).
const DONE_TEXTS: u32 = 0x3BA00 + 0x6D99;
/// The party's portraits (DS:0FD4, nine: the player's first, then companions', FFh none).
const PORTRAITS: usize = 0x0FD4;
/// A palace's door, as `+1A8D9` takes it.
const PALACE_DOOR: u16 = 0xAAAA;
/// Where a job goes that is a dungeon's (`+1B4A6`: its flags' bits 12 to 15).
const TO_DUNGEON: u16 = 7;
/// DS:6D27: a job's dungeon's names, by its +32h ("%at of %dnl", "%dnl's %at", "%mn's Lair").
const DUNGEON_NAMES: u32 = 0x3BA00 + 0x6D27;
/// An offer's acceptance's texts (`+1ABBC`): 56Dh, a dungeon's 56Ch, with the flags' 100h 56Fh.
const ACCEPTED: u16 = 0x56D;
const ACCEPTED_DUNGEON: u16 = 0x56C;
const ACCEPTED_FLAGGED: u16 = 0x56F;

/// An entry of DS:6CA2's queue (`+1B66C`: 4 bytes each, DS:0AB0 its count): a template's key byte (an offer's, or a
/// job done's negated) and its record (a tavern's or a palace's, by its place among the four).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Queued {
    pub key: u8,
    pub palace: bool,
    pub job: usize,
}

/// `+1B492`: a record's state (its flags' bits 6 and 7).
pub fn state(record: &[u8]) -> u16 {
    (u16::from_le_bytes([record[4], record[5]]) & 0xC0) >> 6
}

fn dword(r: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])
}

fn set_dword(r: &mut [u8], at: usize, v: u32) {
    r[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn set_flags(r: &mut [u8], v: u16) {
    r[4..6].copy_from_slice(&v.to_le_bytes());
}

fn flags(r: &[u8]) -> u16 {
    u16::from_le_bytes([r[4], r[5]])
}

impl Arena {
    /// `+1AC98`: on a new day, the jobs cleared and made again (see the module's top); the game's random state kept.
    pub(crate) fn jobs_of_the_day(&mut self, tick: &Tick) {
        if self.jobs.tavern.len() < 4 * TAVERN_JOB {
            self.jobs = crate::jobs::Jobs::default();
        }
        if self.clock.day_cycle == self.jobs.day {
            return;
        }
        let kept = self.random.seed;
        // +1ACAE: the town's lists again (the same as at its entry).
        self.jobs_cleared();
        self.jobs.day = self.clock.day_cycle;
        // +09D60: the BIOS's clock.
        let low = tick.inputs.at_site("ACD.EXE+09D6A").u16("bios_clock");
        let high = tick.inputs.at_site("ACD.EXE+09D6D").u16_at("bios_clock", 1);
        // As it is, where `random_reseed` (+06FC7) makes it odd: 0, midnight's first count, draws nothing but 0.
        let even = rrc_runtime::keeps("job_seed_not_made_odd");
        let seed = u32::from(high) << 16 | u32::from(low) | u32::from(!even);
        self.random.seed = seed;
        self.jobs.seed = seed;
        if self.location.province == 8 {
            self.random.seed = kept;
            return;
        }
        if self.random.below(0x14) < u16::from(self.player.record.level)
            && let Some(i) = (0..4).find(|&i| state(&self.jobs.palace[i * PALACE_JOB..]) == 0)
        {
            // +1ACF2: the first free palace's record (`+1B4BC`; with none free the taverns' are made instead), DS:0F72
            // it (the job offered, which the palace's offer and the talk set again before they read it), its time
            // and seed, +1ADA2's job; no tavern's that day.
            self.jobs.record = record_of(true, i);
            let time = self.job_time();
            let r = &mut self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB];
            set_dword(r, 8, time);
            set_dword(r, 0, seed);
            self.palace_job(i);
            self.random.seed = kept;
            return;
        }
        let count = self.town.lists.tavern_count;
        let makes = if count >= 4 {
            4
        } else {
            let taken = (0..4)
                .filter(|&i| matches!(state(&self.jobs.tavern[i * TAVERN_JOB..]), 1 | 2))
                .count() as u16;
            count.wrapping_sub(taken)
        };
        for _ in 0..makes {
            // +1B4BC: the first free record; none, done.
            let Some(i) = (0..4).find(|&i| state(&self.jobs.tavern[i * TAVERN_JOB..]) == 0) else { break };
            // +1AD41: DS:0F72 it.
            self.jobs.record = record_of(false, i);
            let time = self.job_time();
            let r = &mut self.jobs.tavern[i * TAVERN_JOB..(i + 1) * TAVERN_JOB];
            set_dword(r, 8, time);
            set_dword(r, 0, seed);
            self.tavern_job(i);
        }
        self.random.seed = kept;
    }

    /// `+1A8D9`: the jobs taken (state 1), the taverns' then the palaces', whose place is here (their +24h the
    /// location's id) and whose door this is (DS:0FD2, its low byte halved; a palace's AAAAh; the record's +10h with
    /// its flags & 20h, else +14h): the first visit of a kind 1 (an item fetched) its flags | 20h and its place the
    /// next (+25h), told by 2Eh (5Dh in the town); a kind 0 or 3, or one visited before, done (`+1A981`). Each
    /// queued with its key negated.
    pub(crate) fn jobs_done_here(&mut self, queue: &mut Vec<Queued>) {
        let door = if self.town.building == 1 {
            PALACE_DOOR
        } else {
            (self.town.door & 0xFF00) | ((self.town.door & 0xFF) >> 1)
        };
        for palace in [false, true] {
            let size = if palace { PALACE_JOB } else { TAVERN_JOB };
            for job in 0..4 {
                let at = job * size;
                let list = if palace { &mut self.jobs.palace } else { &mut self.jobs.tavern };
                let Some(r) = list.get_mut(at..at + size) else { continue };
                let f = flags(r);
                if state(r) != 1 || r[0x24] != self.location.id {
                    continue;
                }
                let target = if f & 0x20 != 0 { u16::from_le_bytes([r[0x10], r[0x11]]) } else { u16::from_le_bytes([r[0x14], r[0x15]]) };
                if door != target {
                    continue;
                }
                let kind = (f & 0xE00) >> 9;
                let key = if kind == 1 && f & 0x20 == 0 {
                    set_flags(r, f | 0x20);
                    r[0x24] = r[0x25];
                    if f & 0x100 != 0 { 0x5D } else { 0x2E }
                } else if kind == 1 || kind == 0 || kind == 3 || f & 0x20 != 0 {
                    self.job_done(palace, job, kind)
                } else {
                    continue;
                };
                queue.push(Queued { key: key.wrapping_neg(), palace, job });
            }
        }
    }

    /// `+1A981`, a job done: its flags | 20h, its reward (+18h) to the gold; another town's (flags without 100h) kept
    /// as DS:0F3E with DS:8A56 1; its template by its kind (DS:6D99, the town's seven after); a kind 3 to 5's logbook
    /// entry taken out (`+1B5B4`, not ported); its state 0; the experience (the level + 1) times 500 (the town's:
    /// 50; a 16-bit product, 200 at least) more, `player_flags` | 100h.
    fn job_done(&mut self, palace: bool, job: usize, kind: u16) -> u8 {
        let size = if palace { PALACE_JOB } else { TAVERN_JOB };
        let list = if palace { &mut self.jobs.palace } else { &mut self.jobs.tavern };
        let r = &mut list[job * size..(job + 1) * size];
        let f = flags(r) | 0x20;
        set_flags(r, f);
        let reward = dword(r, 0x18);
        self.player.gold = self.player.gold.wrapping_add(reward);
        let town = f & 0x100 != 0;
        if !town {
            // +1A996: its 34h bytes kept at DS:0F3E (the taverns' records run on into the palaces'), DS:8A56 1.
            let start = job * size;
            let memory: Vec<u8> = self.jobs.tavern.iter().chain(&self.jobs.palace).copied().collect();
            let from = if palace { self.jobs.tavern.len() + start } else { start };
            self.jobs.done = memory.get(from..from + PALACE_JOB).map_or_else(done_record, <[u8]>::to_vec);
            self.jobs.done_kept = 1;
        }
        let (index, times) = if town { (kind + 7, 50u16) } else { (kind, 500) };
        let key = rrc_runtime::original::program().bytes(DONE_TEXTS + u32::from(index), 1)[0];
        if (3..=5).contains(&kind) {
            self.companion_leaves(palace, job);
        }
        let list = if palace { &mut self.jobs.palace } else { &mut self.jobs.tavern };
        let r = &mut list[job * size..(job + 1) * size];
        set_flags(r, flags(r) & 0xFF3F);
        let more = (u16::from(self.player.record.level) + 1).wrapping_mul(times).max(0xC8);
        self.player.record.experience = self.player.record.experience.wrapping_add(u32::from(more));
        self.player.flags |= 0x100;
        key
    }

    /// Job `job`'s record, a palace's or a tavern's.
    fn job_record_mut(&mut self, palace: bool, job: usize) -> &mut [u8] {
        if palace {
            &mut self.jobs.palace[job * PALACE_JOB..(job + 1) * PALACE_JOB]
        } else {
            &mut self.jobs.tavern[job * TAVERN_JOB..(job + 1) * TAVERN_JOB]
        }
    }

    /// `+1AAA2` to `+1AB52`, a tavern's and a palace's offer alike (`+1A9F9`, SI DS:0F72's record), after the keeper's
    /// word or the ruler's question: without the flags' 100h, DS:8A52 and 8A54 the place +24h names (its province's
    /// record, the place & 1Fh), the location's province's record read again (`+1AADD`); where it goes (`+1B4A6`, DS:1254)
    /// a dungeon's (7, `+1AAEC`): its name (DS:6D27's by +32h, a word the record's own memory holds there, a tavern's the
    /// next record's, into DS:6D49 with its codes filled), a dungeon of the province's named (`+27B7A` with 1): DS:8A52
    /// and 8A54 its place, DS:126C its number; the journey there (DS:193E, 1940 its place, DS:193D as it was), doubled
    /// but for a kind 6, the level and 1 more, its last minute (+0Ch). Where it goes and the dungeon's number (0 when
    /// not a dungeon's).
    pub(crate) fn job_offer_set_up(&mut self, tick: &Tick, palace: bool, job: usize) -> (u16, u16) {
        let codes = self.job_codes(palace, job);
        let memory = codes.job.clone().unwrap_or_default();
        let word = |at: usize| u16::from_le_bytes([memory.get(at).copied().unwrap_or(0), memory.get(at + 1).copied().unwrap_or(0)]);
        let flags = word(4);
        if flags & 0x100 == 0 {
            // +1AAAD: DS:8A52 and 8A54 the place +24h names (its province's record, the place & 1Fh).
            let place = memory.get(0x24).copied().unwrap_or(0);
            self.codes_kept.seeds = crate::location::place_of(self.games.slot, place >> 5, place & 0x1F);
            // +1AADD: the location's province's record read again.
            self.province_loaded = self.location.province;
        }
        let to = flags >> 12;
        if to != TO_DUNGEON {
            return (to, 0);
        }
        // +1AAEC: the dungeon's name (DS:6D27's by +32h into DS:6D49, its codes filled), a dungeon of the province's
        // named (`+27B7A` with 1): DS:8A52 and 8A54 its place, DS:126C its number.
        let pattern = crate::choice::text(crate::texts::nth_place(DUNGEON_NAMES, usize::from(word(0x32))));
        let name = self.codes_filled(tick, &pattern, &codes);
        let province = self.location.province;
        let (number, x, y, buffer) = self.dungeon_named(province, &name);
        self.codes_kept.dungeon_name = buffer.clone();
        self.codes_kept.seeds = (x, y);
        self.destination_place = vec![x, y];
        let (days, _, _) = self.journey_to(x, y, self.destination_province);
        // +1AB35: the kind `+27B7A` leaves SI on, the name's fifth and sixth bytes (quirk
        // `job_offer_days_kind_from_name`).
        let kind = if rrc_runtime::keeps("job_offer_days_kind_from_name") {
            let at = |i: usize| buffer.get(i).copied().unwrap_or(0);
            (u16::from_le_bytes([at(4), at(5)]) & 0xE00) >> 9
        } else {
            (flags & 0xE00) >> 9
        };
        let days = if kind == 6 { days } else { days.wrapping_add(days) };
        let days = days.wrapping_add(u16::from(self.player.record.level) + 1);
        let r = self.job_record_mut(palace, job);
        let end = (u32::from(days) * 0x5A0).wrapping_add(u32::from_le_bytes([r[8], r[9], r[10], r[11]]));
        r[0x0C..0x10].copy_from_slice(&end.to_le_bytes());
        (to, number)
    }

    /// `+1AB8D` to `+1ABF1`, an offer taken, a tavern's and a palace's alike: an escort's (kind 3) companion joins
    /// (`+15169`); a dungeon's job (`to` 7) its dungeon marked on the province's map (`+27B7A` with 4): DS:8A52 and 8A54
    /// its place, +14h its number. The acceptance's key: 56Dh, a dungeon's 56Ch, with the flags' 100h 56Fh.
    pub(crate) fn job_offer_taken(&mut self, palace: bool, job: usize, to: u16, dungeon: u16) -> u16 {
        let flags = {
            let r = self.job_record_mut(palace, job);
            u16::from_le_bytes([r[4], r[5]])
        };
        if (flags & 0xE00) >> 9 == 3 {
            self.escort_joins(palace, job);
        }
        let mut key = ACCEPTED;
        if to == TO_DUNGEON {
            let (x, y) = self.dungeon_marked(self.location.province, dungeon);
            self.codes_kept.seeds = (x, y);
            let number = u32::from(dungeon);
            self.job_record_mut(palace, job)[0x14..0x18].copy_from_slice(&number.to_le_bytes());
            key = ACCEPTED_DUNGEON;
        }
        if flags & 0x100 != 0 {
            key = ACCEPTED_FLAGGED;
        }
        key
    }

    /// The codes' context of a job (DS:0F72's record and the memory after it, which `%nc` reads: the next records,
    /// then the palaces', DS:0E6E; DS:8A56 0, as `+1A9F9` sets it).
    pub(crate) fn job_codes(&self, palace: bool, job: usize) -> crate::codes::Codes {
        let record = if palace {
            self.jobs.palace.get(job * PALACE_JOB..).map(<[u8]>::to_vec)
        } else {
            self.jobs.tavern.get(job * TAVERN_JOB..).map(|r| [r, &self.jobs.palace[..]].concat())
        };
        crate::codes::Codes { job: record, record: 0, offers: true }
    }

    /// The codes' context of DS:0F72's record (the memory from it on: the taverns' records, the palaces', the one
    /// kept at DS:0F3E; none outside them), DS:8A56 0 with `offers` (within `+1A9F9`, or `+1B228`'s hour), else as
    /// it is.
    pub(crate) fn recorded_job_codes(&self, offers: bool) -> crate::codes::Codes {
        let memory: Vec<u8> = self.jobs.tavern.iter().chain(&self.jobs.palace).chain(&self.jobs.done).copied().collect();
        let job = usize::from(self.jobs.record)
            .checked_sub(usize::from(TAVERN_RECORDS))
            .and_then(|at| memory.get(at..))
            .filter(|r| !r.is_empty())
            .map(<[u8]>::to_vec);
        crate::codes::Codes { job, record: 0, offers }
    }

    /// `+1B5D6` of a job: DS:137E 0, DS:137A the key, its template's text (`+1BCB4` with AX 2, DS:101C 0: a variant
    /// drawn, its codes filled by the job's record, lines of 60) in a message box.
    pub(crate) fn job_message(&mut self, tick: &Tick, key: u16, palace: bool, job: usize) {
        self.job_message_in(tick, key, palace, job, crate::interface::SCREEN_CLIP);
    }

    /// `job_message` centred on `clip` (`+1730C` centres on the clip then: a palace's, the view's).
    pub(crate) fn job_message_in(&mut self, tick: &Tick, key: u16, palace: bool, job: usize, clip: [u16; 4]) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = self.job_codes(palace, job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        self.texts_made(&text);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_in(tick, text, look, clip);
    }

    /// DS:0AB0, how many wait in DS:6CA2's queue (each `+1A85E` sets it 0 first; a save holds it).
    pub(crate) fn jobs_queued(&mut self, count: usize) {
        let [low, high] = (count as u16).to_le_bytes();
        self.saved.set_engine_byte(0x0AB0, low);
        self.saved.set_engine_byte(0x0AB1, high);
    }

    /// +1AA3A: DS:0AB0 one less, below 0 too.
    pub(crate) fn jobs_unqueued(&mut self) {
        let count = u16::from_le_bytes([self.saved.engine_byte(0x0AB0), self.saved.engine_byte(0x0AB1)]);
        self.jobs_queued(usize::from(count.wrapping_sub(1)));
    }

    /// `+1A85E` at a temple's, a mages' guild's or an equipment store's set-up: DS:0AB0 0; unless `player_state` & 4000h, the jobs done
    /// here (`+1A8D9`), then `+1A9F9` once: the last queued, a job done's text (its key negated back, `+1B5D6`).
    pub(crate) fn jobs_at_set_up(&mut self, tick: &Tick) {
        self.jobs_queued(0);
        if self.player.state & 0x4000 != 0 {
            return;
        }
        let mut queue = Vec::new();
        self.jobs_done_here(&mut queue);
        self.jobs_queued(queue.len());
        self.jobs_unqueued();
        if let Some(q) = queue.pop() {
            // +1AA66: DS:0F72 the record taken off the queue.
            self.jobs.record = record_of(q.palace, q.job);
            if q.key & 0x80 != 0 {
                self.job_message(tick, u16::from(q.key.wrapping_neg()), q.palace, q.job);
            }
        }
    }

    /// `+1AB9E`, an escort's job taken: `+15169` with the province: a portrait for the escorted, the province × 10
    /// plus a draw below 10 (`+16EE7`), drawn again while one of the nine slots (DS:0FD4 on) has it; | 80h for a
    /// woman (+28h); into the first free slot (FFh; with none DS:0FDD) and the record's +1Ch; DS:0D39 | 80h (the
    /// interface drawn again).
    pub(crate) fn escort_joins(&mut self, palace: bool, job: usize) {
        let at = job * if palace { PALACE_JOB } else { TAVERN_JOB };
        let list = if palace { &self.jobs.palace } else { &self.jobs.tavern };
        let woman = list.get(at + 0x28).copied().unwrap_or(0) != 0;
        self.portrait_joins(palace, job, woman);
    }

    /// `+15169` with the location's province, its portrait | 80h for a `woman`, into its slot and job `job`'s +1Ch;
    /// DS:0D39 | 80h.
    fn portrait_joins(&mut self, palace: bool, job: usize, woman: bool) {
        let at = job * if palace { PALACE_JOB } else { TAVERN_JOB };
        let base = u16::from(self.location.province).wrapping_mul(10);
        let taken = |a: &Self, v: u8| (0..9).any(|i| {
            let b = a.saved.engine_byte(PORTRAITS + i);
            b != 0xFF && b == v
        });
        let value = loop {
            let v = self.random.below(10).wrapping_add(base) as u8;
            if !taken(self, v) {
                break v;
            }
        };
        let slot = (0..9).find(|&i| self.saved.engine_byte(PORTRAITS + i) == 0xFF).unwrap_or(9);
        let list = if palace { &mut self.jobs.palace } else { &mut self.jobs.tavern };
        let v = if woman { value | 0x80 } else { value };
        if let Some(b) = list.get_mut(at + 0x1C) {
            *b = v;
        }
        self.saved.set_engine_byte(PORTRAITS + slot, v);
        self.interface.stale = true;
    }

    /// `+1B844`, one to rescue clicked: the first palace's job of kind 5 taken (state 1) whose +14h's low byte is the
    /// location's id & 1Fh (`+1B89C`, whatever its province and where it goes: quirk `rescue_found_by_number`; fixed,
    /// its province too, +25h >> 5, as `+1B919` looks), its flags | 20h; a portrait for the rescued (`+15169` with the
    /// location's province, as an escort's: its slot, +1Ch, DS:0D39 | 80h); DS:6E0A's text in DS:102C's font, its codes
    /// filled (`+2DA2A`: DS:0F72's record, DS:8A56 as it is), in a message box (`+17308`). False with none found.
    pub(crate) fn rescue_found(&mut self, tick: &Tick) -> bool {
        let id = self.location.id & 0x1F;
        let province = self.location.province;
        let Some(job) = (0..4).find(|&i| {
            let r = &self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB];
            (flags(r) & 0xE00) >> 9 == 5
                && state(r) == 1
                && r[0x14] == id
                && (rrc_runtime::keeps("rescue_found_by_number") || r[0x25] >> 5 == province)
        }) else {
            return false;
        };
        let at = job * PALACE_JOB;
        let f = flags(&self.jobs.palace[at..]);
        set_flags(&mut self.jobs.palace[at..at + PALACE_JOB], f | 0x20);
        self.escort_joins(true, job);
        let text = crate::to_nul(rrc_runtime::original::program().bytes(RESCUED, 0x100)).to_vec();
        let codes = self.recorded_job_codes(false);
        let text = self.codes_filled(tick, &text, &codes);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
        true
    }

    /// `+2B1ED`, a capture job's person (creature record `defender`) beaten: a portrait for it (`+15169` with the
    /// location's province, never a woman's: the first capture job's +1Ch, DS:0D39 | 80h), that job's flags | 20h; what
    /// refers to its record lets go (`+2EC54`); its actor (`+2B252`: the first from DS:0C57 whose record it is) out of
    /// use (flags | 4000h); DS:82E6's words ("%nc gives up his fight, ...") in DS:102C's font, filled from DS:0F72's
    /// record, in a message box (`+17308`) over the weapon's picture (`Drawn::Weapon`).
    pub(crate) fn person_captured(&mut self, tick: &Tick, defender: usize) {
        if self.person_taken(defender) {
            self.captured_words(tick);
        }
    }

    /// `person_captured` but its words: whether a capture job took the person.
    pub(crate) fn person_taken(&mut self, defender: usize) -> bool {
        let Some(job) = (0..4).find(|&i| {
            let r = &self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB];
            state(r) == 1 && (flags(r) & 0xE00) >> 9 == 4
        }) else {
            return false;
        };
        self.portrait_joins(true, job, false);
        let at = job * PALACE_JOB;
        let f = flags(&self.jobs.palace[at..]);
        set_flags(&mut self.jobs.palace[at..at + PALACE_JOB], f | 0x20);
        let record = (defender * 1054) as u16;
        if crate::status_effects::status_release(&mut self.spells.status, record) {
            self.interface.stale = true;
        }
        match self.actors.iter_mut().skip(ENEMY_ACTORS).find(|a| a.data == record) {
            Some(a) => a.flags |= 0x4000,
            None => unported("a captured person with no actor: the original looks on past them (ACD.EXE+2B257)"),
        }
        true
    }

    /// `person_captured`'s words, in their message box.
    pub(crate) fn captured_words(&mut self, tick: &Tick) {
        let text = crate::to_nul(rrc_runtime::original::program().bytes(CAPTURED, 0x100)).to_vec();
        let codes = self.recorded_job_codes(false);
        let text = self.codes_filled(tick, &text, &codes);
        // Its text in DS:9288's colour as the last text drawn left it (the presentation's).
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, crate::CURRENT_COLOUR);
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1B5B4`, a companion's job done: its portrait (the record's +1Ch, none FFh) out of its slot (DS:0FD4 on; with
    /// none matching, DS:0FDD), DS:0D39 | 80h.
    pub(crate) fn companion_leaves(&mut self, palace: bool, job: usize) {
        let size = if palace { PALACE_JOB } else { TAVERN_JOB };
        let list = if palace { &self.jobs.palace } else { &self.jobs.tavern };
        let v = list.get(job * size + 0x1C).copied().unwrap_or(0xFF);
        if v == 0xFF {
            return;
        }
        let slot = (0..9).find(|&i| self.saved.engine_byte(PORTRAITS + i) == v).unwrap_or(9);
        self.saved.set_engine_byte(PORTRAITS + slot, 0xFF);
        self.interface.stale = true;
    }

    /// `+1B466`: the first palace's job of `place` (its +25h) ended (state 3) of `kind` (DS:1244's, FFFFh any).
    pub(crate) fn ended_job(&self, kind: u16, place: u8) -> Option<usize> {
        (0..4).find(|&i| {
            let r = &self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB];
            r[0x25] == place && state(r) == 3 && (kind == 0xFFFF || (flags(r) & 0xE00) >> 9 == kind)
        })
    }

    /// `+1B3A5`: palace job `i` (of `kind`, DS:1244) ended: a kind 3, 4 or 5's companion out of the party
    /// (`+1B5B4`); its state 3; an ending in DS:0A7E's first free entry (FFh), with none the last seven moved one
    /// down and the new one written over the seventh (quirk `job_endings_full_seventh`): the kind, the place's id
    /// (+25h) and the minute 100 days on (+23280h); DS:1244 the place's province (+25h >> 5), its record read
    /// (`+14758`), the place's (+25h & 1Fh) +18h one less, the record written back into CITYDATA.<save_slot>
    /// (`+27C61`), and left read (quirk `job_ended_province_record_left`).
    pub(crate) fn palace_job_ended(&mut self, i: usize, kind: u16) {
        if matches!(kind, 3..=5) {
            self.companion_leaves(true, i);
        }
        let at = i * PALACE_JOB;
        let r = &mut self.jobs.palace[at..at + PALACE_JOB];
        set_flags(r, flags(r) & 0xFF3F | 0xC0);
        let place = r[0x25];
        let e = &mut self.jobs.endings;
        let n = match (0..ENDINGS).find(|&n| e[n * 6] == 0xFF) {
            Some(n) => n,
            None => {
                e.copy_within(6..ENDINGS * 6, 0);
                if rrc_runtime::keeps("job_endings_full_seventh") { ENDINGS - 2 } else { ENDINGS - 1 }
            }
        };
        let minute = self.clock.minutes.wrapping_add(0x23280);
        let entry = &mut e[n * 6..n * 6 + 6];
        entry[0] = kind as u8;
        entry[1] = place;
        set_dword(entry, 2, minute);
        let province = place >> 5;
        self.town_record_less(province, place & 0x1F);
        self.province_loaded = if rrc_runtime::keeps("job_ended_province_record_left") {
            province
        } else {
            self.location.province
        };
    }

    /// `+1B411` to `+1B428`: `province`'s location `index`'s +18h one less in CITYDATA.<save_slot>.
    fn town_record_less(&mut self, province: u8, index: u8) {
        use crate::location::{LOCATION, LOCATIONS, PROVINCE};
        let name = format!("CITYDATA.{:02}", self.games.slot);
        let mut file = match rrc_runtime::original::saved(&name) {
            Ok(file) => file,
            Err(e) => {
                unported(&format!("a palace's job ended, its town's record: {e}"));
                return;
            }
        };
        let at = PROVINCE * usize::from(province) + LOCATIONS + LOCATION * usize::from(index) + 0x18;
        let Some(b) = file.get_mut(at) else {
            unported("CITYDATA shorter than a palace's job's town");
            return;
        };
        *b = b.wrapping_sub(1);
        if let Err(e) = rrc_runtime::original::save(&name, &file) {
            unported(&format!("a palace's job ended, its town's record written: {e}"));
        }
    }

    /// `+1AD5F`: the records of both lists that aren't taken (state 1 or 3) cleared; `+1B42E`: for each ending of
    /// DS:0A7E's whose minute has come, the palace's job it names ended (`+1B466`: its place and kind, state 3)
    /// cleared, flags and all, the entry left as it is (quirk `job_endings_never_freed`); DS:0F42 0.
    fn jobs_cleared(&mut self) {
        for r in self.jobs.tavern.chunks_exact_mut(TAVERN_JOB) {
            if !matches!(state(r), 1 | 3) {
                r.fill(0);
            }
        }
        for r in self.jobs.palace.chunks_exact_mut(PALACE_JOB) {
            if !matches!(state(r), 1 | 3) {
                r.fill(0);
            }
        }
        let minutes = self.clock.minutes;
        for n in 0..ENDINGS {
            let e = &self.jobs.endings[n * 6..n * 6 + 6];
            if minutes < dword(e, 2) {
                continue;
            }
            if let Some(i) = self.ended_job(u16::from(e[0]), e[1]) {
                self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB].fill(0);
            }
            if !rrc_runtime::keeps("job_endings_never_freed") {
                self.jobs.endings[n * 6..n * 6 + 6].fill(0xFF);
            }
        }
    }

    /// `+1B4CF`: the day's noon (the minutes' day times 1440, plus 720).
    fn job_time(&self) -> u32 {
        let minutes = self.clock.minutes;
        let day = (minutes / 0x5A0) as u16;
        (u32::from(day) * 0x5A0).wrapping_add(0x2D0)
    }

    /// `+1B6A4`: tavern job `i`: its flags 180h, +1Ch FFh, the tavern it is offered at drawn from the town's list
    /// (again while another job is offered there), the place's id twice, then a kind drawn below 4 but 2: 0
    /// (`+1B70F`), 1 (`+1B7EB`) or 3 (`+1B804`).
    fn tavern_job(&mut self, i: usize) {
        let at = i * TAVERN_JOB;
        {
            let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
            set_flags(r, 0x180);
            r[0x1C] = 0xFF;
            set_dword(r, 0x10, 0);
        }
        let count = self.town.lists.tavern_count;
        let source = loop {
            let k = usize::from(self.random.range(0, count));
            let entry = self.town.lists.taverns.get(k).map_or(0, |e| u32::from_le_bytes(*e));
            if !(0..4).any(|j| dword(&self.jobs.tavern[j * TAVERN_JOB..], 0x10) == entry) {
                break entry;
            }
        };
        let id = self.location.id;
        let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
        set_dword(r, 0x10, source);
        r[0x25] = id;
        r[0x24] = id;
        let kind = loop {
            let k = self.random.below(4);
            if k != 2 {
                break k;
            }
        };
        // +1B4B0: the kind in bits 9 to 11.
        let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
        set_flags(r, flags(r) & 0xF1FF | (kind << 9));
        self.job_seed_bit(at);
        if kind == 3 {
            // +1B81D: a percent draw at most 70 (+28h), a draw below 12 twice it plus that (+6, +27h), +26h 0.
            let p = self.random.percent();
            let b = u16::from(p <= 0x46);
            let a = self.random.below(0x0C);
            let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
            r[0x28] = b as u8;
            let v = a.wrapping_mul(2).wrapping_add(b);
            r[6..8].copy_from_slice(&v.to_le_bytes());
            r[0x27] = v as u8;
            r[0x26] = 0;
        }
        self.job_destination(at);
        if kind != 3 {
            // +1B7BF: a draw below 10 (+6).
            let v = self.random.below(0x0A);
            self.jobs.tavern[at + 6..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        // +1B792: its last minute a day after its time (+0Ch); +1B7CD: the reward, a draw of 15 to 20 times the
        // player's level + 1 (+18h).
        let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
        let end = dword(r, 8).wrapping_add(0x5A0);
        set_dword(r, 0x0C, end);
        let reward = u32::from(self.random.range(0x0F, 0x15)) * (u32::from(self.player.record.level) + 1);
        set_dword(&mut self.jobs.tavern[at..at + TAVERN_JOB], 0x18, reward);
    }

    /// `+1ADA2`: palace job `i`: its flags 80h (offered), +1Ch FFh, +25h the location's id, +24h the next place's
    /// (its id + 1 in 5 bits, the province above), +1Eh the place's first seed (DS:0A52), +10h AAAAAAAAh, then a
    /// kind drawn below 7 but 2 and its handler (DS:6CC4's); DS:1404 0Ah after it (`quest_countdown`, `+1A083`).
    fn palace_job(&mut self, i: usize) {
        let at = i * PALACE_JOB;
        let id = self.location.id;
        let next = (id.wrapping_add(1) & 0x1F) | self.location.province << 5;
        let place = self.place_seed(0);
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, 0x80);
            r[0x1C] = 0xFF;
            r[0x25] = id;
            r[0x24] = next;
            set_dword(r, 0x1E, place);
            set_dword(r, 0x10, 0xAAAA_AAAA);
        }
        let kind = loop {
            let k = self.random.below(7);
            if k != 2 {
                break k;
            }
        };
        match kind {
            0 => self.palace_job_0(at, false),
            1 => self.palace_job_0(at, true),
            3 => self.palace_job_3(at),
            4 => self.palace_job_4(at),
            5 => self.palace_job_5(at),
            6 => self.palace_job_6(at),
            _ => {
                let handler = [0x1ADF7, 0x1B20D, 0, 0x1B03E, 0x1B131, 0x1B0C6][usize::from(kind)];
                unported(&format!("a palace's job of kind {kind} made (ACD.EXE+{handler:05X})"));
            }
        }
        self.quest_countdown = 0x0A;
    }

    /// `+1ADF7`, a palace's job of kind 0 (an item delivered to another town): its kind (`+1B4B0`); the faction it
    /// goes to (+2Eh, `+1AE19`: DS:6CE8's draw); the place and building (`+1AE51`); what is delivered (+6, `+1AFC3`:
    /// DS:6CE2's draw); its last minute (`+1B570`); the faction against it (+22h, `+1AFD2`); its reward (`+1AFF2`).
    /// With `fetched`, `+1B20D`'s kind 1 (an item fetched from another town): the same, its journey's days doubled.
    fn palace_job_0(&mut self, at: usize, fetched: bool) {
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0xF1FF | u16::from(fetched) << 9);
        }
        let faction = self.table_draw(FACTION_DRAW) as u8;
        self.jobs.palace[at + 0x2E] = faction;
        self.job_other_place(at);
        let value = self.table_draw(VALUE_DRAW);
        self.jobs.palace[at + 6..at + 8].copy_from_slice(&value.to_le_bytes());
        let end = self.job_last_minute(at, fetched);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x0C, end);
        self.job_faction_against(at, faction);
        // +1AFF2: a draw from (+6 + 1) × 100 to that and (+6 + 2) × 25, × (the level + 1), × 140h in a city, E6h in a
        // town, C0h in a village, / 256, in 16 bits each.
        let low = value.wrapping_add(1).wrapping_mul(100);
        let high = value.wrapping_add(2).wrapping_mul(25).wrapping_add(low).wrapping_add(1);
        let v = self.random.range(low, high);
        let v = v.wrapping_mul(u16::from(self.player.record.level) + 1);
        let by: u32 = match self.location.kind {
            0 => 0x140,
            1 => 0xE6,
            _ => 0xC0,
        };
        let reward = ((u32::from(v) * by) >> 8) as u16;
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x18, u32::from(reward));
    }

    /// `+1B03E`, a palace's job of kind 3 (someone escorted to another town): its kind (`+1B4B0`); `+1B059`; its
    /// faction, place and building as kind 0's (`+1AE12`); its last minute (`+1B570`); +22h (`+1AFD2`); the reward
    /// (`+1B0A0`: its days, the last minute less its time over 1440, × +26h × (the level + 1)).
    fn palace_job_3(&mut self, at: usize) {
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0xF1FF | 3 << 9);
        }
        self.escort_values(at);
        let level = self.player.record.level;
        let faction = self.table_draw(FACTION_DRAW) as u8;
        self.jobs.palace[at + 0x2E] = faction;
        self.job_other_place(at);
        let end = self.job_last_minute(at, false);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x0C, end);
        self.job_faction_against(at, faction);
        let days = (end.wrapping_sub(dword(&self.jobs.palace[at..], 8)) / 0x5A0) as u16;
        let reward = u32::from(days)
            .wrapping_mul(u32::from(self.jobs.palace[at + 0x26]))
            .wrapping_mul(u32::from(level) + 1);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x18, reward);
    }

    /// `+1B059`: +28h 1 when a percent draw is 30 or more; the level's row of DS:6CFB (the first threshold it is at
    /// least), a draw below 3 in it: +26h DS:6CFF's value there, +6 (a word) and +27h the place twice and +28h.
    fn escort_values(&mut self, at: usize) {
        let p = self.random.percent();
        let far = u8::from(p >= 0x1E);
        self.jobs.palace[at + 0x28] = far;
        let level = self.player.record.level;
        let program = rrc_runtime::original::program();
        let thresholds = program.bytes(ESCORT_LEVELS, 4);
        let row = thresholds.iter().position(|&t| level >= t).unwrap_or(3) as u16;
        let d = self.random.range(0, 3);
        let k = row * 3 + d;
        self.jobs.palace[at + 0x26] = program.bytes(ESCORT_VALUES + u32::from(k), 1)[0];
        let v = u16::from(((k as u8).wrapping_mul(2)).wrapping_add(far));
        self.jobs.palace[at + 6..at + 8].copy_from_slice(&v.to_le_bytes());
        self.jobs.palace[at + 0x27] = v as u8;
    }

    /// `+1B131`, a palace's job of kind 4 (someone captured in a dungeon): its kind; +2Fh the one to capture (`+1B155`:
    /// a draw below 18 and 18h, a person's class); `+1B100`; its last minute (`+1B570`, the journey doubled, to the
    /// place +24h names then, the next); its faction (+2Eh, `+1AE19`); its reward (`+1B165`: (the place's kind, `+1B516`,
    /// and 3) × 10 × (the level + 1)); +30h (`+1B0ED`); +24h the location's id.
    fn palace_job_4(&mut self, at: usize) {
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0xF1FF | 4 << 9);
        }
        let class = (self.random.range(0, 0x12) as u8).wrapping_add(0x18);
        self.jobs.palace[at + 0x2F] = class;
        self.job_to_dungeon(at);
        let end = self.job_last_minute(at, true);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x0C, end);
        let faction = self.table_draw(FACTION_DRAW) as u8;
        self.jobs.palace[at + 0x2E] = faction;
        let level = self.player.record.level;
        let reward = (u32::from(job_place_kind(self.jobs.palace[at + 0x25])) + 3) * 10 * (u32::from(level) + 1);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x18, reward);
        self.job_monster(at);
        self.jobs.palace[at + 0x24] = self.location.id;
    }

    /// `+1B0C6`, a palace's job of kind 5 (someone rescued from a crypt): its kind; `+1B059`'s values; `+1B100`; its
    /// faction (+2Eh, `+1AE19`); its last minute (`+1B570`, the journey doubled, to the next place); +22h (`+1AFD2`);
    /// +30h (`+1B0ED`); its reward (`+1B0A0`: its days × +26h × (the level + 1)); +24h the location's id.
    fn palace_job_5(&mut self, at: usize) {
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0xF1FF | 5 << 9);
        }
        self.escort_values(at);
        self.job_to_dungeon(at);
        let faction = self.table_draw(FACTION_DRAW) as u8;
        self.jobs.palace[at + 0x2E] = faction;
        let end = self.job_last_minute(at, true);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x0C, end);
        self.job_faction_against(at, faction);
        self.job_monster(at);
        let level = self.player.record.level;
        let days = (end.wrapping_sub(dword(&self.jobs.palace[at..], 8)) / 0x5A0) as u16;
        let reward = u32::from(days)
            .wrapping_mul(u32::from(self.jobs.palace[at + 0x26]))
            .wrapping_mul(u32::from(level) + 1);
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x18, reward);
        self.jobs.palace[at + 0x24] = self.location.id;
    }

    /// `+1B100`: where it goes 7 (a dungeon); +31h a draw below 8; +32h (a word) 1 when bit 1 of the random seed after
    /// it is clear, else 0.
    fn job_to_dungeon(&mut self, at: usize) {
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0x0FFF | 7 << 12);
        }
        let d = self.random.range(0, 8) as u8;
        self.jobs.palace[at + 0x31] = d;
        let v = u16::from(self.random.seed & 2 == 0);
        self.jobs.palace[at + 0x32..at + 0x34].copy_from_slice(&v.to_le_bytes());
    }

    /// `+1B0ED`: +30h DS:6D0C's byte (the second of DS:6D0B's pairs) by a draw below 14.
    fn job_monster(&mut self, at: usize) {
        let d = u32::from(self.random.below(0x0E));
        self.jobs.palace[at + 0x30] = rrc_runtime::original::program().bytes(LEVELS + 1 + 2 * d, 1)[0];
    }

    /// `+1AFD2`: +22h, the faction against the job: DS:6DB0's byte of `faction`'s three, the one a draw below 20 picks
    /// (`+1AE28`).
    fn job_faction_against(&mut self, at: usize, faction: u8) {
        let part = self.against_part(faction);
        let parts = rrc_runtime::original::program().bytes(AGAINST, 0x40);
        let v = u16::from(parts.get(usize::from(faction) * 3 + usize::from(part)).copied().unwrap_or(0));
        self.jobs.palace[at + 0x22..at + 0x24].copy_from_slice(&v.to_le_bytes());
    }

    /// `+046D8`, a town entered: each palace's job taken (state 1) whose place (+24h) is the location's, by where it
    /// goes (`+1B4A6`): a tavern, a temple or a store found in the town's list by its pair (+16h, an entry's +2), +14h's
    /// word its cell, or with none found +14h the list's first entry whole; the guild, +14h's word the guild's door
    /// (DS:138D); 6, +14h's word AAAAh.
    pub(crate) fn jobs_arrived(&mut self) {
        let id = self.location.id;
        for i in 0..4 {
            let at = i * PALACE_JOB;
            let r = &self.jobs.palace[at..at + PALACE_JOB];
            if flags(r) & 0xC0 != 0x40 || r[0x24] != id {
                continue;
            }
            let pair = u16::from_le_bytes([r[0x16], r[0x17]]);
            let lists = &self.town.lists;
            let (list, count) = match flags(r) >> 12 {
                0 => (&lists.taverns, lists.tavern_count),
                3 => (&lists.temples, lists.temple_count),
                1 => (&lists.stores, lists.store_count),
                2 => {
                    let door = lists.guild_door.to_le_bytes();
                    self.jobs.palace[at + 0x14..at + 0x16].copy_from_slice(&door);
                    continue;
                }
                6 => {
                    self.jobs.palace[at + 0x14..at + 0x16].copy_from_slice(&0xAAAAu16.to_le_bytes());
                    continue;
                }
                _ => continue,
            };
            if count == 0 {
                unported("a palace's job's place with none of its kind: the original looks 65536 times (ACD.EXE+04756)");
                continue;
            }
            let found = list.iter().take(usize::from(count)).find(|e| u16::from_le_bytes([e[2], e[3]]) == pair).copied();
            match found {
                Some(e) => self.jobs.palace[at + 0x14..at + 0x16].copy_from_slice(&e[0..2]),
                None => {
                    let first = list.first().copied().unwrap_or([0; 4]);
                    self.jobs.palace[at + 0x14..at + 0x18].copy_from_slice(&first);
                }
            }
        }
    }

    /// `+1B597`: a draw below a NUL-ended table's last byte (`+16EE3`), the index of the first at least it.
    fn table_draw(&mut self, table: u32) -> u16 {
        let t = rrc_runtime::original::program().bytes(table, 0x20);
        let end = t.iter().position(|&b| b == 0).unwrap_or(1).max(1);
        let d = self.random.below(u16::from(t[end - 1])) as u8;
        t.iter().position(|&b| d <= b).unwrap_or(end) as u16
    }

    /// `+1AE28`: a draw below 20 against DS:6DA4's three thresholds (DS:6DA7's five for faction 7): the index of
    /// the first over it, 0 past them all.
    fn against_part(&mut self, faction: u8) -> u8 {
        let d = self.random.below(0x14) as u8;
        let (table, n) = if faction == 7 { (AGAINST_DRAW_7, 5) } else { (AGAINST_DRAW, 3) };
        let t = rrc_runtime::original::program().bytes(table, n);
        t.iter().position(|&b| d < b).unwrap_or(0) as u8
    }

    /// `+1AE51`: +24h another place of the province (`+123FF`: a draw below 32 with the province above, again while
    /// it is the location's id); that place's lists made in buffers of their own (`+15803`: its record, `+154C4`,
    /// which clears the town's grid for its reserved cells, and its grid made in the town's, the doors from the map in
    /// memory), all but the grid put back after (quirk `job_other_town_grid_left`); +29h 1 when a percent draw is at
    /// most (the level + 1) × 5; where it goes by a draw below 25 (DS:6CF1's pairs; bits 12 to 15); to the guild (2)
    /// or 6, +14h the seed's high word and 1; else an entry of the other place's taverns (0), stores (1) or temples
    /// (3) drawn, a store not of DS:6D67's kinds unless all are, +14h the entry with its index in the low word.
    fn job_other_place(&mut self, at: usize) {
        let (province, id) = (self.location.province, self.location.id);
        let place = loop {
            let v = (self.random.below(0x20) as u8).wrapping_add(province << 5);
            if v != id {
                break v;
            }
        };
        self.jobs.palace[at + 0x24] = place;
        let grid = self.town.grid.clone();
        let other = self.location_of(u16::from(place));
        let lists = self.lists_of(&other);
        if !rrc_runtime::keeps("job_other_town_grid_left") {
            self.town.grid = grid;
        }
        // +1AEA3: the job's kind (`+1B49C`), its value let go.
        let p = self.random.percent();
        let most = (u16::from(self.player.record.level) + 1).wrapping_mul(5);
        self.jobs.palace[at + 0x29] = u8::from(p as i16 <= most as i16);
        let d = self.random.range(0, 0x19) as u8;
        let pairs = rrc_runtime::original::program().bytes(WHERE_DRAW, 0x10);
        let k = pairs.chunks_exact(2).position(|e| d <= e[0]).unwrap_or(pairs.len() / 2 - 1);
        let to = u16::from(pairs[2 * k + 1]);
        {
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            set_flags(r, flags(r) & 0x0FFF | to << 12);
        }
        let (list, count) = match to {
            2 | 6 => {
                let v = dword(&self.jobs.palace[at..], 0) & 0xFFFF_0000 | 1;
                set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x14, v);
                return;
            }
            0 => (&lists.taverns, lists.tavern_count),
            1 => (&lists.stores, lists.store_count),
            3 => (&lists.temples, lists.temple_count),
            _ => {
                unported(&format!("a palace's job to the place of kind {to} (ACD.EXE+1AF5E)"));
                return;
            }
        };
        if count == 0 {
            unported("a palace's job to a place of none: the original divides by zero (ACD.EXE+1AF61)");
            return;
        }
        let left_out = rrc_runtime::original::program().bytes(STORES_LEFT_OUT, 7);
        let kind = |k: usize| list.get(k).map_or(0, |e| e[2]);
        // +1AF19: for the stores, whether every one is of DS:6D67's kinds.
        let any = to != 1 || (0..usize::from(count)).all(|k| left_out.contains(&kind(k)));
        let k = loop {
            let k = self.random.range(0, count);
            if any || !left_out.contains(&kind(usize::from(k))) {
                break k;
            }
        };
        let entry = list.get(usize::from(k)).map_or(0, |e| u32::from_le_bytes(*e));
        set_dword(&mut self.jobs.palace[at..at + PALACE_JOB], 0x14, entry & 0xFFFF_0000 | u32::from(k));
    }

    /// `+1B189`, a palace's job of kind 6: its kind (`+1B4B0`); +30h by the player's level (`+1B1A7`); where it
    /// goes 7 and +32h 2 (`+1B1D5`); its last minute (`+1B570`); its reward (`+1B1E9`); then +24h the location's
    /// id.
    fn palace_job_6(&mut self, at: usize) {
        let level = self.player.record.level;
        let third = self.job_level_value(level);
        let end = self.job_last_minute(at, false);
        let reward = ((u32::from(job_place_kind(self.jobs.palace[at + 0x25])) * 0x19 + 0x32)
            * (u32::from(level) + 1))
            << 1;
        let id = self.location.id;
        let r = &mut self.jobs.palace[at..at + PALACE_JOB];
        set_flags(r, flags(r) & 0xF1FF | 6 << 9);
        r[0x30] = third;
        set_flags(r, flags(r) & 0x0FFF | 7 << 12);
        r[0x32..0x34].copy_from_slice(&2u16.to_le_bytes());
        set_dword(r, 0x0C, end);
        set_dword(r, 0x18, reward);
        r[0x24] = id;
    }

    /// `+1B1A7`: DS:6D0B's pairs of a level and a value, the first whose level is at least the player's + 1 (at
    /// most 19, signed); on an equal level the next pair's when the random seed's low byte has an odd count of
    /// bits (its parity, `jp`).
    fn job_level_value(&self, level: u8) -> u8 {
        let mut wanted = level.wrapping_add(1) as i8;
        if wanted >= 0x14 {
            wanted = 0x13;
        }
        let table = rrc_runtime::original::program().bytes(LEVELS, 0x40);
        let mut di = 0;
        while di + 2 < table.len() && wanted > table[di] as i8 {
            di += 2;
        }
        if wanted == table[di] as i8 && (self.random.seed as u8).count_ones() % 2 == 1 {
            di += 2;
        }
        table.get(di + 1).copied().unwrap_or(0)
    }

    /// `+1B570`: a job's last minute, its time (+8) and (the journey's days to the place its +24h names (`+1B534`),
    /// doubled with `twice`, and the player's level + 1) × 1440. `+1B534` reads that place's record from the
    /// province's (+24h >> 5) and the place from +24h & 0Fh, which takes a village's (16 to 31) for the city or
    /// town 16 before it (quirk `job_journey_place_low_bits`), and sets the destination's province (DS:193D) the
    /// location's (DS:0A46). Its journey leaves the destination's other fields (DS:193E on) and its days, minutes and
    /// distance, which the world map clears (`+27719`) or a job's offer works out again before they are read.
    fn job_last_minute(&mut self, at: usize, twice: bool) -> u32 {
        let place = self.jobs.palace[at + 0x24];
        let index = if rrc_runtime::keeps("job_journey_place_low_bits") { place & 0x0F } else { place & 0x1F };
        let (x, y) = crate::location::place_of(self.games.slot, place >> 5, index);
        self.destination_province = self.location.province;
        self.destination_place = vec![x, y];
        let (days, _, _) = self.journey_to(x, y, self.destination_province);
        let days = if twice { days.wrapping_add(days) } else { days };
        let days = days.wrapping_add(u16::from(self.player.record.level) + 1);
        (u32::from(days) * 0x5A0).wrapping_add(dword(&self.jobs.palace[at..], 8))
    }

    /// `+1B919`, a dungeon's last level entered: the first palace's job taken (state 1, DS:0F72 each looked at), not
    /// done (flags & 20h), to a dungeon (where it goes 7), of the location's province (+25h >> 5) and to this
    /// dungeon (+14h's low byte the location's id & 1Fh): a kind 6 (a monster slain) its monster (+30h) put on a
    /// target cell drawn on its seed, a kind 4 (someone captured) that and its second (+2Fh) on the seed turned left 4;
    /// a kind 5 (someone rescued) the one to rescue beside its monster (`rescue_placed`). Then no more.
    pub(crate) fn job_on_last_level(&mut self) {
        for i in 0..4 {
            self.jobs.record = record_of(true, i);
            let at = i * PALACE_JOB;
            let r = &self.jobs.palace[at..at + PALACE_JOB];
            let f = flags(r);
            if state(r) != 1 || f & 0x20 != 0 || f >> 12 != 7 {
                continue;
            }
            if r[0x25] >> 5 != self.location.province || r[0x14] != self.location.id & 0x1F {
                continue;
            }
            let (seed, monster, second) = (dword(r, 0), r[0x30], r[0x2F]);
            match (f & 0xE00) >> 9 {
                6 => self.job_flat_placed(seed, monster),
                4 => {
                    self.job_flat_placed(seed, monster);
                    self.job_flat_placed(seed.rotate_left(4), second);
                }
                5 => self.rescue_placed(i),
                _ => continue,
            }
            return;
        }
    }

    /// `+04B87` (command_keys): with `player_flags` & 200h (a creature's flat drawn on a level a job's monster was put
    /// on, `+25F32`), unless `+04D00` says no (the first palace's job taken, `+1B8CA`, a capture's and the last flat
    /// drawn, DS:5E38, one of the first 23 creatures' of DS:C954), once (`input_flags` | 400h): "You sense the %qmn is
    /// nearby." (5A6h, `+1BCAC`: lines of 60, a message box over the view). `+04BAF` also sets DS:7387 2, in the data
    /// segment, where the codes' gender is 3276:7387's: nothing reads it there (changes nothing).
    pub(crate) fn job_monster_sensed(&mut self, tick: &Tick) {
        if self.player.flags & 0x200 == 0 || self.movement.input_flags & 0x400 != 0 {
            return;
        }
        let first = (0..4).map(|i| &self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB]).find(|r| state(r) == 1);
        if first.is_some_and(|r| (flags(r) & 0xE00) >> 9 == 4) {
            let flat = self.drawn_flat_byte;
            if self.level.creature_flats.iter().take(0x40).position(|&f| f == flat).is_some_and(|i| i + 1 < 0x18) {
                return;
            }
        }
        self.movement.input_flags |= 0x400;
        self.set_template_key(SENSED);
        let variant = self.template_variant(SENSED);
        let text = self.template_filled(tick, &variant, &crate::codes::Codes::default(), 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1BA3C`, `+1BAA0`: a target (DS:C6E5) drawn below their count on `seed` (the game's kept) until it is set (x
    /// and y not 0, not FFFFh), inside the level (the header's width and depth) and its map cell empty; it taken
    /// (FFFFh), DS:6DF2 and 6DF3 its place, and the creature `monster`'s flat (DS:C953's, the INF's flat kind 31 + it,
    /// as 82xxh) put in that cell; `player_flags` | 400h.
    fn job_flat_placed(&mut self, seed: u32, monster: u8) {
        let Some(cell) = self.job_target(seed) else { return };
        self.job_monster_put(cell, monster);
    }

    /// `+1B9C1`, a rescue's last level: a target drawn on the job's seed and taken (`+1BA3C`), DS:1244 its place;
    /// beside it (`+1BAC0`) the one to rescue, the INF's flat kind 11 (a woman's, +28h, 12) as 80xxh; on the target
    /// the job's monster (+30h, `+1BAA0`). Then a name made (`+12147`: the race the province's, +25h >> 5, on the seed
    /// +1Eh plus +8, +6 and +26h added to its low word) into DS:6DD4, which nothing reads (the program searched for
    /// 6DD4h; `+1214B` keeps the game's seed, and DS:98DE is read only after it writes it).
    fn rescue_placed(&mut self, job: usize) {
        let r = &self.jobs.palace[job * PALACE_JOB..(job + 1) * PALACE_JOB];
        let (seed, monster, woman) = (dword(r, 0), r[0x30], r[0x28]);
        let Some(cell) = self.job_target(seed) else { return };
        let Some(beside) = self.rescue_cell(cell) else { return };
        let flat = self.level.flat_kinds.get(0x0B + usize::from(woman)).copied().unwrap_or(0);
        if let Some(w) = self.map.as_mut().and_then(|m| m.get_mut(beside)) {
            *w = 0x8000 | u16::from(flat);
        }
        self.job_monster_put(cell, monster);
    }

    /// `+1BAC0`: from `cell`, DS:6DF4's word offsets (bytes in the map, a cell 2) in turn, the first whose map word is
    /// 0. The original has no count of them: with none of the eight cells around empty it would read on past the
    /// table, the program's text after it. No dungeon a job can go to has such a target (each a pair of random1.mif's
    /// blocks: `made.rs`'s `a_target_of_a_job_s_dungeon_has_a_cell_free_beside_it`), so it changes nothing.
    fn rescue_cell(&mut self, cell: usize) -> Option<usize> {
        let map = self.map.as_ref()?;
        let around = rrc_runtime::original::program().u16s(BESIDE, 8);
        let free = |&offset: &u16| {
            let c = usize::from(((cell * 2) as u16).wrapping_add(offset) >> 1);
            (map.get(c) == Some(&0)).then_some(c)
        };
        around.iter().find_map(free)
    }

    /// `+1BA3C`: a target (DS:C6E5) drawn below their count on `seed` (the game's kept) until it is set (x and y not
    /// 0, not FFFFh), inside the level (the header's width and depth) and its map cell empty; it taken (FFFFh). Its
    /// cell.
    fn job_target(&mut self, seed: u32) -> Option<usize> {
        let kept = self.random.seed;
        self.random.seed = seed;
        let (width, depth) = (crate::header_word(&self.level, 21), crate::header_word(&self.level, 23));
        let count = u16::from(self.level.target_count);
        let mut found = None;
        for _ in 0..0x10000 {
            let k = usize::from(self.random.range(0, count));
            let t = self.level.targets.get(k).copied().unwrap_or(0);
            let (x, y) = (t & 0xFF, t >> 8);
            if x == 0 || y == 0 || t == 0xFFFF || x >= width || y >= depth {
                continue;
            }
            let cell = usize::from(y) * 0x80 + usize::from(x);
            if self.map.as_ref().and_then(|m| m.get(cell)).is_none_or(|&w| w != 0) {
                continue;
            }
            found = Some((k, cell));
            break;
        }
        self.random.seed = kept;
        let Some((k, cell)) = found else {
            unported("a job's monster with no target cell free: the original draws on and on (ACD.EXE+1BA46)");
            return None;
        };
        self.level.targets[k] = 0xFFFF;
        Some(cell)
    }

    /// `+1BAA0`: DS:6DF2 and 6DF3 `cell`'s place (which nothing reads), the creature `monster`'s flat (DS:C953's, the
    /// INF's flat kind 31 + it, as 82xxh) put in that cell; `player_flags` | 400h.
    fn job_monster_put(&mut self, cell: usize, monster: u8) {
        let at = 0x1F + usize::from(monster);
        let flat = if at >= 0x20 {
            self.level.creature_flats.get(at - 0x20).copied().unwrap_or(0)
        } else {
            self.level.town_flat_kinds.get(at - 0x10).copied().unwrap_or(0)
        };
        if let Some(w) = self.map.as_mut().and_then(|m| m.get_mut(cell)) {
            *w = 0x8200 | u16::from(flat);
        }
        self.player.flags |= 0x400;
    }

    /// `+1B7A1`: +1Eh the seed after a percent draw, shifted left 2, its low bit 1 with the draw at most 40.
    fn job_seed_bit(&mut self, at: usize) {
        let p = self.random.percent();
        let bit = u32::from(p <= 0x28);
        let v = self.random.seed << 2 | bit;
        set_dword(&mut self.jobs.tavern[at..at + TAVERN_JOB], 0x1E, v);
    }

    /// `+1B728`: where the job goes, drawn below 4 (bits 12 to 15): 0 a tavern, 1 an equipment store, 3 a temple (an
    /// entry of their list drawn, all again while it is the tavern it is offered at), 2 the mages' guild's door.
    fn job_destination(&mut self, at: usize) {
        loop {
            let t = self.random.range(0, 4);
            let r = &mut self.jobs.tavern[at..at + TAVERN_JOB];
            set_flags(r, flags(r) & 0x0FFF | (t << 12));
            let lists = &self.town.lists;
            let (list, count) = match t {
                0 => (&lists.taverns, lists.tavern_count),
                1 => (&lists.stores, lists.store_count),
                3 => (&lists.temples, lists.temple_count),
                _ => {
                    let door = u32::from(lists.guild_door);
                    set_dword(&mut self.jobs.tavern[at..at + TAVERN_JOB], 0x14, door);
                    return;
                }
            };
            let list = list.clone();
            let k = usize::from(self.random.range(0, count));
            let entry = list.get(k).map_or(0, |e| u32::from_le_bytes(*e));
            if dword(&self.jobs.tavern[at..], 0x10) == entry {
                continue;
            }
            set_dword(&mut self.jobs.tavern[at..at + TAVERN_JOB], 0x14, entry);
            return;
        }
    }
}

/// `+1B516`: a place's kind by its id's place (modulo 32): at most 8 a city's 2, at most 16 a town's 1, else a
/// village's 0. Cities are the places 0 to 7 and towns 8 to 15: `jbe` takes the first town for a city and the first
/// village for a town (quirk `job_place_kind_off_by_one`).
fn job_place_kind(id: u8) -> u8 {
    let place = id % 0x20;
    let (city, town) = if rrc_runtime::keeps("job_place_kind_off_by_one") { (8, 0x10) } else { (7, 0x0F) };
    if place <= city {
        2
    } else if place <= town {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    /// Quirk `job_place_kind_off_by_one`: kept, the first town (place 8) a city's 2 and the first village (16) a
    /// town's 1; fixed, a town's 1 and a village's 0. A place is its id modulo 32.
    #[test]
    fn a_place_s_kind_both_ways() {
        assert_eq!(super::job_place_kind(7), 2);
        assert_eq!(super::job_place_kind(8), 2);
        assert_eq!(super::job_place_kind(0x10), 1);
        assert_eq!(super::job_place_kind(0x31), 0);
        rrc_runtime::fix("job_place_kind_off_by_one");
        assert_eq!(super::job_place_kind(0x27), 2);
        assert_eq!(super::job_place_kind(8), 1);
        assert_eq!(super::job_place_kind(0x10), 0);
    }
}
