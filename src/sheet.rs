//! The character sheet (`character_sheet`, ACD.EXE+254DE: F1, or the bar's portrait), screens of buttons
//! (`buttons.rs`).
//!
//! The sheet's first page (the stats) has Next Page (N: the equipment's page, a screen of buttons of its own,
//! `+12FFD`) and Done (Esc). The equipment's page lists the items: a click selects one, a click on the selected
//! one wears it or takes it off (`items.rs`). While the sheet shows, the level's map and floor are written away
//! and freed (`+0A611`), read back as it closes (`+0A6B5`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::buttons::{CLOSE, NO_RELEASE, Screen};
use crate::drawn::Drawn;
use crate::{Arena, unported};

/// The equipment's list (DS:1296 on): the item selected (FFh none), the first shown, which list (1, the items),
/// DS:1299, DS:1270, DS:1272, and the entries after the items (DS:126C).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub selected: u8,
    pub top: u8,
    pub mode: u8,
    pub closes: u8,
    pub beyond: u16,
    pub more: u16,
}

/// The sheet as the original's stack and variables hold it: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    /// DS:129B: 1 while the equipment's page shows.
    pub page: u8,
    /// `button_flags` as the sheet found it (+12644: put back as it closes, +1269D).
    pub kept_flags: u8,
    /// The level's map and floor, written away while the sheet shows.
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    pub list: List,
}

/// The first page's buttons' picture (DS:3DD8, `page2.img`).
const PAGE_BUTTONS: u32 = 0x3BA00 + 0x3DD8;

/// How many items a record holds.
const ITEMS: usize = 40;

impl Arena {
    /// `+254DE` (F1): with an item held on the pointer (DS:0620) it is used on the player (`+29CF0`, not ported);
    /// the record's +9 0, nothing. Else the screen black (`+09A98`), `+17853`, the level written away (`+0A611`),
    /// and `+12638`: the screen and record written away (`+12ECF`, without input_flags & 200h), the race's body
    /// read (`+13DA2`), the page 1 then flipped to 0 and drawn (`+126A7`), and its buttons run. True when the
    /// sheet closed in this pass.
    pub(crate) fn open_sheet(&mut self, tick: &Tick) -> bool {
        if self.player.record.damage_low == 0 {
            return true;
        }
        self.sheet_backdrop();
        unported("the files the sheet writes (CHARSHET.$$$, SCREENSV.$$2: +12ECF, +0A611)");
        let mut sheet = Sheet {
            map: self.map.take(),
            floor: self.floor.take(),
            page: 1,
            kept_flags: self.buttons.flags,
            ..Sheet::default()
        };
        sheet.page ^= 1;
        self.sheet = Some(sheet);
        // +12670: the palette faded to black (+16EF2); +126A7, +126CE: the first page drawn.
        self.drawn.push(Drawn::Black);
        self.first_page();
        self.enter(Screen::First);
        self.run_buttons(tick, false)
    }

