//! Rest (`rest_key`, ACD.EXE+25606: R, or the bar's eighth button). `rest_allowed` (+25625) refuses with enemies
//! active ("You can't camp. Enemies are nearby!!!", DS:5CD2), on a boat, or in a town but its inns and some places
//! ("You can't camp here.", DS:5CF8): a message box that waits for a click. Allowed, `rest` (+15B8E) asks in a choice
//! box (CAMP OPTIONS, +15C57: `choice_box` +11B4E, its poll the sync point `choice_wait`) how: C, camping a while,
//! asks the hours with the text editor (+15FFF, its waits `key`, `key_release`, `enter_release`); U, until fully
//! healed, unless nothing needs it ("You don't need to rest.", DS:4A05). Either puts the actors away (+15BF9),
//! recovers an hour at once (`+2917C`) or rests a first pass, and sets `peaceful` (DS:1013).
//!
//! The rest then runs in the world's passes (`+15F75`, from command_keys): an enemy active ends it ("There are
//! enemies nearby...", DS:49E9), a mouse button too; else each pass adds 20 minutes (whose hours' events, with
//! `peaceful` set, roll the random encounters), and every third an hour's recovery: camping counts its hours down
//! ("You wake up...", DS:49C3, at 0), until healed counts them up until health, fatigue and spell points are full
//! ("You are healed...", DS:49B1). Resting in a tavern's room (`location_kind` 4, DS:0D48 4) isn't ported. The
//! message boxes are drawn as `+1730C`'s (`boxed_message_over_view`), but the tavern's refusal, in the tiles current
//! then; the status line's text is the presentation's (`rest_shown`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::{Choice, ChoiceBox};
use crate::drawn::Drawn;
use crate::editor::{self, Edited, Editor};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// CAMP OPTIONS (DS:4934), its letters (DS:4945, "CU") and its options' texts (DS:4948, near pointers to a 0).
const CAMP_TITLE: u16 = 0x4934;
const CAMP_LETTERS: u16 = 0x4945;
const CAMP_OPTIONS: u16 = 0x4948;
/// The rest's texts (+15F99: `%u` the hours): until healed, "%u hour passed...." (DS:48E3) and "%u hours
/// passed...." (DS:48F6); camping, "%u hour remaining..." (DS:4909) and "%u hours remaining..." (DS:491E).
const HEALED_HOUR: u32 = DS + 0x48E3;
const HEALED_HOURS: u32 = DS + 0x48F6;
const AWHILE_HOUR: u32 = DS + 0x4909;
const AWHILE_HOURS: u32 = DS + 0x491E;
/// The rest's message boxes' texts: "You don't need to rest." (DS:4A05), "There are enemies nearby..." (DS:49E9),
/// "You wake up... " (DS:49C3), "You are healed..." (DS:49B1), "The innkeeper tells you your time is up." (DS:747A),
/// `rest_allowed`'s "You can't camp. Enemies are nearby!!!" (DS:5CD2) and "You can't camp here." (DS:5CF8).
const NO_NEED: u32 = DS + 0x4A05;
const ENEMIES: u32 = DS + 0x49E9;
const WAKE_UP: u32 = DS + 0x49C3;
const HEALED: u32 = DS + 0x49B1;
const TIME_UP: u32 = DS + 0x747A;
const CANT_CAMP_ENEMIES: u32 = DS + 0x5CD2;
const CANT_CAMP_HERE: u32 = DS + 0x5CF8;
/// "You must first rent a room." (DS:74DF), the tavern's refusal.
const MUST_RENT: u32 = DS + 0x74DF;

/// `+15C2E`'s look for a message box: the caller's font (DS:1026's, `choice::FONT`, or DS:102C's), DS:1036's tiles
/// (marble), colour 60h; `+25612`'s too.
fn marble(font: u32) -> (u32, crate::interface::Tiles, u8) {
    (font, crate::interface::MARBLE, 0x60)
}

/// `+15F99`'s text: its format (`+08D14`) with the hours for `%u`.
fn hours_text(format: u32, hours: u16) -> Vec<u8> {
    let format = crate::choice::text(format);
    let at = format.windows(2).position(|w| w == b"%u").unwrap_or(format.len());
    let mut text = format[..at].to_vec();
    text.extend(hours.to_string().bytes());
    text.extend_from_slice(format.get(at + 2..).unwrap_or(&[]));
    text
}

/// The clip the rest draws in (`clip_rect`, its bottom 92h from `rest`, +15B92).
const REST_CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The hours' buffer (DS:4980; the question's text after it, DS:4984), its box's place and size, its most.
const HOURS_BUFFER: u32 = DS + 0x4980;
const HOURS_AT: (u16, u16) = (0xFC, 0x44);
const HOURS_BOX: (u16, u16) = (20, 12);
const HOURS_MOST: u16 = 3;
/// The question (DS:4984) in its text box (`text_box`, flags 7: kept under, centred; padding 0Ah), in DS:102C's
/// font, DS:1036's tiles, colour 60h (DS:9288).
const HOURS_QUESTION: u32 = DS + 0x4984;
const HOURS_COLOUR: u8 = 0x60;
/// The room's question (DS:7444), its letters (DS:72EA, "YN") and its options' texts (DS:72ED).
const ROOM_QUESTION: u32 = DS + 0x7444;
const ROOM_LETTERS: u16 = 0x72EA;
const ROOM_OPTIONS: u16 = 0x72ED;
/// DS:21FD: a room's recovery bonus, signed, by `rest_room`.
const ROOM_BONUS: u32 = DS + 0x21FD;
/// The quests (DS:0E6E, 4 of 34h) and the vision's bytes (DS:0F76 shown once, 0F77 the staff's pieces found,
/// 0F7A shown now): the player's block, which the port carries.
const VISION_DUE: usize = 0x0F76;
/// Where a vision comes at a room's rest's end (`vision`'s `site`): the rest until healed, the asked hours'.
const AFTER_HEALED: u8 = 2;
const AFTER_ASKED: u8 = 3;
const STAFF_PIECES: usize = 0x0F77;
const VISION_SHOWN: usize = 0x0F7A;
/// The vision's song (DS:809A, `vision.xmi`).
const VISION_SONG: u16 = 0x809A;
/// DS:8090 and DS:80A5: Jagar Tharn's taunt's FLC and its song (`vision.xmi` again).
const TAUNT_FLC: &str = "JAGAR.FLC";
const TAUNT_SONG: u16 = 0x80A5;
/// The taunt's template: 570h + the staff's pieces found − 1.
const TAUNT_TEMPLATE: u16 = 0x570;
const KEY_RIGHT: usize = 0x4D;
const KEY_LEFT: usize = 0x4B;
const KEY_ENTER: usize = 0x1C;
/// The key queue's keys that the editor's key wait makes nothing: 83h to 8Eh.
const NO_KEYS: std::ops::RangeInclusive<u8> = 0x83..=0x8E;
/// The town's location kind, and its place that is a tavern (DS:0D48 4).
const TOWN: u8 = 4;
const TAVERN: u8 = 4;

