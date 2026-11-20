//! The tavern (roadmap phase 5; notes/systems.md, "The tavern"): its keeper clicked runs `tavern_menu` (+1D27C).
//! Its set-up (`+1D952`) clears the room's state, checks the jobs (`+1A85E`: the taverns' jobs offered at this door,
//! `+1A890`, each offered in turn by `+1A9F9`, which runs twice: an offer's text (`+1BCB4` with AX 1) asks Yes or No in
//! a choice box), draws the keeper's level and margins (`+163E7`, `+16438`), and the menu opens (MENU OPTIONS, DS:723C:
//! Buy drinks, Get a room, Sneak, Rumors, Exit).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::jobs::{TAVERN_JOB, state};
use crate::{Arena, unported};

/// MENU OPTIONS (DS:723C), its letters (DS:724D, "BGSRE") and its options (DS:7253); with a room had (DS:72B8,
/// "BRE"; DS:72BC).
const MENU_TITLE: u16 = 0x723C;
const MENU_LETTERS: u16 = 0x724D;
const MENU_OPTIONS: u16 = 0x7253;
const ROOM_LETTERS: u16 = 0x72B8;
const ROOM_OPTIONS: u16 = 0x72BC;
/// The template engine's Yes and No (DS:6E8F, "YN"; DS:6E92).
const YES_NO_LETTERS: u16 = 0x6E8F;
const YES_NO_OPTIONS: u16 = 0x6E92;
/// The clip the boxes are laid out in (the store's).
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The building's kind (DS:869B) a tavern is.
pub const TAVERN: u8 = 4;
/// The templates: the keeper's word before an offer (56h), the offer (57h + the kind), its refusal (5Bh), its
/// acceptance (56Fh with the flag 100h), the logbook's entry (27h + the kind, + 4D6h with 100h).
const BEFORE_OFFER: u16 = 0x56;
const OFFER: u16 = 0x57;
const REFUSED: u16 = 0x5B;
const ACCEPTED: u16 = 0x56F;
const LOGGED: u16 = 0x27;

/// Where the tavern's screens wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// A job's offer, Yes or No (`choice_wait`).
    #[default]
    Offer,
    /// MENU OPTIONS (`choice_wait`).
    Menu,
}

/// The tavern while its screens run: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tavern {
    pub wait: Wait,
    /// DS:6CA2's list (`+1B66C`): the jobs offered here, by their place among the taverns' four; DS:0AB0 its count.
    pub offers: Vec<usize>,
    /// The job offered (DS:0F72), and the `+1A9F9`s still to run after it (2 in all).
    pub offered: usize,
    pub runs_left: u8,
    /// DS:13CC, DS:13CA and DS:13CB: the keeper's level and margins.
    pub level: u8,
    pub margins: [u8; 2],
    /// DS:12BC, DS:12BE: a room had (its file read, or rented now); DS:1019 its hours left; DS:12CA its end.
    pub room_file: bool,
    pub room_rented: bool,
    pub room_hours: u16,
    pub room_end: u32,
    /// The offer's box (its title the offer's text, which lays out its options).
    #[serde(default)]
    pub offer_box: Option<ChoiceBox>,
    /// `moved_position` as `+1B691` found it (the place's own while the offer's text runs).
    #[serde(default)]
    pub kept_moved: (u16, u16),
}

/// MENU OPTIONS' box: with a room had, its own letters and options.
fn menu_box(room: bool) -> ChoiceBox {
    let (letters, options) = if room { (ROOM_LETTERS, ROOM_OPTIONS) } else { (MENU_LETTERS, MENU_OPTIONS) };
    ChoiceBox::in_program(MENU_TITLE, letters, options, CLIP, crate::interface::MARBLE)
}

/// A template's text as the title of a Yes or No box (`+1BE3A`).
fn yes_no(title: Vec<u8>) -> ChoiceBox {
    let mut b = ChoiceBox::in_program(MENU_TITLE, YES_NO_LETTERS, YES_NO_OPTIONS, CLIP, crate::interface::MARBLE);
    b.title = title;
    b
}

