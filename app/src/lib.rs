//! The port as it is played: its core, and beside it its mods (Rrecreate D303), how its settings look (D309) and the keys
//! they offer (D312).

mod keys;
mod look;

/// The window's icon on Linux, where a release has it (`build.rs`).
const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon.argb"));

pub fn play() -> std::process::ExitCode {
    let look = Box::<look::Settings>::default();
    arena_core::main(rrc_platform::mods::Beside {
        mods: arena_mods::all(),
        look: Some(look),
        keys: keys::KEYS,
        icon: ICON,
    })
}
