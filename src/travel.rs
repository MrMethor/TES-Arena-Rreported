//! The world map's key (`world_map_key`, ACD.EXE+257DF: Shift M, or the bar's map button with a right click) and
//! its checks before the world map (+26F70) opens: `travel_allowed` (+257AF) refuses where the player can't
//! travel from (world_flags & 4 clear, the dungeons, unless DS:1A81), then a boat (world_flags2 & 10h and 4000h)
//! and enemies near (`active_enemies`) refuse it too. Each refusal is a message in a message box that waits for
//! a click (`clicks::message_box`). The world map itself and travelling (+25866, world_flags | 80h) aren't ported:
//! no session reaches them yet (the start dungeon refuses).

use rrc_runtime::Tick;

use crate::clicks::message_box;
use crate::{Arena, unported};

/// The refusals' texts: "You cannot travel from here.", "...from a boat...", "...when monsters are near...".
const FROM_HERE: u16 = 0x5D0D;
const FROM_A_BOAT: u16 = 0x5D56;
const MONSTERS_NEAR: u16 = 0x5D2A;
/// DS:1A81: nonzero, travel from anywhere (no code the knowledge has writes it: the program's own value).
const TRAVEL_ANYWHERE: u32 = 0x3D481;

impl Arena {
    /// `world_map_key` (+257DF): the text colours set (+09AE6, +09AF8, DS:9288 60h: the presentation's), the
    /// checks, then the world map.
    pub(crate) fn world_map_key(&mut self, tick: &Tick) {
        let anywhere = rrc_runtime::original::program().bytes(TRAVEL_ANYWHERE, 1)[0];
        let refused = if self.flags.world & 4 == 0 && anywhere == 0 {
            Some(FROM_HERE)
        } else if self.flags.world2 & 0x10 != 0 && self.flags.world2 & 0x4000 != 0 {
            Some(FROM_A_BOAT)
        } else if self.counts.enemies != 0 {
            Some(MONSTERS_NEAR)
        } else {
            None
        };
        let Some(_text) = refused else {
            unported("the world map (ACD.EXE+26F70)");
            return;
        };
        // `message_box` (+17308) with the text at DS:_text: drawn (the presentation's, not yet), then its waits.
        message_box(&mut self.mouse, &mut self.movement, tick);
    }
}
