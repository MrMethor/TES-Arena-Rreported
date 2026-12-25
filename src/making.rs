//! The item makers and a level's treasure (roadmap phases 6 and 9; notes/systems.md, "Treasure"). An item is built
//! as a 19-byte record (DS:13DA) from a choice record (DS:13F3, 13 bytes): plain armour (`+201C9`) and weapons
//! (`+201F2`), their magic ones (`+20262`, `+2028E`: a material `+206FC` and an enchantment `+2075D`), a potion
//! (`+1D13A`) and a magic item (`+1D188`: a ring, a crystal or a trinket of the three kinds `+1CEA6`, `+1CF57`,
//! `+1CFF0`). A level's treasure (`+24330`) puts piles of gold and items on its TARG cells.

use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::random::Random;
use crate::{Arena, unported};

/// The program's data segment's base in the image (DS:0).
const DS: u32 = 0x3BA00;
/// An item record's bytes.
pub const ITEM: usize = 19;
pub type Item = [u8; ITEM];
/// A pile's record (DS:4BF6..4C11) and the piles' table's size (DS:0FF2 of them, 200 at most).
pub const PILE: usize = 0x1C;
pub const PILES: usize = 200;

fn byte(offset: u32) -> u8 {
    program().bytes(DS + offset, 1)[0]
}

fn word(offset: u32) -> u16 {
    program().u16s(DS + offset, 1)[0]
}

/// `+1CEEB`: the first index whose threshold the value is under.
fn threshold(value: u16, table: u32) -> u16 {
    let mut i = 0;
    while value >= u16::from(byte(table + i)) {
        i += 1;
    }
    i as u16
}

/// `+20C52`: the condition by the size word (80h: 50, 40h: 25, else its high byte times 100), into +6 and +8; a
/// magic item's its price (at most 50000) where that is more.
pub(crate) fn condition(item: &mut Item, size: u16, magic: bool, price: u32) {
    let mut c = match size {
        0x80 => 0x32,
        0x40 => 0x19,
        _ => (size >> 8 & 0xFF) * 100,
    };
    if magic {
        if price > 50000 {
            c = 50000;
        } else if price > u32::from(c) {
            c = price as u16;
        }
    }
    item[6..8].copy_from_slice(&c.to_le_bytes());
    item[8..10].copy_from_slice(&c.to_le_bytes());
}

/// The choice record (DS:13F3..13FF) a weapon or a piece of armour is built from, and a store's stock is made of.
#[derive(Default, Clone)]
pub struct Choice {
    /// +1 (13F4): magic (a material or an enchantment).
    magic: bool,
    /// +2 (13F5): a weapon.
    weapon: bool,
    /// +3 (13F6): a plain armour's material (0 plate, 1 chain, 2 leather).
    plain_material: u8,
    /// +4 (13F7): the material (FFh none).
    material: u8,
    /// +5 (13F8): the kind or the piece.
    kind: u8,
    /// +6 (13F9): the enchantment (FFh none).
    enchantment: u8,
    /// +7 (13FA): the price.
    price: u32,
    /// +0B, +0C (13FE, 13FF): the enchantment's two bytes.
    spell: u8,
    attribute: u8,
}

/// A stock's record: the choice's 13 bytes.
pub type Record = [u8; 13];

impl Choice {
    /// The choice's 13 bytes (as `+2047B` and `+20496` copy them).
    pub fn record(&self) -> Record {
        let mut r = [0u8; 13];
        r[1] = u8::from(self.magic);
        r[2] = u8::from(self.weapon);
        r[3] = self.plain_material;
        r[4] = self.material;
        r[5] = self.kind;
        r[6] = self.enchantment;
        r[7..11].copy_from_slice(&self.price.to_le_bytes());
        r[11] = self.spell;
        r[12] = self.attribute;
        r
    }

    /// A choice from its 13 bytes.
    pub fn from_record(r: &Record) -> Choice {
        Choice {
            magic: r[1] != 0,
            weapon: r[2] != 0,
            plain_material: r[3],
            material: r[4],
            kind: r[5],
            enchantment: r[6],
            price: u32::from_le_bytes([r[7], r[8], r[9], r[10]]),
            spell: r[11],
            attribute: r[12],
        }
    }

    /// DS:1391 as the item is built: the price its 3/4 are the item's.
    pub fn set_price(&mut self, price: u32) {
        self.price = price;
    }

    /// The item it builds (`+20971` or `+20822`).
    pub fn item(&self) -> Item {
        if self.weapon { weapon_built(self) } else { armour_built(self) }
    }
}

