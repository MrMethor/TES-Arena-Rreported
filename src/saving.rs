//! The save screen (`save_screen`, ACD.EXE+25FD2), from the game menu's SAVE GAME (`+25A37`, which closes the
//! menu after it). It waits for the button that chose it to be let go (`save_release`), lists the slots
//! (`+266E8`: `loadsave.img`, NAMES.DAT's names) and waits for a click on one (`wait_for_click`, `click`) and for
//! it to be let go (`slot_release`), then edits the slot's name in its row with the text editor (`editor.rs`: its
//! waits `key`, `key_release`, `enter_release`). Esc in the editor starts the screen again; Enter saves: "Kindly
//! waiteth", the slot's files (`+24055` on), and the game menu closes.
//!
//! The load screen (`load_screen`, ACD.EXE+26212, from LOAD GAME, `+25A3E`) shares the slot list: it waits for
//! the button to be let go (`load_release`), lists the slots, and loads the one clicked: its files copied to the
//! running game's, read into the state (`+0A9A6`, `+2631B`), the level set up as one entered (`[CD42]`,
//! `Arena::level_entered`), and the game menu closes.
//!
//! Each wait is a gated sync point (Rrecreate D48): a pass that reaches one ends there when the hit counts
//! (`Arena::reaches`, D129), else polls it as the original did. A wait's first poll reads the inputs into the
//! state; polled twice in a pass with nothing changed, it would go the same way again, so the pass ends there too:
//! the original spins there until a source changes (the next tick, at that wait).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::commands::Commands;
use crate::editor::{self, Edited, Editor};
use crate::{Arena, unported};

/// The saved games' bookkeeping: `game_number` (the running game's files', 40h: `*.64`), `save_slot` (the slot a
/// save or load works on) and `loaded_flag_80` (input_flags & 80h when a game was loaded); and NAMES.DAT as the
/// slot list last read it, 10 of 48 bytes (`save_names`, DS:9686: a buffer the world's pass uses for other
/// things, so the port's own, unmapped).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Games {
    pub number: u8,
    pub slot: u8,
    pub loaded_80: u8,
    #[serde(default)]
    pub names: Vec<u8>,
    /// `game_number_text`: the game's number in two decimal digits, as its files' names take it.
    #[serde(default)]
    pub number_text: Vec<u8>,
}

/// A slot's name: 48 bytes, to its zero.
pub const NAME: usize = 0x30;
/// The slots.
pub const SLOTS: usize = 10;

/// The save screen's waits, each a gated sync point (`knowledge/ticks.toml`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// `+25FD2`: the button that chose SAVE GAME let go (`save_release`).
    #[default]
    Release,
    /// The slot list's `wait_for_click` (`click`).
    Slots,
    /// `+267A7`: the slot's click let go (`slot_release`).
    SlotRelease,
    /// The editor's wait for a key (`+0A172`, `key`).
    Key,
    /// Its wait for the right button to be let go (`+0A17E`, `key_release`).
    KeyRelease,
    /// Its wait, ended, for Enter to be let go (`+0A096`, `enter_release`).
    EnterRelease,
    /// `+2623B`: the button that chose LOAD GAME let go (`load_release`).
    LoadRelease,
}

/// Which screen: the save screen or the load screen (the slot list is both's).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Save,
    Load,
}

/// How many waits there are.
const WAITS: usize = 7;

impl Wait {
    /// Its sync point's name.
    pub fn sync(self) -> &'static str {
        match self {
            Wait::Release => "save_release",
            Wait::Slots => "click",
            Wait::SlotRelease => "slot_release",
            Wait::Key => "key",
            Wait::KeyRelease => "key_release",
            Wait::EnterRelease => "enter_release",
            Wait::LoadRelease => "load_release",
        }
    }
}

/// The save screen as the original's stack and its variables hold it: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Saving {
    /// The save screen or the load screen.
    pub kind: Kind,
    /// The wait the original is in.
    pub wait: Wait,
    /// The slot clicked (the slot list's answer) and its row's place (DS:127A, DS:127C).
    pub slot: u8,
    pub row: (u16, u16),
    /// The editor, from the slot's name on (DS:1044 its buffer).
    pub editor: Option<Editor>,
    /// How the editor ended, while it waits for Enter to be let go.
    pub ended: Option<Edited>,
    /// The load screen loaded a game: its level is set up (`[CD42]`) before the pass goes on after the hotkeys.
    pub loaded: bool,
}

