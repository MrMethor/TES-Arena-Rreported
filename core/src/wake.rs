//! Creatures woken from the flats the 3D view draws. The view calls ACD.EXE+25F11 for each creature flat it
//! meets (`+0CF96`, which the step's walk finds: `view::Found::wakes`, the flat's position, number and cell); within 800 of
//! the player, a flat on the level's list (`level_creature_flats`) wakes: a free enemy actor gets a record
//! rolled from its race's tables (ACD.EXE+1A62E) with its loot (ACD.EXE+24FA6), and takes the flat's place
//! (ACD.EXE+25D0A), the flat gone from the map. Loading the creature's images and its sound (ACD.EXE+01A5C,
//! +23D67) is the renderer's and the sound's, not state.
//!
//! The draws, for each creature made: its hit points by dice (ACD.EXE+161D2) and by its race's range, its
//! four loot chances and what they give, and the random cells tried around the player (ACD.EXE+01B19).

use rrc_runtime::original::program;

use crate::combat::{angle, distance};
use crate::random::Random;
use crate::{Actor, Counts, Creature, Item, Level, Player};

/// The creatures' records' size in their segment.
const RECORD: u16 = 1054;
/// The first enemy actor; the 15 before are NPCs.
const ENEMIES: usize = 15;
/// The data segment's tables, and segment 3276h's, in the image.
const DS: u32 = 0x3BA00;
const SEG_3276: u32 = 0x32760;
/// `held_items`' entries: the actor holding it, its text's entry in `level_texts`, the item.
const HELD: usize = 6;

/// What waking creatures sees and changes.
pub struct Waking<'a> {
    pub actors: &'a mut [Actor],
    pub actor_cells: &'a mut [u16],
    pub creatures: &'a mut [Creature],
    pub player: &'a mut Player,
    pub counts: &'a mut Counts,
    pub level: &'a mut Level,
    pub map: &'a mut [u16],
    pub floor: &'a [u16],
    pub random: &'a mut Random,
    pub held_items: &'a mut [u8],
    pub woken_flat: &'a mut u8,
    /// Which flat each enemy woke from: the port's own, for the fix of `flat_back_last_woken`.
    pub flats_woken: &'a mut [u8; 8],
    /// `drawn_flat_byte` (DS:5E38): the map's byte under the last flat ACD.EXE+25F11 kept it for.
    pub drawn_flat_byte: &'a mut u8,
    /// `moved_position` while the view draws: the view's position, 14 units behind the player.
    pub view: (u16, u16),
    /// What's carried of the creatures' records, and what memory holds after them (`status_effects.rs`).
    pub carried: &'a mut Vec<u8>,
    /// The party's portraits (DS:0FD4, nine; FFh none), which a person's portrait isn't drawn among (`+15169`).
    pub party: [u8; 9],
    /// `missile_hit` (DS:7A44), which a free cell's actor test (`+28CE7`) writes.
    pub missile_hit: &'a mut u16,
    /// DS:13CC (`Arena::scratch_level`): the loot's level, the items' makers'.
    pub scratch_level: &'a mut u8,
    /// DS:1044's first byte (`Arena::texts_first`): the pictures' names' (`+1A452`, `+26C91`).
    pub texts_first: &'a mut u8,
    pub levels_read: &'a crate::status_effects::LevelsRead,
    /// The light tables' colours a blended creature's placing filled (`+25DCE`: DS:0F74, 0F75), for the view.
    pub blend: &'a mut Option<(u8, u8)>,
    /// The pass's inputs: what `+026DC` read past the level's map (hooks `past_map_wall`, `past_map_floor`).
    pub inputs: &'a rrc_runtime::Inputs,
    /// The general spells' records and the player's own (3276:0, 3276:2A80), which `class_may_use` reads for a
    /// monster's class (quirk `carried_item_class_past_table`).
    pub spell_records: (&'a [u8], &'a [u8]),
    /// The status records (DS:0660), the effect's text and the creatures' segment: a spellcaster's own spell
    /// (`+1A7E9`).
    pub status: &'a mut Vec<u8>,
    pub effect: &'a mut crate::Effect,
    pub creature_segment: u16,
    /// `interface_state`'s 80h, which `status_add` sets (`+2ED57`): the interface drawn again.
    pub interface_stale: &'a mut bool,
    /// The clock's minutes (DS:05CC), a potion's stamp (`+1D13A`).
    pub minutes: u32,
    /// DS:13C8 (`rest_room`), which `+1D188` sets to its BL.
    pub rest_room: &'a mut u8,
    /// `encounter_taunted` (DS:12AC), which `+1A314` sets and `+1A387` reads, and a person's armour counts in
    /// (`+26ED6`).
    pub taunted: &'a mut u16,
    /// `loaded_flag_80` (DS:191D): with it in a town, the house's keeper and people taken out as creatures are
    /// placed (`+25D0A`'s `+050B9`).
    pub loaded_80: u8,
    /// The spells' effects' timers (DS:1020's block, `spell_timers`): the final boss's own (`+1A814`).
    pub spell_timers: &'a mut Vec<u8>,
}

/// `+1A814`: the final boss (race 2Ah) made: its effects' words at +2Ch..+33h of the first enemy's 40h bytes of
/// `spell_timers` ([1020h] + 40h: FFFFh, 19h, FFFFh, 32h), whichever record it is (quirk `boss_effects_first_enemy`;
/// fixed, its own record's), and its six spells (DS:2DCD) at its record's +367h, their count 6 (+366h). The roll goes
/// on as race 18h's, whose spells part it skips (`+1A73E`).
pub(crate) fn boss_made(timers: &mut [u8], c: &mut Creature, record: usize) {
    let enemy = if rrc_runtime::keeps("boss_effects_first_enemy") { 0 } else { record };
    let at = 0x40 * (enemy + 1) + 0x2C;
    for (i, w) in [0xFFFFu16, 0x19, 0xFFFF, 0x32].into_iter().enumerate() {
        if let Some(b) = timers.get_mut(at + 2 * i..at + 2 * i + 2) {
            b.copy_from_slice(&w.to_le_bytes());
        }
    }
    let spells = program().bytes(DS + 0x2DCD, 6);
    c.spell_list.0[..6].copy_from_slice(spells);
    c.spells = 6;
}

