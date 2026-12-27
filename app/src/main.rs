//! The port as it is played: its core, and beside it its mods (Rrecreate D303) and how its settings look (D309).

// On Windows its console is the player's to have or not (Rrecreate D284).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod look;

fn main() -> std::process::ExitCode {
    let look = Box::<look::Settings>::default();
    arena_core::main(rrc_platform::mods::Beside { mods: arena_mods::all(), look: Some(look) })
}