/// A store's stock as `+20166` makes it: plain armour of each material and weapons the store's level reaches
/// (`+20C27`), then from level 7 that many draws of a magic weapon (`+20542`) or piece of armour (`+2062D`), each
/// the player's class can use (`class_may_use`) and none twice (DS:1044's codes, `+2080B`); each list sorted by
/// price (`+20CBB`). The weapons' list, then the armour's.
pub fn stock(random: &mut Random, level: u8, class: u8) -> (Vec<Record>, Vec<Record>) {
    let (mut weapons, mut armour) = (Vec::new(), Vec::new());
    let mut codes: Vec<u8> = Vec::new();
    // +20C27: +202C6's three materials (+203C3, +203E0, +203FD: +20366), then +2041A.
    for (m, prices, levels) in [(0u8, 0x24F4u32, 0x2725u32), (1, 0x24E9, 0x27C7), (2, 0x24DE, 0x2877)] {
        for piece in 0..0x0B {
            if level < byte(levels + piece) {
                continue;
            }
            let c = Choice {
                plain_material: m,
                kind: piece as u8,
                price: u32::from(byte(prices + piece)),
                ..Default::default()
            };
            if crate::wake::usable(&armour_built(&c), class, (&[], &[])) {
                armour.push(c.record());
            }
        }
    }
    for kind in 0..0x12u32 {
        if level < byte(0x22E6 + kind) {
            continue;
        }
        let c = Choice { weapon: true, kind: kind as u8, price: u32::from(byte(0x22D4 + kind)), ..Default::default() };
        if crate::wake::usable(&weapon_built(&c), class, (&[], &[])) {
            weapons.push(c.record());
        }
    }
    if level >= 7 {
        for _ in 0..level {
            if random.range(0, 2) != 0 {
                if let Some(r) = store_magic_weapon(random, level, class, &mut codes) {
                    weapons.push(r);
                }
            } else if let Some(r) = store_magic_armour(random, level, class, &mut codes) {
                armour.push(r);
            }
        }
    }
    price_sorted(&mut weapons);
    price_sorted(&mut armour);
    (weapons, armour)
}

/// `+2080B`: a stock's code (DS:12D0) looked up in DS:1044's list: there already, true; else appended.
fn duplicate(codes: &mut Vec<u8>, code: u8) -> bool {
    if codes.contains(&code) {
        return true;
    }
    if codes.len() < 200 {
        codes.push(code);
    }
    false
}

/// `+20542` for a store: up to 200 tries (DS:1294) of a weapon the level allows (its code 0Ah + the kind), its magic
/// part (the codes the material and enchantment add), none twice, one the class can use.
fn store_magic_weapon(random: &mut Random, level: u8, class: u8, codes: &mut Vec<u8>) -> Option<Record> {
    for _ in 0..200 {
        let (k, mut code) = loop {
            let k = random.range(0, 0x12);
            if level >= byte(0x22E6 + u32::from(k)) {
                break (k, 0x0Au8.wrapping_add(k as u8));
            }
        };
        let mut c = Choice { magic: true, weapon: true, kind: k as u8, ..Default::default() };
        c.price = u32::from(byte(0x22D4 + u32::from(k)));
        code = code.wrapping_add(magic_part_coded(random, &mut c, true, level));
        if duplicate(codes, code) {
            continue;
        }
        if crate::wake::usable(&weapon_built(&c), class, (&[], &[])) {
            return Some(c.record());
        }
    }
    None
}

/// `+2062D` for a store: a piece the level allows (its code 64h + the piece), its magic part, none twice (up to 200
/// tries from DS:1294's resting value: 0 here); one the class can't use is none (no try again).
fn store_magic_armour(random: &mut Random, level: u8, class: u8, codes: &mut Vec<u8>) -> Option<Record> {
    for _ in 0..200 {
        let (p, mut code) = loop {
            let p = random.range(0, 0x0B);
            if byte(0x2541 + u32::from(p)) <= level {
                break (p, 0x64u8.wrapping_add(p as u8));
            }
        };
        let mut c = Choice { magic: true, kind: p as u8, ..Default::default() };
        c.price = u32::from(byte(0x24F4 + u32::from(p)));
        code = code.wrapping_add(magic_part_coded(random, &mut c, false, level));
        if duplicate(codes, code) {
            continue;
        }
        return crate::wake::usable(&armour_built(&c), class, (&[], &[])).then(|| c.record());
    }
    None
}

/// `magic_part` with the code it adds to DS:12D0: a material 10 + its index, an enchantment alone 14h + its index,
/// both 10 + the material + the enchantment.
fn magic_part_coded(random: &mut Random, c: &mut Choice, weapon: bool, level: u8) -> u8 {
    let roll = random.range(1, 0x0B);
    match threshold(roll, 0x22F8).min(2) {
        0 => {
            material(random, c);
            10u8.wrapping_add(c.material)
        }
        1 => {
            enchantment(random, c, weapon, level, false);
            0x14u8.wrapping_add(c.enchantment)
        }
        _ => {
            material(random, c);
            let code = 10u8.wrapping_add(c.material);
            enchantment(random, c, weapon, level, true);
            code.wrapping_add(c.enchantment)
        }
    }
}

/// `+20CBB`: a list sorted by price (its +7 dword), each place taking the cheapest after it in turn.
pub fn price_sorted(list: &mut [Record]) {
    let n = list.len();
    if n <= 1 {
        return;
    }
    let price = |r: &Record| u32::from_le_bytes([r[7], r[8], r[9], r[10]]);
    let mut inner = n - 1;
    for si in 0..n - 1 {
        let mut lowest = price(&list[si]);
        for k in 0..inner {
            let di = si + 1 + k;
            if price(&list[di]) < lowest {
                list.swap(si, di);
                lowest = price(&list[si]);
            }
        }
        inner -= 1;
    }
}

/// `+206FC`: a material: a roll of 1 to 99 against DS:2680's thresholds, the price times DS:2882's / 4.
fn material(random: &mut Random, c: &mut Choice) {
    c.enchantment = 0xFF;
    let roll = random.range(1, 0x64);
    let m = threshold(roll, 0x2680).min(7);
    c.material = m as u8;
    let factor = u32::from(word(0x2882 + 2 * u32::from(m)));
    c.price = (factor * (c.price & 0xFFFF) >> 2).max(1);
}

