//! U (`key_u`, ACD.EXE+2576D): the player's usable items listed (`+25A9E`: of the 40 slots, each `+193CA` allows,
//! its name (`+18CC4`) into DS:9686 and their count into DS:127C); with none, nothing. Else a list to choose from
//! (`panel_list` +25B18, `+31C30`), and the item chosen (`+19427`: that row's) used by its kind: 8Fh `+23991`, 8Dh
//! `+2393A` (the coffer), else its magic (`item_magic` +2A4B3): by its category (`+18DCE`) its spell (+11h) at a
//! level of the kind's class (DS:7F81), its charges (+3) or its condition (+6) paying for it. An item's own effect (a
//! potion's, category 3) and an artifact that breaks (`+2AC30`) aren't ported: no session reaches them.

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
/// "You have already used that today..." (DS:41E8).
const USED_TODAY: u32 = DS + 0x41E8;

/// `+239C5`: the day of the year of `minutes` (360 a year).
fn day_of_year(minutes: u32) -> u16 {
    (minutes % 0x7E900 / 0x5A0) as u16
}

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
        // +25ACD: each name into DS:9686 at most 13h characters, then its NUL.
        let names = rows
            .iter()
            .map(|&place| {
                let mut name = item_name(&self.player.record.items[usize::from(place)]);
                name.truncate(0x13);
                name
            })
            .collect();
        self.open_panel_list(tick, names, Choosing { rows, using: true })
    }

    /// `key_u` after the list: the item at that place used.
    pub(crate) fn item_used(&mut self, tick: &Tick, place: u8) {
        let Some(item) = self.player.record.items.get(usize::from(place)) else {
            return;
        };
        match item.kind {
            0x8F => self.key_artifact_used(tick, usize::from(place)),
            0x8D => self.coffer_used(tick, usize::from(place)),
            _ => self.item_magic(tick, place),
        }
    }

    /// `+2393A`, King Orgnum's Coffer (kind 8Dh): once a day (`+239C5`: the day of the year against its +1 word,
    /// FFFFh as made; the same, `used_today`), the day kept, a draw of 10 to 100 gold taken from its condition: below
    /// 0 (the subtraction's sign), its condition 0 and it breaks (`+2AC2B`); else the gold carried more by it and
    /// "The magic coffer yields %d gold." (DS:41C7, `+08D14` into DS:7979) the status line's for 15.
    fn coffer_used(&mut self, tick: &Tick, at: usize) {
        let today = day_of_year(self.clock.minutes);
        if self.player.record.items[at].count == today {
            self.used_today(tick);
            return;
        }
        let gold = self.random.range(0x0A, 0x65);
        let item = &mut self.player.record.items[at];
        item.count = today;
        let left = item.condition.wrapping_sub(gold);
        if (left as i16) < 0 {
            item.condition = 0;
            self.item_breaks(tick, at, true);
            return;
        }
        item.condition = left;
        self.player.gold = self.player.gold.wrapping_add(u32::from(gold));
        let text = format!("The magic coffer yields {gold} gold.").into_bytes();
        self.status_own = (crate::STATUS_FORMATTED, text);
        self.status.text = crate::STATUS_FORMATTED;
        self.status.timer = 0x0F;
    }

    /// `+23991`, the artifact of kind 8Fh: once a day (as the coffer's, `used_today`), the day kept and the next
    /// lock's opening sure (`view_click_modes`' third, DS:0DC4, 7D0h).
    fn key_artifact_used(&mut self, tick: &Tick, at: usize) {
        let today = day_of_year(self.clock.minutes);
        if self.player.record.items[at].count == today {
            self.used_today(tick);
            return;
        }
        self.player.record.items[at].count = today;
        if self.view.click_modes.len() < 3 {
            self.view.click_modes.resize(3, 0);
        }
        self.view.click_modes[2] = 0x7D0;
    }

    /// `+239A7`: "You have already used that today..." (DS:41E8) in a message box, DS:1036's tiles, DS:102C's font
    /// in D4h.
    fn used_today(&mut self, tick: &Tick) {
        let text = crate::choice::text(USED_TODAY);
        self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0xD4));
    }

    /// `item_magic` (+2A4B3).
    fn item_magic(&mut self, tick: &Tick, place: u8) {
        self.clear_click_modes();
        let at = usize::from(place);
        let item = &self.player.record.items[at];
        let (kind, number) = (item.kind, item.magic_amount);
        let category = crate::items::category(item);
        let hand = crate::items::hand(item);
        let level = match category {
            // +2A559: a potion: FFh, 25 spell points, at most the most; else its spell at record level 0Fh; and it's gone.
            3 => {
                let r = &mut self.player.record;
                if number == 0xFF {
                    r.magic = r.magic.wrapping_add(0x19).min(r.max_magic);
                } else {
                    // +2A57B: the record's level 0Fh for the cast.
                    self.item_cast(number, 0x0F);
                }
                self.item_remove(at);
                self.items_sort();
                return;
            }
            2 if kind & 0x80 == 0 => {
                // DS:7F81 has 4 levels, and a kind above 3 reads on (quirk `item_level_table_overrun`).
                let row = if rrc_runtime::keeps("item_level_table_overrun") {
                    kind
                } else {
                    kind.min(3)
                };
                let level = rrc_runtime::original::program().bytes(LEVELS + u32::from(row), 1)[0];
                if hand == 0 {
                    // +2A501: its charges (+3) pay for it.
                    let item = &mut self.player.record.items[at];
                    if item.hands == 0 {
                        self.item_breaks(tick, at, true);
                        return;
                    }
                    item.hands -= 1;
                    self.item_cast(number, level.wrapping_sub(1));
                    return;
                }
                level
            }
            _ => LEVEL_DEFAULT,
        };
        // +2A50F: its condition (+6) pays: the spell's cost, by the level (a kind from 80h: half, at level 20, and
        // what makes it negative is still cast).
        let cost = self.spells.cost(number);
        let item = &mut self.player.record.items[at];
        if kind & 0x80 != 0 {
            item.condition = item.condition.wrapping_sub(cost >> 1);
            let broke = (item.condition as i16) < 0;
            // +2A533: `spell_cost_paid` 8000h (nothing to give back).
            self.spells.cost_paid = 0x8000;
            self.item_cast(number, 0x13);
            if broke {
                self.player.record.items[at].condition = 0;
                self.item_breaks(tick, at, true);
            }
            return;
        }
        if level == 0 {
            unported("an item of no level: the original divides by zero and stops (ACD.EXE+2A525)");
        }
        let (left, broke) = item
            .condition
            .overflowing_sub(cost / u16::from(level.max(1)));
        if broke {
            item.condition = 0;
            self.item_breaks(tick, at, true);
            return;
        }
        item.condition = left;
        self.item_cast(number, level.wrapping_sub(1));
    }

    /// `+2A5AE` (and the potion's `+2A574`): `spell_begin` with the record's level byte (DS:01AA) made
    /// `record_level` meanwhile (CL less one; the potion's 0Fh), which the spell's level (it and one) and the
    /// effects on the caster read; then put back.
    fn item_cast(&mut self, number: u8, record_level: u8) {
        let kept = std::mem::replace(&mut self.player.record.level, record_level);
        self.spell_begin(number, u16::from(record_level) + 1);
        self.player.record.level = kept;
    }

    /// `+2AC2B`: the item's broken: its name in the status line, no longer worn; the weapon's type again. A kind from 80h
    /// (an artifact) goes altogether (`+2AC30`): DS:1AA4 its kind & 7Fh (`%arc`'s), 1F8h's text in a message box
    /// (`+1BCAC` with AX 0: in 60h and the font current, which `+2AC30` doesn't set: `used`, the U list's, DS:102E's),
    /// the item taken out (`+191C9`) and the weapon's type again (`+18C56`).
    pub(crate) fn item_breaks(&mut self, tick: &Tick, at: usize, used: bool) {
        let item = &mut self.player.record.items[at];
        if item.kind & 0x80 != 0 {
            self.artifact_broken = item.kind & 0x7F;
            if !used {
                unported("an artifact broken by a blow: its box in the font current then (ACD.EXE+2AC30)");
            }
            let text = self.quest_text(tick, 0x1F8);
            self.boxed_message_over_view(tick, text, (crate::spells::PANEL_FONT, crate::interface::MARBLE, 0x60));
            self.item_remove(at);
            self.weapon_type();
            return;
        }
        let flags = item.flags;
        item.flags |= 2;
        let name = item_name(item);
        item.flags = flags & 0x7F;
        let mut text = b"Your ".to_vec();
        text.extend(name);
        text.extend(b" is broken.");
        self.status_own = (crate::STATUS_FORMATTED, text);
        self.status.text = crate::STATUS_FORMATTED;
        self.status.timer = 0x1E;
        self.movement.input_flags &= !0x10;
        self.weapon_type();
    }
}

