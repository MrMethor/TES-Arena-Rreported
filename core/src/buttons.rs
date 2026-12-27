//! Screens of buttons (`button_screen`, ACD.EXE+17634): the main menu's, the character sheet's, ... A table of
//! buttons (62h bytes each: x, y, width, height, a key at +59h, a far handler at +5Eh) run round after round: the
//! pointer taken off and drawn again (`+0541E`, `+05454`), DS:B7C4's bit 0 off; each round `button_index` 0, the
//! key queue emptied and, unless DS:B7C4 & 4, the buttons waited for to be let go (`+17761`, no sync point: the
//! late reads say when), then polls (`+17731`, the sync point `button_wait`) until a button is down or a key comes;
//! the first button whose key is the key (in capitals) or under the mouse with a button down runs its handler
//! (after the buttons are let go, again unless & 4), `button_index` its place (else how many there are); DS:B7C4
//! & 1 ends it.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// A screen of buttons, by the table its caller gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    /// The main menu (`+010C9`, 3276:6300): Load Saved Game (L), Start New Game (S), Exit (E), each closing it.
    MainMenu,
    /// The character sheet's first page (3276:52B0): Next Page, Done.
    First,
    /// The character sheet's equipment page (3276:57D8): the list, its arrows, Drop, Exit, Spellbook.
    Equipment,
    /// Drop's "Drop what?" (`+13C65`): the equipment page's first five buttons, the list's click closing it.
    DropWhat,
    /// The creation's attributes (`+12B6F`, 3276:5312): Done (Esc), the eight attributes (S I W A D E P L), the
    /// arrows beside the one picked (which move: `+12E05` writes their y), the name.
    Attributes,
    /// The creation's face (`+14505`, 3276:5E90): the portrait (F: the next), Done (Esc, `+14600`).
    Face,
}

impl Screen {
    /// Its table in the program and how many buttons.
    fn table(self) -> (u32, usize) {
        match self {
            Screen::MainMenu => (0x38A60, 3),
            Screen::First => (0x37A10, 2),
            Screen::Equipment => (0x37F38, 6),
            Screen::DropWhat => (0x37F38, 5),
            Screen::Attributes => (0x37A72, 11),
            Screen::Face => (0x385F0, 2),
        }
    }
}

/// A button's rectangle and key.
struct Button {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    key: u8,
}

fn buttons(screen: Screen) -> Vec<Button> {
    let (at, n) = screen.table();
    let program = rrc_runtime::original::program();
    (0..n as u32)
        .map(|i| {
            let e = program.u16s(at + 0x62 * i, 4);
            Button {
                x: e[0],
                y: e[1],
                width: e[2],
                height: e[3],
                key: program.bytes(at + 0x62 * i + 0x59, 1)[0],
            }
        })
        .collect()
}

/// `button_flags`' bits: the screen of buttons ends; its rounds don't wait for the buttons to be let go.
pub const CLOSE: u8 = 1;
pub const NO_RELEASE: u8 = 4;
/// The reads of update_mouse in two refreshes of a wait that does nothing else, about (`+17761`: 51276 in 61
/// refreshes): a wait past them showed the screen it left.
pub const HELD_READS: u32 = 1700;

/// The screens of buttons: `button_flags` (DS:B7C4), `button_index` (DS:B7C6), and the screens open, the
/// innermost last (the port's own, unmapped).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Buttons {
    pub flags: u8,
    pub index: u16,
    #[serde(default)]
    pub screens: Vec<Screen>,
    /// The button the mouse's now held went down on, for `held_button_slides` fixed (the port's own): its place and one,
    /// past them all for none; 0, not held.
    #[serde(default)]
    pub pressed: u8,
}

/// The poll: one more round, or what came (a key, 0 for a button).
enum Polled {
    Again,
    Came(u8),
}

impl Arena {
    /// `+17634`'s start: DS:B7C4's close bit off, the screen pushed.
    pub(crate) fn enter(&mut self, screen: Screen) {
        self.buttons.flags &= !CLOSE;
        self.buttons.screens.push(screen);
    }

    /// The screen of buttons innermost.
    pub(crate) fn innermost(&self) -> Option<Screen> {
        self.buttons.screens.last().copied()
    }

