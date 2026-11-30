//! The palace's ruler's jobs (roadmap phase 10; notes/systems.md, "A palace's job"): the ruler's flat clicked
//! (`+1F5D8`) without the main quest's step there runs `+1A85E`: DS:0AB0 0; unless `player_state` & 4000h, the first
//! palace's job offered (its state 2, `+1A8BB`) queued with its key (5 + its kind; any palace's record, wherever it was
//! made), the jobs done here (`+1A8D9`), then `+1A9F9` once: a palace's job of this place ended (`+1B466`), its text
//! (10h + its kind, by its own seed); none queued, its "no work" (0Dh, `+1B5D6`); a job done, its text; else the
//! question (0Eh, `+1B618`: a Yes or No), whose No is its refusal (0Fh) with the job still offered and whose Yes the
//! offer: DS:8A52, 8A54 the place its +24h names (`+1AAA2`), for a job to a dungeon (where it goes 7, `+1AAEC`) its
//! name made (DS:6D27's by +32h, its codes filled), a dungeon of the province's drawn and named (`+27B7A` with 1),
//! DS:8A52 and 8A54 its place and the job's last minute by the journey there (DS:193D's province, `+147A9`); the
//! offer's text a Yes or No (`+1BCB4` with AX 1, `moved_position` the place's while it runs). Refused, its state 0 and
//! 0Fh; taken (`+1AB8D`), a job to a dungeon's dungeon marked on the map (`+27B7A` with 4) and its number at +14h, the
//! acceptance's text (56Dh, a dungeon's 56Ch, with the flags' 100h 56Fh; `+1BCAC`), the logbook's entry (27h + the
//! kind, + 4D6h with 100h; `+27E3A`), its state 1.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::jobs::{PALACE_JOB, Queued, state};
use crate::{Arena, unported};

/// The data segment.
const DS: u32 = 0x3BA00;
/// The palace's templates: no job (0Dh), the question (0Eh), its refusal (0Fh), an offer (5 + the kind).
const NONE: u16 = 0x0D;
const QUESTION: u16 = 0x0E;
const REFUSED: u16 = 0x0F;
const OFFER: u16 = 5;
/// A job of the place ended: 10h + its kind.
const ENDED: u16 = 0x10;
/// The acceptance's texts: 56Dh, a dungeon's 56Ch, with the flags' 100h 56Fh; the logbook's entry 27h + the kind.
const ACCEPTED: u16 = 0x56D;
const ACCEPTED_DUNGEON: u16 = 0x56C;
const ACCEPTED_FLAGGED: u16 = 0x56F;
const LOGGED: u16 = 0x27;
/// The question's Y and N (DS:6D6E, "YN"; DS:6D71) and the template engine's (DS:6E8F; DS:6E92).
const QUESTION_LETTERS: u16 = 0x6D6E;
const QUESTION_OPTIONS: u16 = 0x6D71;
const YES_NO_LETTERS: u16 = 0x6E8F;
const YES_NO_OPTIONS: u16 = 0x6E92;
/// The clip the boxes are laid out in.
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// DS:6D27: a job's dungeon's names, by its +32h ("%at of %dnl", "%dnl's %at", "%mn's Lair").
const DUNGEON_NAMES: u32 = DS + 0x6D27;
/// The message boxes' look (`+1B5D6`: DS:102C's font, DS:9288 60h).
const LOOK: (u32, crate::interface::Tiles, u8) = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
/// Where a job goes that is a dungeon's (`+1B4A6`).
const TO_DUNGEON: u16 = 7;

/// Where the ruler's boxes wait (`choice_wait`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    Question,
    Offer,
}

/// The ruler's boxes while they wait: the port's own, unmapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ruler {
    pub wait: Wait,
    pub choice: ChoiceBox,
    /// The job (DS:0F72), its key (DS:1252), where it goes (DS:1254) and its dungeon's number (DS:126C).
    pub job: usize,
    pub key: u16,
    pub to: u16,
    pub dungeon: u16,
    /// `moved_position` as `+1B691` found it (the place's own while the offer's text runs).
    pub kept_moved: (u16, u16),
    /// DS:8A56 as `+1A9F9` found it: 0 while it runs, put back at its end (`+1AC95`).
    #[serde(default)]
    pub kept_done: u8,
}

fn word(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}

fn yes_no(title: Vec<u8>, letters: u16, options: u16) -> ChoiceBox {
    let mut b = ChoiceBox::in_program(0, letters, options, CLIP, crate::interface::MARBLE);
    b.title = title;
    b.font = crate::sheet_page::FONT;
    b.colour = 0x60;
    b
}

