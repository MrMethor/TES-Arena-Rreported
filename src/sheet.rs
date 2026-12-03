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
    /// The level's second map (MAP2), let go with them.
    #[serde(default)]
    pub map2: Option<Vec<u16>>,
    pub list: List,
}

/// The first page's buttons' picture (DS:3DD8, `page2.img`).
const PAGE_BUTTONS: u32 = 0x3BA00 + 0x3DD8;
/// The equipment's page (DS:3E59 `equip.img`), the other list's (DS:3E94 `spellbk.img`, DS:3E89 `equipb.img`).
const EQUIP: u32 = 0x3BA00 + 0x3E59;
const SPELLBOOK: u32 = 0x3BA00 + 0x3E94;
const EQUIP_B: u32 = 0x3BA00 + 0x3E89;
/// The pieces' pictures (DS:3E6D, `0equip.cif`: its first character the gender, +13DA2).
const EQUIP_FILE: u32 = 0x3BA00 + 0x3E6D;

/// A name in the program's data.
fn page_name(at: u32) -> String {
    crate::texts::name(rrc_runtime::original::program().bytes(at, 13))
}
/// The list's rows: x, the first's y, apart.
const LIST_X: u16 = 0x0E;
const LIST_TOP: u16 = 0x32;
const LIST_ROW: u16 = 0x0B;
/// The armour ratings' places (x, y) by the body's places: a man's (DS:5D8D), a woman's (DS:5DA9).
const RATINGS_MAN: u32 = 0x3BA00 + 0x5D8D;
const RATINGS_WOMAN: u32 = 0x3BA00 + 0x5DA9;

