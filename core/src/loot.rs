//! Loot (roadmap phase 6; notes/systems.md, "Loot"). A body clicked within reach (`+29B6A`): a creature holding its
//! cell's item (`held_items`, DS:0622) lets it go: a key to the keys (`+19456` with AH 3), else the item's text on
//! the player's cell. Else `+19456` with AH 0 (a monster) or 1 (a person) runs `+24A78`: the body's gold (+407h) to
//! the player's with a message box, then its items (`+24E2F`) in a list (`+17070` kind 0Bh, DS:5006's) each taken
//! in turn (`+24CB1`) until none is left listed or the list is cancelled. A pile's flat clicked (`+29B1C`: AH 0Fh)
//! lists the records of the pile table at its cell (`+24967`), each taken in turn (`+24C12`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::making::{PILE, PILES};
use crate::{Arena, unported};

/// The lists' spec (`+17074` kind 0Bh: DS:5006's).
const LOOT_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
/// DS:4CFA "You have found %u gold pieces!!", DS:4C70 "The %s has nothing usable.", DS:4CD7 "There is nothing
/// usable left here.", DS:19DE (no room).
const GOLD_FOUND: u32 = 0x3BA00 + 0x4CFA;
const NOTHING_USABLE: u32 = 0x3BA00 + 0x4C70;
const NOTHING_LEFT: u32 = 0x3BA00 + 0x4CD7;
const NO_ROOM: u32 = 0x3BA00 + 0x19DE;
/// The monsters' names (3276:465D) and the classes' (DS:2A62), as `+26EA5` picks.
const MONSTER_NAMES: u32 = 0x32760 + 0x465D;
const CLASS_NAMES: u32 = 0x3BA00 + 0x2A62;
/// An actor's place: the first enemy's record (DS:0AB3), 1Ch bytes a record.
const ACTORS_AT: u16 = 0x0AB3;

/// A body's or a pile's list while it waits: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Loot {
    /// The body's creature, by its place among the creatures (DS:12BE's record).
    pub creature: usize,
    /// A pile's cell (DS:12C0) instead of a body.
    #[serde(default)]
    pub pile: Option<u16>,
    /// DS:4BF5 (a body's) or DS:4D79 (a pile's): the rows listed.
    pub listed: u8,
    /// The list's own rows and thumb, and `button_flags` as `+17074` found it (kept and 0 while it runs).
    pub list: crate::listbox::ListBox,
    pub button_flags: u8,
}

/// `format` with its `%u` (or `%d`) the number.
fn with_number(format: Vec<u8>, n: u32) -> Vec<u8> {
    let text = String::from_utf8_lossy(&format).into_owned();
    let text = if text.contains("%u") {
        text.replacen("%u", &n.to_string(), 1)
    } else {
        text.replacen("%d", &n.to_string(), 1)
    };
    text.into_bytes()
}

/// The list's rows' height: DS:102E's font's.
fn list_row() -> u8 {
    crate::interface::Font::named(crate::interface::TEENY_FONT).byte(0)
}

/// `+245AD` on a pile record's copy: no gold, no item (+7 FFh) and no item's price: its gold 0Fh.
fn made_right(r: &mut [u8]) {
    let gold = u16::from_le_bytes([r[5], r[6]]);
    let price = u32::from_le_bytes([r[0x13], r[0x14], r[0x15], r[0x16]]);
    if gold == 0xFFFF && r[7] == 0xFF && price == 0 {
        r[5..7].copy_from_slice(&0x0Fu16.to_le_bytes());
    }
}

/// `+24482`, a pile record's name (its copy made right first, `+245AD`): its gold, unless FFFFh ("%u gold piece",
/// DS:4D36, for 1; else "Bag of %u gold pieces", DS:4D44); else with +7 not FFh, DS:2052's; else its item's
/// (`+18CC4`, the item at +9).
fn pile_name(r: &[u8]) -> Vec<u8> {
    let gold = u16::from_le_bytes([r[5], r[6]]);
    if gold != 0xFFFF {
        let format = crate::choice::text(0x3BA00 + if gold == 1 { 0x4D36 } else { 0x4D44 });
        return crate::status::sprintf(&format, &[crate::status::Arg::U(gold)]);
    }
    if r[7] != 0xFF {
        return crate::texts::nth_text(0x3BA00 + 0x2052, usize::from(r[7])).into_bytes();
    }
    crate::using::item_name(&crate::Item::from_record(&r[9..9 + 19]))
}

