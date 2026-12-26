//! The services (roadmap phase 5; notes/systems.md, "Services"): a click on a building's keeper (`+1F531`, the
//! INF's flat kind 15) runs the building's service by its kind (DS:869B, DS:869F); the equipment store
//! (`equipment_menu`, +20DCE) opens on its MENU OPTIONS choice box (Buy, Sell, Repair, sTeal, Exit).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::drawn::Drawn;
use crate::{Arena, unported};

/// MENU OPTIONS (DS:8A74), its letters (DS:8A85, "BSRTE") and its options (DS:8A8B).
/// A building's people: `level_creature_flats` from 51 (DS:C987, 8 kinds, the INF's *ITEM 83 to 90); their remarks'
/// template (`+1F656`).
const BUILDING_PEOPLE: usize = 0x33;
const REMARK: u16 = 0x596;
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
/// BUY OPTIONS (DS:8AD5), its letters (DS:8AE5, "WA") and its options (DS:8AE8).
/// `+20FFC`'s question: its text (DS:8B46, "Your %s is equipped. Do you still want to sell it?"), its options'
/// letters (DS:8B7D, "YN") and texts (DS:8B80's pointers).
const WORN_TITLE: u16 = 0x8B46;
const WORN_LETTERS: u16 = 0x8B7D;
const WORN_OPTIONS: u16 = 0x8B80;
/// The bar's page's end (DS:4B1B, "...More", `+16818`).
const MORE: u16 = 0x4B1B;
const BUY_TITLE: u16 = 0x8AD5;
const BUY_LETTERS: u16 = 0x8AE5;
const BUY_OPTIONS: u16 = 0x8AE8;
/// The store's lists' spec (`+17074` kinds 1 and 2: popup3.img or popup4.img, DS:50B0); the inventory's to sell
/// (kind 0Bh, DS:5006).
const STORE_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x50B0 };
pub(crate) const SELL_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
/// The prices `+215B8` reads for a magic item sold into the stock: the weapons' (DS:22D4) and their enchantments'
/// (DS:23F7), the armour's (DS:24F4) and theirs (DS:2623), by the kind and the enchantment; the materials' factors
/// (DS:2882, a word each, over 4).
const WEAPON_PRICES: u32 = 0x3BA00 + 0x22D4;
const WEAPON_MAGIC_PRICES: u32 = 0x3BA00 + 0x23F7;
const ARMOUR_PRICES: u32 = 0x3BA00 + 0x24F4;
const ARMOUR_MAGIC_PRICES: u32 = 0x3BA00 + 0x2623;
const MATERIAL_FACTORS: u32 = 0x3BA00 + 0x2882;
/// The haggle's row of buttons (`+17941`): x 59h to E1h, y 7Fh to 8Bh, each a third (to 88h, B5h, E1h).
const ROW: [u16; 4] = [0x59, 0xE1, 0x7F, 0x8B];
/// The holidays' entries (DS:3353, 6 bytes a holiday): +2 the weapons' price factor, +3 the armour's (`+163AB`).
const HOLIDAYS: u32 = 0x3BA00 + 0x3353;

/// Where a service's screens wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// MENU OPTIONS (`choice_wait`).
    #[default]
    Menu,
    /// BUY OPTIONS (`choice_wait`).
    BuyOptions,
    /// The weapons' or the armour's list (`list_wait`).
    List,
    /// The keeper's offer, its row of buttons (`row_wait`).
    Offer,
    /// The deal's confirmation, its row (`row_wait`).
    Deal,
    /// Repair (`crate::repair`): which job, new or old (`newold.img`'s row, `row_wait`).
    RepairWhich,
    /// The jobs' list (`list_wait`).
    RepairJobs,
    /// The inventory's list, the item to repair (`list_wait`).
    RepairItems,
    /// The terms, their row (`yesno.img`, `row_wait`).
    RepairTerms,
    /// The questions that counter them (`list_wait`).
    RepairCounter,
    /// The gold or the days typed (the editor's waits).
    RepairTyped,
    /// The haggle's counter offer typed (the editor's waits).
    Counter,
    /// The keeper's counter, its row (`row_wait`).
    CounterRow,
    /// Selling a worn item: `+20FFC`'s question (`choice_wait`).
    SellWorn,
}

impl Wait {
    fn sync(self) -> &'static str {
        match self {
            Wait::Menu | Wait::BuyOptions | Wait::SellWorn => "choice_wait",
            Wait::List | Wait::RepairJobs | Wait::RepairItems | Wait::RepairCounter => "list_wait",
            Wait::Offer | Wait::Deal | Wait::RepairWhich | Wait::RepairTerms | Wait::CounterRow => "row_wait",
            Wait::RepairTyped | Wait::Counter => "key",
        }
    }
}

impl Store {
    /// The sync point of its wait: the editor's own while one runs.
    fn sync(&self) -> &'static str {
        let haggle = self.haggle.as_ref().and_then(|h| h.editor.as_ref());
        match (self.wait, &self.repair.editor, haggle) {
            (Wait::RepairTyped, Some(r), _) | (Wait::Counter, _, Some(r)) => r.wait.sync(),
            (wait, _, _) => wait.sync(),
        }
    }
}

/// A text's pages in the services' bar not shown yet (`+167C8` between its pages: `page_wait`), three lines a page,
/// and whether its row follows the last (`row_opened` while they wait).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BarPages {
    pub pages: Vec<Vec<Vec<u8>>>,
    pub row: bool,
}

/// What a poll of a wait did.
pub(crate) enum Polled {
    Again,
    To(Wait),
    Closed,
}
/// A service's screen while it is open: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    /// DS:137F: the service's kind (6 the equipment store) while it runs, FFh after.
    pub kind: u8,
    /// DS:12E0: the stock's seed, the keeper's door's place (`+214E2`).
    pub seed: u32,
    /// DS:13CC: the stock's level (`+163E7`); the haggle's margins it draws (`+16438`) are `haggle_margins` (DS:13CA,
    /// DS:13CB), which the haggle reads (`+21239`).
    pub level: u8,
    /// The stock (EMS context 18h's 9030:0000 and 07D0h, DS:12C6 and DS:12CF of them): weapons, then armour.
    pub weapons: Vec<crate::making::Record>,
    pub armour: Vec<crate::making::Record>,
    /// The `re` file's entries (DS:76E3, 5 of 18h bytes: the items left to repair), as read.
    pub repairs: Vec<u8>,
    /// Where its screens wait.
    #[serde(default)]
    pub wait: Wait,
    /// Buying: the weapons' list (DS:12DE), the record chosen (DS:13C8) and the price offered (DS:65A3).
    #[serde(default)]
    pub weapons_list: bool,
    #[serde(default)]
    pub chosen: u16,
    #[serde(default)]
    pub price: u32,
    /// DS:13C9: 1 on the service's holiday (`+1638A`), else FFh.
    #[serde(default)]
    pub holiday: bool,
    /// The store's list box's own rows and thumb (its spec DS:50B0, unmapped), and `button_flags` as `+17074`
    /// found it (kept and 0 while the list runs).
    #[serde(default)]
    pub list: crate::listbox::ListBox,
    #[serde(default)]
    pub button_flags: u8,
    /// Selling (`store_sell`): the list is the inventory's, the haggle the keeper's buying; DS:8A70 a potion's or a
    /// category 2 item's value.
    #[serde(default)]
    pub selling: bool,
    #[serde(default)]
    pub sold_value: u32,
    /// Repair's terms and its editor (`crate::repair`).
    #[serde(default)]
    pub repair: crate::repair::Repair,
    /// The haggle under way (`crate::haggle`).
    #[serde(default)]
    pub haggle: Option<crate::haggle::Haggle>,
}

/// The stock's file names (`+214E2`, DS:8B09 and DS:8B18): the seed in decimal, its first two characters `eq` (the
/// stock) or `re` (the repairs), and the running game's extension (DS:8B05, `.<game_number>`).
pub(crate) fn stock_names(seed: u32, game: u8) -> (String, String) {
    let digits = seed.to_string();
    let rest = &format!("{digits}.{game:02}")[2.min(digits.len() + 3)..];
    (format!("eq{rest}"), format!("re{rest}"))
}

