//! The character's creation (`+13DD8`, from the main menu's Start New Game). Its start: the creation's music
//! (`+2FA0F` with DS:3ECF), DS:12BA 1, `input_flags` & FDFFh, `player_state` | 10h, DS:1299 0, `game_minutes` 0;
//! the player's record cleared (DS:01A4, 41Eh bytes), and DS:0F76 (0Bh), DS:0E6E (A4h, the quests) and the D0h
//! after those (its SI is set to DS:0DCA, but the clear goes on from DI: DS:0F12 to 0FE1); `+1EC67` (DS:0AB2 FFh,
//! DS:0FDD to 0FEF 0, DS:0FE4 FFh), DS:0FD4 to 0FDD FFh, the keys empty (C5h each); a font (DS:3EF2) and a
//! picture (DS:3AE0) loaded (the presentation's). Then its screens: how the class is chosen (`+13EF9`): from ten
//! questions (`+222C0`) or from the classes' list; ...

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::drawn::Drawn;
use crate::editor;
use crate::listbox::Spec;
use crate::regions::{PROVINCES, QUESTIONS};
use crate::{Arena, Creature, Item, unported};

/// The record's item slots (types.toml's `creature`: `item[40]`).
const ITEMS: usize = 40;
/// The keys' slots, empty (C5h).
const KEYS: usize = 12;
const NO_KEY: u8 = 0xC5;
/// The player's block's bytes the start clears or sets (DS offsets, the carried `saved.engine`'s).
const CLEARED: [std::ops::Range<usize>; 4] = [
    0x01A4..0x05C2,
    0x0F76..0x0F81,
    0x0E6E..0x0F12,
    0x0F12..0x0FE2,
];
/// "How do you wish\rto select your class?\r" (3276:3520), which `+08D14` (sprintf, no format in it) copies to
/// DS:1044, the box's title; its letters (DS:3F6A, "GS") and options (DS:3F6D: Generate, Select).
const CLASS_HOW: u32 = 0x32760 + 0x3520;
const CLASS_LETTERS: u16 = 0x3F6A;
const CLASS_OPTIONS: u16 = 0x3F6D;
/// The whole screen's clip (`clip_rect`), which the creation's screens draw in, and the tiles its boxes are
/// made of: `parch.cif`'s 20 by 20 (DS:3AE0, `+0756C` reads them into DS:1038, `+09AF8` makes them current).
const SCREEN_CLIP: [u16; 4] = [0, 0, 319, 199];
const PARCHMENT: crate::interface::Tiles = crate::interface::PARCHMENT;
/// The texts' colour in the creation (DS:9288, `+13EF9` sets it).
const COLOUR: u8 = 0xEE;
/// The classes' list (`+13FB8`): the classes by their place in it (DS:2AEE, 18), in the list box of kind 6
/// (`+17074`: popup2.img, the title DS:3F56 at (160, 32), its spec DS:515A), its rows the font's (DS:1026's,
/// font_a.dat: `+17074` makes it current).
const CLASSES: u32 = DS + 0x2AEE;
const CLASS_COUNT: u16 = 18;
const CLASS_LIST: Spec = Spec { at: 0x515A };
const LIST_FONT: u32 = 0x3F47C;
/// The list's picture (DS:4F56, `popup2.img`) and title (DS:3F56); the classes' names (DS:2A62, `+16EC5`'s n-th).
const LIST_PICTURE: u32 = DS + 0x4F56;
const LIST_TITLE: u32 = DS + 0x3F56;
const CLASS_NAMES: u32 = DS + 0x2A62;
/// DS:102A's font in the creation (`+13E52`: DS:3EF2, `font_c.dat`).
const CREATION_FONT: u32 = DS + 0x3EF2;
/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The creation's picture (DS:3ED9, `startgam.mnu`).
const START_PICTURE: u32 = DS + 0x3ED9;
/// The weapons' tables `+201F2` makes a weapon from, by its kind: the hands (DS:229E), the weight (DS:22B0, a
/// word), the price (DS:22D4), the damage (DS:22FB: low, high).
const WEAPON_HANDS: u32 = DS + 0x229E;
const WEAPON_WEIGHTS: u32 = DS + 0x22B0;
const WEAPON_PRICES: u32 = DS + 0x22D4;
const WEAPON_DAMAGE: u32 = DS + 0x22FB;
/// The item `+20971` builds, its flags: 40h in use, 4 (the 1 of a magic one off).
const NEW_ITEM_FLAGS: u8 = 0x44;
/// The item's 19 bytes, and the record's first slot (DS:0212) `+1401C` copies it to.
const ITEM_SIZE: usize = 0x13;
const FIRST_SLOT: usize = 0x0212;
/// The name, in the record from +9 (DS:01AD: its first two bytes the creature type's `damage_low` and
/// `damage_high`), 18 at most (`+14051`'s CX), and its editor's box (`+17574`: x 3Ch, y 100, 15 a character).
const NAME: usize = 0x01AD;
const NAME_MOST: u16 = 0x12;
const NAME_AT: (u16, u16) = (0x3C, 100);
/// The editor's box's height (`+17574`'s BP), and the prompt (3276:35F8) and its frame (DS:4FBC: `%s\r`, 37
/// spaces and a CR).
const NAME_ROWS: u16 = 0x0C;
const NAME_PROMPT: u32 = 0x32760 + 0x35F8;
/// The race's prompt (3276:362A: the name, then the class's).
const RACE_PROMPT: u32 = 0x32760 + 0x362A;
const NAME_FORMAT: u32 = DS + 0x4FBC;
/// The gender's choice box (`+140D1`): its title (3276:3614, which `+08D14` copies to DS:1044), letters
/// (DS:3F85) and options (DS:3F88); the record's +7 the answer.
const GENDER_TITLE: u32 = 0x32760 + 0x3614;
const GENDER_LETTERS: u16 = 0x3F85;
const GENDER_OPTIONS: u16 = 0x3F88;
const GENDER: usize = 0x01AB;
/// The record's +8: the home, a place in the province (`+14F3F`).
const HOME: usize = 0x01AC;
/// The provinces' names (DS:2B49) and their people's (DS:2F06), NUL-ended one after another (`+16EC5` finds the
/// n-th); the confirmation's text (3276:369F, two `%s`: the people's, then the province's); its letters (DS:4B60,
/// "YN") and options (DS:4B63: Yes, No).
const PROVINCE_NAMES: u32 = DS + 0x2B49;
const PEOPLE_NAMES: u32 = DS + 0x2F06;
const CONFIRM_TEXT: u32 = 0x32760 + 0x369F;
const YES_NO_LETTERS: u16 = 0x4B60;
const YES_NO_OPTIONS: u16 = 0x4B63;
/// The Argonians' race.
const ARGONIAN: u8 = 7;
/// The most rounds of the creation's waits in a pass (the original's longest waits go round some thousands).
const STEP_ROUNDS: u64 = 10_000_000;
/// The record's spells (+366h on), face (+6Bh); the portrait (DS:0FD4).
pub(crate) const RECORD_SPELLS: usize = 0x01A4 + 0x366;
const RECORD_FACE: usize = 0x01A4 + 0x6B;
const PORTRAIT: usize = 0x0FD4;
/// The attributes kept? (`+14610`).
const KEEP_TITLE: u32 = 0x32760 + 0x3A43;
/// The face's message box (3276:3824), and the points left's (DS:3F2B).
const FACE_TEXT: u32 = 0x32760 + 0x3824;
const BONUS_LEFT: u32 = DS + 0x3F2B;
const KEEP_LETTERS: u16 = 0x3F9C;
const KEEP_OPTIONS: u16 = 0x3F9F;
/// The questions' message box (3276:3547) and the class's, its `%s` the class's name (3276:3651).
const QUESTIONS_TEXT: u32 = 0x32760 + 0x3547;
const ACCEPT_TEXT: u32 = 0x32760 + 0x3651;
/// The questions' files (DS:411E, question.txt; DS:40F8, classes.dat), how many are asked and how many the file holds
/// (`+2283F`: a word % 28h, and 1).
const QUESTION_FILE: u32 = DS + 0x411E;
const CLASSES_FILE: u32 = DS + 0x40F8;
const ASKED: u16 = 10;
const IN_FILE: u16 = 0x28;
/// The sample each answer plays (DS:4167, burst5.voc: `+23D23` loads it, `+23CEA` plays it), the animations of the
/// answers' kinds (DS:4142: warrior.cel, rogue.cel, mage.cel), the palette's colours they light (DS:40E4) and their
/// blues by the answers of the kind so far (DS:40DA, 10 of them).
const BURST: u32 = DS + 0x4167;
const KIND_ANIMATIONS: u32 = DS + 0x4142;
const KIND_COLOURS: u32 = DS + 0x40E4;
const KIND_BLUES: u32 = DS + 0x40DA;
/// The question's screen's rectangle `+2251A` dissolves (x, y, width, height), and the scrolls' files (DS:4104,
/// scroll01.dfa; DS:4111, scroll02.dfa).
const QUESTION_RECT: [u16; 4] = [0, 0x77, 0x140, 0x50];
const SCROLLS: [u32; 2] = [DS + 0x4104, DS + 0x4111];