/// A pile record's cell.
fn pile_cell(r: &[u8]) -> u16 {
    u16::from_le_bytes([r[2], r[3]])
}

impl Arena {
    /// `+29B6A`: the body of the actor `actor` clicked. True when its list waits (the pass stops there).
    pub(crate) fn body_clicked(&mut self, actor: usize, tick: &Tick) -> bool {
        let at = (ACTORS_AT + 28 * actor as u16).to_le_bytes();
        if let Some(k) = self.held_items.chunks_exact(6).position(|h| h[0..2] == at) {
            let held = &mut self.held_items[6 * k..6 * k + 6];
            held[0..2].copy_from_slice(&[0xFF, 0xFF]);
            let entry = usize::from(u16::from_le_bytes([held[2], held[3]]) / 2);
            let item = held[4];
            let p = &self.player.position;
            let here = (p.y >> 7) << 8 | (p.x >> 7);
            if let Some(text) = self.level.texts.get_mut(entry) {
                // +29B86: the item's text on the player's cell; else none, and the key given (+19456 AH 3).
                *text = if item == 0x7B { here } else { 0xFFFF };
            }
            if item != 0x7B {
                self.key_found(item, tick);
            }
            return false;
        }
        let index = usize::from(self.actors[actor].data / 1054);
        // +248B3's +24658: DS:12BC the creature's +4 or +5, DS:12BD 0 or 1, DS:12BE its record; DS:4BF6 cleared,
        // DS:4BF4 0. +24A78: the gold.
        if let Some(c) = self.creatures.as_ref().and_then(|c| c.get(index)) {
            self.loot_kind = if c.flags & 0x1000 != 0 { c.race } else { c.class };
        }
        self.piles.building.fill(0);
        let gold = self
            .creatures
            .as_mut()
            .and_then(|c| c.get_mut(index))
            .map_or(0, |c| std::mem::take(&mut c.gold));
        if gold != 0 {
            self.player.gold = self.player.gold.wrapping_add(u32::from(gold));
            let text = with_number(crate::choice::text(GOLD_FOUND), u32::from(gold));
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxed_message_over_view(tick, text, look);
        }
        // +24AC1, +24AC7: DS:4BF4 1, then 0 at once, so the gold found is forgotten: with no items the body's
        // "nothing usable" follows it too (changes nothing the game does: a message more to answer).
        self.body_items(index, tick)
    }

    /// `+24E2F`: the body's items present (its 40 from +6Eh, up to the first that isn't): none, "The %s has nothing
    /// usable." (`+24ED2`: `+26EA5`'s name, a monster's race's or a person's class's) and done; else their names in
    /// `+17070` (kind 0Bh), DS:4BF5 their count. True when the list waits.
    fn body_items(&mut self, index: usize, tick: &Tick) -> bool {
        let Some(c) = self.creatures.as_ref().and_then(|c| c.get(index)) else { return false };
        let count = c.items.iter().take(0x28).take_while(|i| i.flags & 0x40 != 0).count();
        if count == 0 {
            let name = if c.flags & 0x1000 != 0 {
                crate::texts::nth_text(MONSTER_NAMES, usize::from(c.race))
            } else {
                crate::texts::nth_text(CLASS_NAMES, usize::from(c.class & 0x1F))
            };
            let format = crate::choice::text(NOTHING_USABLE);
            let text = crate::creation::format_texts(&format, &[name.into_bytes()]);
            self.texts_made(&text);
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxed_message_over_view(tick, text, look);
            return false;
        }
        // +24E41 to +24E6E: each present item copied to DS:13DA (`+07732`; the port keeps none of DS:13DA:
        // notes/systems.md), its name made (`+18CC4`, `using::item_name`) and copied to the list's rows from
        // DS:1044 (`+24F14`: `+09CA0` at DS:13ED's pointer, the rows' end, the presentation's): the list's texts.
        let texts: Vec<Vec<u8>> = self
            .creatures
            .as_ref()
            .and_then(|c| c.get(index))
            .map(|c| c.items.iter().take(count).map(crate::using::item_name).collect())
            .unwrap_or_default();
        self.texts_made(texts.first().map_or(b"", Vec::as_slice));
        self.loot_list(Loot { creature: index, listed: count as u8, ..Loot::default() }, texts, tick)
    }

