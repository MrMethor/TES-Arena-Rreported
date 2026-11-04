//! U (`key_u`, ACD.EXE+2576D): the player's usable items listed (`+25A9E`: of the 40 slots, each `+193CA` allows,
//! its name (`+18CC4`) into DS:9686 and their count into DS:127C); with none, nothing. Else a list to choose from
//! (`+25B18`, `+31C30`), and the item chosen used by its kind: 8Fh `+23991`, 8Dh `+2393A`, else its magic
//! (`+2A4B3`): not ported, as no session's player carries one.

use crate::{Arena, unported};

impl Arena {
    /// `key_u` (+2576D).
    pub(crate) fn use_key(&mut self) {
        let usable = self
            .player
            .record
            .items
            .iter()
            .filter(|i| crate::items::usable(i))
            .count();
        if usable == 0 {
            return;
        }
        unported("the use list (+25B18, +31C30) and an item used (+19427: +23991, +2393A, +2A4B3)");
    }
}
