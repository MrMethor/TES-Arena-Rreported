//! People made (roadmap phases 5 and 9; notes/systems.md, "People"): a person's record (`+14F05`) is a seed of 16
//! bytes drawn on the game's generator (`+151F9`: the level, the class, the seed, the gender, the race, a second
//! attribute's roll), then the record made from it on the seed's own (`+14E5D`: its portrait's draws, its name, its
//! attributes, spell points, hit points and experience), the game's generator put back after. The crime's guards
//! (`+03F0C`, `+14D00`) are one to three of them, their attributes, race and arms the town's.

use crate::wake::Waking;
use crate::{Creature, Item, unported};

const DS: u32 = 0x3BA00;
const SEG_3276: u32 = 0x32760;
/// The races' attributes' bases (3276:3A63, 16 a race: a man's 8, a woman's 8).
const RACE_BASES: u32 = SEG_3276 + 0x3A63;
/// A level's shares of 100 (DS:419A, three) and a class's (3276:6157, 18; DS:2A50 their classes).
const LEVEL_SHARES: u32 = DS + 0x419A;
const CLASS_SHARES: u32 = SEG_3276 + 0x6157;
const CLASSES: u32 = DS + 0x2A50;
/// A class's health die (DS:2BD5, by class & 1Fh).
const HEALTH_DICE: u32 = DS + 0x2BD5;
/// The experience's factors by the class's band (DS:419D: below 6, below 0Ch, the rest).
const EXPERIENCE: u32 = DS + 0x419D;
/// The guards: their kind's shares of 100 (DS:41AD), their least level by the location's type (DS:41AA), their
/// attributes by the type and the kind (3276:3AE3, 18h a type, 8 a kind), their armour's four pieces (3276:6169)
/// and a shield by the kind (3276:616D).
const GUARD_SHARES: u32 = DS + 0x41AD;
const GUARD_LEVELS: u32 = DS + 0x41AA;
const GUARD_ATTRIBUTES: u32 = SEG_3276 + 0x3AE3;
const GUARD_ARMOUR: u32 = SEG_3276 + 0x6169;
const GUARD_SHIELDS: u32 = SEG_3276 + 0x616D;
/// The guards' class (`+14D62`'s AX) and their weapon's kind (`+14E37`'s BX).
const GUARD_CLASS: u8 = 0x10;
const GUARD_WEAPON: u8 = 5;
/// A record's bytes.
const RECORD: usize = 1054;
/// The creatures' records' segment (`creature_data_segment`, allocated at the start: the same in every run).
const CREATURE_SEGMENT: u32 = 0x6B4E;

fn byte(at: u32) -> u8 {
    rrc_runtime::original::program().bytes(at, 1)[0]
}

