//! The main quest (roadmap phase 10; notes/systems.md, "The main quest"). Its state is the player's block's bytes
//! DS:0F76 to 0F7F (`main_quest`): 0F76 the vision due, 0F77 the staff's pieces found, 0F78 the
//! piece's place no longer asked for, 0F79 the favour taken, 0F7A the vision shown, 0F7B the favour asked, 0F7C set
//! out (a building left with the favour taken, `+1EE9F`), 0F7D its item found, 0F7E a building left since the
//! vision, 0F7F set with the item. Each piece has a province (DS:80EC), a city (DS:80F4's
//! names) and a building there (DS:8223: 0 the palace, 7 the mages' guild, 5 a temple, DS:822B's name) whose
//! person asks a favour, an item from a dungeon of the province's (its second, `+27B7A`'s 3), before telling where
//! the piece is (its first, 2).
//!
//! `+1EED3`, the piece's place asked for (a citizen's Where is..., or the building's keeper clicked): another
//! province, 519h's template (nothing inside a building); its province but another city, inside nothing, else a
//! draw (`+1F1F7`) between 519h and 51Ah; its city, in the building of its step the step (`+1EFBF`), else outdoors
//! the draw between 519h and 51Bh + the pieces. A text told is `+1F14B`'s: DS:137E 0, its key in `minute_timers`'
//! word at +2, DS:101C 0, `+1BCB4` with AX 0 (a variant drawn, its codes, in a message box).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::{Arena, unported};

const DS: u32 = 0x3BA00;
/// The places by the pieces found: their province, their city's name, their step's building and its temple's name.
const PROVINCES: u32 = DS + 0x80EC;
const CITIES: u32 = DS + 0x80F4;
const STEP_BUILDINGS: u32 = DS + 0x8223;
/// The temples of the steps, by the pieces (DS:822B, NUL-ended one after another).
const STEP_TEMPLES: u32 = DS + 0x822B;
/// The quest's bytes in the player's block.
const VISION_DUE: usize = 0x0F76;
const PIECES: usize = 0x0F77;
const PLACE_KNOWN: usize = 0x0F78;
const FAVOUR_TAKEN: usize = 0x0F79;
const FAVOUR_ASKED: usize = 0x0F7B;
const SET_OUT: usize = 0x0F7C;
const LEFT: usize = 0x0F7E;
const ITEM_BROUGHT: usize = 0x0F7D;
const ITEM_CLEARED: usize = 0x0F7F;
const QUEST_BYTES: usize = 10;
/// The Imperial palace's entry with the eight pieces (`+0419B`): `evlintro.xmi` (DS:80B0), `morph.flc` (DS:884C),
/// `jagar.flc` (DS:8090) with template 5A7h, and the palace's MIF, `imppal.mif` (DS:88C5).
const EVIL_SONG: u16 = 0x80B0;
const MORPH_FLC: &str = "MORPH.FLC";
const JAGAR_FLC: &str = "JAGAR.FLC";
const PALACE_TEMPLATE: u16 = 0x5A7;
/// The Imperial palace's door with the staff whole (`+0424F`).
const WHOLE_TEMPLATE: u16 = 0x5DD;
/// "The Emperor has no time.\rYou are turned away at the gate...\r" (DS:8888, `+04267`).
const GATES_CLOSED: u32 = DS + 0x8888;
const PALACE_MIF: u32 = 0x88C5;
/// The ending's FLCs (DS:803D, 8046, 8050, 805D, 8067, 8070), its picture (DS:807B), its song (DS:80BD) and the text
/// over the picture (#1401).
const WALK_FLC: &str = "WALK.FLC";
const AFLC2_FLC: &str = "AFLC2.FLC";
const NUJAGDTH_FLC: &str = "NUJAGDTH.FLC";
const STAFF_FLC: &str = "STAFF.FLC";
const KING_FLC: &str = "KING.FLC";
const NUKING_FLC: &str = "NUKING.FLC";
const HOUSE_IMG: u32 = 0x807B;
const WIN_SONG: u16 = 0x80BD;
const ENDING_TEXT: u16 = 0x579;
/// A quest dungeon's level's record in STATES.NN (`+29CBE`).
const STATE: usize = 0x1C2;
/// The step's templates: 523h + 6 × the pieces, then its answers (+1 taken, +2 refused, +3 asked again, +4 the
/// item brought, +5 the favour failed); the logbook's: 20Dh + the pieces (the piece's place), 217h + the pieces (the
/// favour's dungeon).
const STEP: u16 = 0x523;
const LOG_PIECE: u16 = 0x20D;
const LOG_FAVOUR: u16 = 0x217;
/// "I have nothing further..." (DS:80C9).
const NOTHING_FURTHER: u32 = DS + 0x80C9;
/// The favour's Y or N (`+1F1E9`: DS:8256's letters, DS:8259's options' pointers).
const YES_NO_LETTERS: u16 = 0x8256;
const YES_NO_OPTIONS: u16 = 0x8259;
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The step's pages (`+1F21E`: DS:137E 0Ah lines each).
const PAGE_LINES: usize = 10;
/// The buildings' kinds (DS:0D48).
const PALACE: u8 = 1;
const TEMPLE: u8 = 5;
const STORE: u8 = 6;
const GUILD: u8 = 7;
const TAVERN: u8 = 4;
/// The texts' look in the step (`+1EFBF`: DS:1036's tiles, DS:102E's font, `teenyfnt.dat`, DS:9288 60h).
const LOOK: (u32, crate::interface::Tiles, u8) = (crate::interface::TEENY_FONT, crate::interface::MARBLE, 0x60);

/// What follows the quest's answer once its box is answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum After {
    /// The citizen's ASK ABOUT again.
    #[default]
    Talk,
    /// The building's menu (`+1F6F4`: the keeper's click's table).
    Keeper,
    /// The rest of the mages' guild's set-up (`+1C68C` on), then its menu.
    GuildSetUp,
    /// The rest of the temple's set-up (`+1DFCB` on), then its menu.
    TempleSetUp,
    /// Nothing (a palace's ruler clicked, `+1F61E`).
    Nothing,
}

