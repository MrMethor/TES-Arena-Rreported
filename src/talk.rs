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
/// Rumor Type (DS:857B), its letters (DS:8589, "GW") and its options (DS:858C: General, Work).
const RUMOR_TITLE: u16 = 0x857B;
const RUMOR_LETTERS: u16 = 0x8589;
const RUMOR_OPTIONS: u16 = 0x858C;
/// The actors' records in the data segment (`actors`, DS:0AB3), the enemies' from 0C57, 28 bytes each.
const ACTORS: u16 = 0x0AB3;
const RECORD: u16 = 28;
/// Where is...'s lists (`+17074` kind 9, DS:5105's spec): the nine places (DS:85D3's names), then the town's inns or
/// temples by name.
const PLACES: crate::listbox::Spec = crate::listbox::Spec { at: 0x5105 };
/// The program's second data segment (3276h): the inns' and temples' names' words.
const DS2: u32 = 0x32760;

/// Where the talk waits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// ASK ABOUT ? (`choice_wait`).
    #[default]
    Ask,
    /// Where is...: the places' list (`list_wait`).
    Places,
    /// Where is...: the inns' (0) or the temples' (1) names (`list_wait`).
    Named(u8),
    /// Rumor Type (`choice_wait`).
    Rumor,
}

/// A talk while it runs: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub wait: Wait,
    /// The citizen talked to (DS:CB5E's record): its place in `actors`.
    pub actor: usize,
    /// The game's seed as the talk began (`+1F723`), put back as it ends.
    pub seed: u32,
    /// The places' lists' own state (the list box's), and `button_flags` as `+17074` found it.
    #[serde(default)]
    pub list: crate::listbox::ListBox,
    #[serde(default)]
    pub button_flags: u8,
    /// DS:1044: each named row's place in the town's list, as the names' sort left them (`+00C36`, `+00BC6`).
    #[serde(default)]
    pub named: Vec<u8>,
    /// DS:A862: the main quest's place's row in Where is...'s list (none: 9 rows).
    #[serde(default)]
    pub quest_row: Option<u16>,
}

/// The main quest's places by the staff's pieces found (DS:0F77): their province (DS:80EC), city (DS:80F4's names)
/// and dungeon (DS:1C7E's names), and the building there that holds its step (DS:8223: 0 a palace, 7 a mages' guild,
/// else a temple).
const QUEST_PROVINCES: u32 = 0x3BA00 + 0x80EC;
const QUEST_CITIES: u32 = 0x3BA00 + 0x80F4;

/// The list's rows' height: the interface's font's.
fn list_row() -> u8 {
    crate::interface::Font::named(crate::interface::TEENY_FONT).byte(0)
}

/// `+00BC6`: the names sorted, each place taking any after it that `+09C0A` puts before it (the first byte that
/// differs, by its difference's sign; a name ended first goes first), the places' indexes (DS:1044) along.
fn names_sorted(names: &mut [Vec<u8>], index: &mut [u8]) {
    let n = names.len();
    if n <= 1 {
        return;
    }
    let after = |a: &[u8], b: &[u8]| {
        for k in 0..=b.len() {
            let (x, y) = (a.get(k).copied().unwrap_or(0), b.get(k).copied().unwrap_or(0));
            if x != y {
                return (x.wrapping_sub(y) as i8) > 0;
            }
        }
        false
    };
    for i in 0..n - 1 {
        for j in i + 1..n {
            if after(&names[i], &names[j]) {
                names.swap(i, j);
                index.swap(i, j);
            }
        }
    }
}

fn ask_box() -> ChoiceBox {
    ChoiceBox::in_program(ASK_TITLE, ASK_LETTERS, ASK_OPTIONS, CLIP, crate::interface::MARBLE)
}

