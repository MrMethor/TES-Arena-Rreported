//! A spell's effects (`spell_effects` ACD.EXE+2CDDC): for each of its three, a handler by DS:83E2 (the handlers start
//! at +2CDD0 + the word), with the spell's numbers: per effect `i`, words at +0 and +6 (a first pair), +0Ch and +12h (a
//! second), +18h and +1Eh (per how many levels), and DS:1292 the caster's level + 1 (`level`). What the effects last is
//! in `spell_timers` (`+2D7B0`: the player's 40h bytes, each enemy's after, 4 bytes a bit of the record's `flags2`,
//! which `spell_durations` +2D769 counts down a game minute). The numbers +2D66A to +2D984, a success's and a failure's
//! status text +29719 and +29706, and `+2D7A4`, the interface drawn again.
//!
//! The effects on the 16 records of DS:0660 (attributes changed, poison: effects 0Bh and 14h), those on other targets
//! than the caster's own (`spell_resisted` +2D808, effect 04h's damage), and those at a place (06h) aren't ported yet.

use serde::{Deserialize, Serialize};

use crate::status_effects::{NewStatus, clamp, scaled};
use crate::{Arena, Creature, Status, unported};

/// The status texts: a spell worked, it didn't (DS:7C05, DS:7BFA).
pub(crate) const TEXT_WORKED: u16 = 0x7C05;
pub(crate) const TEXT_FAILED: u16 = 0x7BFA;
/// `+2D2B7`'s, as an attribute's status effect can't be added (DS:83B6).
const TEXT_REFUSED: u16 = 0x83B6;
pub(crate) const TEXT_TIMER: u16 = 0x0F;
/// The flags of `flags2` that ease an element's harm (DS:7D44, by element).
const ELEMENT_FLAGS: u32 = 0x3BA00 + 0x7D44;
/// `spell_timers`: bytes for each, the player's and the 8 enemies'.
const TIMERS_EACH: usize = 0x40;
const TIMERS: usize = TIMERS_EACH * 9;

/// Who a spell's effects are on (fs:edx): the player's record, or an enemy's by its place among the 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Player,
    Enemy(usize),
}

/// A spell's numbers for one of its three effects.
struct Numbers<'a> {
    record: &'a [u8],
    i: usize,
    level: u16,
    /// +2Fh: which attribute or value it's on (BP).
    on: u8,
}

impl Numbers<'_> {
    fn word(&self, at: usize) -> u16 {
        let at = at + 2 * self.i;
        u16::from_le_bytes([self.record[at], self.record[at + 1]])
    }

    /// `+2D66A`: the level over +18h's.
    fn by_level(&self) -> u16 {
        let by = self.word(0x18);
        if by == 0 {
            unported("a spell's number by the level, dividing by 0 (ACD.EXE+2D670)");
            return 0;
        }
        self.level / by
    }

    /// `+2D9BE`'s numbers for a new status record: as long as +1Eh's by the level (the second period what that
    /// multiplication leaves in DX).
    fn affliction(&self, mask: u16) -> NewStatus {
        let lasting = u32::from(self.word(0x1E)) * u32::from(self.level);
        NewStatus {
            mask,
            period: self.word(0x12),
            lasting: lasting as u16,
            second: second_period((lasting >> 16) as u16),
            mode: 0xFFFD,
        }
    }

    /// `+2D687`: that times +6's.
    fn scaled(&self) -> u16 {
        self.by_level().wrapping_mul(self.word(6))
    }

    /// `+2D693`: how long: the level over +0Ch's, plus one, times +1Eh's.
    fn lasting(&self) -> u16 {
        let by = self.word(0x0C);
        let times = if by == 0 {
            unported("a spell's time by the level, dividing by 0 (ACD.EXE+2D69A)");
            0
        } else {
            self.level / by
        };
        times
            .wrapping_mul(self.word(0x1E))
            .wrapping_add(self.word(0x1E))
    }
}

impl Arena {
    /// `spell_effects` (+2CDDC) on a target.
    pub(crate) fn spell_effects(&mut self, record: &[u8], level: u16, target: Target) {
        self.spells.level = level;
        for i in 0..3 {
            let (effect, sub) = (record[0x29 + i], record[0x2C + i]);
            if effect >= 0x19 {
                continue;
            }
            let n = Numbers {
                record,
                i,
                level,
                on: record[0x2F + i],
            };
            self.spell_effect(effect, sub, &n, target);
        }
    }

