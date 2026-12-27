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

/// The palace's templates: no job (0Dh), the question (0Eh), its refusal (0Fh), an offer (5 + the kind).
const NONE: u16 = 0x0D;
const QUESTION: u16 = 0x0E;
const REFUSED: u16 = 0x0F;
const OFFER: u16 = 5;
/// A job of the place ended: 10h + its kind.
const ENDED: u16 = 0x10;
/// The logbook's entry: 27h + the kind.
const LOGGED: u16 = 0x27;
/// The question's Y and N (DS:6D6E, "YN"; DS:6D71) and the template engine's (DS:6E8F; DS:6E92).
const QUESTION_LETTERS: u16 = 0x6D6E;
const QUESTION_OPTIONS: u16 = 0x6D71;
const YES_NO_LETTERS: u16 = 0x6E8F;
const YES_NO_OPTIONS: u16 = 0x6E92;
/// The clip the boxes are laid out in.
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The message boxes' look (`+1B5D6`: DS:102C's font, DS:9288 60h).
const LOOK: (u32, crate::interface::Tiles, u8) = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);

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

/// A Y or N's box, or yes and no's: its title a question's, made in DS:1044 (`+1B639`), or an offer's in DS:9A9E
/// (`+1BE26`: not `in_texts`).
fn yes_no(title: Vec<u8>, letters: u16, options: u16, in_texts: bool) -> ChoiceBox {
    let mut b = ChoiceBox::in_program(crate::choice::TEXTS, letters, options, CLIP, crate::interface::MARBLE);
    (b.title, b.in_texts) = (title, in_texts);
    b.font = crate::sheet_page::FONT;
    b.colour = 0x60;
    b
}

impl Arena {
    /// `+1A85E` at a palace, its ruler's flat clicked. True while a box waits.
    pub(crate) fn ruler_jobs(&mut self, tick: &Tick) -> bool {
        self.jobs_queued(0);
        if self.player.state & 0x4000 != 0 {
            return false;
        }
        let mut queue = Vec::new();
        if let Some(i) = (0..4).find(|&i| state(&self.jobs.palace[i * PALACE_JOB..]) == 2) {
            let kind = (word(&self.jobs.palace, i * PALACE_JOB + 4) & 0xE00) >> 9;
            queue.push(Queued { key: (OFFER + kind) as u8, palace: true, job: i });
        }
        self.jobs_done_here(&mut queue);
        self.jobs_queued(queue.len());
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
        self.jobs_unqueued();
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
        let choice = yes_no(text, QUESTION_LETTERS, QUESTION_OPTIONS, true);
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
        self.texts_made(&text);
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
        // +1AAA2 to +1AB52 (`job_offer_set_up`).
        let (to, dungeon) = self.job_offer_set_up(tick, true, job);
        // +1AB56: DS:137A the offer's key; +1B691: `moved_position` the place's while the text runs.
        let key = self.ruler.as_ref().map_or(0, |r| r.key);
        self.set_template_key(key);
        let kept = (self.moved.x, self.moved.y);
        (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
        let variant = self.template_variant(key);
        let codes = self.job_codes(true, job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let choice = yes_no(text, YES_NO_LETTERS, YES_NO_OPTIONS, false);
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
        // +1AB8D to +1ABF1 (`job_offer_taken`).
        let key = self.job_offer_taken(true, r.job, r.to, r.dungeon);
        // +1AC11: `+1BCAC` with AX 0: the text made in DS:9A9E, not DS:1044.
        let first = self.texts_first;
        self.ruler_text(tick, key, Some(r.job));
        self.texts_first = first;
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