impl Arena {
    /// `tavern_menu` (+1D27C): DS:137F 4; with enemies active, closed at once; else the rooms' files of the town
    /// (`+1D9F1`), the screen kept (`+16DD6`), the set-up (`+1D952`) with its jobs, to the offer's or the menu's wait.
    /// True when it waits.
    pub(crate) fn tavern_menu(&mut self, tick: &Tick) -> bool {
        if self.counts.enemies != 0 {
            return false;
        }
        unported("the rooms' files of the town cleared past their time (ACD.EXE+1D9F1)");
        // +1DA55: the room's state none; wait_buttons_up; the keeper's picture and name (+164A0, +1DA6A: the
        // presentation's, `%nt`'s own seed).
        self.tavern = Some(crate::tavern::Tavern::default());
        self.buttons_let_go(tick);
        let quest = self.saved.engine_byte(0x0FE6);
        if self.player.state & 0x4000 == 0 && quest & 4 == 0 && quest & 2 != 0 {
            unported("the main quest's delivery at a tavern (ACD.EXE+1E817)");
        }
        // +1A85E: DS:0AB0 0; unless player_state & 4000h, the jobs offered at this door (+1A890), the taken ones done
        // here (+1A8D9), then +1A9F9; +1D952 runs +1A9F9 once more.
        let door = (self.town.door & 0xFF00) | ((self.town.door & 0xFF) >> 1);
        let mut offers = Vec::new();
        let mut runs = 1;
        if self.player.state & 0x4000 == 0 {
            for i in 0..4 {
                let r = &self.jobs.tavern[i * TAVERN_JOB..(i + 1) * TAVERN_JOB];
                if state(r) == 2 && u16::from_le_bytes([r[0x10], r[0x11]]) == door {
                    offers.push(i);
                }
            }
            if (0..4).any(|i| matches!(state(&self.jobs.tavern[i * TAVERN_JOB..]), 1 | 3)) {
                unported("the jobs taken checked as a tavern is visited (ACD.EXE+1A8D9)");
            }
            runs = 2;
        }
        if let Some(t) = &mut self.tavern {
            t.offers = offers;
            t.runs_left = runs;
        }
        self.tavern_offers(tick)
    }

