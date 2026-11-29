//! The random encounters, which the clock's events roll. `+1A1BA` (each minute where the location allows, each hour
//! in the wilderness or while resting): none with NPCs or enemies about, `player_flags` & 200h, or the player on a
//! raised platform (`+1A849`); a chance and a kind by the location (`+1A21A`: DS:6810's chances, 5 on at night or
//! while resting; a town's places their own), at night a festival's two days give 25 (`+1A2A0`); a roll below the
//! chance (`+16EB2`) makes the kind's creatures (`+1A314`, `wake.rs`: kinds past 12 none). `+1A032` (each minute)
//! is a quest's: it rolls only while a quest wants a monster (`+1B8CA`), which isn't ported.

use crate::wake::Waking;
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// DS:6810: the chances by location kind, 5 on at night (or for a dungeon while resting).
const CHANCES: u32 = DS + 0x6810;
/// The player's block's bytes the port carries: DS:0A50 (the wilderness's kind of encounter), DS:0D48 (the town's
/// place); a quest's record (the palaces' jobs, DS:0E6E: 4 of 34h).
const WILD_KIND: usize = 0x0A50;
const TOWN_PLACE: usize = 0x0D48;
const QUEST: usize = 0x34;
/// The town's location kind.
const TOWN: u8 = 4;

impl Arena {
    /// `+1A1BA`: a random encounter's roll.
    pub(crate) fn encounter_roll(&mut self, tick: &rrc_runtime::Tick) {
        if !self.encounters_may() {
            return;
        }
        let night = self.is_night();
        let (chance, kind, night_kind) = self.encounter_odds(night);
        let chance = self.festival_odds(chance);
        if chance == 0 {
            return;
        }
        if self.random.percent() >= chance {
            return;
        }
        let kind = if night_kind { kind + 7 } else { kind };
        self.player.state &= !0x1000;
        // DS:1294 1: the creatures from segment 3276's encounter records (`+1A4CD`).
        if kind > 12 {
            return;
        }
        let quests = self.quests();
        let view = (self.moved.x, self.moved.y);
        let mut blend = None;
        let party = crate::people::party(&self.saved);
        Waking {
            actors: &mut self.actors,
            actor_cells: &mut self.actor_cells,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            player: &mut self.player,
            counts: &mut self.counts,
            level: &mut self.level,
            map: self.map.as_deref_mut().unwrap_or(&mut []),
            floor: self.floor.as_deref().unwrap_or(&[]),
            random: &mut self.random,
            held_items: &mut self.held_items,
            woken_flat: &mut self.woken_flat,
            flats_woken: &mut self.flats_woken,
            drawn_flat_byte: &mut self.drawn_flat_byte,
            view,
            carried: &mut self.saved.enemies,
            party,
            creature_table: &self.spells.creature_table,
            blend: &mut blend,
            inputs: tick.inputs,
            spell_records: (&self.spells.general, &self.spells.own),
            status: &mut self.spells.status,
            effect: &mut self.effect,
            creature_segment: self.spells.creature_segment,
            interface_stale: &mut self.interface.stale,
        }
        .encounter(kind, &quests);
        if let Some((a, b)) = blend {
            self.drawn.push(crate::drawn::Drawn::BlendColours(a, b));
        }
    }

    /// `+1A032`: a quest's encounter: none with NPCs or enemies about, `player_flags` & 200h, on a raised
    /// platform, or in a town's places but its inn (DS:0D48 4) and those from 8 (unless a game was loaded); else
    /// only while a quest wants a monster (`+1B8CA`).
    pub(crate) fn encounter_quest(&mut self) {
        if !self.encounters_may() {
            return;
        }
        let place = self.saved.engine_byte(TOWN_PLACE);
        if self.level.location_kind == TOWN && self.games.loaded_80 == 0 && place != 4 && place < 8
        {
            return;
        }
        if !self.quest_wants_monster() {
            return;
        }
        unported("a quest's monster encounter (ACD.EXE+1A083)");
    }