/// Where the creation waits: the port's own, unmapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Creation {
    /// `+13EF9`'s choice box: how the class is chosen (Generate, Select).
    #[default]
    ClassHow,
    /// `+13FB8`'s list box: the class.
    ClassList,
    /// `+224CA`'s screen of regions (`region_screen` with DS:4172): a question of the class's.
    Questions,
    /// `+13F8E`'s choice box (`+16229`): the class the questions gave, accepted?
    ClassAccept,
    /// `+14051`'s editor (`+17574`): the name.
    Name,
    /// `+140D1`'s choice box: the gender.
    Gender,
    /// `+14102`'s provinces' map (`regions.rs`): the race.
    Race,
    /// `+14102`'s confirmation (`+16229`'s choice box): the province as home.
    RaceConfirm,
    /// `+143A9`'s attributes' screen of buttons (`+12B6F`).
    Attributes,
    /// `+14610`'s choice box: the attributes kept.
    Keep,
    /// `+14505`'s screen of buttons: the face.
    Face,
}

/// The name's editor while it runs: the port's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Naming {
    pub running: Option<editor::Running>,
}

/// The attributes' bonus points (DS:129C), the one picked (DS:1296) and its arrows' place (their button's y, and DS:1297
/// their middle): the port's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Making {
    pub bonus: u8,
    /// DS:1299, which two screens share: the attributes' page is there already, so a level-up's round doesn't draw it
    /// (1 from the creation's first roll and each round's end); and the equipment's list closes its screen ("Drop
    /// what?"'s: 1 while it runs). The equipment's page makes it 0 as it opens (`+1302F`), and so does whatever keeps a word
    /// at DS:1298: a blow dealt or taken (`+2AA10`, `+2AAE8`), the guards made (`+14D2B`), a dungeon named or marked
    /// (`+27B7E`), a question's page (`+22547`).
    #[serde(default)]
    pub page_there: u8,
    pub picked: u8,
    pub arrows_y: u16,
    pub arrows_middle: u8,
    /// The attributes' screen entered, its rounds not begun.
    pub entered: bool,
    /// The face shown (DS:129A), and Done pressed (DS:1298).
    pub face: u8,
    pub face_done: bool,
    /// The name's editor while it runs (`+12E68`).
    #[serde(default)]
    pub renaming: Option<editor::Running>,
}

/// The class's questions while they run (`+222C0`): the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Asking {
    /// DS:40CB on: the questions asked, by their numbers (DS:40C7 how many).
    pub asked: Vec<u8>,
    /// DS:40C8 to 40CA: the answers given of each kind (0 the warrior's, 1 the rogue's, 2 the mage's).
    pub counts: [u8; 3],
    /// DS:40C4 to 40C6: the kinds of the question's three answers (`+22889`).
    pub kinds: [u8; 3],
    /// DS:129E: the answer (`+2292F`: `button_index` less 2).
    pub answer: u16,
    /// The question's scroll: its lines (DS:40F0's copy), the first on its page (DS:1298), how far down the page the
    /// scroll begins (DS:129A, a row 140h) and its picture (DS:129C); and played live, the end of it held (true the
    /// lower's, `+228D1`), a step a poll.
    #[serde(default)]
    pub lines: Vec<Vec<u8>>,
    #[serde(default)]
    pub first: u16,
    #[serde(default)]
    pub top: u16,
    #[serde(default)]
    pub picture: u16,
    #[serde(default)]
    pub held: Option<bool>,
}

/// A page's rows are 8 a line; the scroll shows it from up to 7 of them down (DS:129A's most).
const LAST_ROW: u16 = 7 * 0x140;
/// What a step of the scroll takes the original (`+228D1`'s loop, which waits for nothing), in instructions: a page's
/// picture each 40.3 ms in `questionscroll`'s recording, at 8 million a second.
const SCROLL_STEP: u64 = 322_000;

impl Asking {
    /// `+226CB`: the scroll's lower end rolled, a row back towards the question's beginning; past the page's first row
    /// the line before the first (the page's 56 rows moved down 8, that line drawn at its top).
    fn back(&mut self) {
        if self.top != 0 {
            self.top -= 0x140;
        } else if self.first != 0 {
            self.top = LAST_ROW;
            self.first -= 1;
        } else {
            return;
        }
        self.picture = self.picture.wrapping_sub(1) & 0x0F;
    }

    /// `+2271D`: the upper end rolled, a row on towards its end, a line on past the page's seventh. DS:1296 the last
    /// line that comes first (`+2265E`: the lines less 7, 0 below 6): there the scroll still goes the page's rows and a
    /// line past it, and the step that comes to it doesn't turn the picture. (The original draws a line past the question's last on the
    /// page's eighth line then, from whatever its block's memory is followed by: never in the 48 rows the scroll shows.
    /// With 6 lines it would have no end; question.txt has none of fewer than 7.)
    fn on(&mut self) {
        let count = self.lines.len() as u16;
        let most = if count < 6 { 0 } else { count.wrapping_sub(7) };
        if self.first > most {
            return;
        }
        if self.top != LAST_ROW {
            self.top += 0x140;
        } else {
            self.top = 0;
            self.first += 1;
            if self.first == most {
                return;
            }
        }
        self.picture = (self.picture + 1) & 0x0F;
    }

    /// What `+22671` draws of it: the page's 8 lines from the first, how far down and the scroll's picture.
    fn page(&self) -> Drawn {
        let lines = self.lines.iter().skip(usize::from(self.first)).take(8).cloned().collect();
        Drawn::QuestionPage { lines, top: self.top, scroll: self.picture }
    }
}

/// The creation's song (DS:3ECF).
const CREATION_SONG: u16 = 0x3ECF;

/// `+13EF9`'s choice box.
fn class_how() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(0x1044, CLASS_LETTERS, CLASS_OPTIONS, SCREEN_CLIP, PARCHMENT);
    b.title = crate::choice::text(CLASS_HOW);
    b.colour = COLOUR;
    b
}

impl Arena {
    /// `+13DD8`'s start, then the first screen to its wait.
    pub(crate) fn begin_creation(&mut self, tick: &Tick) {
        // The creation's song (+2FA0F with DS:3ECF).
        self.music_driver.start_song(&crate::music::name_at(CREATION_SONG), self.settings.music_volume);
        self.movement.input_flags &= 0xFDFF;
        self.player.state |= 0x10;
        self.clock.minutes = 0;
        self.player.record = Creature {
            items: vec![Item::default(); ITEMS],
            ..Creature::default()
        };
        // DS:050B, the spells known, in the player's record's 41Eh bytes too.
        self.spells.known.fill(0);
        for range in CLEARED {
            for at in range {
                self.saved.set_engine_byte(at, 0);
            }
        }
        // DS:0F76..0F7F among them: the main quest's (`main_quest`).
        self.main_quest = vec![0; 10];
        // +13E21: the palaces' jobs (DS:0E6E, A4h bytes), then with SI set where DI was meant (DS:0DCA) DS:0F12 on
        // for D0h: the palaces' whole, the jobs' day (DS:0FC8), the way back and the door clicked (DS:0FCE..0FD3);
        // the taverns' jobs an earlier game of the run made stay (quirk `new_game_tavern_jobs_kept`).
        self.jobs.palace.fill(0);
        // DS:0F3E, a job done elsewhere's copy, within DS:0F12..0FE1 (both fills clear it).
        self.jobs.done.fill(0);
        // DS:0F72, the codes' job record, within it too.
        self.jobs.record = 0;
        self.jobs.day = 0;
        self.town.back = vec![0; 2];
        self.town.door = 0;
        // DS:0F74..0F88 and the cells pilfered (DS:0F88, 32 words), within it too, left by the game before.
        self.level.kind_colours = [0; 2];
        (self.town.fog, self.town.fog2) = (0, 0);
        self.level.corpses_vanish = 0;
        self.spells.cost_paid = 0;
        self.pilfered.fill(0);
        if !rrc_runtime::keeps("new_game_tavern_jobs_kept") {
            self.jobs.tavern.fill(0);
        }
        // +1EC67.
        self.saved.set_engine_byte(0x0AB2, 0xFF);
        for at in 0x0FDD..0x0FF0 {
            self.saved.set_engine_byte(at, 0);
        }
        self.saved.set_engine_byte(0x0FE4, 0xFF);
        // DS:0FE2..0FE5 among them: the main quest's dungeons none yet (the third byte FFh).
        self.made.quest_places = vec![0, 0, 0xFF, 0];
        for at in 0x0FD4..0x0FDE {
            self.saved.set_engine_byte(at, 0xFF);
        }
        self.player.keys = vec![NO_KEY; KEYS];
        for at in 0x0652..0x0652 + KEYS {
            self.saved.set_engine_byte(at, NO_KEY);
        }
        // +13E6E: parch.cif read (+13E66) into DS:1038 and made current.
        self.drawn.push(Drawn::Tiles(PARCHMENT));
        self.class_how(tick);
    }

