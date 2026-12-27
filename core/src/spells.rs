//! Spells. The records: 85 bytes each (prior art: OpenTESArena's `ArenaTypes::SpellData`), the 128 general ones
//! from `SPELLSG.<save_slot>` at 3276:0 and the player's own 32 from `SPELLS.<save_slot>` at 3276:2A80 (`+2A381`, as
//! a first game starts and a game loads); a spell number's bit 7 picks the player's (`spell_record` +2A369).
//! C (`cast_spell` +2598A, unless `player_flags` & 8): with Shift, or the right button just let go, the last spell
//! chosen (`last_spell`, a row of the player's list) again; else the player's spells (the record's +870 a count,
//! +871 on) by name in the bar's panel (`spell_choose` +2A2FB, `panel_list` +25B18). The spell cast (`cast` +2A40F):
//! refused while silenced or short of spell points (a message box); else its cost taken.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::interface::{self, Font};
use crate::listbox::{NONE, Spec};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// A spell's record, and in it its name's place and its cost.
const RECORD: usize = 85;
/// What a number past the records gives.
static NO_RECORD: [u8; RECORD] = [0; RECORD];
const NAME: usize = 0x34;
const COST: usize = 0x32;
/// The panel's list (DS:5AF4), its colours (+25B18) and its font (DS:102E, `teenyfnt.dat`).
const PANEL_LIST: Spec = Spec { at: 0x5AF4 };
const PANEL_COLOURS: [u8; 5] = [0xFD, 0xFE, 0xF9, 0xF2, 0xF5];
pub(crate) const PANEL_FONT: u32 = DS + 0x3A9F;
/// `+2A40F`'s refusals: "Silence spell prevents spell casting." and "Not enough spell points...".
const SILENCED: u32 = DS + 0x7D77;
const NOT_ENOUGH: u32 = DS + 0x7D9D;
/// The refusals' colour (DS:9288 D4h).
const REFUSAL_COLOUR: u8 = 0xD4;
/// A spell's target's place.
pub(crate) const TARGET: usize = 0x24;
/// `active_spells`: 8 records of 16h.
const ACTIVE: usize = 0x16;
const ACTIVE_SPELLS: usize = 8;
const ACTIVE_AT: u16 = 0x7F86;
/// The far pointers an active spell holds: the records' segment (3276h, running at 118h more), the player's
/// own records' place in it, and the player's record in the data segment (3BA0h, as so).
/// Segment 3276h as it runs (+118h): the spells' records, and the texts a status line may show from it.
pub(crate) const RECORDS_SEGMENT: u16 = 0x3276 + 0x118;
const OWN_AT: u16 = 0x2A80;
const PLAYER_RECORD: u16 = 0x01A4;
pub(crate) const DATA_SEGMENT: u16 = 0x3BA0 + 0x118;
/// The player's record as a spell's caster (+4, far).
pub(crate) const PLAYER_CASTER: (u16, u16) = (PLAYER_RECORD, DATA_SEGMENT);
/// `spell_target`'s status texts: to touch, aimed, at a place (DS:7F35, 7F4A, 7F62).
const TEXT_NEAR: u16 = 0x7F35;
const TEXT_AIMED: u16 = 0x7F4A;
const TEXT_PLACE: u16 = 0x7F62;
/// `key_down`'s C and Shifts, as `cast_spell` reads them.
const KEY_C: usize = 0x2E;
const KEY_SHIFT_LEFT: usize = 0x2A;
const KEY_SHIFT_RIGHT: usize = 0x36;