/// The word `+026DC` read at `key`, the map's byte offset, past the level's 128 rows, as the original's run held it
/// (hook `hook` keeps it: `fs:bx:2`, Rrecreate D235); none where no call there is given (a port playing on its own).
fn past_map_word(inputs: &rrc_runtime::Inputs, hook: &str, key: u16) -> Option<u16> {
    let call = inputs.calls(hook).iter().find(|c| c.get("bx") == u32::from(key))?;
    let m = call.memory();
    Some(u16::from_le_bytes([*m.first()?, *m.get(1)?]))
}

/// A table's byte, word or double word at `offset` of the data segment (or segment 3276h).
fn byte(segment: u32, offset: u32) -> u8 {
    program().bytes(segment + offset, 1)[0]
}

fn word(offset: u32) -> u16 {
    program().u16s(DS + offset, 1)[0]
}

fn dword(offset: u32) -> u32 {
    let b = program().bytes(DS + offset, 4);
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

impl Waking<'_> {
    /// ACD.EXE+25F11, the view's hook for a creature flat it meets (DS:CD56): at (`x`, `y`), its
    /// number `flat`, `cell` its byte offset in the map.
    pub fn flat_drawn(&mut self, x: u16, y: u16, flat: u8, cell: u16) {
        if self.counts.enemies_in_use == 0 || self.player.state & 0x1000 == 0 {
            *self.drawn_flat_byte =
                self.map[usize::from(cell >> 1)].to_le_bytes()[usize::from(cell & 1)];
        }
        if self.player.flags & 0x400 != 0 {
            self.player.flags |= 0x200;
        }
        let (vx, vy) = self.view;
        if distance(x.wrapping_sub(vx), y.wrapping_sub(vy)) >= 0x320 {
            return;
        }
        if self.level.location_kind != 2 && self.level.location_kind != 4 {
            self.player.flags |= 0x40;
        }
        let Some(index) = self
            .level
            .creature_flats
            .iter()
            .take(0x40)
            .position(|&f| f == flat)
        else {
            return;
        };
        self.player.state |= 0x1000;
        // ACD.EXE+1A2E3 with one creature, of the player's level.
        self.wake(index as u8 + 1, x, y, cell);
    }

    /// ACD.EXE+1A2E7 and +1A314: one creature of kind `creature` made where the flat was.
    fn wake(&mut self, creature: u8, x: u16, y: u16, cell: u16) {
        if self.counts.npcs != 0 {
            return;
        }
        // The record at DS:1296: one, the kind, the player's level (a person's); `+1A314`'s `encounter_taunted` 0.
        let level = self.player.record.level;
        *self.taunted = 0;
        self.made(creature, 1, level, x, y, cell);
    }

    /// `+1A2E7` with a record (`count` of `creature`, people at `level`; DS:1296): none with NPCs about (DS:0FF7);
    /// `+1A314` from it, no level drawn (BX FFFFh): with creatures about only another of the first's kind (`+1A430`),
    /// made and put on free cells near the view; `encounter_taunted` 0.
    pub fn record_made(&mut self, count: u8, creature: u8, level: u8) {
        if self.counts.npcs != 0 {
            return;
        }
        *self.taunted = 0;
        self.made(creature, u16::from(count), level, 0, 0, 0);
    }

    /// `+1A430`: with creatures about, whether `creature` is the first's kind (a monster's race, a person's class
    /// and 18h); with none, true.
    pub fn joins(&self, creature: u8) -> bool {
        if self.counts.enemies_in_use == 0 {
            return true;
        }
        let first = &self.creatures[0];
        let kind = if first.flags & 0x1000 != 0 { first.race } else { first.class.wrapping_add(0x18) };
        kind == creature
    }

    /// `+1A314` with an encounter's kind (`+1A1BA`): its creatures by `level` (`+1A387`), none that a quest under way
    /// is after (`+1BADC`, `+1BB11`), made and put on free cells near the view (the player's state's 1000h is clear).
    /// `encounter_taunted` 0 first (`+1A314`), 1 with `taunted` (Jagar Tharn's taunt shown before them, `+1A339`).
    pub fn encounter(&mut self, kind: u16, level: u16, quests: &[u8], taunted: bool) {
        *self.taunted = u16::from(taunted);
        let Some([count, creature, level]) = self.encounter_record(kind, level) else {
            return;
        };
        if crate::encounters::quest_after(quests, creature, 6, 0x30)
            || crate::encounters::quest_after(quests, creature, 4, 0x2F)
        {
            return;
        }
        self.made(creature, u16::from(count), level, 0, 0, 0);
    }

    /// `+1A387`: an encounter's record (segment 3276's, 3 bytes from +455E: how many, the creature, a person's
    /// class), by a level: `level` and 1 (20 at most) and a roll below 4, spread (`+161BE`: dice of twice it,
    /// folded at it) until at least its half (else again, made even), at least 1, below 3 at the player's level
    /// (DS:01AA) 0; with `encounter_taunted`, one below the player's level is the player's less a roll below 3
    /// (`+1A3D7`, its low byte); then, of the kind's row (+40B8, 55h a kind), the first two records of that level,
    /// one by a word's low bit. With one record of it an odd bit takes DS:A838's left-over word, with none DS:A836's:
    /// not ported.
    fn encounter_record(&mut self, kind: u16, level: u16) -> Option<[u8; 3]> {
        let mut l = (level + 1).min(0x14).wrapping_add(self.random.below(4));
        let mut found = loop {
            let mut r = self.dice(l.wrapping_mul(2));
            if r > l {
                r = l.wrapping_sub(r.wrapping_sub(l));
            }
            if r >= l >> 1 {
                break r;
            }
            l = (l >> 1) << 1;
        };
        if found == 0 {
            found = 1;
        }
        // +1A3C5: the player's level (DS:01AA), not the one drawn from (a taunt's raised it).
        let player = self.player.record.level;
        if player == 0 && found >= 2 {
            found = self.random.below(3);
        }
        if *self.taunted != 0 && (found as u8) < player {
            found = u16::from(player.wrapping_sub(self.random.below(3) as u8));
        }
        let row = program().bytes(SEG_3276 + 0x40B8 + 0x55 * u32::from(kind), 0x55);
        let matches: Vec<usize> = row
            .iter()
            .enumerate()
            .filter(|&(_, &b)| b == found as u8)
            .map(|(i, _)| i)
            .take(2)
            .collect();
        let odd = self.random.word() & 1 != 0;
        let Some(&index) = matches.get(usize::from(odd)) else {
            unported("an encounter's record from DS:A836's left-over words (ACD.EXE+1A41F)");
            return None;
        };
        let at = SEG_3276 + 0x455E + 3 * index as u32;
        let b = program().bytes(at, 3);
        Some([b[0], b[1], b[2]])
    }

    /// `+1A314`'s end: with creatures about, only another of the first's kind (`+1A430`); `count` of `creature`
    /// made (`+1A4CD`; people at `level`); the first named and its pictures loaded (`+1A452`, `+25CA0`); placed
    /// (`+25D0A`).
    fn made(&mut self, creature: u8, count: u16, level: u8, x: u16, y: u16, cell: u16) {
        // ACD.EXE+1A430: with creatures about, only another of the first's kind.
        if !self.joins(creature) {
            return;
        }
        if creature >= 0x18 && creature != 0x2A {
            let (made, gender) = self.people_made(creature, level, count);
            if self.counts.enemies_in_use == 0 {
                // +1A473: the people's names and flags (`+26C83`), the first's 400h and 800h on all eight records
                // (`+1A4AF`); `+25CA0` with AL 1, their pictures.
                let names = self.people_described(0, gender);
                let flags = self.creatures.first().map_or(0, |c| c.flags & 0x0C00);
                for c in self.creatures.iter_mut().take(8) {
                    c.flags |= flags;
                }
                self.people_woken(names);
            }
            self.place(made, &Kind::default(), x, y, cell);
            return;
        }
        let (made, kind) = self.make(creature, count);
        if self.counts.enemies_in_use == 0 {
            // ACD.EXE+1A452 names it (text); ACD.EXE+25CA0 loads its images and sound, and marks the enemy
            // actors as monsters'. Its pictures over the people's from page 34h.
            self.level.people_pictures.clear();
            self.level.creature_kind = Some(creature);
            *self.texts_first = crate::creature_name_first(creature);
            self.level.citizens_over = false;
            for actor in &mut self.actors[ENEMIES..] {
                actor.flags |= 0x8000;
            }
        }
        self.place(made, &kind, x, y, cell);
    }

    /// ACD.EXE+1A4CD: `count` creatures, as many as there are free enemy actors, each a record rolled
    /// (ACD.EXE+1A52F); how many, and what the kind's tables gave the placing.
    fn make(&mut self, creature: u8, count: u16) -> (u16, Kind) {
        let free = self.actors[ENEMIES..]
            .iter()
            .filter(|a| a.flags & 0x4000 != 0)
            .count() as u16;
        let mut kind = Kind::default();
        if free == 0 {
            return (0, kind);
        }
        let count = count.min(free);
        self.player.state &= !8;
        for _ in 0..count {
            // ACD.EXE+25E2F: the first free enemy actor not taken yet.
            let Some(i) = (ENEMIES..ENEMIES + 8)
                .find(|&i| self.actors[i].flags & 0x4000 != 0 && self.actors[i].flags & 0x100 == 0)
            else {
                break;
            };
            self.actors[i].flags |= 0x100;
            let record = i - ENEMIES;
            kind = self.roll(record, creature);
            self.loot(record);
        }
        self.player.state &= !8;
        (count, kind)
    }

    /// ACD.EXE+1A62E: record `record` rolled for a creature of kind `creature` from its race's tables.
    fn roll(&mut self, record: usize, creature: u8) -> Kind {
        let mut kind = Kind::default();
        match creature {
            0x0C => kind.palette = (0x9E, 0x9E),
            0x0F => kind.palette = (0x9E, 0x9F),
            _ => {}
        }
        let mut c = Creature {
            race: creature,
            items: vec![Item::default(); 40],
            ..Creature::default()
        };
        // +1A65D: the record cleared, what the port only carries of it too.
        let at = record * usize::from(RECORD);
        if let Some(bytes) = self.carried.get_mut(at..at + usize::from(RECORD)) {
            bytes.fill(0);
        }
        let mut b = u32::from(creature);
        if creature == 0x2A {
            boss_made(self.spell_timers, &mut c, record);
            b = 0x18;
        }
        let b = b - 1;
        c.flags |= 0x1000;
        c.level = byte(DS, 0x2C6A + b);
        c.experience = dword(0x2D12 + 4 * b);
        self.level.ambient_sound = byte(DS, 0x2BF2 + b) as i8;
        kind.z = i16::from(byte(DS, 0x2C0A + b) as i8);
        kind.scale = word(0x2C3A + 2 * b);
        self.level.kind_scale = kind.scale;
        self.level.kind_colours = [kind.palette.0, kind.palette.1];
        self.level.corpses_vanish = byte(DS, 0x2C22 + b);
        let attributes = program().bytes(SEG_3276 + 0x3B2B + 8 * b, 8);
        c.attributes.copy_from_slice(attributes);
        c.base_attributes.copy_from_slice(attributes);
        self.stats(&mut c);
        crate::status_effects::creature_levels(self.carried, self.levels_read, record, &c);
        c.damage_low = byte(DS, 0x2D8A + 2 * b);
        c.damage_high = byte(DS, 0x2D8B + 2 * b);
        let low = word(0x2CB2 + 4 * b);
        let high = word(0x2CB4 + 4 * b).wrapping_add(1);
        c.hp = self.random.range(low, high);
        c.max_hp = c.hp;
        // A 16-bit multiply: the product's low word.
        let product = u32::from(byte(DS, 0x2D72 + b)) * u32::from(c.max_hp) & 0xFFFF;
        c.experience = c.experience.wrapping_add(product);
        c.flags2 |= word(0x2C82 + 2 * b);
        if b != 0x17 {
            if matches!(c.race, 0x16 | 0x0E | 0x17) {
                // +1A745: its own spell (`+1A7E9`): `status_add` on the record (AX 80h, BX 1, CX 1, 2 or 3 for race
                // 16h, 0Eh or 17h, DX 1, BP FFFBh: its effect's text too); then the new status record's +0Eh (SI as
                // `+2ECD2` leaves it) 1, or 2 for race 17h.
                let lasting = match c.race {
                    0x16 => 1,
                    0x0E => 2,
                    _ => 3,
                };
                let new = crate::status_effects::NewStatus { mask: 0x80, period: 1, lasting, second: 1, mode: 0xFFFB };
                let mut saved = crate::saves::Carried { enemies: std::mem::take(self.carried), ..Default::default() };
                let on = (record * usize::from(RECORD)) as u16;
                let at = crate::status_effects::status_new(
                    self.status,
                    &mut saved,
                    &mut c,
                    (on, self.creature_segment),
                    new,
                    self.effect,
                );
                *self.carried = saved.enemies;
                if at.is_some() {
                    *self.interface_stale = true;
                }
                let value: u16 = if c.race == 0x17 { 2 } else { 1 };
                match at.and_then(|at| self.status.get_mut(at + 0x0E..at + 0x10)) {
                    Some(w) => w.copy_from_slice(&value.to_le_bytes()),
                    None => unported("a spellcaster's own spell on already (ACD.EXE+1A80A: SI as +2ECD2 left it)"),
                }
            }
            // +1A766: its spells' count (+366h) and first (+367h), and its class (+5): the race's own, or from DS:2DBA's,
            // DS:2DC4's and DS:2DD3's tables from race 0Fh on. Its +8 (FFh, or DS:2DDD's) the port reads nowhere: a save holds it.
            c.spells = 0;
            let eighth = match b {
                4 | 0xA | 0xB => Some(0xFF),
                0xE.. => Some(byte(DS, 0x2DDD + b - 0xE)),
                _ => None,
            };
            if let (Some(v), Some(b)) = (eighth, self.carried.get_mut(at + 8)) {
                *b = v;
            }
            let first = match b {
                4 => {
                    (c.spells, c.class) = (1, 6);
                    Some(0x0C)
                }
                0xA => {
                    (c.spells, c.class) = (1, 6);
                    Some(0x10)
                }
                0xB => {
                    (c.spells, c.class) = (1, 5);
                    Some(0x3F)
                }
                0xE.. => {
                    let k = b - 0xE;
                    c.spells = byte(DS, 0x2DBA + k);
                    c.class = byte(DS, 0x2DD3 + k);
                    Some(byte(DS, 0x2DC4 + k))
                }
                _ => None,
            };
            if let Some(spell) = first {
                c.spell_list.0[0] = spell;
            }
        }
        self.creatures[record] = c;
        kind
    }

    /// ACD.EXE+150DF: what a record's attributes give (ACD.EXE+14F61), and its hit points by dice
    /// (ACD.EXE+1508E), which the race's range then replaces.
    fn stats(&mut self, c: &mut Creature) {
        let a = |i: usize| i16::from(c.attributes[i]);
        c.damage_bonus = (a(0) - 0x80 + 6) / 13;
        c.defence = a(3) - 0x80;
        c.to_hit = a(3) - 0x80;
        c.armour_agility = a(3) - 0x80;
        // ACD.EXE+15010: the divisor doubled, not the quotient: 50 for every creature made (quirk `fight_bonus_fifty`).
        c.fight_bonus = crate::items::fight_bonus(c.attributes[7]);
        c.resistance = c.attributes[5] >> 2;
        // +3Bh twice the strength, +43h the willpower's, +4Fh the endurance's, +55h the personality's.
        c.carry_most = (a(0) * 2) as u16;
        c.magic_defence = -(a(2) - 0x80);
        c.health_shown = (a(5) - 0x80 + 0x0C) / 0x19;
        c.charisma = a(6) - 0x80;
        // ACD.EXE+1508E.
        let hp_bonus = (a(5) - 0x80 + 0xC) / 0x19;
        // +53h, kept (+14F61).
        c.health_bonus = hp_bonus;
        let dice = u16::from(byte(DS, 0x2BD5 + u32::from(c.class & 0x1F)));
        let hp = self.dice(dice).wrapping_add(hp_bonus as u16).max(1);
        (c.hp, c.max_hp) = (hp, hp);
        c.stamina = (u16::from(c.attributes[0]) + u16::from(c.attributes[5])) << 6;
        crate::items::derive_rest(c);
    }

    /// ACD.EXE+161D2: up to `n`: below `n` for 8 and less, else dice of 6 or 5 sides (and 0) as many as
    /// divide `n` (made divisible), again while they add up to more than `n`.
    fn dice(&mut self, n: u16) -> u16 {
        loop {
            let total = if n <= 8 {
                self.random.below(n)
            } else {
                let mut m = n;
                let sides = loop {
                    if m % 6 == 0 {
                        break 6;
                    }
                    if m % 5 == 0 {
                        break 5;
                    }
                    m += 1;
                };
                (0..m / sides).fold(0u16, |sum, _| {
                    sum.wrapping_add(self.random.below(sides + 1))
                })
            };
            if total <= n {
                return total;
            }
        }
    }

    /// ACD.EXE+24FA6: four rolls against the race's loot chances (DS 3276:4EA5, four a race), then what
    /// each that came up gives (ACD.EXE+2509F).
    fn loot(&mut self, record: usize) {
        let race = u32::from(self.creatures[record].race);
        let chances = program().bytes(SEG_3276 + 0x4EA5 + 4 * race, 4).to_vec();
        let came: Vec<bool> = chances
            .iter()
            .map(|&chance| self.random.range(1, 0x65) <= u16::from(chance))
            .collect();
        let level = self.creatures[record].level.wrapping_add(1);
        // +250A9: DS:13CC the level + 1 (`loot_item`'s magic item, `+1D196`, and `magic_item`'s makers write it again).
        *self.scratch_level = level;
        if came[0] {
            // ACD.EXE+2503C: gold, if a roll is at least the first chance: a roll of 1 to 10 times the level + 1
            // (the record's +407h).
            if self.random.range(0, 0x65) >= u16::from(chances[0]) {
                let r = self.random.range(1, 0xB);
                self.creatures[record].gold = r.wrapping_mul(u16::from(level));
            }
        }
        if came[1] && level > 3 {
            self.loot_item(record, level);
        }
        if came[2] {
            self.magic_item(record, level);
        }
        if came[3] && level > 7 {
            self.magic_item_carried(record);
        }
    }

    /// `+2522F`: a coin's toss: a magic item at the level + 1 (`+1D188` with BL FFh, of any type: DS:13C8 FFh, and
    /// DS:12BE 1, which each of its readers sets first) or a potion (`+1D13A`); its flags meant | 2 (not identified, as
    /// `+250F0` and a treasure's have it), the | 2 put on DS:17E7's word instead, which nothing reads (quirk
    /// `loot_item_mark_astray`; fixed, the item's); put in the record's first free slot (`+25264`). Where `+1D188`
    /// makes none (a crystal under level 7), `+25264` copies from SI as `+1D188` left it, DS:7033: the magic record
    /// `+1C86C` cleared and DS:703E's 8 bytes, which nothing writes: 19 zeros into a free slot, which is zero. That
    /// changes nothing, so the port puts none (session `lootstale`).
    fn loot_item(&mut self, record: usize, level: u8) {
        let item = if self.random.range(0, 2) != 0 {
            *self.rest_room = 0xFF;
            crate::making::magic_item(self.random, level, 0xFF)
        } else {
            Some(crate::making::potion(self.random, self.minutes))
        };
        let Some(mut item) = item else {
            return;
        };
        if !rrc_runtime::keeps("loot_item_mark_astray") {
            item[0x0E] |= 2;
        }
        self.carried_item_put(record, &item);
    }

    /// ACD.EXE+25164: an item carried, of up to 20 tries: armour (`+201C9`) or a weapon (`+201F2`) by a coin's
    /// toss, its condition times a rolled factor, until one the record's class can use (ACD.EXE+190B2);
    /// after 20, the last. A person's armour only if its class wears any (`+19097`: 3276:3CA4's, by its class & 1Fh,
    /// not 3), else the next try, and none after the 20th.
    fn magic_item(&mut self, record: usize, level: u8) {
        let class = self.creatures[record].class;
        let mut item = [0u8; ITEM];
        for left in (1..=20).rev() {
            item = if self.random.range(0, 2) == 0 {
                let none = byte(SEG_3276, 0x3CA4 + u32::from(class & 0x1F)) == 3;
                if self.creatures[record].flags & 0x1000 == 0 && none {
                    if left == 1 {
                        return;
                    }
                    continue;
                }
                armour(self.random, level)
            } else {
                weapon(self.random, level)
            };
            // ACD.EXE+251D3: a factor (DS:4F0A) by a roll below 7 against DS:4F07's steps.
            let roll = self.random.range(0, 7) as u8;
            let mut step = 0;
            while roll > byte(DS, 0x4F07 + step) {
                step += 1;
            }
            let factor = u16::from(byte(DS, 0x4F0A + step));
            let value = (u16::from_le_bytes([item[8], item[9]]) / 100)
                .wrapping_mul(factor)
                .max(1);
            item[6..8].copy_from_slice(&value.to_le_bytes());
            item[8..10].copy_from_slice(&value.to_le_bytes());
            if usable(&item, class, self.spell_records) {
                break;
            }
        }
        self.carried_item_put(record, &item);
    }

    /// ACD.EXE+250F0, a creature's magic weapon or armour: up to 20 tries of a coin's toss, a magic weapon (`+20262`)
    /// or piece of armour (`+2028E`) of level 16 (the creature's level + 1 is worked out and 16 put over it:
    /// items are all of level 16), its flags | 2 (DS:13E8), until one the record's class can use (`class_may_use`), put
    /// in its first free slot (`+25264`); none after 20.
    fn magic_item_carried(&mut self, record: usize) {
        // +25109: DS:13CC 16 (the makers write it again, with no kind asked).
        *self.scratch_level = 0x10;
        let class = self.creatures[record].class;
        for _ in 0..20 {
            let item = if self.random.range(0, 2) != 0 {
                crate::making::magic_weapon(self.random, 0x10, None)
            } else {
                crate::making::magic_armour(self.random, 0x10, None)
            };
            let mut bytes = item;
            bytes[0x0E] |= 2;
            if usable(&bytes, class, self.spell_records) {
                self.carried_item_put(record, &bytes);
                return;
            }
        }
    }

    /// ACD.EXE+25264: an item in the record's first free slot (ACD.EXE+177F5).
    fn carried_item_put(&mut self, record: usize, item: &[u8; ITEM]) {
        let Some(slot) = self.creatures[record]
            .items
            .iter_mut()
            .find(|i| i.flags & 0x40 == 0)
        else {
            unported("an item past a full inventory (ACD.EXE+25264)");
            return;
        };
        *slot = Item::from_record(item);
    }

    /// `+25CA0` with AL 1 (people): with none in use, the enemies' actors not monsters' (flags & 7FFFh; DS:0FFF
    /// 8000h, their pictures `names` read from page 34h by `+01AF9`: the presentation's, each side's files in a half
    /// page of their own, the walk first).
    pub(crate) fn people_woken(&mut self, names: Vec<String>) {
        if self.counts.enemies_in_use != 0 {
            return;
        }
        self.level.people_pictures = names;
        for actor in &mut self.actors[ENEMIES..ENEMIES + 8] {
            actor.flags &= 0x7FFF;
        }
    }

    /// `+25D0A` for people (DS:0DBE's scale and DS:0FF3's height 0, no blend): `made` placed near the player.
    pub(crate) fn people_placed(&mut self, made: u16) {
        self.place(made, &Kind::default(), 0, 0, 0);
    }

    /// ACD.EXE+25D0A: `made` creatures (one) put in their actors: where the flat was, turned to the player,
    /// the flat gone from the map; its cell in `actor_cells` from a random free cell near the player.
    fn place(&mut self, made: u16, kind: &Kind, x: u16, y: u16, cell: u16) {
        for _ in 0..made {
            // ACD.EXE+25E62: the first enemy actor not in use.
            let Some(i) = (ENEMIES..ENEMIES + 8).find(|&i| self.actors[i].flags & 0x4000 != 0)
            else {
                return;
            };
            let record = i - ENEMIES;
            let monster = self.creatures[record].flags & 0x1000 != 0;
            let a = &mut self.actors[i];
            a.flags &= !0x100;
            a.z = if monster { kind.z } else { 0 };
            a.scale = kind.scale;
            a.death_sound = 0;
            a.data = record as u16 * RECORD;
            let (mut ax, mut bx, near) = self.free_cell(6);
            if self.counts.enemies_in_use < 8 {
                self.actor_cells[usize::from(self.counts.enemies_in_use) + ENEMIES] = near;
            }
            if self.player.state & 0x1000 != 0 {
                self.map[usize::from(cell >> 1)] = 0;
                *self.woken_flat = *self.drawn_flat_byte;
                self.flats_woken[i - ENEMIES] = *self.drawn_flat_byte;
                (ax, bx) = (x, y);
            }
            let (vx, vy) = self.view;
            let a = &mut self.actors[i];
            (a.x, a.y) = (ax, bx);
            a.angle = angle(ax, bx, vx, vy) & 0x1C0;
            // ACD.EXE+25D9D reads the record's attribute 4 through FS, which the free cell's search left on
            // the floor map's segment (ACD.EXE+026DC): the floor's byte at the record's offset + 2Dh (quirk
            // `woken_speed_from_floor`).
            let at = usize::from(record as u16 * RECORD + 0x2D);
            let byte = if rrc_runtime::keeps("woken_speed_from_floor") {
                self.floor
                    .get(at / 2)
                    .map_or(0, |w| w.to_le_bytes()[at % 2])
            } else {
                self.creatures[usize::from(record as u16)].attributes[4]
            };
            a.speed = (u16::from(byte) * 20 >> 8) + 20;
            let mut flags = 0x0C;
            if monster {
                flags |= 0x8000;
            }
            if kind.palette.0 != 0 {
                // And the view's colours for it (DS:CCC2's E00h and F00h, the presentation's).
                flags |= 0x20;
                *self.blend = Some(kind.palette);
            }
            a.flags = flags;
            a.picture = 0x34;
            a.state = 0;
            self.held_item(i, x, y);
            self.counts.enemies_in_use += 1;
        }
        // +25E06: `+050B9`, once all are placed (not when an actor was short, +25E0C): in a town's level with
        // `loaded_flag_80` (a game loaded, a theft seen), the keeper and the people taken out of the map.
        if self.level.location_kind == 4 && self.loaded_80 != 0 {
            crate::house_emptied_in(self.map, self.level);
        }
    }

    /// ACD.EXE+01B19: a free cell near the view, `shift` setting how near: random offsets (two words,
    /// arithmetic shifts) until a cell's middle that isn't the player's, has no actor (ACD.EXE+28CE7), and
    /// has no wall and a floor below the limit (ACD.EXE+026DC); after 40 tries, nearer. Its x, y and key.
    fn free_cell(&mut self, mut shift: u32) -> (u16, u16, u16) {
        loop {
            for _ in 0..40 {
                let (vx, vy) = self.view;
                let x = (((self.random.word() as i16) >> shift) as u16).wrapping_add(vx);
                let y = (((self.random.word() as i16) >> shift) as u16).wrapping_add(vy);
                let (x, y) = ((x & 0xFF80) + 0x40, (y & 0xFF80) + 0x40);
                let key = (y >> 7 << 8) | ((x >> 7) as u8).wrapping_add((x >> 7) as u8) as u16;
                // +01B5D: `+28CE7`.
                if key == self.player.cell || crate::missiles::actor_in_cell(self.actor_cells, key, self.missile_hit) {
                    continue;
                }
                let at = usize::from(key >> 1);
                let (Some(&wall), Some(&floor)) = (self.map.get(at), self.floor.get(at)) else {
                    // Past the level's 128 rows, +026DC reads whatever memory follows the map's and the floor's 32 KB
                    // (quirk `free_cell_past_the_map`): the words its run read there, the floor's only where the wall's
                    // is 0; fixed, never free.
                    if !rrc_runtime::keeps("free_cell_past_the_map") {
                        continue;
                    }
                    // Played alone: the floor's block follows the map's (their segments 801h apart in every session).
                    let below = || self.floor.get(usize::from(key.wrapping_sub(0x8010) >> 1)).copied();
                    let given = past_map_word(self.inputs, "past_map_wall", key);
                    let Some(wall) = given.or_else(below) else {
                        unported("a free cell past the level's 128 rows: the 16 bytes between the map and the floor");
                        continue;
                    };
                    if wall != 0 {
                        continue;
                    }
                    let Some(floor) = past_map_word(self.inputs, "past_map_floor", key) else {
                        unported("a free cell past the level's 128 rows: what +026DC reads past the floor");
                        continue;
                    };
                    if floor >= self.level.floor_limit {
                        continue;
                    }
                    return (x, y, key);
                };
                if wall != 0 || floor >= self.level.floor_limit {
                    continue;
                }
                return (x, y, key);
            }
            shift >>= 1;
        }
    }

    /// ACD.EXE+25ED3: a creature woken on a cell whose text is an item holds it (`held_items`).
    fn held_item(&mut self, actor: usize, x: u16, y: u16) {
        if self.player.state & 0x1000 == 0 {
            return;
        }
        // ACD.EXE+29BF2 for the flat's cell: the level's text.
        let Some(found) = crate::texts::at(self.level, x, y).filter(|f| f.kind == 3) else {
            return;
        };
        let Some(slot) = self
            .held_items
            .chunks_exact(HELD)
            .position(|h| h[0] == 0xFF && h[1] == 0xFF)
        else {
            return;
        };
        let item = found.number;
        // Its entry, as an offset in `level_texts`.
        let offset = 4 * found.entry as u16;
        self.level.texts[2 * found.entry] = 0xFFFF;
        let held = &mut self.held_items[slot * HELD..slot * HELD + HELD];
        let actor_at = 0x0AB3 + actor as u16 * 28;
        held[0..2].copy_from_slice(&actor_at.to_le_bytes());
        held[2..4].copy_from_slice(&offset.to_le_bytes());
        held[4..6].copy_from_slice(&item.to_le_bytes());
    }
}