    /// `+13EF9`: the palette black (+16EF6), the screen cleared, `startgam.mnu` drawn (+17619 with 40h), the font
    /// DS:1026's (the presentation's), then how the class is chosen in a choice box, to its poll.
    fn class_how(&mut self, tick: &Tick) {
        self.creation = Creation::ClassHow;
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(START_PICTURE, 13));
        self.drawn.extend([
            Drawn::Darkened,
            Drawn::Cleared,
            Drawn::Copied,
            Drawn::PointerOff,
            Drawn::Picture(picture, 0x44),
            Drawn::PointerOff,
        ]);
        if !self.open_choice(tick, &class_how()) {
            return;
        }
        self.creation_tick(tick, false);
    }

    /// A tick at one of the creation's waits (`polled`: from its poll), and on to the next.
    pub(crate) fn creation_tick(&mut self, tick: &Tick, polled: bool) {
        let (mut polls, mut passed) = (0u64, 0u64);
        let mut arrived = !polled;
        let mut waiting = self.creation;
        let mut rounds = 0u64;
        loop {
            // Waits left as soon as entered, one after another, consume no input: a port that no longer follows the
            // original could go round them for ever. Ended, the comparison shows where.
            rounds += 1;
            if rounds > STEP_ROUNDS {
                unported(
                    "the creation's pass going round its waits without end: it no longer follows the original",
                );
                return;
            }
            // A wait of its own: its rounds counted from its arrival.
            if self.creation != waiting {
                (waiting, polls, passed) = (self.creation, 0, 0);
            }
            // The screen of buttons counts its own arrivals (its round's start comes before its poll).
            if arrived && !matches!(self.creation, Creation::Attributes | Creation::Face) {
                let sync = self.creation_waits_at();
                if self.arrives(sync, tick, polls, passed) {
                    return;
                }
                passed += 1;
            }
            polls += 1;
            match self.creation {
                Creation::ClassHow => match self.choice_poll(tick, &class_how()) {
                    None => {}
                    // +13F46: 0, Generate: the questions; else (Select, or cancelled) the classes' list (+13F95).
                    Some(Some(0)) => self.questions(tick),
                    Some(_) => self.class_list(tick),
                },
                Creation::Questions => {
                    if self.regions_poll(tick, QUESTIONS) {
                        self.question_answered(tick);
                    }
                }
                // +13F91: 0 (Yes), the class taken (+13F9B); else (No, or cancelled) the classes' list (+13F95).
                Creation::ClassAccept => match self.choice_poll(tick, &self.class_accept()) {
                    None => {}
                    Some(Some(0)) => {
                        self.class_taken();
                        self.name(tick);
                    }
                    Some(_) => self.class_list(tick),
                },
                Creation::ClassList => {
                    if let Some(chosen) = self.list_poll(tick, CLASS_LIST, list_row()) {
                        self.class_chosen(chosen);
                        // +13E76: the font freed (+0930A), DS:9288 EEh: the presentation's.
                        self.name(tick);
                    }
                }
                Creation::Name => {
                    let Some(mut running) = self.naming.running.take() else {
                        unported("the name's editor the port didn't open (a transplant into it)");
                        return;
                    };
                    let before = running.wait;
                    let polled = self.edit_poll(tick, &mut running);
                    self.write_name(&running.editor);
                    // Ended with nothing typed (Enter, or the right button), the prompt is taken away and made again (quirk
                    // `empty_name_asked_again`; fixed, it stays as it is).
                    if running.wait == editor::Wait::EnterRelease
                        && running.editor.text().is_empty()
                        && !rrc_runtime::keeps("empty_name_asked_again")
                    {
                        (running.wait, running.ended) = (editor::Wait::Key, None);
                    }
                    match polled {
                        editor::Polled::Again => {
                            self.naming.running = Some(running);
                            // Another wait of the editor's: its rounds counted from its arrival.
                            if running_wait(&self.naming) != before {
                                (polls, passed) = (0, 0);
                            }
                        }
                        editor::Polled::Ended(editor::Edited::Cancelled) => {
                            unported(
                                "the name's editor ended by Esc, which it doesn't let (pointer_drawn & 1000h)",
                            );
                            return;
                        }
                        // +17574's end: the box taken off (+0933C), the dissolve (+16937), the buffer copied. Then
                        // +140C9: a name, the gender; none, the name again.
                        editor::Polled::Ended(_) => {
                            self.drawn.push(Drawn::TextBoxEnd);
                            self.dissolve();
                            self.drawn.extend([Drawn::Copied, Drawn::Copied]);
                            if running.editor.text().is_empty() {
                                self.name(tick)
                            } else {
                                self.gender(tick)
                            }
                        }
                    }
                }
                Creation::Gender => match self.choice_poll(tick, &gender_box()) {
                    None => {}
                    Some(choice) => {
                        // +140FE: AL, the option's place (FFh cancelled), the record's +7.
                        let gender = choice.map_or(0xFF, |c| c as u8);
                        self.saved.set_engine_byte(GENDER, gender);
                        self.race(tick);
                    }
                },
                Creation::Race => {
                    if self.regions_poll(tick, PROVINCES) {
                        self.race_chosen(tick);
                    }
                }
                Creation::RaceConfirm => match self.choice_poll(tick, &self.race_confirm()) {
                    None => {}
                    // +1421B: 0 (Yes), the home (+15428 with the record's +8); else the prompt again.
                    Some(Some(0)) => {
                        // The location's kind and province are the game before's: one left in a dungeon has the home
                        // made as a dungeon's, one in the Imperial City as that city (quirk
                        // `new_game_home_from_last_game`); fixed, it is the race's.
                        if !rrc_runtime::keeps("new_game_home_from_last_game") {
                            (self.location.kind, self.location.province) = (0, 0);
                        }
                        self.set_location(u16::from(self.saved.engine_byte(HOME)));
                        // +13E8F: the story; +13E97: the palette black (+16EF6), the figure (+12ECF), the attributes.
                        self.race_story(tick);
                        // On its way to the attributes from here: a live play's load time (Rrecreate D274).
                        self.creation = Creation::Attributes;
                        // +13EA5: DS:103A's tiles made current.
                        self.drawn.extend([Drawn::Darkened, Drawn::Tiles(crate::interface::MARBLE2)]);
                        self.begin_attributes(tick);
                        self.attributes_screen();
                    }
                    Some(_) => self.race_prompt(tick),
                },
                Creation::Attributes => {
                    // Its rounds from the poll (a screen just entered: from its start).
                    let entered = std::mem::take(&mut self.creating.entered);
                    let closed = if self.creating.renaming.is_some() {
                        // The name's editor (+12E68) from its wait; ended, the screen's next round.
                        self.attribute_name_run(tick, false) && self.run_buttons(tick, false)
                    } else {
                        self.run_buttons(tick, !entered)
                    };
                    if closed {
                        // +12B81: & FBh, the buttons let go; +14610: & FBh, kept?
                        self.buttons.flags &= 0xFB;
                        self.buttons_let_go(tick);
                        self.keep_attributes(tick);
                    }
                    if self.creation == Creation::Attributes {
                        return;
                    }
                }
                Creation::Face => {
                    let entered = std::mem::take(&mut self.creating.entered);
                    if self.run_buttons(tick, !entered) {
                        self.face_chosen(tick);
                    }
                    if self.creation == Creation::Face {
                        return;
                    }
                }
                Creation::Keep => match self.choice_poll(tick, &keep_box()) {
                    None => {}
                    // +14650: Yes; points left, a message box (3F2B) and the screen again (+12B6C); else the end.
                    Some(Some(0)) => {
                        if self.creating.bonus != 0 {
                            // DS:3F2B, in the screen's tiles and DS:9288 FEh.
                            let text = crate::choice::text(BONUS_LEFT);
                            let look = (
                                crate::sheet_page::FONT,
                                crate::interface::MARBLE2,
                                crate::sheet_page::COLOUR,
                            );
                            self.boxed_message(tick, text, look);
                            self.attributes_screen();
                        } else {
                            self.attributes_kept();
                            self.class_spells();
                            self.begin_face(tick);
                        }
                    }
                    // Else (+143D7) rolled again.
                    Some(_) => {
                        // The box taken off held while the page and the figure are read again (menuloadnew's tick 97:
                        // 62 refreshes; Rrecreate D269).
                        self.drawn.push(Drawn::Held);
                        self.roll_attributes(tick);
                        self.attributes_screen();
                    }
                },
            }
            arrived = true;
        }
    }
}