/// The spells' records and the last one chosen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spells {
    /// `general_spell_records` (3276:0).
    #[serde(default)]
    pub general: Vec<u8>,
    /// `own_spell_records`, the player's (3276:2A80).
    #[serde(default)]
    pub own: Vec<u8>,
    /// DS:1292, `spell_level`: the level of the last spell's effects.
    #[serde(default)]
    pub level: u16,
    /// `creature_data_segment` as it runs: a status record on a creature holds it: carried.
    #[serde(default)]
    pub creature_segment: u16,
    /// What memory held where `+26C29` looks, at each of its runs in this tick's pass (`status_effects.rs`).
    #[serde(skip)] // not fed: a hook's, set at each pass's start
    pub levels_read: crate::status_effects::LevelsRead,
    /// `known_spells`: the player's spells (the record's +871 on, `spells` their count).
    #[serde(default)]
    pub known: Vec<u8>,
    /// `status_records` (DS:0660): `status_effects.rs`.
    #[serde(default)]
    pub status: Vec<u8>,
    /// `spell_timers`: what the effects last (`spell_effects.rs`); a save holds its first 120h.
    #[serde(default)]
    pub timers: Vec<u8>,
    /// `spell_aim` (DS:0A21): what the spell waiting aims at, for the view.
    #[serde(default)]
    pub aim: u8,
    /// `spell_cost_paid` (DS:0F84): the spell points the last cast took, which a right click gives back.
    #[serde(default)]
    pub cost_paid: u16,
    /// `active_spells` (DS:7F86).
    #[serde(default)]
    pub active: Vec<u8>,
    /// `last_spell`: the row last chosen, FFh none.
    #[serde(default)]
    pub last: u8,
}

/// The panel's list while it waits: each row's place in the player's spells (DS:1044): the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choosing {
    pub rows: Vec<u8>,
    /// U's list (each row an item's place), not C's.
    #[serde(default)]
    pub using: bool,
}

/// `known_spells` (DS:050B) in the player's block (DS:01A4 on, `SAVEENGN`).
const KNOWN: usize = 0x050B - 0x01A4;

impl Spells {
    /// The player's spell at a place in the list.
    fn known_at(&self, place: usize) -> u8 {
        self.known.get(place).copied().unwrap_or_else(|| {
            crate::unported(
                "a place past the known spells: the original reads on (the spell list's)",
            );
            0
        })
    }

    /// A spell's record by its number (`spell_record` +2A369); an empty one past them all.
    pub(crate) fn record(&self, number: u8) -> &[u8] {
        let (records, at) = if number & 0x80 != 0 {
            (&self.own, usize::from(number & 0x7F) * RECORD)
        } else {
            (&self.general, usize::from(number) * RECORD)
        };
        records.get(at..at + RECORD).unwrap_or_else(|| {
            crate::unported(
                "a spell's number past its records: the original reads on (3276:0, 3276:2A80)",
            );
            &NO_RECORD
        })
    }

    /// The record of an `active_spells` entry (its DS offset): by the far pointer it holds.
    pub(crate) fn active_word(&self, active: u16, place: usize) -> u16 {
        self.active_at(active)
            .and_then(|at| self.active.get(at + place..at + place + 2))
            .map_or(0, |w| u16::from_le_bytes([w[0], w[1]]))
    }

    /// The record of an `active_spells` entry (its DS offset): by the far pointer it holds.
    pub(crate) fn active_record(&self, active: u16) -> &[u8] {
        let Some(at) = self.active_at(active) else {
            return &[];
        };
        let place = usize::from(u16::from_le_bytes([self.active[at], self.active[at + 1]]));
        let (records, place) = match place.checked_sub(usize::from(OWN_AT)) {
            Some(own) => (&self.own, own),
            None => (&self.general, place),
        };
        records.get(place..place + RECORD).unwrap_or_else(|| {
 crate::unported("an active spell's record past the records: the original reads on (3276:0, 3276:2A80)");
 &[]
 })
    }

    /// Its level + 1 (+8), and it's free again (+2A631: +0Ah bit 0).
    /// Its caster (+4, far: offset, segment).
    pub(crate) fn active_caster(&self, active: u16) -> Option<(u16, u16)> {
        let at = self.active_at(active)?;
        let word = |i: usize| u16::from_le_bytes([self.active[at + i], self.active[at + i + 1]]);
        Some((word(4), word(6)))
    }

    pub(crate) fn active_free(&mut self, active: u16) -> u16 {
        let Some(at) = self.active_at(active) else {
            return 1;
        };
        self.active[at + 0x0A] &= 0xFE;
        u16::from_le_bytes([self.active[at + 8], self.active[at + 9]])
    }

