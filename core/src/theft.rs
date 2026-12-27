//! Theft (roadmap phase 5; notes/systems.md, "Theft and the crime"): the equipment store's sTeal (`store_steal`,
//! +21606) and the tavern's Sneak into a Room (+1D5D9) roll the player's chance against the place's level (`+16D39`,
//! `clicks::skill_chance`); a thief who fails is told so, then rolls to get away (`+03F6E`); one caught starts the
//! crime (`+03EBE`): the town's people and enemies gone (`+15BF9`), the keeper and the house's people taken out
//! (`+050B9`), and 15 passes later a call (DS:680F counted down by `+03EFA` in the command keys, DS:67EA the call):
//! the guards'.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::status::{Arg, sprintf};
use crate::store::Polled;
use crate::{Arena, Item, unported};

/// The data segment's texts: "Your inventory is full.", "You are unsuccessful...", "You successfully stole a %s.".
const FULL: u16 = 0x19DE;
const UNSUCCESSFUL: u16 = 0x20FA;
const STOLEN: u16 = 0x8B29;
/// "You are not successful..." (`+20113`).
const NOT_SUCCESSFUL: u16 = 0x8480;
/// The templates of gold stolen from a citizen, one to five pieces (#1379 on), and of a worthless thing (#1384).
const GOLD_STOLEN: u16 = 0x563;
const NOTHING_STOLEN: u16 = 0x568;
/// The crime's call (DS:67EA: `+03F0C`, its segment the code's): "Stop, thief!", the people gone again, the guards
/// (`+14D00`).
const GUARDS_CALLED: u32 = 0x0118_3F0C;
/// The crime's second call (`+03F3B`): "Halt!" (`halt.voc`, DS:1A8E), the people gone again, the guards.
const HALT_CALLED: u32 = 0x0118_3F3B;
const HALT: u16 = 0x1A8E;
/// The passes before it (DS:680F).
const CRIME_PASSES: u8 = 0x0F;
/// The guards' call's voice (DS:1A97, `stpthief.voc`).
const STOP_THIEF: u16 = 0x1A97;
/// The town's place (DS:0D48, the player's block's byte): 8 and 0Bh aren't a crime's.
const TOWN_PLACE: usize = 0x0D48;

/// The crime's call to come (`crime_timer`, DS:680F: the passes left, none at 0; `crime_call`, DS:67EA: the far
/// pointer it calls).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Crime {
    pub timer: u8,
    pub call: u32,
}

/// `+03F50`: seen, when a percent (`+16EAE`) is under 100 less ten times the level, at least 50; a word, unsigned:
/// past level 10 it wraps and the deed is always seen (quirk `spell_seen_chance_wraps`; fixed, 50).
pub(crate) fn seen(random: &mut crate::random::Random, level: u8) -> bool {
    let tenfold = u16::from(level) * 10;
    let chance = if rrc_runtime::keeps("spell_seen_chance_wraps") {
        100u16.wrapping_sub(tenfold).max(0x32)
    } else {
        100u16.saturating_sub(tenfold).max(0x32)
    };
    random.percent() < chance
}

/// `+03F21`: with no enemy in use (DS:0FF9), the crime's second call 15 passes on (DS:680F 0Fh, DS:67EA `+03F3B`).
pub(crate) fn halt_called(crime: &mut Crime, enemies_in_use: u16) {
    if enemies_in_use == 0 {
        *crime = Crime { timer: CRIME_PASSES, call: HALT_CALLED };
    }
}

impl Arena {
    /// `store_steal` (+21606): no free slot (`+177F5`), "Your inventory is full." in a message box (DS:102C's font,
    /// `+1730C`); else the chance against the store's level (DS:13CC, `+16D39`): a roll of 100 at most it steals
    /// (`+2164C`); else the thief failed (`theft_failed`), caught: the store closed.
    pub(crate) fn store_steal(&mut self, tick: &Tick) -> Polled {
        if self.player.record.items.iter().take(0x28).all(|i| i.flags & 0x40 != 0) {
            self.inventory_full_told(tick);
            return self.menu_again(tick);
        }
        let level = self.store.as_ref().map_or(0, |s| s.level);
        let chance = crate::clicks::skill_chance(&self.player.record, level, &mut self.drawn);
        let roll = self.random.percent();
        if roll <= chance as u16 {
            self.stolen(tick);
            return self.menu_again(tick);
        }
        if self.theft_failed(tick, chance) {
            return Polled::Closed;
        }
        self.menu_again(tick)
    }