/// `+2075D`: an enchantment (`keep_material` its carry: `+20803`'s, after a material): else no material; drawn
/// (0 to 13) until its least level (a weapon's DS:23E9, armour's DS:2615) is the item's; its price (DS:23F7 or
/// DS:2623) added; its spell (DS:23DB or DS:2607: FFh, the enchantment itself at +0B) at +0C.
fn enchantment(random: &mut Random, c: &mut Choice, weapon: bool, level: u8, keep_material: bool) {
    if !keep_material {
        c.material = 0xFF;
    }
    let (least, prices, spells) = if weapon { (0x23E9, 0x23F7, 0x23DB) } else { (0x2615, 0x2623, 0x2607) };
    let e = loop {
        let e = random.range(0, 0x0E);
        if byte(least + u32::from(e)) <= level {
            break e;
        }
    };
    c.enchantment = e as u8;
    c.price = c.price.wrapping_add(u32::from(word(prices + 2 * u32::from(e))));
    let spell = byte(spells + u32::from(e));
    if spell == 0xFF {
        c.spell = e as u8;
    } else {
        c.attribute = spell;
        c.spell = 0xFF;
    }
}

/// The magic part: a roll of 1 to 10 against DS:22F8's thresholds (6, 9): a material, an enchantment, or both.
fn magic_part(random: &mut Random, c: &mut Choice, weapon: bool, level: u8) {
    let roll = random.range(1, 0x0B);
    match threshold(roll, 0x22F8).min(2) {
        0 => material(random, c),
        1 => enchantment(random, c, weapon, level, false),
        _ => {
            material(random, c);
            enchantment(random, c, weapon, level, true);
        }
    }
}

/// `+20971`: a weapon built from its choice.
fn weapon_built(c: &Choice) -> Item {
    let mut item = [0u8; ITEM];
    let k = u32::from(c.kind);
    item[0x0E] = 0x40 | 0x04;
    item[4..6].copy_from_slice(&word(0x22FB + 2 * k).to_le_bytes());
    item[3] = byte(0x229E + k);
    if c.magic {
        item[0x0E] |= 1;
        item[0x10] = c.material;
        if c.material == 0 {
            item[5] = item[5].wrapping_sub(2);
        } else if c.material != 0xFF {
            // DIV of the sign-extended bonus by 5, unsigned.
            let bonus = (byte(0x2678 + u32::from(c.material)) as i8 as i16 as u16 / 5) as u8;
            item[4] = item[4].wrapping_add(bonus);
            item[5] = item[5].wrapping_add(bonus);
        }
        item[0x0F] = c.enchantment;
        item[0x12] = c.spell;
        item[0x11] = c.attribute;
    } else {
        item[0x10] = 0xFF;
    }
    let price = ((c.price * 3) >> 2).max(1);
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0] = c.kind;
    let size = word(0x22B0 + 2 * k);
    item[1..3].copy_from_slice(&size.to_le_bytes());
    condition(&mut item, size, c.magic, c.price);
    item
}

/// `+20822`: a piece of armour built from its choice: a magic one plate's size, its rating 45 plus its material's
/// (DS:2678); a plain one by its material; a shield (pieces 7 to 10, `+18E42`) its own rating (DS:86FD) and no
/// material, a magic one its material's added (to 45 at most).
fn armour_built(c: &Choice) -> Item {
    let mut item = [0u8; ITEM];
    let p = u32::from(c.kind);
    item[0x0E] = 0x40;
    item[0] = c.kind;
    let price = ((c.price * 3) >> 2).max(1);
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    if c.magic {
        let size = word(0x252B + 2 * p);
        item[1..3].copy_from_slice(&size.to_le_bytes());
        condition(&mut item, size, true, c.price);
        item[0x0E] |= 1;
        item[4] = 0x2D;
        item[0x10] = c.material;
        if c.material != 0xFF {
            item[4] = item[4].wrapping_add(byte(0x2678 + u32::from(c.material)));
        }
        item[0x0F] = c.enchantment;
        item[0x12] = c.spell;
        item[0x11] = c.attribute;
    } else {
        let (bits, sizes, material, rating) = match c.plain_material {
            0 => (0x00, 0x252B, 0, 0x2D),
            1 => (0x10, 0x2515, 1, 0x1E),
            _ => (0x20, 0x24FF, 2, 0x0F),
        };
        item[0x0E] |= bits;
        let size = word(sizes + 2 * p);
        item[1..3].copy_from_slice(&size.to_le_bytes());
        condition(&mut item, size, false, c.price);
        item[0x10] = material;
        item[4] = rating;
    }
    if (7..=10).contains(&c.kind) {
        item[4] = byte(0x86FD + p - 7);
        item[0x0E] &= 0xCF;
        if item[0x0E] & 1 != 0 && item[0x10] != 0xFF {
            item[4] = item[4].wrapping_add(byte(0x2678 + u32::from(item[0x10]))).min(0x2D);
        }
    }
    item
}

/// `+20262`: a magic weapon at `level` (20 where `kind` is given: the kind it asks for if the level allows it).
pub fn magic_weapon(random: &mut Random, level: u8, kind: Option<u8>) -> Item {
    let level = if kind.is_some() { 0x14 } else { level };
    // +20542 with DS:13F0 1.
    let mut asked = kind;
    let k = loop {
        let k = match asked.take() {
            Some(k) => u16::from(k),
            None => random.range(0, 0x12),
        };
        if level >= byte(0x22E6 + u32::from(k)) {
            break k;
        }
    };
    let mut c = Choice { magic: true, kind: k as u8, ..Default::default() };
    c.price = u32::from(byte(0x22D4 + u32::from(k)));
    magic_part(random, &mut c, true, level);
    weapon_built(&c)
}

