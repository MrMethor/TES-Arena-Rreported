//! People made (roadmap phases 5 and 9; notes/systems.md, "People"): a person's record (`+14F05`) is a seed of 16
//! bytes drawn on the game's generator (`+151F9`: the level, the class, the seed, the gender, the race, a second
//! attribute's roll), then the record made from it on the seed's own (`+14E5D`: its portrait's draws, its name, its
//! attributes, spell points, hit points and experience), the game's generator put back after. The crime's guards
//! (`+03F0C`, `+14D00`) are one to three of them, their attributes, race and arms the town's.

use crate::creatures::{ENEMIES, Listing};
use crate::wake::Waking;
use crate::{Arena, Creature, Item, Shown, unported};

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
        // +14E76: the record cleared, then the seed's first 8 bytes (the race's bit 7 cleared): its +7 the gender,
        // carried with what the port doesn't model of the record, which a save holds.
        let at = slot * RECORD;
        if let Some(bytes) = self.carried.get_mut(at..at + RECORD) {
            bytes.fill(0);
            bytes[..8].copy_from_slice(&seed[..8]);
            bytes[4] &= 0x7F;
        }
        // +14F3F, +15169: the portrait's draws (the presentation's numbers, unmapped but for a save): +8 the race ×
        // 20h and the first, +6Bh the second.
        let portrait = self.portrait_roll(if c.race == 7 { 0x1F } else { 0x20 });
        let base = u16::from(c.race).wrapping_mul(10);
        let face = loop {
            let r = self.random.below(10);
            let v = r.wrapping_add(base) as u8;
            if !party.iter().any(|&p| p != 0xFF && p == v) {
                break r;
            }
        };
        if let Some(p) = portrait
            && let Some(b) = self.carried.get_mut(at + 8)
        {
            *b = u16::from(c.race).wrapping_mul(0x20).wrapping_add(p) as u8;
        }
        if let Some(b) = self.carried.get_mut(at + 0x6B) {
            *b = face as u8;
        }
        self.random.seed = c.seed;
        let name = crate::codes::generated_name(c.race, female, c.seed);
        c.damage_low = name.first().copied().unwrap_or(0);
        c.damage_high = name.get(1).copied().unwrap_or(0);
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
        crate::status_effects::creature_levels(self.carried, self.levels_read, slot, &c);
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
        (self.level.kind_colours, self.level.kind_scale) = ([0; 2], 0);
        self.level.ambient_sound = -1;
        let roll = self.random.percent() as u8;
        let mut kind = 0u32;
        while roll > byte(GUARD_SHARES + kind) {
            kind += 1;
        }
        let least = u16::from(byte(GUARD_LEVELS + u32::from(location_type))).wrapping_add(kind as u16);
        let level = self.random.range(least, least.wrapping_add(3)) as u8;
        let count = self.random.below(3) + 1;
        let mut gender = 0;
        for slot in 0..usize::from(count) {
            let seed = self.person_seed(Some(GUARD_CLASS), level);
            if slot == 0 {
                gender = seed[7];
            }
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
        let names = self.people_described(0, gender);
        self.people_woken(names);
        self.people_placed(count);
    }

    /// `+14F3F`'s draw, which runs with DS the creatures' segment (6B4Eh): `random_word` reads its pool's pointer,
    /// count and seed at DS:91EE on, there the level's map (at `level.map_segment`, DOS's block: 73DFh in a
    /// dungeon, 6D5Eh in a town's streets, a made dungeon and a map read back), and writes them back (quirk
    /// `person_portrait_roll_in_map`; fixed, the game's
    /// generator's draw): with a pool's segment (DS:91F0) its offset (DS:91EE) 2 more and its count (DS:91F2) one
    /// less (at 0 refilled through that pointer, wherever it points: not ported), the word read from it (hook
    /// `pool_word`) the portrait's; without, the seed there (DS:91F6) advanced.
    fn portrait_roll(&mut self, n: u16) -> Option<u16> {
        if !rrc_runtime::keeps("person_portrait_roll_in_map") {
            return Some(self.random.below(n));
        }
        // The map's block is DOS's (`level.map_segment`: load_level's +0E8A1, +0A734 as it is read back).
        let map_segment = u32::from(self.level.map_segment);
        let at = (CREATURE_SEGMENT * 16 + 0x91EE).checked_sub(map_segment * 16).map(|b| (b / 2) as usize);
        let Some(i) = at.filter(|&i| i + 5 < self.map.len()) else {
            unported(
                "a person's portrait's draw past the level's map (ACD.EXE+14F49: DS:91EE in the creatures' segment)",
            );
            return None;
        };
        if self.map[i + 1] != 0 {
            // +06EB6: the word at the map's far pointer (hook `pool_word`: what the original's run read there).
            let word = self.inputs.next_call("pool_word").map(|c| c.memory().to_vec());
            self.map[i] = self.map[i].wrapping_add(2);
            self.map[i + 2] = self.map[i + 2].wrapping_sub(1);
            if self.map[i + 2] == 0 {
                unported("a person's portrait's draw refilling a pool through the level's map (ACD.EXE+06EC7)");
                self.map[i] = 0;
                self.map[i + 2] = self.map[i + 3];
            }
            match word {
                Some(w) if w.len() == 2 => Some(u16::from_le_bytes([w[0], w[1]]) % n.max(1)),
                _ => {
                    unported(
                        "a person's portrait's draw through a pool's pointer in the level's map without the memory \
                         it points at (ACD.EXE+06EB6: hook pool_word)",
                    );
                    None
                }
            }
        } else {
            let seed = u32::from(self.map[i + 4]) | u32::from(self.map[i + 5]) << 16;
            let seed = seed.wrapping_mul(0x006D_002D);
            self.map[i + 4] = seed as u16;
            self.map[i + 5] = (seed >> 16) as u16;
            Some((seed >> 16) as u16 % n.max(1))
        }
    }

    /// `+26C83` on record `record` (`+25E10`'s: an encounter's the first; `gender` its +7, which the port's records
    /// don't keep): none with its +9 zero (a person's name's first letter: no names, nor flags); its armour's class
    /// (`armour_class`); `+26D73`, flags 800h for a worn shield, which `+18DE4`'s search (a worn piece of class 7 to
    /// 10, category 0, among the items present) leaves SI past the items' start: the flag is cleared at +6Eh + 40Dh
    /// (the next record's +5Dh, its stamina) and, with a shield found and the class below 4, set at its item + 40Dh
    /// (the next record's stamina for the first item, else the item before's +2 word: its hands | 8) (quirk
    /// `people_shield_flag_past_record`; fixed, the record's own flags); `+26DA1`: flags 400h with a weapon type
    /// below 7 (`+18C56`; 3 counted as 2 and 4 as 5) among DS:6997's three, else cleared. Then the names of the
    /// people's pictures, as DS:1044 holds them for `+01AF9` (the presentation's): the walk, the attack, the weapon
    /// (not for 0Ch) and the shield (with one), each `0@` and its file (`@` the side's, `+01A5C`).
    pub(crate) fn people_described(&mut self, record: usize, gender: u8) -> Vec<String> {
        // +26C91: DS:1044 cleared, then the names put there, the first at its start.
        let names = self.people_named(record, gender);
        *self.texts_first = names.first().and_then(|name| name.bytes().next()).unwrap_or(0);
        names
    }

    /// `people_described`'s names.
    fn people_named(&mut self, record: usize, gender: u8) -> Vec<String> {
        let Some(first) = self.creatures.get(record) else { return Vec::new() };
        // +26C9F: the record's +9.
        if first.damage_low == 0 {
            return Vec::new();
        }
        let Some(class) = armour_class(first, self.taunted) else { return Vec::new() };
        let present = first.items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
        let shield = (7u16..=10).find_map(|class| {
            first.items.iter().take(present).position(|i| {
                crate::items::class_word(i.kind) == class && crate::items::category(i) == 0 && i.flags & 0x80 != 0
            })
        });
        let shield = shield.filter(|_| class < 4);
        let wt = crate::items::weapon_type_of(&first.items);
        let keeps = rrc_runtime::keeps("people_shield_flag_past_record");
        if keeps && record + 1 >= self.creatures.len() {
            unported("a person's shield flag past the last record (ACD.EXE+26D73 on record 7)");
        }
        if keeps && let Some(next) = self.creatures.get_mut(record + 1) {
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
        let Some(first) = self.creatures.get_mut(record) else { return Vec::new() };
        if !keeps {
            first.flags &= !0x0800;
            if shield.is_some() {
                first.flags |= 0x0800;
            }
        }
        let shield = match shield {
            None => 0,
            Some(_) if class == 0 => 2,
            Some(_) => 1,
        };
        // +26DA1: a weapon type below 7 (3 counted as 2, 4 as 5) among DS:6997's three: its place there, 3 more for
        // plate and 6 for a barbarian's, flags 400h (but for a class past 3 but 6); else the type (+26DF0's) and
        // the flag cleared.
        let Some(wt) = wt else { return Vec::new() };
        let mut weapon = wt as u16;
        let mut drawn = false;
        if wt < 7 {
            let t = match wt {
                3 => 2,
                4 => 5,
                t => t,
            } as u8;
            weapon = u16::from(t);
            let kept = rrc_runtime::original::program().bytes(DS + 0x6997, 3).iter().position(|&k| k == t);
            if let Some(at) = kept {
                weapon = at as u16;
                match class {
                    0 => (weapon, drawn) = (weapon + 3, true),
                    6 => (weapon, drawn) = (weapon + 6, true),
                    c => drawn = c <= 3,
                }
            }
        }
        if drawn {
            first.flags |= 0x0400;
        } else {
            first.flags &= !0x0400;
        }
        // The names: `+26E43` copies a template and the class's letters (DS:699A's) at +2, `+26E7E` a name of a list;
        // both make the first `1` for a woman (+7) of a class but plate's.
        let woman = |mut name: String| {
            if class != 0 && gender != 0 {
                name.replace_range(0..1, "1");
            }
            name
        };
        let lettered = |template: String| {
            let letters = crate::texts::nth_text(DS + 0x699A, usize::from(class));
            let mut name = template.into_bytes();
            for (at, b) in letters.bytes().take(3).enumerate() {
                if let Some(slot) = name.get_mut(2 + at) {
                    *slot = b;
                }
            }
            woman(String::from_utf8_lossy(&name).into_owned())
        };
        let text = |at: u16| crate::texts::nth_text(DS + u32::from(at), 0);
        let mut names = vec![lettered(text(0x69B6))];
        // +26DFD, +26E13: a monk's kick (DS:6A04); a mage's sword or staff by the weapon type 1 or 0 (DS:69DD's);
        // else the attack (DS:69C3), a bow's for the weapon type 6 (DS:69D0).
        let attack = match (class, wt) {
            (5, _) => text(0x6A04),
            (4, 1) => crate::texts::nth_text(DS + 0x69DD, 0),
            (4, 0) => crate::texts::nth_text(DS + 0x69DD, 1),
            (_, 6) => text(0x69D0),
            _ => text(0x69C3),
        };
        names.push(lettered(attack));
        if weapon != 0x0C {
            names.push(woman(crate::texts::nth_text(DS + 0x6A11, usize::from(weapon))));
        }
        if shield != 0 {
            names.push(woman(crate::texts::nth_text(DS + 0x6A7A, shield - 1)));
        }
        names
    }

    /// `+1A553` (a kind from 18h but 2Ah, `+1A4CD` with `player_state` | 8): DS:0F74 and the pictures' scale (DS:0DBE)
    /// 0 (`Kind`'s), no ambient sound; the first in the first free enemy record (`+25E2F`): a person of DS:2A50's
    /// class by the kind at `level` (`+14F05`, 0 drawn), its attributes each raised by the level and 11 made 0-255
    /// (`+1A5E5`: at most 255, then `record_derive`), a man with `player_flags` 40h (+1A57E), a class 23h's spell
    /// points half their most (`+1A61F`), its gold (`+24FED`) and arms (`+252B3`); the others, to `count`, copies of
    /// it (+1A5B7: its 41Eh bytes), each its own gold. How many, and the first's gender.
    pub(crate) fn people_made(&mut self, creature: u8, level: u8, count: u16) -> (u16, u8) {
        (self.level.kind_colours, self.level.kind_scale) = ([0; 2], 0);
        self.level.ambient_sound = -1;
        let free = |w: &Self| {
            (ENEMIES..ENEMIES + 8).find(|&i| w.actors[i].flags & 0x4000 != 0 && w.actors[i].flags & 0x100 == 0)
        };
        let Some(i) = free(self) else { return (0, 0) };
        self.actors[i].flags |= 0x100;
        let first = i - ENEMIES;
        let class = byte(CLASSES + u32::from(creature.wrapping_sub(0x18)));
        let seed = self.person_seed(Some(class), level);
        let party = self.party;
        let mut c = self.person_record(first, &seed, &party);
        // +1A5E5.
        let raise = crate::attributes::scale_up(i16::from(c.level) + 1 + 10) as u16;
        for a in c.attributes.iter_mut() {
            *a = (u16::from(*a) + raise).min(0xFF) as u8;
        }
        crate::items::derive(&mut c);
        let gender = if self.player.flags & 0x40 != 0 { 0 } else { seed[7] };
        if let Some(b) = self.carried.get_mut(first * RECORD + 7) {
            *b = gender;
        }
        if c.class == 0x23 {
            c.magic = c.max_magic >> 1;
        }
        self.person_gold(&mut c);
        self.person_armed(&mut c);
        let mut made = 1;
        for _ in 1..count {
            let Some(j) = free(self) else { break };
            self.actors[j].flags |= 0x100;
            let mut copy = c.clone();
            self.person_gold(&mut copy);
            let (from, to) = (first * RECORD, (j - ENEMIES) * RECORD);
            if let (Some(_), Some(_)) = (self.carried.get(from..from + RECORD), self.carried.get(to..to + RECORD)) {
                self.carried.copy_within(from..from + RECORD, to);
            }
            if let Some(r) = self.creatures.get_mut(j - ENEMIES) {
                *r = copy;
            }
            made += 1;
        }
        if let Some(r) = self.creatures.get_mut(first) {
            *r = c;
        }
        (made, gender)
    }

    /// `+24FED`: a class with 80h (DS:4F0D's first share), 20h (its third) or neither (its second): a roll of 1 to
    /// 100 (`+252A0`) above the share none; else 1 to 50 gold (+407h).
    fn person_gold(&mut self, c: &mut Creature) {
        let at = if c.class & 0x80 != 0 {
            0
        } else if c.class & 0x20 != 0 {
            2
        } else {
            1
        };
        let share = u16::from(byte(DS + 0x4F0D + at));
        c.gold = if self.random.range(1, 0x65) > share { 0 } else { self.random.range(1, 0x33) };
    }

    /// `+252B3`: its arms worn (flags | 80h, `+25413`) in its items from the first: unless its class wears none
    /// (3276:3CA4's 3, `+19097`), armour of a material (`+1955D`: leather; a class 10h or 11h chain, and one of DS:5D78's
    /// four the same, each one better on a roll of 100 at most the level × 10), DS:4F10's four pieces and DS:4F14's by
    /// the level from 5, 10 and 15 (`+253F3`: a roll of 100 let go, the piece of that material, `+201C9`); a weapon
    /// (`+2534A`: a class 0Dh's kind 11h, else one of its list's, 3276:3C25, or with none 2 to 16; magic on a roll of
    /// 100 to 2, `+20262`, else plain, `+201F2`; a kind 0 drawn again over it); then, unless the weapon takes both hands
    /// (DS:229E), a piece of its class's list (3276:3C71, `+253A5`).
    fn person_armed(&mut self, c: &mut Creature) {
        let mut at = 0usize;
        let wear = |c: &mut Creature, at: &mut usize, mut item: [u8; 19]| {
            item[0x0E] |= 0x80;
            if let Some(slot) = c.items.get_mut(*at) {
                *slot = Item::from_record(&item);
            }
            *at += 1;
        };
        let class = u32::from(c.class & 0x1F);
        if byte(SEG_3276 + 0x3CA4 + class) != 3 {
            let material = self.person_material(c);
            let level = c.level;
            let pieces = (0..4)
                .map(|i| byte(DS + 0x4F10 + i))
                .chain((0..3u32).take_while(|&i| u32::from(level) >= 5 * (i + 1)).map(|i| byte(DS + 0x4F14 + i)));
            for piece in pieces.collect::<Vec<_>>() {
                let _ = self.random.percent();
                let _ = self.random.range(0, 3);
                wear(c, &mut at, crate::wake::armour_piece(material, piece));
            }
        }
        let weapon = loop {
            let kind = if class == 0x0D {
                0x11
            } else {
                let list = u32::from(rrc_runtime::original::program().u16s(SEG_3276 + 0x3C25 + 2 * class, 1)[0]);
                if list == 0 {
                    self.random.below(0x0F) + 2
                } else {
                    u16::from(self.listed(SEG_3276 + list).unwrap_or(0))
                }
            } as u8;
            let item = if self.random.percent() <= 2 {
                crate::making::magic_weapon(self.random, 0x14, Some(kind))
            } else {
                crate::wake::weapon_of_kind(kind)
            };
            wear(c, &mut at, item);
            if kind != 0 || class == 0 {
                break kind;
            }
            at -= 1;
        };
        // DS:13CC 20: each maker's, a piece or kind asked (+20304, +2021B, +20272).
        *self.scratch_level = 0x14;
        if byte(DS + 0x229E + u32::from(weapon)) == 2 {
            return;
        }
        let list = u32::from(rrc_runtime::original::program().u16s(SEG_3276 + 0x3C71 + 2 * class, 1)[0]);
        if let Some(piece) = self.listed(SEG_3276 + list) {
            let _ = self.random.percent();
            let _ = self.random.range(0, 3);
            wear(c, &mut at, crate::wake::armour_piece(0, piece));
        }
    }

    /// `+1955D`: leather (2); a class 10h or 11h chain (1), and one of DS:5D78's four leather, either one better on a
    /// roll of 100 at most the level × 10. For one of the four the level is read at SI + 6 with SI left on the list's
    /// class (+1958D): the creatures' segment's byte at 5D7Eh on, which lies in the level's map where its block is at
    /// 6D5Eh (a town's, a made dungeon's, one read back: the map's byte 3C7Eh on, the cells (63, 60) and (64, 60)), as
    /// `person_portrait_roll_in_map`'s (quirk `person_material_level_from_list`; fixed, the record's level).
    fn person_material(&mut self, c: &Creature) -> u8 {
        let mut material = 2u8;
        let listed = rrc_runtime::original::program().bytes(DS + 0x5D78, 4).iter().position(|&k| k == c.class);
        let rolls = match c.class {
            0x10 | 0x11 => {
                material = 1;
                true
            }
            _ => listed.is_some(),
        };
        let mut level = c.level;
        if let Some(i) = listed
            && !matches!(c.class, 0x10 | 0x11)
            && rrc_runtime::keeps("person_material_level_from_list")
        {
            let map_segment = u32::from(self.level.map_segment);
            let at = (CREATURE_SEGMENT * 16 + 0x5D7E + i as u32).checked_sub(map_segment * 16);
            match at.and_then(|b| self.map.get(b as usize / 2).map(|w| w.to_le_bytes()[b as usize % 2])) {
                Some(byte) => level = byte,
                None => unported(
                    "a person's armour's material by a byte past the level's map (ACD.EXE+1958D: DS:5D7E in the \
                     creatures' segment): the record's level taken",
                ),
            }
        }
        if rolls && self.random.percent() <= u16::from(level).wrapping_mul(10) {
            material -= 1;
        }
        material
    }

    /// `+253D4`: one of a list's bytes to its FFh, by a draw of how many; none for an empty one.
    fn listed(&mut self, at: u32) -> Option<u8> {
        let n = (0..).take_while(|&i| byte(at + i) != 0xFF).count() as u16;
        if n == 0 {
            return None;
        }
        let i = self.random.below(n);
        Some(byte(at + u32::from(i)))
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
        // DS:13CC 20: each maker's, a piece or kind asked (+20304, +2021B).
        *self.scratch_level = 0x14;
        for (slot, mut item) in c.items.iter_mut().zip(items) {
            item[0x0E] |= 0x80;
            *slot = Item::from_record(&item);
        }
    }
}

