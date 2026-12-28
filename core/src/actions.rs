//! The game's actions (Rrecreate D162): what the player does in the world, each the key the original's input code
//! reads for it, `move_player`'s (+286ED on) and `command_keys`' (+0481E on, the hotkeys +25520). A player binds them to
//! other keys on the settings' page, where these are its lines (Rrecreate D312; `arena play --actions` lists them), and
//! each still comes as the original's own keys. The screens' own keys (a list's arrows, Enter, Esc to leave) are read as
//! keys, there and by the page alike: `Arena::commands` says where the actions are the player's.

use rrc_runtime::actions::{Action, Pc};

const UP: Pc = Pc::GreyKey(0x48);
const DOWN: Pc = Pc::GreyKey(0x50);
const LEFT: Pc = Pc::GreyKey(0x4B);
const RIGHT: Pc = Pc::GreyKey(0x4D);
const CTRL: Pc = Pc::Key(0x1D);
const SHIFT: Pc = Pc::Key(0x2A);
const M: Pc = Pc::Key(0x32);
const C: Pc = Pc::Key(0x2E);

pub const ACTIONS: &[Action] = &[
    // +286ED, +28713.
    Action { name: "forward", pc: &[UP], what: "Walk forward" },
    Action { name: "back", pc: &[DOWN], what: "Walk back" },
    // The turns with Ctrl (+2873E, +2877E).
    Action { name: "step_left", pc: &[CTRL, LEFT], what: "Step left" },
    Action { name: "step_right", pc: &[CTRL, RIGHT], what: "Step right" },
    // +28737, +28777.
    Action { name: "turn_left", pc: &[LEFT], what: "Turn left" },
    Action { name: "turn_right", pc: &[RIGHT], what: "Turn right" },
    Action { name: "sidestep", pc: &[CTRL], what: "Held, the turns step aside" },
    // +283C9.
    Action { name: "jump", pc: &[Pc::Key(0x24)], what: "Jump" },
    Action { name: "ready", pc: &[Pc::Key(0x1E)], what: "Ready weapon" },
    Action { name: "cast", pc: &[C], what: "Cast a spell" },
    // `cast_spell` (+2598A) with Shift: the last spell, no list.
    Action { name: "cast_again", pc: &[SHIFT, C], what: "Cast it again" },
    Action { name: "use", pc: &[Pc::Key(0x16)], what: "Use item" },
    Action { name: "steal", pc: &[Pc::Key(0x19)], what: "Steal" },
    Action { name: "status", pc: &[Pc::Key(0x1F)], what: "Status" },
    Action { name: "sheet", pc: &[Pc::Key(0x3B)], what: "Character" },
    Action { name: "logbook", pc: &[Pc::Key(0x26)], what: "Logbook" },
    Action { name: "map", pc: &[M], what: "Automap" },
    // +255B3.
    Action { name: "world_map", pc: &[SHIFT, M], what: "World map" },
    Action { name: "rest", pc: &[Pc::Key(0x13)], what: "Rest" },
    Action { name: "menu", pc: &[Pc::Key(0x01)], what: "Game menu" },
    Action { name: "compass", pc: &[Pc::Key(0x42)], what: "Compass on or off" },
    // The player's place in the status line; the hit's shake (`+0499B`: `options` bits 1 and 2).
    Action { name: "where", pc: &[Pc::Key(0x3C)], what: "Where you are" },
    Action { name: "f3", pc: &[Pc::Key(0x3D)], what: "Hit effect" },
    Action { name: "pixelation", pc: &[Pc::Key(0x3E)], what: "Pixelation" },
    Action { name: "faster", pc: &[Pc::Key(0x0D)], what: "Game faster" },
    Action { name: "slower", pc: &[Pc::Key(0x0C)], what: "Game slower" },
];

pub const FORWARD: &Action = &ACTIONS[0];
pub const BACK: &Action = &ACTIONS[1];
pub const TURN_LEFT: &Action = &ACTIONS[4];
pub const TURN_RIGHT: &Action = &ACTIONS[5];
pub const SIDESTEP: &Action = &ACTIONS[6];
pub const JUMP: &Action = &ACTIONS[7];
pub const READY: &Action = &ACTIONS[8];
pub const CAST: &Action = &ACTIONS[9];
pub const USE: &Action = &ACTIONS[11];
pub const STEAL: &Action = &ACTIONS[12];
pub const STATUS: &Action = &ACTIONS[13];
pub const SHEET: &Action = &ACTIONS[14];
pub const LOGBOOK: &Action = &ACTIONS[15];
pub const MAP: &Action = &ACTIONS[16];
pub const REST: &Action = &ACTIONS[18];
pub const MENU: &Action = &ACTIONS[19];
pub const COMPASS: &Action = &ACTIONS[20];
pub const WHERE: &Action = &ACTIONS[21];
pub const F3: &Action = &ACTIONS[22];
pub const PIXELATION: &Action = &ACTIONS[23];
pub const FASTER: &Action = &ACTIONS[24];
pub const SLOWER: &Action = &ACTIONS[25];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_actions_are_the_keys_the_original_reads() {
        assert!(rrc_runtime::actions::check(ACTIONS).is_ok());
        let names = [
            (FORWARD, "forward"),
            (BACK, "back"),
            (TURN_LEFT, "turn_left"),
            (TURN_RIGHT, "turn_right"),
            (SIDESTEP, "sidestep"),
            (JUMP, "jump"),
            (READY, "ready"),
            (CAST, "cast"),
            (USE, "use"),
            (STEAL, "steal"),
            (STATUS, "status"),
            (SHEET, "sheet"),
            (LOGBOOK, "logbook"),
            (MAP, "map"),
            (REST, "rest"),
            (MENU, "menu"),
            (COMPASS, "compass"),
            (WHERE, "where"),
            (F3, "f3"),
            (PIXELATION, "pixelation"),
            (FASTER, "faster"),
            (SLOWER, "slower"),
        ];
        assert!(names.iter().all(|(a, n)| a.name == *n));
        // The others are two of these keys together.
        assert_eq!(ACTIONS.iter().filter(|a| a.pc.len() == 1).count(), names.len());
        // The arrows are read at their scan codes' places, the keypad's and the grey ones alike.
        assert_eq!((FORWARD.key(), TURN_LEFT.key(), MENU.key()), (Some(72), Some(75), Some(1)));
    }
}