impl Arena {
    /// The sync point of the creation's wait.
    pub(crate) fn creation_waits_at(&self) -> &'static str {
        match self.creation {
            Creation::ClassHow
            | Creation::ClassAccept
            | Creation::Gender
            | Creation::RaceConfirm
            | Creation::Keep => "choice_wait",
            Creation::Race | Creation::Questions => "region_wait",
            Creation::Attributes => self.creating.renaming.as_ref().map_or("button_wait", |r| r.wait.sync()),
            Creation::Face => "button_wait",
            Creation::ClassList => "list_wait",
            Creation::Name => self
                .naming
                .running
                .as_ref()
                .map_or("key", |r| r.wait.sync()),
        }
    }

    /// `+13FB8`: the classes' names listed (DS:1044, the presentation's), `button_flags` 0, and the list box
    /// (`+17074` kind 6: `button_flags` kept and 0, then its loop `+31C30`: & FEh, set up).
    fn class_list(&mut self, tick: &Tick) {
        self.creation = Creation::ClassList;
        let program = rrc_runtime::original::program();
        let picture = crate::texts::name(program.bytes(START_PICTURE, 13));
        // +13FB8: the pointer off, the picture into the buffer (+17619 with 0), the buffer copied: held while the
        // list's own picture is read (menuloadnew's tick 60: 47 refreshes; Rrecreate D269).
        self.drawn
            .extend([Drawn::PointerOff, Drawn::Picture(picture, 4), Drawn::Copied, Drawn::Held]);
        self.buttons.flags = 0;
        // +17074 with kind 6: the buffer kept; `popup2.img` (DS:4F56, +056C8 with 14h: no palette); the title
        // (DS:3F56) centred on (A0h, 20h) in DS:102A's font (the creation's `font_c.dat`, DS:3EF2) in colour 1; the
        // buffer copied; the rows in DS:1026's font.
        self.drawn.extend([
            Drawn::KeepBuffer,
            Drawn::Picture(crate::texts::name(program.bytes(LIST_PICTURE, 13)), 0x14),
            Drawn::Centred {
                font: CREATION_FONT,
                text: crate::choice::text(LIST_TITLE),
                x: 0xA0,
                y: 0x20,
                colour: 1,
            },
            Drawn::Copied,
        ]);
        self.list.texts = (0..CLASS_COUNT)
            .map(|i| {
                let class = program.bytes(CLASSES + u32::from(i), 1)[0] & 0x1F;
                nth_text(CLASS_NAMES, usize::from(class))
            })
            .collect();
        self.texts_first = self.list.texts[0].first().copied().unwrap_or(0);
        self.list.font = LIST_FONT;
        self.list.colours = [0xFD, 0xFD, 0xF9, 0xF2, 0xF5];
        self.open_list(tick, CLASS_LIST, CLASS_COUNT, list_row());
    }

    /// The list's end: `+17074` puts `button_flags` back (0), and a row at or past the count (a byte's compare)
    /// becomes the last; `+13FB8`: the class its place's (DS:2AEE), the record's +5 (`+13EF9`); and `+13F9B`.
    fn class_chosen(&mut self, chosen: u16) {
        // +17074's end: the buffer put back.
        self.drawn.push(Drawn::PutBackBuffer);
        self.buttons.flags = 0;
        let mut chosen = chosen;
        if chosen as u8 >= CLASS_COUNT as u8 {
            chosen = (chosen & 0xFF00) | (CLASS_COUNT - 1);
        }
        let class = rrc_runtime::original::program().bytes(CLASSES + u32::from(chosen), 1)[0];
        self.player.record.class = class;
        self.class_taken();
    }

    /// `+13F9B`: the pointer off, the picture into the buffer (`+17619` with 0), the buffer copied; `+1401C` with the
    /// record's class.
    fn class_taken(&mut self) {
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(START_PICTURE, 13));
        self.drawn.extend([Drawn::PointerOff, Drawn::Picture(picture, 4), Drawn::Copied]);
        self.class_weapon(self.player.record.class & 0x1F);
    }

    /// `+1401C`: the class's weapon (`+201F2`, of kind 1 for a class below 6, 2 below 12, else 3) in the record's
    /// first slot, and the weapon's type (`+18C5A`).
    fn class_weapon(&mut self, class: u8) {
        let kind = if class >= 12 {
            3
        } else if class >= 6 {
            2
        } else {
            1
        };
        let bytes = new_weapon(kind);
        // +201F6, +2021B: DS:13CC 0, then 20 for the kind asked.
        self.scratch_level = 0x14;
        for (i, &b) in bytes.iter().enumerate() {
            self.saved.set_engine_byte(FIRST_SLOT + i, b);
        }
        if let Some(slot) = self.player.record.items.first_mut() {
            *slot = Item::from_record(&bytes);
        }
        self.weapon_type();
    }
}

impl Arena {
    /// `+13F4A`: DS:1026's font made current, a message box (3276:3547, `+1730C`); then `+222C0`: DS:12A8 the seed
    /// (unmapped: what reads it there is the sheet's drawing, the presentation's); `+22445`: DS:102E's font,
    /// burst5.voc loaded (`+23D23`: no sound yet), none asked and no answer counted, DS:9288 EEh, question.txt read
    /// into context 4's pages and the scrolls' DFAs into 1 and 2 (the presentation's); then the first question.
    fn questions(&mut self, tick: &Tick) {
        let text = crate::choice::text(QUESTIONS_TEXT);
        self.boxed_message(tick, text, (LIST_FONT, PARCHMENT, COLOUR));
        self.asking = Asking::default();
        self.ask(tick);
    }