    fn spell_effect(&mut self, effect: u8, sub: u8, n: &Numbers, target: Target) {
        match (effect, sub) {
            // +2CE9C, +2CEDC: a disease's or a curse's steps on attributes: 0, 3 and 4... by the flag; the player's
            // own (flags 4000h) a random disease (+2F143).
            (0x00, 0) => {
                if !self.spell_chance(n, target) {
                    return;
                }
                if self.spell_target(target).flags & 0x4000 != 0 {
                    // +2CEAE: below 14, and DS:83D5 has 13 numbers: the last the byte after them (quirk
                    // `disease_table_overrun`).
                    let rows = if rrc_runtime::keeps("disease_table_overrun") {
                        0x0E
                    } else {
                        0x0D
                    };
                    let row = u32::from(self.random.below(rows));
                    let number =
                        rrc_runtime::original::program().bytes(0x3BA00 + 0x83D5 + row, 1)[0];
                    self.disease_on_player(number);
                    return;
                }
                let step = n.word(0x0C).wrapping_neg() as u8;
                if let Some(at) = self.status_add(target, n.affliction(1)) {
                    for place in [6, 9, 0x0A, 0x0B] {
                        self.spells.status[at + place] = step;
                    }
                }
            }
            (0x00, 3) => {
                if !self.spell_chance(n, target) {
                    return;
                }
                let step = n.word(0x0C).wrapping_neg() as u8;
                if let Some(at) = self.status_add(target, n.affliction(4)) {
                    for place in [7, 8, 0x0C, 0x0D] {
                        self.spells.status[at + place] = step;
                    }
                }
            }
            // +2CEFF: Cause's fifth kind, by the chance: `status_add` with 100h, the flag alone (no record, count or
            // message: +2ECF8), so what the chance leaves in the registers for a record's numbers reaches nothing.
            (0x00, 4) => {
                if !self.spell_chance(n, target) {
                    return;
                }
                self.status_add(target, n.affliction(0x100));
            }
            // +2CE31: poison: not with flags2 40h or class 0Fh; its step the element's (+2A825) of the number.
            (0x00, 1) => {
                let r = self.spell_target(target);
                if r.flags2 & 0x40 != 0 || r.class == 0x0F {
                    return;
                }
                if !self.spell_chance(n, target) {
                    return;
                }
                let element = usize::from(n.record[0x26]);
                let step =
                    self.spell_elemental(target, n.word(0x0C).wrapping_neg() as i16, element);
                // +2CE53: BX popped: the record's period is the element (quirk `poison_period_element`).
                let new = n.affliction(2);
                let new = if rrc_runtime::keeps("poison_period_element") {
                    NewStatus {
                        period: element as u16,
                        ..new
                    }
                } else {
                    new
                };
                if let Some(at) = self.status_add(target, new) {
                    self.status_word_set(at + 0x0E, step as u16);
                }
                self.interface.stale = true;
            }
            // +2CE75: paralysis: not race 4 or class 11h; no steps.
            (0x00, 2) => {
                if !self.spell_chance(n, target) {
                    return;
                }
                let r = self.spell_target(target);
                if r.race == 4 || r.class == 0x11 {
                    return;
                }
                let new = NewStatus {
                    mask: 0x40,
                    period: 1,
                    lasting: n.lasting(),
                    second: 1,
                    mode: 0xFFFD,
                };
                self.status_add(target, new);
            }
            // +2CF24, +2CF50, +2CF6B: burning: health's by the shield and element, stamina's, spell points' a step a minute.
            (0x01, sub) => {
                let (amount, high) = self.spell_rolls_high(n);
                let amount = (amount as i16).wrapping_neg();
                let new = NewStatus {
                    mask: 0x200,
                    period: 1,
                    lasting: n.word(0x1E),
                    second: second_period(high),
                    mode: 0xFFFD,
                };
                match sub {
                    0 => {
                        let element = usize::from(n.record[0x26]);
                        let left = self.spell_shield(target, amount);
                        let step = self.spell_elemental(target, left, element);
                        // +2A93F leaves CX FFFFh for harm (0 else), and BX is popped: the record's period is the
                        // element, and it lasts FFFFh minutes (quirk `burn_numbers_left_over`).
                        let new = if rrc_runtime::keeps("burn_numbers_left_over") {
                            NewStatus {
                                period: element as u16,
                                lasting: if amount < 0 { 0xFFFF } else { 0 },
                                ..new
                            }
                        } else {
                            new
                        };
                        if let Some(at) = self.status_add(target, new) {
                            self.status_word_set(at + 0x0E, step as u16);
                        }
                        self.interface.stale = true;
                    }
                    1 => {
                        if let Some(at) = self.status_add(target, new) {
                            self.status_word_set(at + 0x12, (amount as u16) << 6);
                        }
                    }
                    _ => {
                        if let Some(at) = self.status_add(target, new) {
                            self.status_word_set(at + 0x10, amount as u16);
                        }
                    }
                }
            }
            // +2D156, +2D173: the next click's cell passes (Passwall, Pitfalls): not at location_kind 0.
            (0x06, sub @ (0 | 1)) => {
                if target == Target::Player {
                    if self.level.location_kind == 0 {
                        self.spell_failed();
                    } else if let Some(mode) = self.view.click_modes.get_mut(usize::from(sub)) {
                        *mode = mode.wrapping_sub(n.word(0));
                    }
                }
            }
            // +2D190 (the third kind, DS:8438's), +2D1C1 (08h), +2D4E2 (0Eh): a bare `ret` each.
            (0x06, 2) | (0x08, _) | (0x0E, _) => {}
            // +2D191: the chance (+2D687's and +0's) against a percent roll (+16EAE), taken the other way from
            // +2D947's: at or over it (quirk `disintegrate_chance_inverted`; fixed, below it) the target's health
            // FFFFh, its end (+2B0B0) and "worked" (+29719), else "failed" (+29706), whoever the target is. On a
            // creature the worked text and what follows run with DS the creatures' segment, which sends the original
            // astray (quirk `disintegrate_creature_segment_kept`, noted; fixed, the data segment's text and on).
            (0x07, _) => {
                let chance = n.scaled().wrapping_add(n.word(0));
                let roll = self.random.percent();
                let hit =
                    if rrc_runtime::keeps("disintegrate_chance_inverted") { roll >= chance } else { roll < chance };
                if !hit {
                    self.spell_failed();
                    return;
                }
                self.target(target).hp = 0xFFFF;
                match target {
                    Target::Enemy(i) => {
                        self.creature_harmed(i);
                        if rrc_runtime::keeps("disintegrate_creature_segment_kept") {
                            unported(
                                "Disintegrate on a creature (quirk disintegrate_creature_segment_kept): the worked \
                                 text at DS:061A of the creatures' segment and the effects' loop on with DS there, which \
                                 sent the original astray (spelldisintegrate0)",
                            );
                        }
                    }
                    // +2D1AF on the player's record: a creature's end (quirk `disintegrate_player_as_creature`;
                    // fixed, the player's death).
                    Target::Player if rrc_runtime::keeps("disintegrate_player_as_creature") => {
                        self.player_harmed_as_creature()
                    }
                    Target::Player => self.player_dies(),
                }
                self.spell_worked();
            }
            // +2D1D4: an attribute's fall and its coming back (Volendrung).
            (0x09, _) => {
                let attribute = usize::from(n.on & 0x0F);
                let lasting = n.word(0x1E).wrapping_mul(n.level);
                let new = NewStatus {
                    mask: 0x200,
                    period: lasting,
                    lasting,
                    second: n.word(0x18),
                    mode: 0xFFFF,
                };
                if let Some(at) = self.status_add(target, new) {
                    self.spells.status[at + 6 + attribute] = n.word(0).wrapping_neg() as u8;
                    self.spells.status[at + 0x14 + 6 + attribute] = n.word(6) as u8;
                    self.spell_worked();
                }
            }
            // +2D39E: a transfer to the caster: of an attribute (+2D49C), health (+2D405), stamina (+2D461) or spell
            // points (+2D428); by +2Fh's place, sub-effect 1 the record's +8 on. A failure's text, else a success's.
            (0x0D, sub) => {
                let place = if sub == 0 {
                    n.on
                } else {
                    n.on.wrapping_mul(2).wrapping_add(8)
                } & 0x0F;
                let amount = n.word(0).wrapping_neg() as i16;
                let worked = self.spell_transfer(target, place, amount);
                if worked {
                    self.spell_worked();
                } else {
                    self.spell_failed();
                }
                self.interface.stale = true;
            }
            // +2D5AB: Silence: a roll by the level over the target's.
            (0x15, _) => {
                let by = (u16::from(self.spell_target(target).level))
                    .wrapping_sub(n.level)
                    .wrapping_neg();
                let chance = n.scaled().wrapping_add(by.wrapping_mul(5));
                if self.random.percent() as i16 > chance as i16 {
                    if target == Target::Player {
                        self.spell_failed();
                    }
                    return;
                }
                self.spell_target(target).flags2 |= 0x200;
                self.timer_set(target, 0x24, n.lasting());
                if target == Target::Player {
                    self.spell_worked();
                }
            }
            // +2D058: harm, by the spell's element (+26h).
            (0x04, 0) => {
                let amount = (self.spell_rolls(n) as i16).wrapping_neg();
                self.spell_harm(target, amount, usize::from(n.record[0x26]));
            }
            // +2D0C0, +2D0CC: stamina's, spell points' (not below 0).
            (0x04, 1) => {
                let amount = (self.spell_rolls(n) as i16).wrapping_neg() as u16;
                let r = self.target(target);
                r.stamina = r.stamina.wrapping_add(amount);
            }
            (0x04, 2) => {
                let amount = (self.spell_rolls(n) as i16).wrapping_neg() as u16;
                let r = self.target(target);
                let left = r.magic.wrapping_add(amount);
                r.magic = if (left as i16) < 0 { 0 } else { left };
            }
            // +2CF8C: a shield's points (the record's +41Ch).
            (0x02, 0) => {
                self.target(target).shield = n.scaled().wrapping_add(n.word(0));
                if target == Target::Player {
                    self.spell_worked();
                }
            }
            // +2CFA6, +2CFC1: walls to raise, pits to fill (`click_modes` 0, 1): the next clicks' cells, not at
            // location_kind 0.
            (0x02, sub @ 1..=2) => {
                if target == Target::Player {
                    if self.level.location_kind == 0 {
                        self.spell_failed();
                    } else if let Some(mode) = self.view.click_modes.get_mut(usize::from(sub) - 1) {
                        *mode = mode.wrapping_add(n.word(0));
                    }
                }
            }
            // +2CFEC, +2CFFF, +2D01E: a cure, by a roll: of the flags 1; 2 and 40h; 40h.
            (0x03, 0) => self.spell_cure(n, target, &[1]),
            (0x03, 1) => self.spell_cure(n, target, &[2, 0x40]),
            (0x03, 2) => self.spell_cure(n, target, &[0x40]),
            // +2D0DF: Sanctuary, by a roll: how long, whether it keeps with the spell's flags 100h; always the
            // player's flag (DS:05BE).
            (0x05, _) => {
                let chance = n.scaled().wrapping_add(n.word(0)) as i16;
                if self.random.percent() as i16 > chance {
                    self.spell_failed();
                    return;
                }
                let flags = u16::from_le_bytes([n.record[0x27], n.record[0x28]]);
                let keeps = if flags & 0x100 != 0 { 0 } else { 0xFFFF };
                self.timer_set(target, 4, n.lasting());
                self.timer_set(target, 6, keeps);
                self.spell_worked();
                self.player.record.flags2 |= 2;
            }
            // +2D276: an attribute raised for a time: its first part the +0 of its numbers, its second less +6's.
            (0x0B, sub) => {
                let attribute = usize::from(sub & 0x0F);
                if self.status_refused(usize::from(sub)) {
                    self.status = Status::shown(TEXT_REFUSED, TEXT_TIMER);
                    return;
                }
                let lasting = n.word(0x1E).wrapping_mul(n.level);
                let new = NewStatus {
                    mask: 0x10,
                    period: lasting,
                    lasting,
                    second: n.word(0x18),
                    mode: 0xFFFF,
                };
                let Some(at) = self.status_add(target, new) else {
                    self.status = Status::shown(TEXT_REFUSED, TEXT_TIMER);
                    return;
                };
                self.spells.status[at + 6 + attribute] = n.word(0) as u8;
                self.spells.status[at + 0x14 + 6 + attribute] = n.word(6).wrapping_neg() as u8;
            }
            // +2D573: Troll's Blood: health a step, for the level x +18h's minutes, each +6's; flag 80h.
            (0x14, _) => {
                let lasting = n.word(0x18).wrapping_mul(n.level);
                let new = NewStatus {
                    mask: 0x80,
                    period: n.word(6),
                    lasting,
                    second: 1,
                    mode: 0xFFFD,
                };
                if let Some(at) = self.status_add(target, new) {
                    let amount = n.word(0);
                    self.spells.status[at + 0x0E..at + 0x10].copy_from_slice(&amount.to_le_bytes());
                }
                self.interface.stale = true;
            }
            // +2D217: a resistance: how long by the player's level (+1AAh) over +0Ch's, times +1Eh's; how much; the
            // flag and the two words by the sub-effect.
            (0x0A, sub) => {
                let amount = n.scaled().wrapping_add(n.word(0));
                let by = n.word(0x0C);
                let lasting = if by == 0 {
                    0
                } else {
                    ((u16::from(self.player.record.level) + 1) / by).wrapping_mul(n.word(0x1E))
                };
                let at = usize::from(sub) * 4 + 8;
                self.timer_set(target, at, lasting);
                self.timer_set(target, at + 2, amount);
                self.target(target).flags2 |= 4u16.wrapping_shl(u32::from(sub));
            }
            // +2D2CA (DS:8442's), then the interface: +2D2DF stamina, +2D318 health.
            (0x0C, 0) => {
                let amount = self.spell_rolls(n);
                // (amount << 8) / 100 << 6, to the record's most.
                let got = ((i32::from(amount as i16) << 8) / 100) as u16;
                let r = self.target(target);
                let most = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
                let stamina = (got << 6).wrapping_add(r.stamina);
                r.stamina = stamina.min(most);
                self.interface.stale = true;
            }
            (0x0C, 1) => {
                let amount = self.spell_rolls(n);
                let r = self.target(target);
                r.hp = amount.wrapping_add(r.hp).min(r.max_hp);
                self.interface.stale = true;
            }
            // +2D4E3: Invisibility.
            (0x0F, _) => {
                self.target(target).flags2 |= 1;
                let lasting = n.scaled().wrapping_add(n.word(0));
                self.interface.stale = true;
                self.timer_set(target, 0, lasting);
            }
            // +2D4F3: Levitate: not on the ground in a wall's cell.
            (0x10, _) => {
                let cell = usize::from(self.player.cell >> 1);
                let walled = self
                    .map
                    .as_deref()
                    .and_then(|m| m.get(cell))
                    .is_some_and(|&c| c != 0);
                if self.moved.z <= 0 && walled {
                    self.spell_failed();
                    return;
                }
                self.target(target).flags2 |= 0x80;
                let lasting = n.scaled().wrapping_add(n.word(0));
                self.interface.stale = true;
                self.timer_set(target, 0x1C, lasting);
                // +284A4: a boat left.
                let map = self.map.as_deref_mut().unwrap_or_default();
                crate::movement::boat_leave(&mut self.flags, &mut self.player, map, self.water_flat);
            }
            // +2D52A: Light: how long and how bright; flags & 80h, Wanderlight (+29F60).
            (0x11, _) => {
                let flags = u16::from_le_bytes([n.record[0x27], n.record[0x28]]);
                if flags & 0x80 != 0 {
                    self.wanderlight(n.word(0));
                    return;
                }
                self.target(target).flags2 |= 0x100;
                self.timer_set(target, 0x20, n.word(0x1E).wrapping_mul(n.level));
                self.timer_set(target, 0x22, n.word(0));
            }
            // +2D55C: Wizard Lock: the next click's cell.
            (0x12, _) => {
                if let Some(mode) = self.view.click_modes.get_mut(4) {
                    *mode = n.level;
                }
            }
            // +2D563: Open: the third of them the chance, the fourth the level: the next click's cell.
            (0x13, _) => {
                let chance = n.scaled().wrapping_add(n.word(0));
                if let Some(modes) = self.view.click_modes.get_mut(2..4) {
                    modes[0] = chance;
                    modes[1] = n.level;
                }
            }
            // +2D5F2: 400h, how much without the base.
            (0x16, _) => {
                self.target(target).flags2 |= 0x400;
                let amount = n.scaled();
                self.timer_set(target, 0x2A, amount);
                self.timer_set(target, 0x28, n.lasting());
                self.interface.stale = true;
            }
            // +2D611: Mirror, +2D633: Spell Shield: flags 800h, 1000h; how much and how long.
            (0x17, _) => self.spell_kept(n, target, 0x800, 0x2C),
            (0x18, _) => self.spell_kept(n, target, 0x1000, 0x30),
            _ => unported(&format!(
                "a spell's effect {effect:02X}h, {sub} (ACD.EXE+2CE0F, DS:83E2)"
            )),
        }
    }

