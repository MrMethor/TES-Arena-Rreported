//! The world map's key (`world_map_key`, ACD.EXE+257DF: Shift M, or the bar's map button with a right click) and
//! its checks before the world map (+26F70) opens: `travel_allowed` (+257AF) refuses where the player can't
//! travel from (world_flags & 4 clear, the dungeons, unless DS:1A81), then a boat (world_flags2 & 10h and 4000h)
//! and enemies near (`active_enemies`) refuse it too. Each refusal is a message in a message box that waits for
//! a click (`clicks::message_box`), drawn as `+1730C`'s. Then the world map (`worldmap.rs`).

use rrc_runtime::Tick;

use crate::Arena;

/// The refusals' texts: "You cannot travel from here.", "...from a boat...", "...when monsters are near...".
const FROM_HERE: u16 = 0x5D0D;
const FROM_A_BOAT: u16 = 0x5D56;
const MONSTERS_NEAR: u16 = 0x5D2A;
/// DS:1A81: nonzero, travel from anywhere (no code the knowledge has writes it: the program's own value).
const TRAVEL_ANYWHERE: u32 = 0x3D481;

impl Arena {
    /// `world_map_key` (+257DF): the text colours set (+09AE6, +09AF8, DS:9288 60h: the presentation's), the
    /// checks, then (the view's memory let go, `+0A611`, `+0A602`: the presentation's) the world map. True when it
    /// waits.
    pub(crate) fn world_map_key(&mut self, tick: &Tick) -> bool {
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
        let Some(text) = refused else {
            // +25820 (+0A611): the screen and the palette kept, for `+0A6B5` as the map closes.
            self.drawn.push(crate::drawn::Drawn::KeepScreen);
            self.world_map(tick);
            return true;
        };
        // `message_box` (+17308, +1730C, centred on the clip) with the text, in DS:102C's font, marble (DS:1036) and
        // 60h (`travel_allowed`'s +257BE, `world_map_key`'s +257E7).
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, crate::choice::text(0x3BA00 + u32::from(text)), look);
        false
    }
}