impl Arena {
    /// `+1A85E` at a palace, its ruler's flat clicked. True while a box waits.
    pub(crate) fn ruler_jobs(&mut self, tick: &Tick) -> bool {
        if self.player.state & 0x4000 != 0 {
            return false;
        }
        let mut queue = Vec::new();
        if let Some(i) = (0..4).find(|&i| state(&self.jobs.palace[i * PALACE_JOB..]) == 2) {
            let kind = (word(&self.jobs.palace, i * PALACE_JOB + 4) & 0xE00) >> 9;
            queue.push(Queued { key: (OFFER + kind) as u8, palace: true, job: i });
        }
        self.jobs_done_here(&mut queue);
        // +1A9F9: DS:8A56 kept and 0 while it runs, put back at its end (`+1AC95`).
        let kept_done = std::mem::replace(&mut self.jobs.done_kept, 0);
        // (DS:0D48 1): a palace's job of this place ended (`+1B466`, any kind) first: DS:0F72 it, the
        // random seed its +1Eh while its text (10h + its kind, `+1B5D6`) is drawn and filled, then put back.
        if let Some(i) = self.ended_job(0xFFFF, self.location.id) {
            self.jobs.record = crate::jobs::record_of(true, i);
            let r = &self.jobs.palace[i * PALACE_JOB..(i + 1) * PALACE_JOB];
            let seed = u32::from_le_bytes([r[0x1E], r[0x1F], r[0x20], r[0x21]]);
            let kind = (word(r, 4) & 0xE00) >> 9;
            let kept = std::mem::replace(&mut self.random.seed, seed);
            self.ruler_text(tick, ENDED + kind, Some(i));
            self.random.seed = kept;
            self.jobs.done_kept = kept_done;
            return false;
        }
        let Some(q) = queue.pop() else {
            self.ruler_text(tick, NONE, None);
            self.jobs.done_kept = kept_done;
            return false;
        };
        // +1AA66: DS:0F72 the record taken off the queue.
        self.jobs.record = crate::jobs::record_of(q.palace, q.job);
        if q.key & 0x80 != 0 {
            // +1AC82: a job done's text (its key negated back), over the view.
            let clip = self.clip_now();
            self.job_message_in(tick, u16::from(q.key.wrapping_neg()), q.palace, q.job, clip);
            self.jobs.done_kept = kept_done;
            return false;
        }
        if self.player.state & 0x20 != 0 {
            unported("the palace's question with player_state & 20h (ACD.EXE+1B634: DS:137E 28h, DS:1038's font)");
        }
        // +1B618: the question's text (its letter by the season and the weather), the title of a Y or N.
        self.set_template_key(QUESTION);
        let (full, set) = self.lettered_key(QUESTION);
        let variant = self.template_variant_nth(full, set);
        let codes = self.job_codes(true, q.job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let choice = yes_no(text, QUESTION_LETTERS, QUESTION_OPTIONS);
        if !self.open_choice(tick, &choice) {
            self.jobs.done_kept = kept_done;
            return false;
        }
        self.ruler = Some(Ruler {
            wait: Wait::Question,
            choice,
            job: q.job,
            key: u16::from(q.key),
            to: 0,
            dungeon: 0,
            kept_moved: (self.moved.x, self.moved.y),
            kept_done,
        });
        !self.ruler_poll(tick, true)
    }

    /// `+1B5D6`: DS:137E 0, DS:137A the key, its template's text (`+1BCB4` with AX 2) in a message box; the codes'
    /// job `job`'s, none for none.
    fn ruler_text(&mut self, tick: &Tick, key: u16, job: Option<usize>) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = job.map_or_else(crate::codes::Codes::default, |j| self.job_codes(true, j));
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        self.boxed_message_over_view(tick, text, LOOK);
    }

    /// A tick at the ruler's box.
    pub(crate) fn ruler_tick(&mut self, tick: &Tick) -> bool {
        if self.ruler.is_none() {
            unported("a wait at the palace's ruler's box the port didn't open (a transplant into it)");
            return false;
        }
        self.ruler_poll(tick, false)
    }