    /// `+223AA`: a question picked (`+2283F`) and found (`+227E5`); `+224CA`: the pointer off, `button_flags` | 6,
    /// DS:B7E4 1 (its screen fades nothing), context 6's page the screen's file's (`+166B4`), and `region_screen` with
    /// DS:4172 to its loop: its set-up (`+31A24`) draws its file's picture (startgam.mnu, no palette), its call
    /// (`+2251A`) the question's page and dissolves its rectangle, and both copy the buffer.
    fn ask(&mut self, tick: &Tick) {
        let number = self.pick_question();
        let Some(question) = question(&self.asking.asked, number) else {
            unported("a question question.txt doesn't hold as asked (ACD.EXE+227E5, +22889)");
            return;
        };
        self.asking.kinds = question.kinds;
        self.asking.lines = question.lines;
        (self.asking.first, self.asking.top, self.asking.picture) = (0, 0, 0);
        // +22547: the lines' first at DS:1298, a word: DS:1299 0.
        self.creating.page_there = 0;
        self.drawn.push(Drawn::PointerOff);
        self.buttons.flags |= 6;
        self.creation = Creation::Questions;
        self.open_regions(tick, QUESTIONS);
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(QUESTIONS.file(), 13));
        self.drawn.extend([Drawn::Picture(picture, 0x10), self.asking.page()]);
        self.dissolve_in(QUESTION_RECT);
        self.drawn.extend([Drawn::Copied, Drawn::Copied]);
    }

    /// The scroll's ends' handlers, `+228D1` (the lower, `lower`) and `+22900`: until every button is let go, the pointer
    /// off, a step (`+226CB`, `+2271D`), the page drawn, update_mouse and the screen's rows 6Bh to C7h copied (`+094EE`);
    /// the lower's draws the pointer (`+05454`) before the copy, the upper's after it. Played live, a step a poll.
    pub(crate) fn question_scrolls(&mut self, tick: &Tick, lower: bool) {
        self.asking.held = None;
        loop {
            self.drawn.push(Drawn::PointerOff);
            if lower {
                self.asking.back();
            } else {
                self.asking.on();
            }
            self.drawn.push(self.asking.page());
            let pointer = Drawn::PointerInto(self.mouse.x, self.mouse.y);
            let copied = Drawn::CopiedRows { top: 0x6B, rows: 0x5D, instructions: SCROLL_STEP };
            self.mouse.update(&mut self.movement.buttons, tick);
            if lower {
                self.drawn.extend([pointer, copied]);
            } else {
                self.drawn.extend([copied, Drawn::PointerInto(self.mouse.x, self.mouse.y)]);
            }
            // A step each round while it is held (quirk `list_arrows_run_while_held`; fixed, one a click).
            if self.movement.buttons == 0 || !rrc_runtime::keeps("list_arrows_run_while_held") {
                return;
            }
            if tick.inputs.is_live() {
                self.asking.held = Some(lower);
                return;
            }
            if tick.inputs.read_out("ACD.EXE+09017") {
                unported("a question's scroll held, which the original let go (ACD.EXE+228D7)");
                self.mouse.let_go(&mut self.movement.buttons, 0xFF);
                return;
            }
        }
    }

    /// `+2283F`: a word (`+06EA4`) % 28h and 1, again while it is among those asked; added to them.
    fn pick_question(&mut self) -> u8 {
        loop {
            let number = (self.random.word() % IN_FILE) as u8 + 1;
            if !self.asking.asked.contains(&number) {
                self.asking.asked.push(number);
                return number;
            }
        }
    }

    /// The question's screen ended: its end's call (`+22580`: the question's copy let go, the heap's), the key
    /// queue emptied; `+224F3`: DS:B7E4 0, the byte after the question put back (question.txt is read again for each),
    /// `button_flags` & FBh. `+223CB`: the answer's kind counted, burst5.voc played (`+23CEA`), the kind's animation
    /// (`+231D5` with `pointer_drawn` | 440h: over the buffer in the clip, the palette not set), its colour lit a blue
    /// as bright as the kind's answers (`+22409`: through DS:929E, `collision_grid`'s scratch), 20 retraces waited;
    /// then the next question, or after the tenth the class.
    fn question_answered(&mut self, tick: &Tick) {
        self.buttons.flags &= 0xFB;
        // +223CB: BX the answer, BL the kind at DS:40C4 + it (the answer is a region's place less 2: 0 to 2).
        let Some(&kind) = self.asking.kinds.get(usize::from(self.asking.answer)) else {
            unported("an answer past the question's three (ACD.EXE+223CF)");
            return;
        };
        let k = usize::from(kind);
        self.asking.counts[k] = self.asking.counts[k].wrapping_add(1);
        let program = rrc_runtime::original::program();
        let burst = String::from_utf8_lossy(&crate::choice::text(BURST)).into_owned();
        self.sounds.push(crate::sound::Started {
            sound: 0xFF,
            name: burst,
            cell: self.player.cell,
            volume: None,
            joined: false,
            cut: false,
        });
        // 400h the port's `flc_over`; 40h (the palette not set) only the FLC player reads, and the next cinematic's
        // start (+1EE24) clears it before any other FLC plays.
        self.flc_over = 0x400;
        let name_at = program.u16s(KIND_ANIMATIONS + 2 * u32::from(kind), 1)[0];
        let animation = String::from_utf8_lossy(&crate::choice::text(DS + u32::from(name_at))).into_owned();
        self.drawn.push(Drawn::Show);
        let mut story = crate::story::Story::default();
        let over = self.flc_over_clip();
        self.flc_once(tick, &animation, &mut story, over);
        for step in &mut story.shown {
            if let crate::story::Step::Flc { palette, .. } = step {
                *palette = false;
            }
        }
        self.story = Some(story);
        // +22409: the colour at DS:40E4 + the kind, its blue DS:40DA's at the kind's answers less 1.
        let count = u32::from(self.asking.counts[k]);
        let blue = program.bytes(KIND_BLUES + count.wrapping_sub(1), 1)[0];
        let index = program.bytes(KIND_COLOURS + u32::from(kind), 1)[0];
        self.drawn.push(Drawn::Colour { index, rgb: [0, 0, blue] });
        self.retraces(0x14);
        if self.asking.asked.len() < usize::from(ASKED) {
            self.ask(tick);
            return;
        }
        // +2231B: the class by the answers' counts; +2242E: DS:102C's font, burst5.voc stopped and let go (+23D44),
        // context DS:1030's (the presentation's); +13F64: the record's +5.
        let Some(class) = class_of(self.asking.counts) else {
            unported("classes.dat shorter than the class it names (ACD.EXE+22384)");
            return;
        };
        self.player.record.class = class;
        self.creation = Creation::ClassAccept;
        let _ = self.open_choice(tick, &self.class_accept());
    }

    /// `+13F67`: the class's name (`+26EA5`) in the box's title (3276:3651, `+08D14` into DS:1044), DS:1026's font
    /// made current, and `+16229`'s choice box (Yes, No).
    fn class_accept(&self) -> ChoiceBox {
        let mut b = ChoiceBox::in_program(0x1044, YES_NO_LETTERS, YES_NO_OPTIONS, SCREEN_CLIP, PARCHMENT);
        let class = nth_text(CLASS_NAMES, usize::from(self.player.record.class & 0x1F));
        b.title = format_texts(&crate::choice::text(ACCEPT_TEXT), &[class]);
        b.colour = COLOUR;
        b
    }
}

/// A question as the screen shows it: its answers' kinds, and its lines (DS:1294 how many; `+2260C` draws the first 8).
pub struct Question {
    pub kinds: [u8; 3],
    pub lines: Vec<Vec<u8>>,
}

/// Question `number` in question.txt as the questions asked before it left the file (their answers' marks
/// blanked, the byte after each put back): `+227E5`, `+22594`, `+22889` on each in turn.
fn question(asked: &[u8], number: u8) -> Option<Question> {
    let name = crate::texts::name(rrc_runtime::original::program().bytes(QUESTION_FILE, 13));
    let mut text = rrc_runtime::original::file(&name).ok()?;
    let mut found = None;
    for &n in asked.iter().take(asked.len().saturating_sub(1)).chain([&number]) {
        found = Some(question_in(&mut text, n)?);
    }
    found
}

/// `+227E5`: the question's place, after its number and point; `+22594`: from the first colon after it, `+22889`:
/// each of three answers' marks found (its "(" then a digit and a letter: v the warrior's, 0; l the mage's, 2;
/// else the rogue's, 1) and blanked with the ")" after it, and the byte 5 after the third's "(" made NUL (put back as
/// the screen ends, `+224F3`); the question copied to the NUL (`+09CAC`), after a line feed, its last byte made a
/// line feed and one more after it; the line feeds made NULs, each a line (DS:1294 how many).
fn question_in(text: &mut Vec<u8>, number: u8) -> Option<Question> {
    let at = question_at(text, number)?;
    let mut p = at + text.get(at..)?.iter().position(|&b| b == b':')? + 1;
    let mut kinds = [0u8; 3];
    for kind in &mut kinds {
        p += text.get(p..)?.iter().position(|&b| b == b'(')? + 1;
        *kind = match text.get(p + 1) {
            Some(b'v') => 0,
            Some(b'l') => 2,
            _ => 1,
        };
        text.get_mut(p - 1..p + 3)?.fill(b' ');
    }
    // The byte 5 on may be the one past the file's end (the last question's), which the NUL takes.
    let end = p + 5;
    if text.len() <= end {
        text.resize(end + 1, 0);
    }
    let kept = std::mem::replace(&mut text[end], 0);
    let len = text[at..].iter().position(|&b| b == 0)?;
    let mut copy = vec![b'\n'];
    copy.extend_from_slice(&text[at..at + len]);
    copy[len] = b'\n';
    copy.push(b'\n');
    text[end] = kept;
    let mut lines: Vec<Vec<u8>> = copy.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
    // The pieces after the last line feed isn't a line.
    lines.pop();
    Some(Question { kinds, lines })
}

/// `+227E5`: from the file's start, the first line (bytes below 21h before it passed) whose number (`+052B6`) is
/// `number`; a line after it taken only where it starts with a digit. Its place after the number and its point (2,
/// and 1 more from 10).
fn question_at(text: &[u8], number: u8) -> Option<usize> {
    let mut at = 0;
    while *text.get(at)? < 0x21 {
        at += 1;
    }
    loop {
        if c_number(text.get(at..)?) == u16::from(number) {
            return Some(at + 2 + usize::from(number >= 10));
        }
        loop {
            at += text.get(at..)?.iter().position(|&b| b == b'\n')? + 1;
            while *text.get(at)? < 0x21 {
                at += 1;
            }
            if text[at].is_ascii_digit() {
                break;
            }
        }
    }
}

/// `+052BA`: a number, a sign before it, its digits to the first that isn't one (a word, going round).
fn c_number(text: &[u8]) -> u16 {
    let (negative, digits) = match text.first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let n = digits
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .fold(0u16, |n, &d| n.wrapping_mul(10).wrapping_add(u16::from(d - b'0')));
    if negative { n.wrapping_neg() } else { n }
}