/// Rest's state between passes (`rest_fatigue_most`, `rest_hours`, `rest_mode`, `rest_passes`, `rest_room`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Resting {
    pub fatigue_most: u16,
    pub hours: u16,
    /// 1 camping a while, 0 until healed.
    pub mode: u8,
    /// The passes into the hour: at 3 an hour passes.
    pub passes: u8,
    pub room: u8,
}

/// The rest's screens while they are open: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Camp {
    pub wait: Wait,
    /// The hours' editor, and how it ended while it waits for Enter to be let go.
    pub editor: Option<Editor>,
    pub ended: Option<Edited>,
    /// The hours a tavern's room's question offers (`+1DAE8`), while it waits.
    #[serde(default)]
    pub offered: Option<u16>,
    /// `clip_rect`'s bottom as `rest` found it (+15B8E pushes it, +15BB4 and +15BF0 pop it as it returns).
    #[serde(default)]
    pub kept_bottom: u16,
}

/// Where the rest's screens wait: the choice box's poll, then the editor's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    #[default]
    Choice,
    Key,
    KeyRelease,
    EnterRelease,
    /// A tavern's room's question: rest the hours it has left? (`+1DB4B` or `+1D829`: `choice_box`).
    RoomQuestion,
}

impl Wait {
    fn sync(self) -> &'static str {
        match self {
            Wait::Choice => "choice_wait",
            Wait::Key => "key",
            Wait::KeyRelease => "key_release",
            Wait::EnterRelease => "enter_release",
            Wait::RoomQuestion => "choice_wait",
        }
    }
}

const WAITS: usize = 5;

/// What a poll of a wait did.
enum Polled {
    Again,
    To(Wait),
    Ended,
}

impl Arena {
    /// `rest_key` (+25606): `rest_allowed`, then `rest`. True when a screen of it waits (the pass stops there).
    pub(crate) fn rest_key(&mut self, tick: &Tick) -> bool {
        if !self.rest_allowed(tick) {
            return false;
        }
        self.rest(tick)
    }

    /// `rest_allowed` (+25625): false, after its message box, where the player can't rest.
    fn rest_allowed(&mut self, tick: &Tick) -> bool {
        /// Where the rest is refused: `+25672`'s text, `+2567D`'s, or the tavern's (`+1D324`).
        enum Refused {
            Enemies,
            Here,
            Tavern,
        }
        let refused = if self.counts.enemies != 0 {
            Some(Refused::Enemies)
        } else if self.flags.world2 & 0x10 != 0 {
            // A boat: "You can't camp here.", as the rest.
            Some(Refused::Here)
        } else if self.flags.world2 & 0x200 != 0 {
            None
        } else if self.flags.world & 4 != 0 {
            Some(Refused::Here)
        } else if self.level.location_kind != TOWN {
            None
        } else {
            match self.town.building {
                0x0B | 8 => None,
                // +1D324: the room's file read (+1D98C); none, or no hours left in it, "You must first rent a room."
                // (DS:74DF).
                TAVERN => {
                    self.room_file_read();
                    (!(self.loot_kind != 0 && self.room.hours != 0)).then_some(Refused::Tavern)
                }
                _ => (self.games.loaded_80 == 0).then_some(Refused::Here),
            }
        };
        let text = match refused {
            None => return true,
            Some(Refused::Enemies) => CANT_CAMP_ENEMIES,
            Some(Refused::Here) => CANT_CAMP_HERE,
            Some(Refused::Tavern) => {
                // +1D333: DS:1026's font and 60h, in the tiles current then (DS:B038, which `+1D324` doesn't set: the
                // presentation's `box_tiles`, kaeltavern's tick 672 marble's).
                let look = (crate::choice::FONT, crate::interface::CURRENT_TILES, 0x60);
                self.boxed_message_over_view(tick, crate::choice::text(MUST_RENT), look);
                return false;
            }
        };
        // +25612 (DS:1026's font, 60h, marble), then `message_box` (+1730C, centred on the clip).
        self.boxed_message_over_view(tick, crate::choice::text(text), marble(crate::choice::FONT));
        false
    }

    /// `rest` (+15B8E): the clip's bottom the rest's while it runs, the fatigue rest aims for (+15C78), and CAMP
    /// OPTIONS in a choice box. True when it waits.
    fn rest(&mut self, tick: &Tick) -> bool {
        // +15B8E: `clip_rect`'s bottom kept, and 92h until `rest` returns (a message box in a room's rest, which runs
        // within it, centres on it); a camp's passes after it run with the bottom put back.
        let kept_bottom = self.clip[3];
        self.clip[3] = REST_CLIP[3];
        let r = &self.player.record;
        self.resting.fatigue_most = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
        self.resting.hours = 0;
        // CAMP OPTIONS (+15C57) in `choice_box`, to its poll.
        if !self.open_choice(tick, &camp_box()) {
            self.clip[3] = kept_bottom;
            return false;
        }
        self.camp = Some(Camp { kept_bottom, ..Camp::default() });
        !self.run_camp(tick, Wait::Choice, true)
    }