/// ACD.EXE+201C9 with no kind asked for (DS:101E FFh): a piece of armour (`+202C6`, one item). Its material is
/// a roll of 3 (+202DA), which FFh drops for the list's first (quirk `carried_armour_plate`): plate. Its
/// piece a roll of 11 (`+20304`), the next while the level is under the piece's (the material's levels);
/// built by `+20822`: the piece, its price's 3/4 (at least 1), class 0 (armour), the material in flags'
/// bits 4 and 5 and at +10h, its size (+1) and condition (`+20C52`), its rating (+4: 45, 30, 15); a
/// shield (pieces 7 to 10, `+18E42`) its own rating (DS:86FD) and no material in its flags.
pub fn armour(random: &mut Random, level: u8) -> [u8; ITEM] {
    let rolled = random.range(0, 3);
    let material = if rrc_runtime::keeps("carried_armour_plate") {
        0
    } else {
        rolled
    };
    let levels = MATERIALS[usize::from(material)].1;
    // +20304: the piece rolled, then the next until one the level reaches (no end: none past the list).
    let mut piece = random.range(0, 0x0B);
    while level < byte(DS, levels + u32::from(piece)) {
        piece += 1;
    }
    armour_piece(material as u8, piece as u8)
}

/// The materials' tables (+203C3, +203E0, +203FD; +20822): the pieces' prices, least levels, sizes and rating.
const MATERIALS: [(u32, u32, u32, u8); 3] = [
    (0x24F4, 0x2725, 0x252B, 0x2D),
    (0x24E9, 0x27C7, 0x2515, 0x1E),
    (0x24DE, 0x2877, 0x24FF, 0x0F),
];

