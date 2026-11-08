//! U (`key_u`, ACD.EXE+2576D): the player's usable items listed (`+25A9E`: of the 40 slots, each `+193CA` allows,
//! its name (`+18CC4`) into DS:9686 and their count into DS:127C); with none, nothing. Else a list to choose from
//! (`panel_list` +25B18, `+31C30`), and the item chosen (`+19427`: that row's) used by its kind: 8Fh `+23991`, 8Dh
//! `+2393A`, else its magic (`item_magic` +2A4B3): by its category (`+18DCE`) its spell (+11h) at a level of the kind's
//! class (DS:7F81), its charges (+3) or its condition (+6) paying for it. An item's own effect (a potion's, category
//! 3) and an item that breaks (`+2AC2B`) aren't ported: no session reaches them.

use rrc_runtime::Tick;

use crate::spells::Choosing;
use crate::{Arena, Item, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// A kind's class for a magic item's level (DS:7F81, the kinds below 80h).
const LEVELS: u32 = DS + 0x7F81;
/// A level for what has no class (armour and weapons).
const LEVEL_DEFAULT: u8 = 0x0F;
/// `+18CC8`'s names: by kind & 7Fh for kinds from 80h (DS:35F0).
const SPECIAL_NAMES: u32 = DS + 0x35F0;

impl Arena {
    /// `key_u` (+2576D). True when the list waits.
    pub(crate) fn use_key(&mut self, tick: &Tick) -> bool {
        let rows: Vec<u8> = self
            .player
            .record
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| crate::items::usable(i))
            .map(|(place, _)| place as u8)
            .collect();
        if rows.is_empty() {
            return false;
        }
        let names = rows
            .iter()
            .map(|&place| item_name(&self.player.record.items[usize::from(place)]))
            .collect();
        self.open_panel_list(tick, names, Choosing { rows, using: true })
    }

    /// `key_u` after the list: the item at that place used.
    pub(crate) fn item_used(&mut self, place: u8) {
        let Some(item) = self.player.record.items.get(usize::from(place)) else {
            return;
        };
        match item.kind {
            0x8F => unported("an item of kind 8Fh used (ACD.EXE+23991)"),
            0x8D => unported("an item of kind 8Dh used (ACD.EXE+2393A)"),
            _ => self.item_magic(place),
        }
    }

    /// `item_magic` (+2A4B3).
    fn item_magic(&mut self, place: u8) {
        self.clear_click_modes();
        let at = usize::from(place);
        let item = &self.player.record.items[at];
        let (kind, number) = (item.kind, item.magic_amount);
        let category = crate::items::category(item);
        let hand = crate::items::hand(item);
        let level = match category {
            3 => {
                unported("a potion or the like used (ACD.EXE+2A559)");
                return;
            }
            2 if kind & 0x80 == 0 => {
                let level = rrc_runtime::original::program().bytes(LEVELS + u32::from(kind), 1)[0];
                if hand == 0 {
                    // +2A501: its charges (+3) pay for it.
                    let item = &mut self.player.record.items[at];
                    if item.hands == 0 {
                        unported("an item with no charges left (ACD.EXE+2AC2B)");
                        return;
                    }
                    item.hands -= 1;
                    self.spell_begin(number, u16::from(level));
                    return;
                }
                level
            }
            _ => LEVEL_DEFAULT,
        };
        // +2A50F: its condition (+6) pays: the spell's cost, by the level (a kind from 80h: half, at level 20).
        let cost = self.spells.cost(number);
        let (cost, level) = if kind & 0x80 != 0 {
            (cost >> 1, 0x14)
        } else {
            (cost / u16::from(level.max(1)), level)
        };
        let item = &mut self.player.record.items[at];
        let (left, broke) = item.condition.overflowing_sub(cost);
        if broke {
            item.condition = 0;
            unported("an item that breaks as it is used (ACD.EXE+2AC2B)");
            return;
        }
        item.condition = left;
        self.spell_begin(number, u16::from(level));
    }
}

/// `+18CC4`: an item's name, where the program holds it whole; a magic item's (`+27CEC`, by its material and its
/// effect) isn't ported, nor drawn.
fn item_name(item: &Item) -> Vec<u8> {
    if item.kind & 0x80 != 0 {
        return crate::texts::nth_text(SPECIAL_NAMES, usize::from(item.kind & 0x7F)).into_bytes();
    }
    unported("an item's name in the use list (ACD.EXE+18CC8, +27CEC)");
    Vec::new()
}
