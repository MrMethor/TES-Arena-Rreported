//! The player's attack on an actor in reach (ACD.EXE+2AA10, from the weapon's swing): a hit location, a
//! to-hit roll, then the damage, taken off the creature's hit points; at none left, the kill.
//!
//! The rolls, in the generator's order: the location (a word % 20), the hit (% 256), a critical's
//! percentage (classes with bit 0x40), the damage (the weapon's range, or the fists'). The chance: the
//! level difference times 5 (as a share of 256, ACD.EXE+17474), plus 128 and the fight bonuses, less the
//! defender's armor at the location, plus to-hit less defence; at least the player's level / 100 of 256
//! and 51.
//!
//! Ported: the fists against monsters without items (as in the start dungeon). Not yet: weapons and
//! their wear, armor, the immunities to a weapon's material, NPC defenders, the rings, the hit's blood
//! picture's frame count (from its graphics), and the soul gem.

use rrc_runtime::original::program;

use crate::random::Random;
use crate::{Actor, Creature};

/// The creatures' records' size in their segment.
const RECORD: u16 = 1054;
/// The hit locations' table (DS:8291), the fists' damage ranges (DS:8270) and the hit effect by
/// monster race (DS:82A3).
const LOCATIONS: u32 = 0x43C91;
const FIST_DAMAGE: u32 = 0x43C70;
const EFFECT_BY_RACE: u32 = 0x43CA3;

/// What the attack sees and changes.
/// `+2B1B4` (`+2B0B0`'s, before a kill or none): with `player_flags` & 40h, a person (not a monster) below half its
/// most health whose class (& 1Fh, + 18h) the first capture job taken wants (`+1BB11`: kind 4, its +2Fh) is captured
/// (`+2B1ED`, `Arena::person_captured`) and not killed. Whether it was.
pub(crate) fn captured(player_flags: u16, c: &Creature, palace_jobs: &[u8]) -> bool {
    if player_flags & 0x40 == 0 || c.flags & 0x1000 != 0 || (c.max_hp >> 1) as i16 <= c.hp as i16 {
        return false;
    }
    let class = (c.class & 0x1F) + 0x18;
    crate::encounters::quest_after(palace_jobs, class, 4, 0x2F)
}

/// ACD.EXE+2B13F: with `player_flags` & 40h (a creature's flat drawn near, `+25F11`), the first palace's job taken of
/// kind 6 (`+1BADC`) whose monster (+30h) is the slain record's race (+4) is slain: its flags | 20h, and `player_flags`
/// & FFBFh.
pub(crate) fn slain_for_job(palace_jobs: &mut [u8], player_flags: &mut u16, race: u8) {
    if *player_flags & 0x40 == 0 {
        return;
    }
    if let Some(job) = palace_jobs.chunks_exact_mut(crate::jobs::PALACE_JOB).find(|r| {
        let f = u16::from_le_bytes([r[4], r[5]]);
        (f & 0xC0) >> 6 == 1 && (f & 0xE00) >> 9 == 6
    }) && job[0x30] == race
    {
        let f = u16::from_le_bytes([job[4], job[5]]) | 0x20;
        job[4..6].copy_from_slice(&f.to_le_bytes());
        *player_flags &= 0xFFBF;
    }
}

/// "Critical strike..." (DS:7C10).
const CRITICAL: u16 = 0x7C10;
/// The data segment, in the image.
const DATA_SEGMENT: u32 = 0x3BA00;

pub struct Attack<'a> {
    /// The player's record (DS:01A4), the attacker.
    pub player: &'a mut Creature,
    /// `player_flags` (DS:5CA): a kill sets 0x100.
    pub player_flags: &'a mut u16,
    /// The creature segment's records: the defender's, and record 0, which the immunity checks read.
    pub creatures: &'a mut [Creature],
    pub actors: &'a mut [Actor],
    pub hit_effects: &'a mut [Actor],
    pub random: &'a mut Random,
    pub attack_cooldown: &'a mut u16,
    pub weapon_type: i8,
    /// `week_bonus`: added to the chance to hit an NPC.
    pub week_bonus: u16,
    /// `flat_base` and the level's MIF's name: where a hit effect's picture is.
    pub flats: (u16, &'a [u8]),
    /// The sounds the attack asks play_sound for (ACD.EXE+23BCA), at `cell` (`player_cell`).
    pub played: &'a mut Vec<(u8, u16)>,
    pub cell: u16,
    /// `status_records`: a kill lets go of those on the creature (`+2EC54`), and the interface is drawn again;
    /// Volendrung's blow makes one (`status_add`, `+2ECD2`).
    pub status: &'a mut Vec<u8>,
    /// What `status_add` keeps beside the status records: the carried records' counts, the effect's text, and the
    /// creatures' segment as this run has it (a status record's far pointer).
    pub saved: &'a mut crate::saves::Carried,
    pub effect: &'a mut crate::Effect,
    pub creature_segment: u16,
    pub interface_stale: &'a mut bool,
    /// `spell_timers`: a blow may end Sanctuary.
    pub timers: &'a mut [u8],
    /// The level's map (`level_map_segment`'s): a corpse in a door's cell is moved out of it (+02858).
    pub map: &'a [u16],
    /// The palaces' jobs (DS:0E6E): a slay job's monster killed is marked slain (`+2B13F`).
    pub palace_jobs: &'a mut [u8],
    /// The status line (DS:061A, 061E): a critical blow's "Critical strike..." (`+2972C`).
    pub status_line: &'a mut crate::Status,
    /// A capture job's person beaten (its creature record), for `Arena::person_captured` after the blow.
    pub capture: &'a mut Option<usize>,
    /// The player's weapon broken by the blow (`+2AB8C`'s `item_breaks`, `+2AC2B`), its slot: no longer worn here,
    /// its message and the weapon's type again for `Arena::item_breaks` after the swing.
    pub broken: &'a mut Option<usize>,
    /// DS:1299 (`creating.page_there`), the high byte of the word a blow leaves in DS:1298 (0 or 1): 0.
    pub page_there: &'a mut u8,
}