/// `+26D19`: a person's armour's class (DS:A836, DS:699A's letters): `+26ED6` counts its first items, as many as are
/// present (`+18DB2`), of category 0 by their material (+0Eh's bits 4-5): every piece but the shields (class 7 to 10)
/// at DS:12A8 on, the cuirasses (class 0) at DS:12AB on, each added as a word a byte apart, after DS:12A8 to 12AC
/// cleared; the first material of three with three pieces or more and a cuirass (a word's test at DS:12AB on), else
/// 3: then 4 for a class (+5) with 20h, 5 for 4Ch; 6 for 0Fh whatever it wears. The test reads each material's
/// cuirasses with the next's as its high byte, and leather's with DS:12AD and 12AE, which `+26ED6` doesn't clear:
/// plate's taken with a chain cuirass, chain's with a leather one or any counted since an encounter's start cleared
/// DS:12AC's word (quirk `person_cuirass_word_overlaps`; fixed, the material's own). The guards wear their
/// material's cuirass, which the test finds either way. DS:12AC and 12AD are `scratch`'s bytes (`encounter_taunted`,
/// which `+1A314` and the taunt write as a word): chain's count, and leather's added to what it held.
fn armour_class(c: &Creature, scratch: &mut u16) -> Option<u16> {
    let present = c.items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
    let (mut pieces, mut cuirasses) = ([0u8; 3], [0u8; 3]);
    for item in c.items.iter().take(present) {
        if crate::items::category(item) != 0 {
            continue;
        }
        let class = crate::items::class_word(item.kind);
        let Some(material) = [0usize, 1, 2].get(usize::from(crate::items::hand(item))).copied() else {
            unported("a piece of armour of material 3 (ACD.EXE+26F12: plate's cuirasses' count, DS:12AE)");
            return None;
        };
        if class == 0 {
            cuirasses[material] += 1;
        }
        if (7..=10).contains(&class) {
            continue;
        }
        pieces[material] += 1;
    }
    // +26EE0: DS:12AC (chain's) cleared; +26F12: DS:12AD (leather's) added to as a word, so past FFh into DS:12AE.
    let [_, kept] = scratch.to_le_bytes();
    let Some(leather) = kept.checked_add(cuirasses[2]) else {
        unported("leather's cuirasses' count past FFh into DS:12AE (ACD.EXE+26F12)");
        return None;
    };
    *scratch = u16::from_le_bytes([cuirasses[1], leather]);
    let overlaps = rrc_runtime::keeps("person_cuirass_word_overlaps");
    let mut class = 3;
    for material in 0..3 {
        if pieces[material] < 3 {
            continue;
        }
        let worn = if overlaps {
            // +26D37: the word at DS:12AB + the material.
            match material {
                0 => cuirasses[0] != 0 || cuirasses[1] != 0,
                1 => cuirasses[1] != 0 || leather != 0,
                _ if leather != 0 => true,
                _ => {
                    unported("a person's leather cuirasses' test on DS:12AE (ACD.EXE+26D37)");
                    return None;
                }
            }
        } else {
            cuirasses[material] != 0
        };
        if worn {
            class = material as u16;
            break;
        }
    }
    let kind = c.class;
    if class >= 3 {
        if kind & 0x20 != 0 {
            return Some(4);
        }
        if kind == 0x4C {
            return Some(5);
        }
    }
    Some(if kind == 0x0F { 6 } else { class })
}