/// `+2028E`: a magic piece of armour at `level` (the piece `kind` asks for if the level allows it).
pub fn magic_armour(random: &mut Random, level: u8, kind: Option<u8>) -> Item {
    // +2062D with DS:13F0 1.
    let mut asked = kind;
    let p = loop {
        let p = match asked.take() {
            Some(p) => u16::from(p),
            None => random.range(0, 0x0B),
        };
        if byte(0x2541 + u32::from(p)) <= level {
            break p;
        }
    };
    let mut c = Choice { magic: true, kind: p as u8, ..Default::default() };
    c.price = u32::from(byte(0x24F4 + u32::from(p)));
    magic_part(random, &mut c, false, level);
    armour_built(&c)
}

/// `+1D13A`: a potion: one of 15 (a draw), its price (DS:2A20), flags 4Dh, its effect (DS:2A11), its +4 the clock's
/// minutes' two words added.
pub fn potion(random: &mut Random, minutes: u32) -> Item {
    let mut item = [0u8; ITEM];
    let p = random.below(0x0F);
    item[0] = p as u8;
    let price = u32::from(word(0x2A20 + 2 * u32::from(p)));
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0x0E] = 0x40 | 1 | 0x0C;
    item[0x11] = byte(0x2A11 + u32::from(p));
    item[0x12] = 0xFF;
    let stamp = (minutes as u16).wrapping_add((minutes >> 16) as u16);
    item[4..6].copy_from_slice(&stamp.to_le_bytes());
    item
}

/// The magic item's record (DS:7033..703D) `+1CD76` builds the item from.
#[derive(Default)]
pub(crate) struct Magic {
    /// +0: the kind (0, 1, 2), +1 its type, +2 the enchantment's group, +3 the enchantment, +4 the charges or the
    /// attribute, +5 the price, +9 and +0A the spell and the attribute.
    kind: u8,
    of: u8,
    group: u8,
    enchantment: u8,
    amount: u8,
    price: u32,
    spell: u8,
    attribute: u8,
}

/// `+1D188`: a magic item at `level` (`of` its type asked for, FFh none: the third kind draws its own), one of the
/// three kinds (a draw of 3); none where the second asks a level under 7.
pub fn magic_item(random: &mut Random, level: u8, of: u8) -> Option<Item> {
    let m = magic_record(random, level, of)?;
    Some(magic_built(&m))
}

impl Magic {
    /// A record from its 11 bytes (a mages' guild's stock's).
    pub(crate) fn from_bytes(b: &[u8; 11]) -> Magic {
        Magic {
            kind: b[0],
            of: b[1],
            group: b[2],
            enchantment: b[3],
            amount: b[4],
            price: u32::from_le_bytes([b[5], b[6], b[7], b[8]]),
            spell: b[9],
            attribute: b[10],
        }
    }

    /// `+1CD76`: the item built from the record.
    pub(crate) fn built(&self) -> Item {
        magic_built(self)
    }

    /// The record's 11 bytes as DS:7033 holds them (a mages' guild's stock keeps them so).
    pub(crate) fn bytes(&self) -> [u8; 11] {
        let mut b = [0u8; 11];
        b[0] = self.kind;
        b[1] = self.of;
        b[2] = self.group;
        b[3] = self.enchantment;
        b[4] = self.amount;
        b[5..9].copy_from_slice(&self.price.to_le_bytes());
        b[9] = self.spell;
        b[10] = self.attribute;
        b
    }

    /// DS:12C9's sum the makers add as they draw (`+1CEA6`: 0Ah, `+1CF57`: 64h, `+1CFF0`: 3E8h; the type; a ring's
    /// group 5, 0Ah or 0Fh and, but for the third group's, its enchantment; a crystal's enchantment; a trinket's
    /// material): `+1C87B` takes it as the item's key.
    pub(crate) fn key(&self) -> u16 {
        let of = u16::from(self.of);
        match self.kind {
            0 => {
                let group = 5 * (u16::from(self.group) + 1);
                let e = if self.group < 2 { u16::from(self.enchantment) } else { 0 };
                0x0A + of + group + e
            }
            1 => 0x64 + of + u16::from(self.enchantment),
            _ => 0x3E8 + of + u16::from(self.amount),
        }
    }
}

