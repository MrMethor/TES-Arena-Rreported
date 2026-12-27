//! The status effects: 16 records of 3Ch at DS:0660 (`status_records`, in the save's block), each a change a record
//! undergoes a step at a time, a game minute at a time (`status_effects_step` ACD.EXE+2EE38), then undoes: an attribute
//! raised by a spell (Orc Strength), health back over time (Troll's Blood), and the poisons, diseases and curses.
//!
//! A record: +0 passes to the next step, +2 how many game minutes the first part lasts, +4 its period; +6 the 8
//! attributes' steps, +0Eh health's, +10h spell points', +12h stamina's. The second part (undoing) from +14h: +14h passes
//! to the next, +16h its mode (FFFFh for ever, FFFDh none, FFFCh stops, else how many), +18h its period; its steps +1Ah
//! on, as the first's. +28h the record it's on (far); +2Ch what the record's 8 attributes were, then health, spell
//! points, stamina; +3Ah its kind (the flag's place in DS:2BE7), +3Bh FFh free, else how many steps. `status_add`
//! +2ECD2 makes one, `status_step` +2EE5A, and `status_apply` +2EF07 steps the record they're on.

use crate::random::Random;
use crate::saves::Carried;
use crate::spell_effects::Target;
use crate::{Arena, Creature};

/// The image's data segment.
const DS: u32 = 0x3BA00;
const RECORDS: usize = 16;
const RECORD: usize = 0x3C;
/// A creature's record, as actors' +12h hold its offset.
const CREATURE: u16 = 1054;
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
/// The floor's cell a status effect's kill writes on (`status_apply`): at A836h in the map's segment.
const STRAY_CELL: usize = (0xA836 - 0x8010) / 2;
/// The diseases' lists of places, and the segment they're in (3276h).
const TEXT_SEGMENT: u32 = 0x32760;
const DISEASE_PLACES: u32 = 0x32760 + 0x78B0;
/// A record's count of each kind (+40Fh) as the port carries it.
const COUNTS: usize = 0x40F;
/// The modes of the second part.
const FOR_EVER: u16 = 0xFFFF;
const NONE: u16 = 0xFFFD;
const STOPS: u16 = 0xFFFC;
const ONGOING: u16 = 0xFFFB;

