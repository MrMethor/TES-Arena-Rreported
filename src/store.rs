//! The services (roadmap phase 5; notes/systems.md, "Services"): a click on a building's keeper (`+1F531`, the
//! INF's flat kind 15) runs the building's service by its kind (DS:869B, DS:869F); the equipment store
//! (`equipment_menu`, +20DCE) opens on its MENU OPTIONS choice box (Buy, Sell, Repair, sTeal, Exit).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::{Arena, unported};

/// MENU OPTIONS (DS:8A74), its letters (DS:8A85, "BSRTE") and its options (DS:8A8B).
const MENU_TITLE: u16 = 0x8A74;
const MENU_LETTERS: u16 = 0x8A85;
const MENU_OPTIONS: u16 = 0x8A8B;
/// The clip the store's boxes are laid out in: the world's as the command keys run (the view's, bottom 92h).
const STORE_CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The services by the building's kind (DS:869B): a tavern, a temple, a mages' guild, an equipment store.
const TAVERN: u8 = 4;
const TEMPLE: u8 = 5;
const GUILD: u8 = 7;
const EQUIPMENT: u8 = 6;

/// A service's screen while it is open: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    /// DS:137F: the service's kind (6 the equipment store) while it runs, FFh after.
    pub kind: u8,
    /// DS:12E0: the stock's seed, the keeper's door's place (`+214E2`).
    pub seed: u32,
    /// DS:13CC: the stock's level, and the haggle's margins (DS:13CA, DS:13CB): `+163E7`, `+16438`.
    pub level: u8,
    pub margins: [u8; 2],
    /// The stock (EMS context 18h's 9030:0000 and 07D0h, DS:12C6 and DS:12CF of them): weapons, then armour.
    pub weapons: Vec<crate::making::Record>,
    pub armour: Vec<crate::making::Record>,
    /// The `re` file's entries (DS:76E3, 5 of 18h bytes: the items left to repair), as read.
    pub repairs: Vec<u8>,
}

/// The stock's file names (`+214E2`, DS:8B09 and DS:8B18): the seed in decimal, its first two characters `eq` (the
/// stock) or `re` (the repairs), and the running game's extension (DS:8B05, `.<game_number>`).
fn stock_names(seed: u32, game: u8) -> (String, String) {
    let digits = seed.to_string();
    let rest = &format!("{digits}.{game:02}")[2.min(digits.len() + 3)..];
    (format!("eq{rest}"), format!("re{rest}"))
}

/// `+163E7`: the stock's level: a roll of 0 to 100 against DS:4B72's thresholds picks a pair from the location's
/// type's (DS:4B76 a city's, 4B7E a town's, 4B86 a village's), and a draw between them.
fn stock_level(random: &mut crate::random::Random, location_type: u8) -> u8 {
    let p = rrc_runtime::original::program();
    let roll = random.range(0, 0x65);
    let mut i = 0u32;
    while roll > u16::from(p.bytes(0x3BA00 + 0x4B72 + i, 1)[0]) {
        i += 1;
    }
    let table = match location_type {
        0 => 0x4B76,
        1 => 0x4B7E,
        _ => 0x4B86,
    };
    let pair = p.bytes(0x3BA00 + table + 2 * i, 2);
    random.range(u16::from(pair[0]), u16::from(pair[1])) as u8
}

/// `+16438`: the haggle's margins by the service (DS:137F: a tavern's, an equipment store's, the others'), each the
/// level plus a draw.
fn stock_margins(random: &mut crate::random::Random, kind: u8, level: u8) -> [u8; 2] {
    let (cx, ax) = match kind {
        4 => (random.range(1, 0x65), random.range(0x28, 0x3D)),
        6 => (random.range(1, 0x65), random.range(0x1E, 0x47)),
        _ => (random.range(0x32, 0x65), random.range(0x28, 0x51)),
    };
    [(ax as u8).wrapping_add(level), level.wrapping_add(cx as u8)]
}

/// MENU OPTIONS' choice box (+20E25), with DS:1026's font and DS:1036's tiles (marble.cif's).
fn menu_box() -> ChoiceBox {
    ChoiceBox::in_program(MENU_TITLE, MENU_LETTERS, MENU_OPTIONS, STORE_CLIP, crate::interface::MARBLE)
}

