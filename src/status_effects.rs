//! The status effects: 16 records of 3Ch at DS:0660 (`status_records`, in the save's block), each a change a record
//! undergoes a step at a time, a game minute at a time (`status_effects_step` ACD.EXE+2EE38), then undoes: an attribute
//! raised by a spell (Orc Strength), health back over time (Troll's Blood), and the poisons and diseases.
//!
//! A record: +0 passes to the next step, +2 how many game minutes the first part lasts, +4 its period; +6 the 8
//! attributes' steps, +0Eh health's, +10h spell points', +12h stamina's. The second part (undoing) from +14h: +14h passes
//! to the next, +16h its mode (FFFFh for ever, FFFDh none, FFFCh stops, else how many), +18h its period; its steps +1Ah
//! on, as the first's. +28h the record it's on (far); +2Ch what the record's 8 attributes were, then health, spell
//! points, stamina; +3Ah its kind (the flag's place in DS:2BE7), +3Bh FFh free, else how many steps. `status_add`
//! +2ECD2 makes one, `status_step` +2EE5A, and `status_apply` +2EF07 steps the record they're on.

use crate::spell_effects::Target;
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
const RECORDS: usize = 16;
const RECORD: usize = 0x3C;
/// The flags (a record's +40Dh) by kind (DS:2BE7).
const KINDS: u32 = DS + 0x2BE7;
const KIND_COUNT: usize = 11;
/// A record's places.
const STEP: usize = 0;
const LEFT: usize = 2;
const PERIOD: usize = 4;
const SECOND: usize = 0x14;
const MODE: usize = 0x16;
const SECOND_PERIOD: usize = 0x18;
const ON: usize = 0x28;
const KEPT: usize = 0x2C;
const KIND: usize = 0x3A;
const COUNT: usize = 0x3B;
/// The far pointer's offset of the player's record, and the data segment as it runs.
const PLAYER_RECORD: u16 = 0x01A4;
const DATA_SEGMENT: u16 = 0x3BA0 + 0x118;
/// The modes of the second part.
const FOR_EVER: u16 = 0xFFFF;
const NONE: u16 = 0xFFFD;
const STOPS: u16 = 0xFFFC;
const ONGOING: u16 = 0xFFFB;

/// `+2F07B`: a value moved by `by` kept within the limit it moves toward. Whether it reached it; moved at all.
fn clamp(value: i32, by: i16, limit: u16) -> (u16, bool) {
    let limit32 = i32::from(limit);
    if by > 0 && value as u32 >= limit32 as u32 {
        return (limit, true);
    }
    if by < 0 && (value < 0 || (value as u16) <= limit) {
        return (limit, true);
    }
    (value as u16, false)
}

/// `+17474`: a step's number as 256ths of 100: x 256 / 100, rounded away from 0 from a half.
fn scaled(v: i16) -> i16 {
    let p = i32::from(v) * 256;
    let (q, r) = (p / 100, (p % 100).abs());
    let q = q as i16;
    if r >= 0x32 {
        if v >= 0 { q.wrapping_add(1) } else { q.wrapping_sub(1) }
    } else {
        q
    }
}