/// `+2231B`: classes.dat's triples from its 12h (each kind's answers) looked for among the first 30h, the class the
/// byte at the place found over 4; else among the 12h after them, the byte at the place over 3 and 0Ch (none found:
/// the place 12h's, past them).
fn class_of(counts: [u8; 3]) -> Option<u8> {
    let name = crate::texts::name(rrc_runtime::original::program().bytes(CLASSES_FILE, 13));
    let data = rrc_runtime::original::file(&name).ok()?;
    let triple = |i: usize| data.get(0x12 + 3 * i..0x15 + 3 * i);
    if let Some(i) = (0..0x30).position(|i| triple(i) == Some(&counts[..])) {
        return data.get(i / 4).copied();
    }
    let i = (0..0x12).position(|i| triple(0x30 + i) == Some(&counts[..])).unwrap_or(0x12);
    data.get(i / 3 + 0x0C).copied()
}

/// A question's page (`Drawn::QuestionPage`): `+2260C`'s lines on context 3's page (cleared: `+2251A`), the
/// scroll's frame (`+22671`, `+05526`: at its header's place, colour 0 left out) and the page's 3C00h bytes from
/// `top` into the buffer at its row 136, colour 0 left out.
pub(crate) fn question_page(
    buffer: &mut [u8],
    font: &crate::interface::Font,
    lines: &[Vec<u8>],
    top: u16,
    scroll: u16,
) {
    let mut page = vec![0u8; 0x10000];
    for (y, line) in (0u16..).step_by(8).zip(lines) {
        font.draw(&mut page, line, 0x14, y, COLOUR);
    }
    let program = rrc_runtime::original::program();
    let name = crate::texts::name(program.bytes(SCROLLS[usize::from(scroll >= 8)], 13));
    let dfa = crate::textures::picture(&name);
    let word =
        |at: usize| i16::from_le_bytes([dfa.get(at).copied().unwrap_or(0), dfa.get(at + 1).copied().unwrap_or(0)]);
    if let Some(pixels) = crate::view::dfa_frame(dfa, scroll & 7) {
        let size = (word(6) as u16, word(8) as u16);
        crate::interface::raw_picture(buffer, &pixels, (word(2), word(4)), size);
    }
    for i in 0..0x3C00usize {
        let b = page[(usize::from(top) + i) & 0xFFFF];
        if b != 0
            && let Some(to) = buffer.get_mut(0xAA00 + i)
        {
            *to = b;
        }
    }
}

impl Arena {
    /// `+14051`: DS:1044 emptied, the prompt (3276:35F8, the class's name in it: `+26EA5`) padded by its length,
    /// all the presentation's; then `+17574`: the key queue emptied (+0710E), the prompt's box, and the editor
    /// (`+09EE5`) on the name in the record, 18 at most, Esc not ending it.
    fn name(&mut self, tick: &Tick) {
        self.creation = Creation::Name;
        // The prompt with the class's name (+26EA5: the record's class, DS:2A62's n-th), its CR made spaces, as
        // many as (10 less the name's length) times 2 less 4 (DS:110C, none below 0), and a CR; then `%s\r` and
        // a row of spaces for the editor (DS:4FBC) over it.
        let class = nth_text(CLASS_NAMES, usize::from(self.player.record.class & 0x1F));
        let mut prompt = format_texts(
            &crate::choice::text(NAME_PROMPT),
            std::slice::from_ref(&class),
        );
        let length = class.len() as i16;
        let pad = if length == 10 {
            0
        } else {
            ((10 - length) * 2 - 4).max(0)
        };
        if pad > 0 {
            prompt.pop();
            prompt.extend(std::iter::repeat_n(b' ', pad as usize));
            prompt.push(b'\r');
        }
        let text = format_texts(&crate::choice::text(NAME_FORMAT), &[prompt]);
        // +17574: the box drawn (`text_box`, flags 7: kept under, centred; padding 0Ah) in DS:1026's font, the
        // creation's tiles and colour; the dissolve to the buffer (+16937).
        self.drawn.push(Drawn::TextBox {
            text,
            flags: 7,
            clip: crate::interface::SCREEN_CLIP,
            padding: 0x0A,
            font: LIST_FONT,
            tiles: PARCHMENT,
            colour: COLOUR,
            current: false,
        });
        self.dissolve();
        self.drawn.extend([
            Drawn::Copied,
            // +09EE9: the editor's box kept, its text drawn, the buffer copied.
            Drawn::EditorBox {
                at: NAME_AT,
                size: (NAME_MOST * 15 + 5, NAME_ROWS),
                font: LIST_FONT,
                colour: COLOUR,
            },
        ]);
        editor::empty_key_queue(tick);
        let width = NAME_MOST * 15;
        self.box_kept(tick, "name_prompt_box");
        let editor = editor::Editor::new(self.name_buffer(NAME_MOST), NAME_AT, (width + 5, NAME_ROWS), NAME_MOST, false);
        self.drawn.push(Drawn::Text {
            text: editor.text().to_vec(),
            cursor: editor.cursor,
            copied: true,
        });
        editor::empty_key_queue(tick);
        self.naming.running = Some(editor::Running {
            editor,
            ..editor::Running::default()
        });
    }

    /// The record's name (+9 on) as an editor's buffer for `most` characters and its zero: its first two bytes the
    /// type's `damage_low`, `damage_high`, the rest the carried block's.
    pub(crate) fn name_buffer(&self, most: u16) -> Vec<u8> {
        let mut buffer = vec![0u8; usize::from(most) + 1];
        buffer[0] = self.player.record.damage_low;
        buffer[1] = self.player.record.damage_high;
        for (i, b) in buffer.iter_mut().enumerate().skip(2) {
            *b = self.saved.engine_byte(NAME + i);
        }
        buffer
    }

    /// The editor's buffer is the record's from +9: its first two bytes the type's `damage_low`, `damage_high`,
    /// all of it the carried block's.
    pub(crate) fn write_name(&mut self, editor: &editor::Editor) {
        let b = &editor.buffer;
        self.player.record.damage_low = b.first().copied().unwrap_or(0);
        self.player.record.damage_high = b.get(1).copied().unwrap_or(0);
        for (i, &byte) in b.iter().enumerate() {
            self.saved.set_engine_byte(NAME + i, byte);
        }
    }

    /// `+140D1`: the gender's title copied to DS:1044, the pointer off, the font DS:1026's, and its choice box.
    fn gender(&mut self, tick: &Tick) {
        self.naming.running = None;
        self.creation = Creation::Gender;
        let _ = self.open_choice(tick, &gender_box());
    }
}

impl Arena {
    /// `+14102`: the palette black (+16EF2), the buffer cleared and copied; the map (`tamriel.mnu`, DS:3EE6) and
    /// `noexit.img` (DS:3EC4) drawn into DS:902E's segment, the map's palette (+056C8 with 84h: not drawn); `top.dfa`
    /// played (+17498: the map scrolled in); then its rounds (`race_prompt`).
    fn race(&mut self, tick: &Tick) {
        let (map, noexit) = map_pictures();
        self.drawn.extend([
            Drawn::Darkened,
            Drawn::Cleared,
            Drawn::Copied,
            Drawn::Picture(map.clone(), 0x84),
        ]);
        let scroll = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x3F16, 13));
        // +17541: the page drawn whole into the buffer (`+05998`, in `map_scrolled`) and the buffer copied.
        self.drawn.extend([Drawn::MapScroll { scroll, map, over: noexit }, Drawn::Copied]);
        self.race_prompt(tick);
    }

    /// `+14177`: the prompt (3276:362A with the name and the class's) in a message box (`+1730C`: kept, drawn with
    /// flags 4007h and padding 5 in DS:1026's font, the dissolve and the copy; its wait; taken off, the dissolve, the
    /// copy); the buffer cleared; then `region_screen` with the provinces (`+3159C`, `button_flags` | 2 meanwhile):
    /// its set-up (`+31A24`) draws the map from its file (`+05828`, no palette), its call (`+1422C`: `noexit.img`
    /// with 50h, copied) and copies the buffer.
    fn race_prompt(&mut self, tick: &Tick) {
        let name: Vec<u8> = (NAME..)
            .map(|at| self.saved.engine_byte(at))
            .take_while(|&b| b != 0)
            .take(usize::from(NAME_MOST))
            .collect();
        let class = nth_text(CLASS_NAMES, usize::from(self.player.record.class & 0x1F));
        let text = format_texts(&crate::choice::text(RACE_PROMPT), &[name, class]);
        self.texts_made(&text);
        self.boxed_message(tick, text, (LIST_FONT, PARCHMENT, COLOUR));
        let (map, noexit) = map_pictures();
        self.drawn.extend([
            Drawn::Cleared,
            Drawn::Picture(map, 0x10),
            Drawn::Picture(noexit, 0x54),
            Drawn::Copied,
        ]);
        self.creation = Creation::Race;
        self.buttons.flags |= 2;
        self.open_regions(tick, PROVINCES);
    }

    /// `+141D1`: `button_flags` & FDh; `+14F3F`: the record's +8 the race times 32 and a random number below 32
    /// (31 for the Argonians, `+16EE7`); then `+16229`'s choice box.
    fn race_chosen(&mut self, tick: &Tick) {
        self.buttons.flags &= 0xFD;
        let race = self.player.record.race;
        let below = if race == ARGONIAN { 0x1F } else { 0x20 };
        let home = (u16::from(race) * 0x20).wrapping_add(self.random.below(below)) as u8;
        self.saved.set_engine_byte(HOME, home);
        self.creation = Creation::RaceConfirm;
        let _ = self.open_choice(tick, &self.race_confirm());
    }

    /// `+16229`'s choice box, its title the confirmation (`+08D14` with the people's and the province's names).
    fn race_confirm(&self) -> ChoiceBox {
        let race = usize::from(self.player.record.race);
        let mut b = ChoiceBox::in_program(
            0x1044,
            YES_NO_LETTERS,
            YES_NO_OPTIONS,
            SCREEN_CLIP,
            PARCHMENT,
        );
        b.title = format_texts(
            &crate::choice::text(CONFIRM_TEXT),
            &[nth_text(PEOPLE_NAMES, race), nth_text(PROVINCE_NAMES, race)],
        );
        b.colour = COLOUR;
        b
    }
}

