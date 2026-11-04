//! `command_keys` (ACD.EXE+0481E), after `move_player`: the keys that aren't movement, and the walk's
//! slowing. `key_pressed` reports a key once a press (`keys_seen`); `hotkeys` (ACD.EXE+25520) checks
//! one a pass, in order, and Esc opens the game menu, whose wait for a click runs inside the pass (the
//! cell session's tick 17 to 18 is 25 s of it). The joystick, read with them, isn't ported: the session
//! has none.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::combat::Weapon;
use crate::movement::{Mouse, Movement};
use crate::{Flags, Player};

/// Scan codes.
const KEY_ESC: usize = 0x01;
const KEY_MINUS: usize = 0x0C;
const KEY_EQUALS: usize = 0x0D;
const KEY_R: usize = 0x13;
const KEY_U: usize = 0x16;
const KEY_P: usize = 0x19;
const KEY_A: usize = 0x1E;
const KEY_S: usize = 0x1F;
const KEY_L: usize = 0x26;
const KEY_SHIFT_LEFT: usize = 0x2A;
const KEY_C: usize = 0x2E;
const KEY_M: usize = 0x32;
const KEY_SHIFT_RIGHT: usize = 0x36;
const KEY_F1: usize = 0x3B;
const KEY_F2: usize = 0x3C;
const KEY_F3: usize = 0x3D;
const KEY_F4: usize = 0x3E;
const KEY_F8: usize = 0x42;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    /// `keys_seen`: by scan code, 1 once `key_pressed` reported the key down, until it is up.
    pub seen: Vec<u8>,
    /// `joystick`: nonzero, a joystick is read with the keys and the mouse.
    pub joystick: u8,
    /// `game_speed`: 0 to 9, timer counts `command_keys` waits at its end.
    pub speed: u8,
}

/// What `command_keys` sees and changes.
pub struct Commands<'a> {
    pub keys: &'a mut Keys,
    pub movement: &'a mut Movement,
    pub mouse: &'a mut Mouse,
    pub weapon: &'a mut Weapon,
    pub player: &'a mut Player,
    pub flags: &'a mut Flags,
}