/// The name lists (`+18CC8`, `+27CEC`), in the data segment.
fn listed(list: u32, n: usize) -> Vec<u8> {
    crate::texts::nth_text(DS + list, n).into_bytes()
}

/// `+18CC4`: an item's name. A kind from 80h, DS:35F0's. Not magic (flags 1) or broken (flags 2): the plain name, armour's by
/// its hand's list. A potion: its kind's, or "Potion" broken. Else `+27CEC`'s, in DS:1395.
pub(crate) fn item_name(item: &Item) -> Vec<u8> {
    if item.kind & 0x80 != 0 {
        return crate::texts::nth_text(SPECIAL_NAMES, usize::from(item.kind & 0x7F)).into_bytes();
    }
    let kind = usize::from(item.kind);
    let category = crate::items::category(item);
    let hand = usize::from(crate::items::hand(item));
    let plain = |category: u8| {
        if category != 0 {
            return listed(0x2204, kind);
        }
        let table = rrc_runtime::original::program().u16s(DS + 0x5D7C, 3);
        listed(u32::from(table[hand.min(2)]), kind)
    };
    if item.flags & 1 == 0 {
        return plain(category);
    }
    let with = |mut name: Vec<u8>, list: u32, n: u8| {
        if n != 0xFF {
            name.push(b' ');
            name.extend(listed(list, usize::from(n)));
        }
        name
    };
    let broken = item.flags & 2 != 0;
    match category {
        3 if broken => listed(0x5E30, 0),
        3 => listed(0x28CD, kind),
        // +18D40, +27D2F: by its hand: 0 of a list by its material's weight; 1 a plain one; 2 by its material, and never
        // what it does.
        2 => {
            let effect = match (hand, broken) {
                (_, true) => 0xFF,
                (2, false) => 0,
                _ => item.magic,
            };
            match hand {
                0 => {
                    let list = match item.material {
                        0 => 0x1E03,
                        1 => 0x1F0A,
                        _ => 0x1F9F,
                    };
                    with(listed(0x1DD1, kind), list, effect)
                }
                1 => with(listed(0x2028, kind), 0x2052, effect),
                _ => {
                    let at = usize::from(item.material) + 3;
                    if effect == 0 {
                        let mut name = listed(0x263F, at);
                        name.push(b' ');
                        name.extend(listed(0x2028, kind));
                        name
                    } else {
                        listed(0x2028, kind)
                    }
                }
            }
        }
        _ if broken => plain(category),
        // +27DDB, +27E0A: its material, the kind, what it does.
        _ => magic_name(item.material, item.kind, item.magic, category != 0),
    }
}