/// `+20822` for a piece of `material` (the kind asked for, `+20304`, at level 20): the piece, its price's 3/4 (at
/// least 1), class 0 (armour), the material in flags' bits 4 and 5 and at +10h, its size (+1) and condition
/// (`+20C52`), its rating (+4: 45, 30, 15); a shield (pieces 7 to 10, `+18E42`) its own rating (DS:86FD) and no
/// material in its flags.
pub fn armour_piece(material: u8, piece: u8) -> [u8; ITEM] {
    let (prices, _, sizes, rating) = MATERIALS[usize::from(material.min(2))];
    let piece = u32::from(piece);
    let price = u32::from(byte(DS, prices + piece));
    let mut item = [0u8; ITEM];
    item[0] = piece as u8;
    item[0x0A..0x0E].copy_from_slice(&((price * 3) >> 2).max(1).to_le_bytes());
    item[0x0E] = 0x40 | (material << 4);
    let size = word(sizes + 2 * piece);
    item[1..3].copy_from_slice(&size.to_le_bytes());
    // ACD.EXE+20C52: its condition.
    let condition = match size {
        0x80 => 0x32,
        0x40 => 0x19,
        _ => (size >> 8 & 0xFF) * 100,
    };
    item[6..8].copy_from_slice(&condition.to_le_bytes());
    item[8..10].copy_from_slice(&condition.to_le_bytes());
    item[0x10] = material;
    item[4] = rating;
    if (7..=10).contains(&piece) {
        item[4] = byte(DS, 0x86FD + piece - 7);
        item[0x0E] &= 0xCF;
    }
    item
}