/// `+13BEF`: the selected row's outline in A0h, from (0Ch, y - 2): its top to 9Dh, down to (9Ch, y + 10), back to
/// 0Bh, up to the start, each line from where the last ended, the last two a row up.
fn outline(y: u16) -> Drawn {
    let top = y.wrapping_sub(2);
    let bottom = top + 0x0C;
    Drawn::Lines {
        colour: 0xA0,
        lines: vec![
            ((0x0C, top), (0x9D, top)),
            ((0x9D, top), (0x9C, bottom)),
            ((0x9C, bottom - 1), (0x0B, bottom)),
            ((0x0B, bottom - 1), (0x0C, top)),
        ],
    }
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
        // +25500 (+09A98): the screen's clip, which nothing puts back as the sheet closes.
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.sheet_backdrop();
        // The files these write hold no state the port keeps (mapping.toml's `[[file]]`, Rrecreate D233), as at the
        // creation and a level-up: +0A611's TEMPSAVE.$$$ (the level's map and floor, kept in memory here) and
        // SCREENSV.$$2 (the screen and the palette), +12ECF's CHARSHET.$$$ and SAVEFACE.$$$ (the pictures the
        // presentation draws itself).
        // +0A611: the palette kept (+06E3C, DS:A39E) and the screen (+0A69E).
        self.drawn.push(Drawn::KeepScreen);
        self.map_let_go();
        let mut sheet = Sheet {
            map: self.map.take(),
            floor: self.floor.take(),
            map2: self.map2.take(),
            page: 1,
            kept_flags: self.buttons.flags,
            ..Sheet::default()
        };
        sheet.page ^= 1;
        self.sheet = Some(sheet);
        // +12670: the palette faded to black (+16EF2); +126A7, +126CE: the first page drawn.
        self.drawn.push(Drawn::Darkened);
        self.first_page();
        self.enter(Screen::First);
        self.run_buttons(tick, false)
    }

    /// `+126CE`: the sheet's first page: the pointer off (+126A7's, +126D9), the figure (+12707, the pieces worn
    /// with it: +12FEA's +13D25), `charstat.img`
    /// over it and the texts (+12721), `page2.img` (its buttons), the buffer copied, the sheet's palette (+12FD5).
    fn first_page(&mut self) {
        let page = |at: u32| crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
        let pieces = self.pieces_worn();
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::PointerOff,
            Drawn::Figure(self.figure()),
        ]);
        self.drawn.extend(pieces);
        self.drawn.extend([
            Drawn::Picture(page(crate::sheet_page::PAGE), 0x10),
            self.page_texts(),
            Drawn::Picture(page(PAGE_BUTTONS), 0x10),
            Drawn::Copied,
            Drawn::Palette(page(crate::sheet_page::PALETTE)),
        ]);
    }

    /// `+13020`'s drawing: `+13078`, the figure (CHARSHET.$$$, +12F87) kept and `equip.img` over it, the list's
    /// regions kept, the palette; `+13CF1`, the kept figure put back over it with `equip.img` again (the other list's
    /// pictures with DS:129A 0), the face without a helmet, the pants, a cuirass, the shirt, the pieces worn
    /// (`+13D25`), the name, race and class and the level (`+13C35`), the list (`+13708`), the armour's ratings
    /// (`+18FF4`); the buffer copied.
    fn equipment_page(&mut self) {
        let page = |at: u32| crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
        let mut drawn = vec![
            Drawn::PointerOff,
            Drawn::Cleared,
            Drawn::Figure(self.figure()),
            Drawn::Picture(page(EQUIP), 0),
            Drawn::KeepList,
            Drawn::Palette(page(crate::sheet_page::PALETTE)),
        ];
        drawn.extend(self.figure_page());
        drawn.push(Drawn::Copied);
        self.drawn.extend(drawn);
    }

    /// `+13CF1`: the pointer off; the kept figure over the page, the list's region back and `equip.img` again (the
    /// other list's pictures with DS:129A 0: `+13B31`); the face (no helmet), the pants, the shirt and the pieces
    /// worn (`+13D25`); the name, race, class and level (`+13C35`); the pointer off, the list (`+13708`) and the
    /// armour's ratings (`+18FF4`).
    fn figure_page(&self) -> Vec<Drawn> {
        let page = |at: u32| crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
        let worn_armour = self.player.record.items.iter().any(|i| {
            i.flags & 0xC0 == 0xC0 && crate::items::category(i) == 0
        });
        if worn_armour {
            unported("the armour worn on the sheet's figure (ACD.EXE+138CD, +13AC7)");
        }
        let mut drawn = vec![
            Drawn::PointerOff,
            Drawn::Figure(self.figure()),
            Drawn::Picture(page(EQUIP), 0),
        ];
        let list_mode = self.sheet.as_ref().map_or(1, |s| s.list.mode);
        if list_mode == 0 {
            drawn.extend([Drawn::Picture(page(SPELLBOOK), 0), Drawn::Picture(page(EQUIP_B), 0)]);
        }
        drawn.extend(self.pieces_worn());
        let mut names = self.name_texts();
        names.push((0x80, 0x17, (u16::from(self.player.record.level) + 1).to_string().into_bytes()));
        drawn.push(Drawn::Texts {
            font: crate::sheet_page::FONT,
            colour: crate::sheet_page::COLOUR,
            texts: names,
        });
        drawn.push(Drawn::PointerOff);
        drawn.extend(self.equipment_list());
        drawn.extend(self.armour_ratings());
        drawn
    }

    /// `+13D25`'s pieces worn (`+138CD`, each item worn of those present, in order): a weapon, the n-th picture of
    /// `<gender>equip.cif` (DS:3E6D, `+13DA2`; n its kind, or its class from 80h) at its place (`+05828`).
    fn pieces_worn(&self) -> Vec<Drawn> {
        let woman = self.saved.engine_byte(0x01AB);
        let mut file = page_name(EQUIP_FILE);
        file.replace_range(0..1, &char::from(b'0' + woman).to_string());
        let present = self.player.record.items.iter().filter(|i| i.flags & 0x40 != 0).count();
        let mut drawn = Vec::new();
        for item in self.player.record.items.iter().take(present) {
            if item.flags & 0x80 == 0 || crate::items::category(item) != 1 {
                continue;
            }
            if item.flags & 1 != 0 {
                unported("a magic weapon's colours on the sheet's figure (ACD.EXE+1393B, +139FF)");
                continue;
            }
            let n = if item.kind & 0x80 != 0 {
                crate::items::item_class(item.kind).unwrap_or(0) as u8
            } else {
                item.kind
            };
            drawn.push(Drawn::Face(file.clone(), n));
        }
        drawn
    }

    /// `+13708`: the list's rows in DS:102E's font, from the first shown (DS:1297), 7 at most, 0Bh apart from 32h at
    /// x 0Eh: each present item's name (`item_name`) in A0h, 58h if the class may use it (`+190B2`), 55h worn; a magic
    /// one identified 68h (worn 65h); the selected one's outline first (`+13BEF`).
    fn equipment_list(&self) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        let list = self.sheet.as_ref().map(|s| s.list.clone()).unwrap_or_default();
        if list.mode == 0 {
            unported("the sheet's other list (ACD.EXE+1369C)");
            return drawn;
        }
        let items = &self.player.record.items;
        let class = self.player.record.class & 0x1F;
        let top = usize::from(list.top);
        let rows = 7.min(ITEMS.saturating_sub(top));
        for k in 0..rows {
            let index = top + k;
            let y = LIST_TOP + LIST_ROW * k as u16;
            let Some(item) = items.get(index) else { break };
            if item.flags & 0x40 == 0 {
                continue;
            }
            let mut colour = 0xA0;
            if self.may_use(index, class) {
                colour = if item.flags & 0x80 != 0 { 0x55 } else { 0x58 };
            }
            if usize::from(list.selected) == index {
                drawn.push(outline(y));
            }
            if item.flags & 3 == 3 {
                colour = if item.flags & 0x80 != 0 { 0x65 } else { 0x68 };
            }
            let name = if crate::items::category(item) == 3 && item.flags & 2 == 0 {
                unported("an unidentified magic item's name on the sheet (ACD.EXE+13870)");
                Vec::new()
            } else {
                crate::using::item_name(item)
            };
            drawn.push(Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour,
                texts: vec![(LIST_X, y, name)],
            });
        }
        drawn
    }

    /// `+18FF4`: the armour's ratings by the body's places (`+19059`: 10 less a fifth of the place's armour, `+1945C`,
    /// and the record's +4Bh made a percentage), each at its place (DS:5D8D, a woman's DS:5DA9) in 8Ah, then a column
    /// left in C3h.
    fn armour_ratings(&self) -> Vec<Drawn> {
        let r = &self.player.record;
        let program = rrc_runtime::original::program();
        let woman = self.saved.engine_byte(0x01AB) != 0;
        let places = program.u16s(if woman { RATINGS_WOMAN } else { RATINGS_MAN }, 14);
        let bonus = crate::items::percent(r.armour_agility);
        let ratings: Vec<i16> = (0..7u16)
            .map(|place| 10 - crate::items::place_armour(r, place).wrapping_add(bonus) / 5)
            .collect();
        let texts = |dx: u16| {
            ratings
                .iter()
                .enumerate()
                .map(|(i, &v)| (places[2 * i].wrapping_sub(dx), places[2 * i + 1], crate::sheet_page::signed(v)))
                .collect()
        };
        vec![
            Drawn::Texts {
                font: crate::sheet_page::FONT,
                colour: 0x8A,
                texts: texts(0),
            },
            Drawn::Texts {
                font: crate::sheet_page::FONT,
                colour: 0xC3,
                texts: texts(1),
            },
        ]
    }

    /// `+17853`: the sheet's backdrop by where the player stands: a cell whose map word's low byte isn't 0, input_flags
    /// | 20h; else the wilderness or outdoors, & DFh; else the cell an actor's (`+1787C`: among `actor_cells`' 23),
    /// | 20h; else & DFh. What it leaves in DS:12D0 besides (1 outdoors, else by world_flags2 & 10h or the floor's
    /// word at the cell less [9030h] against C00h, `+1789D`) changes nothing: nothing reads it before its other users
    /// (`+2917C`, the stocks' codes) write it.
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
        let outdoors = self.flags.world2 & 0x200 != 0 || self.flags.world & 4 != 0;
        if !outdoors && self.actor_cells.iter().take(0x17).any(|&c| c == self.player.cell) {
            self.movement.input_flags |= 0x20;
            return;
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
        // +13048: DS:126C 0, then `+1BB46` and `+24B6D` count into it the entries after the items and write their
        // texts at DS:1044 (both scratch the mapping ignores): a taken job's (a tavern's or a palace's), the main
        // quest's item (DS:0F7F: Parchment, Tablet piece) and its staff pieces (DS:0F77). With none, nothing more.
        if self.entries_after_items() {
            unported("the equipment list's entries after the items (ACD.EXE+1BB46, +24B6D)");
        }
        self.equipment_page();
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
            self.first_page();
            return false;
        }
        // +1268E: the pointer off, the palette black (+16EF6), DS:B7C4 as it was; +25515: the level read back
        // (+0A6B5): the palette black, the screen back (+0A7A0) and copied (+0946A), the palette faded back to the one
        // kept (+05E3E), the planes' tables built (+0DA8E); +24D69.
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::Darkened,
            Drawn::Black,
            Drawn::ScreenBack,
            Drawn::Copied,
            Drawn::PaletteBack,
        ]);
        let s = self.sheet.take().unwrap_or_default();
        self.buttons.flags = s.kept_flags;
        // +126A0: DS:CD00 FFFFh.
        self.liquid_forgotten();
        self.map = s.map;
        self.map_block(true);
        self.floor = s.floor;
        self.map2 = s.map2;
        let rows = self.level.table_rows(self.steps.bob);
        self.level.tables.build(
            self.flags.world,
            self.player.position.z,
            self.player.angle,
            self.level.wall_height,
            rows,
        );
        self.piles_placed();
        true
    }

    /// Whether the equipment list has entries after the items (`+1BB46`, `+24B6D`): a job taken (`jobs::state` 1) of the
    /// taverns' four (29h bytes each) or the palaces' (34h), the main quest's item held (DS:0F7F) or a staff piece
    /// found (DS:0F77). A taken job of a kind the list leaves out (`+1B49C`) counts too: the note says where.
    fn entries_after_items(&self) -> bool {
        let taken = |jobs: &[u8], size: usize| jobs.chunks_exact(size).any(|r| crate::jobs::state(r) == 1);
        let quest = |at: usize| self.main_quest.get(at).is_some_and(|&b| b != 0);
        taken(&self.jobs.tavern, 0x29) || taken(&self.jobs.palace, 0x34) || quest(1) || quest(9)
    }

    /// `+24D69`, as the sheet closes, but in the wilderness: each of the first `pile_count` piles marked 1 (its +8)
    /// unmarked, copied into `pile_building` (`+07732`) and its cell (+2, the map's byte offset) made a flat of the
    /// level's kind DS:C937 (`level_flat_kinds[3]`), the word 80xxh, in EMS context 6 (put back after).
    fn piles_placed(&mut self) {
        use crate::making::PILE;
        if self.flags.world2 & 0x200 != 0 {
            return;
        }
        let kind = self.level.flat_kinds.get(3).copied().unwrap_or(0);
        for i in 0..usize::from(self.piles.count) {
            let at = i * PILE;
            if self.piles.records.get(at + 8) != Some(&1) {
                continue;
            }
            self.piles.records[at + 8] = 0;
            self.piles.building = self.piles.records[at..at + PILE].to_vec();
            let cell = usize::from(u16::from_le_bytes([self.piles.building[2], self.piles.building[3]]));
            match self.map.as_deref_mut() {
                Some(map) if cell % 2 == 0 && cell / 2 < map.len() => map[cell / 2] = 0x8000 | u16::from(kind),
                _ => unported("a pile placed off the map's words (ACD.EXE+24DBC)"),
            }
        }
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
                        // +13470: the figure's page drawn again (+13CF1).
                        let page = self.figure_page();
                        self.drawn.extend(page);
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
        let before = l.selected;
        l.selected = (row as u8).wrapping_add(l.top);
        l.beyond = 0;
        // +135E1: another row selected: the pointer off and the list's region back (`+13B02`), the pointer off again
        // and its rows (`+13708`).
        let moved = l.selected != before;
        if u16::from(l.selected) >= present {
            l.beyond = 1;
            unported("an entry after the items selected (ACD.EXE+13896)");
        }
        if l.mode != 0 && right {
            unported("an item's description on a right click (ACD.EXE+132C8)");
        }
        if moved {
            let mut drawn = vec![Drawn::PointerOff, Drawn::ListPutBack, Drawn::PointerOff];
            drawn.extend(self.equipment_list());
            self.drawn.extend(drawn);
        }
    }
}