    /// `+17070` (kind 0Bh) for a body or a pile: `button_flags` kept and 0, the list's own state in, its rows the
    /// listed; to its wait. True when it waits.
    fn loot_list(&mut self, mut loot: Loot, texts: Vec<Vec<u8>>, tick: &Tick) -> bool {
        loot.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut loot.list);
        self.list.texts = texts;
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        // +17278: the buffer kept and kind 0Bh's picture, `newpop.img` (DS:4FB1).
        self.list_popup(0x3BA00 + 0x4FB1);
        self.open_list(tick, LOOT_LIST, u16::from(loot.listed), list_row());
        std::mem::swap(&mut self.list, &mut loot.list);
        self.loot = Some(loot);
        !self.loot_poll(tick, true)
    }

    /// A tick at a body's or a pile's list's wait. True when it closed.
    pub(crate) fn loot_tick(&mut self, tick: &Tick) -> bool {
        if self.loot.is_none() {
            unported("a wait in a body's list the port didn't open (a transplant into it)");
            return false;
        }
        self.loot_poll(tick, false)
    }

    /// The list's rounds from its wait on: reached in the pass (`arrived`), the wait is the next tick if the hit
    /// counts. A row chosen: DS:13C8 it, the rows listed one fewer, the row taken; with rows still listed, the list
    /// anew (a body's after its gold's step again, `+24AC7`: DS:4BF4 0). True when it closed.
    fn loot_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("list_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let Some(loot) = &mut self.loot else { return true };
            std::mem::swap(&mut self.list, &mut loot.list);
            let row = self.list_poll(tick, LOOT_LIST, list_row());
            let Some(loot) = &mut self.loot else { return true };
            std::mem::swap(&mut self.list, &mut loot.list);
            let Some(row) = row else { continue };
            // +17074's end: the buffer put back (+172E0), button_flags as it was.
            self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
            let Some(loot) = self.loot.take() else { return true };
            self.buttons.flags = loot.button_flags;
            if row == crate::listbox::NONE || loot.listed == 0 {
                return true;
            }
            let listed = loot.listed - 1;
            let row = row.min(u16::from(loot.listed) - 1);
            self.resting.room = row as u8;
            if let Some(cell) = loot.pile {
                if !self.pile_taken(cell, row, loot.listed, tick) || listed == 0 {
                    return true;
                }
                return !self.pile_items(cell, tick);
            }
            if !self.loot_taken(loot.creature, usize::from(row), tick) || listed == 0 {
                return true;
            }
            return !self.body_items(loot.creature, tick);
        }
    }

    /// `+24CB1`: the player's first free place (`+177F5`; none, DS:19DE in a message box), the weight (`+166D5`:
    /// too heavy, not taken), the item copied there and the items sorted (`+1924D`); the body's item removed (`item_remove` on its
    /// record: no effects to take off; a potion one fewer, quirk `loot_potion_stack_kept`). False when it wasn't taken.
    fn loot_taken(&mut self, index: usize, row: usize, tick: &Tick) -> bool {
        let free = self.player.record.items.iter().take(0x28).position(|i| i.flags & 0x40 == 0);
        let Some(slot) = free else {
            self.loot_message(tick, NO_ROOM);
            return false;
        };
        let Some(c) = self.creatures.as_mut().and_then(|c| c.get_mut(index)) else { return false };
        let Some(item) = c.items.get(row).cloned() else { return false };
        // +24CCC: its +1 word weighed (`+166D5`); too heavy, not taken.
        if !self.weight_taken(item.count) {
            self.too_heavy(tick, true);
            return false;
        }
        self.player.record.items[slot] = item;
        self.items_sort();
        let Some(c) = self.creatures.as_mut().and_then(|c| c.get_mut(index)) else { return false };
        let potion = crate::items::category(&c.items[row]) == 3;
        if potion && rrc_runtime::keeps("loot_potion_stack_kept") {
            // +191EB: a potion one fewer, still there while its count isn't below 0: the player has the whole stack.
            let i = &mut c.items[row];
            i.flags |= 0x40;
            i.count = i.count.wrapping_sub(1);
            if (i.count as i16) >= 0 {
                return true;
            }
        }
        let last = c.items.len().min(40) - 1;
        c.items[row..=last].rotate_left(1);
        c.items[last] = crate::Item::from_record(&[0; 19]);
        true
    }

    /// `+24A68`: a message box in DS:1026's font (`+15C2A`) and the colour the pass left (DS:9288).
    fn loot_message(&mut self, tick: &Tick, text: u32) {
        let look = (crate::choice::FONT, crate::interface::MARBLE, crate::CURRENT_COLOUR);
        self.boxed_message_over_view(tick, crate::choice::text(text), look);
    }

    /// `+29B1C`: another kind of flat picked, `kind` (a pile's): `+19456` with AH 0Fh and its cell. The main quest's
    /// item or piece (`flat_kinds[13]`, DS:C941), `+248E6`; else the cell's piles: with none of the level there (`+24B1A`),
    /// `+24330` makes them as it is clicked; then listed (`pile_items`). True when the list waits.
    pub(crate) fn pile_clicked(&mut self, kind: u8, cell: u16, tick: &Tick) -> bool {
        // +24658: DS:12BC the kind, DS:12BD 0Fh, DS:12C0 the cell; DS:4BF6 cleared, DS:4BF4 0.
        self.loot_kind = kind;
        self.piles.building.fill(0);
        if self.level.flat_kinds.get(13) == Some(&kind) {
            self.quest_item_picked(tick, cell);
            return false;
        }
        let number = self.level.number;
        let found = self.piles.count != 0
            && self.piles.records.chunks_exact(PILE).any(|r| pile_cell(r) == cell && r[4] == number);
        if !found {
            // +24B1A: none of the level's at the cell, `+24330` with DS:4C91 0 makes them there.
            self.treasure_made_here(cell);
        }
        self.pile_items(cell, tick)
    }

    /// `+24967`: each of the 200 records copied to DS:4BF6 in turn (the last's stays there), those of the level at the
    /// cell of the place's treasure kind (`+24531`) counted and named (`+24482`, the presentation's, after `+245AD`
    /// on the copy); none, "There is nothing usable left here." (`+24A56`); else listed (`+17070` kind 0Bh, DS:4D79
    /// their count). True when the list waits.
    fn pile_items(&mut self, cell: u16, tick: &Tick) -> bool {
        let (number, kind) = (self.level.number, self.treasure_kind());
        let count = self
            .piles
            .records
            .chunks_exact(PILE)
            .take(PILES)
            .filter(|r| r[4] == number && r[1] == kind && pile_cell(r) == cell)
            .count() as u8;
        let last = (PILES - 1) * PILE;
        let mut copy = self.piles.records[last..last + PILE].to_vec();
        if copy[4] == number && copy[1] == kind && pile_cell(&copy) == cell {
            made_right(&mut copy);
        }
        self.piles.building.copy_from_slice(&copy);
        if count == 0 {
            self.loot_message(tick, NOTHING_LEFT);
            return false;
        }
        // +249BC: each listed record's name (`+24482`) one after another from DS:9302, the list's rows.
        let texts = self
            .piles
            .records
            .chunks_exact(PILE)
            .take(PILES)
            .filter(|r| r[4] == number && r[1] == kind && pile_cell(r) == cell)
            .map(|r| {
                let mut copy = r.to_vec();
                made_right(&mut copy);
                pile_name(&copy)
            })
            .collect();
        self.loot_list(Loot { pile: Some(cell), listed: count, ..Loot::default() }, texts, tick)
    }

    /// `+24BB3`: the `row`-th of the records at the cell of the level (among the first DS:0FF2), DS:13C8 its place;
    /// `+24C12`: its gold to the player's (in the wilderness the item's place, not ported); else its item: a potion
    /// with one of its kind not flagged 2 carried (`+18EF4`) one more of that (past 7FFFh, 7Fh), else the first free
    /// place (none, DS:19DE), but a potion the weight (`+166D5`: too heavy, not taken), the item there and sorted. Taken, the cell's flat
    /// goes with its last row (`+24AE9`), the record from the table (`+1780D`) and DS:0FF2 one less. False when it
    /// wasn't taken.
    fn pile_taken(&mut self, cell: u16, row: u16, listed: u8, tick: &Tick) -> bool {
        let number = self.level.number;
        let count = usize::from(self.piles.count);
        let index = self
            .piles
            .records
            .chunks_exact(PILE)
            .take(count)
            .enumerate()
            .filter(|(_, r)| pile_cell(r) == cell && r[4] == number)
            .map(|(i, _)| i)
            .nth(usize::from(row));
        let Some(index) = index else {
            unported("a pile's row past its records (ACD.EXE+24BE0: int 3)");
            return false;
        };
        self.resting.room = index as u8;
        let record: Vec<u8> = self.piles.records[index * PILE..index * PILE + PILE].to_vec();
        // +24BFB: the record copied to DS:4BF6, and made right there (+24A12's +245AD).
        let mut record = record;
        made_right(&mut record);
        self.piles.building.copy_from_slice(&record);
        let wild = self.flags.world2 & 0x200 != 0;
        if wild {
            // +24C2E: with `world_flags2` & 200h, no gold and DS:13DA's item (the item maker's last), which the port
            // doesn't keep. Never in play: a pile's list opens only inside, where every level and building entered
            // cleared the flag (+00997, +00936, +009FA).
            unported("a pile taken with the wilderness's flag set (ACD.EXE+24C2E: DS:13DA's item)");
        }
        let gold = u16::from_le_bytes([record[5], record[6]]);
        if gold != 0xFFFF && !wild {
            self.player.gold = self.player.gold.wrapping_add(u32::from(gold));
        } else {
            // +24C2E: DS:102C's font and DS:1036's tiles made current (+24C39).
            self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::MARBLE));
            let item = crate::Item::from_record(&record[9..9 + 19]);
            let potion = crate::items::category(&item) == 3;
            let same = if potion {
                self.player.record.items.iter().take(0x28).position(|i| {
                    i.flags & 0x40 != 0
                        && crate::items::class_word(i.kind) == u16::from(item.kind)
                        && crate::items::category(i) == 3
                        && i.flags & 2 == 0
                })
            } else {
                None
            };
            if let Some(s) = same {
                let i = &mut self.player.record.items[s];
                i.count = i.count.wrapping_add(1);
                if (i.count as i16) < 0 {
                    i.count = 0x7F;
                }
            } else {
                let free = self.player.record.items.iter().take(0x28).position(|i| i.flags & 0x40 == 0);
                let Some(slot) = free else {
                    self.loot_message(tick, NO_ROOM);
                    return false;
                };
                // +24C79: but a potion, its +1 word weighed (`+166D5`); too heavy, not taken.
                if !potion && !self.weight_taken(item.count) {
                    self.too_heavy(tick, true);
                    return false;
                }
                self.player.record.items[slot] = item;
                self.items_sort();
            }
        }
        if listed == 1 {
            // +24AE9: the flat goes: the map's word where it is a flat's (its high nibble 8), else the floor's byte.
            let at = usize::from(cell >> 1);
            let flat = self.map.as_ref().and_then(|m| m.get(at)).is_some_and(|w| w >> 12 == 8);
            if flat {
                if let Some(w) = self.map.as_mut().and_then(|m| m.get_mut(at)) {
                    *w = 0;
                }
            } else if let Some(f) = self.floor.as_mut().and_then(|f| f.get_mut(at)) {
                *f &= 0xFF00;
            }
        }
        // +1780D: the records after it up one, the last of the count cleared.
        let end = count * PILE;
        self.piles.records.copy_within(index * PILE + PILE..end, index * PILE);
        self.piles.records[end - PILE..end].fill(0);
        self.piles.count = self.piles.count.wrapping_sub(1);
        true
    }

    /// `+248C5`: key `key` in the first empty place of `player_keys` (C5h), and its message (`+24DD1` with AH 1, "You
    /// have found %s key.") in a message box.
    fn key_found(&mut self, key: u8, tick: &Tick) {
        // +248B3's +24658: DS:12BC the key's number, so its message is boxed.
        self.loot_kind = key;
        if let Some(slot) = self.player.keys.iter_mut().find(|k| **k == 0xC5) {
            *slot = key;
        }
        if key != 0 {
            // +24DD1 with AH 1 (`clicks::key_text`), boxed (+24E20: +15C2E's look of DS:102C's font, `message_box`).
            let text = crate::clicks::key_text(key, true);
            self.formatted.write(&text);
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxed_message_over_view(tick, text, look);
        }
    }
}