    /// `+29E35`'s slot: `spell_slot` (+29EB4: the first free record, its +0Ah 1), the caster's `level` + 1 (+8, and
    /// DS:1292: `+2AA05`), its record in the creature data (+4 its offset `caster`, +6 the data's `segment`), the
    /// spell's (+0, +2: `spell_record` +2A369). Its DS offset and the spell's record.
    pub(crate) fn creature_slot(&mut self, number: u8, caster: u16, level: u16, segment: u16) -> Option<(u16, Vec<u8>)> {
        self.active.resize(ACTIVE * ACTIVE_SPELLS, 0);
        let Some(slot) = (0..ACTIVE_SPELLS).find(|i| self.active[i * ACTIVE + 0x0A] & 1 == 0) else {
            unported("no free active spell (ACD.EXE+29EB4 goes on past the records)");
            return None;
        };
        let at = if number & 0x80 != 0 {
            OWN_AT + u16::from(number & 0x7F) * RECORD as u16
        } else {
            u16::from(number) * RECORD as u16
        };
        let a = &mut self.active[slot * ACTIVE..(slot + 1) * ACTIVE];
        a[0x0A..0x0C].copy_from_slice(&1u16.to_le_bytes());
        a[8..10].copy_from_slice(&level.to_le_bytes());
        a[4..6].copy_from_slice(&caster.to_le_bytes());
        a[6..8].copy_from_slice(&segment.to_le_bytes());
        a[0..2].copy_from_slice(&at.to_le_bytes());
        a[2..4].copy_from_slice(&RECORDS_SEGMENT.to_le_bytes());
        self.level = level;
        let record = self.record(number).to_vec();
        Some((ACTIVE_AT + (slot * ACTIVE) as u16, record))
    }

    /// An active spell's word at `place` ORed with `bits`, and set.
    pub(crate) fn active_or(&mut self, active: u16, place: usize, bits: u16) {
        let word = self.active_word(active, place) | bits;
        self.active_set(active, place, word);
    }

    pub(crate) fn active_set(&mut self, active: u16, place: usize, word: u16) {
        if let Some(at) = self.active_at(active) {
            self.active[at + place..at + place + 2].copy_from_slice(&word.to_le_bytes());
        }
    }

    /// Its flags (+0Ah).
    pub(crate) fn active_flags(&self, active: u16) -> u16 {
        self.active_at(active).map_or(0, |at| {
            u16::from_le_bytes([self.active[at + 0x0A], self.active[at + 0x0B]])
        })
    }

    fn active_at(&self, active: u16) -> Option<usize> {
        let at = usize::from(active.checked_sub(ACTIVE_AT)?);
        (at + ACTIVE <= self.active.len()).then_some(at)
    }

    /// Its cost (+32h).
    pub(crate) fn cost(&self, number: u8) -> u16 {
        self.record(number)
            .get(COST..COST + 2)
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }

    /// A general spell's cost (+32h) set (the guild's holiday's while its page shows, `+1CB68`).
    pub(crate) fn set_cost(&mut self, number: u8, cost: u16) {
        let at = usize::from(number) * RECORD + COST;
        if let Some(b) = self.general.get_mut(at..at + 2) {
            b.copy_from_slice(&cost.to_le_bytes());
        }
    }

    /// A record's name's first byte made 0 (the sheet's Delete of a made spell, `+16CB0`).
    pub(crate) fn name_cleared(&mut self, number: u8) {
        let (records, at) = if number & 0x80 != 0 {
            (&mut self.own, usize::from(number & 0x7F) * RECORD)
        } else {
            (&mut self.general, usize::from(number) * RECORD)
        };
        match records.get_mut(at + NAME) {
            Some(b) => *b = 0,
            None => crate::unported("a spell's number past its records: the original writes on (3276:0, 3276:2A80)"),
        }
    }

