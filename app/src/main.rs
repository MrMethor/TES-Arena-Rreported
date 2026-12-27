//! The port as it is played: its core, and its mods beside it (Rrecreate D303).

// On Windows its console is the player's to have or not (Rrecreate D284).
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    arena_core::main(arena_mods::all())
}