/// What the save screen drew in a pass, in order (the scene's, unmapped): the presentation draws it so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Drawn {
    /// The slot list into the buffer (`+266E8`): `loadsave.img`, each name not empty over a cleared row
    /// (`+09A6E`, `+05364`); the buffer copied to the screen (`+09466`).
    Slots(Vec<u8>),
    /// A poll of `wait_for_click`: the pointer drawn at the mouse (`+077EC`), the buffer copied.
    Poll(u16, u16),
    /// The pointer taken off (`+0541E`).
    TakeOff,
    /// A rectangle filled with colour 0 (`+09A6E`): x, y, width, height.
    Clear(u16, u16, u16, u16),
    /// The editor's box kept from the buffer as it begins (`+08F2A`): x, y, width, height.
    Keep(u16, u16, u16, u16),
    /// The editor's text drawn over its box's background (`+0A0AE`), the buffer copied after it or not; the
    /// cursor where it is, for the blinks.
    Text {
        text: Vec<u8>,
        cursor: u16,
        copied: bool,
    },
    /// Polls of the editor's key wait, each the cursor's blink (`+0A0D9`, every 8th of `text_blink`'s count) and
    /// the buffer copied (`+0A18F`).
    Polls(u64),
    /// An arrow moved the cursor: `text_blink` 0 (`+0A005`, `+0A026`).
    Arrow,
    /// A message box (`+17308`) that doesn't wait (input_flags & 800h): its text, from the program's image, and
    /// its colour (DS:9288).
    Message(u32, u8),
}

/// The slot list's names' rows: from y 4, 14 apart, centred on x A0h, colour 0Fh; a row cleared before its
/// name 136h x 6 from x 5 (colour 0).
pub const ROW_TOP: u16 = 4;
pub const ROW: u16 = 0x0E;
/// The slot's row the editor edits in (DS:127A's x; the box 135h x 9).
const EDIT_X: u16 = 5;
const EDIT_BOX: (u16, u16) = (0x135, 9);
/// The editor's longest text (DX at +26074).
const EDIT_MOST: u16 = 0x2F;
/// Where a click on a slot counts: x 5 to 13Ah.
const SLOT_X: (u16, u16) = (5, 0x13A);
/// The wilderness's files a save copies (`+2619B`: 4).
const WILDERNESS: u32 = 4;
/// The messages' colour (DS:9288, D4h at +267E3).
const MESSAGE_COLOUR: u8 = 0xD4;
/// "Kindly waiteth. Ye olde diske needs be accessed..." (DS:5F26).
const KINDLY_WAITETH: u32 = 0x41926;
/// The key queue's keys that the key wait makes nothing: 83h to 8Eh.
const NO_KEYS: std::ops::RangeInclusive<u8> = 0x83..=0x8E;
/// key_down's arrows: right (4Dh) and left (4Bh), and Enter (1Ch).
const KEY_RIGHT: usize = 0x4D;
const KEY_LEFT: usize = 0x4B;
const KEY_ENTER: usize = 0x1C;
/// The town's location kind, where the tavern, store or temple (DS:0D48 4 to 6) refuse a save.
const TOWN: u8 = 4;

/// What a poll of a wait did.
enum Polled {
    /// Back to the same wait: the original spins there until a source changes.
    Again,
    /// On to another wait.
    To(Wait),
    /// The save screen ended (saved, or cancelled at the slot list): the game menu closes.
    Ended,
}

impl Arena {
    /// The game menu's SAVE GAME (`+25A37`): the save screen from its start. True when it ended in this pass.
    pub(crate) fn save_game(&mut self, tick: &Tick) -> bool {
        self.saving = Some(Saving::default());
        self.run_saving(tick, Wait::Release, true)
    }

    /// A tick at the save screen's wait: its poll, and on to the next wait. True when the screen ended.
    pub(crate) fn saving_tick(&mut self, tick: &Tick) -> bool {
        let Some(wait) = self.saving.as_ref().map(|s| s.wait) else {
            unported("a save screen's wait the port didn't open (a transplant into it)");
            return false;
        };
        if tick.sync != wait.sync() {
            unported(&format!(
                "the save screen waiting at {}, the tick at {}",
                wait.sync(),
                tick.sync
            ));
        }
        self.run_saving(tick, wait, false)
    }

