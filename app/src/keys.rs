//! The keys a player can take for the game's actions at once, beside the original's own (Rrecreate D312), and
//! those of its actions that begin with none (D314).

use rrc_platform::controls::{Keys, Preset};

/// The letters' cross to walk and step by, the arrows to turn, and what those letters did on the keys beside them.
const MODERN: Preset = Preset {
    name: "Modern",
    keys: &[
        ("forward", &["W", "Up"]),
        ("back", &["S", "Down"]),
        ("step_left", &["A", "Ctrl+Left"]),
        ("step_right", &["D", "Ctrl+Right"]),
        ("jump", &["Space", "J"]),
        ("ready", &["Q"]),
        ("use", &["E", "U"]),
        ("status", &["T"]),
    ],
};

/// What the settings' DISPLAY page sets (`Live::OPTIONS`).
const UNBOUND: &[&str] = &["compass", "where", "f3", "pixelation", "faster", "slower"];

pub const KEYS: Keys = Keys { says: "The keys hold while you walk about.", unbound: UNBOUND, presets: &[MODERN] };

#[cfg(test)]
mod tests {
    use arena_core::actions::ACTIONS;

    use super::*;

    #[test]
    fn the_presets_are_the_game_s_actions() {
        for preset in KEYS.presets {
            preset.bound((ACTIONS, KEYS)).unwrap();
        }
    }

    #[test]
    fn what_begins_with_no_key_is_an_action_too() {
        for name in UNBOUND {
            assert!(ACTIONS.iter().any(|action| action.name == *name), "{name}");
        }
    }
}
