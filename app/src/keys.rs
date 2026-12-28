//! The keys a player can take for the game's actions at once, beside the original's own (Rrecreate D312).

use rrc_platform::controls::{Keys, Preset};

/// The letters' cross to walk and step by, the arrows to turn, and what those letters did on the keys beside them.
const WASD: Preset = Preset {
    name: "WASD",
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

pub const KEYS: Keys = Keys { says: "The keys hold while you walk about.", presets: &[WASD] };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_are_the_game_s_actions() {
        for preset in KEYS.presets {
            preset.bound(arena_core::actions::ACTIONS).unwrap();
        }
    }
}
