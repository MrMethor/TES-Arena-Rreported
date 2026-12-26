//! The logbook (`logbook_key`, ACD.EXE+256C3: L, or the bar's logbook button): `logbook.img` over a copy of the
//! screen, then `logbook_show` (+27EB8) reads the running game's log, `LOG.<save_slot>` (two decimal digits,
//! +28013), into DS:9030's frame (cleared first, unless the file is missing) and shows it, or, missing or empty,
//! "Your logbook is empty." (DS:78EF), and waits (`logbook_poll`, +2802C, the sync point `logbook_wait`). Its loop
//! keeps the buttons it had (`move_buttons` ORed with them), so a click stays down for it: the joystick's button 20h,
//! Esc (`key_down[1]`) or the buttons down on the bottom bar's right (exit: x 107h-127h, y B4h-C3h) close it; on its
//! left (x 25h-4Ch) Print (+280A2: with a text, its lines to DOS's printer, and it closes; with none, nothing).
//! Closing: the palette black, the screen back (+0A7A0), DS:0D39 | 80h (the interface drawn again: the
//! presentation's).
//!
//! A log with entries (`+27F15`): each ` *` (an entry's end) made a line feed and a CR (+27F77), the text split at
//! its line feeds (+16794), and its pages drawn 13 lines each (+2810A) in DS:102E's font from (1Eh, 1Eh), 8 apart:
//! a line with `&` in its first three bytes (an entry's date) from after it in 10h, 8 lower, the next line 16 below;
//! the others in 49h. A page with lines after it shows More... and waits in the same poll: a click that doesn't close
//! turns the page (the page's background read back from LOG.$$$); one that would ends only the pages (quirk
//! logbook_exit_ends_paging_only), and logbook_show's poll follows.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::commands::Commands;
use crate::drawn::Drawn;
use crate::{Arena, unported};

/// The bottom bar's rows, its Print part and its exit part.
const BAR_Y: (u16, u16) = (0xB4, 0xC3);
const BAR_X: (u16, u16) = (0x25, 0x127);
const PRINT_TO: u16 = 0x4C;
const CLOSE_FROM: u16 = 0x107;
const KEY_ESC: usize = 1;
/// "Your logbook is empty." (DS:78EF), centred at (A0h, 64h) in DS:1026's font in 61h (DS:9288).
const EMPTY: u32 = 0x3BA00 + 0x78EF;
const EMPTY_AT: (u16, u16) = (0xA0, 0x64);
const EMPTY_COLOUR: u8 = 0x61;

/// "More..." (DS:78DF), at (10Eh, AAh) in 0Fh, as a page has lines after it.
const MORE: u32 = 0x3BA00 + 0x78DF;
const MORE_AT: (u16, u16) = (0x10E, 0xAA);
const MORE_COLOUR: u8 = 0x0F;
/// A page's lines (DS:137E, +27F2B), its first line's y and x, the lines' colours.
const PAGE_LINES: u16 = 13;
const LINE_X: u16 = 0x1E;
const LINE_Y: u16 = 0x1E;
const LINE_COLOUR: u8 = 0x49;
const DATE_COLOUR: u8 = 0x10;

/// The logbook while it shows: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Logbook {
    /// The log's bytes (`LOG.<save_slot>`), empty when it is missing.
    pub log: Vec<u8>,
    /// The log's file missing (`+0600C`'s carry): DS:9030's frame not cleared, left as the screens before had it.
    pub missing: bool,
    /// Its pages' loop (`+2810A`), waiting on a page with More...
    pub paging: Option<Paging>,
}

/// The pages' loop (`+2810A`) as it waits on a page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Paging {
    /// The next line (SI through the text, `+09CA0` leaving it past the line's NUL).
    pub next: usize,
    /// The count `+281B7` kept as More... was drawn: the next page's lines left (BX).
    pub left: u16,
    /// The pages' count, one less at each page turned (the stack's CX, `+281F3`).
    pub pages: u16,
    /// DS:1044 as the lines' copies left it (`+09CA0`, each with its NUL): a line's first three bytes are read
    /// for the date's `&`, past a short line's NUL too.
    pub copy: Vec<u8>,
}

/// A poll of the logbook's loop.
enum Polled {
    /// No button down: the poll goes round itself (`+28069`).
    Waiting,
    /// A button down that neither closes nor prints (no carry).
    Clicked,
    /// Carry: the joystick's button 20h, Esc, exit, or Print with a text.
    Closed,
}