/// The makers of `+1D188` (and of a mages' guild's stock, `+1C7FC`): a magic item's record at `level`.
pub(crate) fn magic_record(random: &mut Random, level: u8, of: u8) -> Option<Magic> {
    let mut m = Magic::default();
    // DS:7109 1 as +1D188 runs: the first two kinds take `of` when given, the third always draws.
    let of_or = |random: &mut Random, table: u32| {
        if of != 0xFF { u16::from(of) } else { threshold(random.percent(), table) }
    };
    match random.below(3) {
        0 => {
            // +1CEA6: its type by a percent against DS:1DEB, then its enchantment (`+1D058`, `+1D08B`, `+1D0BE`).
            m.kind = 0;
            m.of = of_or(random, 0x1DEB) as u8;
            let (group, count, least, attributes) = match random.below(3) {
                0 => (0, 0x0F, 0x1EDD, 0x1ECE),
                1 => (1, 9, 0x1F84, 0x1F7B),
                _ => (2, 8, 0x2010, 0x2008),
            };
            m.group = group;
            let e = loop {
                let e = random.below(count);
                if level >= byte(least + u32::from(e)) {
                    break e;
                }
            };
            m.enchantment = e as u8;
            m.attribute = byte(attributes + u32::from(e));
            m.spell = 0xFF;
            // +1CEF5: the price, by the type, plus the charges (a draw in the type's range) times the
            // enchantment's (DS:1EEC, 1F8D or 2018 by the group).
            let t = 2 * u32::from(m.of);
            m.price = u32::from(word(0x1DF3 + t));
            let per = word(match m.group {
                0 => 0x1EEC,
                1 => 0x1F8D,
                _ => 0x2018,
            } + 2 * u32::from(m.enchantment));
            m.amount = random.range(u16::from(byte(0x1DFB + t)), u16::from(byte(0x1DFC + t))) as u8;
            m.price = m.price.wrapping_add(u32::from(u16::from(m.amount).wrapping_mul(per)));
        }
        1 => {
            // +1CF57: none under level 7; its type by a percent against DS:2042, its enchantment (DS:20B3's least
            // levels, DS:20CB's attribute or the enchantment), the price (DS:20BB and DS:204A).
            if level < 7 {
                return None;
            }
            m.kind = 1;
            m.of = of_or(random, 0x2042) as u8;
            let e = loop {
                let e = random.below(8);
                if level >= byte(0x20B3 + u32::from(e)) {
                    break e;
                }
            };
            m.enchantment = e as u8;
            let a = byte(0x20CB + u32::from(e));
            if a != 0xFF {
                m.attribute = a;
                m.spell = 0xFF;
            } else {
                m.spell = e as u8;
            }
            m.price = u32::from(word(0x20BB + 2 * u32::from(e))).wrapping_add(u32::from(word(0x204A + 2 * u32::from(m.of))));
        }
        _ => {
            // +1CFF0: its type a draw of 4, its material by a roll of 76 to 99 against DS:20D3, the price DS:20D8's
            // times 50.
            m.kind = 2;
            m.of = random.below(4) as u8;
            let roll = random.range(0x4C, 0x64);
            m.amount = threshold(roll, 0x20D3) as u8;
            m.enchantment = 0xFF;
            // MUL BX of a word: the product's low word.
            m.price = u32::from(word(0x20D8 + 2 * u32::from(m.amount)).wrapping_mul(50));
        }
    }
    Some(m)
}

/// `+1CD76`: a magic item built from its record.
fn magic_built(m: &Magic) -> Item {
    let mut item = [0u8; ITEM];
    item[0x0E] = 0x40 | 1 | 8;
    item[6..8].copy_from_slice(&1u16.to_le_bytes());
    item[8..10].copy_from_slice(&1u16.to_le_bytes());
    match m.kind {
        0 => {
            item[0x10] = m.group;
            item[3] = m.amount;
            item[6..8].copy_from_slice(&u16::from(m.amount).to_le_bytes());
            item[0x0F] = m.enchantment;
        }
        2 => {
            item[0x0E] |= 0x20;
            item[0x10] = m.amount;
            item[4] = byte(0x2678 + 3 + u32::from(m.amount));
            item[0x0F] = 0xFF;
        }
        _ => {
            item[0x0E] |= 0x10;
            item[0x0F] = m.enchantment;
        }
    }
    item[0] = m.of;
    let price = (m.price >> 2).wrapping_mul(3);
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0x12] = m.spell;
    item[0x11] = m.attribute;
    item
}

/// The piles of gold and items on the levels (DS:0FF2 of them, their table at EMS context 6's 9030:A000).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piles {
    /// DS:0FF2.
    pub count: u8,
    /// 200 records of 1Ch bytes: +0 in use, +1 the treasure's kind, +2 the cell (the map's byte offset), +4 the
    /// level, +5 the gold (FFFFh none), +7 FFh, +9 the item (19 bytes).
    pub records: Vec<u8>,
    /// DS:4BF6..4C11: the pile being made, a record as those, kept between tries and calls (a gold pile keeps the
    /// item bytes the last one left).
    pub building: Vec<u8>,
}

impl Default for Piles {
    fn default() -> Self {
        Piles { count: 0, records: vec![0; PILES * PILE], building: vec![0; PILE] }
    }
}

impl Arena {
    /// `+24531`: the treasure's kind of the place: the wilderness 5; outdoors or not in a building 3; a palace 1, a
    /// noble's 2, a crypt or a tower 4, else 0.
    pub(crate) fn treasure_kind(&self) -> u8 {
        if self.flags.world2 & 0x200 != 0 {
            5
        } else if self.flags.world & 4 != 0 || self.level.location_kind != 4 {
            3
        } else {
            match self.town.building {
                1 => 1,
                3 => 2,
                8 | 0x0B => 4,
                _ => 0,
            }
        }
    }