    /// The sync point of the rest's screens' wait.
    pub(crate) fn camp_waits_at(&self) -> &'static str {
        self.camp.as_ref().map_or("choice_wait", |c| c.wait.sync())
    }

    /// A tick at one of the rest's waits. True when its screens closed.
    pub(crate) fn camp_tick(&mut self, tick: &Tick) -> bool {
        let Some(wait) = self.camp.as_ref().map(|c| c.wait) else {
            unported("a wait in the rest's screens the port didn't open (a transplant into it)");
            return false;
        };
        self.run_camp(tick, wait, false)
    }

    /// From a wait on (as `saving::run_saving`): reached in the pass (`arrived`), it is the next tick if the hit
    /// counts; else polled, and on. True when the screens ended.
    fn run_camp(&mut self, tick: &Tick, mut wait: Wait, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = ([0u64; WAITS], [0u64; WAITS]);
        loop {
            let w = wait as usize;
            if arrived {
                if self.arrives(wait.sync(), tick, polled[w], passed[w]) {
                    if let Some(c) = &mut self.camp {
                        c.wait = wait;
                    }
                    return false;
                }
                passed[w] += 1;
            }
            polled[w] += 1;
            let next = match wait {
                Wait::Choice => match self.choice_poll(tick, &camp_box()) {
                    None => Polled::Again,
                    Some(choice) => self.camp_chosen(tick, choice),
                },
                Wait::Key => self.hours_key(tick),
                Wait::KeyRelease => self.hours_key_release(tick),
                Wait::EnterRelease => self.hours_enter_release(tick),
                Wait::RoomQuestion => {
                    let offered = self.camp.as_ref().and_then(|c| c.offered).unwrap_or(0);
                    match self.choice_poll(tick, &room_question(offered)) {
                        None => Polled::Again,
                        Some(choice) => self.room_question_answered(tick, choice, offered),
                    }
                }
            };
            match next {
                Polled::Again => {}
                Polled::To(to) => wait = to,
                Polled::Ended => {
                    // +15BB4, +15BF0: the clip's bottom put back as `rest` returns.
                    if let Some(c) = self.camp.take() {
                        self.clip[3] = c.kept_bottom;
                    }
                    return true;
                }
            }
            arrived = true;
        }
    }

    /// `rest` after CAMP OPTIONS: none, its end; camping a while (C), the actors put away, `rest_mode` 1, and the
    /// hours asked; until healed (U), an hour counted, `rest_mode` 0, and unless nothing needs rest ("You don't
    /// need to rest.", a message box), the actors put away and a first pass of it (+15D70).
    fn camp_chosen(&mut self, tick: &Tick, choice: Choice) -> Polled {
        match choice {
            None => Polled::Ended,
            Some(0) => {
                self.quiet();
                self.resting.mode = 1;
                self.ask_hours(tick)
            }
            Some(_) => {
                self.resting.hours = self.resting.hours.wrapping_add(1);
                self.resting.mode = 0;
                if !self.rest_needed() {
                    // +15BC3: "You don't need to rest." in +15C2E's look of DS:1026's font, +1730C.
                    self.boxed_message_over_view(tick, crate::choice::text(NO_NEED), marble(crate::choice::FONT));
                    return Polled::Ended;
                }
                self.quiet();
                if self.level.location_kind == TOWN && self.town.building == TAVERN {
                    self.room_rest(tick, None);
                    return Polled::Ended;
                }
                self.level.peaceful = 1;
                self.rest_healed_pass(tick);
                Polled::Ended
            }
        }
    }

    /// `+15FFF`: the hours' buffer emptied (DS:4980's four bytes), and the question (+16140): the key queue
    /// emptied, its box drawn, and the text editor in it (3 characters at most; Esc empties the text).
    fn ask_hours(&mut self, tick: &Tick) -> Polled {
        let mut buffer = rrc_runtime::original::program()
            .bytes(HOURS_BUFFER, 16)
            .to_vec();
        buffer[..4].fill(0);
        editor::empty_key_queue(tick);
        self.box_kept(tick, "rest_prompt_box");
        let editor = Editor::new(buffer, HOURS_AT, HOURS_BOX, HOURS_MOST, false);
        // +16162: the question's box into the buffer; +09EE9: the editor's box kept, its text drawn, the buffer
        // copied.
        self.drawn.extend([
            Drawn::TextBox {
                text: crate::choice::text(HOURS_QUESTION),
                flags: 7,
                clip: REST_CLIP,
                padding: 0x0A,
                font: crate::interface::MENU_FONT,
                tiles: crate::interface::MARBLE,
                colour: HOURS_COLOUR,
                current: false,
            },
            Drawn::EditorBox {
                at: HOURS_AT,
                size: HOURS_BOX,
                font: crate::interface::MENU_FONT,
                colour: HOURS_COLOUR,
            },
            Drawn::Text {
                text: editor.text().to_vec(),
                cursor: editor.cursor,
                copied: true,
            },
        ]);
        editor::empty_key_queue(tick);
        if let Some(c) = &mut self.camp {
            c.editor = Some(editor);
            c.ended = None;
        }
        Polled::To(Wait::Key)
    }

    /// The editor's key wait (`+0A172`, as the save screen's): the right button waits for its release; a key, or
    /// the arrows' states, edits the text; Enter or Esc end it.
    fn hours_key(&mut self, tick: &Tick) -> Polled {
        self.update_mouse(tick);
        if self.movement.buttons & 2 != 0 {
            return Polled::To(Wait::KeyRelease);
        }
        // +0A0D9, +0A18F: the cursor's blink and the buffer copied, one poll more.
        match self.drawn.last_mut() {
            Some(Drawn::Polls(n)) => *n += 1,
            _ => self.drawn.push(Drawn::Polls(1)),
        }
        let key = match editor::take_key(tick) {
            Some(0) | None => {
                let down =
                    |site: &str, key: usize| tick.inputs.at_site(site).u8_at("key_down", key) != 0;
                if down("ACD.EXE+0A199", KEY_RIGHT) {
                    1
                } else if down("ACD.EXE+0A1A0", KEY_LEFT) {
                    0xFF
                } else {
                    return Polled::Again;
                }
            }
            Some(k) if NO_KEYS.contains(&k) => 0,
            Some(k) => k,
        };
        let Some(camp) = self.camp.as_mut() else {
            return Polled::Ended;
        };
        let Some(editor) = camp.editor.as_mut() else {
            return Polled::Ended;
        };
        let cursor = editor.cursor;
        let edited = editor.key(key);
        if matches!(key, 0x01 | 0xFF) && editor.cursor != cursor {
            self.drawn.push(Drawn::Arrow);
        }
        match edited {
            // +0A0AE, +0946A: the text drawn again over its box, the buffer copied.
            Edited::Editing => {
                self.drawn.push(Drawn::Text {
                    text: editor.text().to_vec(),
                    cursor: editor.cursor,
                    copied: true,
                });
                Polled::To(Wait::Key)
            }
            ended => {
                camp.ended = Some(ended);
                Polled::To(Wait::EnterRelease)
            }
        }
    }

    /// `+0A17E`: while the right button is down, update_mouse; let go, the editor ends as Enter ends it.
    fn hours_key_release(&mut self, tick: &Tick) -> Polled {
        self.update_mouse(tick);
        if self.movement.buttons & 2 != 0 {
            return Polled::Again;
        }
        if let Some(c) = &mut self.camp {
            c.ended = Some(Edited::Done);
        }
        Polled::To(Wait::EnterRelease)
    }

    /// `+0A096`: while Enter is down, round again; let go, the key queue emptied, and back in `+15FFF`: no text,
    /// the rest's end; not all digits (`+1619C`), the question again; its number (`+052B6`) 0, the end; in a
    /// tavern's room, its own rest (`room_hours_asked`); else the hours, an hour's recovery at once (`+2917C`), the
    /// status line's message (+15F99: the presentation's) and `peaceful`.
    fn hours_enter_release(&mut self, tick: &Tick) -> Polled {
        if tick
            .inputs
            .at_site("ACD.EXE+0A096")
            .u8_at("key_down", KEY_ENTER)
            != 0
        {
            return Polled::Again;
        }
        editor::empty_key_queue(tick);
        let (text, cursor) = self
            .camp
            .as_mut()
            .and_then(|c| c.editor.take())
            .map(|e| (e.text().to_vec(), e.cursor))
            .unwrap_or_default();
        // The text drawn over its box once more (`+0A0AE`), not copied; the question's box taken off (+16191) and
        // the buffer copied (+16196).
        self.drawn.extend([
            Drawn::Text {
                text: text.clone(),
                cursor,
                copied: false,
            },
            Drawn::TextBoxEnd,
            Drawn::Copied,
        ]);
        if text.is_empty() {
            self.rest_end();
            return Polled::Ended;
        }
        if !text.iter().all(u8::is_ascii_digit) {
            return self.ask_hours(tick);
        }
        let hours = text.iter().fold(0u16, |n, &d| {
            n.wrapping_mul(10).wrapping_add(u16::from(d - b'0'))
        });
        if hours == 0 {
            self.rest_end();
            return Polled::Ended;
        }
        if self.level.location_kind == TOWN && self.town.building == TAVERN {
            return self.room_hours_asked(tick, hours);
        }
        self.resting.hours = hours;
        self.resting.room = 0;
        self.recover(1);
        // +1607C: the hours left drawn.
        let format = if hours == 1 { AWHILE_HOUR } else { AWHILE_HOURS };
        self.hours_shown(format, hours);
        self.level.peaceful = 1;
        Polled::Ended
    }

    /// `+15F75`, command_keys' (after `+03F7E`): while `peaceful`, the rest's pass. `+15FD7` ends it with an enemy
    /// active (its message box) or a mouse button down.
    pub(crate) fn rest_pass(&mut self, tick: &Tick) {
        if self.level.peaceful == 0 {
            return;
        }
        if self.counts.enemies != 0 {
            // +15FDF: "There are enemies nearby..." in +15C2E's look of DS:1026's font, +1730C.
            self.boxed_message_over_view(tick, crate::choice::text(ENEMIES), marble(crate::choice::FONT));
            self.rest_end();
            return;
        }
        if self.movement.buttons != 0 {
            self.rest_end();
            return;
        }
        if self.resting.mode == 1 {
            self.rest_awhile_pass(tick);
        } else {
            self.rest_healed_pass(tick);
        }
    }

    /// `+15EAF`: camping, a pass of it: the status line's message (+15F99), 20 minutes; each third pass an hour's
    /// recovery and the hours one less; at none, the vision if it is due, "You wake up..." and the end.
    fn rest_awhile_pass(&mut self, tick: &Tick) {
        if self.level.location_kind == TOWN && self.town.building == TAVERN {
            // +15EBD: three passes, then the hours passed in the status line (+15E6F) and "You wake up..." (DS:49C3).
            self.resting.passes = self.resting.passes.wrapping_add(1);
            if self.resting.passes != 3 {
                self.level.peaceful = 1;
                return;
            }
            self.room_hours_shown();
            self.boxed_message_over_view(tick, crate::choice::text(WAKE_UP), marble(crate::choice::FONT));
            self.level.peaceful = 0;
            self.resting.passes = 0;
            return;
        }
        self.resting.passes = self.resting.passes.wrapping_add(1);
        // +15EEC: the hours left drawn (the pass's third draws them again before they are one less: the same).
        let format = if self.resting.hours == 1 { AWHILE_HOUR } else { AWHILE_HOURS };
        self.hours_shown(format, self.resting.hours);
        let _ = self.advance_minutes(tick, 20);
        if self.resting.passes != 3 {
            return;
        }
        self.resting.passes = 0;
        self.resting.room = 0;
        self.recover(1);
        // +15F2D: the hours drawn again.
        self.hours_shown(format, self.resting.hours);
        self.resting.hours = self.resting.hours.wrapping_sub(1);
        if self.resting.hours != 0 {
            self.level.peaceful = 1;
            return;
        }
        // +06BDE: 10 retraces waited (the screen's time, not the state's).
        self.retraces(10);
        if self.vision_due() {
            if !self.vision(tick, 0) {
                return;
            }
            self.vision_sky();
        }
        // +15F5B: "You wake up... " in +15C2E's look of DS:1026's font, +1730C.
        self.boxed_message_over_view(tick, crate::choice::text(WAKE_UP), marble(crate::choice::FONT));
        self.rest_end();
    }

    /// `+15D70`: until healed, a pass of it: as camping's, but each third pass's hour counted up, until nothing
    /// needs rest: then the end, the vision if it is due, and "You are healed..." (a message box).
    fn rest_healed_pass(&mut self, tick: &Tick) {
        if self.level.location_kind == TOWN && self.town.building == TAVERN {
            // +15D7E: three passes, then healed ("You are healed...", DS:49B1) or the room's time up (DS:747A, its
            // hours 0), and the end.
            self.resting.passes = self.resting.passes.wrapping_add(1);
            if self.resting.passes != 3 {
                self.level.peaceful = 1;
                return;
            }
            self.room_hours_shown();
            // +15D92: +15C2E's look of DS:1026's font; the time up's text in DS:102C's (+15D9D).
            let (text, font) = if self.rest_needed() {
                self.room.hours = 0;
                (TIME_UP, crate::sheet_page::FONT)
            } else {
                (HEALED, crate::choice::FONT)
            };
            self.boxed_message_over_view(tick, crate::choice::text(text), marble(font));
            self.level.peaceful = 0;
            self.resting.passes = 0;
            return;
        }
        self.resting.passes = self.resting.passes.wrapping_add(1);
        // +15DC6: the hours passed drawn (the pass's third draws them again before they are one more: the same).
        let format = if self.resting.hours == 1 { HEALED_HOUR } else { HEALED_HOURS };
        self.hours_shown(format, self.resting.hours);
        let _ = self.advance_minutes(tick, 20);
        if self.resting.passes == 3 {
            self.resting.passes = 0;
            self.resting.room = 0;
            self.recover(1);
            // +15E09: the hours drawn again.
            self.hours_shown(format, self.resting.hours);
            self.resting.hours = self.resting.hours.wrapping_add(1);
            if !self.needs_rest() {
                self.rest_end();
                if self.vision_due() {
                    if !self.vision(tick, 1) {
                        return;
                    }
                    self.vision_sky();
                }
                // +15E56: "You are healed..." in +15C2E's look of DS:1026's font, +1730C.
                self.boxed_message_over_view(tick, crate::choice::text(HEALED), marble(crate::choice::FONT));
                self.level.peaceful = 0;
                return;
            }
        }
        self.level.peaceful = 1;
    }

    /// `+15C85`: whether the player needs rest; if not, `peaceful` and `rest_passes` 0.
    fn rest_needed(&mut self) -> bool {
        if self.needs_rest() {
            return true;
        }
        self.level.peaceful = 0;
        self.resting.passes = 0;
        false
    }

    /// Fatigue 60 or more short of `rest_fatigue_most`, health short of its most, or a caster's spell points short
    /// of theirs (`player_record`+5 with bit 20h, but 23h).
    fn needs_rest(&self) -> bool {
        let r = &self.player.record;
        r.stamina.wrapping_add(60) < self.resting.fatigue_most
            || r.hp < r.max_hp
            || (r.class & 0x20 != 0 && r.class != 0x23 && r.magic < r.max_magic)
    }

    /// `+15C41`: the rest ended: the interface drawn again (DS:0D39 | 80h), `peaceful`, the hours and the passes 0.
    fn rest_end(&mut self) {
        self.interface.stale = true;
        self.level.peaceful = 0;
        self.resting.hours = 0;
        self.resting.passes = 0;
    }

    /// `+15BF9`: the actors put away: no enemies in use or active, and every actor gone (flags 4000h), each enemy
    /// still about first let go (`+0269E`: its record's spell effects end, and its flags' low byte cleared).
    fn quiet(&mut self) {
        self.counts.enemies_in_use = 0;
        self.counts.enemies = 0;
        let creatures = self.creatures.as_deref_mut().unwrap_or(&mut []);
        for (i, actor) in self.actors.iter_mut().enumerate().take(23) {
            if i >= 15
                && actor.flags & 0x4000 == 0
                && crate::creatures::released(creatures, &mut self.saved.enemies, &mut self.spells.status, actor.data)
            {
                self.interface.stale = true;
            }
            actor.flags |= 0x4000;
        }
    }

    /// `+2917C`: `hours` of recovery. The attributes back toward their base (`+2927E`), then health by its most,
    /// the hours, and the endurance's bonus (`player_record`+53h) times 5 plus 60 (and 20 for class 24h), per
    /// mille, with a room's bonus (DS:21FD by `rest_room`; class 0Fh adds the endurance's bonus too) times the
    /// hours, at least 1; at a tenth of its most or below, the interface drawn again. Fatigue by its most and the
    /// hours per mille times the endurance's bonus times 5 plus 70; a caster's spell points by an eighth of their
    /// most an hour. Each to its most; the products' high words dropped where the original's 16-bit `mul` drops
    /// them.
    pub(crate) fn recover(&mut self, hours: u16) {
        self.restore_attributes();
        let r = &mut self.player.record;
        // DS:A888 and DS:A886 (words other routines use too) hold the bonus and the hours, DS:12D0 the fatigue's most.
        let bonus: u16 = if r.class == 0x24 { 0x14 } else { 0 };
        let hb = r.health_bonus as u16;
        let factor = hb.wrapping_mul(5).wrapping_add(0x3C).wrapping_add(bonus);
        let mut cx = ((u32::from(r.max_hp.wrapping_mul(hours)) * u32::from(factor)) / 1000) as u16;
        let mut ax: u16 = if r.class == 0x0F && r.health_bonus > 0 {
            r.health_bonus as u16
        } else {
            0
        };
        let room =
            rrc_runtime::original::program().bytes(ROOM_BONUS + u32::from(self.resting.room), 1)[0];
        ax = ax.wrapping_add(room as i8 as i16 as u16);
        cx = cx.wrapping_add(ax.wrapping_mul(hours));
        if cx as i16 <= 0 {
            cx = 1;
        }
        cx = cx.wrapping_add(r.hp);
        if cx as i16 > r.max_hp as i16 {
            cx = r.max_hp;
        }
        r.hp = cx;
        if r.hp <= r.max_hp / 10 {
            self.interface.stale = true;
        }
        let most = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
        let per = ((u32::from(most) * u32::from(hours)) / 1000) as u16;
        let gain = per.wrapping_mul(hb.wrapping_mul(5).wrapping_add(0x46));
        r.stamina = r.stamina.wrapping_add(gain).min(most);
        if r.class & 0x20 != 0 && r.class != 0x23 && r.magic < r.max_magic {
            let gain = r.max_magic.wrapping_mul(hours) >> 3;
            r.magic = r.magic.wrapping_add(gain).min(r.max_magic);
        }
    }

    /// `+2927E`: each attribute below its base gains the endurance's tenth, to its base at most (past 255, its
    /// base); then the record's numbers again (`record_derive`, +14F5D).
    fn restore_attributes(&mut self) {
        let r = &mut self.player.record;
        let gain = r.attributes[5] / 10;
        for i in 0..8 {
            let base = r.base_attributes[i];
            if r.attributes[i] >= base {
                continue;
            }
            r.attributes[i] = match r.attributes[i].checked_add(gain) {
                Some(a) if a <= base => a,
                _ => base,
            };
        }
        crate::items::derive(r);
    }

    /// `+16097`'s check (`+1D7C4`, `rest_mode` 1: DS:12C4 the hours asked, `+1DAE8`): the room's minutes left (its end,
    /// DS:12CA, less the game's); none or fewer than 60 (the whole hours tested before the rest rounds them up), the
    /// room's time up: DS:12BC and DS:12BE 0, "The innkeeper tells you your time is up." (DS:747A, +15C2E's look of
    /// DS:102C's font) in a message box, DS:1019 0; then `+16134`. Else the hours left by it, a part rounded up: asked
    /// within them and the room's hours (DS:1019), the rest of the asked hours; within them but past the room's hours,
    /// the question with the room's hours (`+1D805`: only DS:1026's font made current); past them, the question with
    /// the fewer of those and the room's hours (`+1DB23`: +15C2E's look of DS:1026's font, DS:9288 60h). Its answer
    /// waits (`choice_wait`).
    fn room_hours_asked(&mut self, tick: &Tick, asked: u16) -> Polled {
        let left = self.room.end.wrapping_sub(self.clock.minutes) as i32;
        let whole = if left < 0 { 0 } else { left as u32 / 0x3C };
        if whole == 0 {
            // +1DB58: DS:12BC and DS:12BE 0, "Your room time is up" (DS:747A).
            self.loot_kind = 0;
            self.room.rented = false;
            // +1DB62: +15C2E's look of DS:102C's font, +1730C.
            self.boxed_message_over_view(tick, crate::choice::text(TIME_UP), marble(crate::sheet_page::FONT));
            self.room.hours = 0;
            // +16134: DS:0D39 | 80h, the view's rectangle cleared (`+04EFD`).
            self.interface.stale = true;
            self.view_cleared();
            return Polled::Ended;
        }
        let by_time = (whole + u32::from(left as u32 % 0x3C != 0)) as u16;
        let offered = if asked <= by_time {
            if asked <= self.room.hours {
                self.room_rest(tick, Some(asked));
                return Polled::Ended;
            }
            self.room.hours
        } else {
            by_time.min(self.room.hours)
        };
        if !self.open_choice(tick, &room_question(offered)) {
            return Polled::Ended;
        }
        if let Some(c) = &mut self.camp {
            c.offered = Some(offered);
        }
        Polled::To(Wait::RoomQuestion)
    }

    /// The room's question answered (`+11B4E`'s 0, Yes): the rest of the hours offered (DS:12C4 them, `+1D7D3`); else
    /// none: `+16134`, DS:0D39 | 80h and the view's rectangle cleared (`+04EFD`).
    fn room_question_answered(&mut self, tick: &Tick, choice: Choice, offered: u16) -> Polled {
        if let Some(c) = &mut self.camp {
            c.offered = None;
        }
        if choice == Some(0) {
            self.room_rest(tick, Some(offered));
        } else {
            self.interface.stale = true;
            self.view_cleared();
        }
        Polled::Ended
    }

    /// Resting in a tavern's room (`+15CBF` until healed, `+16097` for `asked` hours, `room_hours_asked`'s): the hours,
    /// until healed all left (DS:1019), else the asked ones; each 60 minutes (`+0142D`), an hour's recovery
    /// (`+2917C`), the hours passed one more (DS:1016) and the room's one less, an enemy active ending it; until
    /// healed, healed ends it; the room's file is written (`+1D3D1`). Then the vision if due, and the player put on a
    /// bed (`+23A2C`: a TARG cell drawn); `peaceful` 1, `rest_mode` 0 or 1; the passes end it. An enemy active
    /// (`+1612B`, `+15D64`) ends it with `peaceful` 0 and no bed; until healed, the room's file isn't written then
    /// (quirk `room_rest_woken_unsaved`).
    fn room_rest(&mut self, tick: &Tick, asked: Option<u16>) {
        let count = asked.unwrap_or(self.room.hours);
        // +160A0: for asked hours `peaceful` 1 before the hours (the minutes' events read it); until healed (+15BE2)
        // it stays as it was.
        if asked.is_some() {
            self.level.peaceful = 1;
        }
        self.resting.hours = 0;
        let mut enemies = false;
        for _ in 0..count {
            let _ = self.advance_minutes(tick, 0x3C);
            if asked.is_none() {
                self.resting.hours = self.resting.hours.wrapping_add(1);
            }
            // +160BC (+15CE6): the recovery by DS:13C8, not set first as the other rests set it: the last list's row
            // (quirk room_rest_bonus_last_list; fixed, the room had, Double's nothing where only its file is known).
            let row = self.resting.room;
            if !rrc_runtime::keeps("room_rest_bonus_last_list") {
                self.resting.room = self.room.bed.filter(|b| b.0 == self.room.end).map_or(1, |b| b.1);
            }
            self.recover(1);
            self.resting.room = row;
            if asked.is_some() {
                self.room.hours = self.room.hours.wrapping_sub(1);
            }
            if self.counts.enemies != 0 {
                enemies = true;
                break;
            }
            if asked.is_some() {
                self.resting.hours = self.resting.hours.wrapping_add(1);
            } else {
                self.room.hours = self.room.hours.wrapping_sub(1);
                if !self.rest_needed() {
                    break;
                }
            }
        }
        // +15D05: until healed, the room's file written with the hours left (`+1D3D1`) as the hours end; woken
        // (+15D64), not. Asked hours write it at their end (+16131).
        if asked.is_none() && (!enemies || !rrc_runtime::keeps("room_rest_woken_unsaved")) {
            self.room_file_written();
        }
        if enemies {
            // +1612B, +15D64: `peaceful` 0; +16134 (+15D6A): DS:0D39 | 80h; for asked hours (+16131) the room's file
            // written and the view's rectangle cleared (`+04EFD`).
            self.level.peaceful = 0;
            self.interface.stale = true;
            if asked.is_some() {
                self.room_file_written();
                self.view_cleared();
            }
            return;
        }
        // +15D08, +160D7: with `active_enemies` 0 (as the hours left it), the vision if it is due.
        let vision = self.vision_due();
        if vision {
            self.bed_drawn();
            if !self.vision(tick, if asked.is_some() { AFTER_ASKED } else { AFTER_HEALED }) {
                return;
            }
        } else {
            // +16101 (+15D3B): the palette faded to black and the screen cleared (+16EF2), the view's rectangle cleared
            // (+04EFD), the bed, the buffer cleared (+09426, the hours' rest's), the palette as the place's (+25866:
            // DS:1304's file) and the buffer copied.
            let palette = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x1304, 13));
            self.drawn.extend([Drawn::Darkened, Drawn::Cleared]);
            self.bed_drawn();
            self.drawn.extend([Drawn::Cleared, Drawn::Palette(palette), Drawn::Copied]);
        }
        self.room_rested(asked.is_some(), vision);
    }

    /// A room's rest's end (`+160F5`, `+15D26`), the vision shown or not: `peaceful` 1, the mode, the interface.
    fn room_rested(&mut self, asked: bool, vision: bool) {
        self.level.peaceful = 1;
        self.resting.mode = u8::from(asked);
        self.interface.stale = true;
        if asked {
            // +16131: the room's file written, DS:0D39 | 80h and the view's rectangle cleared (`+04EFD`), the vision's
            // or not.
            self.room_file_written();
            self.view_cleared();
        } else if vision {
            // +15D30: after the vision, DS:0D39 | 80h and the view's rectangle cleared.
            self.view_cleared();
        }
    }

    /// `+15F99` or `+15E83`: the hours in the status line, their text made in DS:1044.
    fn hours_shown(&mut self, format: u32, hours: u16) {
        let text = hours_text(format, hours);
        self.texts_made(&text);
        self.rest_shown = Some(text);
    }

    /// `+15E6F`: the hours passed (DS:1016) in the status line (DS:48E3 or 48F6, at A0h, 14h).
    fn room_hours_shown(&mut self) {
        let format = if self.resting.hours == 1 { HEALED_HOUR } else { HEALED_HOURS };
        self.hours_shown(format, self.resting.hours);
        // +15EA9: the buffer copied to the screen (+09466), the hours' text with the pass's view, before the box.
        self.drawn.push(crate::drawn::Drawn::RestShown);
    }

    /// `+23A2C`: with targets (the level's TARG cells), one drawn: the player's place and `moved_position` its middle.
    fn bed_drawn(&mut self) {
        let count = u16::from(self.level.target_count);
        if count == 0 {
            return;
        }
        let r = usize::from(self.random.range(0, count));
        let cell = self.level.targets.get(r).copied().unwrap_or(0);
        let (x, y) = ((cell & 0xFF) << 7 | 0x40, (cell >> 8) << 7 | 0x40);
        (self.moved.x, self.moved.y) = (x, y);
        (self.player.position.x, self.player.position.y) = (x, y);
    }

    /// `+1EC80`: the main quest's vision is due once (DS:0F76 clear), at level 1 or more: DS:0F76 1 and DS:0F7A 0
    /// then, and due while fewer than 8 of the staff's pieces are found (DS:0F77).
    fn vision_due(&mut self) -> bool {
        if self.quest_byte(VISION_DUE) != 0 || self.player.record.level < 1 {
            return false;
        }
        self.set_quest_byte(VISION_DUE, 1);
        self.set_quest_byte(VISION_SHOWN, 0);
        self.quest_byte(STAFF_PIECES) < 8
    }

    /// `+1ECEF` (DS:0F76 set, DS:0F7A clear): the level written away (`+0A611`, back by `+0A6B5` after it: within the
    /// pass, the presentation's); at level 1 (`vision_first_part`) the first vision, `chaosvsn.flc` (DS:4E16) with
    /// template 5DCh (`+1ED99`) and the palette black; then `vision.flc` (DS:8085) with 50Eh + the staff's pieces
    /// found (DS:0F77), both to `vision.xmi` (DS:809A). True when it ended in the pass; played live it goes on as each
    /// cinematic ends, and the rest's end at its `site` after it (`vision_done`).
    fn vision(&mut self, tick: &Tick, site: u8) -> bool {
        if self.quest_byte(VISION_DUE) == 0 || self.quest_byte(VISION_SHOWN) != 0 {
            return true;
        }
        // +1ED05 (+0A611): the map's block let go (the port keeps the map itself).
        self.map_let_go();
        if matches!(site, AFTER_HEALED | AFTER_ASKED) {
            // A room's screen as its boxes left it, which stays while the vision is begun (roomvision: 84 refreshes).
            self.drawn.push(Drawn::Held);
        }
        tick.inputs.worked_for(crate::cinematic::BEGUN);
        if self.vision_first_part() {
            let after = crate::cinematic::After::Vision { first: true, site };
            if !self.cinematic_of("CHAOSVSN.FLC", 0x5DC, VISION_SONG, tick, after) {
                return false;
            }
            self.cinematic_first = self.cinematic.take();
        }
        self.vision_second(tick, site)
    }

    /// Whether the vision shows its first part, `chaosvsn.flc` (`+1ED0A`): at level 1 (the player's level byte);
    /// quirk `first_vision_part_level_one` fixed, at the first vision (no staff pieces found, DS:0F77).
    fn vision_first_part(&self) -> bool {
        if rrc_runtime::keeps("first_vision_part_level_one") {
            self.player.record.level == 1
        } else {
            self.quest_byte(STAFF_PIECES) == 0
        }
    }

    /// The vision's `vision.flc` (`+1ED3E`). True when it ended in the pass. At level 1, after the first's: the palette
    /// faded to black and the buffer cleared (`+1ED36`'s `+16EF2`: the fade is over the first's last frame, the screen of
    /// a live play; ended in the pass, `Screen::shows` fades it and the buffer alone is cleared here). `+1ED9D` keeps the screen as it begins (`+0A69E`), which the level's
    /// return reads back: black after the first, else the pass's view and the rest's text.
    pub(crate) fn vision_second(&mut self, tick: &Tick, site: u8) -> bool {
        if self.vision_first_part() {
            if crate::story::recorded(tick) {
                self.drawn.push(Drawn::Cleared);
            } else {
                self.drawn.push(Drawn::Darkened);
                tick.inputs.worked_for(crate::cinematic::BEGUN_AGAIN);
            }
        }
        self.drawn.push(Drawn::KeepScreen);
        let key = 0x50E + u16::from(self.quest_byte(STAFF_PIECES));
        let after = crate::cinematic::After::Vision { first: false, site };
        if !self.cinematic_of("VISION.FLC", key, VISION_SONG, tick, after) {
            return false;
        }
        self.vision_ended();
        true
    }

    /// `+1F25C`, before an encounter's creatures while `player_state` & 8000h (a piece of the staff found since):
    /// with pieces found (DS:0F77), `clip_rect`'s bottom C7h meanwhile (put back, as `+1ED9D` puts its own), the level
    /// written away (`+0A611`), Jagar Tharn's taunt (`jagar.flc`, template 570h + the pieces − 1, to `vision.xmi`:
    /// `+1ED9D`, which keeps the screen as it begins), the level back (`+0A6B5`: `taunt_ended`). None without a piece
    /// (nothing shown); Some(true) when it showed and ended in the pass; Some(false) when it plays live (`after`
    /// goes on as it ends).
    pub(crate) fn taunt(&mut self, tick: &Tick, after: crate::cinematic::After) -> Option<bool> {
        let pieces = self.quest_byte(STAFF_PIECES);
        if pieces == 0 {
            return None;
        }
        self.map_let_go();
        self.drawn.push(Drawn::KeepScreen);
        tick.inputs.worked_for(crate::cinematic::BEGUN);
        let key = TAUNT_TEMPLATE + u16::from(pieces) - 1;
        if !self.cinematic_of(TAUNT_FLC, key, TAUNT_SONG, tick, after) {
            return Some(false);
        }
        self.taunt_ended();
        Some(true)
    }

    /// `+1F294` (`+0A6B5`): the level back: the map's block allocated again, the palette black, the screen kept read
    /// back (`+0A7A0`) and copied (`+0946A`), the palette faded back to the one kept (`+05E3E`).
    pub(crate) fn taunt_ended(&mut self) {
        self.map_block(true);
        self.drawn.extend([Drawn::Black, Drawn::ScreenBack, Drawn::Copied, Drawn::PaletteBack]);
    }

    /// `+1ED5F` on: DS:C994 1, the level back (`+0A6B5`: the palette black, the screen kept read back, `+0A7A0`, and
    /// copied, `+0946A`; with C994 the palette not faded back), the place's palette (`+25866`: DS:1304's file), the
    /// clip (the presentation's), the interface drawn again, DS:0F7A and DS:0F76 1.
    pub(crate) fn vision_ended(&mut self) {
        let palette = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x1304, 13));
        self.drawn.extend([Drawn::Black, Drawn::ScreenBack, Drawn::Copied, Drawn::Palette(palette)]);
        // +1ED7C: the screen's clip (+09A98), left so.
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.interface.stale = true;
        self.set_quest_byte(VISION_SHOWN, 1);
        self.set_quest_byte(VISION_DUE, 1);
        // +0A6B5's +0A72E: the map's block allocated again (the port kept the map itself).
        self.map_block(true);
    }

    /// After the vision at a camp's or a healed rest's end (`+15F50`, `+15E4B`): the sky's step FFFFh and `+22C81`,
    /// its colours set again (not after a room's, `+160F5`).
    fn vision_sky(&mut self) {
        self.town.sky_step = 0xFFFF;
        self.sky_step();
    }

    /// Played live, the rest's end after the vision, at the site it was due: camping's (the message box, the rest's
    /// end), the healed rest's (the message box, peaceful 0), a room's (`room_rested`).
    pub(crate) fn vision_done(&mut self, tick: &Tick, site: u8) {
        match site {
            0 => {
                self.vision_sky();
                self.boxed_message_over_view(tick, crate::choice::text(WAKE_UP), marble(crate::choice::FONT));
                self.rest_end();
            }
            1 => {
                self.vision_sky();
                self.boxed_message_over_view(tick, crate::choice::text(HEALED), marble(crate::choice::FONT));
                self.level.peaceful = 0;
            }
            site => self.room_rested(site == AFTER_ASKED, true),
        }
    }
}

/// CAMP OPTIONS' choice box (+15C57), in the rest's clip, of DS:1036's tiles (marble.cif's, +15C5F).
/// The room's question (`+1DB23`, `+1D805`): "You only have %d remaining hours. Rest this long?" (DS:7444, `+08D14`
/// into DS:1044) with Y and N (DS:72EA, DS:72ED), in DS:1026's font, marble, colour 60h (the hours' question's, or
/// +15C2E's).
fn room_question(hours: u16) -> ChoiceBox {
    let mut b =
        ChoiceBox::in_program(crate::choice::TEXTS, ROOM_LETTERS, ROOM_OPTIONS, REST_CLIP, crate::interface::MARBLE);
    b.title = crate::status::sprintf(&crate::choice::text(ROOM_QUESTION), &[crate::status::Arg::D(hours as i16)]);
    b.colour = 0x60;
    b
}

fn camp_box() -> ChoiceBox {
    ChoiceBox::in_program(
        CAMP_TITLE,
        CAMP_LETTERS,
        CAMP_OPTIONS,
        REST_CLIP,
        crate::interface::MARBLE,
    )
}