/// A person's picture's name for a side: `@` its file's number (`+01A5C`: 1 to 5).
pub(crate) fn sided(name: &str, side: u8) -> String {
    if side > 4 {
        unported("a person's side past 4 (+01A5C reads five)");
    }
    name.replace('@', &char::from(b'1'.wrapping_add(side)).to_string())
}

impl Arena {
    /// The race of the first enemy in use whose actor is a monster's (flags 8000h without 4000h): after a
    /// transplant, the kind whose pictures the pages hold (`Level::creature_kind`).
    pub(crate) fn monster_kind(&self) -> Option<u8> {
        let creatures = self.creatures.as_deref()?;
        self.actors.get(ENEMIES..ENEMIES + 8)?.iter().find_map(|a| {
            let monster = a.flags & 0xC000 == 0x8000;
            let race = creatures.get(usize::from(a.data / crate::creatures::RECORD)).map_or(0, |c| c.race);
            (monster && race != 0).then_some(race)
        })
    }

    /// After a transplant, the people's pictures' names the pages hold: what DS:1044 held then (`+26C83`'s for
    /// `+01AF9`: `0@` names of CFAs), while an enemy is a person (flags without C000h: `+25CA0` cleared 8000h for
    /// people). Else none, the citizens' (as `+017F9`, which sets DS:0FFF as `+25CA0` does, would have read).
    pub(crate) fn people_carried(&mut self) {
        if std::mem::replace(&mut self.level.people_own, true) {
            return;
        }
        let carried = std::mem::take(&mut self.level.people_carried);
        if !self.actors[ENEMIES..ENEMIES + 8].iter().any(|a| a.flags & 0xC000 == 0) {
            return;
        }
        let names: Vec<String> = carried
            .split(|&b| b == 0)
            .map_while(|name| {
                let name = String::from_utf8_lossy(name).to_ascii_lowercase();
                let person = name.len() > 6 && name[1..].starts_with('@') && name.ends_with(".cfa");
                person.then_some(name)
            })
            .collect();
        if names.len() >= 2 {
            self.level.people_pictures = names;
        }
    }