fn rumor_box() -> ChoiceBox {
    ChoiceBox::in_program(RUMOR_TITLE, RUMOR_LETTERS, RUMOR_OPTIONS, CLIP, crate::interface::MARBLE)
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
        match self.talk.as_ref().map(|t| t.wait) {
            Some(Wait::Places | Wait::Named(_)) => "list_wait",
            _ => "choice_wait",
        }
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
            match self.talk.as_ref().map(|t| t.wait) {
                Some(Wait::Places) => {
                    if let Some(row) = self.talk_list_poll(tick) {
                        return !self.place_chosen(tick, row);
                    }
                }
                Some(Wait::Named(kind)) => {
                    if let Some(row) = self.talk_list_poll(tick) {
                        return !self.named_chosen(tick, kind, row);
                    }
                }
                Some(Wait::Rumor) => {
                    if let Some(choice) = self.choice_poll(tick, &rumor_box()) {
                        return !self.rumor_chosen(tick, choice);
                    }
                }
                _ => {
                    if let Some(choice) = self.choice_poll(tick, &ask_box()) {
                        return !self.talk_chosen(tick, choice);
                    }
                }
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
            Some(1) => self.talk_where(tick),
            _ => self.talk_rumors(tick),
        }
    }

    /// Rumors (`+1FBAB`): the game's seed the timer's count (+1FBB3, put back as the talk ends), Rumor Type
    /// (`+11B4E`). True while it runs.
    fn talk_rumors(&mut self, tick: &Tick) -> bool {
        self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+1FBB3").u16("timer_count"));
        if !self.open_choice(tick, &rumor_box()) {
            return self.talk_exit(tick);
        }
        if let Some(t) = &mut self.talk {
            t.wait = Wait::Rumor;
        }
        !self.talk_poll(tick, true)
    }

    /// Rumor Type answered (`+1FBD7`): while the main quest's state (DS:0F42 & C0h) is set, its rumor (A8h, A2h, or
    /// A1h + DS:0F42 & E00h >> 9); Esc, the talk's end; General: a citizen without its data's 8 9Fh; else a percent
    /// over twice the level + 1 (at most 20) B9h, under it the quest's (`+1FDE3`, not ported); Work: a citizen
    /// without its flags' 8 A0h; in the wilderness nothing; else the nearest tavern's job offered (`+20069`), by its
    /// distance in cells BFh, BBh (to 50h) or BAh + its kind, none A0h. Then the answer. True while it runs.
    fn rumor_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let quest = u16::from_le_bytes([self.saved.engine_byte(0x0F42), self.saved.engine_byte(0x0F43)]);
        if quest & 0xC0 != 0 {
            let part = (quest & 0xE00) >> 9;
            let key = match part {
                0 => 0xA8,
                1 => 0xA2,
                p => 0xA1 + p,
            };
            return self.talk_told(tick, key);
        }
        let Some(i) = self.talk.as_ref().map(|t| t.actor) else { return false };
        let (data, flags) = (self.actors[i].data, self.actors[i].flags);
        match choice {
            None => {
                self.talk_ended();
                false
            }
            Some(0) => {
                if data & 8 == 0 {
                    return self.talk_told(tick, 0x9F);
                }
                let percent = self.random.percent();
                let most = ((u16::from(self.player.record.level) + 1) * 2).min(0x14);
                if percent > most {
                    return self.talk_told(tick, 0xB9);
                }
                unported("a rumor of the main quest's next place (ACD.EXE+1FDE3: +1E6DA, CCh + DS:0FDD)");
                self.talk_ask(tick)
            }
            _ => {
                if flags & 8 == 0 {
                    return self.talk_told(tick, 0xA0);
                }
                if self.place_unknown(tick) {
                    return self.talk_ask(tick);
                }
                // +20069: the taverns' jobs offered (state 2), the nearest in cells (+20042) where its place is.
                let (px, py) = (self.moved.x >> 7, self.moved.y >> 7);
                let mut best: Option<(u16, usize)> = None;
                for j in 0..4 {
                    let r = &self.jobs.tavern[j * crate::jobs::TAVERN_JOB..(j + 1) * crate::jobs::TAVERN_JOB];
                    if crate::jobs::state(r) != 2 {
                        continue;
                    }
                    let dx = (u16::from(r[0x10]).wrapping_sub(px) as i16).unsigned_abs();
                    let dy = (u16::from(r[0x11]).wrapping_sub(py) as i16).unsigned_abs();
                    let (near, far) = if dx <= dy { (dx, dy) } else { (dy, dx) };
                    let d = (near >> 2) + far;
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, j));
                    }
                }
                let Some((d, j)) = best else { return self.talk_told(tick, 0xA0) };
                let r = &self.jobs.tavern[j * crate::jobs::TAVERN_JOB..(j + 1) * crate::jobs::TAVERN_JOB];
                let kind = (u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9;
                let key = if d <= 0x28 {
                    0xBF + kind
                } else if d <= 0x50 {
                    0xBB + kind
                } else {
                    0xBA
                };
                self.talk_told(tick, key)
            }
        }
    }

    /// Where is... (`+1F8BF`): the nine places (DS:85D3, outdoors DS:8635), and the main quest's while it is open,
    /// in `+17074` kind 9. True while it runs.
    fn talk_where(&mut self, tick: &Tick) -> bool {
        // +1F8F9: while the main quest's vision is seen and its place not reached, a tenth row, its dungeon's name
        // (DS:1C7E's by the pieces found), DS:A862 9.
        let row = self.quest_open().then_some(9);
        if let Some(t) = &mut self.talk {
            t.quest_row = row;
        }
        self.talk_list(tick, if row.is_some() { 10 } else { 9 }, Wait::Places)
    }

    /// The main quest's place open: its vision seen (DS:0F76), DS:0F7D clear, fewer than 8 pieces (DS:0F77), DS:0F78
    /// clear.
    fn quest_open(&self) -> bool {
        let q = |at: usize| self.saved.engine_byte(at);
        q(0x0F76) != 0 && q(0x0F7D) == 0 && q(0x0F77) < 8 && q(0x0F78) == 0
    }

    /// `+1EED3`, the main quest's place asked for: in another province, 519h's template (none inside a building);
    /// in its province but another city, inside nothing, else by `+1F1F7` (a draw of 1 to 100 against ten times the
    /// level + 1, at most 90) 51Ah, past it 519h; in its city outdoors the same with 51Bh + the pieces; inside its
    /// building the quest's step (`+1EFBF`, not ported). The text (`+1F14B`, its key in `minute_timers`) in the
    /// talk's message box (`+1FCF8`), then ASK ABOUT again.
    fn quest_place(&mut self, tick: &Tick) -> bool {
        let pieces = self.saved.engine_byte(0x0F77);
        let p = rrc_runtime::original::program();
        let province = p.bytes(QUEST_PROVINCES + u32::from(pieces), 1)[0];
        let inside = self.level.location_kind == 4;
        let key = if self.location.province != province {
            (!inside).then_some(0x519)
        } else {
            let city = crate::texts::nth_text(QUEST_CITIES, usize::from(pieces)).into_bytes();
            let here: Vec<u8> = (0x0A22..0x0A22 + 20).map(|at| self.saved.engine_byte(at)).take_while(|&b| b != 0).collect();
            if inside {
                if city == here {
                    unported("the main quest's step in its city's building (ACD.EXE+1EF23: +1EFBF)");
                }
                None
            } else {
                let most = ((u16::from(self.player.record.level) + 1) * 10).min(0x5A);
                let told = self.random.range(1, 0x65) <= most;
                Some(match (told, city == here) {
                    (false, _) => 0x519,
                    (true, false) => 0x51A,
                    (true, true) => 0x51B + u16::from(pieces),
                })
            }
        };
        match key {
            Some(key) => self.talk_told(tick, key),
            None => {
                crate::clicks::message_box(&mut self.mouse, &mut self.movement, tick);
                self.talk_ask(tick)
            }
        }
    }

    /// `+17074` kind 9 with `rows` rows (their texts the presentation's), its own state swapped in. True while it
    /// runs.
    fn talk_list(&mut self, tick: &Tick, rows: u16, wait: Wait) -> bool {
        let Some(t) = &mut self.talk else { return false };
        t.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut t.list);
        self.list.texts = Vec::new();
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        // +171C4, kind 9's: its picture (DS:4FA5's file, the presentation's), `player_flags` & DFFFh, the interface
        // drawn again (DS:0D39 | 80h).
        self.player.flags &= !0x2000;
        self.interface.stale = true;
        self.open_list(tick, PLACES, rows, list_row());
        if let Some(t) = &mut self.talk {
            std::mem::swap(&mut self.list, &mut t.list);
            t.wait = wait;
        }
        !self.talk_poll(tick, true)
    }

    /// One round of the talk's list (its own state swapped in).
    fn talk_list_poll(&mut self, tick: &Tick) -> Option<u16> {
        if let Some(t) = &mut self.talk {
            std::mem::swap(&mut self.list, &mut t.list);
        }
        let row = self.list_poll(tick, PLACES, list_row());
        if let Some(t) = &mut self.talk {
            std::mem::swap(&mut self.list, &mut t.list);
        }
        row
    }

    /// A list's row taken: `button_flags` back; none, the talk's end (`+1F951`'s `LAB_e3c3`).
    fn talk_row(&mut self, row: u16) -> Option<u16> {
        if let Some(t) = &self.talk {
            self.buttons.flags = t.button_flags;
        }
        if row == crate::listbox::NONE {
            self.talk_ended();
            return None;
        }
        Some(row)
    }

    /// Outdoors in the wilderness (`world_flags2` & 200h) a town's place can't be told (`+20126`, `+2013D`: a
    /// message box). True when it is.
    fn place_unknown(&mut self, tick: &Tick) -> bool {
        if self.flags.world2 & 0x200 == 0 {
            return false;
        }
        crate::clicks::message_box(&mut self.mouse, &mut self.movement, tick);
        true
    }

    /// The place chosen (`+1F983`): an inn, a temple (their names' list), a store (not ported: its names' codes), the
    /// mages' guild (DS:138D), the palace (`level_header`'s words at +41 and +43), the city's gates (the nearest of
    /// `level_header`'s, +1 of them, their x at +2 and y at +10), the nearest inn, temple or store; then its
    /// directions. True while it runs.
    fn place_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        let Some(row) = self.talk_row(row) else { return false };
        if self.talk.as_ref().and_then(|t| t.quest_row) == Some(row) {
            return self.quest_place(tick);
        }
        match row {
            0..=2 | 6..=8 if self.place_unknown(tick) => self.talk_ask(tick),
            0 | 1 => {
                let lists = &self.town.lists;
                let (list, count) = if row == 0 {
                    (&lists.taverns, lists.tavern_count)
                } else {
                    (&lists.temples, lists.temple_count)
                };
                let list: Vec<[u8; 4]> = list.iter().take(usize::from(count)).copied().collect();
                if list.iter().any(|e| e[2] == 0xFF && e[3] == 0xFF) {
                    unported("a place without a name in Where is...'s list (ACD.EXE+1FE66)");
                }
                let mut names: Vec<Vec<u8>> = list.iter().map(|e| self.place_name(row as u8, e)).collect();
                let mut index: Vec<u8> = (0..list.len() as u8).collect();
                names_sorted(&mut names, &mut index);
                if let Some(t) = &mut self.talk {
                    t.named = index;
                }
                self.talk_list(tick, list.len() as u16, Wait::Named(row as u8))
            }
            2 => {
                unported("a store asked for in Where is... (ACD.EXE+1FA3D: its names' codes, +1FF66, decide their order)");
                self.talk_ask(tick)
            }
            3..=5 if self.place_unknown(tick) => self.talk_ask(tick),
            3 => {
                let door = self.town.lists.guild_door;
                self.directions(tick, (door & 0xFF, door >> 8))
            }
            4 => {
                let target = (crate::header_word(&self.level, 41), crate::header_word(&self.level, 43));
                self.directions(tick, target)
            }
            5 => {
                let count = usize::from(self.level.header.get(1).copied().unwrap_or(0));
                let (mut best, mut at) = (0x4E20u16, None);
                for i in 0..count {
                    let gx = crate::header_word(&self.level, 2 + 2 * i);
                    let gy = crate::header_word(&self.level, 10 + 2 * i);
                    let dx = (self.moved.x.wrapping_sub(gx) as i16).unsigned_abs();
                    let dy = (self.moved.y.wrapping_sub(gy) as i16).unsigned_abs();
                    let (near, far) = if dx <= dy { (dx, dy) } else { (dy, dx) };
                    let d = (near >> 2) + far;
                    if d < best {
                        (best, at) = (d, Some((gx >> 7, gy >> 7)));
                    }
                }
                match at {
                    Some(target) => self.directions(tick, target),
                    None => {
                        unported("Where is... the gates with none nearer than 20000 (ACD.EXE+1FAC4)");
                        self.talk_ask(tick)
                    }
                }
            }
            6..=8 => {
                let lists = &self.town.lists;
                let (list, count) = match row {
                    6 => (&lists.taverns, lists.tavern_count),
                    7 => (&lists.temples, lists.temple_count),
                    _ => (&lists.stores, lists.store_count),
                };
                let (px, py) = (self.moved.x >> 7, self.moved.y >> 7);
                let mut best: Option<(u16, (u16, u16))> = None;
                for e in list.iter().take(usize::from(count)) {
                    let dx = (u16::from(e[0]).wrapping_sub(px) as i16).unsigned_abs();
                    let dy = (u16::from(e[1]).wrapping_sub(py) as i16).unsigned_abs();
                    let (near, far) = if dy <= dx { (dy, dx) } else { (dx, dy) };
                    let d = far + (near >> 2);
                    if best.is_none_or(|(b, _)| b >= d) {
                        best = Some((d, (u16::from(e[0]), u16::from(e[1]))));
                    }
                }
                match best {
                    Some((_, target)) => self.directions(tick, target),
                    None => self.talk_ask(tick),
                }
            }
            _ => {
                self.talk_ended();
                false
            }
        }
    }

    /// An inn's name (`+1FE79`: DS2:3CB6's word by its +2, a space, then by its +3 DS2:3D5D's for a place DS:47E2
    /// lists outside the province 8, else DS2:3DF7's) or a temple's (`+1FEFE`: DS2:3E81's by its +2, then by it
    /// DS2:3EAC's, 3EE9's or 3F28's by its +3).
    fn place_name(&self, kind: u8, e: &[u8; 4]) -> Vec<u8> {
        let word = |at: u32, n: u8| crate::texts::nth_text(DS2 + at, usize::from(n)).into_bytes();
        let mut name = Vec::new();
        if kind == 0 {
            name.extend(word(0x3CB6, e[2]));
            name.push(b' ');
            let listed = rrc_runtime::original::program().bytes(0x3BA00 + 0x47E2, 0x3A).contains(&self.location.id);
            let second = if self.location.province != 8 && listed { 0x3D5D } else { 0x3DF7 };
            name.extend(word(second, e[3]));
        } else {
            name.extend(word(0x3E81, e[2]));
            let second = match e[2] {
                0 => 0x3EAC,
                1 => 0x3EE9,
                _ => 0x3F28,
            };
            name.extend(word(second, e[3]));
        }
        name
    }

    /// An inn or a temple chosen by its name: its place in the town's list (DS:1044's byte), its cell, the
    /// directions. True while it runs.
    fn named_chosen(&mut self, tick: &Tick, kind: u8, row: u16) -> bool {
        let Some(row) = self.talk_row(row) else { return false };
        let index = self.talk.as_ref().and_then(|t| t.named.get(usize::from(row)).copied()).unwrap_or(0);
        let lists = &self.town.lists;
        let list = if kind == 0 { &lists.taverns } else { &lists.temples };
        let Some(e) = list.get(usize::from(index)).copied() else { return self.talk_ask(tick) };
        self.directions(tick, (u16::from(e[0]), u16::from(e[1])))
    }

    /// `+1FFC0`, a place's directions: inside a building, "I have no idea" (DS:85A9's message box); else by its
    /// distance in cells (`+20042`): 16 or more, 104h's template (`+1FE23`: `%di of here`), else 105h's and the place
    /// marked on the automap (`+23FB3`: its notes' file, not ported), in a message box. Then ASK ABOUT again.
    fn directions(&mut self, tick: &Tick, (tx, ty): (u16, u16)) -> bool {
        if self.level.location_kind == 4 {
            crate::clicks::message_box(&mut self.mouse, &mut self.movement, tick);
            return self.talk_ask(tick);
        }
        let dx = (tx.wrapping_sub(self.moved.x >> 7) as i16).unsigned_abs();
        let dy = (ty.wrapping_sub(self.moved.y >> 7) as i16).unsigned_abs();
        let (near, far) = if dx <= dy { (dx, dy) } else { (dy, dx) };
        let key = if (near >> 2) + far >= 0x10 { 0x104 } else { 0x105 };
        if key == 0x105 {
            unported("a place marked on the automap's notes as its directions are told (ACD.EXE+23FB3)");
        }
        self.talk_told(tick, key)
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