/// ACD.EXE+201F2 with no kind asked for: a weapon of a random kind (below 12h) the level allows
/// (DS:22E6), built from the kind's tables (ACD.EXE+20971).
pub fn weapon(random: &mut Random, level: u8) -> [u8; ITEM] {
    let kind = loop {
        let kind = random.range(0, 0x12);
        if level >= byte(DS, 0x22E6 + u32::from(kind)) {
            break kind;
        }
    };
    weapon_of_kind(kind as u8)
}

/// `+20971` for a weapon of `kind`: its hands, damage, price's 3/4 (at least 1), size and condition (`+20C52`),
/// flags 44h, no material.
pub fn weapon_of_kind(kind: u8) -> [u8; ITEM] {
    let k = u32::from(kind);
    let mut item = [0u8; ITEM];
    item[0x0E] = 0x40 | 0x04;
    item[4..6].copy_from_slice(&word(0x22FB + 2 * k).to_le_bytes());
    item[3] = byte(DS, 0x229E + k);
    // Not magical: no material.
    item[0x10] = 0xFF;
    let price = (u32::from(byte(DS, 0x22D4 + k)) * 3 >> 2).max(1);
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0] = kind;
    let size = word(0x22B0 + 2 * k);
    item[1..3].copy_from_slice(&size.to_le_bytes());
    // ACD.EXE+20C52: its condition.
    let condition = match size {
        0x80 => 0x32,
        0x40 => 0x19,
        _ => (size >> 8 & 0xFF) * 100,
    };
    item[6..8].copy_from_slice(&condition.to_le_bytes());
    item[8..10].copy_from_slice(&condition.to_le_bytes());
    item
}