/// `+21454`: a stock's file read back (past its minute): the armour's count and records, then the weapons'.
fn stock_read(file: &[u8]) -> (Vec<crate::making::Record>, Vec<crate::making::Record>) {
    let mut at = 4;
    let mut list = |at: &mut usize| {
        let n = usize::from(file.get(*at).copied().unwrap_or(0));
        *at += 1;
        let records: Vec<crate::making::Record> = (0..n)
            .filter_map(|i| file.get(*at + 13 * i..*at + 13 * i + 13))
            .map(|b| b.try_into().unwrap_or([0; 13]))
            .collect();
        *at += 13 * n;
        records
    };
    let armour = list(&mut at);
    let weapons = list(&mut at);
    (weapons, armour)
}

impl Arena {
    /// `+1F531`, a click on a flat or an NPC the pick didn't take: in a building, a flat of the INF's kind 15 (the
    /// keeper) runs the building's service (DS:869B, its handler from DS:869F; DS:CB5E FFFFh meanwhile, then 0).
    /// True when its screen waits (the pass stops there).
    pub(crate) fn npc_clicked(&mut self, tick: &Tick) -> bool {
        // +1F546: a record among the actors (an NPC), or outdoors: +1F70E (not ported).
        if self.view.pick != crate::clicks::PICKED || self.flags.world & 4 != 0 {
            unported("a click on an NPC or a flat outdoors (ACD.EXE+1F70E)");
            return false;
        }
        if self.level.location_kind != 4 {
            unported("a click on a flat in a dungeon (ACD.EXE+1F569)");
            return false;
        }
        if self.town.building == 1 {
            unported("a click on a flat in a palace (ACD.EXE+1F5D8)");
            return false;
        }
        let kind = (u16::from(self.picked.state).wrapping_sub(self.level.flat_base)) as u8;
        let keeper = self.level.keeper_flat;
        if kind != keeper {
            unported("a click on a building's other flat (ACD.EXE+1F635: +1BCAC, +1FD15)");
            return false;
        }
        match self.town.building {
            EQUIPMENT => self.equipment_menu(tick),
            TAVERN => {
                unported("a tavern's keeper clicked (tavern_menu, ACD.EXE+1D27C)");
                false
            }
            TEMPLE => {
                unported("a temple's keeper clicked (temple_menu, ACD.EXE+1DB98)");
                false
            }
            GUILD => {
                unported("a mages' guild's keeper clicked (guild_menu, ACD.EXE+1C07E)");
                false
            }
            _ => false,
        }
    }

    /// `equipment_menu` (+20DCE): DS:137F 6; with enemies active (DS:0FFB) or DS:680F, closed at once; else the screen
    /// kept (`+16DD6`), the stock and the keeper's greeting (`+21343`), the buttons let go (`+08FC4`), and MENU
    /// OPTIONS in `choice_box`, to its poll. True when it waits.
    fn equipment_menu(&mut self, tick: &Tick) -> bool {
        self.store = Some(Store { kind: EQUIPMENT, ..Default::default() });
        if self.counts.enemies != 0 {
            self.store_closed();
            return false;
        }
        self.store_opened();
        self.mouse.update(&mut self.movement.buttons, tick);
        if !self.open_choice(tick, &menu_box()) {
            self.store_closed();
            return false;
        }
        !self.store_menu_poll(tick, true)
    }