impl Arena {
    /// `+12B6F`: the attributes' screen of buttons, entered (its rounds start at the next poll).
    fn attributes_screen(&mut self) {
        self.creation = Creation::Attributes;
        self.creating.entered = true;
        self.buttons.screens.clear();
        self.enter(crate::buttons::Screen::Attributes);
    }

    /// `+14610`: `button_flags` & FBh, and whether they are kept, in a choice box.
    fn keep_attributes(&mut self, tick: &Tick) {
        self.buttons.flags &= 0xFB;
        self.creation = Creation::Keep;
        let _ = self.open_choice(tick, &keep_box());
    }

    /// `+14668`: & FBh; the health its most and the record's +4Fh (`health_bonus`, the same); the attributes made
    /// 0-255 (`+12952`) and the base as they are.
    fn attributes_kept(&mut self) {
        self.buttons.flags &= 0xFB;
        let r = &mut self.player.record;
        let health = r.max_hp.wrapping_add(r.health_bonus as u16);
        (r.hp, r.max_hp) = (health, health);
        for a in &mut r.attributes {
            *a = if *a == 100 {
                0xFF
            } else {
                crate::attributes::scale_up(i16::from(*a as i8)) as u8
            };
        }
        r.base_attributes = r.attributes;
    }
}

impl Arena {
    /// `+144EE`: a class with its 20h bit (a caster) gets its spells (the record's +366h 2, +367h 3Dh, +368h 3Eh:
    /// carried).
    fn class_spells(&mut self) {
        if self.player.record.class & 0x20 != 0 {
            self.player.record.spells = 2;
            self.saved.set_engine_byte(RECORD_SPELLS, 2);
            self.saved.set_engine_byte(RECORD_SPELLS + 1, 0x3D);
            self.saved.set_engine_byte(RECORD_SPELLS + 2, 0x3E);
            self.spells.known.resize(0xA2, 0);
            self.spells.known[..2].copy_from_slice(&[0x3D, 0x3E]);
            // The record's copy of the same bytes, as the guild's and the Spellmaker's writes keep it.
            self.player.record.spell_list.0[..2].copy_from_slice(&[0x3D, 0x3E]);
        }
    }

    /// `+14505`: DS:12BA 1, a message box (3276:3824), the faces read (`+146EF`), `button_flags` & FBh; then the
    /// first face (DS:129A 0) and its screen.
    fn begin_face(&mut self, tick: &Tick) {
        // A message box (3276:3824) in DS:102C's font, the screen's tiles and DS:9288 FEh.
        let text = crate::choice::text(FACE_TEXT);
        let look = (
            crate::sheet_page::FONT,
            crate::interface::MARBLE2,
            crate::sheet_page::COLOUR,
        );
        self.boxed_message(tick, text, look);
        self.buttons.flags &= 0xFB;
        self.creating.face = 0;
        self.face_screen(tick);
    }

    /// `+14544`: the face drawn, the buttons let go (`+17761`), DS:1298 0, and the screen of buttons (3276:5E90).
    fn face_screen(&mut self, tick: &Tick) {
        // +14544: the pointer off, the head's place put back (+145D6), the face (+05828), the shirt again
        // (+13DC6), the pointer drawn and the buffer copied.
        let figure = self.figure();
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::HeadPutBack,
            Drawn::Face(figure.faces, self.creating.face),
            Drawn::Picture(figure.shirt, 4),
            Drawn::PointerPoll(self.mouse.x, self.mouse.y),
        ]);
        self.buttons_let_go(tick);
        self.creating.face_done = false;
        self.creation = Creation::Face;
        self.creating.entered = true;
        self.buttons.screens.clear();
        self.enter(crate::buttons::Screen::Face);
    }

    /// `+1458C`: not Done, the next face (after the tenth, the first) and the screen again; Done, the record's +6Bh
    /// the face, DS:0FD4 the race's tens and the face (| 80h for a woman), both carried; then `+13DD8`'s end.
    fn face_chosen(&mut self, tick: &Tick) {
        if !self.creating.face_done {
            self.creating.face = if self.creating.face == 9 {
                0
            } else {
                self.creating.face + 1
            };
            self.face_screen(tick);
            return;
        }
        let face = self.creating.face;
        self.saved.set_engine_byte(RECORD_FACE, face);
        let mut portrait = self.player.record.race.wrapping_mul(10).wrapping_add(face);
        if self.saved.engine_byte(GENDER) != 0 {
            portrait |= 0x80;
        }
        self.saved.set_engine_byte(PORTRAIT, portrait);
        self.creation_end(tick);
    }

    /// `+13EBB`: `player_state` & ~10h, the pointer off (the presentation's), the palette black, the music stopped,
    /// DS:12BA 0, the record's flags | 4000h and its experience 700; the figure written away again (`+12ECF`:
    /// `input_flags` | 200h); then the main menu's `+0113E` on (the intro's cinematic).
    fn creation_end(&mut self, tick: &Tick) {
        // +13ECD: the palette black (+16EF6), the music let go (+2FE28).
        self.drawn.push(Drawn::Darkened);
        self.music_driver.stop_song(tick);
        self.player.state &= !0x10;
        let r = &mut self.player.record;
        r.flags |= 0x4000;
        r.experience = 700;
        self.movement.input_flags |= 0x200;
        self.start_new_game(tick);
    }
}

/// `+14610`'s choice box: its title (3276:3A43, copied by `+08D14`), letters (DS:3F9C), options (DS:3F9F), of
/// DS:103A's tiles (3 by 3, DS:3AF6's: the screen's).
pub(crate) fn keep_box() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(
        0x1044,
        KEEP_LETTERS,
        KEEP_OPTIONS,
        SCREEN_CLIP,
        crate::interface::MARBLE2,
    );
    b.title = crate::choice::text(KEEP_TITLE);
    // DS:9288 as the attributes' screen left it (`+14407`: FEh).
    b.colour = crate::sheet_page::COLOUR;
    b
}

