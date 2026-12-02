//! The character's creation (`+13DD8`, from the main menu's Start New Game). Its start: the creation's music
//! (`+2FA0F` with DS:3ECF), DS:12BA 1, `input_flags` & FDFFh, `player_state` | 10h, DS:1299 0, `game_minutes` 0;
//! the player's record cleared (DS:01A4, 41Eh bytes), and DS:0F76 (0Bh), DS:0E6E (A4h, the quests) and the D0h
//! after those (its SI is set to DS:0DCA, but the clear goes on from DI: DS:0F12 to 0FE1); `+1EC67` (DS:0AB2 FFh,
//! DS:0FDD to 0FEF 0, DS:0FE4 FFh), DS:0FD4 to 0FDD FFh, the keys empty (C5h each); a font (DS:3EF2) and a
//! picture (DS:3AE0) loaded (the presentation's). Then its screens: how the class is chosen (`+13EF9`), ...

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::drawn::Drawn;
use crate::editor;
use crate::listbox::Spec;
use crate::regions::PROVINCES;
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

/// Where the creation waits: the port's own, unmapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Creation {
    /// `+13EF9`'s choice box: how the class is chosen (Generate, Select).
    #[default]
    ClassHow,
    /// `+13FB8`'s list box: the class.
    ClassList,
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

/// The attributes' bonus points (DS:129C), whether they were rolled before (DS:1299), the one picked (DS:1296) and
/// its arrows' place (their button's y, and DS:1297 their middle): the port's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Making {
    pub bonus: u8,
    pub rolled: bool,
    pub picked: u8,
    pub arrows_y: u16,
    pub arrows_middle: u8,
    /// The attributes' screen entered, its rounds not begun.
    pub entered: bool,
    /// The face shown (DS:129A), and Done pressed (DS:1298).
    pub face: u8,
    pub face_done: bool,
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
                    Some(Some(0)) => {
                        unported("the class from the ten questions (ACD.EXE+13F4A)");
                        return;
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
                        self.set_location(u16::from(self.saved.engine_byte(HOME)));
                        // +13E8F: the story; +13E97: the palette black (+16EF6), the figure (+12ECF), the attributes.
                        self.race_story(tick);
                        self.drawn.push(Drawn::Darkened);
                        self.begin_attributes(tick);
                        self.attributes_screen();
                    }
                    Some(_) => self.race_prompt(tick),
                },
                Creation::Attributes => {
                    // Its rounds from the poll (a screen just entered: from its start).
                    let entered = std::mem::take(&mut self.creating.entered);
                    if self.run_buttons(tick, !entered) {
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
            Creation::ClassHow | Creation::Gender | Creation::RaceConfirm | Creation::Keep => {
                "choice_wait"
            }
            Creation::Race => "region_wait",
            Creation::Attributes | Creation::Face => "button_wait",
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
        // +13FB8: the pointer off, the picture into the buffer (+17619 with 0), the buffer copied.
        self.drawn
            .extend([Drawn::PointerOff, Drawn::Picture(picture, 4), Drawn::Copied]);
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
        self.list.font = LIST_FONT;
        self.list.colours = [0xFD, 0xFD, 0xF9, 0xF2, 0xF5];
        self.open_list(tick, CLASS_LIST, CLASS_COUNT, list_row());
    }

    /// The list's end: `+17074` puts `button_flags` back (0), and a row at or past the count (a byte's compare)
    /// becomes the last; `+13FB8`: the class its place's (DS:2AEE), the record's +5 (`+13EF9`); and `+1401C`.
    fn class_chosen(&mut self, chosen: u16) {
        // +17074's end: the buffer put back; +13EF9: the pointer off, the picture into the buffer, the buffer
        // copied.
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(START_PICTURE, 13));
        self.drawn.extend([
            Drawn::PutBackBuffer,
            Drawn::PointerOff,
            Drawn::Picture(picture, 4),
            Drawn::Copied,
        ]);
        self.buttons.flags = 0;
        let mut chosen = chosen;
        if chosen as u8 >= CLASS_COUNT as u8 {
            chosen = (chosen & 0xFF00) | (CLASS_COUNT - 1);
        }
        let class = rrc_runtime::original::program().bytes(CLASSES + u32::from(chosen), 1)[0];
        self.player.record.class = class;
        self.class_weapon(class & 0x1F);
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
        let mut buffer = vec![0u8; usize::from(NAME_MOST) + 1];
        buffer[0] = self.player.record.damage_low;
        buffer[1] = self.player.record.damage_high;
        for (i, b) in buffer.iter_mut().enumerate().skip(2) {
            *b = self.saved.engine_byte(NAME + i);
        }
        let width = NAME_MOST * 15;
        let editor = editor::Editor::new(buffer, NAME_AT, (width + 5, NAME_ROWS), NAME_MOST, false);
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

    /// The editor's buffer is the record's from +9: its first two bytes the type's `damage_low`, `damage_high`,
    /// all of it the carried block's.
    fn write_name(&mut self, editor: &editor::Editor) {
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
        self.music_driver.stop_song();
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
        pictures.push(rrc_runtime::present::Shown { frame: frame.clone(), refreshes: 0 });
    }
    let n = buffer.len().min(page.len());
    buffer[..n].copy_from_slice(&page[..n]);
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
}