impl Arena {
    fn status_word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.spells.status[at], self.spells.status[at + 1]])
    }

    fn status_set(&mut self, at: usize, value: u16) {
        self.spells.status[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// The record a status record is on, by its far pointer: the player's is all this port's spells reach.
    fn status_on_player(&self, record: usize) -> bool {
        self.status_word(record + ON) == PLAYER_RECORD
    }

    /// `+2F227`: whether a status record of kind 4 already changes this attribute (`attribute`) on the player, when
    /// `player_flags`' record has 10h.
    pub(crate) fn status_refused(&self, attribute: usize) -> bool {
        if self.player.record.flags & 0x10 == 0 {
            return false;
        }
        (0..RECORDS).any(|i| {
            let at = i * RECORD;
            self.spells.status.get(at + KIND) == Some(&4)
                && self.spells.status.get(at + 6 + attribute).is_some_and(|&b| b != 0)
        })
    }

    /// `status_add` (+2ECD2) with its `+2ED80`: the flag on the record (kept in its own count); a free record: 1 to its
    /// first step, its part's numbers, what the record is now. `+2EDD2`'s message (DS:1405) is the presentation's; the
    /// interface drawn again. The record's place; none when the flag was on already.
    pub(crate) fn status_add(
        &mut self,
        target: Target,
        (mask, period, lasting, second, mode): (u16, u16, u16, u16, u16),
    ) -> Option<usize> {
        if target != Target::Player {
            unported("a status effect on an enemy (ACD.EXE+2ECD2)");
            return None;
        }
        self.spells.status.resize(RECORDS * RECORD, 0);
        if !matches!(mask, 0 | 0x100 | 0x20 | 0x10) && self.player.record.flags & mask != 0 {
            return None;
        }
        self.player.record.flags |= mask;
        // +2EDC3: the flag's place in DS:2BE7 (+40Fh's count of it below 9 kept with the carried record).
        let table = rrc_runtime::original::program().bytes(KINDS, KIND_COUNT);
        let kind = table.iter().position(|&b| b == mask as u8).unwrap_or(KIND_COUNT - 1);
        let kind = kind.min(9);
        if kind < 9 {
            let at = 0x01A4 + 0x40F + kind;
            let count = self.saved.engine_byte(at).wrapping_add(1);
            self.saved.set_engine_byte(at, count);
        }
        let free = (0..RECORDS)
            .find(|i| self.spells.status[i * RECORD + COUNT] == 0xFF)
            .unwrap_or(RECORDS - 1);
        let at = free * RECORD;
        self.spells.status[at + KIND] = kind as u8;
        self.status_set(at + STEP, 1);
        self.status_set(at + LEFT, lasting.max(1));
        self.status_set(at + PERIOD, period);
        self.status_set(at + SECOND, 1);
        self.status_set(at + MODE, mode);
        self.status_set(at + SECOND_PERIOD, second);
        self.status_set(at + ON, PLAYER_RECORD);
        self.status_set(at + ON + 2, DATA_SEGMENT);
        self.spells.status[at + COUNT] = 0;
        let r = &self.player.record;
        let attributes = r.attributes;
        let (hp, magic, stamina) = (r.hp, r.magic, r.stamina);
        self.spells.status[at + KEPT..at + KEPT + 8].copy_from_slice(&attributes);
        self.status_set(at + KEPT + 8, hp);
        self.status_set(at + KEPT + 10, magic);
        self.status_set(at + KEPT + 12, stamina);
        self.interface_stale = true;
        Some(at)
    }

    /// A step's number of a status record: `+2F0F6` frees one.
    fn status_free(&mut self, at: usize) {
        self.spells.status[at..at + RECORD].fill(0);
        self.spells.status[at + COUNT] = 0xFF;
        self.spells.status[at + KIND] = 0xFF;
        self.interface_stale = true;
    }

    /// `status_effects_step` (+2EE38): each game minute.
    pub(crate) fn status_effects_step(&mut self) {
        if self.spells.status.len() < RECORDS * RECORD {
            return;
        }
        for i in 0..RECORDS {
            let at = i * RECORD;
            if self.spells.status[at + COUNT] == 0xFF {
                continue;
            }
            if !self.status_on_player(at) {
                unported("a status effect on an enemy, stepped (ACD.EXE+2EE5A)");
                continue;
            }
            if self.status_word(at + LEFT) != 0 {
                self.status_first(at);
            } else {
                self.status_second(at);
            }
        }
    }

    /// `+2EE74`: the first part: as it lasts (but in mode FFFBh), a step each period; its end takes the flag off
    /// (`+2EC84`, but in mode FFFCh).
    fn status_first(&mut self, at: usize) {
        let mode = self.status_word(at + MODE);
        let mut ended = false;
        if mode != ONGOING {
            let left = self.status_word(at + LEFT).wrapping_sub(1);
            self.status_set(at + LEFT, left);
            ended = left == 0;
        }
        if !ended {
            let step = self.status_word(at + STEP).wrapping_sub(1);
            self.status_set(at + STEP, step);
            if step != 0 {
                return;
            }
            let period = self.status_word(at + PERIOD);
            self.status_set(at + STEP, period);
            self.status_count(at);
            let _ = self.status_apply(at, at, false);
            if self.status_word(at + LEFT) != 0 {
                return;
            }
        }
        if mode != STOPS {
            self.status_flag_off(at);
        }
    }

    /// `+2EC84`: the record's flag by its kind off, its count one less.
    fn status_flag_off(&mut self, at: usize) {
        let kind = usize::from(self.spells.status[at + KIND]);
        if kind == 9 {
            return;
        }
        let kind = if kind < 0x0A { kind } else { 0 };
        let mask = rrc_runtime::original::program().bytes(KINDS + kind as u32, 1)[0];
        self.player.record.flags &= !u16::from(mask);
        let count = 0x01A4 + 0x40F + kind;
        let left = self.saved.engine_byte(count).wrapping_sub(1);
        self.saved.set_engine_byte(count, left);
    }

    /// +3Bh, one more, past FEh 0.
    fn status_count(&mut self, at: usize) {
        let count = self.spells.status[at + COUNT].wrapping_add(1);
        self.spells.status[at + COUNT] = if count == 0xFF { 0 } else { count };
    }

    /// `+2EEB4`: the second part: by its mode, a step each period; freed when its steps change nothing more or its
    /// count ends.
    fn status_second(&mut self, at: usize) {
        let mode = self.status_word(at + MODE);
        if mode == STOPS {
            return;
        }
        if mode == NONE {
            self.status_free(at);
            return;
        }
        if mode != FOR_EVER {
            self.status_set(at + MODE, mode.wrapping_sub(1));
            let step = self.status_word(at + SECOND).wrapping_sub(1);
            self.status_set(at + SECOND, step);
            if step != 0 {
                return;
            }
        }
        let period = self.status_word(at + SECOND_PERIOD);
        self.status_set(at + SECOND, period);
        self.status_count(at);
        let same = self.status_apply(at, at + SECOND, true);
        if same || self.status_word(at + MODE) == 0 {
            self.status_free(at);
        }
    }

    /// `status_apply` (+2EF07): the steps at `part` on the player's record. `undoing` (DS:A838): toward what it was
    /// (+2Ch), else toward 0 or the most. Whether every value that moved has reached its limit.
    fn status_apply(&mut self, at: usize, part: usize, undoing: bool) -> bool {
        let (mut moved, mut reached) = (0u16, 0u16);
        for i in 0..8 {
            let by = scaled(i16::from(self.spells.status[part + 6 + i] as i8));
            if by == 0 {
                continue;
            }
            let limit = if undoing {
                u16::from(self.spells.status[at + KEPT + i])
            } else if by > 0 {
                0xFF
            } else {
                0
            };
            let value = i32::from(self.player.record.attributes[i]) + i32::from(by);
            let (value, at_limit) = clamp(value, by, limit);
            moved += 1;
            reached += u16::from(at_limit);
            self.player.record.attributes[i] = value as u8;
        }
        crate::items::derive(&mut self.player.record);
        self.player_levels();
        // Spell points, then stamina, then health.
        let by = self.status_word(part + 0x10) as i16;
        if by != 0 {
            let r = &mut self.player.record;
            let limit = if by < 0 { 0 } else { r.max_magic };
            let (value, at_limit) = clamp(i32::from(r.magic) + i32::from(by), by, limit);
            r.magic = value;
            moved += 1;
            reached += u16::from(at_limit);
        }
        let by = self.status_word(part + 0x12) as i16;
        if by != 0 {
            let r = &mut self.player.record;
            let wide = i32::from(by) << 6;
            let limit = if by < 0 { 0 } else { (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6 };
            let (value, at_limit) = clamp(i32::from(r.stamina) + wide, wide as i16, limit);
            r.stamina = value;
            moved += 1;
            reached += u16::from(at_limit);
        }
        let by = self.status_word(part + 0x0E) as i16;
        if by != 0 {
            let r = &mut self.player.record;
            if by < 0 && r.shield != 0 {
                unported("a status effect's harm on a shield (ACD.EXE+2A93F)");
            }
            if r.flags & 0x80 != 0 && r.flags & 0x4000 == 0 {
                unported("a status effect's health on flags 80h (ACD.EXE+2F01B)");
            } else {
                let limit = if by < 0 { 0 } else { r.max_hp };
                let (value, at_limit) = clamp(i32::from(r.hp as i16) + i32::from(by), by, limit);
                r.hp = value;
                moved += 1;
                reached += u16::from(at_limit);
                if r.hp == 0 {
                    unported("death by a status effect (ACD.EXE+2F0C9)");
                }
            }
        }
        moved == reached
    }
}

/// `+26C29`: which of the tables' rows a record's level and class take: by the level's band (a band each 3 levels, of 7) and
/// the class's group (flags 1000h the first; a sixth band on past class 6, another past 0Ch). Its tables are at offsets
/// 47D2h, 47EAh and 4802h **in DS as it finds it, the record's own segment**: the program's tables are at 3276:47D2, so
/// the player's come from the data segment and a creature's from what follows its records in memory: a bug.
fn levels_row(r: &crate::Creature) -> usize {
    let mut group = u32::from(r.class & 0x1F);
    if r.flags & 0x1000 != 0 {
        group = 0;
    }
    let (mut level, mut band) = (0u8, 0usize);
    while band < 7 && r.level > level {
        level = level.wrapping_add(3);
        band += 1;
    }
    if group > 6 {
        band += 6;
        if group > 0x0C {
            band += 6;
        }
    }
    band
}

impl Arena {
    /// `+26C29` on the player: +60h, +61h, +63h the first table's, +62h the second's (0 for class 0Fh), +64h the third's;
    /// all but `resistance` carried with the record.
    pub(crate) fn player_levels(&mut self) {
        let row = levels_row(&self.player.record);
        let table = |at: u32| rrc_runtime::original::program().bytes(DS + at + row as u32, 1)[0];
        let (a, b, c) = (table(0x47D2), table(0x47EA), table(0x4802));
        for (at, value) in [(0x60, a), (0x61, a), (0x63, a), (0x64, c)] {
            self.saved.set_engine_byte(0x01A4 + at, value);
        }
        self.player.record.resistance = if self.player.record.class == 0x0F { 0 } else { b };
    }

    /// An element's chance of a record (+60h on, by the element): `resistance` the third.
    pub(crate) fn element_chance(&self, target: crate::spell_effects::Target, element: usize) -> u8 {
        match target {
            crate::spell_effects::Target::Player => {
                if element == 2 {
                    return self.player.record.resistance;
                }
                self.saved.engine_byte(0x01A4 + 0x60 + element)
            }
            crate::spell_effects::Target::Enemy(i) => {
                let record = usize::from(self.actors[15 + i].data / 1054);
                if element == 2 {
                    return self.creatures.as_deref().and_then(|c| c.get(record)).map_or(0, |c| c.resistance);
                }
                self.saved.enemies.get(record * 1054 + 0x60 + element).copied().unwrap_or(0)
            }
        }
    }
}

/// `+150DF`'s `+26C29` on a creature made: +60h, +61h, +63h from what memory holds after the creatures' records
/// (`creature_table`, carried from the original where a comparison starts: from power-on the port doesn't have it);
/// `record_derive` then overwrites +62h and +64h (+64h, +43h's low byte: the third attribute's).
pub(crate) fn creature_levels(carried: &mut [u8], table: &[u8], record: usize, c: &crate::Creature) {
    let row = levels_row(c);
    let a = table.get(row).copied();
    if a.is_none() {
        unported("a creature's elements from the memory after the records (ACD.EXE+26C5D), from power-on");
    }
    let a = a.unwrap_or(0);
    let low = (0x80 - i16::from(c.attributes[2])) as u8;
    let at = record * 1054;
    if let Some(bytes) = carried.get_mut(at + 0x60..at + 0x65) {
        bytes[0] = a;
        bytes[1] = a;
        bytes[3] = a;
        bytes[4] = low;
    }
}
