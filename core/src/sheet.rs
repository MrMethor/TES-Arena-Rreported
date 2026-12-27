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
/// DS:1270, DS:1272, and the entries after the items (DS:126C).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub selected: u8,
    pub top: u8,
    pub mode: u8,
    pub beyond: u16,
    pub more: u16,
    /// DS:1272: the staff pieces' entry selected (`+13896`).
    #[serde(default)]
    pub pieces: u16,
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
    /// DS:12D0 as `sheet_backdrop` left it: 1 where a dropped item would be lost (outdoors, in water, a floor's word
    /// at C00h or more past the page frame), which Drop reads (`+1315C`).
    #[serde(default)]
    pub backdrop: u8,
    /// Drop's question, or a spell's page's Delete's, while it waits (`+16229`'s choice box): the item dropped, or
    /// the spell deleted, on its yes.
    #[serde(default)]
    pub asking: Option<crate::choice::ChoiceBox>,
    /// A spell's page shown from the spellbook's list (`+16B11`) while it waits (`sheet_spell_wait`): the number of
    /// the spell whose record it shows (DS:1280's far pointer).
    #[serde(default)]
    pub spell_page: Option<u8>,
    /// The page's copy of the record's name (DS:581A, 21h bytes) as `spell_page` copied it (+181E3).
    #[serde(default)]
    pub page_name: Vec<u8>,
    /// The page's name in its editor (`+17F3D`) while it runs.
    #[serde(default)]
    pub editor: Option<crate::editor::Running>,
}

/// The first page's buttons' picture (DS:3DD8, `page2.img`).
const PAGE_BUTTONS: u32 = 0x3BA00 + 0x3DD8;
/// The equipment's page (DS:3E59 `equip.img`), the other list's (DS:3E94 `spellbk.img`, DS:3E89 `equipb.img`).
const EQUIP: u32 = 0x3BA00 + 0x3E59;
const SPELLBOOK: u32 = 0x3BA00 + 0x3E94;
const EQUIP_B: u32 = 0x3BA00 + 0x3E89;
/// The pieces' pictures (DS:3E6D, `0equip.cif`: its first character the gender, +13DA2).
const EQUIP_FILE: u32 = 0x3BA00 + 0x3E6D;
/// An Argonian's helm's extra (DS:3E78, `mliz?.img`: the helm's hand's digit at its fifth character, +139F6).
const LIZARD_HELM: u32 = 0x3BA00 + 0x3E78;
/// The 30 colours of the face under a helm (3276:5750) and each race's 30 for them (3276:576E's words, 0 none).
const FACE_COLOURS: u32 = 0x32760 + 0x5750;
const RACE_FACES: u32 = 0x32760 + 0x576E;

/// `+17619` with BX 7 for an Argonian's helm (quirk `argonian_helm_block_leaks`): kept, a block of the picture's
/// size (`+09CD6`: w x h + 8 bytes in paragraphs, and its header's) counted as the heap's for good; fixed, none. True
/// past what the heap had free.
fn helm_block_left(leaked: &mut u32, (w, h): (u16, u16)) -> bool {
    if !rrc_runtime::keeps("argonian_helm_block_leaks") {
        return false;
    }
    let bytes = w.wrapping_mul(h).wrapping_add(8);
    crate::guild::heap_block_left(leaked, ((u32::from(bytes) + 0xF) >> 4) + 1)
}

