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
}

/// MENU OPTIONS' choice box (+20E25), with DS:1026's font and DS:1036's tiles (marble.cif's).
fn menu_box() -> ChoiceBox {
    ChoiceBox::in_program(MENU_TITLE, MENU_LETTERS, MENU_OPTIONS, STORE_CLIP, crate::interface::MARBLE)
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
        self.store = Some(Store { kind: EQUIPMENT });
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
        unported("the store's stock (ACD.EXE+21343: its file, +20166)");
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
        unported("the store's stock written back (ACD.EXE+20E66)");
        self.store = None;
        self.resting.room = 0xFF;
        self.interface.stale = true;
    }
}