    /// `+2164C`: a draw of 2, the weapons (1) or the armour (0); a draw among the list's records (`+06EEA`); the item
    /// it makes (`+20971` or `+20822`) named in "You successfully stole a %s." (`+216F6`: DS:102C's font, `+1730C`);
    /// the item made again with the record's price (DS:13FA into DS:1391) into the first free slot (`+20CAC`,
    /// `+20C9A`) and the inventory sorted. The record stays in the stock, a magic one too (quirk
    /// `steal_magic_stays_in_stock`; fixed, taken out as buying takes it).
    fn stolen(&mut self, tick: &Tick) {
        let weapons = self.random.range(0, 2) != 0;
        let Some(s) = &self.store else { return };
        let count = if weapons { s.weapons.len() } else { s.armour.len() } as u16;
        let index = usize::from(self.random.range(0, count));
        let Some(s) = &self.store else { return };
        let list = if weapons { &s.weapons } else { &s.armour };
        let Some(record) = list.get(index).copied() else { return };
        let item = Item::from_record(&crate::making::Choice::from_record(&record).item());
        self.stolen_told(tick, &item);
        if record[1] == 1
            && !rrc_runtime::keeps("steal_magic_stays_in_stock")
            && let Some(s) = &mut self.store
        {
            let list = if weapons { &mut s.weapons } else { &mut s.armour };
            list.remove(index);
        }
        if let Some(slot) = self.player.record.items.iter_mut().take(0x28).find(|i| i.flags & 0x40 == 0) {
            *slot = item;
        }
        self.items_sort();
    }

    /// `+216F6`: "You successfully stole a %s." with the item's name (`item_name`) in a message box (DS:102C's font,
    /// `+1730C`).
    pub(crate) fn stolen_told(&mut self, tick: &Tick, item: &Item) {
        let text = sprintf(&Arena::ds_text(STOLEN), &[Arg::S(crate::using::item_name(item))]);
        self.texts_made(&text);
        self.boxed_message(tick, text, (crate::interface::MENU_FONT, crate::interface::MARBLE, 0x60));
    }

    /// "Your inventory is full." in a message box (DS:102C's font, `+1730C`): the store's (`+21606`) and the guild's
    /// (`+1C66C`).
    pub(crate) fn inventory_full_told(&mut self, tick: &Tick) {
        self.boxed_message(tick, Arena::ds_text(FULL), (crate::interface::MENU_FONT, crate::interface::MARBLE, 0x60));
    }

    /// A thief who failed (`+21617`, `+1D601`, `+1C591`): "You are unsuccessful..." in a message box (DS:1026's font,
    /// `+1730C`), then the roll to get away (`+03F6E`): a roll of 100 below 100 less BX is caught. BX should be the
    /// chance `+16D39` left; the message box leaves its own there, 11h in a town's building (quirk
    /// `theft_escape_by_box_register`: caught 83 times in 100 whatever the chance; fixed, the chance). Caught: the
    /// crime (`+03EBE`), `loaded_flag_80` 1 and the house's people taken out (`+050B9`). True when caught.
    pub(crate) fn theft_failed(&mut self, tick: &Tick, chance: i16) -> bool {
        self.boxed_message(tick, Arena::ds_text(UNSUCCESSFUL), (crate::choice::FONT, crate::interface::MARBLE, 0x60));
        let bx = if rrc_runtime::keeps("theft_escape_by_box_register") {
            if self.level.location_kind != 4 {
                unported("a theft failed outside a town's building: the message box's BX (ACD.EXE+1738D)");
            }
            0x11
        } else {
            chance as u16
        };
        let odds = 100u16.wrapping_sub(bx);
        if self.random.percent() >= odds {
            return false;
        }
        self.crime();
        self.games.loaded_80 = 1;
        self.house_emptied();
        true
    }

    /// `+200B7`: a citizen robbed (pilfering, `+1F7CB`). The level (DS:13CC) 4 less `location_type`; the player's
    /// chance against it (`+16D39`, which makes DS:102C's font current): met, a word of 4E20h or over is a worthless
    /// thing's text (568h), else gold, a draw of 4 and one (quirk `citizen_theft_five_gold_never`: 563h's five texts,
    /// the fifth never drawn), its text 563h on (DS:101C FFh, its codes not filled: they have none); the text
    /// (`+1BCB4` with AX 0, DS:137E 0) in a message box over the view. Missed: the roll to get away (`+03F6E`) with
    /// the chance `+16D39` left in BX (no box between, as a store's has), caught the crime (`+03EBE`), else "You are
    /// not successful..." (DS:8480) in the status line for 0Fh passes.
    pub(crate) fn citizen_robbed(&mut self, tick: &Tick) {
        let level = 4u8.wrapping_sub(self.location.kind);
        // +200BD: DS:13CC the level.
        self.scratch_level = level;
        let chance = crate::clicks::skill_chance(&self.player.record, level, &mut self.drawn);
        if self.random.percent() <= chance as u16 {
            let key = if self.random.word() >= 0x4E20 {
                NOTHING_STOLEN
            } else {
                let draw = if rrc_runtime::keeps("citizen_theft_five_gold_never") { 4 } else { 5 };
                let n = self.random.range(0, draw);
                self.player.gold = self.player.gold.wrapping_add(u32::from(n) + 1);
                GOLD_STOLEN + n
            };
            let text = self.quest_text(tick, key);
            self.boxed_message_over_view(tick, text, (crate::interface::MENU_FONT, crate::interface::MARBLE, 0x60));
            return;
        }
        let odds = 100u16.wrapping_sub(chance as u16);
        if self.random.percent() < odds {
            self.crime();
            return;
        }
        self.status = crate::Status::shown(NOT_SUCCESSFUL, CRIME_PASSES.into());
    }