impl Attack<'_> {
    /// ACD.EXE+2AA10: the player attacks actor `actor` (an enemy).
    pub fn attack(&mut self, actor: usize) {
        *self.page_there = 0;
        let data = self.actors[actor].data;
        if data % RECORD != 0 {
            unported("a defender record not at a record's start");
            return;
        }
        let defender = usize::from(data / RECORD);
        let place = location(self.random);
        let (week_bonus, level) = (self.week_bonus, self.player.level);
        if !hit_roll(
            self.random,
            self.player,
            &self.creatures[defender],
            place,
            level,
            week_bonus,
        ) {
            // A miss's sound (ACD.EXE+2AADB: 4).
            self.played.push((4, self.cell));
            return;
        }
        // The immunities (ACD.EXE+2ACA8, +2ACEB) read creature record 0 (quirk `checks_read_record_0`), not the
        // defender: a monster of races 11h to 13h needs a weapon with its flags' bit 0 and a material of at least its
        // race less 0Eh; one of 14h and up, the bit and a material of at least DS:829F's by its race less 14h (its
        // third, race 16h, a material 2 too). Else (+2AACE) a miss's sound (4) and nothing.
        let checked = if rrc_runtime::keeps("checks_read_record_0") {
            0
        } else {
            defender
        };
        let first = &self.creatures[checked];
        if first.flags & 0x1000 != 0 && first.race >= 0x11 {
            let race = first.race;
            // The weapon in hand (`+18E50`): with none, SI is FFFFh and its +0Eh and +10h are DS:000D and DS:000F,
            // the run-time library's banner (quirk `fists_hit_immune`; fixed, nothing struck).
            let (flags, material) = match self.weapon() {
                Some(i) => (self.player.items[i].flags, self.player.items[i].material),
                None if rrc_runtime::keeps("fists_hit_immune") => {
                    let b = program().bytes(DATA_SEGMENT + 0x0D, 3);
                    (b[0], b[2])
                }
                None => (0, 0),
            };
            let needed = |ax: u8| program().bytes(DATA_SEGMENT + 0x829F + u32::from(ax), 1)[0];
            let strikes = flags & 1 != 0
                && if race <= 0x13 {
                    material as i8 >= (race - 0x11 + 3) as i8
                } else {
                    let ax = race - 0x14;
                    (ax == 2 && material == 2) || material as i8 >= needed(ax) as i8
                };
            if !strikes {
                self.played.push((4, self.cell));
                return;
            }
        }
        // The hit's sound (ACD.EXE+2AA52: 9), then its blood (ACD.EXE+027E5).
        self.played.push((9, self.cell));
        let race = self.creatures[defender].race;
        let effect = if self.creatures[defender].flags & 0x1000 != 0 {
            let index = if race.wrapping_sub(1) == 0x29 {
                0x17
            } else {
                race.wrapping_sub(1)
            };
            program().bytes(EFFECT_BY_RACE + u32::from(index), 1)[0]
        } else {
            0x18
        };
        self.blood(actor, effect);
        let multiplier = self.multiplier();
        let mut damage = self.damage(multiplier, defender);
        // ACD.EXE+2AD35: halved against record 0 if a monster of race 7, for weapon types 1, 5 and 6: the type as a
        // weapon broken in the blow left it (`+2AC2B`'s `+18C56`).
        if self.broken.is_some()
            && let Some(r#type) = crate::items::weapon_type_of(&self.player.items)
        {
            self.weapon_type = r#type;
        }
        let first = &self.creatures[checked];
        if first.flags & 0x1000 != 0 && first.race == 7 && [1, 5, 6].contains(&self.weapon_type) {
            damage >>= 1;
        }
        // ACD.EXE+2AE7E (DS the creatures' segment): the defender's armour at the place worn by the blow (`+2AB8C`, the
        // checks' monster the first record's or the attacker's, the player; no breaking: that's the player's alone).
        if let Some(at) = crate::creatures::armour_at(&self.creatures[defender].items, place) {
            let first = if rrc_runtime::keeps("checks_read_record_0") {
                self.creatures.first()
            } else {
                None
            };
            let first = first.filter(|c| c.flags & 0x1000 != 0).map(|c| c.race);
            let item = &self.creatures[defender].items[at];
            let wear = crate::creatures::item_wear(item, damage, first, *self.player_flags);
            let item = &mut self.creatures[defender].items[at];
            item.condition = item.condition.wrapping_sub(wear);
            if item.condition != 0 && (item.condition as i16) < 0 && item.condition > 0xC350 {
                item.condition = 0;
            }
        }
        damage = self.artifact_blow(damage, defender);
        let target = &mut self.creatures[defender];
        target.hp = target.hp.wrapping_sub(damage);
        // ACD.EXE+2B366: a ring (84h) gives the player half the damage.
        if self.equipped(0x84) {
            let p = &mut *self.player;
            p.hp = p.hp.wrapping_add((damage as i16 >> 1) as u16);
            p.hp = p.hp.min(p.max_hp);
        }
        // ACD.EXE+2B0B0.
        crate::spell_effects::sanctuary_end(&mut self.player.flags2, self.timers);
        if captured(*self.player_flags, &self.creatures[defender], self.palace_jobs) {
            *self.capture = Some(defender);
        } else if (self.creatures[defender].hp as i16) <= 0 {
            self.kill(defender, actor);
        }
        *self.attack_cooldown = 20;
    }

    /// ACD.EXE+2B262: the damage's multiplier (`multiplier_of`), and the critical blow's message (`+2972C`, the
    /// player's alone: DS the data segment).
    fn multiplier(&mut self) -> u16 {
        let special = self.weapon().and_then(|w| special_left(self.player.items[w].kind));
        let (times, critical) = multiplier_of(self.player.class, self.player.level, special, self.random);
        if critical {
            // ACD.EXE+2972C says so: "Critical strike..." (DS:7C10) for 15 passes.
            self.status_line.text = CRITICAL;
            self.status_line.timer = 0x0F;
            self.status_line.segment = crate::spells::DATA_SEGMENT;
        }
        times
    }

    /// ACD.EXE+2AEB5: the damage roll (the weapon's range, else the fists' or the gauntlets'), with a weapon its race's
    /// bonus (`+1532D`), the player's damage bonus, times the multiplier; class 0Eh's more (`+2AF35`) but at a door or
    /// a flat; the weapon worn by the blow (`+2AB8C`), or the fists hurt at a door or a flat.
    fn damage(&mut self, multiplier: u16, defender: usize) -> u16 {
        let weapon = self.weapon();
        let (low, high) = match weapon {
            // +2AECD: the weapon's +4 and +5.
            Some(w) => (u16::from(self.player.items[w].low), u16::from(self.player.items[w].high)),
            // ACD.EXE+2AF66: the fists (DS:8270's second pair), or gauntlets (an equipped item of category 1 and class
            // 0, `+18D89`): the pair by their hand (+0Eh's bits 4 and 5).
            None => {
                let pair = self
                    .find_equipped(1, 0)
                    .map_or(1, |g| u32::from(crate::items::hand(&self.player.items[g])));
                let range = program().bytes(FIST_DAMAGE + 2 * pair, 2);
                (u16::from(range[0]), u16::from(range[1]))
            }
        };
        let roll = self.random.range(low, high);
        let mut damage = roll;
        if let Some(w) = weapon {
            let special = special_kind(self.player.items[w].kind);
            damage = damage.wrapping_add(race_bonus(self.player, special));
        }
        let mut damage = damage
            .wrapping_add(self.player.damage_bonus as u16)
            .wrapping_mul(multiplier);
        let bashing = *self.player_flags & 0x20 != 0;
        if !bashing && self.player.class == 0x0E {
            let c = &self.creatures[defender];
            let monster = if rrc_runtime::keeps("class_blow_flags_misread") {
                self.misread_monster(defender).unwrap_or_else(|| {
                    unported("class 0Eh's blow at records 3 to 5 (ACD.EXE+2AF40: DS:1067, 1485, 18A3, not kept)");
                    c.flags & 0x1000 != 0
                })
            } else {
                c.flags & 0x1000 != 0
            };
            damage = class_blow(self.player, damage, Some((monster, c.race)));
        }
        match weapon {
            Some(w) => self.weapon_worn(w, damage),
            // +2AF13: the fists' blow at a door or a flat hurts them, at a percentage of 20 or more.
            None => {
                if bashing && self.random.percent() >= 20 {
                    self.player.hp = self.player.hp.wrapping_sub(1);
                }
            }
        }
        damage
    }

    /// ACD.EXE+2AB8C on the player's weapon: its wear by the blow (`creatures::item_wear`, by creature record 0's race:
    /// quirk `checks_read_record_0`; fixed, the attacker's, the player, no monster); at 0, or past C350h set to 0,
    /// it's broken (`+2AC2B`): no longer worn, the rest for `Arena::item_breaks`.
    fn weapon_worn(&mut self, w: usize, damage: u16) {
        let first = if rrc_runtime::keeps("checks_read_record_0") {
            self.creatures.first()
        } else {
            None
        };
        let first = first.filter(|c| c.flags & 0x1000 != 0).map(|c| c.race);
        let wear = crate::creatures::item_wear(&self.player.items[w], damage, first, *self.player_flags);
        let item = &mut self.player.items[w];
        item.condition = item.condition.wrapping_sub(wear);
        let broken = if item.condition == 0 {
            true
        } else if (item.condition as i16) < 0 && item.condition > 0xC350 {
            item.condition = 0;
            true
        } else {
            false
        };
        if broken {
            item.flags &= 0x7F;
            *self.broken = Some(w);
        }
    }

    /// ACD.EXE+2AF3C: whether class 0Eh's blow takes the defender for a monster: the word at its record's offset in
    /// the creatures' segment (DS:1402) + 40Dh tested for 1000h, read through DS, the data segment (quirk
    /// `class_blow_flags_misread`; fixed, the record's flags): the high byte's 10h of what DS holds there, by the
    /// record. None for records 3 to 5 (DS:1067 in the texts' buffer at DS:1044, DS:1485, DS:18A3), which the port
    /// keeps none of.
    fn misread_monster(&self, defender: usize) -> Option<bool> {
        let high = match defender {
            // DS:040D: the player record's items[26] at +13, its price's top byte, and +14, its flags.
            0 => self.player.items[26].flags,
            // DS:082B: status_records[459] and [460].
            1 => self.status[460],
            // DS:0C49: actors[14]'s look and its flags' low byte.
            2 => self.actors[14].flags as u8,
            // DS:1CC1 ("Crypt of Hearts", the main quest's dungeons' names) and DS:20DF (DS:20D8's prices): the
            // program's own, never written.
            6 => program().bytes(DATA_SEGMENT + 0x1CC2, 1)[0],
            7 => program().bytes(DATA_SEGMENT + 0x20E0, 1)[0],
            _ => return None,
        };
        Some(high & 0x10 != 0)
    }

    /// ACD.EXE+2AEA7: the player's blow at a door or a flat, the damage roll times 1 with `player_flags` 20h on
    /// (+03E35): no class 0Eh's blow, and the fists hurt.
    pub fn bash(&mut self) -> u16 {
        *self.player_flags |= 0x20;
        let damage = self.damage(1, usize::MAX);
        *self.player_flags &= !0x20;
        damage
    }

    /// ACD.EXE+027E5: a hit's blood on the actor's spot, 30 above its feet.
    fn blood(&mut self, actor: usize, effect: u8) {
        let at = (self.actors[actor].x, self.actors[actor].y);
        blood(self.hit_effects, at, actor, effect, self.flats);
    }

    /// The kill (ACD.EXE+2B106 and ACD.EXE+2B0B0): the creature drops its items, is marked dead (its
    /// actor's state C5h), and the player gains its experience.
    pub(crate) fn kill(&mut self, defender: usize, actor: usize) {
        let target = &mut self.creatures[defender];
        if target.flags & 0x80 == 0 && target.flags & 0x100 != 0 {
            return;
        }
        if target.flags & 0x1000 == 0 || (target.race != 0x0E && target.race != 0x16) {
            // ACD.EXE+2EC54: what refers to it lets go (DS:0660, 16 entries); its flags' low byte clears.
            if crate::status_effects::status_release(self.status, (defender * 1054) as u16) {
                *self.interface_stale = true;
            }
            target.flags &= 0xFF00;
        }
        // ACD.EXE+2B19E: its items unequipped and dropped.
        for item in &mut target.items {
            item.flags = item.flags & 0x7F | 2;
        }
        slain_for_job(self.palace_jobs, self.player_flags, target.race);
        target.flags |= 0x100;
        let experience = target.experience;
        if target.flags & 0x1000 != 0 {
            let a = &mut self.actors[actor];
            a.state = 0xC5;
            a.frame = 0;
            door_side(a, self.map);
        }
        if target.flags & 0x80 != 0 && target.race != 0x17 && (target.max_hp as i16) > 0 {
            return;
        }
        self.player.experience = self.player.experience.wrapping_add(experience);
        *self.player_flags |= 0x100;
    }

    /// ACD.EXE+18E50: the player's weapon: among the first slots, as many as the items in use, an
    /// equipped item of class 1.
    fn weapon(&self) -> Option<usize> {
        let in_use = self
            .player
            .items
            .iter()
            .filter(|i| i.flags & 0x40 != 0)
            .count();
        self.player
            .items
            .iter()
            .take(in_use)
            .position(|i| i.flags & 0x80 != 0 && (i.flags & 0x0C) >> 2 == 1)
    }

    /// ACD.EXE+18D89: an equipped item of the category and class among the first slots in use.
    fn find_equipped(&self, category: u8, class: u8) -> Option<usize> {
        let in_use = self
            .player
            .items
            .iter()
            .filter(|i| i.flags & 0x40 != 0)
            .count();
        self.player.items.iter().take(in_use).position(|i| {
            i.flags & 0x40 != 0
                && item_category(i.kind) == Some(category)
                && (i.flags & 0x0C) >> 2 == class
                && i.flags & 0x80 != 0
        })
    }

    /// ACD.EXE+195AD: whether an equipped item is of kind `kind`.
    fn equipped(&self, kind: u8) -> bool {
        self.equipped_at(kind).is_some()
    }

    /// ACD.EXE+195AD: the first equipped item of kind `kind` (SI left at it).
    fn equipped_at(&self, kind: u8) -> Option<usize> {
        self.player.items.iter().position(|i| i.flags & 0x80 != 0 && i.kind == kind)
    }

    /// ACD.EXE+2B2EC, after the defender's armour wore: with Auriel's Bow (85h) worn the damage tripled; else with
    /// Volendrung (88h) worn tripled too, after a percentage roll (`+16EAE`) below DS:0208, the player's record's +64h
    /// (element 4's chance, read through the data segment: quirk `volendrung_chance_from_player`; fixed, the
    /// defender's), paralyzes the defender (`status_add` 40h, 10 minutes, no steps) at 800 of Volendrung's condition,
    /// broken at none or less (`+2AC2B`). A person of class 11h (the record's +5, flags without 1000h) is neither rolled
    /// for nor paralyzed. Neither worn, the damage as it was.
    fn artifact_blow(&mut self, damage: u16, defender: usize) -> u16 {
        if self.equipped(0x85) {
            return damage.wrapping_mul(3);
        }
        let Some(at) = self.equipped_at(0x88) else {
            return damage;
        };
        let target = &self.creatures[defender];
        if target.class == 0x11 && target.flags & 0x1000 == 0 {
            return damage.wrapping_mul(3);
        }
        let chance = if rrc_runtime::keeps("volendrung_chance_from_player") {
            self.player.magic_defence_low
        } else {
            self.creatures[defender].magic_defence_low
        };
        if self.random.percent() as u8 >= chance {
            return damage.wrapping_mul(3);
        }
        let on = defender as u16 * RECORD;
        let new = crate::status_effects::NewStatus {
            mask: 0x40,
            period: 1,
            lasting: 0x0A,
            second: 1,
            mode: 0xFFFD,
        };
        let record = &mut self.creatures[defender];
        let target = (on, self.creature_segment);
        if crate::status_effects::status_new(self.status, self.saved, record, target, new, self.effect).is_some() {
            *self.interface_stale = true;
        }
        let item = &mut self.player.items[at];
        item.condition = item.condition.wrapping_sub(0x320);
        if item.condition == 0 || (item.condition as i16) < 0 {
            item.flags &= 0x7F;
            *self.broken = Some(at);
        }
        damage.wrapping_mul(3)
    }
}