/// `+2F07B`: a value moved by `by` kept within the limit it moves toward. Whether it reached it.
pub(crate) fn clamp(value: i32, by: i16, limit: u16) -> (u16, bool) {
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
pub(crate) fn scaled(v: i16) -> i16 {
    let p = i32::from(v) * 256;
    let (q, r) = (p / 100, (p % 100).abs());
    let q = q as i16;
    if r >= 0x32 {
        if v >= 0 {
            q.wrapping_add(1)
        } else {
            q.wrapping_sub(1)
        }
    } else {
        q
    }
}

/// What `status_add` (+2ECD2) takes.
pub(crate) struct NewStatus {
    /// AX: the flag.
    pub mask: u16,
    /// BX: the first part's period.
    pub period: u16,
    /// CX: how long it lasts.
    pub lasting: u16,
    /// DX: the second part's period.
    pub second: u16,
    /// BP: its mode.
    pub mode: u16,
}

impl Arena {
    /// `+2F11C`, after a game is read (`saveengn_read`): each record in use (+3Bh not FFh) gets +38h | CCh, and the
    /// segment of the record it is on (+2Ah) is set again: the data segment's for the player's (+28h 1A4h), else the
    /// creatures' (DS:1042) as this run has it.
    pub(crate) fn status_records_loaded(&mut self) {
        let creatures = self.spells.creature_segment;
        for r in self.spells.status.chunks_exact_mut(0x3C) {
            if r[COUNT] == 0xFF {
                continue;
            }
            r[0x38] |= 0xCC;
            let on = u16::from_le_bytes([r[ON], r[ON + 1]]);
            let segment = if on == PLAYER_RECORD { DATA_SEGMENT } else { creatures };
            r[ON + 2..ON + 4].copy_from_slice(&segment.to_le_bytes());
        }
    }

    fn status_word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.spells.status[at], self.spells.status[at + 1]])
    }

    fn status_set(&mut self, at: usize, value: u16) {
        self.spells.status[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// A word a status record's part holds, set.
    pub(crate) fn status_word_set(&mut self, at: usize, value: u16) {
        self.status_set(at, value);
    }

    /// A byte a status record's part holds, set (an attribute's change).
    pub(crate) fn status_byte_set(&mut self, at: usize, value: u8) {
        if let Some(b) = self.spells.status.get_mut(at) {
            *b = value;
        }
    }

    /// `+2F1E7`: a worn item's attribute taken off (`+16A5A`), with the player's flag 10h (its kind 4 on): what each
    /// status record of kind 4 with a step on the attribute kept of it (+2Ch on) lowered by the amount (as 0-255), to
    /// 0 at least and the player's base at least. Every such record, a creature's or a free one too (quirk
    /// `item_off_status_any_record`).
    pub(crate) fn status_kept_lowered(&mut self, attribute: usize, amount: u8) {
        if self.player.record.flags & 0x10 == 0 || attribute >= 8 {
            return;
        }
        let base = self.player.record.base_attributes[attribute];
        let any = rrc_runtime::keeps("item_off_status_any_record");
        for r in self.spells.status.chunks_exact_mut(RECORD) {
            if r[KIND] != 4 || r[6 + attribute] == 0 {
                continue;
            }
            let on = u16::from_le_bytes([r[ON], r[ON + 1]]);
            if !any && (on != PLAYER_RECORD || r[COUNT] == 0xFF) {
                continue;
            }
            let kept = r[KEPT + attribute].saturating_sub(amount);
            r[KEPT + attribute] = kept.max(base);
        }
    }

    /// The record a status record is on, by its far pointer's offset.
    fn status_record(&mut self, at: usize) -> Option<&mut Creature> {
        let on = self.status_word(at + ON);
        if on == PLAYER_RECORD {
            return Some(&mut self.player.record);
        }
        self.creatures.as_mut()?.get_mut(usize::from(on / CREATURE))
    }

    /// `+2F227`: whether a status record of kind 4 already changes this attribute on the player, when the player's
    /// record has flags 10h.
    pub(crate) fn status_refused(&self, attribute: usize) -> bool {
        if self.player.record.flags & 0x10 == 0 {
            return false;
        }
        (0..RECORDS).any(|i| {
            let at = i * RECORD;
            self.spells.status.get(at + KIND) == Some(&4)
                && self
                    .spells
                    .status
                    .get(at + 6 + attribute)
                    .is_some_and(|&b| b != 0)
        })
    }

    /// `status_add` (+2ECD2) on a target, and the interface drawn again. The record's place; none when the flag was on
    /// already (the interface as it was) or for 100h, a flag alone.
    pub(crate) fn status_add(&mut self, target: Target, new: NewStatus) -> Option<usize> {
        let flag_alone = new.mask == 0x100;
        let (record, on, segment) = match target {
            Target::Player => (&mut self.player.record, PLAYER_RECORD, DATA_SEGMENT),
            Target::Enemy(i) => {
                let on = self.actors.get(15 + i)?.data;
                let record = self
                    .creatures
                    .as_mut()?
                    .get_mut(usize::from(on / CREATURE))?;
                (record, on, self.spells.creature_segment)
            }
        };
        let at = status_new(
            &mut self.spells.status,
            &mut self.saved,
            record,
            (on, segment),
            new,
            &mut self.effect,
        );
        if at.is_some() || flag_alone {
            self.interface.stale = true;
        }
        at
    }

    /// `+2EBD4`: a flag off a record, its count one less; the status records on it of the flag's kind (kind 0's: also all
    /// from 0Ah on, the diseases) freed, and then its count 0.
    pub(crate) fn status_cure(&mut self, target: Target, mask: u16) {
        let (on, segment) = match target {
            Target::Player => (PLAYER_RECORD, DATA_SEGMENT),
            Target::Enemy(i) => (self.actors[15 + i].data, self.spells.creature_segment),
        };
        self.spell_target(target).flags &= !mask;
        if mask == 0x100 {
            return;
        }
        let table = rrc_runtime::original::program().bytes(KINDS, KIND_COUNT);
        let kind = table
            .iter()
            .position(|&b| b == mask as u8)
            .unwrap_or(KIND_COUNT - 1);
        if kind < 9 {
            count_add(&mut self.saved, on, kind, 0xFF);
        }
        let mut any = false;
        for i in 0..self.spells.status.len() / RECORD {
            let at = i * RECORD;
            if self.status_word(at + ON) != on || self.status_word(at + ON + 2) != segment {
                continue;
            }
            let held = self.spells.status[at + KIND];
            if (kind == 0 && held >= 0x0A) || usize::from(held) == kind {
                any = true;
                self.status_free(at);
            }
        }
        if any {
            count_set(&mut self.saved, on, kind, 0);
        }
    }

    /// `+2F143` on the player: the disease `number`, and the interface drawn again.
    pub(crate) fn disease_on_player(&mut self, number: u8) {
        let status = &mut self.spells.status;
        if disease_on(
            status,
            &mut self.saved,
            &mut self.player.record,
            &mut self.random,
            number,
            &mut self.effect,
            &self.spells.general,
        )
        .is_some()
        {
            self.interface.stale = true;
        }
    }

    /// `+2F0F6`: a record freed.
    fn status_free(&mut self, at: usize) {
        self.spells.status[at..at + RECORD].fill(0);
        self.spells.status[at + COUNT] = 0xFF;
        self.spells.status[at + KIND] = 0xFF;
        self.interface.stale = true;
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
            // +2F259: a record whose eighth base attribute (+38h) has none of the bits CCh is freed (after an int3, which
            // does nothing), and the record goes on as a free one (quirk `status_check_bits`).
            if rrc_runtime::keeps("status_check_bits")
                && self
                    .status_record(at)
                    .is_some_and(|r| r.base_attributes[7] & 0xCC == 0)
            {
                self.status_free(at);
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
            // A death leaves SI FFFFh (+2F0E2): the test reads DS:0001, not 0, and goes no further.
            if self.status_apply(at, at, false).is_none() || self.status_word(at + LEFT) != 0 {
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
        let on = self.status_word(at + ON);
        if let Some(r) = self.status_record(at) {
            r.flags &= !u16::from(mask);
        }
        count_add(&mut self.saved, on, kind, 0xFF);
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
        // A death leaves SI FFFFh: DS:0015 isn't 0, and nothing's freed by this.
        let Some(same) = self.status_apply(at, at + SECOND, true) else {
            return;
        };
        if same || self.status_word(at + MODE) == 0 {
            self.status_free(at);
        }
    }

    /// `status_apply` (+2EF07): the steps at `part` on the record it's on. `undoing` (DS:A838): toward what it was
    /// (+2Ch), else toward 0 or the most. Whether every value that moved has reached its limit; none on a death.
    fn status_apply(&mut self, at: usize, part: usize, undoing: bool) -> Option<bool> {
        let on = self.status_word(at + ON);
        let steps: Vec<i16> = (0..8)
            .map(|i| scaled(i16::from(self.spells.status[part + 6 + i] as i8)))
            .collect();
        let kept: Vec<u16> = (0..8)
            .map(|i| u16::from(self.spells.status[at + KEPT + i]))
            .collect();
        let (magic_by, stamina_by, hp_by) = (
            self.status_word(part + 0x10) as i16,
            self.status_word(part + 0x12) as i16,
            self.status_word(part + 0x0E) as i16,
        );
        let Some(r) = self.status_record(at) else {
            return Some(true);
        };
        let (mut moved, mut reached) = (0u16, 0u16);
        for i in 0..8 {
            let by = steps[i];
            if by == 0 {
                continue;
            }
            let limit = if undoing {
                kept[i]
            } else if by > 0 {
                0xFF
            } else {
                0
            };
            let value = i32::from(r.attributes[i]) + i32::from(by);
            let (value, at_limit) = clamp(value, by, limit);
            moved += 1;
            reached += u16::from(at_limit);
            r.attributes[i] = value as u8;
        }
        crate::items::derive(r);
        // +26C29, in the record's own segment (see below).
        if on == PLAYER_RECORD {
            self.player_levels();
        } else {
            let at = usize::from(on / CREATURE);
            if let Some(c) = self.creatures.as_mut().and_then(|c| c.get_mut(at)) {
                creature_levels_after(&mut self.saved.enemies, &self.spells.levels_read, at, c);
            }
        }
        let Some(r) = self.status_record(at) else {
            return Some(true);
        };
        // Spell points, then stamina, then health.
        if magic_by != 0 {
            let limit = if magic_by < 0 { 0 } else { r.max_magic };
            let (value, at_limit) =
                clamp(i32::from(r.magic) + i32::from(magic_by), magic_by, limit);
            r.magic = value;
            moved += 1;
            reached += u16::from(at_limit);
        }
        // +2EF81: its sign and its nothing by the low word of 64 times it (a step of 512 on, a disease's past the table).
        let wide = i32::from(stamina_by) << 6;
        if wide as i16 != 0 {
            let limit = if (wide as i16) < 0 {
                0
            } else {
                (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6
            };
            let (value, at_limit) = clamp(i32::from(r.stamina) + wide, wide as i16, limit);
            r.stamina = value;
            moved += 1;
            reached += u16::from(at_limit);
        }
        if hp_by != 0 {
            // +2EFC5: a harm on a record with a shield goes through it first (`+2A93F`, a spell's harm's); the step goes
            // on with what is left, none included, which moves nothing (`+2F07B` with 0).
            let hp_by = if hp_by < 0 && r.shield != 0 { crate::spell_effects::shielded(r, hp_by) } else { hp_by };
            if r.flags & 0x80 != 0 && r.flags & 0x4000 == 0 {
                // +2F01B (a creature's record with flags 80h, its own spell's): a harm lowers its most too; its health
                // moved, kept at its most when raised (signed), neither counted as moved nor reached (no `+2F07B`);
                // then `+2F0E8` (+2B0B0), whose death ends the step.
                if hp_by < 0 {
                    r.max_hp = r.max_hp.wrapping_add(hp_by as u16);
                }
                r.hp = r.hp.wrapping_add(hp_by as u16);
                if hp_by >= 0 && (r.hp as i16) > (r.max_hp as i16) {
                    r.hp = r.max_hp;
                }
                if let Some(enemy) = self.actors.get(15..).and_then(|a| a.iter().position(|a| a.data == on))
                    && self.creature_harmed(enemy)
                {
                    return None;
                }
            } else {
                let limit = if hp_by < 0 { 0 } else { r.max_hp };
                let (value, at_limit) =
                    clamp(i32::from(r.hp as i16) + i32::from(hp_by), hp_by, limit);
                r.hp = value;
                if hp_by != 0 {
                    moved += 1;
                    reached += u16::from(at_limit);
                }
                // +2F0A6: health at 0 is a death (+2F0C9: the player's, or +2F0E8); a creature's is `+2F0E8` (+2B0B0) anyway.
                let (hp, flags) = (r.hp, r.flags);
                if flags & 0x4000 != 0 && hp == 0 {
                    // +2F0D7: the player's death (+26B14; the records on the player let go, this one too); then
                    // BP into DS:A836, a scratch its users write before they read (changes nothing).
                    self.player_dies();
                } else if flags & 0x4000 == 0 && (hp == 0 || flags & 0x1000 != 0) {
                    if let Some(enemy) = self
                        .actors
                        .get(15..)
                        .and_then(|a| a.iter().position(|a| a.data == on))
                    {
                        self.creature_harmed(enemy);
                    }
                }
                if hp == 0 {
                    // +2F0DC writes BP (how many values moved, for the test after) through FS: a creature's kill leaves
                    // it the level's map (+02858), so at A836h in it: past the map, a cell of the floor's layer (quirk
                    // `status_kill_stray_cell`).
                    if flags & 0x1000 != 0
                        && rrc_runtime::keeps("status_kill_stray_cell")
                        && let Some(cell) = self.floor.as_mut().and_then(|f| f.get_mut(STRAY_CELL))
                    {
                        *cell = moved;
                    }
                    return None;
                }
            }
        }
        Some(moved == reached)
    }
}

/// The carried count of a kind (+40Fh) on the record at `on`.
fn count_add(saved: &mut Carried, on: u16, kind: usize, by: u8) {
    if on == PLAYER_RECORD {
        let at = 0x01A4 + COUNTS + kind;
        let count = saved.engine_byte(at).wrapping_add(by);
        saved.set_engine_byte(at, count);
    } else if let Some(b) = saved.enemies.get_mut(usize::from(on) + COUNTS + kind) {
        *b = b.wrapping_add(by);
    }
}

/// The carried count of a kind (+40Fh) on the record at `on`, set.
fn count_set(saved: &mut Carried, on: u16, kind: usize, value: u8) {
    if on == PLAYER_RECORD {
        saved.set_engine_byte(0x01A4 + COUNTS + kind, value);
    } else if let Some(b) = saved.enemies.get_mut(usize::from(on) + COUNTS + kind) {
        *b = value;
    }
}

/// `status_add` (+2ECD2) with its `+2ED80`: the flag on the record (kept in its own count); a free record: 1 to its first
/// step, its part's numbers, what the record is now. `+2EDD2`'s message (DS:1405) is `Arena::effect_text`'s; DS:0D39's bit
/// 80h is the caller's. The record's place; none when the flag was on already, or for 100h (the flag alone).
pub(crate) fn status_new(
    status: &mut Vec<u8>,
    saved: &mut Carried,
    r: &mut Creature,
    (on, segment): (u16, u16),
    new: NewStatus,
    effect: &mut crate::Effect,
) -> Option<usize> {
    let NewStatus {
        mask,
        period,
        lasting,
        second,
        mode,
    } = new;
    status.resize(RECORDS * RECORD, 0);
    if !matches!(mask, 0 | 0x100 | 0x20 | 0x10) && r.flags & mask != 0 {
        return None;
    }
    r.flags |= mask;
    // +2ECF8: 100h the flag alone, no record, count or message.
    if mask == 0x100 {
        return None;
    }
    // +2EDC3: the flag's place in DS:2BE7 (+40Fh's count of it below 9 kept with the carried record).
    let table = rrc_runtime::original::program().bytes(KINDS, KIND_COUNT);
    let kind = table
        .iter()
        .position(|&b| b == mask as u8)
        .unwrap_or(KIND_COUNT - 1);
    let kind = kind.min(9);
    if kind < 9 {
        count_add(saved, on, kind, 1);
    }
    let free = (0..RECORDS)
        .find(|i| status[i * RECORD + COUNT] == 0xFF)
        .unwrap_or(RECORDS - 1);
    let at = free * RECORD;
    let mut set = |place: usize, value: u16| {
        status[at + place..at + place + 2].copy_from_slice(&value.to_le_bytes())
    };
    set(STEP, 1);
    set(LEFT, lasting.max(1));
    set(PERIOD, period);
    set(SECOND, 1);
    set(MODE, mode);
    set(SECOND_PERIOD, second);
    set(ON, on);
    set(ON + 2, segment);
    set(KEPT + 8, r.hp);
    set(KEPT + 10, r.magic);
    set(KEPT + 12, r.stamina);
    status[at + KIND] = kind as u8;
    status[at + COUNT] = 0;
    status[at + KEPT..at + KEPT + 8].copy_from_slice(&r.attributes);
    effect_text(effect, status[at + KIND], r, on == PLAYER_RECORD);
    Some(at)
}

/// `+2EDD2` (status_add's, after `+2ED80`): the effect's text (`effect_text`, DS:1405): its kind's name (3276:4830, by
/// the record's +3Ah: 9 none, from 10 the first's) after "You are %s." (3276:481A) for the player, or after the
/// creature's name in "%s is %s." (3276:4826) for a creature (`+26EA5`: by its +4 in 3276:465D's with flags 1000h,
/// else its class's); sprintf's text and NUL over the 35 bytes, the rest as it was; `effect_text_timer` 15.
fn effect_text(effect: &mut crate::Effect, kind: u8, r: &Creature, player: bool) {
    const TEXTS: u32 = 0x32760;
    let kind = match usize::from(kind) {
        9 => return,
        k if k >= 10 => 0,
        k => k,
    };
    let name = crate::creation::nth_text(TEXTS + 0x4830, kind);
    let text = if player {
        crate::creation::format_texts(&crate::choice::text(TEXTS + 0x481A), &[name])
    } else {
        let who = if r.flags & 0x1000 != 0 {
            crate::creation::nth_text(TEXTS + 0x465D, usize::from(r.race))
        } else {
            crate::creation::nth_text(DS + 0x2A62, usize::from(r.class & 0x1F))
        };
        crate::creation::format_texts(&crate::choice::text(TEXTS + 0x4826), &[who, name])
    };
    if text.len() >= 35 {
        crate::unported("an effect's text past its 35 bytes (+2EE26)");
    }
    effect.text.resize(35, 0);
    for (place, &b) in effect.text.iter_mut().zip(text.iter().chain(std::iter::once(&0))) {
        *place = b;
    }
    effect.timer = 0x0F;
}

/// `+2EC54`: the records on the creature at `on` let go. Whether there were any.
pub(crate) fn status_release(status: &mut [u8], on: u16) -> bool {
    release(status, |held, segment| held == on && segment != 0 && segment != DATA_SEGMENT)
}

/// `+2EC54` with DS:01A4 (the player's death, `+26B14`): the records on the player let go. Whether there were any.
pub(crate) fn status_release_player(status: &mut [u8]) -> bool {
    release(status, |held, segment| held == PLAYER_RECORD && segment == DATA_SEGMENT)
}

/// `+2EC54`'s loop: each record whose +28h far pointer `on` takes let go (`status_free`).
fn release(status: &mut [u8], on: impl Fn(u16, u16) -> bool) -> bool {
    let mut any = false;
    for record in status.chunks_exact_mut(RECORD) {
        let held = u16::from_le_bytes([record[ON], record[ON + 1]]);
        let segment = u16::from_le_bytes([record[ON + 2], record[ON + 3]]);
        if on(held, segment) {
            record.fill(0);
            record[COUNT] = 0xFF;
            record[KIND] = 0xFF;
            any = true;
        }
    }
    any
}

/// `+2F143` on the player: a disease: `+2F167`'s numbers: for the 3 at DS:8BE8, 3 to 17 turns of 5A0h minutes and no
/// second part; the rest go on (FFFBh) a step each 5A0h minutes. Its number is the record's kind; `+2F1B7`: its steps,
/// at the places its list holds (3276:78B0, by the number less 0Ah, FFh-ended), each a roll between the numbers at
/// DS:8BBC, negated. The number past the diseases' (4Fh, quirk `disease_table_overrun`) has its list at 3276:0, in the
/// `general` spells' records (SPELLSG's).
pub(crate) fn disease_on(
    status: &mut Vec<u8>,
    saved: &mut Carried,
    r: &mut Creature,
    random: &mut Random,
    number: u8,
    effect: &mut crate::Effect,
    general: &[u8],
) -> Option<usize> {
    let program = rrc_runtime::original::program();
    let (lasting, mode) = if program.bytes(DS + 0x8BE8, 3).contains(&number) {
        (random.range(3, 0x12).wrapping_mul(0x5A0), NONE)
    } else {
        (0x5A0, ONGOING)
    };
    let new = NewStatus {
        mask: 1,
        period: 0x5A0,
        lasting,
        second: 1,
        mode,
    };
    let at = status_new(status, saved, r, (PLAYER_RECORD, DATA_SEGMENT), new, effect)?;
    status[at + KIND] = number;
    let row = 2 * u32::from(number.wrapping_sub(0x0A));
    let list = program.bytes(DISEASE_PLACES + row, 2);
    let mut list = TEXT_SEGMENT + u32::from(u16::from_le_bytes([list[0], list[1]]));
    let numbers = program.bytes(DS + 0x8BBC + row, 2);
    loop {
        let spells = general.get((list - TEXT_SEGMENT) as usize).copied();
        let place = spells.unwrap_or_else(|| program.bytes(list, 1)[0]);
        if place == 0xFF {
            return Some(at);
        }
        let step = random
            .range(u16::from(numbers[0]), u16::from(numbers[1]))
            .wrapping_neg();
        let place = at + 6 + usize::from(place);
        if place < at + 6 + 8 {
            status[place] = step as u8;
        } else {
            status[place..place + 2].copy_from_slice(&step.to_le_bytes());
        }
        list += 1;
    }
}

/// `+26C29`: which of the tables' rows a record's level and class take: by the level's band (a band each 3 levels, of 7) and
/// the class's group (flags 1000h the first; a sixth band on past class 6, another past 0Ch). Its tables are at offsets
/// 47D2h, 47EAh and 4802h **in DS as it finds it, the record's own segment**: the program's tables are at 3276:47D2, so
/// the player's come from the data segment and a creature's from what follows its records in memory (quirk
/// `creature_levels_from_memory`).
fn levels_row(r: &Creature) -> usize {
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
    /// +60h, +61h and +63h carried with the record, +62h `resistance`, +64h `magic_defence_low`.
    pub(crate) fn player_levels(&mut self) {
        let row = levels_row(&self.player.record);
        // The data segment has variables there: rows 11 to 14 the climate's place (DS:47DD), 15 the province shown.
        let kept = rrc_runtime::keeps("player_levels_from_variables");
        let segment = if kept { DS } else { TEXT_SEGMENT };
        let table = |at: u32| rrc_runtime::original::program().bytes(segment + at + row as u32, 1)[0];
        let place = |i: usize| self.climate_place.get(i / 2).map_or(0, |v| v.to_le_bytes()[i % 2]);
        let a = match row {
            0xB..=0xE if kept => place(row - 0xB),
            0xF if kept => self.province_shown,
            _ => table(0x47D2),
        };
        let (b, c) = (table(0x47EA), table(0x4802));
        for (at, value) in [(0x60, a), (0x61, a), (0x63, a)] {
            self.saved.set_engine_byte(0x01A4 + at, value);
        }
        self.player.record.magic_defence_low = c;
        self.player.record.resistance = if self.player.record.class == 0x0F {
            0
        } else {
            b
        };
    }

    /// An element's chance of a record (+60h on, by the element): `resistance` the third, `magic_defence_low` the
    /// fifth.
    pub(crate) fn element_chance(&self, target: Target, element: usize) -> u8 {
        match target {
            Target::Player => {
                if element == 2 {
                    return self.player.record.resistance;
                }
                if element == 4 {
                    return self.player.record.magic_defence_low;
                }
                self.saved.engine_byte(0x01A4 + 0x60 + element)
            }
            Target::Enemy(i) => {
                let record = usize::from(self.actors[15 + i].data / CREATURE);
                if element == 2 || element == 4 {
                    return self
                        .creatures
                        .as_deref()
                        .and_then(|c| c.get(record))
                        .map_or(0, |c| if element == 2 { c.resistance } else { c.magic_defence_low });
                }
                self.saved
                    .enemies
                    .get(record * 1054 + 0x60 + element) .copied() .unwrap_or_else(|| {
 crate::unported("a resistance past the enemies' records: the original reads on (status effects)");
 0
 })
            }
        }
    }
}

/// `+26C29` on a creature after `record_derive` (+14F5D), as `status_apply` has them: all five from what memory holds
/// after the creatures' records (+62h the table at 24 on, +64h at 48 on; +62h 0 for class 0Fh): +62h `resistance`,
/// +64h `magic_defence_low`, the rest carried.
fn creature_levels_after(carried: &mut [u8], read: &LevelsRead, record: usize, c: &mut Creature) {
    let row = levels_row(c);
    let table = read.table(record);
    let (a, b, third) = (
        level_byte(table, row),
        level_byte(table, row + 24),
        level_byte(table, row + 48),
    );
    let at = record * 1054;
    if let Some(bytes) = carried.get_mut(at + 0x60..at + 0x64) {
        bytes[0] = a;
        bytes[1] = a;
        bytes[3] = a;
    }
    c.magic_defence_low = third;
    c.resistance = if c.class == 0x0F { 0 } else { b };
}

/// What `+26C29` found at DS:47D2 (72 bytes), at each of its runs in a pass: hook `creature_levels_read`'s memory, with the
/// record (SI) it ran on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LevelsRead {
    pub reads: Vec<(u16, Vec<u8>)>,
    pub next: std::cell::Cell<usize>,
}

impl LevelsRead {
    pub fn of(inputs: &rrc_runtime::Inputs) -> LevelsRead {
        let calls = inputs.calls("creature_levels_read");
        LevelsRead {
            reads: calls.iter().map(|c| (c.get("si") as u16, c.memory().to_vec())).collect(),
            next: std::cell::Cell::default(),
        }
    }

    /// The next run's on a creature's record; none given, nothing.
    fn table(&self, record: usize) -> &[u8] {
        let from = self.next.get();
        let of = |r: &(u16, Vec<u8>)| usize::from(r.0) == record * usize::from(CREATURE);
        let Some(i) = self.reads.iter().skip(from).position(of) else { return &[] };
        self.next.set(from + i + 1);
        &self.reads[from + i].1
    }
}

/// A byte of what `+26C29` finds in a creature's segment: the draw buffer's pixels, which the port's logic doesn't have
/// (hook `creature_levels_read`). A port playing on its own has none given, and takes the tables the code means, the
/// program's at 3276:47D2.
fn level_byte(table: &[u8], at: usize) -> u8 {
    let memory = if rrc_runtime::keeps("creature_levels_from_memory") {
        table.get(at).copied()
    } else {
        None
    };
    memory.unwrap_or_else(|| {
        rrc_runtime::original::program().bytes(TEXT_SEGMENT + 0x47D2 + at as u32, 1)[0]
    })
}

/// `+150DF`'s `+26C29` on a creature made: +60h, +61h, +63h from what memory holds after the creatures' records
/// ([`level_byte`]); `record_derive` then overwrites +62h and +64h (`magic_defence_low`, +43h's low byte: the third
/// attribute's).
pub(crate) fn creature_levels(carried: &mut [u8], read: &LevelsRead, record: usize, c: &Creature) {
    let a = level_byte(read.table(record), levels_row(c));
    let at = record * 1054;
    if let Some(bytes) = carried.get_mut(at + 0x60..at + 0x64) {
        bytes[0] = a;
        bytes[1] = a;
        bytes[3] = a;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_stops_at_its_limit_going_either_way() {
        assert_eq!(clamp(120, 10, 0xFF), (120, false));
        assert_eq!(clamp(300, 10, 0xFF), (0xFF, true));
        assert_eq!(clamp(-3, -10, 0), (0, true));
        // Toward a base value it can only go back to it: a leech moves nothing off the base.
        assert_eq!(clamp(41, -26, 51), (51, true));
        assert_eq!(clamp(167, 26, 141), (141, true));
    }

    #[test]
    fn a_step_scales_as_the_original_rounds_it() {
        assert_eq!(scaled(0), 0);
        assert_eq!(scaled(100), 256);
        assert_eq!(scaled(-10), -26);
        assert_eq!(scaled(10), 26);
    }

    #[test]
    fn a_creature_s_records_let_go_but_not_a_free_one_or_the_player_s() {
        let mut status = vec![0u8; RECORDS * RECORD];
        let on = |status: &mut [u8], i: usize, record: u16, segment: u16| {
            let at = i * RECORD + ON;
            status[at..at + 2].copy_from_slice(&record.to_le_bytes());
            status[at + 2..at + 4].copy_from_slice(&segment.to_le_bytes());
        };
        on(&mut status, 0, 1054 * 2, 0x4E6B);
        on(&mut status, 1, PLAYER_RECORD, DATA_SEGMENT);
        on(&mut status, 2, 0, 0);
        assert!(status_release(&mut status, 1054 * 2));
        assert_eq!(status[COUNT], 0xFF, "the creature's");
        assert_ne!(status[RECORD + COUNT], 0xFF, "the player's");
        assert!(
            !status_release(&mut status, 0),
            "offset 0 and no segment is a free record"
        );
    }
}