    /// From a wait on: reached in the pass (`arrived`), it is the next tick if the hit counts; else polled, and
    /// so on. True when the screen ended.
    fn run_saving(&mut self, tick: &Tick, mut wait: Wait, mut arrived: bool) -> bool {
        // Each wait's polls this pass, and its hits that didn't count.
        let (mut polled, mut passed) = ([0u64; WAITS], [0u64; WAITS]);
        loop {
            let w = wait as usize;
            if arrived {
                // A wait's first poll reads the inputs into the state (update_mouse); a second with nothing
                // changed goes the same way, so it spins: while the original's pass read something that arrived
                // in a later round, and as many times as it went round the wait its pass ended at (the tick's
                // `spun`, D130), else no more.
                let more =
                    tick.inputs.more_rounds() || tick.spun.is_some_and(|spun| passed[w] < spun);
                if self.reaches(wait.sync(), tick) || (polled[w] >= 2 && !more) {
                    if let Some(s) = &mut self.saving {
                        s.wait = wait;
                    }
                    return false;
                }
                passed[w] += 1;
            }
            polled[w] += 1;
            let next = match wait {
                Wait::Release => self.save_release(tick),
                Wait::Slots => self.slots_poll(tick),
                Wait::SlotRelease => self.slot_release(tick),
                Wait::Key => self.key_poll(tick),
                Wait::KeyRelease => self.key_release(tick),
                Wait::EnterRelease => self.enter_release(tick),
                Wait::LoadRelease => self.load_release(tick),
            };
            match next {
                Polled::Again => {}
                Polled::To(to) => wait = to,
                Polled::Ended => {
                    self.loaded = self.saving.take().is_some_and(|s| s.loaded);
                    return true;
                }
            }
            arrived = true;
        }
    }

    /// `+25FD2`: while a button is down, update_mouse and the joystick's mouse (`+2F501`), and round again; let
    /// go, the save screen proper.
    fn save_release(&mut self, tick: &Tick) -> Polled {
        if self.movement.buttons != 0 {
            self.update_mouse(tick);
            return Polled::Again;
        }
        // A town's tavern, store or temple refuses (+25FE5): its message waits for a click (+17308).
        if self.level.location_kind == TOWN && (4..=6).contains(&self.town_place()) {
            unported("the save screen's refusal in a tavern, store or temple (ACD.EXE+26001)");
            return Polled::Ended;
        }
        // +29C0E: the main quest's dungeons keep their state in STATES.<n> (DS:0A47 3, DS:0A4C & 1Fh below 2).
        if self.quest_dungeon() {
            unported("STATES.00 written for the main quest's dungeon (ACD.EXE+29C0E)");
        }
        self.slot_list()
    }

    /// `+266E8`: the slot list drawn (NAMES.DAT read, `loadsave.img`), then its wait for a click.
    fn slot_list(&mut self) -> Polled {
        let names = rrc_runtime::original::saved("NAMES.DAT").unwrap_or_else(|e| {
            unported(&format!("NAMES.DAT: {e}"));
            Vec::new()
        });
        let mut names = names;
        names.resize(NAME * SLOTS, 0);
        self.games.names = names;
        self.save_drawn.push(Drawn::Slots(self.games.names.clone()));
        self.wait_for_slot()
    }

    /// `+2677B`: `player_state` | 2 (Esc answers too), and the wait for a click.
    fn wait_for_slot(&mut self) -> Polled {
        self.player.state |= 2;
        Polled::To(Wait::Slots)
    }

    /// A poll of the slot list's `wait_for_click`: Esc cancels (+267D1, carry: the screen ends with save_slot
    /// game_number's, +261E2); a click on a row of the list's x waits for its release; any other back to the wait.
    fn slots_poll(&mut self, tick: &Tick) -> Polled {
        let clicked = self.poll_click(tick);
        let (x, y) = (self.mouse.x, self.mouse.y);
        self.save_drawn.push(Drawn::Poll(x, y));
        let Some((x, y)) = clicked else {
            return Polled::Again;
        };
        if (x as i16) < 0 {
            // The save screen sets save_slot back (+261E2); the load screen leaves it (+2631A).
            if self.saving.as_ref().is_some_and(|s| s.kind == Kind::Save) {
                self.games.slot = self.games.number;
            }
            return Polled::Ended;
        }
        if !(SLOT_X.0..=SLOT_X.1).contains(&x) || y < ROW_TOP {
            return self.wait_for_slot();
        }
        if let Some(s) = &mut self.saving {
            s.slot = ((y - ROW_TOP) / ROW) as u8;
        }
        Polled::To(Wait::SlotRelease)
    }

