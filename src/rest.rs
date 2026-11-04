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
//! boxes' and the status line's drawing are the presentation's (not drawn yet).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::clicks::message_box;
use crate::editor::{self, Edited, Editor};
use crate::interface::{Font, TextBox};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// CAMP OPTIONS (DS:4934), its letters (DS:4945, "CU") and its options' texts (DS:4948, near pointers to a 0).
const CAMP_TITLE: u32 = DS + 0x4934;
const CAMP_LETTERS: u32 = DS + 0x4945;
const CAMP_OPTIONS: u32 = DS + 0x4948;
/// The choice box's font (DS:1026's: the start-up's first, DS:3A7C) and its boxes' padding (+11B87's 5).
const CHOICE_FONT: u32 = 0x3F47C;
const CHOICE_PADDING: u16 = 5;
/// Its flags (+15C57's 4006h, `+324BA` or-ing 9 and clearing 4 once it has centred the boxes down).
const CHOICE_FLAGS: u16 = 0x400B;
/// The clip the rest draws in (`clip_rect`, its bottom 92h from `rest`, +15B92).
const REST_CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The mouse's bounds' size a choice box leaves (+11BC2: 135h by C8h from 0, 0).
const SCREEN_BOUNDS: (u16, u16) = (0x135, 0xC8);
/// The hours' buffer (DS:4980; the question's text after it, DS:4984), its box's place and size, its most.
const HOURS_BUFFER: u32 = DS + 0x4980;
const HOURS_AT: (u16, u16) = (0xFC, 0x44);
const HOURS_BOX: (u16, u16) = (20, 12);
const HOURS_MOST: u16 = 3;
/// DS:21FD: a room's recovery bonus, signed, by `rest_room`.
const ROOM_BONUS: u32 = DS + 0x21FD;
/// The quests (DS:0E6E, 4 of 34h) and the vision's bytes (DS:0F76 shown once, 0F77 the staff's pieces found,
/// 0F7A shown now): the player's block, which the port carries.
const VISION_DUE: usize = 0x0F76;
const STAFF_PIECES: usize = 0x0F77;
const VISION_SHOWN: usize = 0x0F7A;
/// The mouse's read in update_mouse, where the late reads say when the original's waits ended.
const MOUSE_READ: &str = "ACD.EXE+09017";
const KEY_ESC: usize = 0x01;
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
    wait: Wait,
    /// The hours' editor, and how it ended while it waits for Enter to be let go.
    editor: Option<Editor>,
    ended: Option<Edited>,
}

/// Where the rest's screens wait: the choice box's poll, then the editor's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Wait {
    #[default]
    Choice,
    Key,
    KeyRelease,
    EnterRelease,
}

impl Wait {
    fn sync(self) -> &'static str {
        match self {
            Wait::Choice => "choice_wait",
            Wait::Key => "key",
            Wait::KeyRelease => "key_release",
            Wait::EnterRelease => "enter_release",
        }
    }
}

const WAITS: usize = 4;

/// What a poll of a wait did.
enum Polled {
    Again,
    To(Wait),
    Ended,
}

