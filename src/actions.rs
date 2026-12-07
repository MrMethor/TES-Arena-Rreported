//! The game's actions (Rrecreate D162): what the player does in the world, each the key the original's input code
//! reads for it, `move_player`'s (+286ED on) and `command_keys`' (+0481E on, the hotkeys +25520). The platform binds
//! them to the host's keys (`arena play --controls FILE`; `arena play --actions` lists them), and each still comes
//! as the original's own key. The screens' own keys (a list's arrows, Enter, Esc to leave) and the Shift that makes
//! M the world map are read as keys.

use rrc_runtime::actions::{Action, Pc};

pub const ACTIONS: &[Action] = &[
    Action { name: "forward", pc: Pc::GreyKey(0x48), what: "walk forward (+286ED)" },
    Action { name: "back", pc: Pc::GreyKey(0x50), what: "walk back (+28713)" },
    Action { name: "turn_left", pc: Pc::GreyKey(0x4B), what: "turn left; with sidestep, a step left (+28737)" },
    Action { name: "turn_right", pc: Pc::GreyKey(0x4D), what: "turn right; with sidestep, a step right (+28777)" },
    Action { name: "sidestep", pc: Pc::Key(0x1D), what: "held, the turns step aside (Ctrl: +2873E, +2877E)" },
    Action { name: "menu", pc: Pc::Key(0x01), what: "the game menu (Esc)" },
    Action { name: "ready", pc: Pc::Key(0x1E), what: "the weapon readied or put away (A)" },
    Action { name: "cast", pc: Pc::Key(0x2E), what: "cast a spell (C)" },
    Action { name: "steal", pc: Pc::Key(0x19), what: "steal (P)" },
    Action { name: "status", pc: Pc::Key(0x1F), what: "the status (S)" },
    Action { name: "use", pc: Pc::Key(0x16), what: "use an item (U)" },
    Action { name: "map", pc: Pc::Key(0x32), what: "the automap; with Shift, the world map (M)" },
    Action { name: "sheet", pc: Pc::Key(0x3B), what: "the character sheet (F1)" },
    Action { name: "compass", pc: Pc::Key(0x42), what: "the compass shown or not (F8)" },
    Action { name: "logbook", pc: Pc::Key(0x26), what: "the logbook (L)" },
    Action { name: "rest", pc: Pc::Key(0x13), what: "rest or camp (R)" },
    Action { name: "faster", pc: Pc::Key(0x0D), what: "the game faster (=)" },
    Action { name: "slower", pc: Pc::Key(0x0C), what: "the game slower (-)" },
    Action { name: "pixelation", pc: Pc::Key(0x3E), what: "pixelation toggled (F4)" },
    Action { name: "where", pc: Pc::Key(0x3C), what: "the player's place as a message (F2)" },
    Action { name: "f3", pc: Pc::Key(0x3D), what: "F3: DS:05E4's bits 1 and 2, and a message" },
    Action { name: "jump", pc: Pc::Key(0x24), what: "jump (J: +283C9; the jump itself not ported)" },
];

pub const FORWARD: &Action = &ACTIONS[0];
pub const BACK: &Action = &ACTIONS[1];
pub const TURN_LEFT: &Action = &ACTIONS[2];
pub const TURN_RIGHT: &Action = &ACTIONS[3];
pub const SIDESTEP: &Action = &ACTIONS[4];
pub const MENU: &Action = &ACTIONS[5];
pub const READY: &Action = &ACTIONS[6];
pub const CAST: &Action = &ACTIONS[7];
pub const STEAL: &Action = &ACTIONS[8];
pub const STATUS: &Action = &ACTIONS[9];
pub const USE: &Action = &ACTIONS[10];
pub const MAP: &Action = &ACTIONS[11];
pub const SHEET: &Action = &ACTIONS[12];
pub const COMPASS: &Action = &ACTIONS[13];
pub const LOGBOOK: &Action = &ACTIONS[14];
pub const REST: &Action = &ACTIONS[15];
pub const FASTER: &Action = &ACTIONS[16];
pub const SLOWER: &Action = &ACTIONS[17];
pub const PIXELATION: &Action = &ACTIONS[18];
pub const WHERE: &Action = &ACTIONS[19];
pub const F3: &Action = &ACTIONS[20];
pub const JUMP: &Action = &ACTIONS[21];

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
            (MENU, "menu"),
            (READY, "ready"),
            (CAST, "cast"),
            (STEAL, "steal"),
            (STATUS, "status"),
            (USE, "use"),
            (MAP, "map"),
            (SHEET, "sheet"),
            (COMPASS, "compass"),
            (LOGBOOK, "logbook"),
            (REST, "rest"),
            (FASTER, "faster"),
            (SLOWER, "slower"),
            (PIXELATION, "pixelation"),
            (WHERE, "where"),
            (F3, "f3"),
            (JUMP, "jump"),
        ];
        assert!(names.iter().all(|(a, n)| a.name == *n));
        assert_eq!(names.len(), ACTIONS.len());
        // The arrows are read at their scan codes' places, the keypad's and the grey ones alike.
        assert_eq!((FORWARD.key(), TURN_LEFT.key(), MENU.key()), (Some(72), Some(75), Some(1)));
    }
}