/// The favour's Y or N box while it waits (`choice_wait`): the port's own, unmapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub after: After,
    /// The step's first template (523h + 6 × the pieces).
    pub base: u16,
    pub choice: ChoiceBox,
}

/// `+1F21E`: the text's pages, each `PAGE_LINES` lines (the last line's end its end).
fn pages(text: &[u8]) -> Vec<Vec<u8>> {
    let mut pages = Vec::new();
    let mut page = Vec::new();
    let mut lines = 0;
    for &c in text.iter().take_while(|&&c| c != 0) {
        if c == b'\r' || c == b'\n' {
            lines += 1;
            if lines == PAGE_LINES {
                pages.push(std::mem::take(&mut page));
                lines = 0;
                continue;
            }
        }
        page.push(c);
    }
    pages.push(page);
    pages
}

impl Arena {
    /// A byte of the quest's (DS:0F76 to 0F7F, `main_quest`).
    pub(crate) fn quest_byte(&self, at: usize) -> u8 {
        at.checked_sub(VISION_DUE).and_then(|i| self.main_quest.get(i)).copied().unwrap_or(0)
    }

    pub(crate) fn set_quest_byte(&mut self, at: usize, value: u8) {
        let Some(i) = at.checked_sub(VISION_DUE).filter(|&i| i < QUEST_BYTES) else { return };
        if self.main_quest.len() < QUEST_BYTES {
            self.main_quest.resize(QUEST_BYTES, 0);
        }
        self.main_quest[i] = value;
    }

    /// The piece's place is open to be asked for (Where is...'s tenth row, `+1F8F9`): the vision seen (DS:0F76),
    /// DS:0F7D clear, fewer than 8 pieces, DS:0F78 clear.
    pub(crate) fn quest_open(&self) -> bool {
        self.quest_byte(VISION_DUE) != 0
            && self.quest_byte(ITEM_BROUGHT) == 0
            && self.quest_byte(PIECES) < 8
            && self.quest_byte(PLACE_KNOWN) == 0
    }

    /// `+1EE9F` as a building (or the start dungeon) is left: while the vision is due, DS:0F7E 1, and with the favour
    /// taken DS:0F7C 1.
    pub(crate) fn quest_left(&mut self) {
        if self.quest_byte(VISION_DUE) == 0 {
            return;
        }
        self.set_quest_byte(LEFT, 1);
        if self.quest_byte(FAVOUR_TAKEN) != 0 {
            self.set_quest_byte(SET_OUT, 1);
        }
    }

    /// `+1F5E7`: a palace's ruler clicked runs the step while the vision is due, the step is a palace's (DS:8223 0)
    /// and this is the piece's province and city (DS:80EC, DS:80F4 by the pieces).
    pub(crate) fn quest_at_palace(&self) -> bool {
        let pieces = self.quest_byte(PIECES);
        let p = rrc_runtime::original::program();
        let here: Vec<u8> = self.location.name.iter().copied().take_while(|&b| b != 0).collect();
        self.quest_byte(VISION_DUE) != 0
            && self.step_building() == 0
            && p.bytes(PROVINCES + u32::from(pieces), 1)[0] == self.location.province
            && crate::texts::nth_text(CITIES, usize::from(pieces)).into_bytes() == here
    }

    /// The piece's step's building (DS:8223 by the pieces).
    fn step_building(&self) -> u8 {
        let pieces = self.quest_byte(PIECES);
        rrc_runtime::original::program().bytes(STEP_BUILDINGS + u32::from(pieces), 1)[0]
    }

    /// The keeper of a building clicked (`+1F692`): but in a tavern or a store, while the vision is due and the step
    /// is this building's (a guild's for a guild, a temple's for a temple), unless the favour is taken and the place
    /// known, `+1EED3`. True while its box waits.
    pub(crate) fn quest_at_keeper(&mut self, tick: &Tick) -> bool {
        self.quest_at_click = false;
        let building = self.town.building;
        let step = self.step_building();
        if building == TAVERN || self.quest_byte(VISION_DUE) == 0 || step == 0 || building == STORE {
            return false;
        }
        let ours = (building == GUILD && step == GUILD) || (building == TEMPLE && step == TEMPLE);
        if !ours {
            return false;
        }
        if self.quest_byte(PLACE_KNOWN) != 0
            && self.quest_byte(FAVOUR_ASKED) != 0
            && self.quest_byte(FAVOUR_TAKEN) != 0
        {
            return false;
        }
        self.quest_at_click = true;
        self.quest_asked(tick, After::Keeper)
    }

    /// `+1F2A1`, a guild's or a temple's set-up: while the vision is due, with a step that isn't a palace's, in the
    /// piece's province, `+1EED3`. True while its box waits.
    /// The click's step and the set-up's are both run (quirk quest_step_run_twice_at_keeper: a favour refused asked
    /// again at once, a failed one's answer told twice); fixed, the set-up's skipped after the click's.
    pub(crate) fn quest_at_set_up(&mut self, tick: &Tick, after: After) -> bool {
        let at_click = std::mem::take(&mut self.quest_at_click);
        if at_click && !rrc_runtime::keeps("quest_step_run_twice_at_keeper") {
            return false;
        }
        if self.quest_byte(VISION_DUE) == 0 || self.step_building() == 0 {
            return false;
        }
        let pieces = self.quest_byte(PIECES);
        let province = rrc_runtime::original::program().bytes(PROVINCES + u32::from(pieces), 1)[0];
        if province != self.location.province {
            return false;
        }
        self.quest_asked(tick, after)
    }

