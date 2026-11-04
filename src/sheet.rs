//! The character sheet (`character_sheet`, ACD.EXE+254DE: F1, or the bar's portrait), a screen of buttons:
//! `+17634` runs a table of buttons (62h bytes each: x, y, width, height, a key at +59h, a far handler at +5Eh):
//! each round it empties the key queue, waits for the buttons to be let go (`+17761`, no sync point: the late
//! reads say when) unless DS:B7C4 & 4, and polls (`+17731`, the sync point `button_wait`) until a button is down
//! or a key comes; the first button whose key is the key (in capitals) or under the mouse with a button down
//! runs its handler (after the buttons are let go, again unless & 4); DS:B7C4 & 1 ends it.
//!
//! The sheet's first page (the stats) has Next Page (N: the equipment's page, a screen of buttons of its own,
//! `+12FFD`) and Done (Esc). The equipment's page lists the items: a click selects one, a click on the selected
//! one wears it or takes it off (`items.rs`). While the sheet shows, the level's map and floor are written away
//! and freed (`+0A611`), read back as it closes (`+0A6B5`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// A screen of buttons the sheet runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    /// The first page (3276:52B0): Next Page, Done.
    First,
    /// The equipment's page (3276:57D8): the list, its arrows, Drop, Exit, Spellbook.
    Equipment,
}

impl Screen {
    /// Its table in the program and how many buttons.
    fn table(self) -> (u32, usize) {
        match self {
            Screen::First => (0x37A10, 2),
            Screen::Equipment => (0x37F38, 6),
        }
    }
}

/// A button's rectangle and key.
struct Button {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    key: u8,
}

fn buttons(screen: Screen) -> Vec<Button> {
    let (at, n) = screen.table();
    let program = rrc_runtime::original::program();
    (0..n as u32)
        .map(|i| {
            let e = program.u16s(at + 0x62 * i, 4);
            Button {
                x: e[0],
                y: e[1],
                width: e[2],
                height: e[3],
                key: program.bytes(at + 0x62 * i + 0x59, 1)[0],
            }
        })
        .collect()
}

/// DS:B7C4's bits: the screen of buttons ends; its rounds don't wait for the buttons to be let go.
const CLOSE: u8 = 1;
const NO_RELEASE: u8 = 4;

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
    /// DS:B7C4, and as the sheet found it (put back as it closes).
    pub flags: u8,
    pub kept_flags: u8,
    /// The screens of buttons open, the innermost last.
    pub screens: Vec<Screen>,
    /// The level's map and floor, written away while the sheet shows.
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    pub list: List,
}