/// ACD.EXE+027E5: a hit's blood on the actor's spot, 30 above its feet.
pub(crate) fn blood(
    hit_effects: &mut [Actor],
    (x, y): (u16, u16),
    actor: usize,
    effect: u8,
    flats: (u16, &[u8]),
) {
    let e = &mut hit_effects[actor];
    e.x = x;
    e.z = -30;
    e.y = y;
    e.state = effect;
    // Its picture's frame count (a CFA's +0Bh) | 80h, from the flat's picture (DS:D0B8 + 4 × effect).
    let count = crate::textures::flat_picture(effect, flats.0, flats.1)
        .and_then(|p| p.get(0x0B).copied())
        .unwrap_or(0);
    e.look = count | 0x80;
    e.frame = 0;
    e.flags = 0x100;
}

/// ACD.EXE+2B097: where the blow lands, 0 to 7, by a word % 20.
pub fn location(random: &mut Random) -> u16 {
    let roll = random.below(20) as u8;
    let table = program().bytes(LOCATIONS, 7);
    table.iter().position(|&t| roll <= t).unwrap_or(7) as u16
}

/// The to-hit roll (ACD.EXE+2AF9B), for any attacker and defender: the chance (ACD.EXE+2B01F), a word %
/// 256, for an NPC defender (the player) the week's bonus and class C9h's or 4Ch's cut, and at least the
/// player's level as a share of 256 and 51, whoever attacks.
pub fn hit_roll(
    random: &mut Random,
    a: &Creature,
    d: &Creature,
    place: u16,
    player_level: u8,
    week_bonus: u16,
) -> bool {
    // ACD.EXE+2B048: the levels' difference (bytes), the fight bonuses.
    let levels = i16::from((a.level as i8).wrapping_sub(d.level as i8)).wrapping_mul(5);
    let mut chance = share(levels)
        .wrapping_add(0x80)
        .wrapping_add(a.fight_bonus.wrapping_sub(d.fight_bonus));
    if a.flags & 0x1000 == 0 && [1, 3, 5].contains(&a.race) {
        chance = chance.wrapping_add(share(i16::from(a.level)));
    }
    // ACD.EXE+2B01F: less the defender's armor where the blow lands (ACD.EXE+1945C, DS:129A).
    chance = chance
        .wrapping_sub(share(crate::items::place_armour(d, place)))
        .wrapping_add(a.to_hit.wrapping_sub(d.defence));
    let roll = random.below(0x100) as i16;
    if d.flags & 0x1000 == 0 {
        chance = chance.wrapping_add(week_bonus as i16);
        if d.class == 0x4C || d.class == 0xC9 {
            // MUL 8, SHR 8, then a byte's MUL by the level + 1.
            let eighth = ((chance as u16).wrapping_mul(8) >> 8) as u8;
            chance = (u16::from(eighth) * u16::from(d.level.wrapping_add(1))) as i16;
        }
    }
    let least = ((u16::from(player_level) << 8) / 100 + 0x33) as i16;
    roll < chance.max(least)
}