    /// `+1EED3`, the piece's place asked for. True while the favour's box waits.
    pub(crate) fn quest_asked(&mut self, tick: &Tick, after: After) -> bool {
        let pieces = self.quest_byte(PIECES);
        let p = rrc_runtime::original::program();
        let province = p.bytes(PROVINCES + u32::from(pieces), 1)[0];
        let inside = self.level.location_kind == 4;
        if self.location.province != province {
            if !inside {
                self.quest_told(tick, 0x519, after);
            }
            return false;
        }
        let city = crate::texts::nth_text(CITIES, usize::from(pieces)).into_bytes();
        let here: Vec<u8> = self.location.name.iter().copied().take_while(|&b| b != 0).collect();
        if city != here {
            if !inside {
                let key = if self.place_told() { 0x51A } else { 0x519 };
                self.quest_told(tick, key, after);
            }
            return false;
        }
        // +1EF23: in the piece's city; the building of its step (DS:0D48 by DS:8223: 0 a palace, 7 a guild, else a
        // temple by its name), unless `world_flags` & 4 (outdoors).
        if self.flags.world & 4 == 0 {
            let building = self.town.building;
            let step = self.step_building();
            let ours = match step {
                0 => building == PALACE,
                GUILD => building == GUILD,
                // +1EF5C: "%tem" filled (`+2DA2A`), the temple's name, compared with the step's (DS:822B's).
                _ if building == TEMPLE => {
                    let name = self.codes_filled(tick, b"%tem", &crate::codes::Codes::default());
                    name == crate::texts::nth_text(STEP_TEMPLES, usize::from(pieces)).into_bytes()
                }
                _ => false,
            };
            if ours {
                return self.quest_step(tick, after);
            }
        }
        if !inside {
            let key = if self.place_told() { 0x51B + u16::from(pieces) } else { 0x519 };
            self.quest_told(tick, key, after);
        }
        false
    }

    /// `+1F1F7`: whether the place is told, a draw of 1 to 100 at most ten times the level + 1 (90 at most).
    fn place_told(&mut self) -> bool {
        let most = ((u16::from(self.player.record.level) + 1) * 10).min(0x5A);
        self.random.range(1, 0x65) <= most
    }

    /// `+1F14B`: DS:137E 0, the key in `minute_timers`' word at +2, DS:101C 0, its text (`+1BCB4` with AX 0: a
    /// variant drawn, its codes) in a message box.
    /// `+1BCB4`'s box takes DS:1036's tiles and, while a service's screen runs (DS:137F not FFh), DS:102C's font
    /// (`+1BDDE`); else it keeps the current one: in a citizen's talk DS:102C's too (made current after its ASK box,
    /// `+1F7EE`), else the step's pages' (teeny).
    fn quest_told(&mut self, tick: &Tick, key: u16, after: After) {
        let text = self.quest_text(tick, key);
        let look = if self.town.service != crate::places::NO_SERVICE || after == After::Talk {
            (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60)
        } else {
            LOOK
        };
        self.quest_box(tick, text, after, look);
    }

    /// A message box of the step (`+1730C`), centred in the clip then: from the world's pass (a keeper or a ruler
    /// clicked, a citizen's talk) the one the command keys have (`clip_now`); in a service's set-up, the screen's.
    fn quest_box(&mut self, tick: &Tick, text: Vec<u8>, after: After, look: (u32, crate::interface::Tiles, u8)) {
        if matches!(after, After::GuildSetUp | After::TempleSetUp) {
            self.boxed_message(tick, text, look);
        } else {
            self.boxed_message_over_view(tick, text, look);
        }
    }