    /// The spells creatures cast on themselves in the pass (`+29E93`): each `spell_apply` on its caster.
    pub(crate) fn self_casts_applied(&mut self, played: &mut Vec<(u8, u16)>) {
        for (slot, actor) in std::mem::take(&mut self.self_casts) {
            let record = self.spells.active_record(slot).to_vec();
            if record.len() <= crate::spells::TARGET || actor < 15 {
                continue;
            }
            self.spell_apply(slot, &record, &[Target::Enemy(actor - 15)], played);
        }
    }

    /// `spell_apply` (+2A631) on its targets: the record free again; each target that is its caster (+4, far) not
    /// touched by a spell at a place (3) and not resisted by one of target 0 or below; the others' resistance
    /// (`spell_resisted`); then its effects.
    pub(crate) fn spell_apply(
        &mut self,
        spell: u16,
        record: &[u8],
        targets: &[Target],
        played: &mut Vec<(u8, u16)>,
    ) {
        let level = self.spells.active_free(spell);
        let caster_at = self.spells.active_caster(spell);
        let kind = record[0x24];
        self.harm_played = std::mem::take(played);
        let mut targets = targets.to_vec();
        let mut at = 0;
        while let Some(&target) = targets.get(at) {
            at += 1;
            // +2A662: the caster: a spell at a place doesn't touch it; one of target 0 or below isn't resisted.
            let caster = Some(self.target_record(target)) == caster_at;
            if caster && kind == 3 {
                continue;
            }
            if (!caster || kind as i8 > 0)
                && self.spell_resisted(record, level, target, &mut targets)
            {
                continue;
            }
            self.spell_effects(record, level, target);
        }
        *played = std::mem::take(&mut self.harm_played);
    }

