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

use crate::{Arena, Creature, Status, unported};

/// The status texts: a spell worked, it didn't (DS:7C05, DS:7BFA).
const TEXT_WORKED: u16 = 0x7C05;
const TEXT_FAILED: u16 = 0x7BFA;
/// `+2D2B7`'s, as an attribute's status effect can't be added (DS:83B6).
const TEXT_REFUSED: u16 = 0x83B6;
const TEXT_TIMER: u16 = 0x0F;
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
        times.wrapping_mul(self.word(0x1E)).wrapping_add(self.word(0x1E))
    }
}

impl Arena {
    /// `spell_effects` (+2CDDC) on a target.
    pub(crate) fn spell_effects(&mut self, record: &[u8], level: u16, target: Target) {
        for i in 0..3 {
            let (effect, sub) = (record[0x29 + i], record[0x2C + i]);
            if effect >= 0x19 {
                continue;
            }
            let n = Numbers { record, i, level };
            self.spell_effect(effect, sub, &n, target);
        }
    }

    fn spell_effect(&mut self, effect: u8, sub: u8, n: &Numbers, target: Target) {
        match (effect, sub) {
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
            // +2CFA6: a wall to raise: the next click's cell, not at location_kind 0.
            (0x02, 1) => {
                if target == Target::Player {
                    if self.level.location_kind == 0 {
                        self.spell_failed();
                    } else if let Some(mode) = self.view.click_modes.get_mut(0) {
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
                    self.status = Status {
                        text: TEXT_REFUSED,
                        timer: TEXT_TIMER,
                    };
                    return;
                }
                let lasting = n.word(0x1E).wrapping_mul(n.level);
                let params = (0x10, lasting, lasting, n.word(0x18), 0xFFFF);
                let Some(at) = self.status_add(target, params) else {
                    self.status = Status {
                        text: TEXT_REFUSED,
                        timer: TEXT_TIMER,
                    };
                    return;
                };
                self.spells.status[at + 6 + attribute] = n.word(0) as u8;
                self.spells.status[at + 0x14 + 6 + attribute] = n.word(6).wrapping_neg() as u8;
            }
            // +2D573: Troll's Blood: health a step, for the level x +18h's minutes, each +6's; flag 80h.
            (0x14, _) => {
                let lasting = n.word(0x18).wrapping_mul(n.level);
                if let Some(at) = self.status_add(target, (0x80, n.word(6), lasting, 1, 0xFFFD)) {
                    let amount = n.word(0);
                    self.spells.status[at + 0x0E..at + 0x10].copy_from_slice(&amount.to_le_bytes());
                }
                self.interface_stale = true;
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
                self.interface_stale = true;
            }
            (0x0C, 1) => {
                let amount = self.spell_rolls(n);
                let r = self.target(target);
                r.hp = amount.wrapping_add(r.hp).min(r.max_hp);
                self.interface_stale = true;
            }
            // +2D4E3: Invisibility.
            (0x0F, _) => {
                self.target(target).flags2 |= 1;
                let lasting = n.scaled().wrapping_add(n.word(0));
                self.interface_stale = true;
                self.timer_set(target, 0, lasting);
            }
            // +2D4F3: Levitate: not on the ground in a wall's cell.
            (0x10, _) => {
                let cell = usize::from(self.player.cell >> 1);
                let walled = self.map.as_deref().and_then(|m| m.get(cell)).is_some_and(|&c| c != 0);
                if self.moved.z <= 0 && walled {
                    self.spell_failed();
                    return;
                }
                self.target(target).flags2 |= 0x80;
                let lasting = n.scaled().wrapping_add(n.word(0));
                self.interface_stale = true;
                self.timer_set(target, 0x1C, lasting);
                // +284A4: a boat left.
                if self.flags.world2 & 0x4000 != 0 {
                    unported("Levitate from a boat (ACD.EXE+284AC)");
                }
            }
            // +2D52A: Light: how long and how bright; flags & 80h, Wanderlight (+29F60).
            (0x11, _) => {
                let flags = u16::from_le_bytes([n.record[0x27], n.record[0x28]]);
                if flags & 0x80 != 0 {
                    unported("Wanderlight (ACD.EXE+29F60)");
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
                self.interface_stale = true;
            }
            // +2D611: Mirror, +2D633: Spell Shield: flags 800h, 1000h; how much and how long.
            (0x17, _) => self.spell_kept(n, target, 0x800, 0x2C),
            (0x18, _) => self.spell_kept(n, target, 0x1000, 0x30),
            _ => unported(&format!(
                "a spell's effect {effect:02X}h, {sub} (ACD.EXE+2CE0F, DS:83E2)"
            )),
        }
    }

    /// `spell_apply` (+2A631) on a target other than the caster: the record free again, its resistance (`spell_resisted`)
    /// and its effects.
    pub(crate) fn spell_apply(&mut self, spell: u16, record: &[u8], target: Target, played: &mut Vec<(u8, u16)>) {
        let level = self.spells.active_free(spell);
        if self.spell_resisted(record, level, target) {
            return;
        }
        self.harm_played = std::mem::take(played);
        self.spell_effects(record, level, target);
        *played = std::mem::take(&mut self.harm_played);
    }

    /// `spell_resisted` (+2D808): a class 23h's chance (attributes 1 and 2's mean, at most C0h) to take the spell's points
    /// instead; the record's flags2: 1000h Spell Shield, 400h and 800h by their numbers (+2D916): the last two not ported.
    fn spell_resisted(&mut self, record: &[u8], level: u16, target: Target) -> bool {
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
        let _ = level;
        unported("a target's Spell Shield, Mirror or 400h against a spell (ACD.EXE+2D86A)");
        false
    }

    /// `+2D06B`: harm: its shield first (`+2A93F`), its element (`+2A825`), then health (and flags 80h's most, on a record
    /// without 4000h); health's most kept; a creature's end (`+2B0B0`), the player's (`+2D0A5`).
    fn spell_harm(&mut self, target: Target, amount: i16, element: usize) {
        let r = self.target(target);
        let mut left = amount.unsigned_abs();
        if r.flags & 0x1000 == 0 && r.shield != 0 {
            let shield = r.shield as i16;
            let after = shield.wrapping_sub(left as i16);
            if after < 0 {
                r.shield = 0;
                left = after.unsigned_abs();
            } else {
                r.shield = after as u16;
                left = 0;
            }
        }
        let signed = if amount < 0 { (left as i16).wrapping_neg() } else { left as i16 };
        let roll = self.random_for_element(target, signed, element);
        let chance = if element < 5 { self.element_chance(target, element) } else { 0 };
        let r = self.target(target);
        let by = elemental(r, signed, element, roll, chance) as u16;
        if r.flags & 0x80 != 0 && r.flags & 0x4000 == 0 {
            r.max_hp = r.max_hp.wrapping_add(by);
        }
        r.hp = r.hp.wrapping_add(by);
        if (r.hp as i16) > (r.max_hp as i16) {
            r.hp = r.max_hp;
        }
        match target {
            Target::Player => {
                self.interface_stale = true;
                if (self.player.record.hp as i16) <= 0 {
                    unported("the player's death by a spell (ACD.EXE+26B14)");
                }
            }
            Target::Enemy(i) => self.creature_harmed(i),
        }
    }

    /// `+2A825`'s roll comes only if the element's in range and the harm isn't taken by the attribute first.
    fn random_for_element(&mut self, target: Target, amount: i16, element: usize) -> u8 {
        let r = self.target(target);
        let resist = i16::from(r.attributes[2]) / 0x1A;
        let reduced = if amount < 0 { amount.wrapping_add(resist) } else { amount.wrapping_sub(resist) };
        let through = if amount < 0 { reduced < 0 } else { reduced > 0 };
        if through && element < 5 { self.random.percent() as u8 } else { 0 }
    }

    /// `+2B0B0`, on a creature: its end at no health left (`Attack::kill`), else nothing (a soul gem's not ported).
    fn creature_harmed(&mut self, enemy: usize) {
        if self.player.record.flags2 & 2 != 0 {
            unported("Sanctuary's end as a creature is harmed (ACD.EXE+2D11A)");
        }
        let actor = 15 + enemy;
        let Some(defender) = self.actors.get(actor).map(|a| usize::from(a.data / 1054)) else {
            return;
        };
        let dead = self.creatures.as_deref().and_then(|c| c.get(defender)).is_some_and(|c| (c.hp as i16) <= 0);
        if !dead {
            if self.player.flags & 0x40 != 0 {
                unported("a soul gem (ACD.EXE+2B1B4)");
            }
            return;
        }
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
            flats: (self.level.flat_base, &self.level.file_name),
            played: &mut played,
            cell: self.player.cell,
        }
        .kill(defender, actor);
        self.harm_played = played;
    }

    /// `+2D611`'s form: the flag, how much at `at` + 2, how long at `at`.
    fn spell_kept(&mut self, n: &Numbers, target: Target, flag: u16, at: usize) {
        self.target(target).flags2 |= flag;
        let amount = n.scaled().wrapping_add(n.word(0));
        self.timer_set(target, at + 2, amount);
        self.timer_set(target, at, n.lasting());
        self.interface_stale = true;
    }

    /// `+2D976` and `+2D984`: a roll of the first pair, and of the second by the level.
    fn spell_rolls(&mut self, n: &Numbers) -> u16 {
        let first = self.random.range(n.word(0), n.word(6).wrapping_add(1));
        let second = self.random.range(n.word(0x0C), n.word(0x12).wrapping_add(1));
        first.wrapping_add(n.by_level().wrapping_mul(second))
    }

    /// `+2D947` and `+2EBD4`: a cure: below its chance, those flags off the record's (+40Dh), each's count by `+2EDC3`
    /// one less (not ported: carried); the records of DS:0660 aren't ported. Its texts test DX for the player's record
    /// after the roll's division left its remainder there, so **no cure shows one**: a quirk.
    fn spell_cure(&mut self, n: &Numbers, target: Target, masks: &[u16]) {
        let chance = n.scaled().wrapping_add(n.word(0));
        if self.random.percent() >= chance {
            return;
        }
        for &mask in masks {
            self.target(target).flags &= !mask;
        }
        unported("a cure's records and counts (ACD.EXE+2EBD4: +40Fh, DS:0660)");
    }

    /// The target's record.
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
        self.status = Status {
            text: TEXT_WORKED,
            timer: TEXT_TIMER,
        };
    }

    fn spell_failed(&mut self) {
        self.status = Status {
            text: TEXT_FAILED,
            timer: TEXT_TIMER,
        };
    }
}

/// `+2A825`: harm less the third attribute / 26, nothing if it takes it all; with `roll` below the element's chance (+60h
/// on) through whole, else half, or none on the races and flags that shield from it; then what creatures' races do with
/// an element (a record with flags 1000h): race 11h twice fire's, 12h half fire and cold and twice shock, 13h half fire and
/// cold and heals by shock.
fn elemental(r: &Creature, amount: i16, element: usize, roll: u8, chance: u8) -> i16 {
    let resist = i16::from(r.attributes[2]) / 0x1A;
    let mut harm = if amount < 0 { amount.wrapping_add(resist) } else { amount.wrapping_sub(resist) };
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
