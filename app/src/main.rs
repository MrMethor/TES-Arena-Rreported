//! The port's program on a PC.

// On Windows its console is the player's to have or not (Rrecreate D284).
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    arena_port::play()
}
