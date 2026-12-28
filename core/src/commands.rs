//! `command_keys` (ACD.EXE+0481E), after `move_player`: the keys that aren't movement, and the walk's
//! slowing. `key_pressed` reports a key once a press (`keys_seen`); `hotkeys` (ACD.EXE+25520) checks
//! one a pass, in order, and Esc opens the game menu, whose wait for a click runs inside the pass (the
//! cell session's tick 17 to 18 is 25 s of it). The joystick, read with them, isn't ported: the session
//! has none.

use rrc_runtime::actions::Action;

use crate::actions;
use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::combat::Weapon;
use crate::movement::{Mouse, Movement};
use crate::{Flags, Player};

/// Scan codes.
const KEY_ESC: usize = 0x01;
const KEY_SHIFT_LEFT: usize = 0x2A;
const KEY_SHIFT_RIGHT: usize = 0x36;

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
        if self.key_pressed(tick, actions::FASTER) {
            if self.keys.speed == 0 {
                // A byte decremented below 0 is set back to 0, with no message.
            } else {
                self.keys.speed -= 1;
                text = Some(0x8925);
            }
        }
        if self.key_pressed(tick, actions::SLOWER) {
            self.keys.speed += 1;
            if self.keys.speed < 10 {
                text = Some(0x8938);
            } else {
                self.keys.speed = 9;
            }
        }
        if self.key_pressed(tick, actions::PIXELATION) {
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
        if self.key_pressed(tick, actions::MENU) || self.joystick_button(0x20) {
            return Hotkey::Menu;
        }
        // A, or the joystick's first button: ready the weapon or put it away, as the crossed swords.
        let ready = if self.key_pressed(tick, actions::READY) {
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
        if self.key_pressed(tick, actions::CAST) {
            // +2568D: cast_spell unless player_flags & 8 (none to cast).
            if self.player.flags & 8 == 0 {
                return Hotkey::Cast;
            }
        } else if self.key_pressed(tick, actions::STEAL) {
            return Hotkey::Steal;
        } else if self.key_pressed(tick, actions::STATUS) {
            return Hotkey::Status;
        } else if self.key_pressed(tick, actions::USE) {
            return Hotkey::Use;
        } else if self.key_pressed(tick, actions::MAP) || self.joystick_button(0x10) {
            let shift = |key: usize, site: &str| tick.inputs.at_site(site).u8_at("key_down", key);
            if shift(KEY_SHIFT_LEFT, "ACD.EXE+255B3") | shift(KEY_SHIFT_RIGHT, "ACD.EXE+255B6") != 0
            {
                return Hotkey::WorldMap;
            } else {
                return Hotkey::Automap;
            }
        } else if self.key_pressed(tick, actions::SHEET) || self.joystick_button(8) {
            return Hotkey::Sheet;
        } else if self.key_pressed(tick, actions::COMPASS) {
            // The compass (ACD.EXE+04D7C draws it).
            self.player.state ^= 0x2000;
        } else if self.key_pressed(tick, actions::LOGBOOK) {
            return Hotkey::Logbook;
        } else if self.key_pressed(tick, actions::REST) {
            return Hotkey::Rest;
        }
        Hotkey::None
    }

    /// `command_keys` after `hotkeys` (ACD.EXE+0495A): F2 and F3. True when F2 was pressed: the player's cell in the
    /// status line (`Arena::position_told`). F3 (`+0499B`) the next of the hit's modes in `options` bits 1 and 2 (0,
    /// 1, 2, then 0 again), its name (DS:8816's: "Normal roll.", "Severe roll.", "Cross hatch.") the returned mode's
    /// status line for 10 passes.
    pub fn function_keys(&mut self, tick: &Tick, options: &mut u8) -> (bool, Option<u8>) {
        let where_ = self.key_pressed(tick, actions::WHERE);
        let mut mode = None;
        if self.key_pressed(tick, actions::F3) {
            let next = (*options >> 1).wrapping_add(1);
            let next = if next < 3 { next } else { 0 };
            *options = (*options & 0xF9) | (next << 1);
            mode = Some(next);
        }
        (where_, mode)
    }

    /// `command_keys` after the view's pick (ACD.EXE+04A28): N held toggles DS:8725 each pass, which only `+04A34`
    /// reads, to call `+15390`, an empty function (`ret far`): it changes nothing the game does, and the port keeps
    /// no byte for it.
    pub fn held_keys(&mut self, _tick: &Tick) {}

    /// `command_keys` after the arrival's text (ACD.EXE+04B3A): Alt and F5 held (`+04B48`), and B, Q and X held
    /// (`+04B7F`: DS:8812 toggled, each pass they are). Their keys as read, `(alt_f5, b_q_x)`.
    pub fn cheat_keys(&mut self, tick: &Tick) -> (bool, bool) {
        let down = |key: usize, site: &str| tick.inputs.at_site(site).u8_at("key_down", key) != 0;
        let alt_f5 = down(0x38, "ACD.EXE+04B3A") && down(0x3F, "ACD.EXE+04B41");
        let b_q_x =
            down(0x30, "ACD.EXE+04B6A") && down(0x10, "ACD.EXE+04B71") && down(0x2D, "ACD.EXE+04B78");
        (alt_f5, b_q_x)
    }

    /// `command_keys`' end (ACD.EXE+04CE7): `game_speed` times a spin while `timer_count` is at `pass_start_count`
    /// (+04CF4: time alone, no state), each after the first with the count one up (+04CF0): it jumps into its first
    /// spin (+04CEE), so speed n puts the count n - 1 on (quirk `speed_wait_one_short`; fixed, n). world_loop's wait
    /// by `pass_start_count` (+0A428) waits out the rest.
    pub fn speed_wait(&mut self, pass_start: &mut u16) {
        let speed = u16::from(self.keys.speed);
        let counted = if rrc_runtime::keeps("speed_wait_one_short") { speed.saturating_sub(1) } else { speed };
        *pass_start = pass_start.wrapping_add(counted);
    }

    /// `key_pressed` (ACD.EXE+259D8): the key is down and wasn't reported since it went down.
    pub(crate) fn key_pressed(&mut self, tick: &Tick, action: &Action) -> bool {
        let Some(key) = action.key() else {
            return false;
        };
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
        // +16FA2: the pointer drawn at the mouse, the driver put there.
        self.mouse.pointer_drawn(tick);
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