    /// `+24330` with DS:4C91 FFh (as a level is entered): with fewer than 200 piles, outside a building but a crypt
    /// or a tower (or with DS:191D), and more than one TARG cell, up to half of them (`+245F3`) tries: none once the
    /// level has that many (`+24431`); each kind of treasure by its chance (DS:4D5A: gold, a magic item or a potion,
    /// a worn weapon or armour, a magic weapon or armour), at a TARG cell not taken yet (`+24628`); each a pile
    /// (`+24588`), and a pile's flat on the cell (`+244F8`).
    pub(crate) fn treasure_placed(&mut self, tick: &rrc_runtime::Tick) {
        // +2445F: the cells taken (DS:1395's 25 words) none.
        let mut taken: Vec<u8> = Vec::new();
        if self.piles.records.len() < PILES * PILE {
            self.piles.records.resize(PILES * PILE, 0);
        }
        if self.piles.count == 0xC8 {
            return;
        }
        if self.level.location_kind == 4
            && !matches!(self.town.building, 8 | 0x0B)
            && self.games.loaded_80 == 0
        {
            return;
        }
        if (self.level.target_count as i8) <= 1 {
            return;
        }
        // +245F3: half the targets, at least 1.
        let most = ((u16::from(self.level.target_count) * 50 / 100).max(1)) as u8;
        self.piles.building.resize(PILE, 0);
        for _ in 0..most {
            self.treasure_try(tick, Some((&mut taken, most)), 0);
        }
    }

    /// `+24330` with DS:4C91 0 (from `+24B1A`): a pile's flat clicked at `cell` with none of the level's piles
    /// there, the treasure made as it is clicked: one try, no cap (`+24431`), each pile at the clicked cell (DS:12C0,
    /// `+243E3`), and no flat put (`+244F8`).
    pub(crate) fn treasure_made_here(&mut self, tick: &rrc_runtime::Tick, cell: u16) {
        if self.piles.records.len() < PILES * PILE {
            self.piles.records.resize(PILES * PILE, 0);
        }
        self.piles.building.resize(PILE, 0);
        self.treasure_try(tick, None, cell);
    }

    /// `+2437F` to `+2440E`, one try of `+24330`: with DS:4C91 FFh (`placed`: the cells taken and the tries, the
    /// cap's fallback) at a TARG cell with the level's cap, the pile's flat put; with 0 each pile at `clicked` (DS:12C0)
    /// once it is made.
    fn treasure_try(&mut self, tick: &rrc_runtime::Tick, mut placed: Option<(&mut Vec<u8>, u8)>, clicked: u16) {
        // +2446A: no piles: the table cleared.
        if self.piles.count == 0 {
            self.piles.records.fill(0);
        }
        let kind = self.treasure_kind();
        let number = self.level.number;
        self.piles.building[4] = number;
        self.piles.building[1] = kind;
        if let Some((_, most)) = placed {
            // +24431: the level's piles already as many as the cap, counted one by one, the cap read at each of
            // this level's (none read with no pile): DS:4D76's, read with DS the page frame's (quirk
            // treasure_cap_from_page_frame: E000:4D76's byte, which the presentation's loading changes in the pass).
            let mut here = 0u8;
            let full = (0..usize::from(self.piles.count)).any(|i| {
                if self.piles.records[i * PILE + 4] != number {
                    return false;
                }
                here = here.wrapping_add(1);
                let cap = if rrc_runtime::keeps("treasure_cap_from_page_frame") {
                    tick.inputs.at_site("ACD.EXE+2444C").u8("treasure_cap")
                } else {
                    most
                };
                here >= cap
            });
            if full {
                return;
            }
        }
        // +245CF: each kind by its chance.
        let chances = program().bytes(DS + 0x4D5A + 4 * u32::from(kind), 4).to_vec();
        let mut chosen = [false; 4];
        for (c, &chance) in chosen.iter_mut().zip(&chances) {
            if self.random.range(1, 0x65) <= u16::from(chance) {
                *c = true;
            }
        }
        if chosen.iter().any(|&c| c) {
            self.piles.building[0] = 1;
            if let Some((taken, _)) = placed.as_mut() {
                let Some(cell) = self.target_taken(taken) else { return };
                self.piles.building[2..4].copy_from_slice(&cell.to_le_bytes());
            }
        }
        for (which, _) in chosen.iter().enumerate().filter(|(_, c)| **c) {
            let mut pile = [0u8; PILE];
            pile.copy_from_slice(&self.piles.building[..PILE]);
            let done = match which {
                0 => self.treasure_gold(kind, &mut pile),
                1 => self.treasure_magic(kind, &mut pile),
                2 => self.treasure_worn(kind, &mut pile),
                _ => self.treasure_magic_arms(kind, &mut pile),
            };
            if done && placed.is_none() {
                // +243E3: DS:4BF8 the clicked cell, DS:4BFA the level's number.
                pile[2..4].copy_from_slice(&clicked.to_le_bytes());
                pile[4] = number;
            }
            self.piles.building.copy_from_slice(&pile);
            if done {
                self.pile_added(&pile);
            }
        }
        if placed.is_some() {
            // +244F8 even where nothing was chosen (never: the gold's chance is 100 but in the wilderness), on the
            // last pile's cell.
            let cell = u16::from_le_bytes([self.piles.building[2], self.piles.building[3]]);
            self.pile_flat(&chosen, cell);
        }
    }

    /// `+24628`: a TARG cell drawn (0 to the count less 2: the last never) until one not taken (`+2460E`: DS:1395's
    /// list, the index + 64h) whose x isn't FFh; its map offset (y << 8 | x << 1).
    fn target_taken(&mut self, taken: &mut Vec<u8>) -> Option<u16> {
        let count = u16::from(self.level.target_count);
        for _ in 0..10_000 {
            let i = self.random.range(0, count.wrapping_sub(1));
            let mark = (i as u8).wrapping_add(0x64);
            if taken.contains(&mark) {
                continue;
            }
            taken.push(mark);
            let t = self.level.targets.get(usize::from(i)).copied().unwrap_or(0xFFFF);
            let [x, y] = t.to_le_bytes();
            if x == 0xFF {
                continue;
            }
            return Some(u16::from_le_bytes([x.wrapping_mul(2), y]));
        }
        unported("a level's treasure with no TARG cell left (ACD.EXE+24628 loops)");
        None
    }