/// ACD.EXE+18ED6: an item's category: its kind, or for kinds 80h and up a table's (DS:36DD); none if
/// that is negative.
fn item_category(kind: u8) -> Option<u8> {
    if kind & 0x80 == 0 {
        return Some(kind);
    }
    let c = program().bytes(0x3F0DD + u32::from(kind & 0x7F), 1)[0] as i8;
    (c >= 0).then_some(c as u8)
}

/// ACD.EXE+17474: `x` percent as a share of 256, rounded half away from zero.
fn share(x: i16) -> i16 {
    let scaled = i32::from(x) * 256;
    let (q, r) = (scaled / 100, scaled % 100);
    let q = if r.abs() >= 50 {
        if x >= 0 { q + 1 } else { q - 1 }
    } else {
        q
    };
    q as i16
}

/// ACD.EXE+02858: a corpse in a door's cell (its map word's high nibble 0Bh) is moved out of it, into the middle of
/// the cell beside: along x if the cell of the row before (y - 1) isn't empty, else along y; from the cell's far half
/// (`& 7Fh` 40h or more) to its start + C0h, the next cell's middle, else to its start - 40h, the one before's.
pub(crate) fn door_side(actor: &mut Actor, map: &[u16]) {
    // The cell's byte in the map's segment as +02858 makes it: y >> 7 the high byte, (x >> 7) × 2 the low.
    let at = (actor.y >> 7 & 0xFF) << 8 | (actor.x >> 7).wrapping_mul(2) & 0xFF;
    let Some(&word) = map.get(usize::from(at >> 1)) else {
        unported(
            "a corpse's cell past the map: the original reads on in its segment (ACD.EXE+0286E)",
        );
        return;
    };
    if word >> 12 != 0x0B {
        return;
    }
    // The map's first row has no row before: the original reads the word at FFxxh in the map's segment.
    let Some(&before) = map.get(usize::from(at.wrapping_sub(0x100) >> 1)) else {
        unported(
            "a door in the map's first row: the original reads past the map in its segment (ACD.EXE+02878)",
        );
        return;
    };
    let along = if before != 0 {
        &mut actor.x
    } else {
        &mut actor.y
    };
    *along = match *along & 0x7F >= 0x40 {
        true => (*along & 0xFF80).wrapping_add(0xC0),
        false => (*along & 0xFF80).wrapping_sub(0x40),
    };
}

