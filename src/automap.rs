//! The automap (`automap_key`, ACD.EXE+2587A: M; `automap`, +02CFE): the level's map drawn around the view's
//! place, and its own loop (+02DB5, the sync point `automap_wait`): the screen copied, update_mouse, the special
//! input device's moves (+2F6A5, DS:8BEC), then the joystick's button 10h, Esc (`key_down[1]`) or a click on the
//! exit's area (F0h-120h, A4h-BBh) leave it; a click on one of five buttons (DS:66CA's rectangles, DS:66F2's
//! handlers) scrolls the view and draws it again, with no wait for the release (held, it scrolls on); a click
//! elsewhere outside towns and the wilderness begins a note (`automap_note`, +031FE; not ported). It changes no mapped state of its own: its view and
//! drawing are the presentation's (not drawn yet).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::commands::Commands;
use crate::{Arena, header_word, unported};

/// `automap_buttons` (DS:66CA): five rectangles (x0, y0, x1, y1), the compass's up, down, right, left, middle.
const BUTTONS: u32 = 0x420CA;
/// The exit's area.
const EXIT_X: (u16, u16) = (0xF0, 0x120);
const EXIT_Y: (u16, u16) = (0xA4, 0xBB);
/// Esc's key.
const KEY_ESC: usize = 1;

/// The automap while it shows: the level it began on (DS:A889, the level number put back as it closes) and the
/// place the map is centred on (`automap_view`, DS:126C and DS:126E: x and y as moved_position's). The port's
/// own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Automap {
    pub level: u8,
    pub view: (i16, i16),
}

/// A poll of the automap's loop.
enum Polled {
    Again,
    Closed,
}

impl Arena {
    /// `automap_key` (+2587A): the pointer off, the clip's bottom 199 and DS:A91C 200 for it, and `automap`:
    /// DS:A866/A865 from `exit_walls`, DS:A888 & FDh, the level noted, the view at the player's place, its
    /// pictures read and drawn (+03796, +0377D, +02F10: the presentation's), then its loop. True when it closed
    /// in this pass.
    pub(crate) fn open_automap(&mut self, tick: &Tick) -> bool {
        let mut automap = Automap {
            level: self.level.number,
            view: (self.moved.x as i16, self.moved.y as i16),
        };
        self.automap_clamp(&mut automap);
        self.automap = Some(automap);
        self.run_automap(tick, true)
    }

    /// A tick at the automap's wait: its poll, and on. True when it closed.
    pub(crate) fn automap_tick(&mut self, tick: &Tick) -> bool {
        if self.automap.is_none() {
            unported("a wait in the automap the port didn't open (a transplant into it)");
            return false;
        }
        self.run_automap(tick, false)
    }

    /// The automap's loop from its wait (reached in the pass: `arrived`, it is the next tick if the hit counts).
    fn run_automap(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("automap_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            match self.automap_poll(tick) {
                Polled::Again => arrived = true,
                Polled::Closed => {
                    self.close_automap();
                    return true;
                }
            }
        }
    }

    /// `+02DB5` once: the screen copied, update_mouse, the special device's moves (DS:8BEC: not ported), DS:6700
    /// 1, then the ways out, the buttons and a click on the map.
    fn automap_poll(&mut self, tick: &Tick) -> Polled {
        let commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        commands.mouse.update(&mut commands.movement.buttons, tick);
        if commands.joystick_button(0x10) {
            return Polled::Closed;
        }
        // +036B6: the pointer over the map (the presentation's).
        if tick
            .inputs
            .at_site("ACD.EXE+02E20")
            .u8_at("key_down", KEY_ESC)
            != 0
        {
            return Polled::Closed;
        }
        if self.movement.buttons & 3 == 0 {
            return Polled::Again;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if (EXIT_X.0..=EXIT_X.1).contains(&x) && (EXIT_Y.0..=EXIT_Y.1).contains(&y) {
            return Polled::Closed;
        }
        let rects = rrc_runtime::original::program().u16s(BUTTONS, 5 * 4);
        if let Some(button) = rects
            .chunks_exact(4)
            .position(|r| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3])
        {
            // Its handler (`automap_scroll`), then +0377D and +02F10 draw the map again: the presentation's.
            self.automap_scroll(button);
            return Polled::Again;
        }
        if self.level.location_kind != 4
            && !(self.flags.world & 4 != 0 && self.flags.world2 & 0x200 != 0)
        {
            unported("a note on the automap (automap_note, ACD.EXE+031FE)");
        }
        Polled::Again
    }

    /// The buttons' handlers (`automap_handlers`, DS:66F2: `automap_up`, `_down`, `_right`, `_left`, `_centre`): up and down a cell (DS:126E -/+ 80h), right and left
    /// (DS:126C -/+ 80h), and back to the player's place (moved_position's x and y); each then `automap_clamp`.
    fn automap_scroll(&mut self, button: usize) {
        let Some(mut automap) = self.automap.take() else {
            return;
        };
        let (x, y) = &mut automap.view;
        match button {
            0 => *y = y.wrapping_sub(0x80),
            1 => *y = y.wrapping_add(0x80),
            2 => *x = x.wrapping_sub(0x80),
            3 => *x = x.wrapping_add(0x80),
            _ => automap.view = (self.moved.x as i16, self.moved.y as i16),
        }
        self.automap_clamp(&mut automap);
        self.automap = Some(automap);
    }

    /// `automap_clamp` (+03796): in a level at least 60 cells wide and 42 deep (the level header's +21 and +23,
    /// DS:C357 and DS:C359), the view kept from 15 cells inside its west and 10 inside its south (F00h, A7Fh) to
    /// 30 and 21 short of the far edges (the width times 80h less E80h, the depth's less A00h; there one cell
    /// back). Signed, as the original compares.
    fn automap_clamp(&self, automap: &mut Automap) {
        let (width, depth) = (
            header_word(&self.level, 21) as i16,
            header_word(&self.level, 23) as i16,
        );
        if width < 0x3C || depth < 0x2A {
            return;
        }
        let (x, y) = &mut automap.view;
        *x = (*x).max(0xF00);
        *y = (*y).max(0xA7F);
        let far = (width << 7).wrapping_sub(0xE80);
        if *x >= far {
            *x = far.wrapping_sub(0x80);
        }
        let far = (depth << 7).wrapping_sub(0xA00);
        if *y >= far {
            *y = far.wrapping_sub(0x80);
        }
    }

    /// `+02EAA`: its memory freed, the screen and palette back (+0A7A0), DS:8F96 and DS:8F98 0, the level number
    /// as it began; `automap_key`'s clip back and pointer_drawn & FFFEh.
    fn close_automap(&mut self) {
        if let Some(a) = self.automap.take() {
            self.level.number = a.level;
        }
    }
}