    /// `+24688`: gold by the kind (DS:4D22): a house's 2 to 10 (half in a village, else doubled), a palace's by the
    /// location's type (DS:4BEE), a noble's ten times a house's, a dungeon's and a crypt's 1 to 100 plus the level
    /// squared, the wilderness's 1 to 5. False where the original makes no pile of it.
    fn treasure_gold(&mut self, kind: u8, pile: &mut [u8; PILE]) -> bool {
        // The pile's record as the last left it: only the gold and +7 set. `+2485A`: a village's halved by `shr`,
        // whose carry (the roll's low bit) is the flag `+24688` returns: the caller (`+243DA`) takes it for a failure
        // and makes no pile (quirk village_house_gold_odd_dropped). The other kinds' `add` and `mul` leave it clear.
        let house = |a: &mut Arena| {
            let g = a.random.range(2, 0x0B);
            if a.location.kind == 2 { (g >> 1, g & 1 != 0) } else { (g.wrapping_add(g), false) }
        };
        let (gold, carry) = match kind {
            0 => house(self),
            1 => (word(0x4BEE + 2 * u32::from(self.location.kind)), false),
            2 => (house(self).0.wrapping_mul(10), false),
            3 | 4 => {
                let roll = self.random.range(1, 0x65);
                let n = u16::from(self.level.number);
                (n.wrapping_mul(n).wrapping_add(roll), false)
            }
            // DS:4D22's sixth entry, +24705: a roll of 1 to 5.
            _ => (self.random.range(1, 6), false),
        };
        pile[7] = 0xFF;
        pile[5..7].copy_from_slice(&gold.to_le_bytes());
        !(carry && rrc_runtime::keeps("village_house_gold_odd_dropped"))
    }

    /// The items' level by the kind (DS:4D2C): a house's 1 to 5, a palace's 16, 14 or 12 by the location's type, a
    /// noble's 2 to 10, a dungeon's (the level + 1) times 5, a crypt's the level times 3; and the BX it leaves, which
    /// a magic weapon or armour takes as its kind (quirk treasure_magic_kind_leaked).
    fn treasure_level(&mut self, kind: u8) -> (u8, u16) {
        let n = u16::from(self.level.number);
        match kind {
            0 => (self.random.range(1, 6) as u8, 5),
            1 => (
                match self.location.kind {
                    0 => 0x10,
                    1 => 0x0E,
                    _ => 0x0C,
                },
                2,
            ),
            2 => (self.random.range(2, 0x0B) as u8, 9),
            3 => (((n + 1) * 5) as u8, 5),
            4 => ((n * 3) as u8, 3),
            _ => {
                // The wilderness's kind 5: DS:4D2C holds five handlers, its sixth word is 7525h (the text after it,
                // "%u gold piece"), a call into a drawing loop (+2B855). Never in play: the wilderness has no TARG
                // cell, refuses a flat's click (`world_flags` & 4), and every level and building entered clears
                // `world_flags2` & 200h first (+00997, +00936, +009FA); an error that changes nothing the game does.
                unported("a level's treasure in the wilderness (DS:4D2C's sixth word, 7525h: a call into +2B855)");
                (0, 0xFFFF)
            }
        }
    }

    /// `+2469C`: with the seed odd, a magic item (none under level 3, or where `+1D188` makes none), else a potion;
    /// its flags | 2.
    fn treasure_magic(&mut self, kind: u8, pile: &mut [u8; PILE]) -> bool {
        pile[5..7].copy_from_slice(&0xFFFFu16.to_le_bytes());
        let (level, _) = self.treasure_level(kind);
        // +246AD: DS:13CC the level (`+1D196` writes it again).
        self.scratch_level = level;
        let mut item = if self.random.seed & 1 != 0 {
            if level < 3 {
                return false;
            }
            // +1D188: DS:13C8 (`rest_room`, shared) its BL, FFh.
            self.resting.room = 0xFF;
            match magic_item(&mut self.random, level, 0xFF) {
                Some(item) => item,
                None => return false,
            }
        } else {
            potion(&mut self.random, self.clock.minutes)
        };
        item[0x0E] |= 2;
        pile[7] = 0xFF;
        pile[9..9 + ITEM].copy_from_slice(&item);
        true
    }

    /// `+2474C`: a worn weapon or piece of armour at level 16 (a draw's bit: armour, `+201C9`, or a weapon,
    /// `+201F2`), its condition a share (DS:4D73: 25, 75 or 100 percent; by a draw of 3, or of 1 to 3 as 2 at most
    /// for the kinds DS:4D6E marks) of its most.
    fn treasure_worn(&mut self, kind: u8, pile: &mut [u8; PILE]) -> bool {
        let _ = self.treasure_level(kind);
        // +24757, +24768: DS:13CC 16, and the makers' with no piece or kind asked.
        self.scratch_level = 0x10;
        let mut item = if self.random.word() & 1 == 0 {
            crate::wake::armour(&mut self.random, 0x10)
        } else {
            crate::wake::weapon(&mut self.random, 0x10)
        };
        let share = if byte(0x4D6E + u32::from(kind)) != 0 {
            let r = self.random.range(1, 4);
            if r == 3 { 2 } else { r }
        } else {
            self.random.range(0, 3)
        };
        let most = u16::from_le_bytes([item[8], item[9]]);
        let pct = u32::from(byte(0x4D73 + u32::from(share)));
        let c = ((u32::from(most) * pct / 100) as u16).max(1);
        item[6..8].copy_from_slice(&c.to_le_bytes());
        pile[7] = 0xFF;
        pile[5..7].copy_from_slice(&0xFFFFu16.to_le_bytes());
        pile[9..9 + ITEM].copy_from_slice(&item);
        true
    }