    /// A record's name set from +34h on (the sheet's page's rename, `+16BBF`: to its NUL, what follows kept).
    pub(crate) fn name_set(&mut self, number: u8, name: &[u8]) {
        let (records, at) = if number & 0x80 != 0 {
            (&mut self.own, usize::from(number & 0x7F) * RECORD)
        } else {
            (&mut self.general, usize::from(number) * RECORD)
        };
        match records.get_mut(at + NAME..at + NAME + name.len()) {
            Some(b) => b.copy_from_slice(name),
            None => crate::unported("a spell's name written past its records (ACD.EXE+16BC0)"),
        }
    }

    /// Its name (`spell_name` +2A344).
    pub(crate) fn name(&self, number: u8) -> Vec<u8> {
        self.record(number)
            .get(NAME..)
            .unwrap_or(&[])
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect()
    }
}

/// `+09C0A`: whether a name goes before another: by the sign of the first bytes' difference that isn't 0 (the
/// end's NUL included).
fn before(a: &[u8], b: &[u8]) -> bool {
    let at = |s: &[u8], i: usize| s.get(i).copied().unwrap_or(0);
    let mut i = 0;
    loop {
        let (x, y) = (at(a, i), at(b, i));
        if x != y {
            return (x.wrapping_sub(y) as i8) < 0;
        }
        if x == 0 {
            return false;
        }
        i += 1;
    }
}

impl Arena {
    /// `+2A381`: the spells' records from the files of `slot`.
    pub(crate) fn read_spells(&mut self, slot: u8) {
        let read = |name: String| {
            rrc_runtime::original::saved(&name).unwrap_or_else(|e| {
                unported(&format!("the spells' file: {e}"));
                Vec::new()
            })
        };
        self.spells.general = read(format!("SPELLSG.{slot:02}"));
        self.spells.own = read(format!("SPELLS.{slot:02}"));
    }

    /// `cast_spell` (+2598A). True when the panel's list waits.
    pub(crate) fn cast_key(&mut self, tick: &Tick) -> bool {
        let key = |at: &str, k: usize| tick.inputs.at_site(at).u8_at("key_down", k) != 0;
        let again = (key("ACD.EXE+2599D", KEY_C)
            && (key("ACD.EXE+259A4", KEY_SHIFT_LEFT) || key("ACD.EXE+259A7", KEY_SHIFT_RIGHT)))
            || self.mouse.released.get(1).is_some_and(|&b| b != 0);
        if again && self.spells.last != 0xFF {
            self.spell_row(tick, u16::from(self.spells.last), None);
            return false;
        }
        self.spell_choose(tick)
    }

    /// `spell_choose` (+2A2FB) up to the list's wait: the names sorted (`+00B9C`: each against those after it,
    /// swapped with its place at DS:1044), the panel kept and the list opened (`panel_list`). True when it waits.
    fn spell_choose(&mut self, tick: &Tick) -> bool {
        let count = usize::from(self.player.record.spells);
        if count == 0 {
            unported(
                "no spells to choose from: `spell_choose` leaves AX as it was (ACD.EXE+2A2FE)",
            );
            return false;
        }
        let mut names: Vec<Vec<u8>> = (0..count)
            .map(|i| self.spells.name(self.spells.known_at(i)))
            .collect();
        let mut rows: Vec<u8> = (0..count as u8).collect();
        if count == 1 {
            // +00BC3: one isn't sorted and no row is written, so DS:1044 is what the last text made there left (quirk
            // `single_spell_stale_row`), and picks the spell.
            if rrc_runtime::keeps("single_spell_stale_row") {
                rows[0] = self.texts_first;
            }
        } else {
            // +00C36: the rows 0 on written to DS:1044, which the sort swaps with the names.
            for i in 0..count - 1 {
                for j in i + 1..count {
                    if before(&names[j], &names[i]) {
                        names.swap(i, j);
                        rows.swap(i, j);
                    }
                }
            }
            self.texts_first = rows[0];
        }
        self.open_panel_list(tick, names, Choosing { rows, using: false })
    }