    /// `+1BCB4`'s text of a template: its key in `minute_timers`' word at +2, a variant drawn, its codes filled, its
    /// lines of 60 (DS:137E 0).
    pub(crate) fn quest_text(&mut self, tick: &Tick, key: u16) -> Vec<u8> {
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(4, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
        let variant = self.template_variant(key);
        self.template_filled(tick, &variant, &crate::codes::Codes::default(), 0x3C)
    }

    /// The player's name (DS:01AD, to its NUL).
    pub(crate) fn player_name(&self) -> Vec<u8> {
        (0x01AD..0x01AD + 0x20).map(|at| self.saved.engine_byte(at)).take_while(|&b| b != 0).collect()
    }

    /// `+1EFBF`, the piece's step in its building (DS:1036's tiles, DS:102E's font, DS:9288 60h). True while the
    /// favour's box waits.
    fn quest_step(&mut self, tick: &Tick, after: After) -> bool {
        let pieces = self.quest_byte(PIECES);
        let base = STEP + 6 * u16::from(pieces);
        let keeper = matches!(self.town.building, GUILD | TEMPLE);
        if self.quest_byte(ITEM_BROUGHT) != 0 {
            if self.quest_byte(FAVOUR_ASKED) != 0 {
                if !keeper {
                    self.nothing_further(tick, after);
                }
                return false;
            }
            // +1EFF9: the piece's dungeon marked, the favour done, its text, the logbook's.
            let province = rrc_runtime::original::program().bytes(PROVINCES + u32::from(pieces), 1)[0];
            self.mark_quest_dungeon(province, 2);
            self.set_quest_byte(FAVOUR_ASKED, 1);
            self.set_quest_byte(ITEM_CLEARED, 0);
            self.quest_told(tick, base + 4, after);
            self.quest_logbook(tick, LOG_PIECE + u16::from(pieces));
            return false;
        }
        if self.quest_byte(FAVOUR_ASKED) != 0 {
            if self.quest_byte(FAVOUR_TAKEN) != 0 {
                // Set out and back without the item: +5 (the favour not done).
                if self.quest_byte(SET_OUT) != 0 {
                    self.quest_told(tick, base + 5, after);
                } else if !keeper {
                    self.nothing_further(tick, after);
                }
                return false;
            }
            return self.favour_asked(tick, base, base + 3, after);
        }
        self.favour_asked(tick, base, base, after)
    }

    /// "I have nothing further..." (DS:80C9) in a message box (`+1730C`).
    fn nothing_further(&mut self, tick: &Tick, after: After) {
        self.quest_box(tick, crate::choice::text(NOTHING_FURTHER), after, LOOK);
    }

    /// `+1F0C5` (or `+1F08D`'s asked again): the template `key`'s text (`+1BCB4` with AX 2), `+1F1A3`: its pages
    /// (DS:137E 0Ah), each but the last in a message box (`+1730C`), the last the title of Y or N (`+11B4E`). True
    /// while it waits.
    fn favour_asked(&mut self, tick: &Tick, base: u16, key: u16, after: After) -> bool {
        let text = self.quest_text(tick, key);
        let mut pages = pages(&text);
        let last = pages.pop().unwrap_or_default();
        for page in pages {
            self.quest_box(tick, page, after, LOOK);
        }
        let mut choice =
            ChoiceBox::in_program(0, YES_NO_LETTERS, YES_NO_OPTIONS, CLIP, crate::interface::MARBLE);
        // +1F1AE: DS:102E's font (`teenyfnt.dat`), DS:1036's tiles, DS:9288 60h.
        choice.title = last;
        choice.colour = 0x60;
        choice.font = crate::interface::TEENY_FONT;
        if !self.open_choice(tick, &choice) {
            self.set_quest_byte(FAVOUR_ASKED, 1);
            return false;
        }
        self.quest = Some(Asked { after, base, choice });
        !self.quest_poll(tick, true)
    }

    /// A tick at the favour's box. True when it ended (and what follows it doesn't wait).
    pub(crate) fn quest_tick(&mut self, tick: &Tick) -> bool {
        if self.quest.is_none() {
            unported("a wait in the main quest's favour the port didn't open (a transplant into it)");
            return false;
        }
        self.quest_poll(tick, false)
    }

    /// The favour's box from its wait on. True when it and what follows it ended.
    fn quest_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            let Some(choice) = self.quest.as_ref().map(|q| q.choice.clone()) else { return true };
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            if let Some(answer) = self.choice_poll(tick, &choice) {
                return !self.favour_answered(tick, answer == Some(0));
            }
        }
    }

    /// The favour answered (`+1F0E6`): DS:0F7B 1; taken (Y), the logbook's entry of its dungeon (217h + the pieces),
    /// DS:0F79 and 0F78 1, its answer (+1), and the dungeon marked on the province's map (`+27B7A` with 3);
    /// refused, DS:0F79 0 and its answer (+2). Then what follows. True while that waits.
    fn favour_answered(&mut self, tick: &Tick, taken: bool) -> bool {
        let Some(asked) = self.quest.take() else { return false };
        self.set_quest_byte(FAVOUR_ASKED, 1);
        let pieces = self.quest_byte(PIECES);
        if taken {
            self.quest_logbook(tick, LOG_FAVOUR + u16::from(pieces));
            self.set_quest_byte(FAVOUR_TAKEN, 1);
            self.set_quest_byte(PLACE_KNOWN, 1);
            self.quest_told(tick, asked.base + 1, asked.after);
            let province = rrc_runtime::original::program().bytes(PROVINCES + u32::from(pieces), 1)[0];
            self.mark_quest_dungeon(province, 3);
        } else {
            self.set_quest_byte(FAVOUR_TAKEN, 0);
            self.quest_told(tick, asked.base + 2, asked.after);
        }
        self.quest_after(tick, asked.after)
    }

    /// What follows the quest's answer. True while it waits.
    fn quest_after(&mut self, tick: &Tick, after: After) -> bool {
        match after {
            After::Talk => self.talk_again(tick),
            After::Keeper => self.keeper_menu(tick),
            After::GuildSetUp => self.guild_set_up_rest(tick),
            After::TempleSetUp => self.temple_set_up_rest(tick),
            After::Nothing => false,
        }
    }

    /// The logbook's entry of the template `key` (`+1BCB4` with AX 2, DS:137E 0, into DS:1044; `+27E3A`).
    fn quest_logbook(&mut self, tick: &Tick, key: u16) {
        let text = self.quest_text(tick, key);
        self.texts_made(&text);
        self.logbook_add(&text);
    }

    /// `+27B7A` with 2 (the province's first dungeon, the piece's) or 3 (its second, the favour's): `dungeon_marked`
    /// of its number (0 or 1).
    pub(crate) fn mark_quest_dungeon(&mut self, province: u8, which: u8) {
        self.dungeon_marked(province, u16::from(which.wrapping_sub(2)));
    }

    /// `+27B7A` with 2, 3 or 4 and `number` (its place 32 + `number`): the province's record read (`+14754`), the
    /// dungeon's flags | 2 (shown on its map), its 19h bytes written back into the saved game's CITYDATA (at the
    /// province × 4CCh), the current province's record read again. Its place.
    pub(crate) fn dungeon_marked(&mut self, province: u8, number: u16) -> (u16, u16) {
        // +27B7E: what is asked (1 to 4) at DS:1298, a word: DS:1299 0.
        self.creating.page_there = 0;
        let Some((name, mut file, at)) = self.dungeon_record(province, 32 + usize::from(number)) else { return (0, 0) };
        file[at + 0x18] |= 2;
        let place = (u16::from_le_bytes([file[at + 0x14], file[at + 0x15]]), u16::from_le_bytes([file[at + 0x16], file[at + 0x17]]));
        if let Err(e) = rrc_runtime::original::save(&name, &file) {
            unported(&format!("a dungeon marked on the province's map: {e}"));
        }
        // +27C4C: the location's province's record read again.
        self.province_loaded = self.location.province;
        place
    }

    /// `+27B7A` with 1 (a job's dungeon named): among the province's fourteen dungeons (its places 34 to 47) one not
    /// on its map (flags & 2) drawn (`+27CA2`: below 14) until one is, or with all on it the first drawn; with no
    /// name it takes `name` (19 letters at most, `+09CA0`), else its own is copied over `name` (DS:6D49, the rest of
    /// which stays); its 19h bytes written back into the saved game's CITYDATA. Its number (its place less 32), place,
    /// and DS:6D49 after (`name` with its NUL, the dungeon's own copied over it).
    pub(crate) fn dungeon_named(&mut self, province: u8, name: &[u8]) -> (u16, u16, u16, Vec<u8>) {
        self.creating.page_there = 0;
        let mut buffer: Vec<u8> = name.iter().copied().take_while(|&b| b != 0).collect();
        buffer.push(0);
        let Some((file_name, file, _)) = self.dungeon_record(province, 34) else { return (0, 0, 0, buffer) };
        let base = crate::location::PROVINCE * usize::from(province) + crate::location::LOCATIONS;
        let at = |n: usize| base + crate::location::LOCATION * (34 + n);
        let free = |n: usize| file.get(at(n) + 0x18).is_some_and(|f| f & 2 == 0);
        let any = (0..14).any(free);
        let n = loop {
            let n = usize::from(self.random.below(0x0E));
            if !any || free(n) {
                break n;
            }
        };
        let mut file = file;
        let a = at(n);
        if file[a] == 0 {
            // +27BFF: the buffer's 20th byte made its NUL (SI DS:6D49 after the `xchg`), then copied over the record's.
            if let Some(b) = buffer.get_mut(0x13) {
                *b = 0;
            }
            let len = buffer.iter().take(0x13).take_while(|&&b| b != 0).count();
            file[a..a + len].copy_from_slice(&buffer[..len]);
            file[a + len] = 0;
        } else {
            let own: Vec<u8> = file[a..a + 0x14].iter().copied().take_while(|&b| b != 0).collect();
            if buffer.len() < own.len() + 1 {
                buffer.resize(own.len() + 1, 0);
            }
            buffer[..own.len()].copy_from_slice(&own);
            buffer[own.len()] = 0;
        }
        let place = (u16::from_le_bytes([file[a + 0x14], file[a + 0x15]]), u16::from_le_bytes([file[a + 0x16], file[a + 0x17]]));
        if let Err(e) = rrc_runtime::original::save(&file_name, &file) {
            unported(&format!("a job's dungeon named: {e}"));
        }
        self.province_loaded = self.location.province;
        (n as u16 + 2, place.0, place.1, buffer)
    }

    /// The saved game's CITYDATA, its name, and where `province`'s location `index` is in it.
    fn dungeon_record(&self, province: u8, index: usize) -> Option<(String, Vec<u8>, usize)> {
        use crate::location::{LOCATION, LOCATIONS, PROVINCE};
        let name = format!("CITYDATA.{:02}", self.games.slot);
        let file = match rrc_runtime::original::saved(&name) {
            Ok(file) => file,
            Err(e) => {
                unported(&format!("a province's dungeon: {e}"));
                return None;
            }
        };
        let at = PROVINCE * usize::from(province) + LOCATIONS + LOCATION * index;
        if file.len() < at + LOCATION {
            unported("CITYDATA shorter than a province's dungeon");
            return None;
        }
        Some((name, file, at))
    }

    /// `+248E6`, the main quest's item or piece (`flat_kinds[13]`) picked at `cell` (DS:12C0, the cell's byte place
    /// in a 128-word row): the keys none (DS:0652, 12 bytes C5h), fanfare2.voc (`+23CCB`); the eighth piece the
    /// quest's end (not ported); else `+24F24`, and the flat taken off the level (`+24903`: the floor's low byte at the
    /// cell if set, else the map's word).
    pub(crate) fn quest_item_picked(&mut self, tick: &Tick, cell: u16) {
        self.player.keys = vec![0xC5; 12];
        // +23CCB: a sample playing stopped, the VOC (DS:4C63, fanfare2.voc) started.
        let name = String::from_utf8_lossy(&crate::choice::text(DS + 0x4C63)).into_owned();
        self.sounds.push(crate::sound::Started {
            sound: 0xFF,
            name,
            cell: self.player.cell,
            volume: None,
            joined: false,
            cut: false,
        });
        if self.quest_byte(PIECES) == 8 {
            // +24927: the pieces nine, the ending; world_loop left (`world_flags` | 80h), the vision's byte 0,
            // `location_kind` 0, `town_back`'s x 0; the flat stays.
            self.set_quest_byte(PIECES, 9);
            self.quest_ending(tick);
            self.flags.world |= 0x80;
            self.set_quest_byte(VISION_DUE, 0);
            self.level.location_kind = 0;
            if let Some(x) = self.town.back.first_mut() {
                *x = 0;
            }
            return;
        }
        self.quest_found(tick);
        let i = usize::from(cell >> 1);
        if let Some(floor) = self.floor.as_mut()
            && floor.get(i).is_some_and(|w| w & 0xFF != 0)
        {
            floor[i] &= 0xFF00;
        } else if let Some(cell) = self.map.as_mut().and_then(|m| m.get_mut(i)) {
            *cell = 0;
        }
    }

    /// `+1F2C6`, the main quest's ending: `clip_rect`'s bottom and `song_playing` kept; `+1F430` (the screen and the
    /// palette kept, `+06E38` and `+0A69E`; the music let go, `+2FE28`; the palette faded to black, `+16EF2`;
    /// `evlintro.xmi` (DS:80B0) started, `+2FA0F`; the level written away, `+0A611`); `walk.flc` and `aflc2.flc`
    /// (DS:803D, DS:8046) played once (`+231D5`, DS:A902 & FBFFh: over a cleared buffer); three cinematics (`+1ED99`,
    /// `cinematic_song_kept` 1 before each, so `evlintro.xmi` plays on and their song, `wingame.xmi` (DS:80BD), never:
    /// quirk `ending_win_song_kept_out`): `nujagdth.flc` (DS:8050) with template 57Ch in DS:9288 64h, once through
    /// (DS:A902 & FCFFh), then the palette faded (`+16EF2`), `staff.flc` and `king.flc` (DS:805D, DS:8067) played once
    /// (400h as the cinematic left it: over the buffer in the clip), `nuking.flc` (DS:8070) with 57Dh and with 57Fh in
    /// 99h, going round (200h); the palette faded, the buffer cleared and copied (`+09426`, `+09466`); `house.img`
    /// (DS:807B) read (`+07428`), drawn into the buffer at its place (`+05828`) and its palette set (`+09B4E`); 579h's
    /// text (`+1BCAC` with AX 2, DS:101C FFh: its codes left, lines of 60) in DS:102C's font, colour 5Ch, each line
    /// centred on 160 from y 32h, 10 apart; the buffer copied; a key or a click waited for (`+16E72`); `song_playing`
    /// back and `+1F466`: the music let go, the view's rectangle cleared (`+04EFD`), with `input_flags` & 1000h the
    /// buffer cleared and copied, else inside a building its song (`+264EF`) or the one that played; the level back (`+0A6B5`);
    /// the clip the screen's (`+09A98`); `pointer_drawn` & FBFFh (`+1F429`).
    fn quest_ending(&mut self, tick: &Tick) {
        use crate::drawn::Drawn;
        use crate::story::{PassShow, Story};
        // The sounds the pass started before it (the piece's fanfare) come before its narration's chunks.
        let started = std::mem::take(&mut self.sounds);
        self.narrated.extend(started);
        self.drawn.push(Drawn::KeepScreen);
        self.music_driver.stop_song(tick);
        self.drawn.push(Drawn::Darkened);
        self.music_driver.start_song(&crate::music::name_at(EVIL_SONG), self.settings.music_volume);
        // +0A611 after the fade: the palette the level comes back to (DS:A39E) black.
        self.map_let_go();
        self.drawn.push(Drawn::LevelKept);
        self.drawn.push(Drawn::Show);
        let mut story = Story::default();
        // +1F2D2: `pointer_drawn` & FBFFh.
        self.flc_over = 0;
        self.flc_once(tick, WALK_FLC, &mut story, None);
        self.flc_once(tick, AFLC2_FLC, &mut story, None);
        self.pass_shows.push(PassShow::Story(story));
        if !rrc_runtime::keeps("ending_win_song_kept_out") {
            // Fixed: the first cinematic starts its song, which the others keep.
            self.music_driver.stop_song(tick);
            self.music_driver.start_song(&crate::music::name_at(WIN_SONG), self.settings.music_volume);
        }
        if self.ending_cinematic(tick, NUJAGDTH_FLC, 0x57C, 0x64, false, 1) {
            self.ending_from(tick, 1);
        }
    }

    /// The main quest's ending past its `stage`th cinematic (1 to 3), from `quest_ending` or, played live, from the
    /// cinematic's end (`cinematic_tick`): `song_playing` is the one `+1F2C6` kept, which each cinematic's end puts
    /// back. A cinematic that goes on live ends the pass's part.
    pub(crate) fn ending_from(&mut self, tick: &Tick, stage: u8) {
        use crate::drawn::Drawn;
        use crate::story::{PassShow, Story};
        let playing = self.music.playing;
        if stage == 1 {
            self.drawn.extend([Drawn::Darkened, Drawn::Show]);
            let mut story = Story::default();
            // `pointer_drawn`'s 400h as the first cinematic left it (+23086): both go over the buffer in its clip.
            let over = self.flc_over_clip();
            self.flc_once(tick, STAFF_FLC, &mut story, over);
            self.flc_once(tick, KING_FLC, &mut story, over);
            self.pass_shows.push(PassShow::Story(story));
            if !self.ending_cinematic(tick, NUKING_FLC, 0x57D, 0x99, true, 2) {
                return;
            }
        }
        if stage <= 2 && !self.ending_cinematic(tick, NUKING_FLC, 0x57F, 0x99, true, 3) {
            return;
        }
        let house = crate::texts::name(rrc_runtime::original::program().bytes(DS + HOUSE_IMG, 13));
        self.drawn.extend([Drawn::Darkened, Drawn::Cleared, Drawn::Copied, Drawn::Picture(house, 0)]);
        let t = &mut self.clock.minute_timers;
        if t.len() >= 4 {
            t[2..4].copy_from_slice(&ENDING_TEXT.to_le_bytes());
        }
        let variant = self.template_variant(ENDING_TEXT);
        let mut text = crate::cinematic::squeezed(&crate::cinematic::filtered(&variant));
        crate::cinematic::break_lines(&mut text, 0x3C);
        for (i, line) in text.split(|&b| b == b'\n').enumerate() {
            let y = 0x32 + 0x0A * i as u16;
            self.drawn.push(Drawn::Centred { font: crate::sheet_page::FONT, text: line.to_vec(), x: 0xA0, y, colour: 0x5C });
        }
        self.drawn.push(Drawn::Copied);
        if !crate::clicks::key_or_click(&mut self.mouse, &mut self.movement, tick) {
            // Played live, the presentation waits there for a `message` tick, as a message box's does (which takes
            // the click's button as let go, where +16E76 leaves it down).
            self.drawn.push(Drawn::Wait);
            self.message_waits = self.message_waits.saturating_add(1);
        } else {
            // The house and its text, for as long as they were read (questfiregem's tick 18: eight seconds).
            self.drawn.push(Drawn::Held);
        }
        self.music.playing = playing;
        self.music_driver.stop_song(tick);
        let r = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let (x, y) = (r(0), r(1));
        let (w, h) = (r(2).wrapping_sub(x).wrapping_add(1), r(3).wrapping_sub(y).wrapping_add(1));
        self.drawn.push(Drawn::Clear(x, y, w, h));
        if self.movement.input_flags & 0x1000 != 0 {
            self.drawn.extend([Drawn::Cleared, Drawn::Copied]);
        } else if self.level.location_kind == 4 {
            self.building_song_started();
        } else if self.music.playing != 0 {
            let name = self.song_name(self.music.playing);
            self.music_driver.start_song(&name, self.settings.music_volume);
        }
        self.map_block(true);
        self.drawn.extend([Drawn::Black, Drawn::ScreenBack, Drawn::Copied, Drawn::LevelPaletteBack]);
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        // +1F429: `pointer_drawn` & FBFFh.
        self.flc_over = 0;
    }

    /// One of the ending's cinematics (`+1ED99` with `cinematic_song_kept` 1): the screen kept as it begins
    /// (`+1EDA8`), the palette faded to black and the buffer and the screen cleared (`+1EE20`'s `+16EF2`), the FLC
    /// `flc` with template `key` in `colour`, going round or once through (`loops`).
    fn ending_cinematic(&mut self, tick: &Tick, flc: &str, key: u16, colour: u8, loops: bool, stage: u8) -> bool {
        self.music.cinematic_kept = 1;
        self.drawn.extend([crate::drawn::Drawn::KeepScreen, crate::drawn::Drawn::Darkened]);
        let after = crate::cinematic::After::Ending { colour, loops, stage };
        if !self.cinematic_of(flc, key, WIN_SONG, tick, after) {
            return false;
        }
        if let Some(c) = self.cinematic.take() {
            self.pass_shows.push(crate::story::PassShow::Cinematic(c));
        }
        true
    }

    /// `+24F24`: with DS:0F7D (the favour's item brought: this is the piece) DS:0F7E 1 and `+1ECA3`: with DS:0F7C
    /// (set out) the quest's bytes cleared (DS:0F76 to 0F80), the pieces one more, `player_state` | 8000h, the
    /// experience 1000 × (the level + 1) more (at most FDE8h), `player_flags` | 100h, its text 55Bh + the pieces
    /// found before; else nothing. Without, the favour's item: DS:0F7B 0, DS:0F7D and 0F7F 1, its text 553h + the
    /// pieces. The text in a message box (`+1BCAC` with AX 0: DS:102C's font, DS:9288 60h).
    fn quest_found(&mut self, tick: &Tick) {
        let pieces = self.quest_byte(PIECES);
        let key = if self.quest_byte(ITEM_BROUGHT) != 0 {
            // +24F3C: the piece's name made from DS:4C92's format.
            self.texts_made(&Arena::ds_text(0x4C92));
            self.set_quest_byte(LEFT, 1);
            if self.quest_byte(SET_OUT) == 0 {
                return;
            }
            self.main_quest = vec![0; QUEST_BYTES];
            self.saved.set_engine_byte(0x0F80, 0);
            self.set_quest_byte(PIECES, pieces.wrapping_add(1));
            self.player.state |= 0x8000;
            let more = (1000 * (u32::from(self.player.record.level) + 1)).min(0xFDE8);
            self.player.record.experience = self.player.record.experience.wrapping_add(more);
            self.player.flags |= 0x100;
            0x55B + u16::from(pieces)
        } else {
            self.set_quest_byte(FAVOUR_ASKED, 0);
            self.set_quest_byte(ITEM_BROUGHT, 1);
            self.set_quest_byte(ITEM_CLEARED, 1);
            0x553 + u16::from(pieces)
        };
        let text = self.quest_text(tick, key);
        self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60));
    }
    /// `+29CDB`: a dungeon of the main quest's (location type 3, its id & 1Fh below 2), and `+29CBE`: its level's
    /// record in STATES.NN (1C2h bytes each: ((the province × 2 + the id) × 4 + the level), each sum a byte).
    fn quest_states_at(&self) -> Option<usize> {
        let l = &self.location;
        if l.kind != 3 || l.id & 0x1F >= 2 {
            return None;
        }
        let n = (l.province.wrapping_mul(2).wrapping_add(l.id & 0x1F) << 2).wrapping_add(self.level.number);
        Some(usize::from(n) * STATE)
    }

    /// `+29C5C`, a level entered: a quest dungeon's level's record (STATES.NN, DS:7D06's name with the game's
    /// digits): with texts (its first byte), the level's texts' count and texts (DS:C866, C766), its locks' count
    /// and locks (DS:C6E4, C624) read; without, the level's written there (`+29C0E`).
    pub(crate) fn quest_states_read(&mut self) {
        let Some(at) = self.quest_states_at() else { return };
        let name = format!("STATES.{:02}", self.games.slot);
        let file = rrc_runtime::original::saved(&name).unwrap_or_default();
        let Some(&count) = file.get(at) else {
            unported("a quest dungeon's states past STATES' end (ACD.EXE+29C83: the byte read none)");
            return;
        };
        if count == 0 {
            self.quest_states_written();
            return;
        }
        let record = &file[at..(at + STATE).min(file.len())];
        let byte = |i: usize| record.get(i).copied().unwrap_or(0);
        self.level.text_count = count;
        self.level.texts = (0..128).map(|i| u16::from_le_bytes([byte(1 + 2 * i), byte(2 + 2 * i)])).collect();
        self.level.lock_count = byte(0x101);
        self.level.locks = (0..0xC0).map(|i| byte(0x102 + i)).collect();
    }

    /// `+29C0E` (a quest dungeon's level entered without a record, or a game saved): the level's texts' count and
    /// texts, its locks' count and locks written into its record in STATES.NN.
    pub(crate) fn quest_states_written(&mut self) {
        let Some(at) = self.quest_states_at() else { return };
        let name = format!("STATES.{:02}", self.games.slot);
        let mut file = rrc_runtime::original::saved(&name).unwrap_or_default();
        let mut record = vec![self.level.text_count];
        record.extend(self.level.texts.iter().take(128).flat_map(|w| w.to_le_bytes()));
        record.resize(0x101, 0);
        record.push(self.level.lock_count);
        record.extend(self.level.locks.iter().take(0xC0));
        record.resize(STATE, 0);
        if file.len() < at + STATE {
            file.resize(at + STATE, 0);
        }
        file[at..at + STATE].copy_from_slice(&record);
        if let Err(e) = rrc_runtime::original::save(&name, &file) {
            unported(&format!("a quest dungeon's states: {e}"));
        }
    }
}