    /// The rounds of the innermost screen of buttons: from its round's start (`at_wait` false) or its poll. True
    /// when the outermost closed (what opened it goes on).
    pub(crate) fn run_buttons(&mut self, tick: &Tick, mut at_wait: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut arrived = false;
        loop {
            if !at_wait {
                self.round_begun(tick);
                at_wait = true;
                arrived = true;
            }
            if arrived {
                if self.arrives("button_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            let key = match self.button_poll(tick) {
                Polled::Again => {
                    arrived = true;
                    continue;
                }
                Polled::Came(key) => key,
            };
            let Some(screen) = self.innermost() else {
                return true;
            };
            let hit = self.button_held(screen, self.button_hit(screen, key));
            self.buttons.index = hit.map_or(buttons(screen).len(), |i| i) as u16;
            if let Some(i) = hit {
                // The screen as the poll drew it, the pointer on the button, while the button is held: a picture between
                // ticks once the release wait went through two refreshes' reads (Rrecreate D269: sheetartifact's Next
                // Page, its release at the 51276th read, 61 refreshes).
                let clicked = self.movement.buttons != 0 && self.buttons.flags & NO_RELEASE == 0;
                if self.buttons.flags & NO_RELEASE == 0 && self.buttons_let_go(tick) >= HELD_READS {
                    self.drawn.push(crate::drawn::Drawn::Held);
                }
                // Let go off it, it acts all the same (quirk `press_acts_let_go_elsewhere`; fixed, it doesn't).
                if clicked && !rrc_runtime::keeps("press_acts_let_go_elsewhere") && self.button_under(screen) != Some(i)
                {
                    self.buttons.index = buttons(screen).len() as u16;
                    at_wait = false;
                    continue;
                }
                self.button_handler(screen, i, tick);
                // A handler waiting at a sync point of its own (the sheet's Drop's question, a spell's page, the
                // attributes' name's editor): the pass ends there.
                if self.sheet_handler_waits() || self.creating.renaming.is_some() {
                    return false;
                }
                // A screen opened by the handler starts its rounds.
                if self.innermost() != Some(screen) {
                    at_wait = false;
                    continue;
                }
                // Ended: the screen closes, and what opened it goes on (a handler's wait it reaches ends the pass).
                while self.buttons.flags & CLOSE != 0 {
                    if self.close_screen(tick) {
                        return true;
                    }
                    if self.sheet_handler_waits() {
                        return false;
                    }
                }
            }
            at_wait = false;
        }
    }

    /// A round's start: `button_index` 0 (+17652), the key queue emptied (+17722: `+0710E`); unless DS:B7C4 & 4, the
    /// buttons let go (`+17761`).
    pub(crate) fn round_begun(&mut self, tick: &Tick) {
        self.buttons.index = 0;
        crate::editor::empty_key_queue(tick);
        if self.buttons.flags & NO_RELEASE == 0 {
            self.buttons_let_go(tick);
        }
    }

    /// `+17731`: update_mouse and the joystick's mouse, the pointer drawn and the screen copied (the
    /// presentation's); a button down, or a key from the queue (`+07138`), else round again.
    fn button_poll(&mut self, tick: &Tick) -> Polled {
        self.mouse.update(&mut self.movement.buttons, tick);
        // +17742: the pointer moved to the mouse in the buffer, the buffer copied.
        self.pointer_kept();
        if self.keys.joystick != 0 {
            unported("the joystick moving the mouse (ACD.EXE+2F501)");
        }
        self.mouse.pointer_drawn(tick);
        if self.movement.buttons != 0 {
            return Polled::Came(0);
        }
        self.buttons.pressed = 0;
        match crate::editor::take_key(tick) {
            Some(k) if k != 0 => Polled::Came(k),
            _ => Polled::Again,
        }
    }

    /// `+176B5`, `+176CD`: the first button whose key is the key (a small letter as its capital), or with a
    /// button down whose rectangle holds the mouse.
    fn button_hit(&self, screen: Screen, key: u8) -> Option<usize> {
        let key = if key.is_ascii_lowercase() {
            key - 0x20
        } else {
            key
        };
        let down = self.movement.buttons != 0;
        self.placed(screen).iter().position(|b| (key != 0 && b.key == key) || (down && self.mouse_on(b)))
    }

    /// The button the mouse is on, held or not.
    fn button_under(&self, screen: Screen) -> Option<usize> {
        self.placed(screen).iter().position(|b| self.mouse_on(b))
    }

    /// The screen's buttons, the attributes' arrows where they are now.
    fn placed(&self, screen: Screen) -> Vec<Button> {
        let mut buttons = buttons(screen);
        if screen == Screen::Attributes
            && let Some(arrows) = buttons.get_mut(crate::attributes::ARROWS)
        {
            arrows.y = self.creating.arrows_y;
        }
        buttons
    }

    fn mouse_on(&self, b: &Button) -> bool {
        let (x, y) = (self.mouse.x, self.mouse.y);
        x >= b.x && y >= b.y && x <= b.x.wrapping_add(b.width) && y <= b.y.wrapping_add(b.height)
    }

    /// A round that doesn't wait for the mouse's buttons (DS:B7C4 & 4) acts on the button the mouse is on now, wherever it
    /// went down: held on the list's arrow and moved over an item, it picks the item (quirk `held_button_slides`; fixed,
    /// only the one it went down on, `None` for the others).
    fn button_held(&mut self, screen: Screen, hit: Option<usize>) -> Option<usize> {
        if self.movement.buttons == 0 {
            self.buttons.pressed = 0;
            return hit;
        }
        let on = hit.map_or(buttons(screen).len(), |i| i) as u8 + 1;
        let answered = self.buttons.pressed != 0;
        if !answered {
            self.buttons.pressed = on;
        }
        // The attributes' arrows, a round of theirs while the button is held (quirk `points_run_while_held`), and the
        // equipment's list's (`list_arrows_run_while_held`).
        let once = match (screen, hit) {
            (Screen::Attributes, Some(crate::attributes::ARROWS)) => !rrc_runtime::keeps("points_run_while_held"),
            (Screen::Equipment | Screen::DropWhat, Some(1 | 2)) => !rrc_runtime::keeps("list_arrows_run_while_held"),
            _ => false,
        };
        if answered && once {
            return None;
        }
        let slid = self.buttons.flags & NO_RELEASE != 0 && self.buttons.pressed != on;
        hit.filter(|_| !slid || rrc_runtime::keeps("held_button_slides"))
    }

    /// `+17761`: update_mouse while a button is down. No sync point: the late reads say when it was let go.
    /// The reads that found a button down.
    pub(crate) fn buttons_let_go(&mut self, tick: &Tick) -> u32 {
        let mut down = 0u32;
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons == 0 {
                self.buttons.pressed = 0;
                return down;
            }
            down = down.saturating_add(1);
            if tick.inputs.read_out("ACD.EXE+09017") {
                unported(
                    "a screen's wait for its button to be let go read out (ACD.EXE+17761; live: taken as let go)",
                );
                self.mouse.let_go(&mut self.movement.buttons, 0xFF);
                return down;
            }
        }
    }

    /// A button's handler, by its screen and place.
    fn button_handler(&mut self, screen: Screen, i: usize, tick: &Tick) {
        match screen {
            // +31596: each of the main menu's closes it.
            Screen::MainMenu => self.buttons.flags |= CLOSE,
            Screen::First | Screen::Equipment | Screen::DropWhat => self.sheet_button(screen, i, tick),
            Screen::Attributes => self.attributes_button(i, tick),
            // The portrait (+31596) closes it; Done (+14600): & FBh, closed, DS:1298 1.
            Screen::Face => {
                if i == 1 {
                    self.buttons.flags &= 0xFB;
                    self.creating.face_done = true;
                }
                self.buttons.flags |= CLOSE;
            }
        }
    }

    /// The innermost screen of buttons ended: popped, and what opened it goes on. True when the outermost closed.
    pub(crate) fn close_screen(&mut self, tick: &Tick) -> bool {
        match self.buttons.screens.pop() {
            Some(Screen::MainMenu | Screen::Attributes | Screen::Face) | None => true,
            Some(screen @ (Screen::First | Screen::Equipment | Screen::DropWhat)) => {
                self.sheet_screen_closed(screen, tick)
            }
        }
    }
}