/// A choice box's answer: an option's index, or none (cancelled).
type Choice = Option<usize>;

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
        // Enemies active ("...Enemies are nearby!!!"), then a boat ("You can't camp here.", as the rest).
        let refused = if self.counts.enemies != 0 || self.flags.world2 & 0x10 != 0 {
            true
        } else if self.flags.world2 & 0x200 != 0 {
            false
        } else if self.flags.world & 4 != 0 {
            true
        } else if self.level.location_kind != TOWN {
            false
        } else {
            match self.saved.engine_byte(0x0D48) {
                0x0B | 8 => false,
                TAVERN => {
                    unported("resting in a tavern: its own check (ACD.EXE+1D324)");
                    return false;
                }
                _ => self.games.loaded_80 == 0,
            }
        };
        if refused {
            // +25612 (the text's font and colour: the presentation's), then `message_box` with DS:5CD2 or DS:5CF8.
            message_box(&mut self.mouse, &mut self.movement, tick);
        }
        !refused
    }

    /// `rest` (+15B8E): the fatigue rest aims for (+15C78), and CAMP OPTIONS in a choice box. True when it waits.
    fn rest(&mut self, tick: &Tick) -> bool {
        let r = &self.player.record;
        self.resting.fatigue_most = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
        self.resting.hours = 0;
        // `choice_box` (+11B4E): while a button is down, update_mouse; the key queue emptied (+0710E); the box
        // drawn (+324BA: the presentation's), then its poll.
        if !self.camp_release(tick, 3) {
            return false;
        }
        editor::empty_key_queue(tick);
        // +324BA: the boxes drawn (the presentation's), the mouse kept to the options' (+053AA).
        let boxes = choice_boxes();
        if let (Some(first), Some(last)) = (boxes.first(), boxes.last()) {
            let height = last[1].wrapping_add(last[3]).wrapping_sub(first[1]);
            self.mouse
                .set_bounds(tick, (first[0], first[1]), (first[2], height));
        }
        // +3264E: update_mouse and the joystick's mouse once before the poll's loop.
        self.update_mouse(tick);
        self.camp = Some(Camp::default());
        !self.run_camp(tick, Wait::Choice, true)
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
                let more =
                    tick.inputs.more_rounds() || tick.spun.is_some_and(|spun| passed[w] < spun);
                if self.reaches(wait.sync(), tick) || (polled[w] >= 2 && !more) {
                    if let Some(c) = &mut self.camp {
                        c.wait = wait;
                    }
                    return false;
                }
                passed[w] += 1;
            }
            polled[w] += 1;
            let next = match wait {
                Wait::Choice => match self.choice_poll(tick) {
                    None => Polled::Again,
                    Some(choice) => self.camp_chosen(tick, choice),
                },
                Wait::Key => self.hours_key(tick),
                Wait::KeyRelease => self.hours_key_release(tick),
                Wait::EnterRelease => self.hours_enter_release(tick),
            };
            match next {
                Polled::Again => {}
                Polled::To(to) => wait = to,
                Polled::Ended => {
                    self.camp = None;
                    return true;
                }
            }
            arrived = true;
        }
    }

    /// One poll of the choice box (`+32658`, `choice_wait`): the left button picks; the right button (its flags
    /// 4000h, from +15C57's 4006h) or Esc cancels; a key that is an option's letter (`+09D74` uppercases a to z)
    /// picks that option; else update_mouse, the joystick's mouse, the pointer and the screen (the
    /// presentation's), and again (+326A4). A pick waits for the buttons to be let go, the mouse's place kept over the
    /// wait (DS:8F92, 8F94); a click's option is then the last box whose top the mouse is at or below (none above
    /// the first). Then `choice_box`'s end: the mouse's bounds the screen's again (+11BC2), the key queue emptied
    /// (+0710E), and while Esc is down, round (+11BB6).
    fn choice_poll(&mut self, tick: &Tick) -> Option<Choice> {
        let clicked = self.movement.buttons & 1 != 0;
        let mut choice = if clicked || self.movement.buttons & 2 != 0 {
            None
        } else {
            let picked = match editor::take_key(tick) {
                Some(0x1B) => Some(None),
                Some(key) if key != 0 => {
                    let letter = if key.is_ascii_lowercase() { key - 0x20 } else { key };
                    choice_letters()
                        .iter()
                        .position(|&l| l == letter)
                        .map(Some)
                }
                _ => None,
            };
            let Some(choice) = picked else {
                self.update_mouse(tick);
                return None;
            };
            choice
        };
        let (x, y) = (self.mouse.x, self.mouse.y);
        let _ = self.camp_release(tick, 0xFF);
        (self.mouse.x, self.mouse.y) = (x, y);
        // +326EF: the whole screen's bounds (+053AA), then the click's row.
        self.mouse.set_bounds(tick, (0, 0), (0x140, 0xC8));
        if clicked {
            let below = choice_boxes().iter().filter(|b| self.mouse.y >= b[1]).count();
            choice = below.checked_sub(1);
        }
        // +11BC2: the bounds 135h wide.
        self.mouse.set_bounds(tick, (0, 0), SCREEN_BOUNDS);
        editor::empty_key_queue(tick);
        while tick.inputs.at_site("ACD.EXE+11BB6").u8_at("key_down", KEY_ESC) != 0 {
            if tick.inputs.read_out("ACD.EXE+11BB6") {
                unported("the choice box's wait for Esc, which the original left otherwise");
                break;
            }
        }
        Some(choice)
    }

    /// update_mouse and the joystick's mouse until no button of `mask` is down (no sync point: the pass waits).
    /// False when the late reads ran out first.
    fn camp_release(&mut self, tick: &Tick, mask: u8) -> bool {
        loop {
            self.update_mouse(tick);
            if self.movement.buttons & mask == 0 {
                return true;
            }
            if tick.inputs.read_out(MOUSE_READ) {
                unported("a wait for the buttons' release, which the original left otherwise");
                return false;
            }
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
                    message_box(&mut self.mouse, &mut self.movement, tick);
                    return Polled::Ended;
                }
                self.quiet();
                if self.level.location_kind == TOWN && self.saved.engine_byte(0x0D48) == TAVERN {
                    unported("resting in a tavern's room until healed (ACD.EXE+15CBF)");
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
        let editor = Editor::new(buffer, HOURS_AT, HOURS_BOX, HOURS_MOST, false);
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
        match editor.key(key) {
            Edited::Editing => Polled::To(Wait::Key),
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
    /// tavern's room, its own rest (not ported); else the hours, an hour's recovery at once (`+2917C`), the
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
        let text = self
            .camp
            .as_mut()
            .and_then(|c| c.editor.take())
            .map(|e| e.text().to_vec())
            .unwrap_or_default();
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
        if self.level.location_kind == TOWN && self.saved.engine_byte(0x0D48) == TAVERN {
            unported("resting in a tavern's room for hours (ACD.EXE+16097)");
            return Polled::Ended;
        }
        self.resting.hours = hours;
        self.resting.room = 0;
        self.recover(1);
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
            message_box(&mut self.mouse, &mut self.movement, tick);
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
        if self.level.location_kind == TOWN && self.saved.engine_byte(0x0D48) == TAVERN {
            unported("a pass of resting in a tavern's room (ACD.EXE+15EBD)");
            return;
        }
        self.resting.passes = self.resting.passes.wrapping_add(1);
        self.advance_minutes(tick, 20);
        if self.resting.passes != 3 {
            return;
        }
        self.resting.passes = 0;
        self.resting.room = 0;
        self.recover(1);
        self.resting.hours = self.resting.hours.wrapping_sub(1);
        if self.resting.hours != 0 {
            self.level.peaceful = 1;
            return;
        }
        // +06BDE: 10 retraces waited (the screen's time, not the state's).
        if self.vision_due() {
            self.vision();
        }
        message_box(&mut self.mouse, &mut self.movement, tick);
        self.rest_end();
    }

    /// `+15D70`: until healed, a pass of it: as camping's, but each third pass's hour counted up, until nothing
    /// needs rest: then the end, the vision if it is due, and "You are healed..." (a message box).
    fn rest_healed_pass(&mut self, tick: &Tick) {
        if self.level.location_kind == TOWN && self.saved.engine_byte(0x0D48) == TAVERN {
            unported("a pass of resting in a tavern's room until healed (ACD.EXE+15D7E)");
            return;
        }
        self.resting.passes = self.resting.passes.wrapping_add(1);
        self.advance_minutes(tick, 20);
        if self.resting.passes == 3 {
            self.resting.passes = 0;
            self.resting.room = 0;
            self.recover(1);
            self.resting.hours = self.resting.hours.wrapping_add(1);
            if !self.needs_rest() {
                self.rest_end();
                if self.vision_due() {
                    self.vision();
                }
                message_box(&mut self.mouse, &mut self.movement, tick);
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
        self.interface_stale = true;
        self.level.peaceful = 0;
        self.resting.hours = 0;
        self.resting.passes = 0;
    }

    /// `+15BF9`: the actors put away: no enemies in use or active, and every actor gone (flags 4000h), each enemy
    /// still about first let go (`+0269E`: its record's spell effects end, none in the port, and its flags' low
    /// byte cleared).
    fn quiet(&mut self) {
        self.counts.enemies_in_use = 0;
        self.counts.enemies = 0;
        let creatures = self.creatures.as_deref_mut().unwrap_or(&mut []);
        for (i, actor) in self.actors.iter_mut().enumerate().take(23) {
            if i >= 15 && actor.flags & 0x4000 == 0 {
                if actor.data % 1054 != 0 {
                    unported("a record not at a record's start");
                } else if let Some(c) = creatures.get_mut(usize::from(actor.data / 1054)) {
                    c.flags &= 0xFF00;
                }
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
        let room = rrc_runtime::original::program().bytes(ROOM_BONUS + u32::from(self.resting.room), 1)[0];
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
            self.interface_stale = true;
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

    /// `+1EC80`: the main quest's vision is due once (DS:0F76 clear), at level 1 or more: DS:0F76 1 and DS:0F7A 0
    /// then, and due while fewer than 8 of the staff's pieces are found (DS:0F77).
    fn vision_due(&mut self) -> bool {
        if self.saved.engine_byte(VISION_DUE) != 0 || self.player.record.level < 1 {
            return false;
        }
        self.saved.set_engine_byte(VISION_DUE, 1);
        self.saved.set_engine_byte(VISION_SHOWN, 0);
        self.saved.engine_byte(STAFF_PIECES) < 8
    }

    /// `+1ECEF`, then `+22C81` (the palette by the time of day, the presentation's): the vision shown.
    fn vision(&mut self) {
        unported("the main quest's vision as the player wakes (ACD.EXE+1ECEF)");
    }
}

/// `+324BA`'s layout: the title and options measured (`+09A0C`), their heights' sum centred down on row 100, and
/// each box (`text_box`, in whole tiles, centred across) below the one before: the options' boxes (x, y, width,
/// height).
fn choice_boxes() -> Vec<[u16; 4]> {
    let program = rrc_runtime::original::program();
    let text = |at: u32| {
        let b = program.bytes(at, 64);
        b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
    };
    let font = Font::named(CHOICE_FONT);
    let title = text(CAMP_TITLE);
    let options: Vec<Vec<u8>> = program
        .u16s(CAMP_OPTIONS, 8)
        .iter()
        .take_while(|&&p| p != 0)
        .map(|&p| text(DS + u32::from(p)))
        .collect();
    let total = std::iter::once(&title)
        .chain(&options)
        .map(|t| TextBox::measure(&font, t, CHOICE_PADDING).1)
        .fold(0u16, u16::wrapping_add);
    let title_box = TextBox::rect(
        &font,
        &title,
        (0, 0x64u16.wrapping_sub(total >> 1)),
        CHOICE_FLAGS,
        CHOICE_PADDING,
        REST_CLIP,
    );
    let mut y = title_box[1].wrapping_add(title_box[3]);
    options
        .iter()
        .map(|o| {
            let b = TextBox::rect(&font, o, (0, y), CHOICE_FLAGS, CHOICE_PADDING, REST_CLIP);
            y = b[1].wrapping_add(b[3]);
            b
        })
        .collect()
}

/// The choice box's letters (DS:4945) for its options (DS:4948's pointers, to their 0).
fn choice_letters() -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let options = program
        .u16s(CAMP_OPTIONS, 8)
        .iter()
        .take_while(|&&p| p != 0)
        .count();
    program.bytes(CAMP_LETTERS, options).to_vec()
}