impl Waking<'_> {
    /// `+151F9`: a person's seed: its level (+6; none given, `+1525F`: a roll of 100 against DS:419A's three
    /// shares), its class (+5; none given, or the level drawn, `+15277`: against 3276:6157's 18, DS:2A50's class), the
    /// generator's seed
    /// (+0), the gender (+7, `+152A5`: a roll of 100 below 25), the race (+4, a draw of 8), the second attribute's
    /// roll (+8, `+152B3`: dice of 20 made 0-255 and the race's base), and a word's low byte not FFh (+0Bh, `+00250`).
    pub(crate) fn person_seed(&mut self, class: Option<u8>, level: u8) -> [u8; 16] {
        let mut seed = [0u8; 16];
        // +1520C: a level drawn goes on into the class's draw, the class given or not (quirk
        // `person_level_zero_class_rolled`; fixed, the class given kept).
        let class = if level == 0 {
            seed[6] = self.share_drawn(LEVEL_SHARES, 3);
            if rrc_runtime::keeps("person_level_zero_class_rolled") { None } else { class }
        } else {
            seed[6] = level;
            class
        };
        seed[5] = match class {
            Some(c) => c,
            None => byte(CLASSES + u32::from(self.share_drawn(CLASS_SHARES, 0x12))),
        };
        seed[0..4].copy_from_slice(&self.random.seed.to_le_bytes());
        seed[7] = u8::from(self.random.percent() < 0x19);
        seed[4] = self.random.below(8) as u8;
        let base = RACE_BASES + 16 * u32::from(seed[4]) + if seed[7] != 0 { 8 } else { 0 };
        let rolled = crate::attributes::scale_up(crate::attributes::roll(self.random, 0x14) as i16) as u8;
        seed[8] = rolled.wrapping_add(byte(base + 1));
        seed[0x0B] = loop {
            let w = self.random.word() as u8;
            if w != 0xFF {
                break w;
            }
        };
        seed
    }

    /// `+1525F`, `+15277`: a roll of 100, then the shares added up (a byte each) until one reaches it: its place.
    fn share_drawn(&mut self, table: u32, count: u32) -> u8 {
        let roll = self.random.percent() as i16;
        let mut sum = 0u8;
        let mut at = 0u32;
        while at < count {
            sum = sum.wrapping_add(byte(table + at));
            if roll <= i16::from(sum) {
                break;
            }
            at += 1;
        }
        at as u8
    }

    /// `+14E5D`: record `slot` made from `seed`, its first 8 bytes the record's (the race's bit 7 cleared), on the
    /// seed's generator: the portrait's draw (+8: the race × 20h and a draw of 20h, 1Fh for race 7, `+14F3F`) and
    /// another of 10 not among the party's portraits (`+15169`, +6Bh); then from the seed again its name (`+1214B`,
    /// +9: its first two bytes `damage_low` and `damage_high`); the attributes (`+1504C`: dice of 20 and one, made
    /// 0-255, the race's bases; the base attributes a copy), the second the seed's (+8); `+150DF`: the creature
    /// levels (`+26C29`), the spell points by the second's percent (`+15113`), `record_derive`, the stamina; the hit
    /// points the class's die (at least 1) for each level and one more, and 25 (`+151A9`); the experience the level
    /// squared times its band's factor, a word (`+152DA`). The game's generator put back.
    pub(crate) fn person_record(&mut self, slot: usize, seed: &[u8; 16], party: &[u8]) -> Creature {
        let kept = self.random.clone();
        let mut c = Creature { items: vec![Item::default(); 40], ..Creature::default() };
        c.seed = u32::from_le_bytes([seed[0], seed[1], seed[2], seed[3]]);
        c.race = seed[4] & 0x7F;
        c.class = seed[5];
        c.level = seed[6];
        let female = seed[7] != 0;
        self.random.seed = c.seed;
        // +14F3F, +15169: the portrait's draws (the presentation's numbers, unmapped).
        self.portrait_roll(if c.race == 7 { 0x1F } else { 0x20 });
        let base = u16::from(c.race).wrapping_mul(10);
        loop {
            let r = self.random.below(10);
            let v = r.wrapping_add(base) as u8;
            if !party.iter().any(|&p| p != 0xFF && p == v) {
                break;
            }
        }
        self.random.seed = c.seed;
        let name = crate::codes::generated_name(c.race, female, c.seed);
        c.damage_low = name.first().copied().unwrap_or(0);
        c.damage_high = name.get(1).copied().unwrap_or(0);
        let at = slot * RECORD;
        if let Some(bytes) = self.carried.get_mut(at + 9..at + 0x28) {
            bytes.fill(0);
            for (b, &n) in bytes.iter_mut().zip(name.iter()) {
                *b = n;
            }
        }
        // +151A9: +1504C's attributes, kept as the base; the second the seed's.
        let bases = RACE_BASES + 16 * u32::from(c.race) + if female { 8 } else { 0 };
        for i in 0..8 {
            let v = crate::attributes::scale_up(crate::attributes::roll(self.random, 0x14) as i16 + 1) as u8;
            c.attributes[i] = v.wrapping_add(byte(bases + i as u32));
        }
        c.base_attributes = c.attributes;
        c.attributes[1] = seed[8];
        // +150DF.
        crate::status_effects::creature_levels(self.carried, self.creature_table, slot, &c);
        let (most, points) = crate::items::spell_points(c.class, crate::items::percent(i16::from(c.attributes[1])));
        (c.magic, c.max_magic) = (points, most);
        crate::items::derive(&mut c);
        let die = u16::from(byte(HEALTH_DICE + u32::from(c.class & 0x1F)));
        let hp = crate::attributes::roll(self.random, die).wrapping_add(c.health_shown as u16).max(1);
        (c.hp, c.max_hp) = (hp, hp);
        c.stamina = (u16::from(c.attributes[0]) + u16::from(c.attributes[5])) << 6;
        // +151D3: the hit points again, a die for each level and one more, and 25.
        let mut most = 0u16;
        for _ in 0..=c.level {
            most = most.wrapping_add(crate::attributes::roll(self.random, die).max(1));
        }
        c.max_hp = most.wrapping_add(0x19);
        c.hp = c.max_hp;
        // +152DA.
        let band = if c.class < 6 {
            0
        } else if c.class < 0x0C {
            1
        } else {
            2
        };
        let level = u16::from(c.level);
        c.experience = u32::from(level.wrapping_mul(level).wrapping_mul(u16::from(byte(EXPERIENCE + band))));
        *self.random = kept;
        c
    }

    /// `+14D00`'s guards: `player_state` & EFFFh, the citizens gone (`+23B7A`: those not gone already), the blend's
    /// colours, the pictures' scale and height and the ambient sound none; the kind (`+14DFC`: a roll of 100 against
    /// DS:41AD's shares), the level (`+14DE1`: the type's least, DS:41AA, and the kind, and a draw of 3 more), one to
    /// three (a draw of 3 and one), each a person of class 10h at that level in the records from the first
    /// (`+14D62`): its race the province's, its attributes the type's and the kind's (3276:3AE3), flags C00h, and
    /// its arms worn (`+14E0D`); then the people's names (`+26C83`, text) and pictures (`+25CA0` with AL 1: the
    /// enemies' actors not monsters'), and placed near the player (`+25D0A`).
    pub(crate) fn guards(&mut self, province: u8, location_type: u8, party: &[u8], gone: u8) {
        self.player.state &= !0x1000;
        for actor in self.actors.iter_mut().take(15) {
            if actor.state != gone {
                actor.flags |= 0x4000;
            }
        }
        *self.blend = None;
        self.level.ambient_sound = -1;
        let roll = self.random.percent() as u8;
        let mut kind = 0u32;
        while roll > byte(GUARD_SHARES + kind) {
            kind += 1;
        }
        let least = u16::from(byte(GUARD_LEVELS + u32::from(location_type))).wrapping_add(kind as u16);
        let level = self.random.range(least, least.wrapping_add(3)) as u8;
        let count = self.random.below(3) + 1;
        for slot in 0..usize::from(count) {
            let seed = self.person_seed(Some(GUARD_CLASS), level);
            let mut c = self.person_record(slot, &seed, party);
            c.race = province;
            let at = GUARD_ATTRIBUTES + 0x18 * u32::from(location_type) + 8 * kind;
            c.attributes.copy_from_slice(rrc_runtime::original::program().bytes(at, 8));
            c.flags |= 0x0C00;
            self.guard_armed(&mut c, kind as u8);
            if let Some(r) = self.creatures.get_mut(slot) {
                *r = c;
            } else {
                unported("a guard past the creatures' records (ACD.EXE+14D3A)");
            }
        }
        self.people_described();
        self.people_woken();
        self.people_placed(count);
    }

    /// `+14F3F`'s draw, which runs with DS the creatures' segment (6B4Eh): `random_word` reads its pool's pointer,
    /// count and seed at DS:91EE on, there the level's map (it starts 8910h after the creatures' segment, at 73DFh;
    /// in a town's streets at 6D5Eh), and writes them back (quirk `person_portrait_roll_in_map`; fixed, the game's
    /// generator's draw): with a pool's segment (DS:91F0) its offset (DS:91EE) 2 more and its count (DS:91F2) one
    /// less (at 0 refilled through that pointer, wherever it points: not ported), the word read from it the
    /// portrait's (unmapped); without, the seed there (DS:91F6) advanced.
    fn portrait_roll(&mut self, n: u16) {
        if !rrc_runtime::keeps("person_portrait_roll_in_map") {
            let _ = self.random.below(n);
            return;
        }
        let map_segment: u32 = if self.level.location_kind == 0 { 0x6D5E } else { 0x73DF };
        let at = (CREATURE_SEGMENT * 16 + 0x91EE).checked_sub(map_segment * 16).map(|b| (b / 2) as usize);
        let Some(i) = at.filter(|&i| i + 5 < self.map.len()) else {
            unported(
                "a person's portrait's draw past the level's map (ACD.EXE+14F49: DS:91EE in the creatures' segment)",
            );
            return;
        };
        if self.map[i + 1] != 0 {
            self.map[i] = self.map[i].wrapping_add(2);
            self.map[i + 2] = self.map[i + 2].wrapping_sub(1);
            if self.map[i + 2] == 0 {
                unported("a person's portrait's draw refilling a pool through the level's map (ACD.EXE+06EC7)");
                self.map[i] = 0;
                self.map[i + 2] = self.map[i + 3];
            }
        } else {
            let seed = u32::from(self.map[i + 4]) | u32::from(self.map[i + 5]) << 16;
            let seed = seed.wrapping_mul(0x006D_002D);
            self.map[i + 4] = seed as u16;
            self.map[i + 5] = (seed >> 16) as u16;
        }
    }

    /// `+26C83` on the first record (its texts the presentation's): `+26D73`, flags 800h for a worn shield, which
    /// `+18DE4`'s search (a worn piece of class 7 to 10, category 0, among the items present) leaves SI past the items'
    /// start: the flag is cleared at +6Eh + 40Dh (the next record's +5Dh, its stamina) and, with a shield found and
    /// `+26D19`'s armour class below 4 (always so for the guards' class 10h), set at its item + 40Dh (the next record's
    /// stamina for the first item, else the item before's +2 word: its hands | 8) (quirk
    /// `people_shield_flag_past_record`; fixed, the record's own flags); `+26DA1`: flags 400h with a weapon type below 7
    /// (`+18C56`; 3 counted as 2 and 4 as 5) among DS:6997's three, else cleared.
    fn people_described(&mut self) {
        let Some(first) = self.creatures.first() else { return };
        if first.class != GUARD_CLASS {
            unported("a person's armour class (ACD.EXE+26D19: +26ED6's counts) for a class not the guards'");
        }
        let present = first.items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
        let shield = (7u16..=10).find_map(|class| {
            first.items.iter().take(present).position(|i| {
                crate::items::class_word(i.kind) == class && crate::items::category(i) == 0 && i.flags & 0x80 != 0
            })
        });
        let wt = crate::items::weapon_type_of(&first.items);
        let keeps = rrc_runtime::keeps("people_shield_flag_past_record");
        if keeps {
            if let Some(next) = self.creatures.get_mut(1) {
                next.stamina &= !0x0800;
                match shield {
                    Some(0) => next.stamina |= 0x0800,
                    Some(i) => {
                        if let Some(item) = next.items.get_mut(i - 1) {
                            item.hands |= 0x08;
                        }
                    }
                    None => {}
                }
            }
        }
        let Some(first) = self.creatures.first_mut() else { return };
        if !keeps {
            first.flags &= !0x0800;
            if shield.is_some() {
                first.flags |= 0x0800;
            }
        }
        let kept = match wt {
            Some(t) if t < 7 => {
                let t = match t {
                    3 => 2,
                    4 => 5,
                    t => t,
                };
                rrc_runtime::original::program().bytes(DS + 0x6997, 3).contains(&(t as u8))
            }
            _ => false,
        };
        if kept {
            first.flags |= 0x0400;
        } else {
            first.flags &= !0x0400;
        }
    }

    /// `+14E0D`: a guard's arms worn (flags | 80h, `+1530D`) in its first items: four pieces of armour (3276:6169's,
    /// each `+201C9` with the kind as its material: its roll of 3 drawn all the same), a weapon of kind 5 (`+201F2`)
    /// and a piece by the kind (3276:616D) of the first material.
    fn guard_armed(&mut self, c: &mut Creature, kind: u8) {
        let mut items = Vec::new();
        for i in 0..4 {
            let piece = byte(GUARD_ARMOUR + i);
            let _ = self.random.range(0, 3);
            items.push(crate::wake::armour_piece(kind, piece));
        }
        items.push(crate::wake::weapon_of_kind(GUARD_WEAPON));
        let piece = byte(GUARD_SHIELDS + u32::from(kind));
        let _ = self.random.range(0, 3);
        items.push(crate::wake::armour_piece(0, piece));
        for (slot, mut item) in c.items.iter_mut().zip(items) {
            item[0x0E] |= 0x80;
            *slot = Item::from_record(&item);
        }
    }
}