/// ACD.EXE+1921E: whether a weapon's kind is one of the three at 3276:6CC0 (carry set): it never strikes critically
/// (`+2B262`) and sets a race's bonus apart (`+1532D`). The fists aren't one.
pub(crate) fn special_kind(kind: u8) -> bool {
    special_left(kind).is_some()
}

/// ACD.EXE+1921E's loop on a kind of the three: what it leaves in CX (`mov cx,3` .. `loop`), 3 less the kind's place
/// in the table (3, 2, 1); None for any other kind.
pub(crate) fn special_left(kind: u8) -> Option<u16> {
    let at = program().bytes(0x32760 + 0x6CC0, 3).iter().position(|&k| k == kind)?;
    Some(3 - at as u16)
}

/// ACD.EXE+2B262: a blow's multiplier for an attacker of `class` and `level` whose weapon is of the three kinds or
/// not (`special`, `+1921E`: what its loop leaves in CX, `special_left`; None with none), and whether it rolled a
/// critical blow. A class without 40h: 1. Else a chance of the class's times the level, as a percentage (`+16EAE`, the
/// roll below it), for a multiplier of 3: classes & 1Fh below 0Ah 1, 0Ah 2, CBh 3, the others 1; 4Ch 3 at half its
/// level; with a weapon of the three kinds, none of these rolls. Class 4Dh rolls 3 only with one of the three kinds,
/// and without one doesn't roll; its CX, the level, isn't kept across `+1921E` (`+2B28F`, where `+2B2A5` pushes it):
/// 3 times what the loop left (quirk `class_4d_chance_from_loop`: a dagger 9%, a short bow 6%, a long bow 3%).
pub(crate) fn multiplier_of(class: u8, level: u8, special: Option<u16>, random: &mut Random) -> (u16, bool) {
    if class & 0x40 == 0 {
        return (1, false);
    }
    let mut level = u16::from(level);
    let times: u16 = if class == 0x4D {
        let Some(left) = special else {
            return (1, false);
        };
        if rrc_runtime::keeps("class_4d_chance_from_loop") {
            level = left;
        }
        3
    } else {
        let times = match class & 0x1F {
            0..=9 => 1,
            0x0A => 2,
            _ if class == 0xCB => 3,
            _ => 1,
        };
        if special.is_some() {
            return (1, false);
        }
        if class == 0x4C {
            level >>= 1;
            3
        } else {
            times
        }
    };
    let chance = times.wrapping_mul(level);
    if random.percent() >= chance {
        return (1, false);
    }
    (3, true)
}