    /// `spell_resisted` (+2D808): a class 23h's chance (attributes 1 and 2's mean, at most C0h) to take the spell's points
    /// instead; the record's flags2 by their numbers (`+2D916`): 1000h Spell Shield stops it; 400h takes its cost over the
    /// **last** spell's level (DS:1292, which only `spell_effects` writes) as spell points; 800h Mirror turns it on the caster
    /// (the list one longer).
    fn spell_resisted(
        &mut self,
        record: &[u8],
        level: u16,
        target: Target,
        targets: &mut Vec<Target>,
    ) -> bool {
        // (quirk `resist_last_spell_level`)
        let level = if rrc_runtime::keeps("resist_last_spell_level") {
            self.spells.level
        } else {
            level
        };
        let r = self.target(target);
        let (class, attributes, flags2) = (r.class, r.attributes, r.flags2);
        if class == 0x23 {
            let mean = (u16::from(attributes[1]) + u16::from(attributes[2])) >> 1;
            let chance = mean.min(0xC0) as u8;
            if (self.random.word() as u8) < chance {
                let cost = u16::from_le_bytes([record[0x32], record[0x33]]);
                let r = self.target(target);
                let got = cost / (u16::from(r.level) + 1);
                r.magic = r.magic.wrapping_add(got).min(r.max_magic);
                return true;
            }
        }
        if flags2 & 0x1C00 == 0 {
            return false;
        }
        if flags2 & 0x1000 != 0 && self.spell_turned(target, level, 0x30) {
            return true;
        }
        if flags2 & 0x400 != 0 && self.spell_turned(target, level, 0x28) {
            let cost = u16::from_le_bytes([record[0x32], record[0x33]]);
            if level == 0 {
                unported(
                    "a spell's cost over level 0: the original divides by zero and stops (ACD.EXE+2D8A9)",
                );
            }
            let got = cost.checked_div(level).unwrap_or(0);
            let r = self.target(target);
            r.magic = r.magic.wrapping_add(got).min(r.max_magic);
            return true;
        }
        if flags2 & 0x800 != 0 && self.spell_turned(target, level, 0x2C) {
            targets.push(Target::Player);
            return true;
        }
        false
    }