    /// `+21343`: the stock's lists emptied (`+2171D`), the keeper's picture and greeting (`+164A0`, `+1653F`: the
    /// presentation's), the jobs' check (`+1A85E`: DS:0AB0 0, then counted down past its first, quests not ported),
    /// DS:13C9 1 on the service's holiday (`+1638A`) else FFh, and the stock: read back from its file (`eq` and the
    /// door's place, in the running files' folder) when made less than a day before, else drawn with the door's place
    /// as the seed (the game's seed kept): not ported yet.
    fn store_opened(&mut self) {
        unported("the store's greeting and jobs (ACD.EXE+1A85E: +1A8D9, +1A9F9)");
        let holiday = crate::places::holiday(self.clock.minutes).is_some_and(|h| {
            let entry = rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h), 1);
            entry[0] == EQUIPMENT
        });
        self.resting.room = if holiday { 1 } else { 0xFF };
        // +214E2: the seed the door's place (its low byte halved), as the town's list of stores (+157F1) has it.
        let door = self.town.door;
        let seed = u32::from(u16::from_le_bytes([(door as u8) >> 1, (door >> 8) as u8]));
        unported("the town's list of its stores (ACD.EXE+157FF): the door's place taken as found");
        let (eq, re) = stock_names(seed, self.games.number);
        let repairs = rrc_runtime::original::saved(&re).unwrap_or_default();
        let kept = self.random.seed;
        // +2151A: the stock's file, if made less than a day (5A0h minutes) before; else drawn (+21419).
        let file = rrc_runtime::original::saved(&eq).ok().filter(|f| f.len() >= 4);
        let fresh = file.as_ref().filter(|f| {
            let stamp = u32::from_le_bytes([f[0], f[1], f[2], f[3]]);
            self.clock.minutes.wrapping_sub(stamp) < 0x5A0
        });
        self.random.seed = if seed == 0 { 1 } else { seed };
        let level = stock_level(&mut self.random, self.location.kind);
        let margins = stock_margins(&mut self.random, EQUIPMENT, level);
        let (weapons, armour) = match fresh {
            Some(f) => stock_read(f),
            None => crate::making::stock(&mut self.random, level, self.player.record.class & 0x1F),
        };
        self.random.seed = kept;
        self.store = Some(Store {
            kind: EQUIPMENT,
            seed,
            level,
            margins,
            weapons,
            armour,
            repairs,
        });
    }

    /// The sync point of a service's screen's wait.
    pub(crate) fn store_waits_at(&self) -> &'static str {
        "choice_wait"
    }

    /// A tick at the store's wait. True when it closed.
    pub(crate) fn store_tick(&mut self, tick: &Tick) -> bool {
        if self.store.is_none() {
            unported("a wait in a store's screen the port didn't open (a transplant into it)");
            return false;
        }
        self.store_menu_poll(tick, false)
    }

    /// MENU OPTIONS' poll, from its wait on (as the rest's camp box): reached in the pass (`arrived`), it is the
    /// next tick if the hit counts. True when the store closed.
    fn store_menu_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            if let Some(choice) = self.choice_poll(tick, &menu_box()) {
                match choice {
                    // Esc or Exit: the store closed.
                    None | Some(4) => {
                        self.store_closed();
                        return true;
                    }
                    Some(i) => {
                        let what = ["store_buy +210E1", "store_sell +20F1B", "store_repair +1DFEC", "store_steal +21606"];
                        unported(&format!("the store's {} (ACD.EXE)", what[i.min(3)]));
                        self.store_closed();
                        return true;
                    }
                }
            }
            arrived = true;
        }
    }

    /// `+20E46`: the stock written back (`+20E66`: not ported yet), DS:137F and DS:13C9 FFh, the clip and the screen
    /// as they were (`+16DF3`: the presentation's) and the interface drawn again (DS:0D39 | 80h).
    fn store_closed(&mut self) {
        // +20E66: the stock's file: the minute, the armour's count and records, the weapons' count and records.
        if let Some(s) = &self.store {
            let (eq, re) = stock_names(s.seed, self.games.number);
            let mut file = self.clock.minutes.to_le_bytes().to_vec();
            file.push(s.armour.len() as u8);
            file.extend(s.armour.iter().flatten());
            file.push(s.weapons.len() as u8);
            file.extend(s.weapons.iter().flatten());
            if let Err(e) = rrc_runtime::original::save(&eq, &file) {
                unported(&format!("the store's stock written back: {e}"));
            }
            // +1E225: the repairs' file kept if any entry is there, else deleted (+09DC2).
            if s.repairs.chunks(0x18).take(5).any(|e| e.first().is_some_and(|&b| b != 0)) {
                let _ = rrc_runtime::original::save(&re, &s.repairs);
            } else {
                let _ = rrc_runtime::original::delete(&re);
            }
        }
        self.store = None;
        self.resting.room = 0xFF;
        self.interface.stale = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The village's equipment store as the `store` session found it (seed 080Dh, a village, a class 9 player):
    /// level 4, margins 70 and 81, four weapons and seven pieces of leather.
    #[test]
    fn a_village_stores_stock_is_drawn_as_the_original_drew_it() {
        let mut random = crate::random::Random { seed: 0x080D, ..Default::default() };
        let level = stock_level(&mut random, 2);
        let margins = stock_margins(&mut random, EQUIPMENT, level);
        let (weapons, armour) = crate::making::stock(&mut random, level, 9);
        assert_eq!((level, margins), (4, [0x46, 0x51]));
        let kinds: Vec<(u8, u8)> = weapons.iter().map(|r| (r[5], r[7])).collect();
        assert_eq!(kinds, [(1, 1), (2, 5), (3, 10), (0x10, 10)]);
        assert_eq!(armour.len(), 7);
        assert_eq!(armour[0][..8], [0, 0, 0, 2, 0, 1, 0, 0x0F]);
    }
}
