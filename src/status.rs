//! The status (`key_s_action`, ACD.EXE+258D1: S, or the bar's fourth button): "You are in %s. It is %s. The date
//! is %s. You are currently carrying %d kg out of %d kg." (DS:5B7B) formatted into DS:941E (the place +16757, the
//! weight +173E5 from `player_record`+59, the time +01508 and the date +01486 from `game_minutes`) and drawn in a
//! text box (the presentation's, not yet). The pass then waits in it, with no sync point: update_mouse and the
//! joystick's mouse while a button is down (+25950); then the joystick's buttons, Esc (`key_down[1]`, read at
//! +2596F) or a click (`move_buttons` & 3) ends it, the click once let go (+2597D).

use rrc_runtime::Tick;

use crate::commands::Commands;
use crate::{Arena, unported};

/// The mouse's read in update_mouse, where the late reads say when the original's waits ended.
const MOUSE_READ: &str = "ACD.EXE+09017";
const KEY_ESC: usize = 1;

impl Arena {
    /// `key_s_action` (+258D1): the status shown, and its waits.
    pub(crate) fn status(&mut self, tick: &Tick) {
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        let buttons = |c: &mut Commands| {
            c.mouse.update(&mut c.movement.buttons, tick);
            c.movement.buttons & 3
        };
        let ran_out = || {
            let out = tick.inputs.read_out(MOUSE_READ);
            if out {
                unported("the status's wait, which the original left otherwise");
            }
            out
        };
        while buttons(&mut commands) != 0 {
            if ran_out() {
                return;
            }
        }
        loop {
            if commands.joystick_button(0xFF) {
                return;
            }
            let down = buttons(&mut commands);
            if tick
                .inputs
                .at_site("ACD.EXE+2596F")
                .u8_at("key_down", KEY_ESC)
                != 0
            {
                return;
            }
            if down != 0 {
                break;
            }
            if ran_out() {
                return;
            }
        }
        while buttons(&mut commands) != 0 {
            if ran_out() {
                return;
            }
        }
    }
}