/// `+17498`: the provinces' map scrolled in, 214 steps from -15 (`y`, DX) on, none waiting for anything: `scroll`'s
/// frame (the steps' count & 15) drawn at its x and `y` (`+05526`: its header's +4 set, colour 0 left out, in the
/// screen's clip) into the buffer; with `y` above 0 the page's next row copied under it (`+07702` from DS:902E's page,
/// SI and DI going on: rows 0 to `y` - 1 shown); then the buffer's rows copied to the screen (`+094EE`) from row `y` - 1
/// through the rows' table (DS:A6A0): above the screen its words before (zeros, and at `y` 0 DS:A69E's E000h, the page
/// frame's segment: rows far below), as many as the scroll shows (`y` + 17) and at `y` 0 -200 (its bytes' low word:
/// 1536); from 1 to B7h as many as DS:1030 holds (the map's page, 1Fh, where 11h was meant: rows under the scroll the
/// buffer and the screen hold alike, which changes nothing); from B8h `y` - 200 (a count past the screen, its offsets
/// going round 64K). Each step's screen is a picture between ticks for less than a refresh: the loop doesn't wait, and
/// which of them the display showed is its pace's (`rrc compare` finds those among the original's; played, they pass).
/// Then the page whole into the buffer (`+05998`: 320 × 200, its rows under the map cleared).
pub(crate) fn map_scrolled(
    buffer: &mut [u8],
    frame: &mut rrc_runtime::present::Frame,
    page: &[u8],
    scroll: &[u8],
    pictures: &mut Vec<rrc_runtime::present::Shown>,
) {
    const WIDTH: usize = 320;
    /// DS:1030 (the map's EMS page) as the character's creation has it.
    const MAP_PAGE: i16 = 0x1F;
    let word = |at: usize| {
        i16::from_le_bytes([scroll.get(at).copied().unwrap_or(0), scroll.get(at + 1).copied().unwrap_or(0)])
    };
    let (x, width, height) = (word(2), word(6) as u16, word(8) as u16);
    let mut row = 0usize;
    for step in 0..0xD6u16 {
        let y = (step as i16).wrapping_sub(15);
        if let Some(pixels) = crate::view::dfa_frame(scroll, step & 15) {
            crate::interface::raw_picture(buffer, &pixels, (x, y), (width, height));
        }
        if y > 0 {
            let at = row * WIDTH;
            if let (Some(to), Some(from)) = (buffer.get_mut(at..at + WIDTH), page.get(at..at + WIDTH)) {
                to.copy_from_slice(from);
            }
            row += 1;
        }
        let (start, rows) = match y {
            0 => (-1, -200),
            y if y < 0 => (y - 1, y + 17),
            y if y < 0xB8 => (y - 1, MAP_PAGE),
            y => (y - 1, y - 200),
        };
        let offset: u16 = match start {
            -1 => crate::new_game::PAGE_FRAME,
            s if s < 0 => 0,
            s => (s as u16).wrapping_mul(WIDTH as u16),
        };
        let bytes = (rows as u16).wrapping_mul(WIDTH as u16) & !3;
        for i in 0..bytes {
            let at = usize::from(offset.wrapping_add(i));
            if let (Some(to), Some(&from)) = (frame.pixels.get_mut(at), buffer.get(at)) {
                *to = from;
            }
        }
        // Nothing paced the original's (+17498): each step its two copies, 40 to 57 thousand instructions by the display's
        // refreshes in `cell`'s recording, 46 in the middle (Rrecreate D278).
        pictures.push(rrc_runtime::present::Shown::step(frame.clone(), 46_000));
    }
    let n = buffer.len().min(page.len());
    buffer[..n].copy_from_slice(&page[..n]);
}

/// `+14A31`: a journey's days, each the next of the first 11 pictures of the horse (`horse`, a DFA) drawn into the
/// buffer at its header's place (`+05526`, colour 0 left out) and the buffer copied, before the next day's minutes. Nothing
/// is waited for: a picture stays while the next day is worked out.
pub(crate) fn journey_shown(
    buffer: &mut [u8],
    frame: &mut rrc_runtime::present::Frame,
    horse: &[u8],
    days: u16,
    pictures: &mut Vec<rrc_runtime::present::Shown>,
) {
    /// What a day took the original, in instructions (8.6 refreshes at 8 million a second, `questpalace`'s and
    /// `questgates`' recordings; Rrecreate D278).
    const DAY: u64 = 983_000;
    let word =
        |at: usize| i16::from_le_bytes([horse.get(at).copied().unwrap_or(0), horse.get(at + 1).copied().unwrap_or(0)]);
    for day in 0..days {
        if let Some(pixels) = crate::view::dfa_frame(horse, day % 0x0B) {
            crate::interface::raw_picture(buffer, &pixels, (word(2), word(4)), (word(6) as u16, word(8) as u16));
        }
        let n = buffer.len().min(frame.pixels.len());
        frame.pixels[..n].copy_from_slice(&buffer[..n]);
        pictures.push(rrc_runtime::present::Shown::step(frame.clone(), DAY));
    }
}

/// The provinces' map and what is drawn over it (DS:3EE6, DS:3EC4).
fn map_pictures() -> (String, String) {
    let program = rrc_runtime::original::program();
    (
        crate::texts::name(program.bytes(DS + 0x3EE6, 13)),
        crate::texts::name(program.bytes(DS + 0x3EC4, 13)),
    )
}

/// `+16EC5`: the n-th of the texts one after another (each to its NUL) from `at`.
pub(crate) fn nth_text(at: u32, n: usize) -> Vec<u8> {
    let bytes = rrc_runtime::original::program().bytes(at, 0x400);
    bytes.split(|&b| b == 0).nth(n).unwrap_or(&[]).to_vec()
}

/// `+08D14` (sprintf) with `%s` alone: each the next text.
pub(crate) fn format_texts(format: &[u8], texts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut texts = texts.iter();
    let mut i = 0;
    while i < format.len() {
        if format[i] == b'%' && format.get(i + 1) == Some(&b's') {
            out.extend_from_slice(texts.next().map_or(&[][..], Vec::as_slice));
            i += 2;
        } else {
            out.push(format[i]);
            i += 1;
        }
    }
    out
}

fn running_wait(naming: &Naming) -> editor::Wait {
    naming
        .running
        .as_ref()
        .map_or(editor::Wait::Key, |r| r.wait)
}

/// `+140D1`'s choice box, of the creation's tiles.
fn gender_box() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(
        0x1044,
        GENDER_LETTERS,
        GENDER_OPTIONS,
        SCREEN_CLIP,
        PARCHMENT,
    );
    b.title = crate::choice::text(GENDER_TITLE);
    b.colour = COLOUR;
    b
}

/// The list's rows: its font's first byte.
fn list_row() -> u8 {
    crate::interface::Font::named(LIST_FONT).byte(0)
}

/// `+201F2` with a weapon's kind (BL; not FFh, which picks one at random: not ported) and level 0 (AL): its
/// level then 20, which the kind's (DS:22E6) is at most for the three kinds `+1401C` asks; and `+20971`, its 19
/// bytes: the kind, its weight (+1), hands (+3) and damage (+4, +5); its condition and its most (+6, +8: the
/// weight's high byte times 100, or 50 for 80h, 25 for 40h, `+20C52`); its price (+0Ah: the table's times 3 / 4, at
/// least 1); the flags 44h (+0Eh); not magic (DS:13F4 0): no effect (+0Fh 0) and no material (+10h FFh).
pub(crate) fn new_weapon(kind: u8) -> [u8; ITEM_SIZE] {
    let program = rrc_runtime::original::program();
    let k = u32::from(kind);
    let byte = |at: u32| program.bytes(at, 1)[0];
    let weight = program.u16s(WEAPON_WEIGHTS + 2 * k, 1)[0];
    let condition: u16 = match weight {
        0x80 => 50,
        0x40 => 25,
        w => (w >> 8).wrapping_mul(100),
    };
    let price = ((u32::from(byte(WEAPON_PRICES + k)) * 3) >> 2).max(1);
    let mut item = [0u8; ITEM_SIZE];
    item[0] = kind;
    item[1..3].copy_from_slice(&weight.to_le_bytes());
    item[3] = byte(WEAPON_HANDS + k);
    item[4] = byte(WEAPON_DAMAGE + 2 * k);
    item[5] = byte(WEAPON_DAMAGE + 2 * k + 1);
    item[6..8].copy_from_slice(&condition.to_le_bytes());
    item[8..10].copy_from_slice(&condition.to_le_bytes());
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0x0E] = NEW_ITEM_FLAGS;
    item[0x10] = 0xFF;
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_is_chosen_in_a_choice_box() {
        let b = class_how();
        assert_eq!(b.title, b"How do you wish\rto select your class?\r");
        assert_eq!(b.letters, b"GS");
        assert_eq!(b.options, [b"Generate\r".to_vec(), b"Select\r".to_vec()]);
    }

    #[test]
    fn a_question_is_found_by_its_number_and_its_answers_kinds_read() {
        let mut text = b"1. One:\n a) x (5v) \n b) y (5l) \n c) z (5c) \n2. Two:\n a) p (5l) \n b) q (5v) \n c) r (5c) \n".to_vec();
        let q = question_in(&mut text, 2).expect("the second question");
        assert_eq!(q.kinds, [2, 0, 1]);
        let lines: Vec<&[u8]> = q.lines.iter().map(Vec::as_slice).collect();
        assert_eq!(lines, [&b""[..], b" Two:", b" a) p      ", b" b) q      ", b" c) r      ", b""]);
        // The marks stay blanked in the text, and the byte the NUL took (past the file's end) is put back.
        assert!(!text[40..].contains(&b'('));
        assert_eq!(text.last(), Some(&0));
        assert_eq!(c_number(b"12. x"), 12);
        assert_eq!(c_number(b"-3"), 0xFFFD);
    }
}
