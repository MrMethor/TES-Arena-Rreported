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
use crate::drawn::Drawn;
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

/// The save screen's refusal in a tavern, a store or a temple (`+26001`).
const REFUSED: u32 = 0x5ED1;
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
/// The slots' names' colour (`+2675B`), and that of what is written over their list.
const WHITE: u8 = 0x0F;
/// "No game saved here...." (DS:5F0F).
const NO_GAME_SAVED: u32 = 0x4190F;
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
                if self.arrives(wait.sync(), tick, polled[w], passed[w]) {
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
        // A town's tavern, store or temple refuses (+25FE5): DS:5ED1's text in a message box (`+26001`: DS:1036's
        // tiles, DS:102C's font, colour D4h), on the clip as it is.
        if self.level.location_kind == TOWN && (4..=6).contains(&self.town_place()) {
            let text = crate::choice::text(0x3BA00 + REFUSED);
            self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0xD4));
            return Polled::Ended;
        }
        // +29C0E: the main quest's dungeons keep their state in STATES.<n> (DS:0A47 3, DS:0A4C & 1Fh below 2).
        if self.quest_dungeon() {
            self.quest_states_written();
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
        self.drawn.push(Drawn::Slots(self.games.names.clone()));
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
        let at = (self.mouse.x, self.mouse.y);
        let clicked = self.poll_click(tick);
        let (x, y) = (self.mouse.x, self.mouse.y);
        self.drawn.push(Drawn::Poll(x, y));
        // The mouse moved in this pass and Esc came later in it: the original's rounds between showed the pointer there, a
        // picture between ticks (`loadmoved`'s tick 7: 124 refreshes).
        self.pointer_rounds = u16::from((x, y) != at || self.pointer_rounds != 0);
        if self.pointer_rounds != 0 && clicked.is_some_and(|(x, _)| (x as i16) < 0) {
            self.drawn.push(Drawn::Held);
        }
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
        self.drawn.push(Drawn::TakeOff);
        self.drawn
            .push(Drawn::Clear(row.0, row.1, EDIT_BOX.0, EDIT_BOX.1));
        let at = (row.0 + 10, row.1);
        // +26038: the slot's name copied to DS:1044, where it is edited.
        self.texts_made(&name);
        let editor = Editor::new(name, at, EDIT_BOX, EDIT_MOST, true);
        // +09EE9: the key queue emptied, the box's background kept, the text drawn, the buffer copied.
        editor::empty_key_queue(tick);
        self.drawn
            .push(Drawn::Keep(at.0, at.1, EDIT_BOX.0, EDIT_BOX.1));
        self.drawn.push(Drawn::Text {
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
        let Some(editor) = self.saving.as_mut().and_then(|s| s.editor.as_mut()) else {
            return Polled::Ended;
        };
        let cursor = editor.cursor;
        let edited = editor.key(key);
        self.texts_first = editor.buffer.first().copied().unwrap_or(0);
        if matches!(key, 0x01 | 0xFF) && editor.cursor != cursor {
            self.drawn.push(Drawn::Arrow);
        }
        match edited {
            Edited::Editing => {
                self.drawn.push(Drawn::Text {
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
        self.drawn.push(Drawn::Text {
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
            self.automap_files(tick);
        }
        // +242AE reads each province's record of CITYDATA.<game_number> back (DS:1429) and checks its names: the
        // port doesn't keep the record; the location's province's is read last (+242C7).
        self.province_loaded = self.location.province;
    }

    /// `+17308` with input_flags & 800h (`+267E3`): the buttons let go (update_mouse until then, +17325), the key
    /// queue emptied (`+0710E`), the box drawn, dissolved in (`+16937`) and copied; no wait. pointer_drawn's bit 0
    /// cleared after (the presentation's).
    fn message_box(&mut self, tick: &Tick, text: u32) {
        self.update_mouse(tick);
        if self.movement.buttons != 0 {
            unported("a message box's wait for the buttons to be let go (ACD.EXE+17325)");
        }
        editor::empty_key_queue(tick);
        let clip = self.clip_now();
        self.drawn.push(Drawn::Message(text, MESSAGE_COLOUR, clip));
        self.dissolve();
        self.drawn.push(Drawn::Copied);
    }

    /// The slot's files (`+260B9` on), each as the original writes it into the game's folder (the saves folder,
    /// Rrecreate D131): the slot's town files deleted (`RE*.0N`, `IN*.0N`, `+166D1`); the running game's
    /// (`*.<game_number>`) copied to the slot's (`+265E2`), the automap first written into its own (`+24055`);
    /// NAMES.DAT (`+09DD2`); SAVEGAME.0N (`+0A94E`) and SAVEENGN.0N from the port's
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
        self.write_automap_entry();
        let copy = |from: &str, to: &str| saved(from).and_then(|bytes| save(to, &bytes));
        for name in saved_names(&format!("*.{:02}", self.games.number)) {
            // +26612: each name copied to DS:1044.
            self.texts_made(name.as_bytes());
            let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
            if let Err(e) = copy(&name, &slot(stem)) {
                failed.push(e);
            }
        }
        let names = self.games.names.clone();
        if self.spells.timers.len() >= 0x120 {
            self.saved.below = self.spells.timers[..0x120].to_vec();
        }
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
            // +26612: each name copied to DS:1044.
            self.texts_made(name.as_bytes());
            let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
            failed.extend(
                saved(&name)
                    .and_then(|bytes| save(&format!("{stem}.{running:02}"), &bytes))
                    .err(),
            );
        }
        for e in failed {
            unported(&format!("the new game's files: {e}"));
        }
    }

    /// The running game's files deleted (`+166D1`): its towns' (`IN*`, `RE*`) and its log, of its number.
    pub(crate) fn delete_running_game(&self) {
        use rrc_runtime::original::{delete, saved_names};
        let running = self.games.number;
        for pattern in ["IN*", "LOG", "RE*"] {
            for name in saved_names(&format!("{pattern}.{running:02}")) {
                if let Err(e) = delete(&name) {
                    unported(&format!("the running game's files: {e}"));
                }
            }
        }
    }

    /// DROP TO DOS's files deleted by `+220CD` (`+166D1` each, in the drive's root): the running game's towns'
    /// (`in*.64` DS:5CBD, `re*.64` DS:5CB6), the stores' and guilds' lists (`eq*.??` DS:5CC4, `gl*.??` DS:5CCB) and
    /// the pictures written away (`*.$*`, DS:3B02). `+220CD` never returns to the menu (`mov sp,[1040h]`, `ret far`),
    /// so the menu's own deletions after it (`+25A1E`: `in*.64`, `log.64`, `re*.64`) never run and the log is left:
    /// a bug that changes nothing the game does, a new game (`+261FA`, `*.64`) and a load (`+26212`, `log.64`)
    /// deleting it before anything reads it.
    pub(crate) fn dropped_files(&self) {
        use rrc_runtime::original::{delete, saved_names};
        for pattern in ["IN*.64", "RE*.64", "EQ*.??", "GL*.??", "*.$*"] {
            for name in saved_names(pattern) {
                if let Err(e) = delete(&name) {
                    unported(&format!("the files deleted on leaving: {e}"));
                }
            }
        }
    }

    /// The game menu's LOAD GAME (`+25A3E`): `load_screen` (+26212) from its start: the running game's town files
    /// and log deleted (`in*.64`, `log.64`, `re*.64`), DS:061E and `walk_accel` 0, the heap checked (`+23B32`),
    /// then its wait for the button to be let go. True when it ended in this pass.
    pub(crate) fn load_game(&mut self, tick: &Tick) -> bool {
        self.delete_running_game();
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
        self.drawn.push(Drawn::TakeOff);
        self.slot_list()
    }

    /// `+2625D`: the slot clicked loaded, if it holds a game: save_slot its; the digitized sound stopped
    /// (`+23BAC`, the presentation's); no SAVEGAME there, "No game saved here...." (a message box that waits) and
    /// the release wait again. Else the music let go (`+2FE28`), the automap written (`+2404C`), the fog cleared
    /// (`+234CA`), "Kindly waiteth", the running game's files deleted (`+261FA`) and the slot's copied to
    /// them (`+26671`), the city data checked (`+242AE`), the slot's files read into the state, and the level set
    /// up (`[CD42]`).
    fn load_slot(&mut self, tick: &Tick) -> Polled {
        use rrc_runtime::original::{delete, save, saved, saved_names};
        let n = self.games.slot;
        if saved(&format!("SAVEGAME.{n:02}")).is_err() {
            // +26283: DS:102C's font and DS:1036's tiles made current, "No game saved here...." in a message box that
            // waits (+1730C) in DS:9288's colour, white as the slots' list left it (from the main menu too), then the
            // button's release waited for again (+2623B).
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, WHITE);
            self.boxed_message(tick, crate::choice::text(NO_GAME_SAVED), look);
            return Polled::To(Wait::LoadRelease);
        }
        self.voice_stopped(tick);
        self.music_driver.stop_song(tick);
        self.write_automap_entry();
        // +262A7: the fog of the place the player is in cleared, its light tables with it (`loadfog`).
        self.fog_cleared();
        self.message_box(tick, KINDLY_WAITETH);
        // Shown while the game is read: a picture between ticks (Rrecreate D269: death's tick 14, 44 refreshes).
        self.drawn.push(Drawn::Held);
        // From the main menu, +0A232's +0A49C as it enters the world: the floor's limit, which no save holds.
        if self.player.state & 4 != 0 {
            // +0A244: `max_walk_speed` the speeds' last (`walk_base_speed`), before the game is read.
            self.movement.max_speed = self.movement.base_speed;
            self.level.floor_limit = crate::new_game::PAGE_FRAME + 0xC00;
            self.missiles.lights_off();
            self.view.moving_walls.resize(64, 0);
            self.view.moving_walls[..32].fill(0xFFFF);
            // +0A23E, +0A24A: the walls' height 100 and the view's height 60, and view_clip (+0A250), before +0A49C:
            // the game's read sets them again.
            self.level.wall_height = 100;
            self.moved.z = 60;
            self.view_clip();
            // +0A561: the planes' tables' blocks; +0A4D2 builds them (`+0DA8E`) with the world before the game is read:
            // the main menu's view (to row 199, no bob) makes 199 rows of the floor's 100, the 100 past its block into
            // the next, the ceiling's: its header (rows 100 and 101, which the heap's free walks: it changes nothing a
            // session shows, and the port has no heap) and rows the ceiling's build writes again.
            self.planes_allocated(tick);
            let rows = self.level.table_rows(self.steps.bob);
            self.level.tables.build(self.flags.world, self.moved.z, self.player.angle, self.level.wall_height, rows);
            // +0A4D5: +0A606, the kept clip back; +0A4D8: DS:C3B0's task, which a world_setup before left
            // (`level_task`: after the player's death `dungeon_loaded`, from power-on none); +0A4DE: view_clip. DS:CD2A's
            // task is none: enter_level cleared it as the world loop ended (+00AE1).
            self.clip = self.clip_kept.clone();
            if self.level_task != 0 {
                self.dungeon_loaded(tick);
            }
            self.view_clip();
        }
        let running = self.games.number;
        let mut failed = Vec::new();
        for name in saved_names(&format!("*.{running:02}")) {
            failed.extend(delete(&name).err());
        }
        for name in saved_names(&format!("*.{n:02}")) {
            // +2669C: each name copied to DS:1044.
            self.texts_made(name.as_bytes());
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
        if let Err(e) = self.read_slot(n, tick) {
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
    fn read_slot(&mut self, n: u8, tick: &Tick) -> Result<(), String> {
        // saveengn_read's start (+2631B): the missiles none (+2A9DF), the renderer's lists emptied (+0C015, through
        // clear_pass_tables: a place's left by the player's death included), every hit effect gone (+027AE: the 23
        // records' flags | 4000h); the saved state read over them after.
        crate::death::missiles_none(&mut self.missiles, &mut self.spells.active);
        self.stale_shown.clear();
        for e in &mut self.hit_effects {
            e.flags |= 0x4000;
        }
        let engine = rrc_runtime::original::saved(&format!("SAVEENGN.{n:02}"))?;
        let game = rrc_runtime::original::saved(&format!("SAVEGAME.{n:02}"))?;
        let kept = self.player.state & 4;
        let mut value = rrc_runtime::serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        crate::saves::read_files(&mut value, &engine, &game)?;
        // The music driver's services and calls left in the pass aren't state: they go on after the read.
        let runs = self.music_driver.take_runs();
        let blocks = std::mem::take(&mut self.map_blocks);
        *self = rrc_runtime::serde_json::from_value(value)
            .map_err(|e| format!("the state read: {e}"))?;
        self.music_driver.give_runs(runs);
        self.map_blocks = blocks;
        // +0AA34 (+0A72E): the map's block allocated again.
        self.map_block(true);
        // +0AA2B: the player's position from moved_position as the save left it; +0AA46: no liquid seen; +0AA51:
        // the level's INF read again (+0DA8E's tables and +0E5C9 are the presentation's).
        self.player.position = self.moved.clone();
        self.sight.liquid = 0xFF;
        // +0AA4B: view_clip (nothing puts the clip back: the level entered after it leaves the screen's).
        self.view_clip();
        // +0AA40: the view's lights are taken again, by world_loop's next pass (+0A303).
        self.sight.light_block = 0xFFFF;
        // +0AA4E: read_inf with DS:C2B5, the INF's name as the save kept it (SAVEGAME's block at +FD00 from DS:BB08).
        let at = 0xFD00 + (0xC2B5 - 0xBB08);
        let name = crate::texts::name(game.get(at..at + 13).unwrap_or(&[])).into_bytes();
        self.read_inf_named(name);
        // +0AA54: the planes' tables built, at the walls' height the INF gave.
        let rows = self.level.table_rows(self.steps.bob);
        self.level.tables.build(self.flags.world, self.moved.z, self.player.angle, self.level.wall_height, rows);
        self.player.state |= kept;
        // saveengn_read (+263B7): no status text.
        self.status.timer = 0;
        self.player.flags |= 0x4000;
        self.player.state &= 0xF9FF;
        // +263A7: the place's fog without its 80h.
        self.town.fog &= 0x7F;
        // +263AC: no song started by name (`song_playing` FFFFh), the music's level none: the world's next pass
        // starts the level's again.
        self.music.playing = 0xFFFF;
        self.music.level = 0xFF;
        self.read_spells(n);
        // A save holds the first 120h of `spell_timers` (`saved.below`).
        self.spells.timers.resize(0x240, 0);
        let kept = self.saved.below.len().min(0x120);
        self.spells.timers[..kept].copy_from_slice(&self.saved.below[..kept]);
        // +263C6: DS:1294 to 12BBh 0: DS:1299 (a blow's hit's high byte, the creation's page), DS:12AC (no taunt shown,
        // no leather cuirass counted: `people::armour_class`).
        self.creating.page_there = 0;
        self.encounter_taunted = 0;
        // +263C9: the level's creatures' class.
        self.creature_class(tick);
        // +263CE: the status records' segments set again.
        self.status_records_loaded();
        // +263DD: the province's record read (`+14754`: DS:1429, DS:191E), which the port reads from CITYDATA where
        // it is needed; +263E2: the sky's (`+0E5C9`, the presentation's).
        self.province_loaded = self.location.province;
        // +263EF, or from the main menu DS:BA76's task (+262E5): the world set up for play.
        self.world_setup();
        // +263F4: the INF's noon light & 7Fh, DS:4BD0 the place's kind; +263FF: without the light tables' block, the
        // block made (`+0AAA2`, the presentation's). From the game +262B4 let it go, from the main menu +0A561 made
        // it: either way its 14th table's first 16 entries are zeros (with `world_flags` & 8000h from the game, there
        // is no block, and no flat is lit through it, +0C3EA).
        self.drawn.push(crate::drawn::Drawn::DarkTable { filled: false });
        self.level.noon_light &= 0x7F;
        self.town.entered = self.level.location_kind;
        if self.flags.world2 & 0x200 != 0 {
            // +2641C: the place the wilderness (`location_kind` and DS:4BD0 1), its grid made again (+217B4), and
            // the slot's chunks of the town (`WILD00n.0N`) copied to the running ones (+2653F).
            self.level.location_kind = 1;
            self.town.entered = 1;
            self.wild_grid_again();
            for i in 1..=4 {
                let copied = rrc_runtime::original::saved(&format!("WILD00{i}.{n:02}"))
                    .and_then(|bytes| rrc_runtime::original::save(&format!("WILD00{i}.RMD"), &bytes));
                if let Err(e) = copied {
                    unported(&format!("a wilderness chunk of the slot: {e}"));
                }
            }
        }
        // +2645B: outdoors but not the wilderness, the location made again from its id (`+15428`).
        if self.flags.world & 4 != 0 && self.flags.world2 & 0x200 == 0 {
            self.set_location(u16::from(self.location.id));
        }
        // +26475: `player_state` | 800h; +2647B: a quest dungeon's level's texts and locks from STATES (`+29C5C`).
        self.player.state |= 0x800;
        self.quest_states_read();
        // +26480: from the main menu (`player_state` & 4 as the read found it), `+26509` makes DS:BA7A, where world_loop
        // returns when it ends (`+0A264`), the loop over places' part for the place's kind (0D89h a town, 0DBFh the
        // wilderness, 0E32h a quest's dungeon, 0EBBh a dungeon, else 0E7Dh): `places::LOADED_FRAMES`, as the load screen closes.
        // +2648B: outdoors `player_state` & F7FFh; else the task lists, the start dungeon's (`+00B4F`, with
        // `options` & 1 or `player_state` & 80h) or a dungeon's (`+00B15`).
        if self.flags.world & 4 != 0 {
            self.player.state &= 0xF7FF;
        } else if (self.level.location_kind == 2 && self.shake.options & 1 != 0) || self.player.state & 0x80 != 0 {
            self.town.leave_task = crate::places::START_LEAVE;
            self.town.cell_text_task = crate::places::CELL_TEXT_TASK;
        } else {
            self.town.leave_task = crate::places::DUNGEON_LEAVE;
            self.town.cell_text_task = crate::places::CELL_TEXT_TASK;
        }
        self.games.slot = self.games.number;
        // +264C4 (`+264EF`): in a building its song started (`+2FA0F` with DS:0FF0's name, not through `+239F6`).
        if self.level.location_kind == 4 {
            let name = self.song_name(self.town.building_song);
            self.music_driver.start_song(&name, self.settings.music_volume);
        }
        // +264C7: the level's entry not kept, then the automap's files (+03503).
        self.automap_file.kept = 0;
        self.automap_files(tick);
        self.movement.input_flags &= 0xFDFF;
        // +264D7: DS:1404 0Ah, the next quest's encounter's passes (`+1A083`).
        self.quest_countdown = 0x0A;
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
    pub(crate) fn poll_click(&mut self, tick: &Tick) -> Option<(u16, u16)> {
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

    /// DS:0D48 (the town's place the player is in: `town.building`).
    fn town_place(&self) -> u8 {
        self.town.building
    }

    /// `+29CDB`: `location_type` (DS:0A47) is 3 and `location_id` (DS:0A4C) & 1Fh below 2.
    fn quest_dungeon(&self) -> bool {
        self.location.kind == 3 && self.location.id & 0x1F < 2
    }
}