    /// Both rolls' first checks: no NPCs or enemies active, `player_flags` & 200h clear, and the player not on a
    /// raised platform (`+1A849`: the map's word at the player's cell positive with bytes that differ).
    fn encounters_may(&self) -> bool {
        if self.player.flags & 0x200 != 0 || self.counts.npcs != 0 || self.counts.enemies != 0 {
            return false;
        }
        let word = self
            .map
            .as_deref()
            .and_then(|m| m.get(usize::from(self.player.cell >> 1))) .copied() .unwrap_or_else(|| {
 crate::unported("the player's cell past the map: the original reads on in its segment (the encounters')");
 0
 });
        let [lo, hi] = word.to_le_bytes();
        !(word as i16 > 0 && lo != hi)
    }

    /// `+16F5C`: night, the date's hour before 6 or from 18.
    fn is_night(&self) -> bool {
        let hour = self.clock.date.get(3).copied().unwrap_or(0);
        !(6..0x12).contains(&hour)
    }

    /// `+1A21A`: the chance (DS:6810 by location kind) and the kind of encounter, and whether the kind is night's
    /// (DS:1238 after it: 7 on). A dungeon's (kinds 2, 3) are its own, 5 on while resting, by day; the wilderness's
    /// (1) its kind DS:0A50, 5 on at night, the night's kind at night; kind 0's 6, 5 on at night, by day. A town's
    /// (4) by its place: from 8 as a dungeon's (8 at night's kind 7, only while resting), else none unless a game
    /// was loaded, then 20 (its kind 6, the place 7's 7).
    fn encounter_odds(&self, night: bool) -> (u16, u16, bool) {
        let chance = |at: u8| {
            u16::from(rrc_runtime::original::program().bytes(CHANCES + u32::from(at), 1)[0])
        };
        let resting = self.level.peaceful != 0;
        let dungeon = |at: u8| (chance(if resting { at + 5 } else { at }), 7, false);
        match self.level.location_kind {
            TOWN => {
                let place = self.saved.engine_byte(TOWN_PLACE);
                match place {
                    // DS:1238 is set 1, then the chance's path writes AX's 0 over it.
                    8 if resting => (chance(7), 7, false),
                    8 => (0, 7, true),
                    9.. => dungeon(3),
                    _ if self.games.loaded_80 == 0 => (0, 7, false),
                    7 => (0x14, 7, false),
                    _ => (0x14, 6, false),
                }
            }
            kind @ 2.. => dungeon(kind),
            kind => {
                let (dx, keep_night) = if kind == 1 {
                    (u16::from(self.saved.engine_byte(WILD_KIND)), night)
                } else {
                    (6, false)
                };
                (chance(if night { kind + 5 } else { kind }), dx, keep_night)
            }
        }
    }

    /// `+1A2A0`: at night, on the year's days F3h and 11Bh, a chance there is 25.
    fn festival_odds(&self, chance: u16) -> u16 {
        if chance == 0 || !self.is_night() {
            return chance;
        }
        let day = (self.clock.minutes % 0x7E900) / 0x5A0;
        if day == 0xF3 || day == 0x11B {
            0x19
        } else {
            chance
        }
    }

    /// The quests (DS:0E6E, 4 of 34h): the palaces' jobs.
    fn quests(&self) -> Vec<u8> {
        self.jobs.palace.clone()
    }

    /// `+1B8CA`: the first quest under way (its word at +4: bits 6-7 1) wants a monster unless its kind (bits 9-11)
    /// is 6.
    fn quest_wants_monster(&self) -> bool {
        let quests = self.quests();
        quests
            .as_chunks::<QUEST>()
            .0
            .iter()
            .map(|q| u16::from_le_bytes([q[4], q[5]]))
            .find(|w| (w & 0xC0) >> 6 == 1)
            .is_some_and(|w| (w & 0xE00) >> 9 != 6)
    }
}

/// `+1BADC` (kind 6, its creature at +30h) and `+1BB11` (kind 4, at +2Fh): the first quest under way of that kind
/// is after `creature`.
pub fn quest_after(quests: &[u8], creature: u8, kind: u16, at: usize) -> bool {
    quests
        .as_chunks::<QUEST>()
        .0
        .iter()
        .find(|q| {
            let w = u16::from_le_bytes([q[4], q[5]]);
            (w & 0xC0) >> 6 == 1 && (w & 0xE00) >> 9 == kind
        })
        .is_some_and(|q| q[at] == creature)
}