    /// `+01BA4`, `+01CB0`: a person's attack's layer, a copy of its actor (at DS:627C's list, `place`) with its z and
    /// +14h (`lateral`) the layer's, its state `flat` (DS:651C's: a flat's number past the level's, whose picture
    /// DS:D0B8 holds), its look FFh, flags | 4 and its frame less 6. Its attack's picture is the file after its
    /// walk's in its side's half page (`+01AF9`: the people's second name); its weapon's the one after, set off from
    /// it by the two files' heads: its z the weapon's +8 and +2 less the attack's, plus 0Eh; its +14h the weapon's
    /// +6 less the attack's, plus 4 (the other way mirrored, flags 2).
    pub(crate) fn layer_shown(&self, l: &Listing, flat: u16, place: u8) -> Shown {
        let mut record = self.actors[l.index].clone();
        let side = record.state & 0x0F;
        let (mut z, mut lateral) = (0i16, 0i16);
        if l.layer == 2 {
            let file = |n: usize| {
                let name = self.level.people_pictures.get(n)?;
                Some(crate::textures::picture(&sided(name, side)))
            };
            let word = |p: &[u8], at: usize| {
                i16::from_le_bytes([p.get(at).copied().unwrap_or(0), p.get(at + 1).copied().unwrap_or(0)])
            };
            if let (Some(a), Some(w)) = (file(1), file(2)) {
                let at = |p: &[u8]| word(p, 8).wrapping_add(word(p, 2));
                z = at(w).wrapping_sub(at(a)).wrapping_add(0x0E);
                lateral = word(w, 6).wrapping_sub(word(a, 6)).wrapping_add(4);
            }
            if record.flags & 2 != 0 {
                lateral = lateral.wrapping_neg();
            }
        }
        record.z = z;
        record.lateral = lateral;
        record.state = flat as u8;
        record.look = 0xFF;
        record.flags |= 4;
        record.frame = record.frame.wrapping_sub(6);
        Shown {
            cell: l.cell,
            record,
            race: 0,
            effect: false,
            missile: false,
            index: l.index,
            layer: Some((l.layer, side, place)),
        }
    }
}

/// The party's portraits (DS:0FD4, nine; FFh none) as the player's block carries them.
pub(crate) fn party(saved: &crate::saves::Carried) -> [u8; 9] {
    std::array::from_fn(|i| saved.engine_byte(0x0FD4 + i))
}