    /// `panel_list` (+25B18) up to its wait, for C's spells and U's items: the panel kept and the list opened. True
    /// when it waits.
    pub(crate) fn open_panel_list(
        &mut self,
        tick: &Tick,
        names: Vec<Vec<u8>>,
        choosing: Choosing,
    ) -> bool {
        // The list machinery's state is the panel's while it runs, the class list's being its own in memory.
        std::mem::swap(&mut self.list, &mut self.panel_list);
        let count = names.len() as u16;
        self.list.texts = names;
        self.list.font = PANEL_FONT;
        self.list.colours = PANEL_COLOURS;
        // +25B48: the pointer off, the screen kept; +31C3D: `button_flags` & FEh; then the list.
        self.drawn.extend([Drawn::PointerOff, Drawn::KeepBuffer]);
        self.buttons.flags &= !1;
        let row = Font::named(PANEL_FONT).byte(0);
        self.open_list(tick, PANEL_LIST, count, row);
        std::mem::swap(&mut self.list, &mut self.panel_list);
        self.choosing = Some(choosing);
        self.run_spell_list(tick, true)
    }

    /// A tick at the panel's list: its poll, and on. True when it closed.
    pub(crate) fn spell_list_tick(&mut self, tick: &Tick) -> bool {
        if self.choosing.is_none() {
            unported("a wait in the spell list the port didn't open (a transplant into it)");
            return false;
        }
        !self.run_spell_list(tick, false)
    }