/// The instructions a switch of the equipment page's list took the original (sheetspells: 0.42 s of an 8 million a
/// second PC between the click's poll and the page copied).
const SWITCHED: u64 = 3_400_000;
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
/// How many spells the book holds (DS:050B on).
const BOOK: usize = 0xA0;
/// Drop's texts, in segment 3276h: "There is no room to drop this here.", "This item will be lost here.\rDrop
/// anyway?", "This item can't be dropped.", "Do you wish to drop\rthe %s?".
const TEXTS: u32 = 0x32760;
const NO_ROOM: u32 = TEXTS + 0x5A4F;
const LOST_HERE: u32 = TEXTS + 0x5A24;
const CANT_DROP: u32 = TEXTS + 0x5AAE;
const DROP_ASK: u32 = TEXTS + 0x3C08;
/// A potion's row: "%s (%d)".
const POTION_COUNT: u32 = TEXTS + 0x5B6D;
/// "This item can't be equipped.", "%ss cannot equip this item.", "You can only equip one %s."
const CANT_EQUIP: u32 = TEXTS + 0x5A90;
const CLASS_CANT: u32 = TEXTS + 0x3BEB;
const ONLY_ONE: u32 = TEXTS + 0x5A74;
/// Drop with none selected: "Drop what?".
const DROP_WHAT: u32 = TEXTS + 0x5ACB;
/// Spellbook's refusal: "You are not a spellcaster!".
const NOT_A_CASTER: u32 = TEXTS + 0x5AD7;
/// The description's texts (3276): the weight (its second byte made `s` for a fraction's text, `+1981E`), the
/// condition, a weapon's and armour's line, a magic item's charges, its effect, armour's line without a weight, uses,
/// a potion's.
const WEIGHT: u32 = TEXTS + 0x6CC3;
const CONDITION: u32 = TEXTS + 0x6CCB;
const DAMAGE: u32 = TEXTS + 0x6CDA;
const ARMOUR_RATING: u32 = TEXTS + 0x6CF4;
const CHARGES: u32 = TEXTS + 0x6D09;
const PLUS_TO: u32 = TEXTS + 0x6D1C;
const RATING_NO_WEIGHT: u32 = TEXTS + 0x6D27;
const USES: u32 = TEXTS + 0x6D40;
const FRAGILE: u32 = TEXTS + 0x6D53;
/// The condition's steps in percent (DS:5DEA, 7) and their texts (DS:5DF1); the attributes' names (DS:2B00); the
/// weights below 100h (DS:2413) and their texts (DS:2419).
const CONDITION_STEPS: u32 = 0x3BA00 + 0x5DEA;
const CONDITION_TEXTS: u32 = 0x3BA00 + 0x5DF1;
const ATTRIBUTE_NAMES: u32 = 0x3BA00 + 0x2B00;
const FRACTIONS: u32 = 0x3BA00 + 0x2413;
const FRACTION_TEXTS: u32 = 0x3BA00 + 0x2419;
/// A thief's plural's stem (DS:3E82), the classes' names (DS:2A62), the magic items' kinds by their hand (DS:1DD1, 2028).
const THIEVE: u32 = 0x3BA00 + 0x3E82;
const CLASS_NAMES: u32 = 0x3BA00 + 0x2A62;
const KINDS: u32 = 0x3BA00 + 0x1DD1;
const KINDS_HANDED: u32 = 0x3BA00 + 0x2028;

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
        let backdrop = self.sheet_backdrop();
        // The files these write hold no state the port keeps (mapping.toml's `[[file]]`, Rrecreate D233), as at the
        // creation and a level-up: +0A611's TEMPSAVE.$$$ (the level's map and floor, kept in memory here) and
        // SCREENSV.$$2 (the screen and the palette), +12ECF's CHARSHET.$$$ and SAVEFACE.$$$ (the pictures the
        // presentation draws itself).
        // +0A611: the palette kept (+06E3C, DS:A39E) and the screen (+0A69E).
        self.drawn.push(Drawn::KeepScreen);
        self.map_let_go();
        // +1264A: without input_flags & 200h (a game loaded from the main menu), +12ECF writes the figure and the
        // face away and sets it.
        self.movement.input_flags |= 0x200;
        let mut sheet = Sheet {
            map: self.map.take(),
            floor: self.floor.take(),
            map2: self.map2.take(),
            page: 1,
            kept_flags: self.buttons.flags,
            backdrop,
            ..Sheet::default()
        };
        sheet.page ^= 1;
        self.sheet = Some(sheet);
        // +12669: DS:103A's tiles made current. +12670: the palette faded to black (+16EF2); +126A7, +126CE: the first
        // page drawn.
        self.drawn.extend([Drawn::Tiles(crate::interface::MARBLE2), Drawn::Darkened]);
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
        self.page_texts_made();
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
            Drawn::KeepMessage,
            Drawn::Palette(page(crate::sheet_page::PALETTE)),
        ];
        drawn.extend(self.figure_page());
        drawn.push(Drawn::Copied);
        self.drawn.extend(drawn);
    }

    /// `+13CF1`: the pointer off; the kept figure over the page, the list's region back and `equip.img` again (the
    /// other list's pictures with DS:129A 0: `+13B31`); the face (none under a helm), the pants, the greaves, the shirt
    /// and the pieces worn (`+13D25`); the name, race, class and level (`+13C35`); the pointer off, the list (`+13708`)
    /// and the armour's ratings (`+18FF4`).
    fn figure_page(&mut self) -> Vec<Drawn> {
        let page = |at: u32| crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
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
        // The last text made in DS:1044: the last rating's (`+16235`).
        let last = self.ratings().last().map(|&v| crate::sheet_page::signed(v));
        self.texts_made(&last.unwrap_or_default());
        drawn
    }

    /// `+13D25`'s pieces: the greaves under the shirt (the figure's, `+13AC7`) first, then each item worn of those
    /// present, in order, by `+138CD`, but plain greaves (kind 2 of category 0, `+13D91`; greaves of a kind from 80h
    /// are drawn again over the shirt); a plain helm (kind 5 of category 0, not of a material) with its race's extras
    /// after it (`+13960`). A magic piece of a material leaves its picture's header over DS:12A8 on (`piece_header`).
    pub(crate) fn pieces_worn(&mut self) -> Vec<Drawn> {
        let greaves = self.worn_like(2, 0).and_then(|i| self.player.record.items.get(i)).cloned();
        if let Some(p) = greaves.and_then(|item| self.piece(&item)) {
            self.piece_header(&p);
        }
        let present = self.player.record.items.iter().filter(|i| i.flags & 0x40 != 0).count();
        let mut drawn = Vec::new();
        for index in 0..present {
            let Some(item) = self.player.record.items.get(index).cloned() else { break };
            if item.flags & 0x80 == 0 || (item.kind == 2 && crate::items::category(&item) == 0) {
                continue;
            }
            let Some(p) = self.piece(&item) else { continue };
            self.piece_header(&p);
            let plain = p.material.is_none();
            drawn.push(Drawn::Piece(p));
            if plain && item.kind == 5 && crate::items::category(&item) == 0 {
                drawn.extend(self.helm_extras(&item));
            }
        }
        drawn
    }

    /// `+138CD`: a worn piece on the figure, the n-th picture of `<gender>equip.cif` (DS:3E6D, `+13DA2`) at its place
    /// (`+05828`): a weapon's n its kind (from 80h its class, `+18ED6`); armour's its class from 12h, 0Bh more for
    /// chain (its hand 1), 7 more again for plate (`+13AE8`); category 2 none. A magic one of a material (+10h not FFh,
    /// DS:12A4) is drawn in its material's colours (`+1393B`, `+139FF`: `interface::piece`).
    pub(crate) fn piece(&self, item: &crate::Item) -> Option<crate::sheet_page::Piece> {
        let woman = self.saved.engine_byte(0x01AB);
        let mut file = page_name(EQUIP_FILE);
        file.replace_range(0..1, &char::from(b'0' + woman).to_string());
        let class = if item.kind & 0x80 != 0 {
            crate::items::class_word(item.kind) as u8
        } else {
            item.kind
        };
        let n = match crate::items::category(item) {
            2 => return None,
            1 => class,
            _ => {
                let hand = crate::items::hand(item);
                let more = match hand {
                    0 => 0,
                    1 => 0x0B,
                    _ => 0x12,
                };
                class.wrapping_add(0x12 + more)
            }
        };
        let material = (item.flags & 1 != 0 && item.material != 0xFF).then_some(item.material);
        if material.is_some_and(|m| m > 7) {
            unported("a magic piece of a material past 7 on the sheet's figure (ACD.EXE+13A4B: past DS:3EA0's eight)");
        }
        Some(crate::sheet_page::Piece { file, n, material })
    }

    /// `+1393B`: a magic piece's picture's header (its x, y, width and height) copied to DS:12A8 on, the picture's
    /// bytes to DS:929E on (`collision_grid` and past it, `save_names` with a long one: scratch and what the slot list
    /// reads again). Its width lands on `encounter_taunted` (DS:12AC), which an encounter's creatures (`+1A314`) and a
    /// person's armour (`+26ED6`) set before they read it; its height on DS:12AE, the level-up's 50 points' flag
    /// (`+1297D` sets it before it is read) and the high byte a person's leather cuirasses are tested with (`+26D37`).
    fn piece_header(&mut self, p: &crate::sheet_page::Piece) {
        if p.material.is_none() {
            return;
        }
        if let Some(img) = crate::interface::nth_face(&p.file, p.n) {
            self.encounter_taunted =
                u16::from_le_bytes([img.get(4).copied().unwrap_or(0), img.get(5).copied().unwrap_or(0)]);
        }
    }

    /// `+13960`, after a plain helm: by the race (DS:01A8). An Argonian's (7, `+139F0`): `mliz?.img` (DS:3E78, the
    /// helm's hand's digit written at DS:3E7C) by `+17619` with BX still the race, 7 (quirk `argonian_helm_block_leaks`;
    /// fixed, 4 as the shirt's): with 1 a block of the picture's size is allocated (`+09CD6`) for the screen under it
    /// (DS:A83E), which nothing frees, and with 2 the file is read where ES:DI were left, DS:0000 (the run-time's name,
    /// start-up words and saved vectors, which nothing reads again: changes nothing the game does). Races 1, 3 and 4
    /// (`+1397C`): the face under the helm through a table (DS:929E: every colour its own but the 30 of 3276:5750, made
    /// the race's 30 from 3276:576E's word), a man's at (F4h, 13h), 13h by 17h, a woman's at (ECh, 12h), 0Fh by 0Fh
    /// (`+09D84`).
    fn helm_extras(&mut self, item: &crate::Item) -> Vec<Drawn> {
        let program = rrc_runtime::original::program();
        match self.player.record.race {
            7 => {
                let mut name = page_name(LIZARD_HELM);
                name.replace_range(4..5, &char::from(b'0'.wrapping_add(crate::items::hand(item))).to_string());
                let kept = rrc_runtime::keeps("argonian_helm_block_leaks");
                if kept {
                    let img = crate::textures::picture(&name);
                    let word = |at: usize| {
                        u16::from_le_bytes([img.get(at).copied().unwrap_or(0), img.get(at + 1).copied().unwrap_or(0)])
                    };
                    if helm_block_left(&mut self.heap_leaked, (word(4), word(6))) {
                        unported(
                            "an Argonian's helms on the figure left more of the heap allocated than the village's guild \
                             had free (the port has no heap: where the original's allocations fail is not known)",
                        );
                    }
                }
                vec![Drawn::Picture(name, if kept { 7 } else { 4 })]
            }
            race @ (1 | 3 | 4) => {
                let mut table: Vec<u8> = (0..=255).collect();
                let at =
                    u16::from_le_bytes(program.bytes(RACE_FACES + 2 * u32::from(race), 2).try_into().unwrap_or([0; 2]));
                let colours = program.bytes(0x32760 + u32::from(at), 30);
                for (&entry, &colour) in program.bytes(FACE_COLOURS, 30).iter().zip(colours) {
                    table[usize::from(entry)] = colour;
                }
                let (x, y, size) = if self.saved.engine_byte(0x01AB) != 0 {
                    (0xEC, 0x12, (0x0F, 0x0F))
                } else {
                    (0xF4, 0x13, (0x13, 0x17))
                };
                vec![Drawn::Through { x, y, size, table }]
            }
            _ => Vec::new(),
        }
    }

    /// `+13D25`'s figure: no face under a helm (a worn item of class 5 and category 0, `+18D9A`), and greaves (class
    /// 2, `+13AC7`) between the pants and the shirt.
    pub(crate) fn figure_worn(&self, figure: &mut crate::sheet_page::Figure) {
        figure.helmed = self.worn_like(5, 0).is_some();
        figure.greaves =
            self.worn_like(2, 0).and_then(|i| self.player.record.items.get(i)).and_then(|item| self.piece(item));
    }

    /// `+13708`: the list's rows in DS:102E's font, from the first shown (DS:1297), 7 at most, 0Bh apart from 32h at
    /// x 0Eh: each present item's name (`item_name`) in A0h, 58h if the class may use it (`+190B2`), 55h worn; a magic
    /// one identified 68h (worn 65h); the selected one's outline first (`+13BEF`).
    fn equipment_list(&self) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        let list = self.sheet.as_ref().map(|s| s.list.clone()).unwrap_or_default();
        if list.mode == 0 {
            return self.spell_list(&list);
        }
        let items = &self.player.record.items;
        let class = self.player.record.class & 0x1F;
        let top = usize::from(list.top);
        let rows = 7.min(ITEMS.saturating_sub(top));
        let mut shown = 0u16;
        for k in 0..rows {
            let index = top + k;
            let y = LIST_TOP + LIST_ROW * k as u16;
            let Some(item) = items.get(index) else { break };
            if item.flags & 0x40 == 0 {
                continue;
            }
            shown += 1;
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
            // +13870: a potion (category 3) without flags 2 by its name and count, "%s (%d)" (3276:5B6D), +1 its
            // count less one.
            let name = if crate::items::category(item) == 3 && item.flags & 2 == 0 {
                use crate::status::{Arg, sprintf};
                let count = item.count.wrapping_add(1) as i16;
                sprintf(&crate::choice::text(POTION_COUNT), &[Arg::S(crate::using::item_name(item)), Arg::D(count)])
            } else {
                crate::using::item_name(item)
            };
            drawn.push(Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour,
                texts: vec![(LIST_X, y, name)],
            });
        }
        // +137F1: fewer than 7 items shown, the entries after them (DS:1044, `+1BB46` and `+24B6D` again), from the
        // first, in the rows left, in A0h, 0Bh apart from a pixel below the next item row's (33h); the selected one's
        // outline after its text.
        if shown != 7 {
            let entries = self.list_entries();
            let rows = usize::from(7 - shown).min(entries.len());
            for (k, text) in entries.into_iter().take(rows).enumerate() {
                let row = shown + k as u16;
                let y = LIST_TOP + 1 + LIST_ROW * row;
                drawn.push(Drawn::Texts {
                    font: crate::interface::TEENY_FONT,
                    colour: 0xA0,
                    texts: vec![(LIST_X, y, text)],
                });
                if (row as u8).wrapping_add(list.top) == list.selected {
                    drawn.push(outline(y));
                }
            }
        }
        drawn
    }

    /// `+1369C`: the other list (DS:129A 0), the player's spells (DS:050B on, DS:050A of them, `known_spells`): from the
    /// first shown, 7 at most (with the first shown from 9Fh, A0h less it), 0Bh apart from 32h at x 0Eh, each spell's
    /// name (`spell_name`) in 53h, the selected one's outline first (in A0h, `+13BEF`).
    fn spell_list(&self, list: &List) -> Vec<Drawn> {
        let mut rows = u16::from(self.player.record.spells);
        if rows >= 7 {
            rows = 7;
            if list.top >= 0x9F {
                if list.top >= 0xA0 {
                    unported("the spell list from its A0h-th row: 65536 rows or more drawn (ACD.EXE+136B6)");
                    return Vec::new();
                }
                rows = 0xA0 - u16::from(list.top);
            }
        }
        let mut drawn = Vec::new();
        for k in 0..rows {
            let index = u16::from(list.top) + k;
            let y = LIST_TOP + LIST_ROW * k;
            if list.selected == index as u8 {
                drawn.push(outline(y));
            }
            let number = self.spells.known.get(usize::from(index)).copied().unwrap_or_else(|| {
                unported("a spell row past known_spells (ACD.EXE+136E6)");
                0
            });
            drawn.push(Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour: 0x53,
                texts: vec![(LIST_X, y, self.spells.name(number))],
            });
        }
        drawn
    }

    /// `+13CA5`: Spellbook: a class that casts (the class byte's 20h) has the list switched between the items (1) and
    /// its spells (0, DS:129A), the first row selected and shown, and the page drawn again (`+13CF1`); another "You
    /// are not a spellcaster!" (3276:5AD7) in a message box (`+1730C`) in the font and the colour the page left and its
    /// tiles (marble2.cif's).
    fn spellbook_clicked(&mut self, tick: &Tick) {
        if self.player.record.class & 0x20 == 0 {
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE2, crate::CURRENT_COLOUR);
            self.boxed_message(tick, crate::choice::text(NOT_A_CASTER), look);
            return;
        }
        let Some(s) = &mut self.sheet else { return };
        s.list.mode ^= 1;
        s.list.selected = 0;
        s.list.top = 0;
        self.list_marks_drawn();
        // The page's rounds don't wait for the buttons (DS:B7C4 & 4, for the list's arrows), so the list goes on being
        // switched while the button is held, and which it is left at is where it is let go (quirk
        // `spellbook_flips_while_held`). Kept, a switch takes the page's drawing; fixed, it is one a click.
        if rrc_runtime::keeps("spellbook_flips_while_held") {
            self.drawn.push(Drawn::Stays(SWITCHED));
        }
        let page = self.figure_page();
        self.drawn.extend(page);
        if !rrc_runtime::keeps("spellbook_flips_while_held") {
            self.drawn.push(Drawn::Copied);
            self.buttons_let_go(tick);
        }
    }

    /// The rows in the list shown: the items present and the entries after them (DS:129D, DS:126C), or the spells
    /// (DS:050A) in the other list.
    fn list_rows(&self, list: &List, present: u16) -> u16 {
        if list.mode == 0 { u16::from(self.player.record.spells) } else { present.wrapping_add(list.more) }
    }

    /// `+135FF`: the selected row's marks: past the items present (in a byte), DS:1270 1 (`beyond`), and with staff
    /// pieces the last entry theirs, DS:1272 (`pieces`, `+13896`: the entries and the items present added in a byte,
    /// DS:126C's high byte kept, against the selected + 1). Whichever list is shown.
    fn list_marks(&mut self, present: u16) {
        let pieces = self.main_quest.get(1).copied().unwrap_or(0);
        let Some(s) = &mut self.sheet else { return };
        let l = &mut s.list;
        l.beyond = 0;
        l.pieces = 0;
        if u16::from(l.selected) >= present {
            l.beyond = 1;
            if pieces != 0
                && u16::from((l.more as u8).wrapping_add(present as u8)) | (l.more & 0xFF00)
                    == u16::from(l.selected) + 1
            {
                l.pieces = 1;
            }
        }
    }

    /// `+13708` drawing the list first sets DS:1270 and DS:1272 to 0 (quirk `list_drawing_forgets_entry`: a row's click
    /// marks them again after it, an arrow, Spellbook, an item worn or dropped don't, so an entry selected is taken
    /// for an item); the fix marks them by the row selected (none, neither).
    fn list_marks_drawn(&mut self) {
        if rrc_runtime::keeps("list_drawing_forgets_entry") {
            if let Some(s) = &mut self.sheet {
                (s.list.beyond, s.list.pieces) = (0, 0);
            }
            return;
        }
        let present = self.player.record.items.iter().take(ITEMS).filter(|i| i.flags & 0x40 != 0).count() as u16;
        if self.sheet.as_ref().is_some_and(|s| s.list.selected == 0xFF) {
            if let Some(s) = &mut self.sheet {
                (s.list.beyond, s.list.pieces) = (0, 0);
            }
            return;
        }
        self.list_marks(present);
    }

    /// `+1BB46` and `+24B6D`: the equipment list's entries after the items, as they write them one after another at
    /// DS:1044. Each taken job (state 1) of the taverns' four (DS:0DCA): of kind 3 its person (`+1BC4F`); of kind 0,
    /// or another with its flags' 20h, its item (3276:4A58's (+1B4A6 kind × 10 + its +6)-th, the first letter less 20h:
    /// `+1BC97`). Of the palaces' four (DS:0E6E): kind 6 none; 3, or 5 with 20h, its person; 4 with 20h a name of its
    /// race (`%nc`'s seed) with its last letter lost under " the " (a Nord's ends past its NUL, so keeps it) and its
    /// class (DS:2A62's (+2Fh - 18h)-th); 0, or another with 20h, its item (3276:4A3B's +6-th, as the taverns').
    /// Then the main quest's item (DS:0F7F) by the staff pieces' count (DS:4C12's DS:0F77-th) and those pieces
    /// ("Staff Pieces (%u) ", DS:4C92).
    pub(crate) fn list_entries(&self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let flags = |r: &[u8]| u16::from_le_bytes([r[4], r[5]]);
        for r in self.jobs.tavern.chunks_exact(0x29) {
            if crate::jobs::state(r) != 1 {
                continue;
            }
            let kind = (flags(r) & 0xE00) >> 9;
            if kind == 3 {
                out.push(person_entry(r));
            } else if kind == 0 || flags(r) & 0x20 != 0 {
                let goes = (flags(r) >> 12) as u8;
                let n = usize::from(goes.wrapping_mul(10)) + usize::from(r[6]);
                out.push(capitalised(text_n(TAVERN_ITEMS, n)));
            }
        }
        for r in self.jobs.palace.chunks_exact(0x34) {
            if crate::jobs::state(r) != 1 {
                continue;
            }
            let kind = (flags(r) & 0xE00) >> 9;
            let flagged = flags(r) & 0x20 != 0;
            match kind {
                6 => {}
                3 => out.push(person_entry(r)),
                5 if flagged => out.push(person_entry(r)),
                5 => {}
                4 if flagged => {
                    let seed = word_seed(r).wrapping_add(u32::from(u16::from_le_bytes([r[6], r[7]])));
                    let low = (seed as u16 & 0xFF00) | u16::from((seed as u8).wrapping_add(r[0x2F]));
                    let race = r[0x25] >> 5;
                    let mut name = crate::codes::generated_name(race, false, (seed & 0xFFFF_0000) | u32::from(low));
                    if race != 2 {
                        name.pop();
                    }
                    name.extend(text_n(THE, 0));
                    name.extend(text_n(CLASS_NAMES, usize::from(r[0x2F].wrapping_sub(0x18))));
                    out.push(name);
                }
                4 => {}
                _ if kind == 0 || flagged => {
                    let n = usize::from(u16::from_le_bytes([r[6], r[7]]));
                    out.push(capitalised(text_n(PALACE_ITEMS, n)));
                }
                _ => {}
            }
        }
        let pieces = self.main_quest.get(1).copied().unwrap_or(0);
        if self.main_quest.get(9).is_some_and(|&b| b != 0) {
            out.push(text_n(QUEST_ITEMS, usize::from(pieces)));
        }
        if pieces != 0 {
            use crate::status::{Arg, sprintf};
            out.push(sprintf(&text_n(PIECES_ENTRY, 0), &[Arg::U(u16::from(pieces))]));
        }
        out
    }

    /// `+19059`: the seven ratings `armour_ratings` shows.
    fn ratings(&self) -> Vec<i16> {
        let r = &self.player.record;
        let bonus = crate::items::percent(r.armour_agility);
        (0..7u16).map(|place| 10 - crate::items::place_armour(r, place).wrapping_add(bonus) / 5).collect()
    }

    /// `+13708` as it leaves DS:1044 (`texts_made`): the spells' names shown (`+2A340`), the last one's; the items', a
    /// potion's with its count (`+13870`), and with fewer than 7 shown the entries after them, the first one's (none,
    /// a 0: `+1BC49`).
    fn list_texts_made(&mut self) {
        let list = self.sheet.as_ref().map(|s| s.list.clone()).unwrap_or_default();
        let top = usize::from(list.top);
        if list.mode == 0 {
            let rows = usize::from(self.player.record.spells).min(7).min(0xA0usize.saturating_sub(top));
            if let Some(&number) = rows.checked_sub(1).and_then(|k| self.spells.known.get(top + k)) {
                let name = self.spells.name(number);
                self.texts_made(&name);
            }
            return;
        }
        let shown: Vec<&crate::Item> =
            self.player.record.items.iter().take(ITEMS).skip(top).take(7).filter(|i| i.flags & 0x40 != 0).collect();
        let potion = shown.iter().rfind(|i| crate::items::category(i) == 3 && i.flags & 2 == 0);
        let first = potion.map(|i| crate::using::item_name(i));
        if shown.len() == 7 {
            if let Some(name) = first {
                self.texts_made(&name);
            }
            return;
        }
        let entries = self.list_entries();
        self.texts_made(entries.first().map_or(&[][..], |e| e));
    }

    /// `+18FF4`: the armour's ratings by the body's places (`+19059`: 10 less a fifth of the place's armour, `+1945C`,
    /// and the record's +4Bh made a percentage), each at its place (DS:5D8D, a woman's DS:5DA9) in 8Ah, then a column
    /// left in C3h.
    fn armour_ratings(&self) -> Vec<Drawn> {
        let program = rrc_runtime::original::program();
        let woman = self.saved.engine_byte(0x01AB) != 0;
        let places = program.u16s(if woman { RATINGS_WOMAN } else { RATINGS_MAN }, 14);
        let ratings = self.ratings();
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
    /// | 20h; else & DFh. With 20h clear it writes DS:12D0, which Drop reads (`+1315C`): 1 outdoors, else in water
    /// (`world_flags2` & 10h), else by the floor's word at the cell less the page frame against C00h (`+1789D`).
    /// Returned (0 where it leaves DS:12D0 as it was: Drop goes no further than 20h there).
    fn sheet_backdrop(&mut self) -> u8 {
        let cell = usize::from(self.player.cell / 2);
        let word = self.map.as_deref().and_then(|m| m.get(cell)).copied();
        if word.is_some_and(|w| w & 0xFF != 0) {
            self.movement.input_flags |= 0x20;
            return 0;
        }
        let outdoors = self.flags.world2 & 0x200 != 0 || self.flags.world & 4 != 0;
        if !outdoors && self.actor_cells.iter().take(0x17).any(|&c| c == self.player.cell) {
            self.movement.input_flags |= 0x20;
            return 0;
        }
        self.movement.input_flags &= 0xFFDF;
        if outdoors || self.flags.world2 & 0x10 != 0 {
            return 1;
        }
        let floor = self.floor.as_deref().and_then(|f| f.get(cell)).copied().unwrap_or(0);
        u8::from(floor.wrapping_sub(crate::new_game::PAGE_FRAME) >= 0x0C00)
    }

    /// A tick at the sheet's wait: its poll, and on; Drop's question's, its poll (`choice_wait`). True when the sheet
    /// closed.
    pub(crate) fn sheet_tick(&mut self, tick: &Tick) -> bool {
        if self.sheet.is_none() || self.innermost().is_none() {
            unported("a wait in a screen of buttons the port didn't open (a transplant into it)");
            return false;
        }
        let page = self.sheet.as_ref().is_some_and(|s| s.spell_page.is_some());
        let asking = self.sheet.as_ref().is_some_and(|s| s.asking.is_some());
        let editing = self.sheet.as_ref().is_some_and(|s| s.editor.is_some());
        if page || asking {
            if editing {
                // The name's editor ended: the page's loop on, to its wait.
                if !self.spell_name_run(tick, false) || !self.spell_page_run(tick, true) {
                    return false;
                }
            } else if asking {
                if !self.drop_asked(tick, false) {
                    return false;
                }
                // The page's Delete answered: its loop on, to its wait, unless it was left.
                if self.sheet.as_ref().is_some_and(|s| s.spell_page.is_some()) && !self.spell_page_run(tick, true) {
                    return false;
                }
            } else if !self.spell_page_run(tick, false) {
                return false;
            }
            // The handler done: the screen's next round (`run_buttons` after a handler).
            while self.buttons.flags & crate::buttons::CLOSE != 0 {
                if self.close_screen(tick) {
                    return true;
                }
                if self.sheet_handler_waits() {
                    return false;
                }
            }
            return self.run_buttons(tick, false);
        }
        self.run_buttons(tick, true)
    }

    /// The sync point the sheet waits at: Drop's question's, a spell's page's, else its buttons'.
    pub(crate) fn sheet_waits_at(&self) -> &'static str {
        match &self.sheet {
            Some(s) if s.asking.is_some() => "choice_wait",
            Some(Sheet { editor: Some(r), .. }) => r.wait.sync(),
            Some(s) if s.spell_page.is_some() => "sheet_spell_wait",
            _ => "button_wait",
        }
    }

    /// A sheet's button's handler waiting at a sync point of its own (Drop's question, a spell's page).
    pub(crate) fn sheet_handler_waits(&self) -> bool {
        self.sheet.as_ref().is_some_and(|s| s.asking.is_some() || s.spell_page.is_some() || s.editor.is_some())
    }

    /// A sheet's button's handler, by its screen and place.
    pub(crate) fn sheet_button(&mut self, screen: Screen, i: usize, tick: &Tick) {
        match (screen, i) {
            // +126A7: Next Page: the page flipped; 1, the equipment's page (+12FFD).
            (Screen::First, 0) => self.next_page(),
            // +31596: Done, Exit.
            (Screen::First, 1) | (Screen::Equipment, 4) => self.buttons.flags |= CLOSE,
            (Screen::Equipment | Screen::DropWhat, 0) => self.list_clicked(tick),
            (Screen::Equipment | Screen::DropWhat, 1) => self.list_scrolled(true),
            (Screen::Equipment | Screen::DropWhat, 2) => self.list_scrolled(false),
            (Screen::Equipment | Screen::DropWhat, 3) => self.drop_clicked(tick),
            // +31596: "Drop what?"'s Exit, its button not let go (quirk drop_what_exit_closes_page: fixed, let go).
            (Screen::DropWhat, 4) => {
                if !rrc_runtime::keeps("drop_what_exit_closes_page") {
                    self.buttons_let_go(tick);
                }
                self.buttons.flags |= CLOSE;
            }
            (Screen::Equipment, 5) => self.spellbook_clicked(tick),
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
        // +13020: no list closing (DS:1299, which a level-up's page is drawn by too), nothing past the items, the items'
        // list, its first selected and shown.
        self.creating.page_there = 0;
        s.list = List {
            mode: 1,
            ..List::default()
        };
        // +13048: DS:126C 0, then `+1BB46` and `+24B6D` count into it the entries after the items and write their
        // texts at DS:1044 (scratch the mapping ignores): a taken job's (a tavern's or a palace's), the main quest's
        // item (DS:0F7F: Parchment, Tablet piece) and its staff pieces (DS:0F77).
        let more = self.list_entries().len() as u16;
        if let Some(s) = &mut self.sheet {
            s.list.more = more;
        }
        self.equipment_page();
        self.buttons.flags |= NO_RELEASE;
        self.enter(Screen::Equipment);
    }

    /// A sheet's screen of buttons ended and popped. True when the sheet closed.
    pub(crate) fn sheet_screen_closed(&mut self, screen: Screen, tick: &Tick) -> bool {
        if screen == Screen::DropWhat {
            self.drop_what_closed(tick);
            return false;
        }
        if screen == Screen::Equipment {
            // +13016: & 4 off, the buttons let go; +126C0: the page back, DS:B7C4 0, the first page drawn. The page as
            // last copied while the button is held: a picture between ticks past two refreshes' reads (Rrecreate D269:
            // sheetdropwhat's tick 31, "Drop what?"'s Exit held over the page, 75 refreshes).
            self.buttons.flags &= !NO_RELEASE;
            if self.buttons_let_go(tick) >= crate::buttons::HELD_READS {
                self.drawn.push(Drawn::Held);
            }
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

    /// Drop (`+13118`): where nothing may be dropped (input_flags & 20h, `sheet_backdrop`), "There is no room to drop
    /// this here." (`+132A2`). Else the buttons let go; with the other list, nothing; an entry after the items, "This
    /// item can't be dropped." (`+1313B`); where it would be lost (DS:12D0), "This item will be lost here. Drop
    /// anyway?" in a choice box in DS:1026's font, its yes the drop (`+13236`); else with no item present nothing, and
    /// none selected "Drop what?" (`+1320A`, `drop_what`); the one selected "Do you wish to drop the <name>?" (DS:3C08
    /// in segment 3276h, `+08D14`) in DS:1026's font (DS:102C's past 55 characters) and colour FEh, its yes the drop.
    fn drop_clicked(&mut self, tick: &Tick) {
        if self.movement.input_flags & 0x20 != 0 {
            self.sheet_message(tick, NO_ROOM, 0xA0);
            return;
        }
        self.buttons_let_go(tick);
        let Some(sheet) = self.sheet.as_ref() else { return };
        let (list, backdrop) = (sheet.list.clone(), sheet.backdrop);
        if list.mode == 0 {
            return;
        }
        if list.beyond != 0 {
            self.sheet_message(tick, CANT_DROP, 0xA0);
            return;
        }
        let (title, font) = if backdrop != 0 {
            (crate::choice::text(LOST_HERE), crate::choice::FONT)
        } else {
            let present = self.player.record.items.iter().take(ITEMS).filter(|i| i.flags & 0x40 != 0).count();
            if present == 0 {
                return;
            }
            if list.selected == 0xFF {
                self.drop_what(tick);
                return;
            }
            let Some(item) = self.player.record.items.get(usize::from(list.selected)) else { return };
            let title = crate::creation::format_texts(
                &crate::choice::text(DROP_ASK),
                &[crate::using::item_name(item)],
            );
            // +131CB: the pointer off; the font by the text's length (`+09CAC`).
            self.drawn.push(Drawn::PointerOff);
            let font = if title.len() > 0x37 { crate::sheet_page::FONT } else { crate::choice::FONT };
            (title, font)
        };
        // `+16229`: its letters and options DS:4B60, DS:4B63 (yes, no), in the clip and the tiles current, colour FEh.
        let mut b = crate::choice::ChoiceBox::in_program(
            0x1044,
            0x4B60,
            0x4B63,
            crate::interface::SCREEN_CLIP,
            crate::interface::MARBLE2,
        );
        b.title = title;
        b.font = font;
        b.colour = 0xFE;
        if let Some(s) = &mut self.sheet {
            s.asking = Some(b.clone());
        }
        if !self.open_choice(tick, &b) {
            return;
        }
        let _ = self.drop_asked(tick, true);
    }

    /// Drop's question, or Delete's on a spell's page, from its wait on (as `run_dropping`): reached in the pass
    /// (`arrived`), it is the next tick if the hit counts; else polled, and on. Its yes, the item dropped (`+13236`)
    /// or the spell deleted (`+16C77`). True when it was answered.
    fn drop_asked(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let Some(b) = self.sheet.as_ref().and_then(|s| s.asking.clone()) else { return true };
        let (mut polled, mut passed) = (0, 0);
        loop {
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            if let Some(choice) = self.choice_poll(tick, &b) {
                if let Some(s) = &mut self.sheet {
                    s.asking = None;
                }
                if choice == Some(0) {
                    if self.sheet.as_ref().is_some_and(|s| s.spell_page.is_some()) {
                        self.spell_deleted(tick);
                    } else {
                        self.item_dropped(tick);
                    }
                }
                return true;
            }
            arrived = true;
        }
    }

    /// `+13236`: the item selected (none: "Drop what?", `drop_what`) kept in DS:13C8 (`rest_room`'s byte) and copied to
    /// DS:13DA, taken from the record (`item_remove`), the weapon's type again (`+18C5A`), none selected; `+13630`: the
    /// buttons let go, and with DS:1299 the list's screen closed (`+31596`), else the figure's page drawn again
    /// (`+13CF1`); the first shown brought back to the last at most where it is past 7 from the end; the buffer
    /// copied; the copy not worn, and a pile of it made on the player's cell (`+24D11`).
    fn item_dropped(&mut self, tick: &Tick) {
        let Some(selected) = self.sheet.as_ref().map(|s| s.list.selected) else { return };
        if selected == 0xFF {
            // +1323E: the question asked where an item would be lost, before a selection was looked for.
            self.drop_what(tick);
            return;
        }
        let index = usize::from(selected);
        let Some(item) = self.player.record.items.get(index).cloned() else { return };
        self.resting.room = selected;
        self.item_remove(index);
        self.weapon_type();
        if let Some(s) = &mut self.sheet {
            s.list.selected = 0xFF;
        }
        self.buttons_let_go(tick);
        if self.creating.page_there != 0 {
            self.buttons.flags |= crate::buttons::CLOSE;
        } else {
            self.list_marks_drawn();
            let page = self.figure_page();
            self.drawn.extend(page);
        }
        let present = self.player.record.items.iter().take(ITEMS).filter(|i| i.flags & 0x40 != 0).count() as u16;
        if let Some(s) = &mut self.sheet {
            let l = &mut s.list;
            let last = (present.wrapping_add(l.more).wrapping_sub(7)) as u8;
            if l.top >= last && l.top > last.wrapping_add(6) {
                l.top = last.wrapping_add(6);
            }
        }
        self.drawn.push(Drawn::Copied);
        let mut record = item.to_record();
        record[0x0E] &= 0x7F;
        self.pile_dropped(&record);
    }

    /// `+13520`: an item the class may not use (`+134AF`, `category` from `+18DCE`): an entry after the items
    /// (DS:1270), one of category 2 or 3, or one worn out, "This item can't be equipped." (3276:5A90, copied to
    /// DS:1044 by `+1350E`); else "%ss cannot equip this item." (3276:3BEB) with the class's name, the plural made by
    /// the s: a thief's (class 0Ah) DS:3E82 "Thieve", any other's `+26EA5`'s (DS:2A62's). In A0h.
    fn cant_equip(&mut self, tick: &Tick, beyond: bool, category: u8, condition: u16) {
        let text = if beyond || category >= 2 || condition == 0 {
            crate::choice::text(CANT_EQUIP)
        } else {
            let class = self.player.record.class & 0x1F;
            let name = if class == 0x0A {
                crate::texts::nth_text(THIEVE, 0)
            } else {
                crate::texts::nth_text(CLASS_NAMES, usize::from(class))
            };
            crate::creation::format_texts(&crate::choice::text(CLASS_CANT), &[name.into_bytes()])
        };
        self.texts_made(&text);
        self.sheet_text(tick, text, 0xA0);
    }

    /// `+134B8`: an item that doesn't fit (`+19144`): "You can only equip one %s." (3276:5A74) with the name of its
    /// kind (`+18ED6`) among DS:1DD1's (Mark, Crystal, Bracers, Ring), or DS:2028's (Bracelet, Belt, Torc, Amulet) as
    /// its hand isn't 0 (DS:12A0). In A0h.
    fn only_one(&mut self, tick: &Tick, index: usize) {
        let item = &self.player.record.items[index];
        let list = if crate::items::hand(item) != 0 { KINDS_HANDED } else { KINDS };
        let name = crate::texts::nth_text(list, usize::from(crate::items::class_word(item.kind)));
        let text = crate::creation::format_texts(&crate::choice::text(ONLY_ONE), &[name.into_bytes()]);
        self.texts_made(&text);
        self.sheet_text(tick, text, 0xA0);
    }

    /// `+13B7A` with one line: in DS:102C's font, centred on 55h at y A0h in `colour` (DS:9288), the buffer copied;
    /// the buttons let go and a key or a click waited for (`+16E76`); then the message's region put back as the page
    /// kept it (`+130F2`: (0, 8Fh), ABh by 2Ch) and the buffer copied.
    fn sheet_message(&mut self, tick: &Tick, at: u32, colour: u8) {
        // `+1350E`: copied to DS:1044.
        let text = crate::choice::text(at);
        self.texts_made(&text);
        self.sheet_text(tick, text, colour);
    }

    /// `sheet_message`'s text: its first line, to its CR.
    fn sheet_text(&mut self, tick: &Tick, text: Vec<u8>, colour: u8) {
        self.sheet_lines(tick, &text, 1, 0xA0, colour, colour);
    }

    /// `+1320A`: none selected, "Drop what?" (3276:5ACB) in `+13B7A`'s line in FEh, its routine `+13C65`: DS:1299 1,
    /// the pointer off, and the equipment page's first five buttons run as a screen of their own (3276:57D8), which
    /// the list's click closes (`+1340D`); then `drop_what_closed`.
    fn drop_what(&mut self, tick: &Tick) {
        let text = crate::choice::text(DROP_WHAT);
        self.texts_made(&text);
        self.sheet_lines_drawn(&text, 1, 0xA0, 0xFE, 0xFE);
        self.buttons_let_go(tick);
        self.creating.page_there = 1;
        self.drawn.push(Drawn::PointerOff);
        self.enter(Screen::DropWhat);
    }

    /// `+13C86`: none selected; unless Exit ended the screen (DS:B7C6 4), the row under the mouse (`+1359E`); DS:1299
    /// 0, the buffer copied, DS:B7C4's close bit off; `+13BC1`: the message's region put back, copied; `+1322A`: one
    /// selected, Drop again (`+13118`).
    fn drop_what_closed(&mut self, tick: &Tick) {
        if let Some(s) = &mut self.sheet {
            s.list.selected = 0xFF;
        }
        if self.buttons.index != 4 {
            self.list_row(tick);
        }
        self.creating.page_there = 0;
        self.buttons.flags &= !CLOSE;
        self.drawn.extend([Drawn::Copied, Drawn::MessagePutBack, Drawn::Copied]);
        if self.sheet.as_ref().is_some_and(|s| s.list.selected != 0xFF) {
            self.drop_clicked(tick);
        }
    }

    /// `+13B7A`: `lines` lines of `text`, each to its CR, centred on 55h from `y`, 0Bh apart: the first in `first`,
    /// the rest in `colour` (DX's low byte, DS:9288 after each).
    fn sheet_lines(&mut self, tick: &Tick, text: &[u8], lines: u16, y: u16, first: u8, colour: u8) {
        self.sheet_lines_drawn(text, lines, y, first, colour);
        self.buttons_let_go(tick);
        if crate::clicks::key_or_click(&mut self.mouse, &mut self.movement, tick) {
            self.drawn.push(Drawn::Held);
        } else {
            self.drawn.push(Drawn::Wait);
            self.message_waits = self.message_waits.saturating_add(1);
        }
        self.drawn.extend([Drawn::MessagePutBack, Drawn::Copied]);
    }

    /// `+13B7A`'s lines drawn and the buffer copied.
    fn sheet_lines_drawn(&mut self, text: &[u8], lines: u16, y: u16, first: u8, colour: u8) {
        let mut parts = text.split(|&b| b == 0x0D);
        for n in 0..lines {
            let line = parts.next().unwrap_or(&[]).to_vec();
            let colour = if n == 0 { first } else { colour };
            self.drawn.push(Drawn::Centred {
                font: crate::sheet_page::FONT,
                text: line,
                x: 0x55,
                y: y + 0x0B * n,
                colour,
            });
        }
        self.drawn.push(Drawn::Copied);
    }

    /// `+13406`: a click in the equipment's list: the row under the mouse selected (`+1359E`); a click on the one
    /// selected wears it or takes it off, if the class may use it (`+190B2`) and it fits (`+19144`): `+18F45`, the
    /// weapon's type (`+18C5A`), the figure drawn again; then the buttons let go.
    fn list_clicked(&mut self, tick: &Tick) {
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else {
            return;
        };
        if self.creating.page_there != 0 {
            // +1340D: "Drop what?"'s screen: the buttons let go and it closes (+31596).
            self.buttons_let_go(tick);
            self.buttons.flags |= CLOSE;
            return;
        }
        let old = list.selected;
        self.list_row(tick);
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else {
            return;
        };
        if list.selected == 0xFF {
            // +1350D: no row under the mouse: none selected (`+1359E` left DS:1296 FFh), the outline of the one that
            // was left drawn (a drawing slip: Drop then asks "Drop what?" as for none), the buttons not let go.
            return;
        }
        if list.selected == old {
            if list.mode == 0 {
                // +1347C: the spell's page, either button.
                self.spell_page_opened(tick);
                return;
            }
            if self.movement.buttons != 2 {
                if list.beyond != 0 {
                    // +134AF: an entry after the items, "This item can't be equipped." whatever +18DCE read.
                    self.cant_equip(tick, true, 0, 0);
                } else {
                    let index = usize::from(list.selected);
                    let class = self.player.record.class & 0x1F;
                    if !self.may_use(index, class) {
                        let item = &self.player.record.items[index];
                        let (category, condition) = (crate::items::category(item), item.condition);
                        self.cant_equip(tick, false, category, condition);
                    } else if !self.fits(index) {
                        self.only_one(tick, index);
                    } else {
                        self.wear(index);
                        self.weapon_type();
                        // +13470: the figure's page drawn again (+13CF1).
                        self.list_marks_drawn();
                        let page = self.figure_page();
                        self.drawn.extend(page);
                    }
                }
            }
        }
        self.buttons_let_go(tick);
    }

    /// `+1347C`: the pointer off (`+0541E`), then `+16B11`: DS:12BC 0; the palette kept at DS:929E (`+06E38`: nothing
    /// reads it back; the page's numbers are written over it); the buffer written to SPELBOOK.$$$ (`+16AF8`); the
    /// page of the spell selected (`spell_page_shown`), and its loop (`sheet_spell_wait`).
    fn spell_page_opened(&mut self, tick: &Tick) {
        self.drawn.extend([Drawn::PointerOff, Drawn::KeepBuffer]);
        self.loot_kind = 0;
        let Some(selected) = self.sheet.as_ref().map(|s| s.list.selected) else { return };
        self.spell_page_shown(selected);
        let _ = self.spell_page_run(tick, true);
    }

    /// `+16B26`: the spell `index` of the list: DS:1296 and DS:13C8 (`rest_room`'s byte) it, DS:1280 the far pointer
    /// to its record (3276h:number × 55h), DS:1001 FFh; the page's block let go (`+06C32`, DS:12BC not 0: the
    /// port has no heap); its page (`spell_page`, `+181E3`: the record copied, a block of 528h bytes, `+184DD`, drawn
    /// in `charspel.img` with the price the cost doubled and the points the cost over the level and 1); DS:12BC
    /// the block's segment (DOS's: hook `spell_page_block`; played on its own, 6E5Fh as sheetspellpage's), DS:1001 0.
    fn spell_page_shown(&mut self, index: u8) {
        if let Some(s) = &mut self.sheet {
            s.list.selected = index;
        }
        self.resting.room = index;
        let number = self.spells.known.get(usize::from(index)).copied().unwrap_or_else(|| {
            unported("a spell's page past known_spells (ACD.EXE+16B2F)");
            0
        });
        if let Some(s) = &mut self.sheet {
            s.spell_page = Some(number);
        }
        let mut page = self.spells.record(number).to_vec();
        crate::guild::elemental(&mut page);
        if let Some(s) = &mut self.sheet {
            s.page_name = page.get(crate::guild::SPELL_NAME..).unwrap_or(&[]).to_vec();
        }
        let cost = page
            .get(crate::guild::SPELL_COST..crate::guild::SPELL_COST + 2)
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        let level = u16::from(self.player.record.level) + 1;
        self.spell_page_draw(&page, crate::guild::CHARSPEL, (cost.wrapping_shl(1), cost / level));
        self.loot_kind = self.page_blocks.pop_front().unwrap_or(0x6E5F) as u8;
    }

    /// The page's loop (`+16B74`) from its wait on (as `drop_asked`): the pointer drawn, update_mouse, the pointer
    /// drawn at the mouse, the buffer copied, the pointer off; a button down (`move_buttons`, no release waited for,
    /// so one held goes on): on the name (45h to 83h, 30h to 39h) the name's editor (`+17F39`); else at
    /// y B8h on, but for x 5: Next Spell (to 3Ch), Previous Spell (62h to A5h), Delete Spell (CEh to 103h), Exit
    /// (118h on); else round again. True when the page was left.
    fn spell_page_run(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0, 0);
        loop {
            if arrived {
                if self.arrives("sheet_spell_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            self.mouse.update(&mut self.movement.buttons, tick);
            self.pointer_polled();
            self.mouse.pointer_drawn(tick);
            if self.movement.buttons == 0 {
                continue;
            }
            let (x, y) = (self.mouse.x, self.mouse.y);
            if (0x45..=0x83).contains(&x) && (0x30..=0x39).contains(&y) {
                if !self.spell_name_edited(tick, x) {
                    return false;
                }
                continue;
            }
            if x == 5 || y < 0xB8 {
                continue;
            }
            let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else { return true };
            let count = self.player.record.spells;
            match x {
                ..=0x3C => {
                    if self.spell_page_next(tick, list.selected, count, false) {
                        return true;
                    }
                }
                // +16CDB: the first, nothing; else the one before.
                0x62..=0xA5 => {
                    if list.selected != 0 {
                        self.spell_page_shown(list.selected - 1);
                    }
                }
                0xCE..=0x103 => {
                    if !self.spell_delete_asked(tick) {
                        return false;
                    }
                    if self.sheet.as_ref().is_none_or(|s| s.spell_page.is_none()) {
                        return true;
                    }
                }
                0x118.. => {
                    self.spell_page_left(tick);
                    return true;
                }
                _ => {}
            }
        }
    }

    /// The name (`+17F39`, the Spellmaker's `+17F3D`): its place put back from the page's block (`+0599C`); the text
    /// editor (`+09EE5`) on the page's copy of the name (DS:581A) at (45h, 30h), 83h by 9, 20h characters at most, in
    /// A0h (DS:9288) and DS:102C's font, the cursor by the click's place less 45h. True when it ended in the pass.
    fn spell_name_edited(&mut self, tick: &Tick, x: u16) -> bool {
        let Some(name) = self.sheet.as_ref().map(|s| s.page_name.clone()) else { return true };
        let (at, size) = ((0x45, 0x30), (0x83, 9));
        let mut editor = crate::editor::Editor::new(name, at, size, 0x20, false);
        let font = crate::interface::Font::named(crate::sheet_page::FONT);
        editor.cursor = crate::spellmaker::cursor_at(&font, editor.text(), x.wrapping_sub(0x45) as i16);
        self.drawn.extend([
            Drawn::NameBack,
            Drawn::EditorBox { at, size, font: crate::sheet_page::FONT, colour: 0xA0 },
            Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true },
        ]);
        if let Some(s) = &mut self.sheet {
            s.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
        }
        self.spell_name_run(tick, true)
    }

    /// The name's editor from its wait on (as the Spellmaker's): its waits' polls (`edit_poll`); ended, `+16BB6`: the
    /// page's copy (DS:581A) into the record DS:1280 points at (+34h on, to its NUL), the general records written to
    /// SPELLSG.<save_slot> (`+2A3E5`: 3276:0, 2A80h bytes) and the own ones to SPELLS.<save_slot> (`spells_written`);
    /// the page isn't drawn again. True when it ended.
    fn spell_name_run(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let Some(mut sync) = self.sheet.as_ref().and_then(|s| s.editor.as_ref()).map(|r| r.wait.sync()) else {
            return true;
        };
        let (mut polled, mut passed) = (0, 0);
        loop {
            if arrived {
                if self.arrives(sync, tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let Some(mut running) = self.sheet.as_mut().and_then(|s| s.editor.take()) else { return true };
            let edited = self.edit_poll(tick, &mut running);
            if let crate::editor::Polled::Ended(_) = edited {
                self.spell_renamed(&running.editor.buffer);
                return true;
            }
            let new_sync = running.wait.sync();
            if let Some(s) = &mut self.sheet {
                s.editor = Some(running);
            }
            if new_sync != sync {
                sync = new_sync;
                polled = 0;
                passed = 0;
            }
        }
    }

    /// `+16BB6`: the edited name (to its NUL) into the shown record, and the spells' files written.
    fn spell_renamed(&mut self, name: &[u8]) {
        let Some(shown) = self.sheet.as_ref().and_then(|s| s.spell_page) else { return };
        let n = name.iter().position(|&b| b == 0).map_or(name.len(), |p| p + 1);
        self.spells.name_set(shown, &name[..n]);
        if let Some(s) = &mut self.sheet {
            s.page_name = name.to_vec();
        }
        let slot = self.games.slot;
        for (file, records) in
            [(format!("SPELLSG.{slot:02}"), &self.spells.general), (format!("SPELLS.{slot:02}"), &self.spells.own)]
        {
            if let Err(e) = rrc_runtime::original::save(&file, records) {
                unported(&format!("the spells' records written back: {e}"));
            }
        }
    }

    /// `+16CB6`, Next Spell, and where Delete's yes goes on (`deleted`): no spells, the page left (true); the last
    /// (DS:1296 one less than DS:050A), round again with nothing drawn (quirk spell_delete_last_page_kept after a
    /// delete: fixed, its page drawn); else the next one's page.
    fn spell_page_next(&mut self, tick: &Tick, selected: u8, count: u8, deleted: bool) -> bool {
        if count == 0 {
            self.spell_page_left(tick);
            return true;
        }
        if selected == count.wrapping_sub(1) {
            if deleted && !rrc_runtime::keeps("spell_delete_last_page_kept") {
                self.spell_page_shown(selected);
            }
            return false;
        }
        self.spell_page_shown(selected.wrapping_add(1));
        false
    }

    /// Delete Spell (`+16C1B`): "Delete spell\r%s\rfrom your spellbook?" (DS:4BAA) with the name of the record the
    /// page shows (DS:1280's +34h) into DS:1044, in FEh (DS:9288), `spparts.rci`'s tiles (DS:5AE8, `+0756C` with 3 by
    /// 3, made current) and DS:102C's font, in a choice box (`+16229`: DS:4B60's letters, DS:4B63's yes and no); the
    /// tiles let go (`+09326`) after. False while it waits; its yes, `spell_deleted`.
    fn spell_delete_asked(&mut self, tick: &Tick) -> bool {
        let Some(shown) = self.sheet.as_ref().and_then(|s| s.spell_page) else { return true };
        let title = crate::creation::format_texts(&crate::choice::text(0x3BA00 + 0x4BAA), &[self.spells.name(shown)]);
        self.texts_made(&title);
        let mut b = crate::choice::ChoiceBox::in_program(
            0x1044,
            0x4B60,
            0x4B63,
            crate::interface::SCREEN_CLIP,
            crate::spellmaker::SPPARTS,
        );
        b.title = title;
        b.font = crate::sheet_page::FONT;
        b.colour = 0xFE;
        if let Some(s) = &mut self.sheet {
            s.asking = Some(b.clone());
        }
        if !self.open_choice(tick, &b) {
            return false;
        }
        self.drop_asked(tick, true)
    }

    /// Delete's yes (`+16C77`): DS:1296 one down, 0 where the byte is then negative (quirk spell_delete_first_skips:
    /// fixed, no floor); DS:050A one down and the spells after the one selected a place down (`rep movsb` to 5ABh: the
    /// book's last byte stays); where the spell deleted is a made one (bit 7), the name (+34h) of the record the page
    /// shows cleared (DS:1280's: the deleted one's but past quirk spell_delete_last_page_kept); then `+16CB6`.
    fn spell_deleted(&mut self, tick: &Tick) {
        let Some((selected, shown)) = self.sheet.as_ref().and_then(|s| Some((s.list.selected, s.spell_page?))) else {
            return;
        };
        let index = usize::from(selected);
        if index >= BOOK {
            unported("a spell deleted past the book: rep movsb with CX below 0 (ACD.EXE+16CA1)");
            return;
        }
        let mut next = selected.wrapping_sub(1);
        if next & 0x80 != 0 && rrc_runtime::keeps("spell_delete_first_skips") {
            next = 0;
        }
        let number = self.player.record.spell_list.0[index];
        self.player.record.spell_list.0.copy_within(index + 1..BOOK, index);
        if self.spells.known.len() >= BOOK {
            self.spells.known.copy_within(index + 1..BOOK, index);
        }
        for at in index..BOOK - 1 {
            let byte = self.saved.engine_byte(crate::creation::RECORD_SPELLS + 2 + at);
            self.saved.set_engine_byte(crate::creation::RECORD_SPELLS + 1 + at, byte);
        }
        self.player.record.spells = self.player.record.spells.wrapping_sub(1);
        self.saved.set_engine_byte(crate::creation::RECORD_SPELLS, self.player.record.spells);
        if number & 0x80 != 0 {
            self.spells.name_cleared(shown);
        }
        if let Some(s) = &mut self.sheet {
            s.list.selected = next;
        }
        let count = self.player.record.spells;
        self.spell_page_next(tick, next, count, true);
    }

    /// `+16CF5`: the palette black (`+16EF2`), the block let go (DS:12BC left holding its segment), SPELBOOK.$$$ read
    /// back into the buffer (`+16D23`), `equip.img` (DS:4A42, `+17619`: with its palette) and `charbk00.img`'s palette
    /// (DS:4B90, `+056C8` with 80h), the buffer copied. Then `+13489`: the first spell shown and selected, the pointer
    /// off, the list's region back (`+13B02`) and its rows (`+13708`), the buttons let go, the tiles marble2's
    /// (DS:103A, as the sheet made them).
    fn spell_page_left(&mut self, tick: &Tick) {
        let equip = page_name(0x3BA00 + 0x4A42);
        let back = page_name(0x3BA00 + 0x4B90);
        self.drawn.extend([
            Drawn::Darkened,
            Drawn::PutBackBuffer,
            Drawn::Picture(equip, 4),
            Drawn::Picture(back, 0x80),
            Drawn::Copied,
        ]);
        let Some(s) = &mut self.sheet else { return };
        s.spell_page = None;
        s.list.top = 0;
        s.list.selected = 0;
        self.list_marks_drawn();
        self.list_texts_made();
        let mut drawn = vec![Drawn::PointerOff, Drawn::ListPutBack];
        drawn.extend(self.equipment_list());
        self.drawn.extend(drawn);
        self.buttons_let_go(tick);
        // +134A9.
        self.drawn.push(Drawn::Tiles(crate::interface::MARBLE2));
    }

    /// The list's arrows: `+1338A` (its left, key +) shows a row further on while more than 7 rows (the items present,
    /// DS:129D, and the entries after them, DS:126C; the other list's spells, DS:050A) are past the first shown
    /// (DS:1297); `+133D4` (its right, key -) a row back while one is before it. Either way 10 retraces waited (`+06BDE`), the list's region put back
    /// (`+13B02`: the pointer off first) and the pointer off, then its rows (`+13708`).
    fn list_scrolled(&mut self, further: bool) {
        let present = self.player.record.items.iter().take(ITEMS).filter(|i| i.flags & 0x40 != 0).count() as u16;
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else { return };
        let rows = self.list_rows(&list, present);
        let Some(s) = &mut self.sheet else { return };
        let l = &mut s.list;
        if further {
            if rows < 7 || l.top == (rows - 7) as u8 {
                return;
            }
            l.top = l.top.wrapping_add(1);
        } else {
            if l.top == 0 {
                return;
            }
            l.top -= 1;
        }
        // The pace of an arrow held; one a click waits for nothing.
        if rrc_runtime::keeps("list_arrows_run_while_held") {
            self.retraces(10);
        }
        self.list_marks_drawn();
        self.list_texts_made();
        let mut drawn = vec![Drawn::PointerOff, Drawn::ListPutBack, Drawn::PointerOff];
        drawn.extend(self.equipment_list());
        self.drawn.extend(drawn);
    }

    /// `+1359E`: the row under the mouse (61 its first's bottom, 11 apart; as many as the items present and the
    /// entries after them, or the other list's spells, at most 7) plus the first shown: selected; none, FFh. Then its
    /// marks (`list_marks`, whichever list), and in the items' list a right click its description (`+132C8`).
    fn list_row(&mut self, tick: &Tick) {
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
        let Some(list) = self.sheet.as_ref().map(|s| s.list.clone()) else { return };
        let rows = self.list_rows(&list, present).min(7);
        let Some(s) = &mut self.sheet else { return };
        let l = &mut s.list;
        let Some(row) = (0..rows).find(|&r| y <= 0x3D + 11 * r) else {
            l.selected = 0xFF;
            return;
        };
        let before = l.selected;
        l.selected = (row as u8).wrapping_add(l.top);
        // +135E1: another row selected: the pointer off and the list's region back (`+13B02`), the pointer off again
        // and its rows (`+13708`, which sets DS:1270 and DS:1272 to 0 first).
        let moved = l.selected != before;
        let mode = l.mode;
        if moved {
            (l.beyond, l.pieces) = (0, 0);
            self.list_texts_made();
            let mut drawn = vec![Drawn::PointerOff, Drawn::ListPutBack, Drawn::PointerOff];
            drawn.extend(self.equipment_list());
            self.drawn.extend(drawn);
        }
        self.list_marks(present);
        let beyond = self.sheet.as_ref().is_some_and(|s| s.list.beyond != 0);
        if mode != 0 && right {
            self.item_described(tick, beyond);
        }
    }

    /// `+132C8`: the selected row's description on a right click: the buttons let go; an entry after the items
    /// (DS:1270) its own text; an item's (`+195FA`) in `+13B7A`'s lines (DS:12B0, 3 or 4) from y 95h, or 90h for 4,
    /// the first line in 55h unless DS:12B2 isn't 0, the rest in FEh; an artifact's in a message box (`+19784`). Then
    /// `move_buttons` 2 (the click on the row selected wears nothing), DS:B7C4's close bit off.
    fn item_described(&mut self, tick: &Tick, beyond: bool) {
        self.buttons_let_go(tick);
        if beyond {
            // +132E9: DS:12B2 1 (no line in 55h); the staff pieces' entry (DS:1272) "You currently have %d piece(s) of
            // the Staff of Chaos." (3276:5B36), any other "This item is needed to complete your quest... See your
            // logbook..." (3276:5AF3), in 3 lines from 95h.
            let pieces = self.sheet.as_ref().is_some_and(|s| s.list.pieces != 0);
            let text = if pieces {
                use crate::status::{Arg, sprintf};
                let n = self.main_quest.get(1).copied().unwrap_or(0);
                sprintf(&text_n(PIECES_TEXT, 0), &[Arg::D(i16::from(n))])
            } else {
                text_n(ENTRY_TEXT, 0)
            };
            self.texts_made(&text);
            self.sheet_lines(tick, &text, 3, 0x95, 0xFE, 0xFE);
            self.movement.buttons = 2;
            self.buttons.flags &= !crate::buttons::CLOSE;
            return;
        }
        let Some(index) = self.sheet.as_ref().map(|s| usize::from(s.list.selected)) else {
            return;
        };
        let Some(item) = self.player.record.items.get(index) else {
            return;
        };
        let item = item.clone();
        let look = (crate::items::category(&item) == 3 && item.flags & 2 != 0).then(|| self.potion_look(tick, &item));
        let (text, lines, plain) = description(&item, look);
        self.texts_made(&text);
        if item.kind & 0x80 != 0 {
            self.artifact_described(tick, &item, text);
            self.movement.buttons = 2;
            self.buttons.flags &= !crate::buttons::CLOSE;
            return;
        }
        let y = if lines == 4 { 0x90 } else { 0x95 };
        let first = if plain { 0xFE } else { 0x55 };
        self.sheet_lines(tick, &text, lines, y, first, 0xFE);
        self.movement.buttons = 2;
        self.buttons.flags &= !crate::buttons::CLOSE;
    }

    /// `+19784`: an artifact's description: a block of 7530h bytes (`+09CD2`, DS:12B4; freed after it, `+06C32`), the
    /// description so far (`+195FA`'s, DS:1044) copied into it, then after it the template 1F9h + the artifact
    /// (`+1EC56`: its kind's place among DS:78C3's 16; DS:137A, DS:137E 3Ch, `+1BCAC` with AX 2: a variant, its codes,
    /// lines of 60), in a message box (`+1730C`) in the font `+132C8` made current (DS:102E's, the rows'), DS:103A's tiles
    /// (marble2.cif, `+09AF8`) and DS:9288's FEh; then `move_buttons` 2.
    fn artifact_described(&mut self, tick: &Tick, item: &crate::Item, mut text: Vec<u8>) {
        let key = 0x1F9 + u16::from(crate::artifacts::artifact_of_kind(item.kind));
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record: 0, offers: false };
        text.extend(self.template_filled(tick, &variant, &codes, 0x3C));
        let look = (crate::interface::TEENY_FONT, crate::interface::MARBLE2, 0xFE);
        self.boxed_message(tick, text, look);
    }

    /// `+1963E`: a potion of flags 2 (not identified) told by its look: DS:1044 cleared (its name gone), the game's
    /// seed (DS:91F6) kept and the item's word at +4 put there, sign-extended, so a potion's look is its own; DS:137A
    /// 597h + its kind, DS:137E 21h, `+1BCAC` with AX 2 (a variant, its codes, lines of 21h) into DS:1044; the seed
    /// back, the text's line feeds made CRs (`+1631F`) and a CR after it (`+16EDF`'s end of its first string).
    fn potion_look(&mut self, tick: &Tick, item: &crate::Item) -> Vec<u8> {
        let kept = self.random.seed;
        self.random.seed = i32::from(i16::from_le_bytes([item.low, item.high])) as u32;
        let key = 0x597 + u16::from(item.kind);
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record: 0, offers: false };
        let mut text = self.template_filled(tick, &variant, &codes, 0x21);
        self.random.seed = kept;
        for b in &mut text {
            if *b == b'\n' {
                *b = 0x0D;
            }
        }
        text.push(0x0D);
        text
    }
}

/// `+195FA`: an item's description (DS:1044), its lines (DS:12B0) and whether its first isn't in 55h (DS:12B2 not 0):
/// its name and a CR; then by its category: a magic item's (`+19721`), a potion's (`+19638`: `look`, a potion's not
/// identified), a weapon's or armour's
/// (`+196B9`). DS:12B2 is also the count of the words `+196B9` and `+197EF` push for their sprintf, so a weapon's and
/// armour's name is never in 55h (a drawing slip the game goes on the same through, if one).
fn description(item: &crate::Item, look: Option<Vec<u8>>) -> (Vec<u8>, u16, bool) {
    use crate::status::{Arg, sprintf};
    let format = crate::choice::text;
    let mut text = crate::using::item_name(item);
    text.push(0x0D);
    let (mut lines, mut plain) = (3u16, false);
    match crate::items::category(item) {
        // +19721: by its hand: 0 its charges (below kind 80h), 2 the armour it gives, else its effect, whose line
        // isn't counted (+195FA leaves +1986E's carry).
        2 => match crate::items::hand(item) {
            0 if item.kind < 0x80 => text.extend(sprintf(&format(CHARGES), &[Arg::U(u16::from(item.hands))])),
            0 => {}
            2 => text.extend(sprintf(&format(RATING_NO_WEIGHT), &[Arg::U(u16::from(item.low / 5))])),
            _ => {
                magic_line(item, &mut text);
            }
        },
        // +19638: a potion of flags 2 by its look (`Arena::potion_look`), in 4 lines, the first not in 55h; else one
        // use, fragile.
        3 if item.flags & 2 != 0 => {
            text = look.unwrap_or_default();
            plain = true;
            lines += 1;
        }
        3 => text.extend(format(FRAGILE)),
        // +196B9: a weapon's damage or armour's rating, the weight and the condition (+197EF), its effect.
        category => {
            plain = true;
            text.extend(if category == 1 {
                sprintf(&format(DAMAGE), &[Arg::U(u16::from(item.low)), Arg::U(u16::from(item.high))])
            } else {
                sprintf(&format(ARMOUR_RATING), &[Arg::U(u16::from(item.low / 5))])
            });
            text.extend(weight_line(item));
            text.extend(sprintf(&format(CONDITION), &[Arg::S(condition_text(item))]));
            if magic_line(item, &mut text) {
                lines += 1;
            }
        }
    }
    (text, lines, plain)
}

/// `+197EF`'s weight: the word at +1 from 100h byte-swapped, in kgs; below, its text among DS:2413's (`+20C3C`).
fn weight_line(item: &crate::Item) -> Vec<u8> {
    use crate::status::{Arg, sprintf};
    let mut format = crate::choice::text(WEIGHT);
    let weight = item.count;
    if weight >= 0x100 {
        return sprintf(&format, &[Arg::U(weight.swap_bytes())]);
    }
    let program = rrc_runtime::original::program();
    let Some(at) = program.u16s(FRACTIONS, 3).iter().position(|&f| f == weight) else {
        unported("an item's weight past DS:2413's fractions (+20C41 reads on)");
        return Vec::new();
    };
    format[1] = b's';
    sprintf(&format, &[Arg::S(crate::texts::nth_text(FRACTION_TEXTS, at).into_bytes())])
}

/// `+19527`: the condition's text: its percent of the most (the quotient's low byte; 0 with a most of 0), the first
/// of DS:5DEA's 7 steps it isn't above (else the eighth), that of DS:5DF1's texts.
fn condition_text(item: &crate::Item) -> Vec<u8> {
    let step = if item.max_condition == 0 {
        0
    } else {
        let percent = (u32::from(item.condition) * 100 / u32::from(item.max_condition)) as u8;
        let steps = rrc_runtime::original::program().bytes(CONDITION_STEPS, 7);
        steps.iter().position(|&s| percent <= s).unwrap_or(7)
    };
    crate::texts::nth_text(CONDITION_TEXTS, step).into_bytes()
}

/// `+1986E`: a magic item's effect, true when it adds a line (DS:12B0 one more): magic (flags 1), not broken (flags
/// 2) unless of category 2, with an effect (+0Fh not FFh): its attribute (+12h) "+%d to %s", 10 or for category 2
/// five times its kind and 10, then a CR more; without one, below kind 80h, its uses (the condition / 15).
fn magic_line(item: &crate::Item, text: &mut Vec<u8>) -> bool {
    use crate::status::{Arg, sprintf};
    let category = crate::items::category(item);
    if (category != 2 && item.flags & 2 != 0) || item.flags & 1 == 0 || item.magic == 0xFF {
        return false;
    }
    if item.magic_attribute != 0xFF {
        let amount = if category == 2 { u16::from(item.kind) * 5 + 10 } else { 10 };
        let name = crate::texts::nth_text(ATTRIBUTE_NAMES, usize::from(item.magic_attribute)).into_bytes();
        text.extend(sprintf(&crate::choice::text(PLUS_TO), &[Arg::U(amount), Arg::S(name)]));
        text.push(0x0D);
        return true;
    }
    if item.kind & 0x80 != 0 {
        return false;
    }
    text.extend(sprintf(&crate::choice::text(USES), &[Arg::U(item.condition / 15)]));
    true
}

/// The quest item's names by the staff pieces found (DS:4C12) and the staff pieces' entry (DS:4C92).
const QUEST_ITEMS: u32 = 0x3BA00 + 0x4C12;
const PIECES_ENTRY: u32 = 0x3BA00 + 0x4C92;
/// " the " (DS:6E04).
const THE: u32 = 0x3BA00 + 0x6E04;
/// The taverns' jobs' items (3276:4A58, ten a destination's kind), the palaces' (3276:4A3B), a person's relation
/// (3276:4931).
const TAVERN_ITEMS: u32 = 0x32760 + 0x4A58;
const PALACE_ITEMS: u32 = 0x32760 + 0x4A3B;
const RELATIONS: u32 = 0x32760 + 0x4931;
/// An entry's description (3276:5AF3) and the staff pieces' (3276:5B36).
const ENTRY_TEXT: u32 = 0x32760 + 0x5AF3;
const PIECES_TEXT: u32 = 0x32760 + 0x5B36;

/// `+16EC5`'s `n`-th text from `at`, to its NUL.
fn text_n(at: u32, n: usize) -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let mut at = crate::texts::nth_place(at, n);
    let mut out = Vec::new();
    loop {
        let b = program.bytes(at, 1)[0];
        if b == 0 {
            break out;
        }
        out.push(b);
        at += 1;
    }
}

/// `+1BC97`: a text with its first byte less 20h (a lower case letter made upper case).
fn capitalised(mut text: Vec<u8>) -> Vec<u8> {
    if let Some(b) = text.first_mut() {
        *b = b.wrapping_sub(0x20);
    }
    text
}

/// A job's seed for its person's name: its +1Eh and +8.
fn word_seed(r: &[u8]) -> u32 {
    let dword = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
    dword(0x1E).wrapping_add(dword(0x08))
}

/// `+1BC4F`: a job's person as `%ne` names it (its race +25h >> 5, its gender +28h, the seed its +1Eh and +8 with +6
/// and +26h on the low word), " the " and its relation (3276:4931's +27h-th). A Nord's name (`+12147` leaves DI past its
/// NUL) joins " the " only where the byte after it in DS:1044 isn't 0; the port joins it always (a drawing slip if
/// not: the list's texts alone).
fn person_entry(r: &[u8]) -> Vec<u8> {
    let word = |at: usize| u16::from_le_bytes([r[at], r[at + 1]]);
    let seed = word_seed(r);
    let low = (seed as u16).wrapping_add(word(0x06)).wrapping_add(word(0x26));
    let mut name = crate::codes::generated_name(r[0x25] >> 5, r[0x28] != 0, (seed & 0xFFFF_0000) | u32::from(low));
    name.extend(text_n(THE, 0));
    name.extend(text_n(RELATIONS, usize::from(r[0x27])));
    name
}

#[cfg(test)]
mod tests {
    /// Quirk `argonian_helm_block_leaks`: kept, each figure drawn with mliz0.img (16 by 22) leaves 24 paragraphs of
    /// the heap allocated, as measured in the original (23 and the header's); fixed, none.
    #[test]
    fn an_argonian_s_helm_block_both_ways() {
        let mut leaked = 0;
        for _ in 0..3 {
            assert!(!super::helm_block_left(&mut leaked, (16, 22)));
        }
        assert_eq!(leaked, 3 * 24);
        rrc_runtime::fix("argonian_helm_block_leaks");
        let mut leaked = 0;
        assert!(!super::helm_block_left(&mut leaked, (16, 22)));
        assert_eq!(leaked, 0);
    }
}
