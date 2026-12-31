//! The port's mods (Rrecreate D303, its `docs/porting.md`, "A port's parts"), a file each: what the port has beside the
//! original's game, each switched on and off while it is played. The core knows nothing of them.

mod lighter;
mod smooth;

use arena_core::{Arena, Screen};
use rrc_platform::mods::Mods;

/// Every mod, in the order they take their turn: the smooth movement first, which draws the picture the others change.
pub fn all() -> Mods<Arena, Screen> {
    vec![Box::<smooth::Smooth>::default(), Box::<lighter::Lighter>::default()]
}