    /// `+267A7`: while button 1 or 2 is down, update_mouse; let go, a slot past the tenth waits for another click,
    /// else its row (DS:127A, DS:127C) and the editor on its name (`+2602B` on).
    fn slot_release(&mut self, tick: &Tick) -> Polled {
        if self.movement.buttons & 3 != 0 {
            self.update_mouse(tick);
            return Polled::Again;
        }
        let slot = self.saving.as_ref().map_or(0, |s| s.slot);
        if usize::from(slot) >= SLOTS {
            return self.wait_for_slot();
        }
        let row = (EDIT_X, u16::from(slot) * ROW + ROW_TOP);
        self.games.slot = slot;
        if self.saving.as_ref().is_some_and(|s| s.kind == Kind::Load) {
            return self.load_slot(tick);
        }
        let at = usize::from(slot) * NAME;
        let name = self.games.names.get(at..at + NAME).unwrap_or(&[]).to_vec();
        // +26041: the pointer taken off, the row cleared, pointer_drawn | 1000h (Esc may end the editor), and
        // the editor in colour 0Fh at 10 right of the row, its cursor at the start.
        self.save_drawn.push(Drawn::TakeOff);
        self.save_drawn
            .push(Drawn::Clear(row.0, row.1, EDIT_BOX.0, EDIT_BOX.1));
        let at = (row.0 + 10, row.1);
        let editor = Editor::new(name, at, EDIT_BOX, EDIT_MOST, true);
        // +09EE9: the key queue emptied, the box's background kept, the text drawn, the buffer copied.
        editor::empty_key_queue(tick);
        self.save_drawn
            .push(Drawn::Keep(at.0, at.1, EDIT_BOX.0, EDIT_BOX.1));
        self.save_drawn.push(Drawn::Text {
            text: editor.text().to_vec(),
            cursor: editor.cursor,
            copied: true,
        });
        if let Some(s) = &mut self.saving {
            s.row = row;
            s.editor = Some(editor);
            s.ended = None;
        }
        Polled::To(Wait::Key)
    }

