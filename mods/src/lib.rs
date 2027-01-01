//! The port's mods (Rrecreate D303, its `docs/porting.md`, "A port's parts"), a file each: what the port has beside the
//! original's game, each switched on and off while it is played. The core knows nothing of them.

mod animations;
mod lighter;
mod music;
mod smooth;

use arena_core::{Arena, Screen};
use rrc_platform::mods::Mods;

/// Every mod, in the order they take their turn and the settings list them: the smooth movement before what changes the picture
/// it draws.
pub fn all() -> Mods<Arena, Screen> {
    vec![
        Box::new(music::Music),
        Box::<animations::Animations>::default(),
        Box::<smooth::Smooth>::default(),
        Box::<lighter::Lighter>::default(),
    ]
}