    /// The ruler's box from its wait on. True when it and what follows it ended.
    fn ruler_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            let Some((wait, choice)) = self.ruler.as_ref().map(|r| (r.wait, r.choice.clone())) else { return true };
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            if let Some(answer) = self.choice_poll(tick, &choice) {
                let yes = answer == Some(0);
                return match wait {
                    Wait::Question => !self.ruler_asked(tick, yes),
                    Wait::Offer => {
                        self.ruler_offer_answered(tick, yes);
                        true
                    }
                };
            }
        }
    }

    /// The question answered: No (`+1AC7D`), the refusal's text (0Fh), the job still offered; Yes, the offer. True
    /// while it waits.
    fn ruler_asked(&mut self, tick: &Tick, yes: bool) -> bool {
        let Some(job) = self.ruler.as_ref().map(|r| r.job) else { return false };
        if !yes {
            let kept_done = self.ruler.take().map_or(0, |r| r.kept_done);
            self.ruler_text(tick, REFUSED, Some(job));
            self.jobs.done_kept = kept_done;
            return false;
        }
        let at = job * PALACE_JOB;
        let flags = word(&self.jobs.palace, at + 4);
        if flags & 0x100 == 0 {
            // +1AAAD: DS:8A52 and 8A54 the place +24h names (its province's record, the place & 1Fh).
            let place = self.jobs.palace[at + 0x24];
            self.codes_kept.seeds = crate::location::place_of(self.games.slot, place >> 5, place & 0x1F);
            // +1AADD: the location's province's record read again.
            self.province_loaded = self.location.province;
        }
        let to = flags >> 12;
        let mut dungeon = 0;
        if to == TO_DUNGEON {
            // +1AAEC: the dungeon's name (DS:6D27's by +32h into DS:6D49, its codes filled), a dungeon of the
            // province's named (`+27B7A` with 1): DS:8A52 and 8A54 its place, DS:126C its number; the journey there
            // (DS:193E, 1940 its place, DS:193D as it was), doubled but for a kind 6, the level and 1 more, its last
            // minute.
            let n = usize::from(word(&self.jobs.palace, at + 0x32));
            let pattern = crate::choice::text(crate::texts::nth_place(DUNGEON_NAMES, n));
            let codes = self.job_codes(true, job);
            let name = self.codes_filled(tick, &pattern, &codes);
            let province = self.location.province;
            let (number, x, y, buffer) = self.dungeon_named(province, &name);
            self.codes_kept.dungeon_name = buffer.clone();
            self.codes_kept.seeds = (x, y);
            dungeon = number;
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
            let r = &mut self.jobs.palace[at..at + PALACE_JOB];
            let end = (u32::from(days) * 0x5A0).wrapping_add(u32::from_le_bytes([r[8], r[9], r[10], r[11]]));
            r[0x0C..0x10].copy_from_slice(&end.to_le_bytes());
        }
        // +1AB56: DS:137A the offer's key; +1B691: `moved_position` the place's while the text runs.
        let key = self.ruler.as_ref().map_or(0, |r| r.key);
        self.set_template_key(key);
        let kept = (self.moved.x, self.moved.y);
        (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
        let variant = self.template_variant(key);
        let codes = self.job_codes(true, job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let choice = yes_no(text, YES_NO_LETTERS, YES_NO_OPTIONS);
        if !self.open_choice(tick, &choice) {
            (self.moved.x, self.moved.y) = kept;
            self.jobs.done_kept = self.ruler.take().map_or(0, |r| r.kept_done);
            return false;
        }
        if let Some(r) = &mut self.ruler {
            r.wait = Wait::Offer;
            r.choice = choice;
            r.to = to;
            r.dungeon = dungeon;
            r.kept_moved = kept;
        }
        !self.ruler_poll(tick, true)
    }

    /// The offer answered (`+1AB7F`: `moved_position` back): refused (`+1AC63`), its state 0 and the refusal's text
    /// (0Fh); taken (`+1AB8D`), see the module's top.
    fn ruler_offer_answered(&mut self, tick: &Tick, yes: bool) {
        let Some(r) = self.ruler.take() else { return };
        (self.moved.x, self.moved.y) = r.kept_moved;
        let at = r.job * PALACE_JOB;
        let flags = word(&self.jobs.palace, at + 4);
        if !yes {
            let v = flags & 0xFF3F;
            self.jobs.palace[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
            self.ruler_text(tick, REFUSED, Some(r.job));
            self.jobs.done_kept = r.kept_done;
            return;
        }
        let kind = (flags & 0xE00) >> 9;
        if kind == 3 {
            // +1AB9E: the escorted joins (`+15169`), as a tavern's.
            self.escort_joins(true, r.job);
        }
        let mut key = ACCEPTED;
        if r.to == TO_DUNGEON {
            // +1ABC9: the dungeon marked on the province's map (`+27B7A` with 4): DS:8A52 and 8A54 its place, +14h its
            // number.
            let (x, y) = self.dungeon_marked(self.location.province, r.dungeon);
            self.codes_kept.seeds = (x, y);
            let number = u32::from(r.dungeon);
            self.jobs.palace[at + 0x14..at + 0x18].copy_from_slice(&number.to_le_bytes());
            key = ACCEPTED_DUNGEON;
        }
        if flags & 0x100 != 0 {
            key = ACCEPTED_FLAGGED;
        }
        // +1AC11: `+1BCAC` with AX 0.
        self.ruler_text(tick, key, Some(r.job));
        // +1AC14: the logbook's entry, `moved_position` the place's while its text is made (`+1B691`).
        let logged = LOGGED + kind + if flags & 0x100 != 0 { 0x4D6 } else { 0 };
        self.set_template_key(logged);
        let kept = (self.moved.x, self.moved.y);
        (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
        let variant = self.template_variant(logged);
        let codes = self.job_codes(true, r.job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        (self.moved.x, self.moved.y) = kept;
        self.logbook_add(&text);
        let v = (flags & 0xFF3F) | 0x40;
        self.jobs.palace[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
        self.jobs.done_kept = r.kept_done;
    }
}