impl Commands<'_> {
    /// `command_keys`' start (ACD.EXE+0481E): the game speed's keys and F4's pixelation. The status line's text
    /// they show for 10 passes, the last's: "Game speed FASTER" (DS:8925), "...SLOWER" (DS:8938), "Pixelation
    /// toggled" (DS:8911).
    pub fn first_keys(&mut self, tick: &Tick) -> Option<u16> {
        let mut text = None;
        if self.key_pressed(tick, KEY_EQUALS) {
            if self.keys.speed == 0 {
                // A byte decremented below 0 is set back to 0, with no message.
            } else {
                self.keys.speed -= 1;
                text = Some(0x8925);
            }
        }
        if self.key_pressed(tick, KEY_MINUS) {
            self.keys.speed += 1;
            if self.keys.speed < 10 {
                text = Some(0x8938);
            } else {
                self.keys.speed = 9;
            }
        }
        if self.key_pressed(tick, KEY_F4) {
            self.player.flags ^= 2;
            text = Some(0x8911);
        }
        text
    }

    /// The command keys (ACD.EXE+04896): with nothing moved this pass the walk slows by a quarter of its
    /// full share; the heap checked (+23B32), then `player_flags` 4000h cleared (+048BE: a loaded game's
    /// SAVEENGN can bring it).
    pub fn slow_down(&mut self) {
        if self.movement.buttons & 1 == 0
            && self.movement.input_flags & 0x2000 == 0
            && self.movement.jump == 0
        {
            self.movement.accel = self.movement.accel.saturating_sub(0x40);
        }
        self.player.flags &= !0x4000;
    }

    /// `hotkeys` (ACD.EXE+25520): the first of its keys pressed this pass does its thing; the game menu and the
    /// character sheet are screens the pass waits in.
    pub fn hotkeys(&mut self, tick: &Tick) -> Hotkey {
        if self.key_pressed(tick, KEY_ESC) || self.joystick_button(0x20) {
            return Hotkey::Menu;
        }
        // A, or the joystick's first button: ready the weapon or put it away, as the crossed swords.
        let ready = if self.key_pressed(tick, KEY_A) {
            true
        } else if self.read_joystick() & 1 != 0 {
            while self.read_joystick() & 1 != 0 {}
            true
        } else {
            false
        };
        if ready && self.flags.world2 & 0x4000 == 0 {
            self.movement.input_flags ^= 0x10;
            self.weapon.frame = 0x1E;
            return Hotkey::None;
        }
        if self.key_pressed(tick, KEY_C) {
            // +2568D: cast_spell unless player_flags & 8 (none to cast).
            if self.player.flags & 8 == 0 {
                return Hotkey::Cast;
            }
        } else if self.key_pressed(tick, KEY_P) {
            return Hotkey::Steal;
        } else if self.key_pressed(tick, KEY_S) {
            return Hotkey::Status;
        } else if self.key_pressed(tick, KEY_U) {
            return Hotkey::Use;
        } else if self.key_pressed(tick, KEY_M) || self.joystick_button(0x10) {
            let shift = |key: usize, site: &str| tick.inputs.at_site(site).u8_at("key_down", key);
            if shift(KEY_SHIFT_LEFT, "ACD.EXE+255B3") | shift(KEY_SHIFT_RIGHT, "ACD.EXE+255B6") != 0
            {
                return Hotkey::WorldMap;
            } else {
                return Hotkey::Automap;
            }
        } else if self.key_pressed(tick, KEY_F1) || self.joystick_button(8) {
            return Hotkey::Sheet;
        } else if self.key_pressed(tick, KEY_F8) {
            // The compass (ACD.EXE+04D7C draws it).
            self.player.state ^= 0x2000;
        } else if self.key_pressed(tick, KEY_L) {
            return Hotkey::Logbook;
        } else if self.key_pressed(tick, KEY_R) {
            return Hotkey::Rest;
        }
        Hotkey::None
    }

    /// `command_keys` after `hotkeys` (ACD.EXE+0495A): F2 and F3.
    pub fn function_keys(&mut self, tick: &Tick) {
        if self.key_pressed(tick, KEY_F2) {
            unported("F2: the player's cell as a message (ACD.EXE+04964)");
        }
        if self.key_pressed(tick, KEY_F3) {
            unported("F3: DS:05E4's bits 1 and 2, and a message (ACD.EXE+0499B)");
        }
    }

    /// `command_keys` after the view's pick (ACD.EXE+04A28): keys it reads without `key_pressed`, held.
    pub fn held_keys(&mut self, tick: &Tick) {
        let down = |key: usize, site: &str| tick.inputs.at_site(site).u8_at("key_down", key) != 0;
        if down(0x31, "ACD.EXE+04A28") {
            unported("N held: DS:8725 (ACD.EXE+04A2F)");
        }
        if down(0x38, "ACD.EXE+04B3A") && down(0x3F, "ACD.EXE+04B41") {
            unported("Alt F5 (ACD.EXE+04B48)");
        }
        if down(0x30, "ACD.EXE+04B6A") && down(0x10, "ACD.EXE+04B71") && down(0x2D, "ACD.EXE+04B78")
        {
            unported("B Q X held: DS:8812 (ACD.EXE+04B7F)");
        }
    }

    /// `command_keys`' end (ACD.EXE+04CE7): `game_speed` timer counts waited.
    pub fn speed_wait(&mut self) {
        if self.keys.speed != 0 {
            unported("the game speed's wait (ACD.EXE+04CF0)");
        }
    }

    /// `key_pressed` (ACD.EXE+259D8): the key is down and wasn't reported since it went down.
    fn key_pressed(&mut self, tick: &Tick, key: usize) -> bool {
        if tick.inputs.at_site("ACD.EXE+259DD").u8_at("key_down", key) == 0 {
            self.keys.seen[key] = 0;
            return false;
        }
        if self.keys.seen[key] != 0 {
            return false;
        }
        self.keys.seen[key] = 1;
        true
    }

    /// `read_joystick` (ACD.EXE+2F64D): its buttons (none without one).
    fn read_joystick(&self) -> u8 {
        if self.keys.joystick != 0 {
            unported("the joystick (ACD.EXE+11B29)");
        }
        0
    }

    /// `joystick_button` (ACD.EXE+2F742): a joystick button of `mask` pressed, once it is let go.
    pub fn joystick_button(&self, mask: u8) -> bool {
        if self.read_joystick() & mask == 0 {
            return false;
        }
        while self.read_joystick() & mask != 0 {}
        true
    }

    /// One poll of `wait_for_click` (ACD.EXE+16F91, the click tick's): the mouse read; a click where a button
    /// is down, or, with `player_state` & 2, Esc (x FFFF); either clears that bit. The pointer is drawn where
    /// the mouse is (the presentation's).
    pub fn poll_click(&mut self, tick: &Tick) -> Option<(u16, u16)> {
        self.mouse.update(&mut self.movement.buttons, tick);
        if self.keys.joystick != 0 {
            unported("the joystick moving the mouse (ACD.EXE+2F501)");
        }
        if self.player.state & 2 != 0
            && tick
                .inputs
                .at_site("ACD.EXE+16FB4")
                .u8_at("key_down", KEY_ESC)
                != 0
        {
            self.player.state &= !2;
            return Some((0xFFFF, self.mouse.y));
        }
        if self.movement.buttons != 0 {
            self.player.state &= !2;
            return Some((self.mouse.x, self.mouse.y));
        }
        None
    }
}

/// What the hotkeys opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    None,
    /// Esc: the game menu (`game_menu`).
    Menu,
    /// F1: the character sheet (`character_sheet`, +254DE).
    Sheet,
    /// M: the automap (`automap_key`, +2587A).
    Automap,
    /// Shift M: the world map (`world_map_key`, +257DF).
    WorldMap,
    /// L: the logbook (`logbook_key`, +256C3).
    Logbook,
    /// S: the status (`key_s_action`, +258D1), a box the pass waits in.
    Status,
    /// R: rest (`rest_key`, +25606).
    Rest,
    /// C: a spell cast (`cast_spell`, +2598A).
    Cast,
    /// P: the next pick steals (`key_p`, +25699).
    Steal,
    /// U: an item used (`key_u`, +2576D).
    Use,
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}