    /// The `+1A9F9`s left: each the last job offered (DS:0AB0 one less) offered: the keeper's word first (`+1B5D6`
    /// with 56h), then its offer (57h + its kind, `+1BCB4` with AX 1: a Yes or No); with none, nothing. When all have
    /// run, `+1D96F` on. True when a box waits.
    fn tavern_offers(&mut self, tick: &Tick) -> bool {
        loop {
            let Some(t) = &mut self.tavern else { return false };
            if t.runs_left == 0 {
                break;
            }
            t.runs_left -= 1;
            let Some(job) = t.offers.pop() else { continue };
            t.offered = job;
            self.job_text_boxed(tick, BEFORE_OFFER);
            let r = &self.jobs.tavern[job * TAVERN_JOB..(job + 1) * TAVERN_JOB];
            if (u16::from_le_bytes([r[4], r[5]]) >> 12) == 7 {
                unported("a job going to a place's dungeon (ACD.EXE+1AAEC)");
            }
            let kind = (u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9;
            // +1AB56: DS:137A the offer's key; +1B691: moved_position the place's (its record's +26h and +28h << 7)
            // while the text runs, then back.
            self.template_key(OFFER + kind);
            let kept = (self.moved.x, self.moved.y);
            (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
            if let Some(t) = &mut self.tavern {
                t.kept_moved = kept;
            }
            unported("a job's texts' codes filled (ACD.EXE+2DA2A): its box's layout");
            let text = self.template_variant(OFFER + kind);
            let b = yes_no(text);
            if !self.open_choice(tick, &b) {
                continue;
            }
            if let Some(t) = &mut self.tavern {
                t.wait = Wait::Offer;
                t.offer_box = Some(b);
            }
            return !self.tavern_poll(tick, Wait::Offer, true);
        }
        self.tavern_set_up(tick)
    }

    /// DS:137A (`minute_timers`' third and fourth bytes): the template's key.
    fn template_key(&mut self, key: u16) {
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(5, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
    }

    /// `+1B5D6`: DS:137A the key, its template's text (a variant drawn, its codes) in a message box.
    fn job_text_boxed(&mut self, tick: &Tick, key: u16) {
        self.template_key(key);
        let text = self.template_variant(key);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message(tick, text, look);
    }

    /// An offer answered: Yes (`+1AB8D`): the third kind's escort's place (`+15169`, not ported), the keeper's
    /// word (56Fh, `+1BCAC`), the logbook's entry (27h + the kind + 4D6h, `+27E3A`: not ported), the job taken
    /// (its state 1); else (`+1AC63`) its state 0 and the keeper's word (5Bh). Then the `+1A9F9`s left.
    fn job_offer_answered(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let Some(job) = self.tavern.as_ref().map(|t| t.offered) else { return false };
        // +1AB7F: moved_position back.
        if let Some(t) = &self.tavern {
            (self.moved.x, self.moved.y) = t.kept_moved;
        }
        let at = job * TAVERN_JOB;
        let flags = u16::from_le_bytes([self.jobs.tavern[at + 4], self.jobs.tavern[at + 5]]);
        if choice == Some(0) {
            let kind = (flags & 0xE00) >> 9;
            if kind == 3 {
                unported("an escort's job taken: its person's place (ACD.EXE+1AB9E: +15169)");
            }
            let accepted = if flags & 0x100 != 0 { ACCEPTED } else { 0 };
            if accepted == 0 {
                unported("a job's acceptance without the flag 100h (ACD.EXE+1AC0F: DS:137A as it was)");
            }
            self.job_text_boxed(tick, accepted);
            let logged = LOGGED + kind + if flags & 0x100 != 0 { 0x4D6 } else { 0 };
            self.template_key(logged);
            let _ = self.template_variant(logged);
            unported("the job's logbook entry (ACD.EXE+27E3A)");
            let v = (flags & 0xFF3F) | 0x40;
            self.jobs.tavern[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
        } else {
            let v = flags & 0xFF3F;
            self.jobs.tavern[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
            self.job_text_boxed(tick, REFUSED);
        }
        self.tavern_offers(tick)
    }

    /// `+1D96F` on: the keeper's level and margins (`+163E7`, `+16438`), DS:13C9 by the holiday (`+1638A`), the room's
    /// file (`+1D98C`: not ported, none), then MENU OPTIONS (`+1D2A1`: the buttons let go, the pointer, the box).
    /// True when it waits.
    fn tavern_set_up(&mut self, tick: &Tick) -> bool {
        let level = crate::store::stock_level(&mut self.random, self.location.kind);
        let margins = crate::store::stock_margins(&mut self.random, TAVERN, level);
        unported("a tavern's room's file read (ACD.EXE+1D98C)");
        if let Some(t) = &mut self.tavern {
            t.level = level;
            t.margins = margins;
        }
        self.tavern_menu_again(tick)
    }

    /// `+1D2A1`: the buttons let go (`+08FC4`), the pointer (the presentation's), MENU OPTIONS. True when it waits.
    fn tavern_menu_again(&mut self, tick: &Tick) -> bool {
        self.mouse.update(&mut self.movement.buttons, tick);
        let room = self.tavern.as_ref().is_some_and(|t| t.room_rented || t.room_file);
        if !self.open_choice(tick, &menu_box(room)) {
            self.tavern_closed();
            return false;
        }
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::Menu;
        }
        !self.tavern_poll(tick, Wait::Menu, true)
    }

    /// The sync point of the tavern's wait.
    pub(crate) fn tavern_waits_at(&self) -> &'static str {
        "choice_wait"
    }

    /// A tick at the tavern's wait. True when it closed.
    pub(crate) fn tavern_tick(&mut self, tick: &Tick) -> bool {
        let Some(t) = &self.tavern else {
            unported("a wait in a tavern's screen the port didn't open (a transplant into it)");
            return false;
        };
        self.tavern_poll(tick, t.wait, false)
    }

    /// The tavern's waits from their wait on: reached in the pass (`arrived`), a wait is the next tick if the hit
    /// counts; else polled, and on. True when the tavern closed.
    fn tavern_poll(&mut self, tick: &Tick, wait: Wait, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            match wait {
                Wait::Offer => {
                    let Some(b) = self.tavern.as_ref().and_then(|t| t.offer_box.clone()) else { return true };
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !self.job_offer_answered(tick, choice);
                    }
                }
                Wait::Menu => {
                    let room = self.tavern.as_ref().is_some_and(|t| t.room_rented || t.room_file);
                    if let Some(choice) = self.choice_poll(tick, &menu_box(room)) {
                        return !self.tavern_menu_chosen(tick, choice, room);
                    }
                }
            }
        }
    }

    /// MENU OPTIONS answered: Esc or Exit closes the tavern; the rest not ported yet (closing). True while it runs.
    fn tavern_menu_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice, room: bool) -> bool {
        let exit = if room { 2 } else { 4 };
        match choice {
            None => !self.tavern_closed(),
            Some(i) if i == exit => !self.tavern_closed(),
            Some(i) => {
                let names = if room {
                    ["Buy drinks +1D4C3", "Rumors +1D68C", ""]
                } else {
                    ["Buy drinks +1D4C3", "Get a room +1D5CB", "Sneak +1D5D9"]
                };
                let what = if !room && i == 3 { "Rumors +1D68C" } else { names[i.min(2)] };
                unported(&format!("the tavern's {what} (ACD.EXE)"));
                let _ = tick;
                !self.tavern_closed()
            }
        }
    }

    /// `+1D312`: the room's file written or deleted (`+1D3D1`, not ported), DS:137F FFh, the screen as it was
    /// (`+16DF3`, the presentation's) and the interface drawn again. True (closed).
    fn tavern_closed(&mut self) -> bool {
        self.tavern = None;
        self.interface.stale = true;
        true
    }
}