    /// `+247F8`: a magic weapon (`+20262`) or piece of armour (`+2028E`) by a draw's bit, at level 16, of the kind
    /// the level's handler left in BX (quirk treasure_magic_kind_leaked; fixed, of a kind drawn); a magic one's
    /// flags | 2.
    fn treasure_magic_arms(&mut self, kind: u8, pile: &mut [u8; PILE]) -> bool {
        let (_, leaked) = self.treasure_level(kind);
        let asked = if rrc_runtime::keeps("treasure_magic_kind_leaked") && leaked != 0xFFFF {
            Some(leaked as u8)
        } else {
            None
        };
        let weapon = self.random.word() & 1 != 0;
        // +24803, +24811: DS:13CC 16; a magic weapon with a kind asked 20 (+20272).
        self.scratch_level = if weapon && asked.is_some() { 0x14 } else { 0x10 };
        let mut item = if weapon {
            magic_weapon(&mut self.random, 0x10, asked)
        } else {
            magic_armour(&mut self.random, 0x10, asked)
        };
        if item[0x0F] != 0xFF {
            item[0x0E] |= 2;
        }
        pile[7] = 0xFF;
        pile[5..7].copy_from_slice(&0xFFFFu16.to_le_bytes());
        pile[9..9 + ITEM].copy_from_slice(&item);
        true
    }

    /// `+24D11`: a pile of `item` made on the player's cell (`moved_position`'s, DS:C3D0 and C3D4, each a cell of 128,
    /// as the map's byte offset), in EMS context 6: the pile being made (DS:4BF6) in use, the treasure's kind of the
    /// place (`+24531`), the level's number (DS:BB0A), no gold (FFFFh), +7 FFh, +8 1 (placed as the sheet closes,
    /// `+24D69`), the item; appended (`+24588`).
    pub(crate) fn pile_dropped(&mut self, item: &[u8; ITEM]) {
        self.piles.building.resize(PILE, 0);
        let row = (self.moved.y >> 7) as u8;
        let column = ((self.moved.x >> 7) as u8).wrapping_add((self.moved.x >> 7) as u8);
        let kind = self.treasure_kind();
        let number = self.level.number;
        let b = &mut self.piles.building;
        b[9..9 + ITEM].copy_from_slice(item);
        b[5..7].copy_from_slice(&0xFFFFu16.to_le_bytes());
        b[7] = 0xFF;
        b[0] = 1;
        b[2..4].copy_from_slice(&u16::from_le_bytes([column, row]).to_le_bytes());
        b[8] = 1;
        b[1] = kind;
        b[4] = number;
        let mut pile = [0u8; PILE];
        pile.copy_from_slice(&self.piles.building[..PILE]);
        self.pile_added(&pile);
    }

    /// `+24588`: the pile being built (DS:4BF6, `pile`) appended to the table, made right first where it is
    /// (`+245AD`: one with no gold, no FFh at +7 and no price at +13h: its gold 15).
    fn pile_added(&mut self, pile: &[u8; PILE]) {
        let at = usize::from(self.piles.count) * PILE;
        let mut pile = *pile;
        let gold = u16::from_le_bytes([pile[5], pile[6]]);
        let price = u32::from_le_bytes([pile[0x13], pile[0x14], pile[0x15], pile[0x16]]);
        if gold == 0xFFFF && pile[7] == 0xFF && price == 0 {
            pile[5..7].copy_from_slice(&0x0Fu16.to_le_bytes());
            if let Some(b) = self.piles.building.get_mut(5..7) {
                b.copy_from_slice(&0x0Fu16.to_le_bytes());
            }
        }
        if let Some(slot) = self.piles.records.get_mut(at..at + PILE) {
            slot.copy_from_slice(&pile);
        }
        self.piles.count = self.piles.count.wrapping_add(1);
    }

    /// `+244F8`: the pile's flat on its cell: kind 3's (the INF's `*ITEM 3`) for a magic weapon or armour alone, else
    /// a draw of 4 to 6.
    fn pile_flat(&mut self, chosen: &[bool; 4], cell: u16) {
        let only_armour = chosen == &[false, false, false, true];
        let k = if only_armour { 3 } else { self.random.range(4, 7) };
        let flat = self.level.flat_kinds.get(usize::from(k)).copied().unwrap_or(0xFF);
        if let Some(map) = self.map.as_mut()
            && let Some(c) = map.get_mut(usize::from(cell >> 1))
        {
            *c = u16::from_le_bytes([flat, 0x80]);
        }
    }

    /// `+047D7`: the floor's cells whose flat (the low byte) is a creature's (DS:C954's 64) none.
    pub(crate) fn creature_floor_flats_cleared(&mut self) {
        let flats: Vec<u8> = self.level.creature_flats.iter().take(0x40).copied().collect();
        if let Some(floor) = self.floor.as_mut() {
            for w in floor.iter_mut().take(0x4000) {
                let low = *w as u8;
                if low != 0 && flats.contains(&low) {
                    *w &= 0xFF00;
                }
            }
        }
    }
}