/// An item record's bytes (DS:13DA while it is built).
pub(crate) const ITEM: usize = 19;

/// ACD.EXE+190B2: whether class `class` can use `item`: by its kind's category (flags bits 2-3), the
/// class's lists (DS 3276:3C25 for weapons, 3C71 for some armor) and its minimum (3C A4).
pub(crate) fn usable(item: &[u8; ITEM], class: u8, records: (&[u8], &[u8])) -> bool {
    let kind = item[0];
    if kind >= 0x8D || u16::from_le_bytes([item[6], item[7]]) == 0 {
        return false;
    }
    // The tables have the 18 player classes; a monster's class reads past them (quirk
    // `carried_item_class_past_table`; fixed, it may carry anything).
    if class >= CLASSES && !rrc_runtime::keeps("carried_item_class_past_table") {
        return true;
    }
    let class = u32::from(class);
    let list = |table: u32| {
        let at = table + 2 * class;
        u16::from_le_bytes([seg_3276_byte(records, at), seg_3276_byte(records, at + 1)])
    };
    // ACD.EXE+19132: a list of kinds in segment 3276h, up to FFh (FFFFh's wrap aside).
    let listed = |at: u16, a: u8| {
        (0..0x100u32)
            .map(|i| seg_3276_byte(records, u32::from(at) + i))
            .take_while(|&b| b != 0xFF)
            .any(|b| b == a)
    };
    let a = adjusted(kind);
    match (item[0x0E] & 0x0C) >> 2 {
        3 => false,
        2 => true,
        1 => {
            let at = list(0x3C25);
            at == 0 || listed(at, a)
        }
        _ => {
            let al = if (7..=10).contains(&u16::from(a)) {
                if !listed(list(0x3C71), a) {
                    return false;
                }
                a
            } else {
                let grade = (item[0x0E] & 0x30) >> 4;
                if grade < seg_3276_byte(records, 0x3CA4 + class) {
                    return false;
                }
                grade
            };
            !(class == 0x11 && al == 2)
        }
    }
}