    /// `+2D916`: a roll against the number kept at `place` + 2 in the record's timers, and 5 for each level it's over the
    /// last spell's.
    fn spell_turned(&mut self, target: Target, spell_level: u16, place: usize) -> bool {
        let level = i16::from(self.target(target).level) + 1;
        let by = i16::from(level.wrapping_sub(spell_level as i16) as i8) * 5;
        let base = match target {
            Target::Player => 0,
            Target::Enemy(i) => (i + 1) * TIMERS_EACH,
        } + place
            + 2;
        let number = self
            .spells
            .timers
            .get(base..base + 2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .unwrap_or_else(|| {
                crate::unported(
                    "a chance past a record's timers: the original reads on (spell effects)",
                );
                0
            });
        let chance = number.wrapping_add(by as u16).wrapping_add(1);
        self.random.percent() < chance
    }

    /// `+2D06B`: harm: its shield first (`+2A93F`), its element (`+2A825`), then health (and flags 80h's most, on a record
    /// without 4000h); health's most kept; a creature's end (`+2B0B0`), the player's (`+2D0A5`).
    fn spell_harm(&mut self, target: Target, amount: i16, element: usize) {
        let signed = self.spell_shield(target, amount);
        let by = self.spell_elemental(target, signed, element) as u16;
        let r = self.target(target);
        if r.flags & 0x80 != 0 && r.flags & 0x4000 == 0 {
            r.max_hp = r.max_hp.wrapping_add(by);
        }
        r.hp = r.hp.wrapping_add(by);
        if (r.hp as i16) > (r.max_hp as i16) {
            r.hp = r.max_hp;
        }
        match target {
            Target::Player => {
                self.interface.stale = true;
                if (self.player.record.hp as i16) <= 0 {
                    self.player_dies();
                }
            }
            Target::Enemy(i) => {
                self.creature_harmed(i);
            }
        }
    }

    /// `+2A825`'s roll comes only if the element's in range and the harm isn't taken by the attribute first.
    fn random_for_element(&mut self, target: Target, amount: i16, element: usize) -> u8 {
        if element_rolls(self.target(target), amount, element) {
            self.random.percent() as u8
        } else {
            0
        }
    }

    /// `+2B0B0` on the creature of an enemy's actor (`record_harmed`). Whether it died (the carry).
    pub(crate) fn creature_harmed(&mut self, enemy: usize) -> bool {
        let actor = 15 + enemy;
        let defender = self.actors.get(actor).map(|a| usize::from(a.data / 1054));
        self.record_harmed(defender, actor) == Harmed::Killed
    }

    /// `+2B0B0`, on a creature's record: a capture job's person beaten taken (`+2B1B4`: `Arena::person_taken`, its
    /// words among the step's sounds where it came, `capture_words`), else its end at no health left (`Attack::kill`,
    /// its actor's `actor`), else nothing (a soul gem's not ported). What it left: a kill's carry, and DS the data
    /// segment but on a capture, where it stays the creatures' (its callers here keep DS round it but `+268B8`'s).
    pub(crate) fn record_harmed(&mut self, defender: Option<usize>, actor: usize) -> Harmed {
        sanctuary_end(&mut self.player.record.flags2, &mut self.spells.timers);
        let Some(c) = defender.and_then(|d| self.creatures.as_deref()?.get(d)) else {
            return Harmed::Alive;
        };
        let defender = defender.unwrap_or_default();
        let dead = (c.hp as i16) <= 0;
        if crate::attack::captured(self.player.flags, c, &self.jobs.palace) {
            if self.person_taken(defender) {
                self.capture_words.get_or_insert(self.harm_played.len());
            }
            return Harmed::Captured;
        }
        if !dead {
            return Harmed::Alive;
        }
        // +2B106 on a record dead already but of flags 80h's: nothing; +2B0E5 then the kill's flag and no experience.
        let dead_already = c.flags & 0x80 == 0 && c.flags & 0x100 != 0;
        let mut played = std::mem::take(&mut self.harm_played);
        crate::attack::Attack {
            player: &mut self.player.record,
            player_flags: &mut self.player.flags,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            actors: &mut self.actors,
            hit_effects: &mut self.hit_effects,
            random: &mut self.random,
            attack_cooldown: &mut self.weapon.attack_cooldown,
            weapon_type: self.weapon.r#type,
            week_bonus: self.player.week_bonus,
            flats: (self.level.flat_base, self.level.inf_key()),
            played: &mut played,
            cell: self.player.cell,
            status: &mut self.spells.status,
            saved: &mut self.saved,
            effect: &mut self.effect,
            creature_segment: self.spells.creature_segment,
            interface_stale: &mut self.interface.stale,
            timers: &mut self.spells.timers,
            map: self.map.as_deref().unwrap_or(&[]),
            palace_jobs: &mut self.jobs.palace,
            status_line: &mut self.status,
            capture: &mut None,
            broken: &mut None,
            page_there: &mut self.creating.page_there,
        }
        .kill(defender, actor);
        self.harm_played = played;
        if dead_already {
            self.player.flags |= 0x100;
            return Harmed::Killed;
        }
        // +2B0C8: a record of flags 80h (a creature's own spell's), not of race 17h, with most health left takes no
        // experience: `+2B1B4` again, no carry.
        let Some(c) = self.creatures.as_deref().and_then(|c| c.get(defender)) else {
            return Harmed::Killed;
        };
        if c.flags & 0x80 != 0 && c.race != 0x17 && (c.max_hp as i16) > 0 {
            if crate::attack::captured(self.player.flags, c, &self.jobs.palace) {
                if self.person_taken(defender) {
                    self.capture_words.get_or_insert(self.harm_played.len());
                }
                return Harmed::Captured;
            }
            return Harmed::Alive;
        }
        Harmed::Killed
    }

    /// `+2B0B0` on the player's record (Disintegrate's, its health FFFFh): a creature's end, not the player's death
    /// (`+26B14`). No capture job's person (`+2B1B4`; else not ported); `+2B106`: dead already, only the kill's flag;
    /// else the records on it let go (`+2EC54`, the flags' low byte cleared), its 40 items unequipped and marked
    /// dropped (& 7Fh | 2), a slaying job's monster of its race (+4) slain, the flags | 100h; then, unless of flags
    /// 80h with most health left, its experience (+409h) added to itself and the kill's flag (`player_flags` | 100h).
    /// The world goes on: the player dead in its record, at health FFFFh, until a blow or the places' loop.
    fn player_harmed_as_creature(&mut self) {
        sanctuary_end(&mut self.player.record.flags2, &mut self.spells.timers);
        let r = &self.player.record;
        if (r.hp as i16) > 0 {
            return;
        }
        if crate::attack::captured(self.player.flags, r, &self.jobs.palace) {
            unported(CAPTURED_PLAYER);
            return;
        }
        if r.flags & 0x80 == 0 && r.flags & 0x100 != 0 {
            self.player.flags |= 0x100;
            return;
        }
        if crate::status_effects::status_release_player(&mut self.spells.status) {
            self.interface.stale = true;
        }
        let r = &mut self.player.record;
        r.flags &= 0xFF00;
        for item in &mut r.items {
            item.flags = item.flags & 0x7F | 2;
        }
        crate::attack::slain_for_job(&mut self.jobs.palace, &mut self.player.flags, r.race);
        r.flags |= 0x100;
        let experience = r.experience;
        if r.flags & 0x80 != 0 && r.race != 0x17 && (r.max_hp as i16) > 0 {
            if crate::attack::captured(self.player.flags, r, &self.jobs.palace) {
                unported(CAPTURED_PLAYER);
            }
            return;
        }
        r.experience = r.experience.wrapping_add(experience);
        self.player.flags |= 0x100;
    }

    /// `+2D947`: whether a roll is below a chance (+0 and by the level). Its text never shows (it tests the roll's remainder
    /// where a record's offset belongs: quirk `spell_chance_no_text`); fixed, the player's own says how it went.
    fn spell_chance(&mut self, n: &Numbers, target: Target) -> bool {
        let chance = n.scaled().wrapping_add(n.word(0));
        let passed = self.random.percent() < chance;
        if !rrc_runtime::keeps("spell_chance_no_text") && target == Target::Player {
            if passed {
                self.spell_worked();
            } else {
                self.spell_failed();
            }
        }
        passed
    }

    /// `+2D9A7`'s rolls, and what they leave in DX (the second's multiplication's high word).
    fn spell_rolls_high(&mut self, n: &Numbers) -> (u16, u16) {
        let first = self.random.range(n.word(0), n.word(6).wrapping_add(1));
        let second = self
            .random
            .range(n.word(0x0C), n.word(0x12).wrapping_add(1));
        let wide = u32::from(n.by_level()) * u32::from(second);
        (first.wrapping_add(wide as u16), (wide >> 16) as u16)
    }

    /// `+2A93F`: what a shield leaves of harm.
    fn spell_shield(&mut self, target: Target, amount: i16) -> i16 {
        shielded(self.target(target), amount)
    }

    /// `+2A825` with its roll.
    fn spell_elemental(&mut self, target: Target, amount: i16, element: usize) -> i16 {
        let roll = self.random_for_element(target, amount, element);
        let chance = if element < 5 {
            self.element_chance(target, element)
        } else {
            0
        };
        elemental(self.target(target), amount, element, roll, chance)
    }

    /// `+2D3D4`: the record's value down by `amount`, the caster's up (the pair of a loop, `+2D4D6`). False when the target
    /// has no spell points to take (`+2D428`, or it's a creature).
    fn spell_transfer(&mut self, target: Target, place: u8, amount: i16) -> bool {
        match place {
            // +2D49C: +2F048 with DS:A838 1: by the step scaled as a status effect's, toward the record's base value: so
            // neither moves from it, whatever it takes (quirk `leech_toward_base`).
            0..=7 => {
                let at = usize::from(place);
                for (who, by) in [(target, amount), (Target::Player, amount.wrapping_neg())] {
                    let r = self.target(who);
                    let by = scaled(i16::from(by as i8));
                    if by != 0 {
                        let value = i32::from(r.attributes[at]) + i32::from(by);
                        let limit = if rrc_runtime::keeps("leech_toward_base") {
                            u16::from(r.base_attributes[at])
                        } else if by < 0 {
                            0
                        } else {
                            0xFF
                        };
                        let (value, _) = clamp(value, by, limit);
                        r.attributes[at] = value as u8;
                    }
                    crate::items::derive(r);
                }
                true
            }
            8 => {
                self.spell_harm(target, amount, 4);
                let r = &mut self.player.record;
                r.hp = r.hp.wrapping_add(amount.wrapping_neg() as u16);
                if (r.hp as i16) > (r.max_hp as i16) {
                    r.hp = r.max_hp;
                }
                true
            }
            0x0C => {
                let r = self.target(target);
                if r.flags & 0x1000 != 0 || r.magic == 0 {
                    return false;
                }
                for (who, by) in [(target, amount), (Target::Player, amount.wrapping_neg())] {
                    let r = self.target(who);
                    let value = (r.magic as i16).wrapping_add(by);
                    if value < 0 {
                        r.magic = 0;
                    } else {
                        r.magic = value as u16;
                        // +2D453 writes the most onto the most, so nothing keeps them to it (quirk `spell_drain_no_clamp`).
                        if !rrc_runtime::keeps("spell_drain_no_clamp")
                            && (r.magic as i16) > (r.max_magic as i16)
                        {
                            r.magic = r.max_magic;
                        }
                    }
                }
                true
            }
            _ => {
                for (who, by) in [(target, amount), (Target::Player, amount.wrapping_neg())] {
                    let r = self.target(who);
                    let value = r.stamina.wrapping_add((by as u16) << 6);
                    let most = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
                    r.stamina = if by < 0 && (value as i16) < 0 {
                        0
                    } else {
                        value.min(most)
                    };
                }
                true
            }
        }
    }

    /// The record a spell's on.
    pub(crate) fn spell_target(&mut self, target: Target) -> &mut Creature {
        self.target(target)
    }

    /// `+2D611`'s form: the flag, how much at `at` + 2, how long at `at`.
    fn spell_kept(&mut self, n: &Numbers, target: Target, flag: u16, at: usize) {
        self.target(target).flags2 |= flag;
        let amount = n.scaled().wrapping_add(n.word(0));
        self.timer_set(target, at + 2, amount);
        self.timer_set(target, at, n.lasting());
        self.interface.stale = true;
    }

    /// `+2D976` and `+2D984`: a roll of the first pair, and of the second by the level.
    fn spell_rolls(&mut self, n: &Numbers) -> u16 {
        let first = self.random.range(n.word(0), n.word(6).wrapping_add(1));
        let second = self
            .random
            .range(n.word(0x0C), n.word(0x12).wrapping_add(1));
        first.wrapping_add(n.by_level().wrapping_mul(second))
    }

    /// `+2D947` and `+2EBD4`: a cure: below its chance, those flags off the record's (+40Dh) and their status records gone
    /// (`status_cure`). Its texts test DX for the player's record after the roll's division left its remainder there, so
    /// **no cure shows one** (quirk `spell_chance_no_text`).
    fn spell_cure(&mut self, n: &Numbers, target: Target, masks: &[u16]) {
        if !self.spell_chance(n, target) {
            return;
        }
        for &mask in masks {
            self.status_cure(target, mask);
        }
    }

    /// The target's record.
    /// The target's record as a far pointer (offset, segment): the player's DS:01A4, a creature's in the creature data.
    fn target_record(&self, target: Target) -> (u16, u16) {
        match target {
            Target::Player => crate::spells::PLAYER_CASTER,
            Target::Enemy(i) => (self.actors.get(15 + i).map_or(0, |a| a.data), self.spells.creature_segment),
        }
    }

    fn target(&mut self, target: Target) -> &mut Creature {
        match target {
            Target::Player => &mut self.player.record,
            Target::Enemy(i) => {
                let at = usize::from(self.actors[15 + i].data / 1054);
                &mut self.creatures.get_or_insert_with(Vec::new)[at]
            }
        }
    }

    /// A word of the target's `spell_timers`.
    fn timer_set(&mut self, target: Target, at: usize, value: u16) {
        let base = match target {
            Target::Player => 0,
            Target::Enemy(i) => (i + 1) * TIMERS_EACH,
        };
        let timers = &mut self.spells.timers;
        timers.resize(TIMERS, 0);
        timers[base + at..base + at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn spell_worked(&mut self) {
        self.status = Status::shown(TEXT_WORKED, TEXT_TIMER);
    }

    fn spell_failed(&mut self) {
        self.status = Status::shown(TEXT_FAILED, TEXT_TIMER);
    }
}

/// Whether `+2A825` rolls (`+16EAE`): the element in range and the harm not taken by the attribute first.
fn element_rolls(r: &Creature, amount: i16, element: usize) -> bool {
    let resist = i16::from(r.attributes[2]) / 0x1A;
    let reduced = if amount < 0 {
        amount.wrapping_add(resist)
    } else {
        amount.wrapping_sub(resist)
    };
    let through = if amount < 0 { reduced < 0 } else { reduced > 0 };
    through && element < 5
}

/// `+2A825` with its roll, on a record whose element chance (its +60h on) is `chance`.
pub(crate) fn elemental_rolled(
    r: &Creature,
    amount: i16,
    element: usize,
    chance: u8,
    random: &mut crate::random::Random,
) -> i16 {
    let roll = if element_rolls(r, amount, element) {
        random.percent() as u8
    } else {
        0
    };
    elemental(r, amount, element, roll, chance)
}

/// `+2A825`: harm less the third attribute / 26, nothing if it takes it all; with `roll` below the element's chance (+60h
/// on) through whole, else half, or none on the races and flags that shield from it; then what creatures' races do with
/// an element (a record with flags 1000h): race 11h twice fire's, 12h half fire and cold and twice shock, 13h half fire and
/// cold and heals by shock.
fn elemental(r: &Creature, amount: i16, element: usize, roll: u8, chance: u8) -> i16 {
    let resist = i16::from(r.attributes[2]) / 0x1A;
    let mut harm = if amount < 0 {
        amount.wrapping_add(resist)
    } else {
        amount.wrapping_sub(resist)
    };
    if (amount < 0 && harm >= 0) || (amount >= 0 && harm <= 0) {
        return 0;
    }
    if element >= 5 {
        return harm;
    }
    let creature = r.flags & 0x1000 != 0;
    let shields = !creature && ((r.race == 2 && element == 1) || (r.race == 0 && element == 4));
    let mask = rrc_runtime::original::program().bytes(ELEMENT_FLAGS + element as u32, 1)[0];
    let flagged = r.flags2 as u8 & mask != 0;
    if roll < chance {
        if shields {
            return harm >> 1;
        }
        if flagged {
            harm >>= 1;
        }
    } else {
        harm >>= 1;
        if shields {
            return 0;
        }
        if flagged {
            harm = 0;
        }
    }
    if creature {
        harm = match (r.race, element) {
            (0x11, 0) => harm.wrapping_mul(2),
            (0x12, 0 | 1) | (0x13, 0 | 1) => harm >> 1,
            (0x12, 3) => harm.wrapping_mul(2),
            (0x13, 3) => harm.wrapping_neg(),
            _ => harm,
        };
    }
    harm
}

/// A status record's second period, where it's a multiplication's high word left in DX (+2D9BE, +2D9A7, quirk
/// `status_second_from_dx`), which its mode (FFFDh, none) then doesn't use.
fn second_period(dx: u16) -> u16 {
    if rrc_runtime::keeps("status_second_from_dx") {
        dx
    } else {
        1
    }
}

/// `+2D11A`: Sanctuary (the player's flags2 2) ends as a creature is harmed, when its timer's second word (+6) is 0.
pub(crate) fn sanctuary_end(flags2: &mut u16, timers: &mut [u8]) {
    if *flags2 & 2 == 0 {
        return;
    }
    let Some(words) = timers.get_mut(4..8) else {
        return;
    };
    if words[2] == 0 && words[3] == 0 {
        words.fill(0);
        *flags2 &= !2;
    }
}

/// `spell_durations` (+2D769) on a record and its `spell_timers`: for each bit of `flags2`, 4 bytes a bit: set, its
/// word counted down, at 0 the bit off; clear, its word 0. True when one ran out (+2D7A4, the interface).
pub fn spell_durations(flags2: &mut u16, timers: &mut [u8]) -> bool {
    if *flags2 == 0 {
        return false;
    }
    let mut ended = false;
    let bits = *flags2;
    for bit in 0..16 {
        let at = bit * 4;
        let Some(word) = timers.get_mut(at..at + 2) else {
            break;
        };
        if bits & (1 << bit) == 0 {
            word.copy_from_slice(&[0, 0]);
            continue;
        }
        let left = u16::from_le_bytes([word[0], word[1]]);
        if left != 0 {
            let left = left - 1;
            word.copy_from_slice(&left.to_le_bytes());
            if left != 0 {
                continue;
            }
        }
        *flags2 &= !(1 << bit);
        ended = true;
    }
    ended
}

/// The player's record taken as a capture's person by `+2B0B0` (Disintegrate's).
const CAPTURED_PLAYER: &str = "the player's record taken as a capture job's person (ACD.EXE+2B1ED: no actor is the player's)";

/// What `+2B0B0` left (`Arena::record_harmed`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Harmed {
    /// No carry, DS the data segment.
    Alive,
    /// The carry, DS the data segment.
    Killed,
    /// No carry, DS the creatures' segment.
    Captured,
}

/// `+2A93F`: an amount (its sign kept) through the record's shield (+41Ch) unless a monster's (flags 1000h): what the
/// shield takes it loses, what is left of the amount comes back.
pub(crate) fn shielded(r: &mut Creature, amount: i16) -> i16 {
    let mut left = amount.unsigned_abs();
    if r.flags & 0x1000 == 0 && r.shield != 0 {
        let after = (r.shield as i16).wrapping_sub(left as i16);
        if after < 0 {
            r.shield = 0;
            left = after.unsigned_abs();
        } else {
            r.shield = after as u16;
            left = 0;
        }
    }
    if amount < 0 { (left as i16).wrapping_neg() } else { left as i16 }
}