impl Arena {
    /// `+0419B`: the Imperial palace's door (`+04192`, DS:0A46 8). With the staff's eight pieces (DS:0F77): the keys
    /// carried taken (`player_keys` all C5h); `+1F430`: the screen and the palette kept (`+06E38`, `+0A69E`), the music
    /// let go (`+2FE28`), the palette faded to black (`+16EF2`), `evlintro.xmi` (DS:80B0) started (`+2FA0F`), the level
    /// written away (`+0A611`); `morph.flc` (DS:884C) played once with no callback (`+231D5`: DS:A902 & FCFFh,
    /// DS:914A 0); then `jagar.flc` (DS:8090) with template 5A7h (`+1ED99`), `cinematic_song_kept` 1 so the song plays
    /// on, DS:9288 39h; `imperial_palace_entered` after it. With nine, template 5DDh's text in a message box (`+04248`);
    /// else the gates closed, DS:8888's (`+04267`).
    pub(crate) fn imperial_palace_door(&mut self, tick: &Tick) {
        match self.quest_byte(PIECES) {
            8 => {}
            9 => {
                // +0424F: DS:137A 5DDh, DS:101C and DS:137E 0, `+1BCAC` (AX 0): a variant, its codes, in a message box.
                if self.clock.minute_timers.len() < 4 {
                    self.clock.minute_timers.resize(4, 0);
                }
                self.clock.minute_timers[2..4].copy_from_slice(&WHOLE_TEMPLATE.to_le_bytes());
                let variant = self.template_variant(WHOLE_TEMPLATE);
                let codes = crate::codes::Codes { job: None, record: 0, offers: false };
                let text = self.template_filled(tick, &variant, &codes, 0x3C);
                let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
                self.boxed_message_over_view(tick, text, look);
                return;
            }
            _ => {
                // +04267: `message_box` with DS:8888's text, in the font and the colour the pass left (DS:9288).
                let look = (crate::sheet_page::FONT, crate::interface::MARBLE, crate::CURRENT_COLOUR);
                self.boxed_message_over_view(tick, crate::choice::text(GATES_CLOSED), look);
                return;
            }
        }
        self.player.keys.fill(0xC5);
        let playing = self.music.playing;
        self.drawn.push(crate::drawn::Drawn::KeepScreen);
        self.music_driver.stop_song(tick);
        self.drawn.push(crate::drawn::Drawn::Darkened);
        self.music_driver.start_song(&crate::music::name_at(EVIL_SONG), self.settings.music_volume);
        self.map_let_go();
        // +231D5: the FLC after what the pass drew (`Drawn::Show`), its frames the presentation's.
        self.drawn.push(crate::drawn::Drawn::Show);
        let mut story = crate::story::Story::default();
        // `pointer_drawn` keeps the play's 400h (+231D5 clears 300h): a frame goes over the buffer in the view's clip.
        let c = |i: usize| self.clip.get(i).copied().unwrap_or(0);
        let over = Some([c(0), c(1), c(2), c(3)]);
        self.flc_once(tick, MORPH_FLC, &mut story, over);
        self.story = Some(story);
        self.music.cinematic_kept = 1;
        // +1EDA8: +1ED9D keeps the screen as it begins (`+06E38`, `+0A69E`), black: what `+0A6B5` reads back after.
        self.drawn.push(crate::drawn::Drawn::KeepScreen);
        let after = crate::cinematic::After::Palace { playing };
        if !self.cinematic_of(JAGAR_FLC, PALACE_TEMPLATE, 0, tick, after) {
            return;
        }
        self.imperial_palace_entered(tick, playing);
    }