/// The player's own spells' records' place in segment 3276h.
const OWN_SPELLS: u16 = 0x2A80;
/// The player classes the tables of `class_may_use` hold.
const CLASSES: u8 = 0x12;

/// A byte of segment 3276h as the run holds it: the general spells' records (3276:0) and the player's own (3276:2A80)
/// the port's (`records`), the rest the program's.
fn seg_3276_byte((general, own): (&[u8], &[u8]), at: u32) -> u8 {
    let at = at & 0xFFFF;
    let own_at = OWN_SPELLS as u32;
    if at < own_at {
        general.get(at as usize).copied().unwrap_or(0)
    } else if at < own_at + own.len() as u32 {
        own[(at - own_at) as usize]
    } else {
        byte(SEG_3276, at)
    }
}

/// ACD.EXE+18ED6: a kind with bit 7 set is looked up (DS:36DD).
fn adjusted(kind: u8) -> u8 {
    if kind & 0x80 == 0 {
        kind
    } else {
        byte(DS, 0x36DD + u32::from(kind & 0x7F))
    }
}

/// What a kind's tables give its actor (ACD.EXE+1A62E's DS:0FF3, 0F74, 0DBE).
#[derive(Default)]
pub struct Kind {
    pub z: i16,
    /// Its pictures' scale (DS:0DBE, × /256).
    pub scale: u16,
    /// Colours the view remaps it with (0: none).
    pub palette: (u8, u8),
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}