    /// `+03EBE`: with no enemy active (DS:0FFB), in a town (`world_flags` 4) or a town's building (location kind 4)
    /// but its places 8 and 0Bh (DS:0D48), the people gone (`+15BF9`) and the guards called 15 passes on (DS:680F
    /// 0Fh, DS:67EA `+03F0C`).
    pub(crate) fn crime(&mut self) {
        if self.counts.enemies != 0 {
            return;
        }
        let place = self.saved.engine_byte(TOWN_PLACE);
        if self.flags.world & 4 == 0 && (self.level.location_kind != 4 || place == 8 || place == 0x0B) {
            return;
        }
        self.people_gone();
        self.crime = Crime { timer: CRIME_PASSES, call: GUARDS_CALLED };
    }

    /// `+15BF9`: DS:0FF9 and `active_enemies` 0; the 23 actors gone (4000h), the 8 enemies' (from 15) not gone
    /// before let go first (`+0269E`).
    fn people_gone(&mut self) {
        self.counts.enemies_in_use = 0;
        self.counts.enemies = 0;
        let creatures = self.creatures.as_deref_mut().unwrap_or(&mut []);
        for (i, actor) in self.actors.iter_mut().enumerate().take(0x17) {
            if i >= 15
                && actor.flags & 0x4000 == 0
                && crate::creatures::released(creatures, &mut self.saved.enemies, &mut self.spells.status, actor.data)
            {
                self.interface.stale = true;
            }
            actor.flags |= 0x4000;
        }
    }

    /// `+03EFA`, in the command keys before the hotkeys: the crime's passes counted down; at 0 its call.
    pub(crate) fn crime_countdown(&mut self, tick: &Tick) {
        if self.crime.timer == 0 {
            return;
        }
        self.crime.timer -= 1;
        if self.crime.timer != 0 {
            return;
        }
        match self.crime.call {
            GUARDS_CALLED => self.guards_called(tick, STOP_THIEF),
            HALT_CALLED => self.guards_called(tick, HALT),
            _ => unported("a crime's call neither +03F0C nor +03F3B (DS:67EA)"),
        }
    }

    /// `+2A47D`, a spell waiting for its target cast where `location_kind` is 0 (a town's streets): seen (`+03F50`)
    /// when a percent is under 100 less ten times the level, at least 50 (a word, unsigned: past level 10 it wraps
    /// and the spell is always seen, quirk `spell_seen_chance_wraps`; fixed, 50), then `+03F21`: with no enemy in use
    /// (DS:0FF9) the crime's second call 15 passes on (DS:680F 0Fh, DS:67EA `+03F3B`).
    pub(crate) fn spell_seen(&mut self) {
        if seen(&mut self.random, self.player.record.level) {
            halt_called(&mut self.crime, self.counts.enemies_in_use);
        }
    }

    /// `+03F0C`: "Stop, thief!" (`stpthief.voc`, DS:1A97: `+23CCB`, a sample playing stopped and the VOC started),
    /// the people gone again (`+15BF5`) and the guards (`+14D00`, `people::guards`), placed (`+25D0A`, which ends
    /// with the house's people taken out, `+050B9`).
    fn guards_called(&mut self, tick: &Tick, voice: u16) {
        let name = String::from_utf8_lossy(&Arena::ds_text(voice)).into_owned();
        self.sounds.push(crate::sound::Started {
            sound: 0xFF,
            name,
            cell: self.player.cell,
            volume: None,
            joined: false,
            cut: false,
        });
        self.people_gone();
        let gone = (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8;
        let (province, location_type) = (self.location.province, self.location.kind);
        let view = (self.moved.x, self.moved.y);
        let mut blend = None;
        let party = crate::people::party(&self.saved);
        crate::wake::Waking {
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
            levels_read: &self.spells.levels_read,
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
        }
        .guards(province, location_type, &party, gone);
        // +14D2B: the guards' level at DS:1298, a word: DS:1299 0.
        self.creating.page_there = 0;
    }
}
