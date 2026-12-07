//! The logbook (`logbook_key`, ACD.EXE+256C3: L, or the bar's logbook button): `logbook.img` over a copy of the
//! screen, then `logbook_show` (+27EB8) reads the running game's log, `LOG.<save_slot>` (two decimal digits,
//! +28013), and shows its first page or, missing or empty, "Your logbook is empty." (DS:78EF), and waits
//! (`logbook_poll`, +2802C, the sync point `logbook_wait`). Its loop keeps the buttons it had (`move_buttons` ORed
//! with them), so a click stays down for it: the joystick's button 20h, Esc (`key_down[1]`) or the buttons down
//! on the bottom bar's right (x 107h-127h, y B4h-C3h) close it; on its left (x 25h-4Ch) More... turns the page
//! (+280A2: with no entries, nothing). Closing: the palette black, the screen back (+0A7A0), DS:0D39 | 80h (the
//! interface drawn again: the presentation's). A log with entries isn't ported: the start dungeon writes none.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::commands::Commands;
use crate::drawn::Drawn;
use crate::{Arena, unported};

/// The bottom bar's rows, its More... part and its close part.
const BAR_Y: (u16, u16) = (0xB4, 0xC3);
const BAR_X: (u16, u16) = (0x25, 0x127);
const MORE_TO: u16 = 0x4C;
const CLOSE_FROM: u16 = 0x107;
const KEY_ESC: usize = 1;
/// "Your logbook is empty." (DS:78EF), centred at (A0h, 64h) in DS:1026's font in 61h (DS:9288).
const EMPTY: u32 = 0x3BA00 + 0x78EF;
const EMPTY_AT: (u16, u16) = (0xA0, 0x64);
const EMPTY_COLOUR: u8 = 0x61;

/// The logbook while it shows: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Logbook {
    /// The log's bytes (`LOG.<save_slot>`), empty when it is missing.
    pub log: Vec<u8>,
}

/// A poll of the logbook's loop.
enum Polled {
    Again,
    Closed,
}

impl Arena {
    /// `logbook_key` (+256C3) up to its wait: the screen kept (+06E38, +0A69E), `logbook.img` drawn (+056C8),
    /// update_mouse (+25707) and the pointer drawn where it is (+077EC), then `logbook_show`'s log read. True when
    /// it closed in this pass.
    pub(crate) fn open_logbook(&mut self, tick: &Tick) -> bool {
        // The screen and the palette kept (+06E38, +0A69E), the palette black (+16EF2), the pointer off (+0541E),
        // `logbook.img` with its palette (+056C8 with 4) and the buffer copied (+09466).
        self.drawn.extend([
            Drawn::KeepScreen,
            Drawn::Darkened,
            Drawn::PointerOff,
            Drawn::Picture("logbook.img".into(), 4),
            Drawn::Copied,
        ]);
        self.mouse.update(&mut self.movement.buttons, tick);
        self.mouse.pointer_drawn(tick);
        self.drawn.push(Drawn::Poll(self.mouse.x, self.mouse.y));
        let name = format!("LOG.{:02}", self.games.slot);
        let log = rrc_runtime::original::saved(&name).unwrap_or_default();
        // logbook_show: the pointer off (+27EBD); an empty log's text, centred, and the buffer copied (+27F47).
        self.drawn.push(Drawn::PointerOff);
        if log.is_empty() {
            self.drawn.extend([
                Drawn::Centred {
                    font: crate::choice::FONT,
                    text: crate::choice::text(EMPTY),
                    x: EMPTY_AT.0,
                    y: EMPTY_AT.1,
                    colour: EMPTY_COLOUR,
                },
                Drawn::Copied,
            ]);
        } else {
            unported("a logbook with entries (ACD.EXE+27F15)");
        }
        self.logbook = Some(Logbook { log });
        self.run_logbook(tick, true)
    }