/// The poll: one more round, or what came (a key, 0 for a button).
enum Polled {
    Again,
    Came(u8),
}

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
            ..Sheet::default()
        };
        sheet.page ^= 1;
        self.sheet = Some(sheet);
        self.enter(Screen::First);
        self.run_sheet(tick, false)
    }

    /// `+17853`: the sheet's backdrop by where the player stands: a cell whose map word's low byte isn't 0, or
    /// one of 23 cells (DS:1951), input_flags | 20h; else, the wilderness or outdoors, & DFh; else by the floor
    /// (DS:12D0, `+178A8`: not ported), & DFh.
    fn sheet_backdrop(&mut self) {
        let word = self.map.as_deref().and_then(|m| m.get(usize::from(self.player.cell / 2))).copied();
        if word.is_some_and(|w| w & 0xFF != 0) {
            self.movement.input_flags |= 0x20;
            return;
        }
        if self.flags.world2 & 0x200 == 0 && self.flags.world & 4 == 0 {
            unported("the sheet's backdrop from the listed cells and the floor (ACD.EXE+1787C, +1789D)");
        }
        self.movement.input_flags &= 0xFFDF;
    }

    /// A tick at the sheet's wait: its poll, and on. True when the sheet closed.
    pub(crate) fn sheet_tick(&mut self, tick: &Tick) -> bool {
        if self.sheet.is_none() {
            unported("a wait in a screen of buttons the port didn't open (a transplant into it)");
            return false;
        }
        self.run_sheet(tick, true)
    }

    /// `+17634`'s start: DS:B7C4's close bit off, the screen pushed.
    fn enter(&mut self, screen: Screen) {
        if let Some(s) = &mut self.sheet {
            s.flags &= !CLOSE;
            s.screens.push(screen);
        }
    }

    /// The rounds of the innermost screen of buttons: from its round's start (`at_wait` false) or its poll. True
    /// when the sheet closed.
    fn run_sheet(&mut self, tick: &Tick, mut at_wait: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut arrived = false;
        loop {
            if !at_wait {
                // +17722: the key queue emptied (+0710E); unless & 4, the buttons let go (+17761).
                crate::editor::empty_key_queue(tick);
                if self.sheet_flags() & NO_RELEASE == 0 {
                    self.buttons_let_go(tick);
                }
                at_wait = true;
                arrived = true;
            }
            if arrived {
                let more = tick.inputs.more_rounds() || tick.spun.is_some_and(|spun| passed < spun);
                if self.reaches("button_wait", tick) || (polled >= 2 && !more) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            let key = match self.button_poll(tick) {
                Polled::Again => {
                    arrived = true;
                    continue;
                }
                Polled::Came(key) => key,
            };
            let Some(screen) = self.sheet.as_ref().and_then(|s| s.screens.last().copied()) else {
                return true;
            };
            let hit = self.button_hit(screen, key);
            if let Some(i) = hit {
                if self.sheet_flags() & NO_RELEASE == 0 {
                    self.buttons_let_go(tick);
                }
                self.button_handler(screen, i, tick);
                // A screen opened by the handler starts its rounds.
                let innermost = self.sheet.as_ref().and_then(|s| s.screens.last().copied());
                if innermost != Some(screen) {
                    at_wait = false;
                    continue;
                }
                // Ended: the screen closes, and what opened it goes on.
                while self.sheet_flags() & CLOSE != 0 {
                    if self.close_screen(tick) {
                        return true;
                    }
                }
            }
            at_wait = false;
        }
    }

    fn sheet_flags(&self) -> u8 {
        self.sheet.as_ref().map_or(0, |s| s.flags)
    }

    /// `+17731`: update_mouse and the joystick's mouse, the pointer drawn and the screen copied (the
    /// presentation's); a button down, or a key from the queue (`+07138`), else round again.
    fn button_poll(&mut self, tick: &Tick) -> Polled {
        self.mouse.update(&mut self.movement.buttons, tick);
        if self.keys.joystick != 0 {
            unported("the joystick moving the mouse (ACD.EXE+2F501)");
        }
        if self.movement.buttons != 0 {
            return Polled::Came(0);
        }
        match crate::editor::take_key(tick) {
            Some(k) if k != 0 => Polled::Came(k),
            _ => Polled::Again,
        }
    }

    /// `+176B5`, `+176CD`: the first button whose key is the key (a small letter as its capital), or with a
    /// button down whose rectangle holds the mouse.
    fn button_hit(&self, screen: Screen, key: u8) -> Option<usize> {
        let key = if key.is_ascii_lowercase() { key - 0x20 } else { key };
        let (x, y) = (self.mouse.x, self.mouse.y);
        buttons(screen).iter().position(|b| {
            (key != 0 && b.key == key)
                || (self.movement.buttons != 0
                    && x >= b.x
                    && y >= b.y
                    && x <= b.x.wrapping_add(b.width)
                    && y <= b.y.wrapping_add(b.height))
        })
    }

    /// `+17761`: update_mouse while a button is down. No sync point: the late reads say when it was let go.
    fn buttons_let_go(&mut self, tick: &Tick) {
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons == 0 {
                return;
            }
            if tick.inputs.read_out("ACD.EXE+09017") {
                unported("a button held through a screen's wait for it to be let go (ACD.EXE+17761)");
                return;
            }
        }
    }

    /// A button's handler, by its screen and place.
    fn button_handler(&mut self, screen: Screen, i: usize, tick: &Tick) {
        match (screen, i) {
            // +126A7: Next Page: the page flipped; 1, the equipment's page (+12FFD).
            (Screen::First, 0) => self.next_page(),
            // +31596: Done, Exit.
            (Screen::First, 1) | (Screen::Equipment, 4) => {
                if let Some(s) = &mut self.sheet {
                    s.flags |= CLOSE;
                }
            }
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
        s.flags |= NO_RELEASE;
        self.enter(Screen::Equipment);
    }

    /// The innermost screen of buttons ended: popped, and what opened it goes on. True when the sheet closed.
    fn close_screen(&mut self, tick: &Tick) -> bool {
        let Some(s) = &mut self.sheet else { return true };
        match s.screens.pop() {
            Some(Screen::Equipment) => {
                // +13016: & 4 off, the buttons let go; +126C0: the page back, DS:B7C4 0, the first page drawn.
                s.flags &= !NO_RELEASE;
                self.buttons_let_go(tick);
                if let Some(s) = &mut self.sheet {
                    s.page ^= 1;
                    s.flags = 0;
                }
                false
            }
            _ => {
                // +1268E: the pointer off, DS:B7C4 as it was; +25515: the level read back (+0A6B5), +24D69.
                let s = self.sheet.take().unwrap_or_default();
                self.map = s.map;
                self.floor = s.floor;
                unported("the level read back as the sheet closes and +24D69 (ACD.EXE+0A6B5)");
                true
            }
        }
    }

    /// `+13406`: a click in the equipment's list: the row under the mouse selected (`+1359E`); a click on the one
    /// selected wears it or takes it off, if the class may use it (`+190B2`) and it fits (`+19144`): `+18F45`, the
    /// weapon's type (`+18C5A`), the figure drawn again; then the buttons let go.
    fn list_clicked(&mut self, tick: &Tick) {
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else { return };
        if list.closes != 0 {
            unported("the equipment list closing on a click (ACD.EXE+1340D)");
            return;
        }
        let old = list.selected;
        self.list_row();
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else { return };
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
                        unported("an item the class can't use: its message (ACD.EXE+134AF, +13520)");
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