    /// The list's loop from its wait. True while it still waits.
    fn run_spell_list(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let row = Font::named(PANEL_FONT).byte(0);
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("list_wait", tick, polled, passed) {
                    return true;
                }
                passed += 1;
            }
            polled += 1;
            std::mem::swap(&mut self.list, &mut self.panel_list);
            let polled_row = self.list_poll(tick, PANEL_LIST, row);
            std::mem::swap(&mut self.list, &mut self.panel_list);
            match polled_row {
                None => arrived = true,
                Some(chosen) => {
                    // +25B7B: the screen back, copied.
                    self.drawn.extend([Drawn::PutBackBuffer, Drawn::Copied]);
                    let choosing = self.choosing.take().unwrap_or_default();
                    if chosen != NONE {
                        if choosing.using {
                            let place = choosing.rows.get(usize::from(chosen)).copied();
                            if let Some(place) = place {
                                self.item_used(tick, place);
                            }
                        } else {
                            self.spell_row(tick, chosen, Some(&choosing.rows));
                        }
                    }
                    return false;
                }
            }
        }
    }

    /// `cast_spell`'s end: the row noted (`last_spell`), the spell at its place cast.
    fn spell_row(&mut self, tick: &Tick, chosen: u16, rows: Option<&[u8]>) {
        let place = match rows {
            Some(rows) => rows.get(usize::from(chosen)).copied().unwrap_or_else(|| {
                crate::unported("a row past the list's: the original reads on (DS:1044's)");
                0
            }),
            None => chosen as u8,
        };
        self.spells.last = place;
        // +2A369's DS:050B + the place: past the 162 known, the player's block goes on (quirk `single_spell_stale_row`).
        let place = usize::from(place);
        let number = match self.spells.known.get(place) {
            Some(&number) => number,
            None => self.saved_files().ok().and_then(|(block, _)| block.get(KNOWN + place).copied()).unwrap_or(0),
        };
        self.cast(tick, number);
    }

    /// `+2A429`, `+2A4B3`: `view_click_modes` 0, but the fourth.
    pub(crate) fn clear_click_modes(&mut self) {
        for (i, mode) in self.view.click_modes.iter_mut().enumerate() {
            if i != 3 {
                *mode = 0;
            }
        }
    }

    /// `cast` (+2A40F).
    fn cast(&mut self, tick: &Tick, number: u8) {
        let look = (interface::EDITED_FONT, interface::MARBLE, REFUSAL_COLOUR);
        // The record's +41Ah bit 9 (DS:05BE, the player's): silenced (a spell's effect sets it, +2D143).
        if self.player.record.flags2 & 0x200 != 0 {
            let text = crate::choice::text(SILENCED);
            self.boxed_message(tick, text, look);
            return;
        }
        // +2A429: no mode takes the next click's cell.
        self.clear_click_modes();
        // +2A443: `weapon_type` from what the player wears, whichever the spell.
        self.weapon_type();
        let level = u16::from(self.player.record.level) + 1;
        let cost = self.spells.cost(number) / level;
        if self.player.record.magic < cost {
            let text = crate::choice::text(NOT_ENOUGH);
            self.boxed_message(tick, text, look);
            return;
        }
        self.player.record.magic -= cost;
        // +2A473: what it took, which a right click gives back (`spell_cost_paid`).
        self.spells.cost_paid = cost;
        self.spell_begin(number, level);
    }

    /// `spell_begin` (+29DEA): a free record of `active_spells` (`spell_slot`, +29EB4, its +0Ah 1): the spell (far),
    /// the caster (far), the caster's level + 1 (also DS:1292, for the effects), +14h FFFFh. A spell with a target
    /// waits for a click (`spell_target` +29EC9: not ported); one on the caster goes on at once (`spell_on_caster`
    /// +29F4C, `spell_apply` +2A631: the record's +0Ah bit 0 cleared), to its effects.
    pub(crate) fn spell_begin(&mut self, number: u8, level: u16) {
        let spells = &mut self.spells;
        spells.active.resize(ACTIVE * ACTIVE_SPELLS, 0);
        let Some(slot) = (0..ACTIVE_SPELLS).find(|i| spells.active[i * ACTIVE + 0x0A] & 1 == 0)
        else {
            unported("no free active spell (ACD.EXE+29EB4 goes on past the records)");
            return;
        };
        let (at, segment) = if number & 0x80 != 0 {
            (
                OWN_AT + u16::from(number & 0x7F) * RECORD as u16,
                RECORDS_SEGMENT,
            )
        } else {
            (u16::from(number) * RECORD as u16, RECORDS_SEGMENT)
        };
        let a = &mut spells.active[slot * ACTIVE..(slot + 1) * ACTIVE];
        a[0..2].copy_from_slice(&at.to_le_bytes());
        a[2..4].copy_from_slice(&segment.to_le_bytes());
        a[4..6].copy_from_slice(&PLAYER_RECORD.to_le_bytes());
        a[6..8].copy_from_slice(&DATA_SEGMENT.to_le_bytes());
        a[8..10].copy_from_slice(&level.to_le_bytes());
        // +2AA05.
        spells.level = level;
        a[0x0A..0x0C].copy_from_slice(&1u16.to_le_bytes());
        a[0x14..0x16].copy_from_slice(&0xFFFFu16.to_le_bytes());
        let record = spells.record(number).to_vec();
        let flags = u16::from_le_bytes([record[0x27], record[0x28]]);
        let target = record[TARGET] as i8;
        if flags & 0x80 != 0 || target > 0 {
            // `spell_target` (+29EC9): its text, the record's +0Ah | 20h, `weapon_blocked` the record, DS:0A21 (the
            // view's aim); +29E24: `input_flags`' low byte kept, its 10h off, `weapon_type` none (DS:0D49).
            let (text, aim) = if flags & 0x80 != 0 || target == 2 || target == 4 {
                (TEXT_AIMED, 1)
            } else if target == 1 {
                (TEXT_NEAR, 0)
            } else {
                (TEXT_PLACE, 0xFF)
            };
            self.spells.active[slot * ACTIVE + 0x0A] |= 0x20;
            self.spells.aim = aim;
            self.weapon.blocked = ACTIVE_AT + (slot * ACTIVE) as u16;
            self.status = crate::Status::shown(text, 0xFFFD);
            self.missiles.input_flags = self.movement.input_flags as u8;
            self.movement.input_flags &= 0xFFEF;
            self.weapon.r#type = -1;
            // +2A47D: in a town's streets (location_kind 0), a spell with a target (its +24h above 0) may be seen.
            if self.level.location_kind == 0 && target > 0 {
                self.spell_seen();
            }
            return;
        }
        self.spells.active[slot * ACTIVE + 0x0A] &= 0xFE;
        self.spell_effects(&record, level, crate::spell_effects::Target::Player);
    }
}