/// `+163E7`: the stock's level: a roll of 0 to 100 against DS:4B72's thresholds picks a pair from the location's
/// type's (DS:4B76 a city's, 4B7E a town's, 4B86 a village's), and a draw between them.
pub(crate) fn stock_level(random: &mut crate::random::Random, location_type: u8) -> u8 {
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
pub(crate) fn stock_margins(random: &mut crate::random::Random, kind: u8, level: u8) -> [u8; 2] {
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

/// BUY OPTIONS' choice box (+214C9), in the same font and tiles.
fn buy_box() -> ChoiceBox {
    ChoiceBox::in_program(BUY_TITLE, BUY_LETTERS, BUY_OPTIONS, STORE_CLIP, crate::interface::MARBLE)
}

/// `+20FFC`'s choice box: DS:8B46 with the item's name (`item_name`, `+08D14` into DS:1044), in DS:102C's font (made
/// current, `+09AE6`), the tiles the menu made current (DS:1036's) and DS:9288 as the gold's line left it (41h,
/// `+16D9C`).
fn worn_box(name: &[u8]) -> ChoiceBox {
    use crate::status::{Arg, sprintf};
    let mut b = ChoiceBox::in_program(WORN_TITLE, WORN_LETTERS, WORN_OPTIONS, STORE_CLIP, crate::interface::MARBLE);
    b.title = sprintf(&b.title, &[Arg::S(name.to_vec())]);
    b.in_texts = true;
    b.font = crate::interface::MENU_FONT;
    b.colour = 0x41;
    b
}

/// The weapons' and the armour's lists' pictures (DS:4F61 `popup3.img`, DS:4F6C `popup4.img`), and their rows'
/// formats (DS:86BD: the name, the hands, the weight, the price; DS:86DD: the name, the piece, the weight, the price).
const WEAPONS_POPUP: u32 = 0x3BA00 + 0x4F61;
/// The selling list's picture (DS:4FB1, `newpop.img`, `+17074`'s kind 0Bh).
pub(crate) const SELL_POPUP: u32 = 0x3BA00 + 0x4FB1;
const ARMOUR_POPUP: u32 = 0x3BA00 + 0x4F6C;
const WEAPONS_ROW: u32 = 0x3BA00 + 0x86BD;
const ARMOUR_ROW: u32 = 0x3BA00 + 0x86DD;
/// A weapon's hands (DS:229E, a byte by its kind) and weight (DS:22B0, a word: whole units in its high byte, else a
/// fraction DS:2413's three words name by DS:2419's texts); an armour's piece (DS:2491's texts) and weights by its
/// material (DS:252B leather, DS:2515 chain, DS:24FF plate: words, whole units in the high byte); its plain names'
/// lists by its material (DS:2688's three).
const HANDS: u32 = 0x3BA00 + 0x229E;
const WEAPON_WEIGHTS: u32 = 0x3BA00 + 0x22B0;
const FRACTIONS: u32 = 0x3BA00 + 0x2413;
const FRACTION_TEXTS: u32 = 0x3BA00 + 0x2419;
const PIECES: u32 = 0x3BA00 + 0x2491;
const ARMOUR_NAMES: u32 = 0x3BA00 + 0x2688;

/// `+20A82` (the weapons, DS:12C6 of them) or `+20B44` (the armour, DS:12CF): each record's row for the list, by
/// `+08D14` (sprintf) with DS:86BD or DS:86DD: its name (magic, `+27CEC`; else the weapons' DS:2204 by its kind, the
/// armour's by its material's list), then the hands and the weight's text (`+204FE`), or the piece and the weight
/// (`+204B1`), then its price (on the service's holiday its factor, `+163AB`).
fn stock_texts(s: &Store, weapons: bool, holiday: Option<u16>) -> Vec<Vec<u8>> {
    use crate::status::{Arg, sprintf};
    let program = rrc_runtime::original::program();
    let records = if weapons { &s.weapons } else { &s.armour };
    let format = crate::choice::text(if weapons { WEAPONS_ROW } else { ARMOUR_ROW });
    let nth = |list: u32, n: u8| crate::texts::nth_text(list, usize::from(n)).into_bytes();
    let word = |table: u32, n: u8| program.u16s(table + 2 * u32::from(n), 1)[0];
    records
        .iter()
        .map(|r| {
            let kind = r[5];
            let name = record_name(r);
            let price = u32::from_le_bytes([r[7], r[8], r[9], r[10]]);
            let price = holiday.map_or(price, |h| holiday_price(price, h, weapons));
            if weapons {
                let hands = program.bytes(HANDS + u32::from(kind), 1)[0];
                let weight = word(WEAPON_WEIGHTS, kind);
                // +204FE: from 100h, its high byte's digits (+07024); else its fraction's text (+20C3C).
                let weight = if weight >= 0x100 {
                    weight.swap_bytes().to_string().into_bytes()
                } else {
                    match program.u16s(FRACTIONS, 3).iter().position(|&f| f == weight) {
                        Some(i) => nth(FRACTION_TEXTS, i as u8),
                        None => {
                            unported("a weapon's weight past DS:2413's fractions (+20C41 reads on)");
                            Vec::new()
                        }
                    }
                };
                sprintf(&format, &[Arg::S(name), Arg::U(u16::from(hands)), Arg::S(weight), Arg::Lu(price)])
            } else {
                let table = match r[3] {
                    0 => 0x252B,
                    1 => 0x2515,
                    _ => 0x24FF,
                };
                let weight = word(0x3BA00 + table, kind) >> 8;
                sprintf(&format, &[Arg::S(name), Arg::S(nth(PIECES, kind)), Arg::U(weight), Arg::Lu(price)])
            }
        })
        .collect()
}

/// `+210A8` (as the rows' `+20A82`, `+20B44`): a stock record's name in DS:1395: magic (`+20A66`: `+27CEC` with its
/// material, kind, what it does and whether a weapon); else a weapon's DS:2204's by its kind, an armour's by its
/// material's list (DS:2688's).
fn record_name(r: &crate::making::Record) -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let nth = |list: u32, n: u8| crate::texts::nth_text(list, usize::from(n)).into_bytes();
    if r[1] != 0 {
        crate::using::magic_name(r[4], r[5], r[6], r[2] != 0)
    } else if r[2] != 0 {
        nth(0x3BA00 + 0x2204, r[5])
    } else {
        nth(0x3BA00 + u32::from(program.u16s(ARMOUR_NAMES + 2 * u32::from(r[3]), 1)[0]), r[5])
    }
}

/// `+19D3D` for the haggle's kinds 1 to 4 (`+19960`'s DH; its texts' file read into DS:9030's page, `+19FA5`): the
/// file's text `situation` × 15 + 3 × (the margin DS:13CA over 20, rounded up, less 1) + `draw` (`+06EEA` below 3),
/// each product a byte; its codes (`+19E31`: `%n` the name at DS:65AB, `%i` the item's at DS:1376, `%mm` the price,
/// as `+08D14`'s `%s`, `%s` and `%lu`), its line feeds and returns spaces, broken into lines of 60 (`+1633F`).
pub(crate) fn offer_text(file: &str, situation: u8, margin: u8, draw: u16, (name, item): (&[u8], &[u8]), price: u32) -> Vec<u8> {
    let rounded = margin / 20 + u8::from(margin % 20 != 0);
    let mood = (u16::from(rounded).wrapping_sub(1)) as u8;
    let n = (u16::from(situation) * 15 & 0xFF) + (u16::from(mood) * 3 & 0xFF) + draw;
    let bytes = match crate::texts::game_file(file) {
        Ok(bytes) => bytes,
        Err(e) => {
            unported(&format!("the haggle's texts: {e}"));
            return Vec::new();
        }
    };
    let Some(text) = bytes.split(|&b| b == 0).nth(usize::from(n)) else {
        unported("the haggle's text past its file's (+16EC5 reads on in DS:9030's page)");
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let code = |s: &[u8]| text[i..].starts_with(s);
        if code(b"%mm") {
            out.extend(price.to_string().bytes());
            i += 3;
        } else if code(b"%n") {
            out.extend_from_slice(name);
            i += 2;
        } else if code(b"%i") {
            out.extend_from_slice(item);
            i += 2;
        } else {
            if text[i] == b'%' {
                unported("a haggle's text's code other than %n, %i and %mm (+19E31: %c, a class's; else +08D14's own)");
            }
            out.push(if matches!(text[i], 0x0A | 0x0D) { b' ' } else { text[i] });
            i += 1;
        }
    }
    crate::cinematic::break_lines(&mut out, 60);
    out
}

/// `+163AB` on the service's holiday `holiday`: the price times its factor (DS:3353's entry, +2 the weapons', +3 the
/// armour's), / 4, at least 1 if the factor isn't 0.
fn holiday_price(price: u32, holiday: u16, weapons: bool) -> u32 {
    let factor = rrc_runtime::original::program().bytes(HOLIDAYS + 6 * u32::from(holiday) + if weapons { 2 } else { 3 }, 1)[0];
    let price = price.wrapping_mul(u32::from(factor)) >> 2;
    if price == 0 && factor != 0 { 1 } else { price }
}

/// The list's rows' height: DS:102E's font's (the interface's, which `store_buy` makes current).
pub(crate) fn list_row() -> u8 {
    crate::interface::Font::named(crate::interface::TEENY_FONT).byte(0)
}

/// `+21454`: a stock's file read back (past its minute): the armour's count and records, then the weapons'.
fn stock_read(file: &[u8]) -> (Vec<crate::making::Record>, Vec<crate::making::Record>) {
    let mut at = 4;
    let list = |at: &mut usize| {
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
        // +1F546: a record among the actors (an NPC), or outdoors: `npc_click` (+1F70E).
        let pick = self.view.pick;
        if (crate::clicks::ACTORS_START..crate::clicks::ENEMIES).contains(&pick) || self.flags.world & 4 != 0 {
            return self.npc_click(tick);
        }
        if pick != crate::clicks::PICKED {
            unported("a click on a record not an actor's nor a flat's (ACD.EXE+1F558)");
            return false;
        }
        if self.level.location_kind != 4 {
            return self.dungeon_flat_clicked(tick);
        }
        if self.town.building == 1 {
            // +1F5D8: the ruler's flats (the flat's kind, less `flat_base`, at most 1): the main quest's step there
            // (`+1EED3`), else the palace's jobs (`+1A85E`).
            let kind = u16::from(self.picked.state).wrapping_sub(self.level.flat_base);
            if kind > 1 {
                return false;
            }
            if self.quest_at_palace() {
                return self.quest_asked(tick, crate::quest::After::Nothing);
            }
            return self.ruler_jobs(tick);
        }
        let kind = (u16::from(self.picked.state).wrapping_sub(self.level.flat_base)) as u8;
        let keeper = self.level.keeper_flat;
        if kind != keeper {
            // +1F635: a kind among DS:C987's 8 (`level_creature_flats` from 51, the INF's *ITEM 83 to 90: a tavern's
            // patrons), its remark; else `+1FD15`, a kind among `town_flat_kinds`: the town's person's talk (`+1F677`,
            // the seed and DS:1030 kept, `+1F790`); else nothing.
            if self.level.creature_flats.iter().skip(BUILDING_PEOPLE).take(8).any(|&f| f == kind) {
                self.person_remark(tick);
                return false;
            }
            return match self.level.town_flat_kinds.iter().position(|&k| k == kind) {
                Some(place) => self.town_flat_clicked(tick, place as u8),
                None => false,
            };
        }
        // +1F692: the main quest's step at its building's keeper (`+1EED3`), then the building's menu.
        if self.quest_at_keeper(tick) {
            return true;
        }
        self.keeper_menu(tick)
    }

    /// `+1F641`, a building's person's remark: DS:102C's font, DS:1036's tiles (the marble) and `text_colour` D4h made
    /// current, DS:137A 596h, DS:101C 1 and DS:137E 0, `+1BCAC` with AX 0: a variant of 596h's ("Leave me alone."...),
    /// its codes filled (`+2DA2A`), lines of 60, in a message box over the view, `+1BE62` making `text_colour` 60h
    /// before it (the D4h is read by nothing).
    fn person_remark(&mut self, tick: &Tick) {
        self.set_template_key(REMARK);
        let variant = self.template_variant(REMARK);
        let codes = crate::codes::Codes { job: None, record: 0, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1F569`, a flat clicked outside a town: of the INF's kind 11 or 12 (the flat's kind less `flat_base`), one to
    /// rescue: found (`+1B844`), its cell in the map emptied (the flat's x and y >> 7). Else, unless the player's
    /// flags2 & 80h (DS:05BE), of its kind 14 or the next (DS:C942, `water_flat`, none FFh) a boat taken (`+23710`,
    /// `boat_enter`).
    /// True when a box waits.
    fn dungeon_flat_clicked(&mut self, tick: &Tick) -> bool {
        let kind = (u16::from(self.picked.state).wrapping_sub(self.level.flat_base)) as u8;
        let of = |i: usize| self.level.flat_kinds.get(i).copied().unwrap_or(0xFF);
        let (rescued, water) = ([of(11), of(12)], self.water_flat);
        if rescued.contains(&kind) {
            if !self.rescue_found(tick) {
                return false;
            }
            // +1F586: the cell's word at (y >> 7) << 8 | (x >> 7) × 2, a byte, 0.
            let x = (self.picked.x >> 7) as u8;
            let at = (self.picked.y >> 7) << 8 | u16::from(x.wrapping_add(x));
            if let Some(w) = self.map.as_mut().and_then(|m| m.get_mut(usize::from(at >> 1))) {
                *w = 0;
            }
            return false;
        }
        if self.player.record.flags2 & 0x80 != 0 {
            return false;
        }
        if water != 0xFF && (kind == water || kind == water.wrapping_add(1)) {
            let record = self.picked.clone();
            self.boat_enter(&record);
        }
        false
    }

    /// `+1F6F4`: the building's menu by its kind (DS:869F's table; DS:CB5E FFFFh meanwhile). True when it waits.
    pub(crate) fn keeper_menu(&mut self, tick: &Tick) -> bool {
        match self.town.building {
            EQUIPMENT => self.equipment_menu(tick),
            TAVERN => self.tavern_menu(tick),
            TEMPLE => self.temple_menu(tick),
            GUILD => self.guild_menu(tick),
            _ => false,
        }
    }

    /// `equipment_menu` (+20DCE): DS:137F 6; with enemies active (DS:0FFB) or DS:680F, closed at once; else the screen
    /// kept (`+16DD6`), the stock and the keeper's greeting (`+21343`), the mouse updated (`+08FC4`), the pointer
    /// drawn into the buffer at the mouse, the buffer copied and the pointer taken off (`+077EC`, `+09466`, `+0541E`),
    /// and MENU OPTIONS in `choice_box`, to its poll. True when it waits.
    fn equipment_menu(&mut self, tick: &Tick) -> bool {
        self.town.service = EQUIPMENT;
        self.store = Some(Store { kind: EQUIPMENT, ..Default::default() });
        if self.counts.enemies != 0 || self.crime.timer != 0 {
            // +20DDD to +20E46: no screen kept, yet `+16DF3` puts back the one an earlier screen kept (the file DS:BA3D).
            // Changes nothing: only the screen drawn, and the world's pass draws over it.
            self.store_closed();
            return false;
        }
        self.screen_kept();
        self.store_opened(tick);
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        if !self.open_choice(tick, &menu_box()) {
            self.store_closed();
            return false;
        }
        !self.store_menu_poll(tick, true)
    }

    /// `+21343`: the stock's lists emptied (`+2171D`), the keeper's picture and the store's name ("%en " filled,
    /// `+2DA2A`, which sets the name's seeds; `+164A0`, `+1653F`: the presentation's), the jobs done here (`+1A85E`),
    /// DS:13C9 1 on the service's holiday (`+1638A`) else FFh, and the stock: read back from its file (`eq` and the
    /// door's place, in the running files' folder) when made less than a day before, else drawn with the door's place
    /// as the seed (the game's seed kept): not ported yet.
    fn store_opened(&mut self, tick: &Tick) {
        let name = self.codes_filled(tick, b"%en ", &crate::codes::Codes::default());
        self.service_screen(name);
        self.jobs_at_set_up(tick);
        let holiday = crate::places::holiday(self.clock.minutes).is_some_and(|h| {
            let entry = rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h), 1);
            entry[0] == EQUIPMENT
        });
        // +214E2: the seed the place (the first word) of the door's entry in the town's stores (+157F1, the list
        // reached by `lds si,[1008h]`).
        let lists = &self.town.lists;
        let entry = crate::codes::door_entry(lists, &lists.stores, lists.store_count, self.town.door);
        let seed = u32::from(u16::from_le_bytes([entry[0], entry[1]]));
        let (eq, re) = stock_names(seed, self.games.number);
        // +1E200: the jobs read into DS:76E3 if the file is there (else as the last store's close left them: cleared,
        // +1E1E0).
        let mut repairs = rrc_runtime::original::saved(&re).unwrap_or_default();
        repairs.resize(crate::repair::JOBS_SIZE, 0);
        let kept = self.random.seed;
        // +2151A: the stock's file, if made less than a day (5A0h minutes) before; else drawn (+21419).
        let file = rrc_runtime::original::saved(&eq).ok().filter(|f| f.len() >= 4);
        let fresh = file.as_ref().filter(|f| {
            let stamp = u32::from_le_bytes([f[0], f[1], f[2], f[3]]);
            self.clock.minutes.wrapping_sub(stamp) < 0x5A0
        });
        // +2173F: DS:1044 cleared as the store opens; +213ED: the file's stamp read into it; a stock drawn clears it again
        // (+21444). The jobs done here told first (+2136D) are written over either way but with a file of a minute's low
        // byte alone.
        self.texts_first = fresh.map_or(0, |f| f[0]);
        self.random.seed = if seed == 0 { 1 } else { seed };
        let level = stock_level(&mut self.random, self.location.kind);
        self.scratch_level = level;
        let margins = stock_margins(&mut self.random, EQUIPMENT, level);
        let (weapons, armour) = match fresh {
            Some(f) => stock_read(f),
            None => {
                // +20166: DS:13C8 (`rest_room`, shared) FFh.
                self.resting.room = 0xFF;
                crate::making::stock(&mut self.random, level, self.player.record.class & 0x1F)
            }
        };
        self.random.seed = kept;
        self.haggle_margins = margins;
        self.store =
            Some(Store { kind: EQUIPMENT, seed, level, weapons, armour, repairs, holiday, ..Default::default() });
    }

    /// The sync point of a service's screen's wait.
    pub(crate) fn store_waits_at(&self) -> &'static str {
        self.paged_or(self.store.as_ref().map_or("choice_wait", Store::sync))
    }

    /// A tick at the store's wait. True when it closed.
    pub(crate) fn store_tick(&mut self, tick: &Tick) -> bool {
        if self.store.is_none() {
            unported("a wait in a store's screen the port didn't open (a transplant into it)");
            return false;
        }
        self.store_menu_poll(tick, false)
    }

    /// The store's screens from their wait on (as the rest's camp box): reached in the pass (`arrived`), a wait is
    /// the next tick if the hit counts; else polled, and on. True when the store closed.
    fn store_menu_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        // Each wait's polls and hits, the bar's pages' last.
        const PAGED: usize = Wait::SellWorn as usize + 1;
        let (mut polled, mut passed) = ([0u64; PAGED + 1], [0u64; PAGED + 1]);
        let mut sync = self.store_waits_at();
        loop {
            let Some(wait) = self.store.as_ref().map(|s| s.wait) else { return true };
            let paged = self.bar_pages.is_some();
            let w = if paged { PAGED } else { wait as usize };
            if arrived {
                if self.arrives(self.store_waits_at(), tick, polled[w], passed[w]) {
                    return false;
                }
                passed[w] += 1;
            }
            polled[w] += 1;
            if paged {
                let _ = self.bar_page_poll(tick);
                sync = self.store_waits_at();
                arrived = true;
                continue;
            }
            let next = match wait {
                Wait::Menu => match self.choice_poll(tick, &menu_box()) {
                    None => Polled::Again,
                    Some(choice) => self.menu_chosen(tick, choice),
                },
                Wait::BuyOptions => match self.choice_poll(tick, &buy_box()) {
                    None => Polled::Again,
                    Some(choice) => self.buy_option(tick, choice),
                },
                Wait::List => match self.store_list_poll(tick) {
                    None => Polled::Again,
                    Some(row) if self.store.as_ref().is_some_and(|s| s.selling) => self.sell_chosen(tick, row),
                    Some(row) => self.buy_chosen(tick, row),
                },
                Wait::Offer => match self.row_poll(tick) {
                    None => Polled::Again,
                    Some(button) => self.offer_answered(tick, button),
                },
                Wait::Deal => match self.row_poll(tick) {
                    None => Polled::Again,
                    Some(button) => self.deal_answered(tick, button),
                },
                Wait::RepairWhich => match self.row_poll(tick) {
                    None => Polled::Again,
                    Some(button) => self.repair_which(tick, button),
                },
                Wait::RepairTerms => match self.row_poll(tick) {
                    None => Polled::Again,
                    Some(button) => self.repair_terms_answered(tick, button),
                },
                Wait::RepairJobs | Wait::RepairItems | Wait::RepairCounter => match self.repair_list_poll(tick, wait) {
                    None => Polled::Again,
                    Some(row) if wait == Wait::RepairJobs => self.repair_job_chosen(tick, row),
                    Some(row) if wait == Wait::RepairItems => self.repair_item_chosen(tick, row),
                    Some(row) => self.repair_countered(tick, row),
                },
                Wait::RepairTyped => self.repair_typed_poll(tick),
                Wait::Counter => self.store_counter_poll(tick),
                Wait::CounterRow => match self.row_poll(tick) {
                    None => Polled::Again,
                    Some(button) => self.store_counter_answered(tick, button),
                },
                Wait::SellWorn => match self.choice_poll(tick, &self.worn_box()) {
                    None => Polled::Again,
                    // +20F5C: Yes (0) sells; No or the box cancelled, back to the menu (+20FFA).
                    Some(Some(0)) => self.sell_valued(tick),
                    Some(_) => self.menu_again(tick),
                },
            };
            // An editor's wait changes its sync point as it goes (the key's, the release's): its polls counted anew.
            let now = self.store_waits_at();
            let still = self.store.as_ref().is_some_and(|s| s.wait == wait);
            if matches!(wait, Wait::RepairTyped | Wait::Counter) && still && now != sync {
                polled[w] = 0;
                passed[w] = 0;
            }
            sync = now;
            match next {
                Polled::Again => {}
                Polled::To(to) => {
                    if let Some(s) = &mut self.store {
                        s.wait = to;
                    }
                }
                Polled::Closed => return true,
            }
            arrived = true;
        }
    }

    /// MENU OPTIONS answered: Esc or Exit closes the store; Buy (`store_buy`), Sell (`store_sell`), Repair
    /// (`store_repair`), sTeal (`store_steal`: a thief caught closes it).
    fn menu_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> Polled {
        match choice {
            None | Some(4) => {
                self.store_closed();
                Polled::Closed
            }
            Some(0) => self.store_buy(tick),
            Some(1) => self.store_sell(tick),
            Some(2) => self.store_repair(tick),
            Some(_) => match self.store_steal(tick) {
                Polled::Closed => {
                    self.store_closed();
                    Polled::Closed
                }
                polled => polled,
            },
        }
    }

    /// `store_sell` (+20F1B): the bar kept (`+178CC`) and the gold shown in it (`+16D9C`: the presentation's); the
    /// inventory's list (`+2174E`): the items present, in order up to the first that isn't; none, DS:19C5's message in
    /// the bar (`+16671`) and back; else their names in `+17074` (kind 0Bh, DS:5006's list).
    fn store_sell(&mut self, tick: &Tick) -> Polled {
        let count =
            self.player.record.items.iter().take(0x28).take_while(|i| i.flags & 0x40 != 0).count() as u16;
        self.gold_shown();
        if count == 0 {
            // +217AE's message, then +20FF7: the bar back.
            self.bar_message(tick, Arena::ds_text(0x19C5));
            self.bar_back();
            return self.menu_again(tick);
        }
        // +2175D: the present items' names (`item_name`), each a row (+21529 copies it to DS:9A6E's next).
        let texts: Vec<Vec<u8>> =
            self.player.record.items.iter().take(usize::from(count)).map(crate::using::item_name).collect();
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.selling = true;
        s.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut s.list);
        self.list.texts = texts;
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        // +17074, kind 0Bh (+17129): the buffer kept whole, and `newpop.img` (DS:4FB1) into it, no palette.
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(SELL_POPUP, 13));
        self.drawn.extend([Drawn::KeepBuffer, Drawn::Picture(picture, 0x14)]);
        self.open_list(tick, SELL_LIST, count, list_row());
        self.store_list_swapped();
        Polled::To(Wait::List)
    }

    /// `+16671`: a message in the services' bar (the bar kept, `+178CC`; the text in DS:102E's font at 23h, 91h in
    /// C0h, `+09E06`; the buffer copied), its polls until a button is down (update_mouse, the pointer drawn into the
    /// buffer, the buffer copied, the pointer taken off), then `+17900`: the bar back, the buttons let go.
    pub(crate) fn bar_message(&mut self, tick: &Tick, text: Vec<u8>) {
        self.drawn.extend([
            Drawn::BarKept,
            Drawn::Texts { font: crate::interface::TEENY_FONT, colour: 0xC0, texts: vec![(0x23, 0x91, text)] },
            Drawn::Copied,
        ]);
        let mut held = false;
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            self.pointer_polled();
            if self.movement.buttons != 0 {
                break;
            }
            // The message as its first poll showed it while waited on, a picture between ticks (Rrecreate D269:
            // kaeltemple's tick 1456, "...thou art healed" held 157 refreshes).
            if !held {
                self.drawn.push(Drawn::Held);
                held = true;
            }
            if tick.inputs.read_out("ACD.EXE+09017") {
                unported("the store's bar message's wait read out (ACD.EXE+16691; live: taken as answered)");
                break;
            }
        }
        self.bar_back();
        self.buttons_let_go(tick);
    }

    /// A text of the data segment's, to its NUL.
    pub(crate) fn ds_text(offset: u16) -> Vec<u8> {
        crate::choice::text(0x3BA00 + u32::from(offset))
    }

    /// `+17900`'s drawing: the pointer taken off, the bar put back, the buffer copied.
    pub(crate) fn bar_back(&mut self) {
        self.drawn.push(Drawn::BarBack);
    }

    /// `+17900`: the bar put back (`bar_back`), then the wait for the buttons to be let go (`wait_buttons_up`).
    pub(crate) fn bar_back_let_go(&mut self, tick: &Tick) {
        self.bar_back();
        self.buttons_let_go(tick);
    }

    /// `+178CC` and `+16D9C`: the bar kept and "Gold left : " (DS:4B0E, its NUL a space) and the gold in decimal
    /// (`+075B0`) centred on x A0h at 9Ch in DS:1026's font in 41h (DS:9288), the buffer copied.
    pub(crate) fn gold_shown(&mut self) {
        let mut text = crate::choice::text(0x3BA00 + 0x4B0E);
        text.push(b' ');
        text.extend(self.player.gold.to_string().bytes());
        self.texts_made(&text);
        self.drawn.extend([
            Drawn::BarKept,
            Drawn::Centred { font: crate::choice::FONT, text, x: 0xA0, y: 0x9C, colour: 0x41 },
            Drawn::Copied,
        ]);
    }

    /// `+164CE` with a row's picture (DS:132F `yesno.img`, DS:1339 `accprejt.img`, DS:1346 `newold.img`): drawn at
    /// (59h, 7Fh), the buffer copied.
    pub(crate) fn row_picture(&mut self, at: u16) {
        let name = crate::texts::name(rrc_runtime::original::program().bytes(0x3BA00 + u32::from(at), 13));
        self.drawn.push(Drawn::PictureAt(name, 0x59, 0x7F));
    }

    /// `+167C8` with DS:13D3 2 (`+1689A`): the text editor (`+09EE5`) at (22h, DS:A872 × 8 + 93h: the line after the
    /// question's `lines`), 30 by 10, in the font and colour the bar's lines left (DS:102E's, C0h): its box kept, its
    /// text drawn and the buffer copied (`+09EE9`).
    pub(crate) fn bar_editor(&mut self, buffer: Vec<u8>, most: u16, lines: u16) -> crate::editor::Editor {
        if self.bar_pages.take().is_some() {
            unported("the text editor in the services' bar after a text of more than three lines (ACD.EXE+1689A)");
        }
        let (at, size) = ((0x22, lines.wrapping_mul(8).wrapping_add(0x93)), (30, 10));
        let editor = crate::editor::Editor::new(buffer, at, size, most, false);
        self.drawn.extend([
            Drawn::EditorBox { at, size, font: crate::interface::TEENY_FONT, colour: 0xC0 },
            Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true },
        ]);
        editor
    }

    /// `+16794` and `+167C8`'s drawing: the text's lines (split at 0Ah) in pages, a page each DS:137E line feeds
    /// (`+16794`: 3, as the haggle sets it before its texts, `+19A3A`, `+19EDE`, `+19F45`, and the services at their
    /// questions); the first page in the bar (`bar_page`). With more (`+16818`): "...More" (DS:4B1B) at 11Dh, A9h in
    /// 4Bh in the current font (DS:102E's), the buffer copied, and the pages left wait (`bar_pages`, `page_wait`), the
    /// service's own wait after them.
    pub(crate) fn bar_lines(&mut self, _tick: &Tick, text: &[u8]) {
        let lines: Vec<Vec<u8>> = text.split(|&b| b == 0x0A).map(<[u8]>::to_vec).collect();
        let mut pages: Vec<Vec<Vec<u8>>> = lines.chunks(3).map(<[Vec<u8>]>::to_vec).collect();
        let first = pages.remove(0);
        self.bar_page(first);
        if !pages.is_empty() {
            self.bar_more();
            self.bar_pages = Some(BarPages { pages, row: false });
        }
    }

    /// A page of the bar's text (`+167D7`): the bar kept (`+178CC`), its lines in DS:102E's font at 20h, 91h + 9 a line
    /// in C0h, the buffer copied.
    fn bar_page(&mut self, page: Vec<Vec<u8>>) {
        let texts = page.into_iter().enumerate().map(|(i, l)| (0x20, 0x91 + 9 * i as u16, l)).collect();
        self.drawn.extend([
            Drawn::BarKept,
            Drawn::Texts { font: crate::interface::TEENY_FONT, colour: 0xC0, texts },
            Drawn::Copied,
        ]);
    }

    /// `+16818`'s mark: "...More" (DS:4B1B) at 11Dh, A9h in 4Bh, the buffer copied.
    fn bar_more(&mut self) {
        self.drawn.extend([
            Drawn::Texts {
                font: crate::interface::TEENY_FONT,
                colour: 0x4B,
                texts: vec![(0x11D, 0xA9, Arena::ds_text(MORE))],
            },
            Drawn::Copied,
        ]);
    }

    /// A round of a services' screen while the bar's pages wait (`page_wait`, `+16837`: update_mouse, the pointer left
    /// in the buffer, the buffer copied, until a button is down); clicked, the bar back and the buttons let go
    /// (`+17900`) and the next page, "...More" again if more are left; after the last, the row if it was asked for
    /// (`row_opened`). True while pages are left.
    pub(crate) fn bar_page_poll(&mut self, tick: &Tick) -> bool {
        if !self.page_poll(tick) {
            return true;
        }
        self.bar_back_let_go(tick);
        let Some(mut b) = self.bar_pages.take() else { return false };
        let page = b.pages.remove(0);
        self.bar_page(page);
        if !b.pages.is_empty() {
            self.bar_more();
            self.bar_pages = Some(b);
            return true;
        }
        if b.row {
            self.row_opened(tick);
        }
        false
    }

    /// The sync point of a services' screen: `page_wait` while the bar's pages wait, else its own wait's.
    pub(crate) fn paged_or<'a>(&self, sync: &'a str) -> &'a str {
        if self.bar_pages.is_some() { "page_wait" } else { sync }
    }

    /// The inventory's row chosen (`+2174E`'s end, DS:13C8): none, `+17900` and back. An item of a kind from 80h, or
    /// one not a potion whose condition is 0, can't be sold (DS:1A0D in the bar); a worn one not a potion asks first
    /// (`+20FFC`: `worn_box`; Yes sells, No back to the menu). Then `sell_valued`.
    fn sell_chosen(&mut self, tick: &Tick, row: u16) -> Polled {
        // +172E0: the buffer put back as +17074 kept it; then +20F29 (a row) or +20FF7 (none): the bar back.
        self.drawn.push(Drawn::PutBackBuffer);
        self.bar_back();
        let Some(s) = &mut self.store else { return Polled::Closed };
        self.buttons.flags = s.button_flags;
        s.selling = false;
        let count =
            self.player.record.items.iter().take(0x28).take_while(|i| i.flags & 0x40 != 0).count() as u16;
        if row == crate::listbox::NONE || count == 0 {
            self.buttons_let_go(tick);
            return self.menu_again(tick);
        }
        let row = row.min(count - 1);
        self.resting.room = row as u8;
        let item = self.player.record.items[usize::from(row)].clone();
        let category = crate::items::category(&item);
        if item.kind >= 0x80 || (category != 3 && item.condition == 0) {
            self.bar_message(tick, Arena::ds_text(0x1A0D));
            return self.menu_again(tick);
        }
        if category != 3 && item.flags & 0x80 != 0 {
            if !self.open_choice(tick, &self.worn_box()) {
                self.store_closed();
                return Polled::Closed;
            }
            return Polled::To(Wait::SellWorn);
        }
        self.sell_valued(tick)
    }

    /// The question of the worn item at the inventory's row chosen (DS:13C8).
    fn worn_box(&self) -> ChoiceBox {
        let row = usize::from(self.resting.room);
        let name = self.player.record.items.get(row).map(crate::using::item_name).unwrap_or_default();
        worn_box(&name)
    }

    /// The sale's value (`+20F60`) of the inventory's row chosen (DS:13C8): a potion 100 if it has a price, over 4
    /// (DS:8A70); category 2 its price over 4 (DS:8A70); else its price times its condition over the condition's
    /// most; at least 1 (DS:1391). Then the haggle, the keeper buying (`+1233C`: `+19960` with DH 4): the offer, its
    /// text (a draw of 3) and the row.
    fn sell_valued(&mut self, tick: &Tick) -> Polled {
        let row = u16::from(self.resting.room);
        let Some(item) = self.player.record.items.get(usize::from(row)).cloned() else { return Polled::Closed };
        let category = crate::items::category(&item);
        let value = match category {
            3 | 2 => {
                let v = if category == 3 && item.price != 0 { 100 } else { item.price } >> 2;
                if let Some(s) = &mut self.store {
                    s.sold_value = v;
                }
                v
            }
            _ => {
                if item.max_condition == 0 {
                    unported("an item sold whose condition's most is 0: a division by zero (ACD.EXE+20F96)");
                    return self.menu_again(tick);
                }
                (u64::from(item.condition) * u64::from(item.price) / u64::from(item.max_condition)) as u32
            }
        };
        let value = value.max(1);
        let margin = self.haggle_margins[0];
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.selling = true;
        s.chosen = row;
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        s.price = crate::haggle::opening(value);
        let shown = s.price;
        // +1233C: the haggle with DH 4 (SELLING.DAT), the keeper's name as buying's (DS:1A4C), the item's (+20F34).
        let (keeper, item) = self.haggle_names();
        self.haggle_begun(4, value);
        self.offer_opened(tick, "SELLING.DAT", margin, (&keeper, &item), shown);
        Polled::To(Wait::Offer)
    }

    /// The sale (`+20FAE` on): the item no longer present (& BFh), a worn one's weapon type again (`weapon_type_set`),
    /// the gold more by the price agreed (DS:65B8, the price the text showed); a magic item not a potion nor of category
    /// 2 into the stock (`+21542`, `+20D66`, `+2102C`); the item removed (`item_remove`).
    fn sold(&mut self) {
        let Some(s) = self.store.clone() else { return };
        let index = usize::from(s.chosen);
        let Some(item) = self.player.record.items.get_mut(index) else { return };
        item.flags &= 0xBF;
        let item = item.clone();
        if item.flags & 0x80 != 0 {
            self.weapon_type();
        }
        self.player.gold = self.player.gold.wrapping_add(s.price);
        let category = crate::items::category(&item);
        if category != 2 && category != 3 && item.flags & 1 != 0 {
            self.sold_into_stock(&item, category);
        }
        self.item_remove(index);
    }

    /// `+21542`: the stock's price: the kind's (`+215B8`, the weapons' or the armour's table) times the material's
    /// factor over 4 where it has one, plus the enchantment's; `+20D66`: its record (magic, a weapon, the material,
    /// the kind, the enchantment and its two bytes); `+2102C`: appended to its list, which is sorted by price.
    fn sold_into_stock(&mut self, item: &crate::Item, category: u8) {
        let program = rrc_runtime::original::program();
        let weapon = category != 0;
        let (prices, magic_prices) =
            if weapon { (WEAPON_PRICES, WEAPON_MAGIC_PRICES) } else { (ARMOUR_PRICES, ARMOUR_MAGIC_PRICES) };
        let mut price = u32::from(program.bytes(prices + u32::from(item.kind), 1)[0]);
        if item.material != 0xFF {
            let at = MATERIAL_FACTORS + 2 * u32::from(item.material);
            let factor = u16::from_le_bytes([program.bytes(at, 2)[0], program.bytes(at + 1, 1)[0]]);
            price = (u32::from(factor) * price & 0xFFFF) >> 2;
        }
        if item.magic != 0xFF {
            let at = magic_prices + 2 * u32::from(item.magic);
            let bytes = program.bytes(at, 2);
            price = u32::from(u16::from_le_bytes([bytes[0], bytes[1]])) + (price & 0xFFFF);
        } else if item.material == 0xFF {
            // +215FF: neither, EAX is still the kind (a magic item has one or the other: never met).
            price = u32::from(item.kind);
        }
        let mut record = [0u8; 13];
        record[1] = 1;
        record[2] = u8::from(weapon);
        record[4] = item.material;
        record[5] = item.kind;
        record[6] = item.magic;
        record[7..11].copy_from_slice(&price.to_le_bytes());
        record[11] = item.magic_attribute;
        record[12] = item.magic_amount;
        let Some(s) = &mut self.store else { return };
        if weapon {
            s.weapons_list = false;
            s.weapons.push(record);
            crate::making::price_sorted(&mut s.weapons);
        } else {
            s.armour.push(record);
            crate::making::price_sorted(&mut s.armour);
        }
    }

    /// Back to MENU OPTIONS (`+20DF9`: the mouse, the pointer and the screen as at the start, and its box again).
    pub(crate) fn menu_again(&mut self, tick: &Tick) -> Polled {
        if let Some(s) = &mut self.store {
            s.selling = false;
        }
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        if !self.open_choice(tick, &menu_box()) {
            self.store_closed();
            return Polled::Closed;
        }
        Polled::To(Wait::Menu)
    }

    /// `store_buy` (+210E1): no room in the inventory (`+177F5`: the 40 slots' flags 40h), its message box
    /// (DS:19DE, `+1730C`) and back; else with both lists BUY OPTIONS (`+214C9`), with one its list.
    fn store_buy(&mut self, tick: &Tick) -> Polled {
        if self.player.record.items.iter().all(|i| i.flags & 0x40 != 0) {
            // +21299: "Your inventory is full." (DS:19DE) in +1730C, in the store's font and colour then.
            unported(
                "a message box drawn in the font and colour current then (ACD.EXE+1730C), the presentation's",
            );
            crate::clicks::message_box(&mut self.mouse, &mut self.movement, tick);
            return self.menu_again(tick);
        }
        // +210EB: the bar kept and the gold shown.
        self.gold_shown();
        let Some(s) = &self.store else { return Polled::Closed };
        match (s.armour.is_empty(), s.weapons.is_empty()) {
            (true, _) => self.buy_list(tick, true),
            (false, true) => self.buy_list(tick, false),
            _ => {
                if !self.open_choice(tick, &buy_box()) {
                    return self.menu_again(tick);
                }
                Polled::To(Wait::BuyOptions)
            }
        }
    }

    /// BUY OPTIONS answered: cancelled, back (`+17900`, `+21294`); Weapon or Armor, its list.
    fn buy_option(&mut self, tick: &Tick, choice: crate::choice::Choice) -> Polled {
        match choice {
            None => {
                self.bar_back();
                self.menu_again(tick)
            }
            Some(i) => self.buy_list(tick, i == 0),
        }
    }

    /// The weapons' (`+20A82`) or the armour's (`+20B44`) list in `+17074` (kind 1 or 2, DS:50B0), its rows the stock's.
    fn buy_list(&mut self, tick: &Tick, weapons: bool) -> Polled {
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.weapons_list = weapons;
        let count = if weapons { s.weapons.len() } else { s.armour.len() } as u16;
        // +17074: button_flags kept and 0; the store's list its own (swapped in while it runs).
        s.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        let holiday = s.holiday.then(|| crate::places::holiday(self.clock.minutes).unwrap_or(0));
        let texts = stock_texts(s, weapons, holiday);
        std::mem::swap(&mut self.list, &mut s.list);
        self.list.texts = texts;
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        // +17074, kind 1 or 2 (+1711D, +171AC): the buffer kept whole, and `popup3.img` or `popup4.img` (DS:4F61,
        // DS:4F6C) into it, no palette (+056C8 with 14h).
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(if weapons { WEAPONS_POPUP } else { ARMOUR_POPUP }, 13));
        self.drawn.extend([Drawn::KeepBuffer, Drawn::Picture(picture, 0x14)]);
        self.open_list(tick, STORE_LIST, count, list_row());
        self.store_list_swapped();
        Polled::To(Wait::List)
    }

    /// The store's list's own state and the class list's (mapped) swapped.
    pub(crate) fn store_list_swapped(&mut self) {
        if let Some(s) = &mut self.store {
            std::mem::swap(&mut self.list, &mut s.list);
        }
    }

    /// One round of the store's list (its own state swapped in for it).
    fn store_list_poll(&mut self, tick: &Tick) -> Option<u16> {
        let spec = if self.store.as_ref().is_some_and(|s| s.selling) { SELL_LIST } else { STORE_LIST };
        self.store_list_swapped();
        let row = self.list_poll(tick, spec, list_row());
        self.store_list_swapped();
        row
    }

    /// The list's row chosen (one at or past the count the last, `+172C9`), none back to the menu; else the
    /// record and its price (on the service's holiday its factor, `+163AB`), and the haggle (+19960): the keeper's
    /// offer (`+19ECC`: its text, `+19D3D`'s draw of 3, and the row).
    fn buy_chosen(&mut self, tick: &Tick, row: u16) -> Polled {
        // +172E0: the buffer put back as +17074 kept it; then +21294 (none) or +21203 (a row, after its record): the
        // bar back.
        self.drawn.push(Drawn::PutBackBuffer);
        self.bar_back();
        let Some(s) = &mut self.store else { return Polled::Closed };
        // +17074's end: button_flags as it was.
        self.buttons.flags = s.button_flags;
        let list = if s.weapons_list { &s.weapons } else { &s.armour };
        if row == crate::listbox::NONE || list.is_empty() {
            return self.menu_again(tick);
        }
        let row = row.min(list.len() as u16 - 1);
        let r = list[usize::from(row)];
        let mut price = u32::from_le_bytes([r[7], r[8], r[9], r[10]]);
        // DS:13C8 (`rest_room`, shared) the row chosen.
        self.resting.room = row as u8;
        if s.holiday {
            let h = crate::places::holiday(self.clock.minutes).unwrap_or(0);
            price = holiday_price(price, h, s.weapons_list);
        }
        let margin = self.haggle_margins[0];
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.chosen = row;
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        s.price = crate::haggle::opening(price);
        let shown = s.price;
        // +21206: the haggle with DH 1 (EQUIP.DAT).
        let (keeper, item) = self.haggle_names();
        self.haggle_begun(1, price);
        self.offer_opened(tick, "EQUIP.DAT", margin, (&keeper, &item), shown);
        Polled::To(Wait::Offer)
    }

    /// The keeper's offer answered (`+19ECC`): YES takes it (`+19C89`), then the deal (`+19F1E`: its text, a draw,
    /// the row); NO at a price of 1 or CANCEL, none (`+19BFB`); NO otherwise a counter offer (`crate::haggle`).
    fn offer_answered(&mut self, tick: &Tick, button: u16) -> Polled {
        // +16874: +167C8's end, the bar back (+17900).
        self.bar_back();
        match button {
            0 => {
                let shown = self.store.as_ref().map_or(0, |s| s.price);
                self.store_deal_offered(tick, shown)
            }
            1 if self.store.as_ref().is_some_and(|s| s.price != 1) => {
                // +17900's wait for the buttons to be let go, before the counter offer's editor.
                self.buttons_let_go(tick);
                let Some(mut h) = self.store.as_mut().and_then(|s| s.haggle.take()) else { return Polled::Closed };
                let step = self.counter_asked(tick, &mut h, false);
                self.store_haggled(tick, h, step)
            }
            _ => self.menu_again(tick),
        }
    }

    /// `+19F1E`: the bar back (+17900), `yesno.img` (DS:132F), the deal's text (situation 1, a draw of 3) at the price
    /// in the bar and its row.
    pub(crate) fn deal_offered(&mut self, tick: &Tick, file: &str, margin: u8, names: (&[u8], &[u8]), price: u32) {
        self.bar_back();
        self.row_picture(0x132F);
        let draw = self.random.range(0, 3);
        let text = offer_text(file, 1, margin, draw, names, price);
        self.bar_lines(tick, &text);
        self.row_opened(tick);
    }

    /// `+19960`'s terms for the store's haggle of `kind` (1 buying, 4 selling) at `price`, by the margins (DS:13CA,
    /// DS:13CB, read at `+21239`; `+19999` keeps them) and the player's mood (the personality's percent, `+17447`).
    fn haggle_begun(&mut self, kind: u8, price: u32) {
        let (mood, margins) = (self.mood(), self.haggle_margins);
        if let Some(s) = &mut self.store {
            s.haggle = Some(crate::haggle::Haggle::new(kind, price, margins, mood));
        }
        // +1996B: DS:1034's tiles made current (and DS:102C's font).
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
    }

    /// The player's mood in a haggle (`+17447` of the personality, DS:01D3: its low byte).
    pub(crate) fn mood(&self) -> u8 {
        crate::items::percent(i16::from(self.player.record.attributes[6])) as u8
    }

    /// The store's haggle's file: buying `EQUIP.DAT`, selling `SELLING.DAT`.
    fn store_haggle_file(&self) -> &'static str {
        if self.store.as_ref().is_some_and(|s| s.selling) { "SELLING.DAT" } else { "EQUIP.DAT" }
    }

    /// The store's deal, its text at `shown` (`deal_offered`; the deal pays the store's price).
    fn store_deal_offered(&mut self, tick: &Tick, shown: u32) -> Polled {
        let margin = self.haggle_margins[0];
        let (keeper, item) = self.haggle_names();
        let file = self.store_haggle_file();
        self.deal_offered(tick, file, margin, (&keeper, &item), shown);
        Polled::To(Wait::Deal)
    }

    /// Where the store's haggle went: the editor's or the counter's wait, the deal at the price taken, or the menu.
    fn store_haggled(&mut self, tick: &Tick, h: crate::haggle::Haggle, step: crate::haggle::Step) -> Polled {
        use crate::haggle::Step;
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.haggle = Some(h);
        match step {
            Step::Typing => Polled::To(Wait::Counter),
            Step::Row => Polled::To(Wait::CounterRow),
            Step::Taken { shown, paid } => {
                s.price = paid;
                self.store_deal_offered(tick, shown)
            }
            // The contact's steps come from kinds 5 and 6 alone.
            Step::Left | Step::Insulted | Step::GaveUp | Step::Countered => self.menu_again(tick),
        }
    }

    /// One poll of the counter offer's editor.
    fn store_counter_poll(&mut self, tick: &Tick) -> Polled {
        let Some(mut h) = self.store.as_mut().and_then(|s| s.haggle.take()) else { return Polled::Closed };
        let (keeper, item) = self.haggle_names();
        let file = self.store_haggle_file();
        match self.counter_poll(tick, &mut h, file, (&keeper, &item)) {
            None => {
                if let Some(s) = &mut self.store {
                    s.haggle = Some(h);
                }
                Polled::Again
            }
            Some(step) => self.store_haggled(tick, h, step),
        }
    }

    /// The keeper's counter answered.
    fn store_counter_answered(&mut self, tick: &Tick, button: u16) -> Polled {
        let Some(mut h) = self.store.as_mut().and_then(|s| s.haggle.take()) else { return Polled::Closed };
        let step = self.counter_answered(tick, &mut h, button);
        self.store_haggled(tick, h, step)
    }

    /// The deal answered: YES, the gold (DS:05C2) checked (`+21251`: too little, DS:198C in the bar, none), the item
    /// weighed (`+212A1`, `+166D9`: past the strength's limit, its message, none), the gold taken, the record taken from the stock if it is
    /// magic (`+212E2`, `+21312`), the item built into the inventory's first free slot (`+20CAC`, `+20C9A`) and the
    /// inventory sorted; else none. Back to the menu.
    fn deal_answered(&mut self, tick: &Tick, button: u16) -> Polled {
        // +16874: +167C8's end, the bar back (+17900); +19F51: `negotbut.img` (DS:1322) again.
        self.bar_back();
        self.row_picture(0x1322);
        if button != 0 {
            return self.menu_again(tick);
        }
        if self.store.as_ref().is_some_and(|s| s.selling) {
            self.sold();
            if let Some(s) = &mut self.store {
                s.selling = false;
            }
            return self.menu_again(tick);
        }
        let Some(s) = self.store.clone() else { return Polled::Closed };
        let list = if s.weapons_list { &s.weapons } else { &s.armour };
        let Some(record) = list.get(usize::from(s.chosen)).copied() else { return self.menu_again(tick) };
        let mut choice = crate::making::Choice::from_record(&record);
        // +21251: too little gold, DS:198C in the bar (+16671).
        if self.player.gold < s.price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.menu_again(tick);
        }
        // +212A1: the item's weight, its +1 word as `+20971` or `+20822` would build it; then `+166D9`.
        let built = choice.item();
        if !self.weight_taken(u16::from_le_bytes([built[1], built[2]])) {
            self.too_heavy(tick, false);
            return self.menu_again(tick);
        }
        self.player.gold -= s.price;
        if record[1] == 1
            && let Some(st) = &mut self.store
        {
            let list = if st.weapons_list { &mut st.weapons } else { &mut st.armour };
            list.remove(usize::from(s.chosen));
        }
        // +20971 or +20822 build the item from the record with DS:1391 the price paid.
        choice.set_price(s.price);
        let item = choice.item();
        if let Some(slot) = self.player.record.items.iter_mut().find(|i| i.flags & 0x40 == 0) {
            *slot = crate::Item::from_record(&item);
        }
        self.items_sort();
        self.menu_again(tick)
    }

    /// The haggle's names: the keeper's (buying DS:11D4 at +21206, selling DS:1A4C at +1233C; `+1214B`) by the
    /// province, seeded by the door's entry in the town's stores (`+157F1`); buying, the chosen record's (DS:1395,
    /// `+210A8`); selling, the inventory's item chosen (`item_name`, +20F34 keeps it at DS:1376).
    fn haggle_names(&self) -> (Vec<u8>, Vec<u8>) {
        let lists = &self.town.lists;
        let entry = crate::codes::door_entry(lists, &lists.stores, lists.store_count, self.town.door);
        let keeper = crate::codes::generated_name(self.location.province, false, u32::from_le_bytes(entry));
        let item = self.store.as_ref().and_then(|s| match s.selling {
            true => self.player.record.items.get(usize::from(s.chosen)).map(crate::using::item_name),
            false => {
                let list = if s.weapons_list { &s.weapons } else { &s.armour };
                list.get(usize::from(s.chosen)).map(record_name)
            }
        });
        (keeper, item.unwrap_or_default())
    }

    /// `+19960`'s first offer (`+19EC1`, situation 0): `negotbut.img` (DS:1322) at (59h, 7Fh) (+199B5); with a price of
    /// 1 `yesno.img` (DS:132F) over it (+19ED4); the text (`offer_text`, its draw of 3) in the bar (+16794, +167C8) and
    /// the row's set-up (`row_opened`).
    pub(crate) fn offer_opened(&mut self, tick: &Tick, file: &str, margin: u8, names: (&[u8], &[u8]), price: u32) {
        self.row_picture(0x1322);
        if price == 1 {
            self.row_picture(0x132F);
        }
        let draw = self.random.range(0, 3);
        let text = offer_text(file, 0, margin, draw, names, price);
        self.bar_lines(tick, &text);
        self.row_opened(tick);
    }

    /// `+17941`'s set-up: the buttons let go twice (`wait_buttons_up`), the screen; after the bar's last page while its
    /// pages wait (`bar_page_poll`).
    pub(crate) fn row_opened(&mut self, tick: &Tick) {
        if let Some(b) = &mut self.bar_pages {
            b.row = true;
            return;
        }
        // +17941: the pointer taken off (`+0541E`), the buttons let go, the buffer copied.
        self.drawn.extend([Drawn::PointerOff, Drawn::Copied]);
        let _ = self.release_buttons(tick, 0xFF);
    }

    /// One round of `+17941` (`row_wait`): update_mouse; a button down on the row picks its third by x.
    pub(crate) fn row_poll(&mut self, tick: &Tick) -> Option<u16> {
        self.mouse.update(&mut self.movement.buttons, tick);
        // +17962: the pointer drawn into the buffer at the mouse (`+077EC`), the buffer copied.
        self.pointer_kept();
        if self.movement.buttons == 0 {
            return None;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if !(ROW[0]..=ROW[1]).contains(&x) || !(ROW[2]..=ROW[3]).contains(&y) {
            return None;
        }
        let mut edge = 0x88;
        let mut button = 0;
        while x > edge && button < 3 {
            edge += 0x2D;
            button += 1;
        }
        Some(button)
    }

    /// `+20E46`: the stock written back (`+20E66`: not ported yet), DS:137F and DS:13C9 FFh, the clip and the screen
    /// as they were (`+16DF3`: the presentation's) and the interface drawn again (DS:0D39 | 80h).
    pub(crate) fn store_closed(&mut self) {
        self.town.service = crate::places::NO_SERVICE;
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
        self.screen_back();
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