/// A mages' guild's magic item's name (`+1C919`: DS:7056's handler by the record's first byte, then `item_name_magic`
/// by hand, DL 2, DS:786A's handler by AL): 0 (`+1D0ED`, `+27D98`) DS:1DD1's (the record's second byte: Mark, Crystal,
/// Bracers, Ring), then, unless its fourth is FFh, the fourth's of the spells' list its third picks (0 DS:1E03, 1
/// DS:1F0A, else DS:1F9F); 1 (`+1D104`, `+27D67`) DS:2028's (its second: Bracelet, Belt, Torc, Amulet), then, unless
/// its fourth is FFh, DS:2052's (an attribute); 2 (`+1D118`, `+27D38`) the material, DS:263F's (its fifth + 3), then
/// DS:2028's (its second; from 4 on, an `int3` and 3 in the copy, `+1D129`). Each part after the first after a space.
pub(crate) fn magic_item_name(record: &[u8; 11]) -> Vec<u8> {
    let then = |mut name: Vec<u8>, list: u32, n: u8| {
        if n != 0xFF {
            name.push(b' ');
            name.extend(listed(list, usize::from(n)));
        }
        name
    };
    match record[0] {
        0 => {
            let spells = match record[2] {
                0 => 0x1E03,
                1 => 0x1F0A,
                _ => 0x1F9F,
            };
            then(listed(0x1DD1, usize::from(record[1])), spells, record[3])
        }
        1 => then(listed(0x2028, usize::from(record[1])), 0x2052, record[3]),
        2 => {
            let mut name = listed(0x263F, usize::from(record[4]) + 3);
            name.push(b' ');
            name.extend(listed(0x2028, usize::from(record[1].min(3))));
            name
        }
        kind => {
            crate::unported(&format!(
                "a magic item of kind {kind}: past DS:7056's handlers (ACD.EXE+1C921)"
            ));
            Vec::new()
        }
    }
}

/// `+27CEC` (`item_name_magic`) but by hand (DL 2): its material (DS:263F's, unless FFh), then the kind and what it
/// does (FFh nothing): an armour's (DL 0, `+27DDB`: DS:2424's and DS:254D's) or a weapon's (DL 1, `+27E0A`: DS:2204's
/// and DS:231F's).
pub(crate) fn magic_name(material: u8, kind: u8, effect: u8, weapon: bool) -> Vec<u8> {
    let (kinds, effects) = if weapon { (0x2204, 0x231F) } else { (0x2424, 0x254D) };
    let mut name = listed(kinds, usize::from(kind));
    if effect != 0xFF {
        name.push(b' ');
        name.extend(listed(effects, usize::from(effect)));
    }
    if material == 0xFF {
        return name;
    }
    let mut made = listed(0x263F, usize::from(material));
    made.push(b' ');
    made.append(&mut name);
    made
}
