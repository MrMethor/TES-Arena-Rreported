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
/// A quest's encounter (`+1A083`): DS:681A's chances (by day, while `peaceful`, unless a game was loaded outside the
/// inn or in a dungeon); DS:681D, the creatures that come only by night (NUL-ended); 3276:4C65, each faction's 23
/// records of three bytes (the creature, how many, a person's level) by the player's level.
const QUEST_CHANCES: u32 = DS + 0x681A;
const NIGHT_CREATURES: u32 = DS + 0x681D;
const QUEST_RECORDS: u32 = 0x32760 + 0x4C65;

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
        // +1A31F: the creatures' level the player's (DS:01AA); while `player_state` & 8000h (a piece of the staff found
        // since), Jagar Tharn's taunt first (`+1F25C`), and shown, DS:12AC 1, 8000h cleared and the level the pieces'
        // count more (+1A345).
        // +1A314: `encounter_taunted` 0 first, while the taunt plays too.
        self.encounter_taunted = 0;
        let mut level = u16::from(self.player.record.level);
        let mut taunted = false;
        if self.player.state & 0x8000 != 0 {
            let pieces = u16::from(self.quest_byte(0x0F77));
            let raised = (level + pieces) & 0xFF;
            let after = crate::cinematic::After::Taunt { kind, level: raised };
            match self.taunt(tick, after) {
                None => {}
                Some(ended) => {
                    self.player.state &= 0x7FFF;
                    if !ended {
                        return;
                    }
                    level = raised;
                    taunted = true;
                }
            }
        }
        self.encounter_made(tick, kind, level, &quests, taunted);
    }

    /// `+1A34E` on: the encounter's creatures at `level`, `taunted` after Jagar Tharn's taunt (DS:12AC).
    pub(crate) fn encounter_made(
        &mut self,
        tick: &rrc_runtime::Tick,
        kind: u16,
        level: u16,
        quests: &[u8],
        taunted: bool,
    ) {
        self.waking(tick, |w| w.encounter(kind, level, quests, taunted));
    }

    /// `f` on the creatures' waking (`wake.rs`), and the blend of colours it asked for drawn after.
    pub(crate) fn waking<R>(&mut self, tick: &rrc_runtime::Tick, f: impl FnOnce(&mut Waking) -> R) -> R {
        let view = (self.moved.x, self.moved.y);
        let mut blend = None;
        let party = crate::people::party(&self.saved);
        let r = f(&mut Waking {
            actors: &mut self.actors,
            actor_cells: &mut self.actor_cells,
            missile_hit: &mut self.missile_hit,
            scratch_level: &mut self.scratch_level,
            texts_first: &mut self.texts_first,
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
            minutes: self.clock.minutes,
            rest_room: &mut self.resting.room,
            taunted: &mut self.encounter_taunted,
            loaded_80: self.games.loaded_80,
            spell_timers: &mut self.spells.timers,
        });
        if let Some((a, b)) = blend {
            self.drawn.push(crate::drawn::Drawn::BlendColours(a, b));
        }
        r
    }

    /// `+1A032`: a quest's encounter: none with NPCs or enemies about, `player_flags` & 200h, on a raised
    /// platform, or in a town's places but its inn (DS:0D48 4) and those from 8 (unless a game was loaded); else
    /// only while a quest wants a monster (`+1B8CA`), `+1A083`.
    pub(crate) fn encounter_quest(&mut self, tick: &rrc_runtime::Tick) {
        if !self.encounters_may() {
            return;
        }
        let place = self.saved.engine_byte(TOWN_PLACE);
        if self.level.location_kind == TOWN && self.games.loaded_80 == 0 && place != 4 && place < 8
        {
            return;
        }
        let Some(job) = self.quest_wanting_monster() else {
            return;
        };
        self.quest_encounter(tick, job);
    }

    /// `+1A083` for the palace's job `job`: DS:1404 one less, and at 0 an encounter tried, then 10 to 29 again
    /// (`+06EEA`). Tried: DS:0F72 the job, DS:123A its faction against it (+22h), DS:1238 night (`+16F5C`); a percent
    /// draw at most DS:681A's chance (10; 15 while `peaceful`; 7, and night, unless a game was loaded, outside the inn
    /// or in a dungeon); a record of 3276:4C65's (three bytes: the creature, how many, a person's level), the faction's
    /// 23 (45h bytes) at the player's level (20 at most) and a draw below 4; by day none of DS:681D's creatures; with
    /// creatures about only another of the first's kind (`+1A430`). Then `player_state` & EFFFh, `peaceful` 0,
    /// DS:1294 1, the record's creatures made (`+1A2E7`), DS:0FFB 1 (enemies active), and the faction's template (506h
    /// + it: `+1BCAC` with AX 0, DS:137E 3Ch, 3276:7387 2) in a message box.
    fn quest_encounter(&mut self, tick: &rrc_runtime::Tick, job: usize) {
        self.quest_countdown = self.quest_countdown.wrapping_sub(1);
        if self.quest_countdown != 0 {
            return;
        }
        self.quest_encounter_tried(tick, job);
        self.quest_countdown = self.random.range(0x0A, 0x1E) as u8;
    }

    fn quest_encounter_tried(&mut self, tick: &rrc_runtime::Tick, job: usize) {
        self.jobs.record = crate::jobs::record_of(true, job);
        let at = job * QUEST;
        let faction = u16::from_le_bytes([self.jobs.palace[at + 0x22], self.jobs.palace[at + 0x23]]);
        let mut night = self.is_night();
        let p = self.random.percent();
        let place = self.saved.engine_byte(TOWN_PLACE);
        let mut row = u16::from(self.level.peaceful != 0);
        if self.games.loaded_80 == 0 && (place != 4 || matches!(self.level.location_kind, 2 | 3)) {
            row = 2;
            night = true;
        }
        let program = rrc_runtime::original::program();
        if p > u16::from(program.bytes(QUEST_CHANCES + u32::from(row), 1)[0]) {
            return;
        }
        let level = u16::from(self.player.record.level).min(0x14).wrapping_add(self.random.below(4));
        let record = QUEST_RECORDS + u32::from(level) * 3 + u32::from(faction) * 0x45;
        let r = program.bytes(record, 3);
        let (creature, count, person) = (r[0], r[1], r[2]);
        if !night {
            let by_night = crate::to_nul(program.bytes(NIGHT_CREATURES, 0x20)).to_vec();
            if by_night.contains(&creature) {
                return;
            }
        }
        if !self.waking(tick, |w| w.joins(creature)) {
            return;
        }
        self.player.state &= 0xEFFF;
        self.level.peaceful = 0;
        self.waking(tick, |w| w.record_made(count, creature, person));
        self.counts.enemies = 1;
        let key = faction.wrapping_add(0x506);
        self.set_template_key(key);
        self.codes_kept.gender = 2;
        let variant = self.template_variant(key);
        let codes = self.job_codes(true, job);
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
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
 unported("the player's cell past the map: the original reads on in its segment (the encounters')");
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
    pub(crate) fn quests(&self) -> Vec<u8> {
        self.jobs.palace.clone()
    }

    /// `+1B8CA`: the first quest under way (its word at +4: bits 6-7 1) wants a monster unless its kind (bits 9-11)
    /// is 6: its index.
    fn quest_wanting_monster(&self) -> Option<usize> {
        let quests = self.quests();
        quests
            .as_chunks::<QUEST>()
            .0
            .iter()
            .map(|q| u16::from_le_bytes([q[4], q[5]]))
            .position(|w| (w & 0xC0) >> 6 == 1)
            .filter(|&i| (u16::from_le_bytes([quests[i * QUEST + 4], quests[i * QUEST + 5]]) & 0xE00) >> 9 != 6)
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