    /// `+041E4` on, after `jagar.flc`: the palette faded to black (`+16EF2`), the buffer and the screen cleared
    /// (`+16F15`), `song_playing` back; `+1F466` with `input_flags` | 1000h: the music let go (`+2FE28`), the view's
    /// rectangle cleared (`+04EFD`), the buffer cleared and copied (`+09426`, `+09466`), the level back (`+0A6B5`:
    /// the map's block, the screen kept read back and copied, the palette faded back); the clip the screen's
    /// (`+09A98`), the buffer and the screen cleared again (`+16F15`); `player_state` & FF7Fh, `world_flags` | 80h,
    /// `world_flags2` & FDFFh, `location_kind` 2, the location's file `imppal.mif` (DS:88C5 to DS:0A36), and
    /// `town_back` the player's place (move_player's moved_position, DS:C3D0 and C3D4): the loop over places enters it
    /// as a dungeon.
    pub(crate) fn imperial_palace_entered(&mut self, tick: &Tick, playing: u16) {
        use crate::drawn::Drawn;
        self.drawn.extend([Drawn::Darkened, Drawn::Cleared, Drawn::Copied]);
        self.music.playing = playing;
        self.music_driver.stop_song(tick);
        let r = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let (x, y) = (r(0), r(1));
        let (w, h) = (r(2).wrapping_sub(x).wrapping_add(1), r(3).wrapping_sub(y).wrapping_add(1));
        self.drawn.extend([Drawn::Clear(x, y, w, h), Drawn::Cleared, Drawn::Copied]);
        self.map_block(true);
        self.drawn.extend([Drawn::Black, Drawn::ScreenBack, Drawn::Copied, Drawn::PaletteBack]);
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.drawn.extend([Drawn::Cleared, Drawn::Copied]);
        self.player.state &= 0xFF7F;
        self.flags.world |= 0x80;
        self.flags.world2 &= 0xFDFF;
        self.level.location_kind = 2;
        let name = crate::texts::name(rrc_runtime::original::program().bytes(DS + PALACE_MIF, 13));
        let at = name.len().min(12);
        self.level.file_name.resize(self.level.file_name.len().max(13), 0);
        self.level.file_name[..at].copy_from_slice(&name.as_bytes()[..at]);
        self.level.file_name[at] = 0;
        self.town.back = vec![self.player.position.x, self.player.position.y];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_s_pages_are_ten_lines() {
        let text: Vec<u8> = (0..19).flat_map(|i| format!("line {i}\n").into_bytes()).collect();
        let p = pages(&text[..text.len() - 1]);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].iter().filter(|&&c| c == b'\n').count(), 9, "the tenth line's end ends the page");
        assert!(p[1].starts_with(b"line 10"));
        assert_eq!(pages(b"one line").len(), 1);
    }
}