/// `+27F77` and `+16794` over the log as `logbook_show` read it: the text to its first NUL, each `*` a CR with a line
/// feed in the byte before it, then split at its line feeds (each made a NUL). The lines and the pages' count (one,
/// and one more at each 13th line feed: DS:137E).
fn pages_of(log: &[u8]) -> (Vec<Vec<u8>>, u16) {
    let mut text: Vec<u8> = log.iter().copied().take_while(|&b| b != 0).collect();
    for i in 0..text.len() {
        if text[i] == b'*' {
            if i == 0 {
                unported("a log beginning with '*': +27F8D writes the line feed before DS:9030's frame");
            } else {
                text[i - 1] = b'\n';
            }
            text[i] = b'\r';
        }
    }
    let feeds = text.iter().filter(|&&b| b == b'\n').count();
    let lines = text.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
    (lines, 1 + (feeds / usize::from(PAGE_LINES)) as u16)
}

impl Arena {
    /// `logbook_key` (+256C3) up to its wait: the screen kept (+06E38, +0A69E), `logbook.img` drawn (+056C8),
    /// update_mouse (+25707) and the pointer drawn where it is (+077EC), then `logbook_show`'s log read. True when
    /// it closed in this pass.
    pub(crate) fn open_logbook(&mut self, tick: &Tick) -> bool {
        // +256E8: the clip the screen, again as it closes (+25762).
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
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
        let read = rrc_runtime::original::saved(&name);
        let missing = read.is_err();
        let log = read.unwrap_or_default();
        if log.len() >= 0xFA00 {
            unported("a log of FA00h bytes or more, read past DS:9030's frame (ACD.EXE+27F06)");
        }
        // logbook_show: the pointer off (+27EBD), DS:1034's tiles made current (+27EDB); an empty log's text, centred,
        // and the buffer copied (+27F47).
        self.drawn.extend([Drawn::PointerOff, Drawn::Tiles(crate::interface::BRASS)]);
        let mut paging = None;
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
        } else if log[0] != 0 {
            // +27F2B: 13 lines a page; the text made lines (+27F77, +16794), the pointer off (+27F39), the pages.
            let (lines, pages) = pages_of(&log);
            self.drawn.push(Drawn::PointerOff);
            paging = Some(Paging { next: 0, left: lines.len() as u16, pages, copy: Vec::new() });
        }
        // A text beginning with its NUL (+27F22): nothing drawn, logbook_show's poll.
        self.logbook = Some(Logbook { log, missing, paging });
        if self.logbook.as_ref().is_some_and(|l| l.paging.is_some()) && !self.page_drawn(tick) {
            self.pages_done();
        }
        self.run_logbook(tick, true)
    }

    /// The pages' loop left (`+28205`): logbook_show's own poll follows (`+27F67`).
    fn pages_done(&mut self) {
        if let Some(logbook) = self.logbook.as_mut() {
            logbook.paging = None;
        }
    }

    /// A page of the pages' loop (`+28123`): the buffer written to LOG.$$$ (`+28206`), the buttons let go
    /// (`+1775D`), then up to 13 lines (DS:A87E) as long as lines are left. True when More... is drawn and its poll
    /// waits; else the pages are done (`+281FA`: the buttons let go) and logbook_show's poll follows.
    fn page_drawn(&mut self, tick: &Tick) -> bool {
        self.drawn.push(Drawn::LogKept);
        self.buttons_let_go(tick);
        let Some(logbook) = self.logbook.as_mut() else {
            return false;
        };
        let (lines, _) = pages_of(&logbook.log);
        let Some(paging) = logbook.paging.as_mut() else {
            return false;
        };
        let mut drawn = Vec::new();
        let (mut y, mut on_page, mut left) = (LINE_Y, 0u16, paging.left);
        if left == 0 {
            unported("a logbook's page with no lines left: `loop` goes round from 0 (ACD.EXE+281AD)");
        }
        let count = loop {
            // +28135: a page full, the lines left counted for More...
            if on_page >= PAGE_LINES {
                break left;
            }
            on_page += 1;
            // +28153: the line copied into DS:1044 with its NUL (+09CA0), what is past it as before.
            let line = lines.get(paging.next).cloned().unwrap_or_else(|| {
                unported("a logbook's line past its text (ACD.EXE+28156)");
                Vec::new()
            });
            paging.next += 1;
            if paging.copy.len() < line.len() + 1 {
                paging.copy.resize(line.len() + 1, 0);
            }
            self.texts_first = line.first().copied().unwrap_or(0);
            paging.copy[..line.len()].copy_from_slice(&line);
            paging.copy[line.len()] = 0;
            // +28170: `&` at its first, second or third byte, the text from after it in 10h, 8 lower (DX pushed at
            // +28142 and popped after: the next line is 16 below, +281A2).
            let byte = |i: usize| {
                paging.copy.get(i).copied().unwrap_or_else(|| {
                    unported("DS:1044's bytes from before the logbook read for a line's `&` (ACD.EXE+28175)");
                    0
                })
            };
            let date = (0..3).find(|&i| byte(i) == b'&');
            let (colour, from, lower) = match date {
                Some(i) => (DATE_COLOUR, i + 1, 8),
                None => (LINE_COLOUR, 0, 0),
            };
            let text: Vec<u8> =
                paging.copy.get(from..).unwrap_or_default().iter().copied().take_while(|&b| b != 0).collect();
            drawn.push(Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour,
                texts: vec![(LINE_X, y + lower, text)],
            });
            y += 8;
            if colour == DATE_COLOUR {
                y += 8;
            }
            // +281AD: `loop`; at the text's end the pages' count less one (+281AF).
            left = left.wrapping_sub(1);
            if left == 0 {
                break paging.pages.wrapping_sub(1);
            }
        };
        self.drawn.extend(drawn);
        if count <= 1 {
            self.buttons_let_go(tick);
            return false;
        }
        // +281B7: More... and the buffer copied; logbook_poll.
        if let Some(paging) = self.logbook.as_mut().and_then(|l| l.paging.as_mut()) {
            paging.left = count;
        }
        self.drawn.extend([
            Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour: MORE_COLOUR,
                texts: vec![(MORE_AT.0, MORE_AT.1, crate::choice::text(MORE))],
            },
            Drawn::Copied,
        ]);
        true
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
            let paging = self.logbook.as_ref().is_some_and(|l| l.paging.is_some());
            let polled_now = self.logbook_poll(tick);
            arrived = true;
            match polled_now {
                Polled::Waiting => {}
                Polled::Clicked if !paging => {}
                Polled::Clicked => {
                    // +281DB: the pointer forgotten (pointer_drawn & FFFEh) and taken off, the page's background
                    // read back (+28230); the pages' count less one, at 0 the pages done (+281FA).
                    self.drawn.extend([Drawn::PointerForgotten, Drawn::PointerOff, Drawn::LogBack]);
                    let more = self.logbook.as_mut().and_then(|l| l.paging.as_mut()).is_some_and(|p| {
                        p.pages = p.pages.wrapping_sub(1);
                        p.pages != 0
                    });
                    if !more {
                        self.buttons_let_go(tick);
                    }
                    if !more || !self.page_drawn(tick) {
                        self.pages_done();
                    }
                }
                Polled::Closed if paging && rrc_runtime::keeps("logbook_exit_ends_paging_only") => {
                    // +281D9 to +281FB: the pages left, the buttons let go; logbook_show's poll follows.
                    self.buttons_let_go(tick);
                    self.pages_done();
                }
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
            return Polled::Waiting;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if !(BAR_Y.0..=BAR_Y.1).contains(&y) || !(BAR_X.0..=BAR_X.1).contains(&x) {
            return Polled::Clicked;
        }
        if x <= PRINT_TO {
            return self.printed(tick);
        }
        if x < CLOSE_FROM {
            return Polled::Clicked;
        }
        Polled::Closed
    }

    /// Print (`+280A2`): DS:9030's frame's text to its first NUL (`+09CAC`); with none, nothing. With one, as many
    /// lines as the frame's own 0FF5h counts (`+280C0`, DS the frame, not the data segment) from it (+16AC7: each to
    /// its NUL and a CR LF, to DOS's handle 4, PRN) and a form feed (DS:78D4), and
    /// carry. In Clockwork PRN is its NUL device: no write fails, so "Error while printing...." (DS:7908, +280DB)
    /// isn't drawn. The printer's lines are the run's own: the counted lines run over the text's line feeds
    /// made NULs, a page's end not among them (changes nothing: nothing reads them back).
    fn printed(&self, tick: &Tick) -> Polled {
        // The frame's first byte as the original's run has it here (+280AF), for a missing log's.
        let frame = tick.inputs.next_call("logbook_frame").and_then(|call| call.memory().first().copied());
        let Some(logbook) = self.logbook.as_ref() else {
            return Polled::Clicked;
        };
        // A missing log's frame isn't cleared (quirk logbook_print_reads_stale_frame): it holds what the last of the
        // screens sharing EMS context 1Fh left in it (a picture's rows, a template's text), which the port doesn't
        // keep. Played on its own, it takes Print to find nothing.
        if logbook.missing {
            if rrc_runtime::keeps("logbook_print_reads_stale_frame") {
                match frame {
                    Some(0) => {}
                    Some(_) => return Polled::Closed,
                    None => unported(
                        "Print with the log's file missing: DS:9030's frame as the screens before left it (ACD.EXE+280AF)",
                    ),
                }
            }
            return Polled::Clicked;
        }
        // The frame cleared and the log read into it (+27EFF, +27F06), made lines if its first byte isn't a NUL.
        let printable = pages_of(&logbook.log).0.first().is_some_and(|line| !line.is_empty());
        if printable { Polled::Closed } else { Polled::Clicked }
    }
}