/// ACD.EXE+1532D: the bonus a weapon's blow takes from the attacker's race: a monster none; race 3 a quarter of its
/// level; race 1 a third with a weapon of the three kinds (`special`), race 5 a third with one of the others.
pub(crate) fn race_bonus(attacker: &Creature, special: bool) -> u16 {
    let level = u16::from(attacker.level);
    match attacker.race {
        _ if attacker.flags & 0x1000 != 0 => 0,
        3 => level / 4,
        1 if special => level / 3,
        5 if !special => level / 3,
        _ => 0,
    }
}

/// ACD.EXE+2AF35: class 0Eh's blow (the attacker's class byte): against a person, or a monster not of DS:8298's seven
/// races (`+2AF54`), the attacker's level + 1 more. The seven are tested against the damage's low byte, not the
/// defender's race (quirk `class_blow_race_from_damage`; fixed, its race), and the level is added to the damage's low
/// byte, its carry lost (quirk `class_blow_byte_add`; fixed, to the whole). `defender`: whether it is a monster (its
/// flags' 1000h, as the blow reads them: `Attack::misread_monster`) and its race.
pub(crate) fn class_blow(attacker: &Creature, damage: u16, defender: Option<(bool, u8)>) -> u16 {
    if attacker.class != 0x0E {
        return damage;
    }
    let Some((monster, race)) = defender else {
        return damage;
    };
    if monster {
        let tested = if rrc_runtime::keeps("class_blow_race_from_damage") {
            damage as u8
        } else {
            race
        };
        if program().bytes(DATA_SEGMENT + 0x8298, 7).contains(&tested) {
            return damage;
        }
    }
    if rrc_runtime::keeps("class_blow_byte_add") {
        let low = (damage as u8).wrapping_add(attacker.level).wrapping_add(1);
        damage & 0xFF00 | u16::from(low)
    } else {
        damage.wrapping_add(u16::from(attacker.level)).wrapping_add(1)
    }
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Item;

    /// Tick 605 of the cell session: the fifth swing's attack on actor 16, a rat (creature record 1,
    /// 6 hit points), from the seed the creatures' draws left (rrc watch cell random_seed --tick 605).
    /// It reads the program's tables: run with RRC_PROGRAM set (rrc does), else it says so and passes.
    #[test]
    fn the_fifth_swing_hits_the_rat_for_3() {
        if std::env::var_os("RRC_PROGRAM").is_none() {
            eprintln!("RRC_PROGRAM isn't set: the attack's test needs the original's tables");
            return;
        }
        let rat = |hp: u16, experience: u32| Creature {
            race: 1,
            level: 1,
            damage_bonus: -5,
            defence: -38,
            to_hit: -38,
            fight_bonus: 50,
            hp,
            max_hp: hp,
            experience,
            flags: 0x1000,
            items: vec![Item::default(); 40],
            ..Creature::default()
        };
        let mut items = vec![Item::default(); 40];
        items[0] = Item {
            kind: 2,
            low: 1,
            high: 8,
            condition: 300,
            flags: 0x44,
            material: 255,
            ..Item::default()
        };
        let mut player = Creature {
            race: 2,
            class: 0xC9,
            level: 0,
            damage_bonus: 1,
            defence: -23,
            to_hit: -23,
            fight_bonus: 50,
            hp: 25,
            max_hp: 29,
            experience: 700,
            flags: 0x4000,
            items,
            ..Creature::default()
        };
        let mut creatures = vec![rat(4, 55), rat(6, 65)];
        let mut actors = vec![Actor::default(); 23];
        actors[16] = Actor {
            x: 2952,
            y: 3315,
            data: 1054,
            state: 0xC0,
            ..Actor::default()
        };
        let mut effects = vec![Actor::default(); 23];
        let mut random = Random {
            seed: 0xE4A0_02C9,
            ..Random::default()
        };
        let (mut flags, mut cooldown) = (0x2008, 0);
        let mut played = Vec::new();
        Attack {
            player: &mut player,
            player_flags: &mut flags,
            creatures: &mut creatures,
            actors: &mut actors,
            hit_effects: &mut effects,
            random: &mut random,
            attack_cooldown: &mut cooldown,
            weapon_type: 9,
            week_bonus: 0,
            flats: (28, b""),
            played: &mut played,
            cell: 0x0D16,
            status: &mut Vec::new(),
            saved: &mut crate::saves::Carried::default(),
            effect: &mut crate::Effect::default(),
            creature_segment: 0,
            interface_stale: &mut false,
            timers: &mut [],
            map: &[],
            palace_jobs: &mut [],
            status_line: &mut crate::Status::default(),
            capture: &mut None,
            broken: &mut None,
            page_there: &mut 0,
        }
        .attack(16);
        assert_eq!(played, [(9, 0x0D16)], "the hit's sound");
        assert_eq!(
            random.seed, 0xBF48_D159,
            "four draws: location, hit, critical, damage"
        );
        assert_eq!((creatures[1].hp, cooldown), (3, 20));
        assert_eq!(
            (
                effects[16].x,
                effects[16].y,
                effects[16].z,
                effects[16].state
            ),
            (2952, 3315, -30, 24)
        );
        assert_eq!(
            effects[16].look, 0x85,
            "bloodexp.cfa's 5 frames, as the original's at tick 605"
        );
    }

    /// +02858 on a made-up map (no session's kill is in a door's cell): a door at column 4 of row 23, as the start
    /// level's (B010h), the corpse in its far half along x and its near half along y.
    #[test]
    fn a_corpse_in_a_doors_cell_moves_into_the_cell_beside() {
        let mut map = vec![0u16; 128 * 128];
        map[23 * 128 + 4] = 0xB010;
        let corpse = Actor {
            x: 4 * 128 + 100,
            y: 23 * 128 + 10,
            ..Actor::default()
        };
        // The row before's cell empty: along y, from the near half to the middle of the cell before.
        let mut a = corpse.clone();
        door_side(&mut a, &map);
        assert_eq!((a.x, a.y), (4 * 128 + 100, 22 * 128 + 64));
        // A wall in the row before: along x, from the far half to the middle of the next cell.
        map[22 * 128 + 4] = 0x0001;
        let mut a = corpse.clone();
        door_side(&mut a, &map);
        assert_eq!((a.x, a.y), (5 * 128 + 64, 23 * 128 + 10));
        // Not a door (a wall's high nibble 0): stays.
        map[23 * 128 + 4] = 0x0010;
        let mut a = corpse.clone();
        door_side(&mut a, &map);
        assert_eq!((a.x, a.y), (corpse.x, corpse.y));
    }

    /// The kill of a creature with an actor (flags 1000h) runs +02858 after marking it dead.
    #[test]
    fn a_kill_in_a_doors_cell_moves_the_corpse() {
        let mut map = vec![0u16; 128 * 128];
        map[23 * 128 + 4] = 0xB010;
        let mut creatures = vec![
            Creature::default(),
            Creature {
                flags: 0x1000,
                items: vec![Item::default(); 40],
                ..Creature::default()
            },
        ];
        let mut actors = vec![Actor::default(); 23];
        actors[16] = Actor {
            x: 4 * 128 + 20,
            y: 23 * 128 + 70,
            data: 1054,
            state: 0xC0,
            ..Actor::default()
        };
        let (mut player, mut flags, mut cooldown) = (Creature::default(), 0, 0);
        let (mut effects, mut random, mut played) = (Vec::new(), Random::default(), Vec::new());
        Attack {
            player: &mut player,
            player_flags: &mut flags,
            creatures: &mut creatures,
            actors: &mut actors,
            hit_effects: &mut effects,
            random: &mut random,
            attack_cooldown: &mut cooldown,
            weapon_type: 9,
            week_bonus: 0,
            flats: (28, b""),
            played: &mut played,
            cell: 0,
            status: &mut Vec::new(),
            saved: &mut crate::saves::Carried::default(),
            effect: &mut crate::Effect::default(),
            creature_segment: 0,
            interface_stale: &mut false,
            timers: &mut [],
            map: &map,
            palace_jobs: &mut [],
            status_line: &mut crate::Status::default(),
            capture: &mut None,
            broken: &mut None,
            page_there: &mut 0,
        }
        .kill(1, 16);
        let a = &actors[16];
        assert_eq!((a.state, a.x, a.y), (0xC5, 4 * 128 + 20, 23 * 128 + 192));
    }

    #[test]
    fn a_share_rounds_half_away_from_zero() {
        assert_eq!(share(-5), -13, "-12.8");
        assert_eq!(share(5), 13);
        assert_eq!(share(0), 0);
        assert_eq!(share(2), 5, "5.12");
    }
}