    /// `+126CE`: the sheet's first page: the pointer off (+126A7's, +126D9), the figure (+12707), `charstat.img`
    /// over it and the texts (+12721), `page2.img` (its buttons), the buffer copied, the sheet's palette (+12FD5).
    fn first_page(&mut self) {
        let page = |at: u32| crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::PointerOff,
            Drawn::Figure(self.figure()),
            Drawn::Picture(page(crate::sheet_page::PAGE), 0x10),
            self.page_texts(),
            Drawn::Picture(page(PAGE_BUTTONS), 0x10),
            Drawn::Copied,
            Drawn::Palette(page(crate::sheet_page::PALETTE)),
        ]);
    }

    /// `+17853`: the sheet's backdrop by where the player stands: a cell whose map word's low byte isn't 0, or
    /// one of 23 cells (DS:1951), input_flags | 20h; else, the wilderness or outdoors, & DFh; else by the floor
    /// (DS:12D0, `+178A8`: not ported), & DFh.
    fn sheet_backdrop(&mut self) {
        let word = self
            .map
            .as_deref()
            .and_then(|m| m.get(usize::from(self.player.cell / 2)))
            .copied();
        if word.is_some_and(|w| w & 0xFF != 0) {
            self.movement.input_flags |= 0x20;
            return;
        }
        if self.flags.world2 & 0x200 == 0 && self.flags.world & 4 == 0 {
            unported(
                "the sheet's backdrop from the listed cells and the floor (ACD.EXE+1787C, +1789D)",
            );
        }
        self.movement.input_flags &= 0xFFDF;
    }

    /// A tick at the sheet's wait: its poll, and on. True when the sheet closed.
    pub(crate) fn sheet_tick(&mut self, tick: &Tick) -> bool {
        if self.sheet.is_none() || self.innermost().is_none() {
            unported("a wait in a screen of buttons the port didn't open (a transplant into it)");
            return false;
        }
        self.run_buttons(tick, true)
    }

    /// A sheet's button's handler, by its screen and place.
    pub(crate) fn sheet_button(&mut self, screen: Screen, i: usize, tick: &Tick) {
        match (screen, i) {
            // +126A7: Next Page: the page flipped; 1, the equipment's page (+12FFD).
            (Screen::First, 0) => self.next_page(),
            // +31596: Done, Exit.
            (Screen::First, 1) | (Screen::Equipment, 4) => self.buttons.flags |= CLOSE,
            (Screen::Equipment, 0) => self.list_clicked(tick),
            (Screen::Equipment, 1) => unported("the equipment list's up arrow (ACD.EXE+1338A)"),
            (Screen::Equipment, 2) => unported("the equipment list's down arrow (ACD.EXE+133D4)"),
            (Screen::Equipment, 3) => unported("Drop (ACD.EXE+13118)"),
            (Screen::Equipment, 5) => unported("the spellbook (ACD.EXE+13CA5)"),
            _ => {}
        }
    }

    /// `+126A7`: the page flipped; now 1, the equipment's page: set up (`+13020`), its buttons with no waits for
    /// the release (& 4); when they end (`+12FFD`'s return, `Arena::close_screen`), the page flipped back,
    /// DS:B7C4 0, and the first page drawn (`+126CE`).
    fn next_page(&mut self) {
        let Some(s) = &mut self.sheet else { return };
        s.page ^= 1;
        if s.page == 0 {
            return;
        }
        // +13020: no list closing, nothing past the items, the items' list, its first selected and shown.
        s.list = List {
            mode: 1,
            ..List::default()
        };
        unported("the equipment list's entries after the items (ACD.EXE+1BB46, +24B6D)");
        self.buttons.flags |= NO_RELEASE;
        self.enter(Screen::Equipment);
    }

    /// A sheet's screen of buttons ended and popped. True when the sheet closed.
    pub(crate) fn sheet_screen_closed(&mut self, screen: Screen, tick: &Tick) -> bool {
        if screen == Screen::Equipment {
            // +13016: & 4 off, the buttons let go; +126C0: the page back, DS:B7C4 0, the first page drawn.
            self.buttons.flags &= !NO_RELEASE;
            self.buttons_let_go(tick);
            if let Some(s) = &mut self.sheet {
                s.page ^= 1;
            }
            self.buttons.flags = 0;
            return false;
        }
        // +1268E: the pointer off, DS:B7C4 as it was; +25515: the level read back (+0A6B5), +24D69.
        let s = self.sheet.take().unwrap_or_default();
        self.buttons.flags = s.kept_flags;
        self.map = s.map;
        self.floor = s.floor;
        unported("the level read back as the sheet closes and +24D69 (ACD.EXE+0A6B5)");
        true
    }

    /// `+13406`: a click in the equipment's list: the row under the mouse selected (`+1359E`); a click on the one
    /// selected wears it or takes it off, if the class may use it (`+190B2`) and it fits (`+19144`): `+18F45`, the
    /// weapon's type (`+18C5A`), the figure drawn again; then the buttons let go.
    fn list_clicked(&mut self, tick: &Tick) {
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else {
            return;
        };
        if list.closes != 0 {
            unported("the equipment list closing on a click (ACD.EXE+1340D)");
            return;
        }
        let old = list.selected;
        self.list_row();
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else {
            return;
        };
        if list.selected == 0xFF {
            unported("a click under the equipment list's rows (ACD.EXE+1350D)");
            return;
        }
        if list.selected == old {
            if list.mode == 0 {
                unported("the other list's entry clicked again (ACD.EXE+1347C)");
                return;
            }
            if self.movement.buttons != 2 {
                if list.beyond != 0 {
                    unported("an entry after the items clicked again (ACD.EXE+134AF)");
                } else {
                    let index = usize::from(list.selected);
                    let class = self.player.record.class & 0x1F;
                    if !self.may_use(index, class) {
                        unported(
                            "an item the class can't use: its message (ACD.EXE+134AF, +13520)",
                        );
                    } else if !self.fits(index) {
                        unported("an item that doesn't fit: its message (ACD.EXE+134B8)");
                    } else {
                        self.wear(index);
                        self.weapon_type();
                    }
                }
            }
        }
        self.buttons_let_go(tick);
    }

    /// `+1359E`: the row under the mouse (61 its first's bottom, 11 apart; as many as the items present and the
    /// entries after them, at most 7) plus the first shown: selected; none, FFh. On it past the items, DS:1270 1
    /// (`+13896`); a right click on an item, its description (`+132C8`).
    fn list_row(&mut self) {
        let present = self
            .player
            .record
            .items
            .iter()
            .take(ITEMS)
            .filter(|i| i.flags & 0x40 != 0)
            .count() as u16;
        let y = self.mouse.y;
        let right = self.movement.buttons == 2;
        let Some(s) = &mut self.sheet else { return };
        let l = &mut s.list;
        if l.mode == 0 {
            unported("the other list's rows (DS:050A, ACD.EXE+135B3)");
        }
        let rows = (present + l.more).min(7);
        let Some(row) = (0..rows).find(|&r| y <= 0x3D + 11 * r) else {
            l.selected = 0xFF;
            return;
        };
        l.selected = (row as u8).wrapping_add(l.top);
        l.beyond = 0;
        if u16::from(l.selected) >= present {
            l.beyond = 1;
            unported("an entry after the items selected (ACD.EXE+13896)");
        }
        if l.mode != 0 && right {
            unported("an item's description on a right click (ACD.EXE+132C8)");
        }
    }
}