    /// `+27E3A`: an entry added to the log (`LOG.<save_slot>`): at 2000 bytes or more (`+27FDB`), its first entry
    /// is to be dropped (`+27F99`: up to the first `*` and it), but the file it would be written back to is named
    /// twice over and isn't made (quirk logbook_first_entry_never_dropped); then `&`, the date (`+01508`, from the
    /// game's minutes), a line feed, the text and ` *` appended (`+06D32` from its end).
    pub(crate) fn logbook_add(&mut self, text: &[u8]) {
        let name = format!("LOG.{:02}", self.games.slot);
        let mut log = rrc_runtime::original::saved(&name).unwrap_or_default();
        if log.len() >= 0x7D0 && !rrc_runtime::keeps("logbook_first_entry_never_dropped") {
            let cut = log.iter().position(|&b| b == b'*').map_or(log.len(), |i| i + 1);
            log.drain(..cut);
        }
        log.push(b'&');
        log.extend(crate::status::date_text(self.clock.minutes));
        log.push(b'\n');
        log.extend_from_slice(text);
        log.extend_from_slice(b" *");
        if let Err(e) = rrc_runtime::original::save(&name, &log) {
            unported(&format!("the logbook's entry: {e}"));
        }
    }

    /// A tick at the logbook's wait: its poll, and on. True when it closed.
    pub(crate) fn logbook_tick(&mut self, tick: &Tick) -> bool {
        if self.logbook.is_none() {
            unported("a wait in the logbook the port didn't open (a transplant into it)");
            return false;
        }
        self.run_logbook(tick, false)
    }

    /// The logbook's loop from its wait (reached in the pass: `arrived`, it is the next tick if the hit counts).
    fn run_logbook(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("logbook_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            match self.logbook_poll(tick) {
                Polled::Again => arrived = true,
                Polled::Closed => {
                    // The palette black (+25728), the screen back (+0A7A0) and copied, the palette faded back to the one
                    // kept (+05E3E). +25767: DS:0D39 | 80h, for `interface_redraw`.
                    self.drawn.extend([
                        Drawn::Black,
                        Drawn::ScreenBack,
                        Drawn::Copied,
                        Drawn::PaletteBack,
                    ]);
                    self.logbook = None;
                    self.interface.stale = true;
                    return true;
                }
            }
        }
    }

    /// `logbook_poll` (+2802C) once: the pointer off, the joystick's mouse (+2F501), update_mouse with the buttons
    /// it had kept, the pointer and the screen; then the ways out and the bar.
    fn logbook_poll(&mut self, tick: &Tick) -> Polled {
        let commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        let kept = commands.movement.buttons;
        commands.mouse.update(&mut commands.movement.buttons, tick);
        commands.mouse.pointer_drawn(tick);
        // The pointer drawn at the mouse and the buffer copied (+2804A, +2804F).
        self.drawn
            .push(Drawn::Poll(commands.mouse.x, commands.mouse.y));
        // A click stays down for it (quirk `logbook_click_stays`).
        if rrc_runtime::keeps("logbook_click_stays") {
            commands.movement.buttons |= kept;
        }
        if commands.joystick_button(0x20) {
            return Polled::Closed;
        }
        if tick
            .inputs
            .at_site("ACD.EXE+2805D")
            .u8_at("key_down", KEY_ESC)
            != 0
        {
            return Polled::Closed;
        }
        if self.movement.buttons == 0 {
            return Polled::Again;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if !(BAR_Y.0..=BAR_Y.1).contains(&y) || !(BAR_X.0..=BAR_X.1).contains(&x) {
            return Polled::Again;
        }
        if x <= MORE_TO {
            // +280A2: More... finds the log's next entry (+09CAC); with none, nothing.
            if self.logbook.as_ref().is_some_and(|l| !l.log.is_empty()) {
                unported("the logbook's next page (ACD.EXE+280BA)");
            }
            return Polled::Again;
        }
        if x < CLOSE_FROM {
            return Polled::Again;
        }
        Polled::Closed
    }
}