    /// `+0A172`: update_mouse; the right button waits for its release (then ends the editor as Enter does);
    /// else the cursor's blink, the buffer copied, and a key from the queue, or the arrows' states, or round again.
    /// A key edits the text (`Editor::key`), drawn again, and back to the wait; Enter or Esc end it.
    fn key_poll(&mut self, tick: &Tick) -> Polled {
        self.update_mouse(tick);
        if self.movement.buttons & 2 != 0 {
            return Polled::To(Wait::KeyRelease);
        }
        // +0A0D9, +0A18F: the cursor's blink and the buffer copied (the presentation's), one poll more.
        match self.save_drawn.last_mut() {
            Some(Drawn::Polls(n)) => *n += 1,
            _ => self.save_drawn.push(Drawn::Polls(1)),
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
        let Some(editor) = self.saving.as_mut().and_then(|s| s.editor.as_mut()) else {
            return Polled::Ended;
        };
        let cursor = editor.cursor;
        let edited = editor.key(key);
        if matches!(key, 0x01 | 0xFF) && editor.cursor != cursor {
            self.save_drawn.push(Drawn::Arrow);
        }
        match edited {
            Edited::Editing => {
                self.save_drawn.push(Drawn::Text {
                    text: editor.text().to_vec(),
                    cursor: editor.cursor,
                    copied: true,
                });
                Polled::To(Wait::Key)
            }
            ended => {
                if let Some(s) = &mut self.saving {
                    s.ended = Some(ended);
                }
                Polled::To(Wait::EnterRelease)
            }
        }
    }

    /// `+0A17E`: while the right button is down, update_mouse; let go, the editor ends as Enter ends it (carry).
    fn key_release(&mut self, tick: &Tick) -> Polled {
        self.update_mouse(tick);
        if self.movement.buttons & 2 != 0 {
            return Polled::Again;
        }
        if let Some(s) = &mut self.saving {
            s.ended = Some(Edited::Done);
        }
        Polled::To(Wait::EnterRelease)
    }

    /// `+0A096`: while Enter is down, round again; let go, the key queue emptied (`+07112`), the text drawn over
    /// its box (`+0A0AE`, not copied), and back in `save_screen` (+26085): cancelled (Esc cleared
    /// pointer_drawn's 1000h), the screen again from its start; else the name kept and the slot saved.
    fn enter_release(&mut self, tick: &Tick) -> Polled {
        if tick
            .inputs
            .at_site("ACD.EXE+0A096")
            .u8_at("key_down", KEY_ENTER)
            != 0
        {
            return Polled::Again;
        }
        editor::empty_key_queue(tick);
        let Some(saving) = self.saving.as_mut() else {
            return Polled::Ended;
        };
        let editor = saving.editor.take().unwrap_or_default();
        self.save_drawn.push(Drawn::Text {
            text: editor.text().to_vec(),
            cursor: editor.cursor,
            copied: false,
        });
        if saving.ended == Some(Edited::Cancelled) {
            *saving = Saving::default();
            return Polled::To(Wait::Release);
        }
        // +26092: the name (48 bytes of the buffer) back into the names.
        let at = usize::from(saving.slot) * NAME;
        let mut name = editor.buffer;
        name.resize(NAME, 0);
        if let Some(to) = self.games.names.get_mut(at..at + NAME) {
            to.copy_from_slice(&name);
        }
        self.save_slot(tick);
        Polled::Ended
    }

    /// `+260A3` on: "Kindly waiteth" (`+267D3`, a message box that doesn't wait), input_flags' 80h as the last
    /// load had it, the slot's files written, save_slot back to game_number's.
    fn save_slot(&mut self, tick: &Tick) {
        self.message_box(tick, KINDLY_WAITETH);
        self.movement.input_flags &= !0x80;
        if self.games.loaded_80 != 0 {
            self.movement.input_flags |= 0x80;
        }
        self.write_slot();
        self.games.slot = self.games.number;
        if self.level.location_kind == TOWN {
            unported("a save in a town (ACD.EXE+03503)");
        }
        // +242AE reads each province's record of CITYDATA.<game_number> back (DS:1429) and checks its names: the
        // port doesn't keep the record.
    }

    /// `+17308` with input_flags & 800h (`+267E3`): the buttons let go (update_mouse until then, +17325), the key
    /// queue emptied (`+0710E`), the box drawn and copied; no wait. pointer_drawn's bit 0 cleared after (the
    /// presentation's).
    fn message_box(&mut self, tick: &Tick, text: u32) {
        self.update_mouse(tick);
        if self.movement.buttons != 0 {
            unported("a message box's wait for the buttons to be let go (ACD.EXE+17325)");
        }
        editor::empty_key_queue(tick);
        self.save_drawn.push(Drawn::Message(text, MESSAGE_COLOUR));
    }

    /// The slot's files (`+260B9` on), each as the original writes it into the game's folder (the saves folder,
    /// Rrecreate D131): the slot's town files deleted (`RE*.0N`, `IN*.0N`, `+166D1`); the running game's
    /// (`*.<game_number>`) copied to the slot's (`+265E2`), the automap first written into its own (`+24055`: not
    /// ported, nor the automap); NAMES.DAT (`+09DD2`); SAVEGAME.0N (`+0A94E`) and SAVEENGN.0N from the port's
    /// state; and the wilderness's four (`WILD00n.RMD`) copied to the slot's (`+2619B`).
    fn write_slot(&mut self) {
        use rrc_runtime::original::{delete, save, saved, saved_names};
        let n = self.games.slot;
        let slot = |name: &str| format!("{name}.{n:02}");
        let mut failed = Vec::new();
        for pattern in ["RE*", "IN*"] {
            for name in saved_names(&slot(pattern)) {
                if let Err(e) = delete(&name) {
                    failed.push(e);
                }
            }
        }
        unported("the automap written into the running game's AUTOMAP (ACD.EXE+24088)");
        let copy = |from: &str, to: &str| saved(from).and_then(|bytes| save(to, &bytes));
        for name in saved_names(&format!("*.{:02}", self.games.number)) {
            let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
            if let Err(e) = copy(&name, &slot(stem)) {
                failed.push(e);
            }
        }
        let names = self.games.names.clone();
        // +0A961: SAVEGAME's writing puts the player's position in moved_position (the next pass starts from it).
        self.moved = self.player.position.clone();
        let written = self.saved_files().and_then(|(engine, game)| {
            save("NAMES.DAT", &names)?;
            save(&slot("SAVEGAME"), &game)?;
            save(&slot("SAVEENGN"), &engine)
        });
        failed.extend(written.err());
        for i in 1..=WILDERNESS {
            if let Err(e) = copy(&format!("WILD00{i}.RMD"), &slot(&format!("WILD00{i}"))) {
                failed.push(e);
            }
        }
        for e in failed {
            unported(&format!("the slot's files: {e}"));
        }
    }

    /// `+261FA` and `+261E9`: the running game's files (`*.<game_number>`) deleted, save_slot the game number's, and
    /// the new game's (`*.65`, `+265FD`) copied to the running game's, each whole (`+2653F`).
    pub(crate) fn new_game_files(&mut self) {
        use rrc_runtime::original::{delete, save, saved, saved_names};
        let running = self.games.number;
        let mut failed = Vec::new();
        for name in saved_names(&format!("*.{running:02}")) {
            failed.extend(delete(&name).err());
        }
        self.games.slot = running;
        for name in saved_names("*.65") {
            let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
            failed.extend(saved(&name).and_then(|bytes| save(&format!("{stem}.{running:02}"), &bytes)).err());
        }
        for e in failed {
            unported(&format!("the new game's files: {e}"));
        }
    }

    /// The game menu's LOAD GAME (`+25A3E`): `load_screen` (+26212) from its start: the running game's town files
    /// and log deleted (`in*.64`, `log.64`, `re*.64`), DS:061E and `walk_accel` 0, the heap checked (`+23B32`),
    /// then its wait for the button to be let go. True when it ended in this pass.
    pub(crate) fn load_game(&mut self, tick: &Tick) -> bool {
        use rrc_runtime::original::{delete, saved_names};
        let running = self.games.number;
        for pattern in ["IN*", "LOG", "RE*"] {
            for name in saved_names(&format!("{pattern}.{running:02}")) {
                if let Err(e) = delete(&name) {
                    unported(&format!("the running game's files: {e}"));
                }
            }
        }
        self.movement.accel = 0;
        self.status.timer = 0;
        self.saving = Some(Saving {
            kind: Kind::Load,
            ..Saving::default()
        });
        self.run_saving(tick, Wait::LoadRelease, true)
    }

    /// `+2623B`: update_mouse and the joystick's mouse, round again while a button is down; let go, DS:C995 1,
    /// the pointer taken off (`+0541E`), and the slot list.
    fn load_release(&mut self, tick: &Tick) -> Polled {
        self.update_mouse(tick);
        if self.movement.buttons != 0 {
            return Polled::Again;
        }
        self.save_drawn.push(Drawn::TakeOff);
        self.slot_list()
    }

    /// `+2625D`: the slot clicked loaded, if it holds a game: save_slot its; the digitized sound stopped
    /// (`+23BAC`, the presentation's); no SAVEGAME there, "No game saved here...." (a message box that waits) and
    /// the release wait again. Else the music let go (`+2FE28`), the automap written (`+2404C`), the light table
    /// read (`+234CA`), "Kindly waiteth", the running game's files deleted (`+261FA`) and the slot's copied to
    /// them (`+26671`), the city data checked (`+242AE`), the slot's files read into the state, and the level set
    /// up (`[CD42]`).
    fn load_slot(&mut self, tick: &Tick) -> Polled {
        use rrc_runtime::original::{delete, save, saved, saved_names};
        let n = self.games.slot;
        if saved(&format!("SAVEGAME.{n:02}")).is_err() {
            unported("No game saved here (ACD.EXE+26293: a message box that waits for a click)");
            return Polled::To(Wait::LoadRelease);
        }
        unported("the automap written into the running game's AUTOMAP (ACD.EXE+24088)");
        if self.player.state & 4 != 0 {
            unported("a load with player_state & 4 (ACD.EXE+262B2, +0A232)");
        }
        self.message_box(tick, KINDLY_WAITETH);
        let running = self.games.number;
        let mut failed = Vec::new();
        for name in saved_names(&format!("*.{running:02}")) {
            failed.extend(delete(&name).err());
        }
        for name in saved_names(&format!("*.{n:02}")) {
            let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
            failed.extend(
                saved(&name)
                    .and_then(|bytes| save(&format!("{stem}.{running:02}"), &bytes))
                    .err(),
            );
        }
        for e in failed {
            unported(&format!("the running game's files: {e}"));
        }
        if let Err(e) = self.read_slot(n) {
            unported(&format!("the slot's files: {e}"));
        }
        if let Some(s) = &mut self.saving {
            s.loaded = true;
        }
        Polled::Ended
    }

    /// `+0A9A6` and `+2631B`: SAVEGAME.0N and SAVEENGN.0N read into the state (`saves::read_files`), player_state's
    /// bit 4 kept; then player_state & F9FFh | 800h, player_flags | 4000h, the music's level none (FFh),
    /// save_slot game_number's, input_flags & FDFFh, loaded_flag_80 from input_flags & 80h.
    fn read_slot(&mut self, n: u8) -> Result<(), String> {
        let engine = rrc_runtime::original::saved(&format!("SAVEENGN.{n:02}"))?;
        let game = rrc_runtime::original::saved(&format!("SAVEGAME.{n:02}"))?;
        let kept = self.player.state & 4;
        let mut value = rrc_runtime::serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        crate::saves::read_files(&mut value, &engine, &game)?;
        *self = rrc_runtime::serde_json::from_value(value).map_err(|e| format!("the state read: {e}"))?;
        // +0AA2B: the player's position from moved_position as the save left it; +0AA46: no liquid seen. The
        // level's INF read again (+0EC03, +0DA8E, +0E5C9): the port keeps the level it has, the same in a save
        // made there.
        self.player.position = self.moved.clone();
        self.sight.liquid = 0xFF;
        unported("the level's INF read again after a load (ACD.EXE+0AA51: +0EC03, +0DA8E, +0E5C9)");
        self.player.state |= kept;
        // saveengn_read (+263B7): no status text.
        self.status.timer = 0;
        self.player.flags |= 0x4000;
        self.player.state &= 0xF9FF;
        self.music.level = 0xFF;
        unported(
            "a load's rest (+2631B: +2F11C, the spells +2A381, the city data +14754, +0E5C9, +0AAA2, the \
             wilderness, STATES +29C5C, +00B4F or +00B15, +264EF, a town's +03503)",
        );
        // +263C9: the level's creatures' class.
        self.creature_class();
        // +263EF: the world set up for play, unless player_state & 4.
        if self.player.state & 4 == 0 {
            self.world_setup();
        }
        if self.flags.world & 4 == 0 {
            self.player.state |= 0x800;
        }
        self.games.slot = self.games.number;
        self.movement.input_flags &= 0xFDFF;
        self.games.loaded_80 = u8::from(self.movement.input_flags & 0x80 != 0);
        Ok(())
    }

    /// `update_mouse` (`+08FC4`) and the joystick's mouse (`+2F501`).
    pub(crate) fn update_mouse(&mut self, tick: &Tick) {
        self.mouse.update(&mut self.movement.buttons, tick);
        if self.keys.joystick != 0 {
            unported("the joystick moving the mouse (ACD.EXE+2F501)");
        }
    }

    /// One poll of `wait_for_click` (`commands::poll_click`).
    fn poll_click(&mut self, tick: &Tick) -> Option<(u16, u16)> {
        Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        }
        .poll_click(tick)
    }

    /// DS:0D48 (the town's place the player is in): carried in the player's block.
    fn town_place(&self) -> u8 {
        self.saved.engine_byte(0x0D48)
    }

    /// `+29CDB`: DS:0A47 is 3 and DS:0A4C & 1Fh below 2 (carried in the player's block).
    fn quest_dungeon(&self) -> bool {
        self.saved.engine_byte(0x0A47) == 3 && self.saved.engine_byte(0x0A4C) & 0x1F < 2
    }
}
