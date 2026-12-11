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

/// DS:41B0: "Hit 'J' to exit boat."
const BOAT_TEXT: u16 = 0x41B0;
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
/// The program's data segment (3BA0h).
const DS: u32 = 0x3BA00;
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

/// The lists' font: the current one, DS:102C's, which the talk makes current after its ASK box (`+1F7EE`).
const LIST_FONT: u32 = crate::interface::MENU_FONT;

/// The list's rows' height: its font's (DS:B7F4).
fn list_row() -> u8 {
    crate::interface::Font::named(LIST_FONT).byte(0)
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

pub(crate) fn rumor_box() -> ChoiceBox {
    ChoiceBox::in_program(RUMOR_TITLE, RUMOR_LETTERS, RUMOR_OPTIONS, CLIP, crate::interface::MARBLE)
}

impl Arena {
    /// `npc_click` (+1F70E), the view's pick an actor's record or a flat outdoors: beyond two cells (`+20042`: the
    /// larger of the distances in cells plus a quarter of the smaller, from `moved_position`), nothing; a flat
    /// (state below C0h) as [`Arena::flat_clicked`]; a citizen, its talk. `random_seed` and DS:1030 are put back as it
    /// ends (`+1FD03`), and DS:102C's font made current (the presentation's). True when its screen waits.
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
        if record.state < 0xC0 {
            self.flat_clicked(&record);
            return false;
        }
        let Some(actor) = actor else {
            unported("a talk with a flat of state C0h or more (ACD.EXE+1F7C3 with a flat's record)");
            return false;
        };
        self.talk = Some(Talk { actor, seed: self.random.seed, ..Talk::default() });
        self.talk_ask(tick)
    }

    /// `+1F73C`: a flat clicked, its kind its state less `flat_base` (the low byte). The level's keeper's flat
    /// (`keeper_flat`): in the wilderness its building entered (`+04EFD`, `+008EC`), else nothing. In the wilderness,
    /// but with the record's `flags2` & 80h, the water's two kinds (`water_flat` and the next): `+23710`. Else nothing
    /// in the wilderness; in a town nothing but for a kind among the INF's items 16 to 31 (`+1FD15`:
    /// `town_flat_kinds`, its place put in DS:126C, the `automap_view` scratch), whose click (`+1F790`: a message in
    /// a wilderness's dungeon, stealing, `+0541E` and a talk) isn't ported.
    fn flat_clicked(&mut self, record: &crate::Actor) {
        let kind = u16::from(record.state).wrapping_sub(self.level.flat_base) as u8;
        let wild = self.flags.world2 & 0x200 != 0;
        if kind == self.level.keeper_flat {
            if wild {
                unported("a keeper's flat clicked in the wilderness (ACD.EXE+1F74C: +04EFD, +008EC)");
            }
            return;
        }
        let water = self.water_flat;
        if wild && self.player.record.flags2 & 0x80 == 0 && (kind == water || kind == water.wrapping_add(1)) {
            self.boat_enter(record);
            return;
        }
        if wild || !self.level.town_flat_kinds.contains(&kind) {
            return;
        }
        unported(
            "a town's flat of the INF's items 16 to 31 clicked (ACD.EXE+1F790: its message, stealing, +0541E, a talk)",
        );
    }

    /// `boat_enter` (+23710): a boat taken: its place kept (`boat_place`, which input_frame's end moves the view to),
    /// its map cell cleared (MAP1, by the record's x and y), `world_flags2` 4000h and `player_flags` 10h, the weapon
    /// none (FFh) at frame 0 with its page the boat's prow (`boatprol.img`, DS:420F, read by +07428: the
    /// presentation's), and "Hit 'J' to exit boat." (DS:41B0) in the status line for 0Fh passes.
    fn boat_enter(&mut self, record: &crate::Actor) {
        self.boat_place = [record.x, record.y];
        let at = usize::from(record.y >> 7) * 0x80 + usize::from((record.x >> 7) as u8 & 0x7F);
        if let Some(c) = self.map.as_deref_mut().and_then(|m| m.get_mut(at)) {
            *c = 0;
        }
        self.flags.world2 |= 0x4000;
        self.player.flags |= 0x10;
        self.weapon.kind = 0xFF;
        self.weapon.prow = true;
        self.status = crate::Status { text: BOAT_TEXT, timer: 0x0F };
        self.weapon.frame = 0;
    }

    /// `+1F7C3` (`LAB_de83`): stealing (`player_flags` & 1, `+200B7`) not ported; else the pointer off and ASK ABOUT
    /// (`+17789`, `+11B4E`, `+17794`: the screen kept and put back, the presentation's). True when it waits.
    /// ASK ABOUT ? again, after the main quest's favour answered. True while the talk runs.
    pub(crate) fn talk_again(&mut self, tick: &Tick) -> bool {
        self.talk_ask(tick)
    }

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

    /// Rumor Type answered (`+1FBD7`): while the job done elsewhere kept at DS:0F3E (`Jobs::done`) has a state (its
    /// flags & C0h), its rumor by its kind (0 A8h, 1 A2h, else A1h + it), whatever was chosen; Esc, the talk's end; General: a citizen without its data's 8 9Fh; else a percent
    /// over twice the level + 1 (at most 20) B9h, under it an artifact's (`+1FDE3`, none 9Fh); Work: a citizen
    /// without its flags' 8 A0h; in the wilderness nothing; else the nearest tavern's job offered (`+20069`), by its
    /// distance in cells BFh, BBh (to 50h) or BAh + its kind, none A0h. Then the answer. True while it runs.
    fn rumor_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let kept = u16::from_le_bytes([self.jobs.done[4], self.jobs.done[5]]);
        if kept & 0xC0 != 0 {
            let part = (kept & 0xE00) >> 9;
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
                // +1FC23: the main quest's artifact's rumor (`+1FDE3`), else 9Fh; told, ASK ABOUT again (`+1FCF8`:
                // the kept job not cleared).
                let record = ACTORS + RECORD * i as u16;
                if !self.artifact_rumor(tick, record) {
                    return self.talk_told(tick, 0x9F);
                }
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
                // +2009E: DS:8A52 and 8A54 its cell (`%di` measures from them); +200B2: DS:0F72 its record (`%ds`).
                self.codes_kept.seeds = (u16::from(r[0x10]), u16::from(r[0x11]));
                self.jobs.record = crate::jobs::record_of(false, j);
                let key = if d <= 0x28 {
                    0xBF + kind
                } else if d <= 0x50 {
                    0xBB + kind
                } else {
                    0xBA
                };
                let job = self.job_codes(false, j).job;
                self.talk_told_of(tick, key, job)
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
        // The rows' texts (DS:9A9E's): DS:85D3's nine names (outdoors, `world_flags2` & 200h, DS:8635's); with the
        // quest's row, copied to DS:1044 (`+16EDF`) and the dungeon's name after them (DS:1C7E's by the pieces found,
        // `+16EC5`).
        let names = DS + if self.flags.world2 & 0x200 != 0 { 0x8635 } else { 0x85D3 };
        let mut texts: Vec<Vec<u8>> = (0..9).map(|i| crate::texts::nth_text(names, i).into_bytes()).collect();
        if row.is_some() {
            let pieces = usize::from(self.quest_byte(0x0F77));
            texts.push(crate::texts::nth_text(DS + 0x1C7E, pieces).into_bytes());
        }
        self.talk_list(tick, texts, Wait::Places)
    }

    /// `+17074` kind 9 with its rows' texts, its own state swapped in. True while it runs.
    fn talk_list(&mut self, tick: &Tick, texts: Vec<Vec<u8>>, wait: Wait) -> bool {
        let Some(t) = &mut self.talk else { return false };
        t.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut t.list);
        let rows = texts.len() as u16;
        self.list.texts = texts;
        self.list.font = LIST_FONT;
        // +171CA: kind 9's 65h pushed for the texts' colour (the spec's +28h) and in DX for +2Bh's (`+172A5`).
        self.list.colours = [0x65, 0x65, 0xF9, 0xF2, 0xF5];
        // +170A2: the buffer kept whole (in DS:9030's segment); +171C4, kind 9's: its picture (DS:4FA5's file,
        // `popup11.img`, read and drawn at its place, `+05828`), `player_flags` & DFFFh, the interface drawn again
        // (DS:0D39 | 80h).
        self.list_popup(DS + 0x4FA5);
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
        if row.is_some() {
            // +17074's end: the buffer put back (+172E0).
            self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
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
        // +2012E: DS:84B0 in `message_box`, colour 60h, the font current then.
        unported(
            "a message box drawn in the font and colour current then (ACD.EXE+1730C), the presentation's",
        );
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
            // +1F95D: +1EED3, then ASK ABOUT again (+1FCF8), unless the favour's box waits.
            if self.quest_asked(tick, crate::quest::After::Talk) {
                return true;
            }
            return self.talk_ask(tick);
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
                self.talk_list(tick, names, Wait::Named(row as u8))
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
    pub(crate) fn place_name(&self, kind: u8, e: &[u8; 4]) -> Vec<u8> {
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
        // Its callers leave the place's cell in DS:8A52 and 8A54 (`%di` measures from them).
        self.codes_kept.seeds = (tx, ty);
        if self.level.location_kind == 4 {
            // +1FFC7: DS:85A9 in `message_box`, colour 60h, the font current then.
            unported(
                "a message box drawn in the font and colour current then (ACD.EXE+1730C), the presentation's",
            );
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
    /// variant, its codes filled, lines of 60), the message box (`+59CC`, its wait), then ASK ABOUT again.
    fn talk_told(&mut self, tick: &Tick, key: u16) -> bool {
        self.talk_told_of(tick, key, None)
    }

    /// `talk_told` with DS:0F72's record (`+2EAA3`'s: the job a rumor found, `+200B2`).
    fn talk_told_of(&mut self, tick: &Tick, key: u16, job: Option<Vec<u8>>) -> bool {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let record = self.talk.as_ref().map_or(0, |t| ACTORS + RECORD * t.actor as u16);
        let codes = crate::codes::Codes { job, record, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        // +1730C centres it in the clip: the view's, the talk being in the world's pass (`npc_click`).
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
        // +1FCEB: the job done elsewhere kept (DS:0F3E, 34h bytes) cleared, told or not.
        self.jobs.done.fill(0);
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

