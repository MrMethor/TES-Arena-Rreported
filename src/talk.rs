//! The citizens' talk (roadmap phase 4; notes/systems.md, "The citizens' talk"). A click on a citizen (an actor below
//! the enemies, its state from C0h) or on a flat outdoors runs `npc_click` (+1F70E, from `+1F546`): nothing beyond two
//! cells (`+20042`); else the game's seed and DS:1030 kept, and for a citizen ASK ABOUT ? (DS:8523, "WHR": Who are
//! you?, Where is..., Rumors, Exit) round after round, each answer a template's text in a message box (`+1BCB4` with
//! its key in `minute_timers`' word at +2, `+59CC`), until Exit (`world_flags2` & EF7Fh, DS:CB5E 0, the buttons let
//! go) or Esc; either way the seed and DS:1030 put back.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::{Arena, unported};

/// ASK ABOUT ? (DS:8523), its letters (DS:8532, "WHR") and its options (DS:8536: Exit has no letter).
const ASK_TITLE: u16 = 0x8523;
const ASK_LETTERS: u16 = 0x8532;
const ASK_OPTIONS: u16 = 0x8536;
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The actors' records in the data segment (`actors`, DS:0AB3), the enemies' from 0C57, 28 bytes each.
const ACTORS: u16 = 0x0AB3;
const RECORD: u16 = 28;

/// Where the talk waits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// ASK ABOUT ? (`choice_wait`).
    #[default]
    Ask,
}

/// A talk while it runs: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub wait: Wait,
    /// The citizen talked to (DS:CB5E's record): its place in `actors`.
    pub actor: usize,
    /// The game's seed as the talk began (`+1F723`), put back as it ends.
    pub seed: u32,
}

fn ask_box() -> ChoiceBox {
    ChoiceBox::in_program(ASK_TITLE, ASK_LETTERS, ASK_OPTIONS, CLIP, crate::interface::MARBLE)
}

impl Arena {
    /// `npc_click` (+1F70E), the view's pick an actor's record or a flat outdoors: beyond two cells (`+20042`: the
    /// larger of the distances in cells plus a quarter of the smaller, from `moved_position`), nothing; a flat
    /// (state below C0h: a keeper in the wilderness, water, a building's sign...) not ported; a citizen, its talk.
    /// True when its screen waits.
    pub(crate) fn npc_click(&mut self, tick: &Tick) -> bool {
        let pick = self.view.pick;
        let actor = (crate::clicks::ACTORS_START..crate::clicks::ENEMIES)
            .contains(&pick)
            .then(|| usize::from((pick - ACTORS) / RECORD));
        let record = match actor {
            Some(i) => self.actors[i].clone(),
            None => self.picked.clone(),
        };
        let cell = |a: u16, b: u16| ((a >> 7) as i16 - (b >> 7) as i16).unsigned_abs();
        let (dx, dy) = (cell(record.x, self.moved.x), cell(record.y, self.moved.y));
        let (near, far) = if dx <= dy { (dx, dy) } else { (dy, dx) };
        if (near >> 2) + far > 2 {
            return false;
        }
        let Some(actor) = actor.filter(|_| record.state >= 0xC0) else {
            unported("a flat clicked outdoors (ACD.EXE+1F734: a keeper in the wilderness, water, +1FD15)");
            return false;
        };
        self.talk = Some(Talk { actor, seed: self.random.seed, ..Talk::default() });
        self.talk_ask(tick)
    }

    /// `+1F7C3` (`LAB_de83`): stealing (`player_flags` & 1, `+200B7`) not ported; else the pointer off and ASK ABOUT
    /// (`+17789`, `+11B4E`, `+17794`: the screen kept and put back, the presentation's). True when it waits.
    fn talk_ask(&mut self, tick: &Tick) -> bool {
        if self.player.flags & 1 != 0 {
            unported("stealing from a citizen (ACD.EXE+1F7CB: +200B7, +256AF)");
            return self.talk_exit(tick);
        }
        if !self.open_choice(tick, &ask_box()) {
            return self.talk_exit(tick);
        }
        if let Some(t) = &mut self.talk {
            t.wait = Wait::Ask;
        }
        !self.talk_poll(tick, true)
    }

    /// The sync point of the talk's wait.
    pub(crate) fn talk_waits_at(&self) -> &'static str {
        "choice_wait"
    }

    /// A tick at the talk's wait. True when it ended.
    pub(crate) fn talk_tick(&mut self, tick: &Tick) -> bool {
        if self.talk.is_none() {
            unported("a wait in a talk the port didn't open (a transplant into it)");
            return false;
        }
        self.talk_poll(tick, false)
    }

    /// The talk's waits from their wait on. True when it ended.
    fn talk_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if self.talk.is_none() {
                return true;
            }
            if arrived {
                if self.arrives(self.talk_waits_at(), tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            if let Some(choice) = self.choice_poll(tick, &ask_box()) {
                return !self.talk_chosen(tick, choice);
            }
        }
    }

    /// ASK ABOUT answered (`+1F7F6`): Exit, the talk's end; Esc, its end without the rest (`LAB_e3c3`); Who are you?
    /// its answer; Where is... and Rumors not ported (the box again). True while it runs.
    fn talk_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        match choice {
            Some(3) => self.talk_exit(tick),
            None => {
                self.talk_ended();
                false
            }
            Some(0) => {
                // +1F841: a citizen's record's data | 8000h the first time (64h), then 73h.
                let Some(i) = self.talk.as_ref().map(|t| t.actor) else { return false };
                let a = &mut self.actors[i];
                let key = if a.data & 0x8000 != 0 {
                    0x73
                } else {
                    a.data |= 0x8000;
                    0x64
                };
                self.talk_told(tick, key)
            }
            Some(1) => {
                unported("a citizen asked where a place is (ACD.EXE+1F8BF: the places' lists, +1FF80's directions)");
                self.talk_ask(tick)
            }
            _ => {
                unported("a citizen asked for rumors (ACD.EXE+1FB25: the seed the timer's count, its box, the quest's)");
                self.talk_ask(tick)
            }
        }
    }

    /// `+1FCBD` (`LAB_e37d`): DS:137E and DS:101C 0, the key in `minute_timers`' word at +2, its text (`+1BCB4`: a
    /// variant, its codes by their own seed), the message box (`+59CC`, its wait), then ASK ABOUT again.
    fn talk_told(&mut self, tick: &Tick, key: u16) -> bool {
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(4, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
        let text = self.template_variant(key);
        let record = self.talk.as_ref().map_or(0, |t| ACTORS + RECORD * t.actor as u16);
        self.template_codes(tick, &text, record);
        unported("a citizen's answer's codes' texts (ACD.EXE+2DA2A), the presentation's");
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message(tick, text, look);
        self.talk_ask(tick)
    }

    /// Exit (`LAB_debc`): `world_flags2` & EF7Fh, DS:CB5E 0, the buttons let go (`wait_buttons_up`), then the end.
    fn talk_exit(&mut self, tick: &Tick) -> bool {
        self.flags.world2 &= 0xEF7F;
        self.view.pick = 0;
        self.buttons_let_go(tick);
        self.talk_ended();
        false
    }

    /// The talk's end (`LAB_e3c3`): DS:1030 (the presentation's) and the game's seed put back.
    fn talk_ended(&mut self) {
        if let Some(t) = self.talk.take() {
            self.random.seed = t.seed;
        }
    }
}

