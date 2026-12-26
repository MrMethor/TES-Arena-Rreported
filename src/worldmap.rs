//! The world map and the journey (roadmap phase 8; notes/systems.md, "The world map and the journey").
//!
//! `world_map` (ACD.EXE+26F70, from `world_map_key`) runs a screen of regions (`regions.rs`: tamriel.mnu, DS:6C56),
//! a region a province: its handler (`+270E6`) runs the province's own (mapbtns.mnu, DS:6C7C) inside it, whose
//! round (`+27595`) takes the place nearest the mouse (`+27AEA`) and, a button down, picks it (`+27334`) and says
//! how far it is (`+273F3`, the days by `journey.rs`); its Travel button (`+2773D`) makes the journey: the days
//! (and for a long one a draw of five either way, kept by rangers only: quirk `journey_days_variation_lost`), a
//! ranger's fewer (`+27CC0`), each 1440 minutes (`+148A9`), then some hours, and the place set (`+15428`) with
//! its text of arrival made (`+27867`). Its Back closes it; the world map then opens again, or after a journey
//! closes too, and `world_map` ends (its `location_kind` by the place) as `world_map_key` ends the world loop. Its
//! Search (`+27314`) asks a place's name (`+17570`'s editor) and picks the first of the province's 32 cities, towns
//! and villages with that name; a name not found, or none, lists them (`+17070` kind 8) to pick one; either then
//! as a click picks it.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::location::{LOCATION, LOCATIONS, province_record};
use crate::regions::{PROVINCE_MAP, Round, WORLD};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// `button_flags`: the screen ends; drawn (`+0541E`'s).
const CLOSE: u8 = 1;
const SHOWN: u8 = 2;
/// The province record's places: 32 cities, towns and villages, 16 dungeons.
const PLACES: u16 = 0x20;
const DUNGEONS: u16 = 0x10;
/// A place's flags: a dungeon found (+18h & 2).
const FOUND: u8 = 2;
/// The Imperial Province: its map has no places to pick (`+27AEA`).
const IMPERIAL: u8 = 8;
/// The program's second data segment (3276h), in the image.
const SEGMENT_3276: u32 = 0x32760;
/// `+27AEA`'s nearest to begin with.
const FAR: u16 = 0x3E8;
/// A ranger's class (`+27CC0`).
const RANGER: u8 = 0x0E;
/// `+148A9`'s days, at most.
const MOST_DAYS: i16 = 0x7D0;
/// The Search's name (`+27A2C`'s `+17570`): its prompt (DS:6AD1, "Enter the name of the city or press Enter key for
/// a list.") in `+17574`'s frame (DS:4FBC, `%s\r`); the editor at x 55h (`+17574`: y 100, 15 a character and 5 more
/// wide, 0Ch high), 20 characters at most.
const SEARCH_PROMPT: u32 = DS + 0x6AD1;
const PROMPT_FORMAT: u32 = DS + 0x4FBC;
const SEARCH_AT: (u16, u16) = (0x55, 100);
const SEARCH_MOST: u16 = 0x14;
const SEARCH_ROWS: u16 = 0x0C;
/// The province map's colour (EEh, `+2763E`): its boxes' text and the Search's.
const MAP_COLOUR: u8 = 0xEE;
/// The Search's list (`+17070` kind 8, `+1726C`): DS:5006's spec, popup8.img (DS:4F9A), the texts in EEh and F0h.
const SEARCH_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
const SEARCH_POPUP: u32 = DS + 0x4F9A;

/// The destination (DS:1929 on, `+2755A`): its name (20 bytes), province (193D), place on its province's map
/// (193E, 1940), id (1942: a city's, town's or village's global id, a dungeon's place in the list), type (1943: 0
/// a city, 1 a town, 2 a village, 3 a dungeon), flags (1944) and latitude (1945, `+157DA`); DS:12A8 its province.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Destination {
    pub name: Vec<u8>,
    pub province: u8,
    pub x: u16,
    pub y: u16,
    pub id: u8,
    pub kind: u8,
    pub flags: u8,
    pub latitude: u16,
}

/// The destination's name's length (DS:1929 to DS:193D).
const NAME: usize = 0x14;

/// The province map's Search (`+27314`) while it waits: its name's editor (`+17574`) or the province's places in a
/// list (`+17070` kind 8: its own state, and `button_flags` as it opened).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Search {
    Name(crate::editor::Running),
    List { list: crate::listbox::ListBox, button_flags: u8 },
}

/// The world map while it shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldMap {
    /// A province's map runs inside the world map's handler: the world map's round goes on after the step given
    /// (`Round::Nested`) once it ends; 0, none.
    pub inner: u8,
    /// `button_flags` as `+3241A` kept them (DS:9686's), for `+32446` to put back.
    pub kept_flags: u8,
    /// DS:47E1: the province shown.
    pub province: u8,
    /// DS:6C28: a place picked; DS:6C41: the town the player is outside of picked (from the wilderness).
    pub picked: bool,
    pub home: bool,
    /// DS:12A2: travelled.
    pub travelled: bool,
    /// Opened by a dungeon's way out (`+04563`), not the key (`+25804`): its close is that one's.
    #[serde(default)]
    pub from_dungeon: bool,
    /// What `level_number` gets back as it closes (wall_hit's after its leaving task), wrapping.
    #[serde(default)]
    pub level_back: u8,
    /// The staff dungeon's screen waits for its click (`+29612`), and whether its end is a journey's.
    #[serde(default)]
    pub dungeon_text: bool,
    #[serde(default)]
    pub journey: bool,
    /// Travel's question of the player's condition (`+1621B`) waits: the province map's round goes on from this
    /// step once it is answered; 0, none.
    #[serde(default)]
    pub question: u8,
    /// The province map's Search waits: the province map's round goes on from `search_step` once it ends.
    #[serde(default)]
    pub search: Option<Search>,
    #[serde(default)]
    pub search_step: u8,
    /// DS:A8BC: the place nearest the mouse (0 to 47, `+27AEA`); DS:A8AE: the one picked; DS:A8C4: the province map's
    /// rounds (its blinking).
    pub nearest: u16,
    pub chosen: u16,
    pub rounds: u8,
    pub destination: Destination,
    /// DS:1927: the journey's days; DS:3FF2: its minutes, as its message says (`journey.rs`); DS:3FF9: its distance.
    pub days: u16,
    pub minutes: u32,
    pub distance: u16,
    /// The location's id, type and province as the map opened (`+26F9E`).
    pub before: [u8; 3],
    /// The level's map and floor while it shows (`world_map_key`'s `+0A611` lets their memory go, `+0A6B5` has
    /// them back).
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    /// The level's second map (MAP2), let go with them.
    #[serde(default)]
    pub map2: Option<Vec<u16>>,
}

impl Arena {
    /// `world_map` (+26F70) opened: the selection cleared (`+27719`), DS:6C28, DS:12A2 and DS:6C41 none, the place
    /// as it was kept, DS:A8AE and DS:A8BC 0, the colours and the blinking pictures (the presentation's), then
    /// `button_flags` | 2, the pointer off and its screen of regions (DS:6C56).
    pub(crate) fn world_map(&mut self, tick: &Tick) {
        // +26F7A: the clip the screen; +08FC4: the buttons let go.
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        let _ = self.release_buttons(tick, 0xFF);
        self.destination_cleared();
        self.world_map = Some(WorldMap {
            before: [self.location.id, self.location.kind, self.location.province],
            map: self.map.take(),
            floor: self.floor.take(),
            map2: self.map2.take(),
            ..WorldMap::default()
        });
        self.map_let_go();
        // +26F99: the palette faded to black, the buffer and the screen cleared (+16EF2); +26FFC: DS:B7E4 0, DS:9288
        // EEh (the presentation's).
        // +26FD1: parch.cif read (+26FC9) into DS:1038 and made current.
        self.buttons.flags |= SHOWN;
        self.drawn.extend([
            crate::drawn::Drawn::Darkened,
            crate::drawn::Drawn::Tiles(crate::interface::PARCHMENT),
            crate::drawn::Drawn::PointerOff,
        ]);
        self.open_regions(tick, WORLD);
        self.world_map_drawn();
    }

    /// `+27719`: the destination cleared.
    fn destination_cleared(&mut self) {
        self.destination_name = vec![0; NAME];
        self.destination_province = 0;
        self.destination_place = vec![0; 2];
    }

    /// The world map's picture (`+31A24`, DS:B7E4 0: the palette faded to black in 6 steps; its file, the picture and
    /// then its palette read; its set-up's call, `+270AE`: of DS:6BAA's file (outprov.cif), the IMG of the province
    /// the player is in (`+17608`) at its place; the buffer copied, the palette faded to the file's in 6 steps): the
    /// presentation's.
    fn world_map_drawn(&mut self) {
        let program = rrc_runtime::original::program();
        let name = crate::texts::name(program.bytes(DS + 0x6C35, 13));
        let marks = crate::texts::name(program.bytes(DS + 0x6BAA, 13));
        self.drawn.extend([
            crate::drawn::Drawn::FadedOut(6),
            crate::drawn::Drawn::Cleared,
            crate::drawn::Drawn::Picture(name.clone(), 0x10),
            crate::drawn::Drawn::Face(marks, self.location.province),
            crate::drawn::Drawn::Copied,
            crate::drawn::Drawn::FadedIn(name, 6),
        ]);
    }

    /// The world map's waits (`region_wait`, its own and its provinces' maps'), from the poll. True when it closed.
    pub(crate) fn world_map_tick(&mut self, tick: &Tick) -> bool {
        if self.world_map.is_none() {
            unported("a wait in a world map the port didn't open (a transplant into it)");
            return false;
        }
        if self.world_map.as_ref().is_some_and(|w| w.dungeon_text) {
            return self.dungeon_text_poll(tick, false);
        }
        // The waits' polls and passes in the pass, by their sync points: the region's, the condition's question's,
        // the Search's.
        let mut counts: Vec<(&'static str, u64, u64)> = Vec::new();
        let mut arrived = false;
        let mut from = 0;
        loop {
            let question = self.world_map.as_ref().map_or(0, |w| w.question);
            let wait = self.world_map_waits_at();
            let at = counts.iter().position(|c| c.0 == wait).unwrap_or_else(|| {
                counts.push((wait, 0, 0));
                counts.len() - 1
            });
            if arrived {
                // +315C9: the poll's `button_flags` & 1 ends the loop there; with it set, the hit is a tick only
                // where the next tick is this wait and the gate counts it (a journey's click), else the loop ends
                // (the pass goes on past a hit Clockwork's gate passed over).
                let closing = wait == "region_wait" && self.buttons.flags & CLOSE != 0;
                let waits = if closing && tick.next.is_some_and(|next| next != "region_wait") {
                    tick.inputs.go_round("region_wait");
                    false
                } else {
                    self.arrives(wait, tick, counts[at].1, counts[at].2)
                };
                if waits {
                    return false;
                }
                counts[at].2 += 1;
            }
            counts[at].1 += 1;
            arrived = true;
            if question != 0 {
                // +1621B's choice box polled; answered, the rest of Travel (+27782) and the province's round on.
                let Some(choice) = self.choice_poll(tick, &condition_box()) else { continue };
                if let Some(w) = &mut self.world_map {
                    w.question = 0;
                }
                if choice == Some(0) {
                    self.journey_taken(tick);
                }
                from = question;
                arrived = false;
                continue;
            }
            if self.world_map.as_ref().is_some_and(|w| w.search.is_some()) {
                // The Search's editor or list polled; ended, the province's round on.
                if self.search_poll(tick) {
                    from = self.world_map.as_ref().map_or(0, |w| w.search_step);
                    arrived = false;
                }
                continue;
            }
            let inner = self.world_map.as_ref().map_or(0, |w| w.inner);
            let screen = if inner != 0 { PROVINCE_MAP } else { WORLD };
            // After a journey the world map's table isn't set up again: the rest of its round has the province
            // map's regions (quirk `world_round_province_regions`).
            let travelled = self.world_map.as_ref().is_some_and(|w| w.travelled);
            let table = if from != 0 && travelled && rrc_runtime::keeps("world_round_province_regions") {
                PROVINCE_MAP
            } else {
                screen
            };
            match self.regions_round_in(tick, screen, table, std::mem::take(&mut from)) {
                Round::Waits => {}
                Round::Nested(step) => {
                    // In the province's map, a handler's screen of its own is the Search's or Travel's question
                    // (+1621B).
                    if let Some(w) = &mut self.world_map {
                        if inner != 0 && w.search.is_some() {
                            w.search_step = step;
                        } else if inner != 0 {
                            w.question = step;
                        } else {
                            w.inner = step;
                        }
                    }
                }
                Round::Ended if inner != 0 => {
                    // The province's map ended: the rest of its handler, and the world map's round after it.
                    self.province_closed(tick);
                    from = inner;
                    arrived = false;
                }
                Round::Ended => return self.world_map_closed(tick),
            }
        }
    }

    /// The world map's wait: the staff dungeon's screen's click, Travel's question's, the Search's editor's or list's,
    /// else the region's.
    pub(crate) fn world_map_waits_at(&self) -> &'static str {
        match &self.world_map {
            Some(w) if w.dungeon_text => "click",
            Some(w) if w.question != 0 => "choice_wait",
            Some(WorldMap { search: Some(Search::Name(running)), .. }) => running.wait.sync(),
            Some(WorldMap { search: Some(Search::List { .. }), .. }) => "list_wait",
            _ => "region_wait",
        }
    }

    /// `+27314`, the province map's Search: `+27A2C`'s name (DS:9C62's 500 bytes cleared, `+077C8`) asked by
    /// `+17570`: the key queue emptied (`+0710E`), the prompt's box (`text_box`, flags 7: kept under, centred;
    /// padding 0Ah) in the font, tiles and colour current (DS:102C's, parch.cif, EEh), the dissolve to the buffer
    /// (`+16937`), and the editor (`+09EE5`) on DS:9C62, Esc not ending it. True: its wait.
    pub(crate) fn search(&mut self, tick: &Tick) -> bool {
        use crate::drawn::Drawn;
        let font = crate::interface::MENU_FONT;
        crate::editor::empty_key_queue(tick);
        let prompt = crate::to_nul(rrc_runtime::original::program().bytes(SEARCH_PROMPT, 0x80)).to_vec();
        let text = crate::creation::format_texts(&crate::choice::text(PROMPT_FORMAT), &[prompt]);
        self.drawn.push(Drawn::TextBox {
            text,
            flags: 7,
            clip: crate::interface::SCREEN_CLIP,
            padding: 0x0A,
            font,
            tiles: crate::interface::PARCHMENT,
            colour: MAP_COLOUR,
            current: false,
        });
        self.dissolve();
        let size = (SEARCH_MOST * 15 + 5, SEARCH_ROWS);
        // +09EE9: the editor's box kept, its text drawn, the buffer copied.
        self.drawn.extend([Drawn::Copied, Drawn::EditorBox { at: SEARCH_AT, size, font, colour: MAP_COLOUR }]);
        crate::editor::empty_key_queue(tick);
        let buffer = vec![0u8; usize::from(SEARCH_MOST) + 1];
        self.box_kept(tick, "name_prompt_box");
        let editor = crate::editor::Editor::new(buffer, SEARCH_AT, size, SEARCH_MOST, false);
        self.drawn.push(Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true });
        if let Some(w) = &mut self.world_map {
            w.search = Some(Search::Name(crate::editor::Running { editor, ..crate::editor::Running::default() }));
        }
        true
    }

    /// A round of the Search's wait: its editor's or its list's. True when the Search ended.
    fn search_poll(&mut self, tick: &Tick) -> bool {
        use crate::drawn::Drawn;
        let Some(search) = self.world_map.as_mut().and_then(|w| w.search.take()) else { return true };
        match search {
            Search::Name(mut running) => match self.edit_poll(tick, &mut running) {
                crate::editor::Polled::Again => {
                    self.search_kept(Search::Name(running));
                    false
                }
                crate::editor::Polled::Ended(_) => {
                    // +17574's end: the box taken off (+0933C), the dissolve (+16937), the buffer copied.
                    self.drawn.push(Drawn::TextBoxEnd);
                    self.dissolve();
                    self.drawn.extend([Drawn::Copied, Drawn::Copied]);
                    self.search_named(tick, running.editor.text())
                }
            },
            Search::List { mut list, button_flags } => {
                std::mem::swap(&mut self.list, &mut list);
                let row = self.list_poll(tick, SEARCH_LIST, list_row());
                std::mem::swap(&mut self.list, &mut list);
                let Some(row) = row else {
                    self.search_kept(Search::List { list, button_flags });
                    return false;
                };
                // +17074's end: the buffer put back (+172E0), `button_flags` back. None chosen (+172C9: a row past
                // the count made the last, FFFFh's low byte only, still negative), `+27A89`: nothing found, and the
                // Search returns there.
                self.drawn.push(Drawn::PutBackBuffer);
                self.buttons.flags = button_flags;
                if row == crate::listbox::NONE {
                    return true;
                }
                self.search_found(tick, row)
            }
        }
    }

    fn search_kept(&mut self, search: Search) {
        if let Some(w) = &mut self.world_map {
            w.search = Some(search);
        }
    }

    /// `+27A4A`, the name asked: begun by a letter, the first of the province's 32 cities, towns and villages whose
    /// name it is (`+27A9E`: `+09C2C`, letters' case aside, to the name's zero) found; else (`+27A5C`) their names
    /// copied one after another into DS:9C62 (`+09CA0`) and listed. True when the Search ended.
    fn search_named(&mut self, tick: &Tick, text: &[u8]) -> bool {
        let Some(w) = &self.world_map else { return true };
        let Some(record) = province_record(self.games.slot, w.province) else { return true };
        let upper = |b: u8| if b.is_ascii_lowercase() { b - 0x20 } else { b };
        let name = |i: u16| &record[LOCATIONS + LOCATION * usize::from(i)..];
        if (b'A'..=b'Z').contains(&(text.first().copied().unwrap_or(0) & 0xDF)) {
            let same = |n: &[u8]| {
                for (k, &a) in n.iter().enumerate() {
                    let (a, b) = (upper(a), upper(text.get(k).copied().unwrap_or(0)));
                    if a != b {
                        return false;
                    }
                    if a == 0 {
                        return true;
                    }
                }
                false
            };
            if let Some(i) = (0..PLACES).find(|&i| same(name(i))) {
                return self.search_found(tick, i);
            }
        }
        let texts: Vec<Vec<u8>> = (0..PLACES).map(|i| crate::to_nul(name(i)).to_vec()).collect();
        self.search_list(tick, texts);
        false
    }

    /// `+17070` kind 8 with the province's names: `button_flags` kept and 0, the list's own state in, the buffer
    /// kept and popup8.img (`+17278`), the rows in the font current (DS:102C's) and EEh.
    fn search_list(&mut self, tick: &Tick, texts: Vec<Vec<u8>>) {
        let button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        let mut list = crate::listbox::ListBox::default();
        std::mem::swap(&mut self.list, &mut list);
        self.list.texts = texts;
        self.list.font = crate::interface::MENU_FONT;
        self.list.colours = [MAP_COLOUR, 0xF0, 0xF9, 0xF2, 0xF5];
        self.list_popup(SEARCH_POPUP);
        self.open_list(tick, SEARCH_LIST, PLACES, list_row());
        std::mem::swap(&mut self.list, &mut list);
        self.search_kept(Search::List { list, button_flags });
    }

    /// A place found (DS:A8AE): picked as a click picks it (`+27334`), and picked, DS:6C28 1 and its message
    /// (`+273F3`); then (`+27329`) the buttons let go (`+1775D`) and the key queue emptied (`+0710E`). True: the
    /// Search ended.
    fn search_found(&mut self, tick: &Tick, place: u16) -> bool {
        if let Some(w) = &mut self.world_map {
            w.chosen = place;
        }
        if self.place_picked(tick) {
            if let Some(w) = &mut self.world_map {
                w.picked = true;
            }
            self.destination_message(tick);
        }
        self.buttons_let_go(tick);
        crate::editor::empty_key_queue(tick);
        true
    }

    /// The handler of the world map's provinces (`+270E6`): DS:A8BA the first place, DS:A8C4 0, the province the
    /// region's place, its record read (`+14754`), its map drawn (the presentation's), `+3241A` (`button_flags` & FEh,
    /// the key queue emptied, the flags kept), `button_flags` | 2, the pointer off, and its screen of regions.
    pub(crate) fn province_opened(&mut self, tick: &Tick) {
        let province = self.buttons.index as u8;
        (self.province_loaded, self.province_shown) = (province, province);
        crate::editor::empty_key_queue(tick);
        self.buttons.flags &= !CLOSE;
        let kept = self.buttons.flags;
        if let Some(w) = &mut self.world_map {
            w.rounds = 0;
            w.province = province;
            w.kept_flags = kept;
        }
        let name = crate::creation::nth_text(DS + 0x6BB6, usize::from(province));
        // +27102: the palette faded to black, the buffer and the screen cleared (+16EF2); the province's picture's
        // palette (84h: colour 0, which the screen holds while the picture is read, all but black), then the picture (4);
        // DS:B7E4 1: its screen of regions fades nothing.
        self.drawn.extend([
            crate::drawn::Drawn::Darkened,
            crate::drawn::Drawn::Picture(crate::texts::name(&name), 0x84),
            crate::drawn::Drawn::Held,
            crate::drawn::Drawn::Picture(crate::texts::name(&name), 4),
        ]);
        // +2713A: its places; +2713D: the buffer kept in page 4, which each round puts back.
        self.province_places_drawn(province);
        self.drawn.push(crate::drawn::Drawn::RegionsKept);
        self.buttons.flags |= SHOWN;
        self.drawn.push(crate::drawn::Drawn::PointerOff);
        self.open_regions(tick, PROVINCE_MAP);
        // +31A24 with DS:B7E4 1: its file's picture (mapbtns.mnu, DS:6C29) at its place, no palette, nothing faded;
        // the buffer copied.
        let buttons = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x6C29, 13));
        self.drawn.extend([crate::drawn::Drawn::Picture(buttons, 0x10), crate::drawn::Drawn::Copied]);
    }

    /// `+271D8`: the province's places drawn, each group's raw picture (`+27295`, read whole) centred on each place
    /// (its record's +14h and +16h), colour 0 left out: its cities (city.img, 16 by 11; the Imperial Province's
    /// one), its dungeons but the first, those found (flags & 2: dungeon.img, 14 by 8), the first, the staff's,
    /// found (stafdung.cif's IMG of the province at its place, `+17608`), then but in the Imperial Province its
    /// towns (town.img, 9 by 10) and villages (village.img, 8 by 8).
    fn province_places_drawn(&mut self, province: u8) {
        use crate::drawn::Drawn;
        let Some(record) = province_record(self.games.slot, province) else { return };
        let program = rrc_runtime::original::program();
        let file = |at: u32| crate::texts::name(program.bytes(DS + at, 13));
        let place = |i: u16| {
            let at = LOCATIONS + LOCATION * usize::from(i);
            let word = |o: usize| u16::from_le_bytes([record[at + o], record[at + o + 1]]);
            (word(0x14), word(0x16), record[at + 0x18])
        };
        let icons = |at: u32, size: (u16, u16), places: std::ops::Range<u16>, found_only: bool| Drawn::Icons {
            file: file(at),
            size,
            at: places
                .map(place)
                .filter(|&(_, _, flags)| !found_only || flags & FOUND != 0)
                .map(|(x, y, _)| (x, y))
                .collect(),
        };
        let cities = if province == IMPERIAL { 1 } else { 8 };
        self.drawn.push(icons(0x6B80, (0x10, 0x0B), 0..cities, false));
        self.drawn.push(icons(0x6B9E, (0x0E, 8), PLACES + 1..PLACES + DUNGEONS, true));
        if place(PLACES).2 & FOUND != 0 {
            self.drawn.push(Drawn::Face(file(0x6ABC), province));
        }
        if province != IMPERIAL {
            self.drawn.push(icons(0x6B89, (9, 0x0A), 8..0x10, false));
            self.drawn.push(icons(0x6B92, (8, 8), 0x10..PLACES, false));
        }
    }

    /// `+2768F`: a place marked: the staff's dungeon (a dungeon, `chosen` modulo 40h 20h) by its rectangle (x less 8,
    /// y less 10, 16h by 11h) through a table that makes colour DCh DFh, or C2h where `chosen` is the location's id
    /// in its province; else the `kind`-th IMG of the CIF at DS:`file` (`+07428` read it as the world map opened)
    /// centred on the place.
    fn place_marked(&mut self, (x, y): (u16, u16), kind: u8, file: u32, chosen: u16) {
        use crate::drawn::Drawn;
        let province = self.world_map.as_ref().map_or(0, |w| w.province);
        if kind == 3 && chosen % 0x40 == 0x20 {
            let here = chosen == u16::from(self.location.id) && province == self.location.province;
            self.drawn.push(Drawn::Remapped {
                x: x.wrapping_sub(8),
                y: y.wrapping_sub(0x0A),
                size: (0x16, 0x11),
                from: 0xDC,
                to: if here { 0xC2 } else { 0xDF },
            });
            return;
        }
        let file = crate::texts::name(rrc_runtime::original::program().bytes(DS + file, 13));
        self.drawn.push(Drawn::Marked { file, index: kind, x, y });
    }

    /// The rest of `+270E6` as the province's map ends: `button_flags` as kept (`+32446`), | 2, the pointer off, the
    /// buffer cleared; after a journey the world map closed (`+31596`), else open again (`+31A24`).
    fn province_closed(&mut self, tick: &Tick) {
        let Some(w) = &mut self.world_map else { return };
        w.inner = 0;
        let travelled = w.travelled;
        self.buttons.flags = w.kept_flags | SHOWN;
        self.drawn.extend([crate::drawn::Drawn::PointerOff, crate::drawn::Drawn::Cleared]);
        if travelled {
            self.buttons.flags |= CLOSE;
        } else {
            self.open_regions(tick, WORLD);
            self.world_map_drawn();
        }
    }

    /// `+27595`, the province's map's round: the place nearest the mouse (`+27AEA`); the pictures (the place the
    /// player is at blinking, the nearest's name: the presentation's); a button down, DS:6C28 1, it picked
    /// (`+27334`) and, picked, its message (`+273F3`); DS:A8C4 one more.
    pub(crate) fn province_round(&mut self, tick: &Tick) {
        use crate::drawn::Drawn;
        self.nearest_place();
        // +2759E: the province's map put back (only the last of rounds that drew nothing else is kept: each puts it
        // back whole); the player's place marked (mapout.cif's IMG by the location's type) where this is the player's
        // province; the nearest's name (its record's, at its y less DS:6AA0's by its type: 2 where that is
        // negative).
        let round = |d: &Drawn| {
            matches!(
                d,
                Drawn::Marked { .. }
                    | Drawn::Remapped { .. }
                    | Drawn::PlaceName { .. }
                    | Drawn::Copied
                    | Drawn::PointerPoll(..)
            )
        };
        if let Some(i) = self.drawn.iter().rposition(|d| matches!(d, Drawn::RegionsBack))
            && self.drawn[i + 1..].iter().all(round)
        {
            self.drawn.truncate(i);
        }
        self.drawn.push(Drawn::RegionsBack);
        let Some(w) = &self.world_map else { return };
        let (province, nearest) = (w.province, if w.province == IMPERIAL { 0 } else { w.nearest });
        if province == self.location.province {
            let l = &self.location;
            let (at, kind, id) = ((l.x, l.y), l.kind, u16::from(l.id));
            self.place_marked(at, kind, 0x6AB1, id);
        }
        if let Some(record) = province_record(self.games.slot, province) {
            let at = LOCATIONS + LOCATION * usize::from(nearest);
            let word = |o: usize| u16::from_le_bytes([record[at + o], record[at + o + 1]]);
            let text: Vec<u8> = record[at..at + 0x14].iter().copied().take_while(|&b| b != 0).collect();
            let kind = match nearest {
                0..8 => 1,
                8..0x10 => 0,
                0x10..PLACES => 2,
                _ => 3,
            };
            let lift = u16::from(rrc_runtime::original::program().bytes(DS + 0x6AA0 + kind, 1)[0]);
            let y = word(0x16).wrapping_sub(lift);
            let y = if (y as i16) < 0 { 2 } else { y };
            self.drawn.push(Drawn::PlaceName { text, x: word(0x14), y });
        }
        if self.movement.buttons != 0 {
            if let Some(w) = &mut self.world_map {
                w.picked = true;
                w.chosen = w.nearest;
            }
            if self.place_picked(tick) {
                self.destination_message(tick);
            }
        }
        if let Some(w) = &mut self.world_map {
            w.rounds = w.rounds.wrapping_add(1);
        }
        // +27664: a place picked, three rounds in four it blinks (mapblink.cif's IMG by its type) where it is in this
        // province; then the region loop's poll copies the buffer.
        if let Some(w) = &self.world_map
            && w.picked
            && w.rounds & 3 != 0
            && w.destination.province == w.province
        {
            let d = &w.destination;
            let (at, kind, chosen) = ((d.x, d.y), d.kind, w.chosen);
            self.place_marked(at, kind, 0x6AA4, chosen);
        }
        self.drawn.push(Drawn::Copied);
    }

    /// `+27AEA`: but in the Imperial Province, the place nearest the mouse (`+27B39`: the larger distance and a
    /// quarter of the smaller, at most the nearest's so far, the later of equal ones): the 32 cities, towns and
    /// villages, then the 16 dungeons found (flags & 2).
    fn nearest_place(&mut self) {
        let Some(w) = &self.world_map else { return };
        if w.province == IMPERIAL {
            return;
        }
        let Some(record) = province_record(self.games.slot, w.province) else { return };
        let (mx, my) = (self.mouse.x, self.mouse.y);
        let mut best = FAR;
        let mut nearest = w.nearest;
        for i in 0..PLACES + DUNGEONS {
            let at = LOCATIONS + LOCATION * usize::from(i);
            if i >= PLACES && record[at + 0x18] & FOUND == 0 {
                continue;
            }
            let x = u16::from_le_bytes([record[at + 0x14], record[at + 0x15]]);
            let y = u16::from_le_bytes([record[at + 0x16], record[at + 0x17]]);
            let dx = (mx.wrapping_sub(x) as i16).unsigned_abs();
            let dy = (my.wrapping_sub(y) as i16).unsigned_abs();
            let (small, large) = if dx > dy { (dy, dx) } else { (dx, dy) };
            let d = (small >> 2).wrapping_add(large);
            if d <= best {
                best = d;
                nearest = i;
            }
        }
        if let Some(w) = &mut self.world_map {
            w.nearest = nearest;
        }
    }

    /// `+27334`: the place picked (DS:A8AE). The town the player is at (its id the location's, not a dungeon's)
    /// is refused, "You are already in..." (DS:500C, `+27ACB`) and DS:6C28 none, unless outside it (`world_flags2`
    /// & 200h: DS:6C41 1); so is the dungeon the player is at (a dungeon in the location's province at its
    /// place). Else the destination (`+2755A`): its id (a city's, town's or village's the province × 32 + its
    /// place, a byte; a dungeon's its place), type by its place, place, flags, name and latitude. True when picked.
    fn place_picked(&mut self, tick: &Tick) -> bool {
        let Some(w) = &mut self.world_map else { return false };
        w.home = false;
        let (province, chosen) = (w.province, w.chosen);
        w.destination.province = province;
        self.destination_province = province;
        let Some(record) = province_record(self.games.slot, province) else { return false };
        let at = LOCATIONS + LOCATION * usize::from(chosen);
        let place = |o: usize| u16::from_le_bytes([record[at + o], record[at + o + 1]]);
        let (id, kind) = if chosen < PLACES {
            let id = (u16::from(province) << 5).wrapping_add(chosen) as u8;
            if id == self.location.id && self.location.kind != 3 {
                if self.flags.world2 & 0x200 == 0 {
                    self.already_here(tick);
                    return false;
                }
                if let Some(w) = &mut self.world_map {
                    w.home = true;
                }
            }
            let kind = match chosen {
                0..8 => 0,
                8..16 => 1,
                _ => 2,
            };
            (id, kind)
        } else {
            if self.location.kind == 3
                && province == self.location.province
                && (place(0x14), place(0x16)) == (self.location.x, self.location.y)
            {
                self.already_here(tick);
                return false;
            }
            (chosen as u8, 3)
        };
        let (x, y) = (place(0x14), place(0x16));
        let name = record[at..at + 0x14].to_vec();
        self.destination_place = vec![x, y];
        // +09CA0: to its NUL.
        let end = name.iter().position(|&b| b == 0).map_or(name.len(), |n| n + 1);
        self.destination_name.resize(NAME, 0);
        self.destination_name[..end].copy_from_slice(&name[..end]);
        let (_, gy) = crate::location::world_place(self.games.slot, x, y, province);
        let latitude = gy.wrapping_sub(0x64).wrapping_neg().wrapping_add(0x200) & 0x1FF;
        let Some(w) = &mut self.world_map else { return false };
        w.destination = Destination {
            name,
            province,
            x,
            y,
            id,
            kind,
            flags: record[at + 0x18],
            latitude,
        };
        true
    }

    /// `+27ACB`: "You are already in %s." (3276:500C, the location's name, DS:0A22) in a message box; DS:6C28 none
    /// (`+27374`).
    fn already_here(&mut self, tick: &Tick) {
        if let Some(w) = &mut self.world_map {
            w.home = false;
            w.picked = false;
        }
        let format = crate::to_nul(rrc_runtime::original::program().bytes(SEGMENT_3276 + 0x500C, 0x40)).to_vec();
        let name = crate::to_nul(&self.location.name).to_vec();
        let text = crate::status::sprintf(&format, &[crate::status::Arg::S(name)]);
        self.texts_made(&text);
        self.world_map_box(tick, text);
    }

    /// `+273F3`, but for the town the player is outside of: the destination's message, the days by the path
    /// (`+147A9`), in a message box that waits for a click: a dungeon's "%s in %s Province." (3276:4F4D), in the
    /// Imperial Province (DS:12A8 8) "The %s in the %s." (3276:4F61), else "The %s of %s\rin %s Province." (3276:4F74)
    /// with its kind's name (DS:18F5's by its type); "The date is" (3276:4F1A) and the date (`+01508`); "Based on the
    /// current weather, it will take %d days to travel here." (3276:4F92, 4FB2: DS:1927); "The total distance is %d
    /// km." (3276:4FD8: DS:3FF9); "You should arrive by" (3276:4FF6) and the date the journey's minutes on (DS:3FF2).
    fn destination_message(&mut self, tick: &Tick) {
        use crate::status::{Arg, sprintf};
        if self.world_map.as_ref().is_some_and(|w| w.home) {
            return;
        }
        self.journey_days();
        let Some(w) = &self.world_map else { return };
        let program = rrc_runtime::original::program();
        let text = |at: u32| crate::to_nul(program.bytes(at, 0x80)).to_vec();
        let d = &w.destination;
        let name = crate::to_nul(&d.name).to_vec();
        let province = province_record(self.games.slot, w.province)
            .map(|r| crate::to_nul(&r[..0x14.min(r.len())]).to_vec())
            .unwrap_or_default();
        let mut message = if d.kind == 3 {
            sprintf(&text(SEGMENT_3276 + 0x4F4D), &[Arg::S(name), Arg::S(province)])
        } else if d.province == IMPERIAL {
            sprintf(&text(SEGMENT_3276 + 0x4F61), &[Arg::S(name), Arg::S(province)])
        } else {
            let kind = crate::creation::nth_text(DS + 0x18F5, usize::from(d.kind));
            sprintf(&text(SEGMENT_3276 + 0x4F74), &[Arg::S(kind), Arg::S(name), Arg::S(province)])
        };
        message.extend(text(SEGMENT_3276 + 0x4F1A));
        message.extend(crate::status::date_text(self.clock.minutes));
        message.extend(text(SEGMENT_3276 + 0x4F92));
        message.extend(sprintf(&text(SEGMENT_3276 + 0x4FB2), &[Arg::D(w.days as i16)]));
        message.extend(sprintf(&text(SEGMENT_3276 + 0x4FD8), &[Arg::D(w.distance as i16)]));
        message.extend(text(SEGMENT_3276 + 0x4FF6));
        message.extend(crate::status::date_text(self.clock.minutes.wrapping_add(w.minutes)));
        self.texts_made(&message);
        self.world_map_box(tick, message);
        // +27546: the shown province's record read again (DS:47E1's).
        if let Some(w) = &self.world_map {
            self.province_loaded = w.province;
        }
    }

    /// A message box over the world map's screens (`message_box`, `+1730C`): in DS:102C's font, the tiles current
    /// there (DS:1038's, `parch.cif`), the colour the province's round leaves (EEh, `+2763E`), centred on the screen.
    fn world_map_box(&mut self, tick: &Tick, text: Vec<u8>) {
        let look = (crate::interface::MENU_FONT, crate::interface::PARCHMENT, 0xEE);
        self.boxed_message_in(tick, text, look, crate::interface::SCREEN_CLIP);
    }

    /// `+2773D`, the province map's Travel: nothing picked, "You can not travel until..." (3276:5024); the town the player
    /// is outside of, back to it; with the record's flags & 7 (poisoned, diseased or worse), its question first
    /// (`+1621B`: `choice_box` with "Considering your condition, you may not survive this journey..." (DS:6B1D), Yes
    /// and No): any answer but Yes ends Travel there (`+27866`). Else the journey (`journey_taken`); then (`+27842`)
    /// the screen closed, `jobs_day` FFFFh, `player_state` & FFDFh, DS:12A2 1. True when the question waits.
    pub(crate) fn travel(&mut self, tick: &Tick) -> bool {
        let Some(w) = &self.world_map else { return false };
        if !w.picked {
            // +27744: the buttons let go (+1775D), "You can not travel until you have chosen a destination city,
            // town, or village." (3276:5024) in a message box.
            self.buttons_let_go(tick);
            let text = crate::to_nul(rrc_runtime::original::program().bytes(SEGMENT_3276 + 0x5024, 0x80)).to_vec();
            self.world_map_box(tick, text);
            return false;
        }
        if !w.home {
            if self.player.record.flags & 7 != 0 {
                return self.open_choice(tick, &condition_box());
            }
            self.journey_taken(tick);
            return false;
        }
        self.travel_end();
        false
    }

    /// Travel's journey (`+27788`): the province the destination's, `player_state` | 20h (no rolls of encounters on
    /// the way), the days (`+147A9`), over 20 a draw of five either way (`+16EE3`), a ranger's fewer (`+27CC0`), each
    /// 1440 minutes (`+148A9`); then a draw of 1 to 23 hours; `location_type` the destination's, and for a city, town
    /// or village the province and the place set (`+15428`); its arrival's text (`+27867`), the selection cleared
    /// (`+27719`), DS:6C28 none; then Travel's end (`+27842`).
    fn journey_taken(&mut self, tick: &Tick) {
        let Some(w) = &self.world_map else { return };
        let destination = w.destination.clone();
        if let Some(w) = &mut self.world_map {
            w.province = destination.province;
        }
        self.province_shown = destination.province;
        self.drawn.push(crate::drawn::Drawn::Darkened);
        self.player.state |= 0x20;
        let days = self.journey_days();
        let more = if days > 0x14 { self.random.below(0x0A).wrapping_sub(5) } else { 0 };
        let days = self.ranger_days(days.wrapping_add(more));
        self.journey_made(tick, days);
        let hours = self.random.below(0x17).wrapping_add(1);
        let _ = self.advance_minutes(tick, u32::from(hours.wrapping_mul(0x3C)));
        self.location.kind = destination.kind;
        if destination.kind == 3 {
            // +27816: the province's record read (+14754), the dungeon's location (+1544C).
            let province = self.world_map.as_ref().map_or(0, |w| w.province);
            let place = (destination.x, destination.y);
            self.dungeon_location(destination.id, province, place, &destination.name);
        } else {
            self.location.province = destination.province;
            self.set_location(u16::from(destination.id));
        }
        self.arrival_text(tick, &destination);
        if let Some(w) = &mut self.world_map {
            w.destination = Destination::default();
            w.picked = false;
        }
        self.destination_cleared();
        self.travel_end();
    }

    /// `+27842`: the screen closed, `jobs_day` FFFFh, `player_state` & FFDFh, DS:12A2 1.
    fn travel_end(&mut self) {
        self.buttons.flags |= CLOSE;
        self.jobs.day = 0xFFFF;
        self.player.state &= 0xFFDF;
        if let Some(w) = &mut self.world_map {
            w.travelled = true;
        }
        self.drawn.push(crate::drawn::Drawn::Darkened);
    }

    /// `+27CC0`: for a ranger, the days `days` less (days × 6 >> 8) × (level + 1), at least 1; anyone else's are
    /// DS:1927's, the path's: the draw added (`days`) is lost (quirk `journey_days_variation_lost`).
    fn ranger_days(&mut self, days: u16) -> u16 {
        let Some(w) = &mut self.world_map else { return days };
        if self.player.record.class != RANGER {
            if !rrc_runtime::keeps("journey_days_variation_lost") {
                w.days = days;
            }
            return w.days;
        }
        w.days = days;
        let fewer = ((days.wrapping_mul(6)) >> 8).wrapping_mul(u16::from(self.player.record.level) + 1);
        let left = w.days.wrapping_sub(fewer);
        w.days = if (left as i16) <= 0 { 1 } else { left };
        w.days
    }

    /// `+148A9`: the days 1 to 2000 (`+1488D`), each 1440 minutes (`+14A31`), and after each the horse's next picture
    /// shown (`Drawn::Journey`).
    fn journey_made(&mut self, tick: &Tick, days: u16) {
        let days = (days as i16).clamp(1, MOST_DAYS) as u16;
        if let Some(w) = &mut self.world_map {
            w.days = days;
        }
        self.drawn.push(crate::drawn::Drawn::Journey(days));
        for _ in 0..days {
            let _ = self.advance_minutes(tick, 0x5A0);
        }
    }

    /// `+27867`: but for a dungeon, DS:10A8 the text the town shows as it is entered (`player_state` | 100h): "You
    /// have arrived in " (3276:4F05); in the Imperial Province DS:6C42's text, else "The %s of %s\rin %s
    /// Province.\r" (3276:4F74) with its kind's name (DS:18F5's, by its place over 8), its name and the province's
    /// (DS:1429); "The date is\r" (3276:4F1A) and the date (`+01508`); " It took %d days to reach your goal. "
    /// (3276:4F27, the days at least 1); then a template's (`+1BCAC` with AX 2, DS:101C 1, DS:137E 32h): DS:137A a
    /// village's 58Fh, a town's 58Eh, a city's its own (`+27A17`: 258h + its province × 8 + its place), a variant drawn
    /// (the codes filled by their own seed). Its line feeds and carriage returns made spaces, broken into lines of 50
    /// (`+1633B`), the breaks carriage returns, and one more at its end.
    fn arrival_text(&mut self, tick: &Tick, destination: &Destination) {
        use crate::status::{Arg, sprintf};
        if destination.kind == 3 {
            return;
        }
        let program = rrc_runtime::original::program();
        let text = |at: u32| crate::to_nul(program.bytes(at, 0x80)).to_vec();
        let mut arrival = text(SEGMENT_3276 + 0x4F05);
        let index = u16::from(self.location.id) % PLACES;
        if self.world_map.as_ref().map_or(0, |w| w.province) == IMPERIAL {
            arrival.extend(text(DS + 0x6C42));
        } else {
            let kind = crate::creation::nth_text(DS + 0x18F5, usize::from(index >> 3));
            let province = province_record(self.games.slot, self.location.province)
                .map(|r| crate::to_nul(&r[..0x14.min(r.len())]).to_vec())
                .unwrap_or_default();
            arrival.extend(sprintf(
                &text(SEGMENT_3276 + 0x4F74),
                &[Arg::S(kind), Arg::S(crate::to_nul(&destination.name).to_vec()), Arg::S(province)],
            ));
        }
        arrival.extend(text(SEGMENT_3276 + 0x4F1A));
        arrival.extend(crate::status::date_text(self.clock.minutes));
        let days = self.world_map.as_ref().map_or(1, |w| (w.days as i16).max(1));
        arrival.extend(sprintf(&text(SEGMENT_3276 + 0x4F27), &[Arg::D(days)]));
        let key = match index {
            16.. => 0x58F,
            8.. => 0x58E,
            _ => (u16::from(self.location.province) << 3).wrapping_add(index).wrapping_add(0x258),
        };
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(4, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record: 0, offers: false };
        arrival.extend(self.template_filled(tick, &variant, &codes, 0x32));
        for b in arrival.iter_mut().filter(|b| matches!(**b, b'\n' | b'\r')) {
            *b = b' ';
        }
        crate::cinematic::break_lines(&mut arrival, 0x32);
        for b in arrival.iter_mut().filter(|b| **b == b'\n') {
            *b = b'\r';
        }
        arrival.push(b'\r');
        // +279EE: DS:130C's file in the running files' folder (`+26814`) deleted (`+09DC2`), and written (`+09DD2`)
        // with DS:10A8's text to its 0, the 0 too; the command keys read it back (`Arena::arrival_told`).
        arrival.push(0);
        let _ = rrc_runtime::original::delete(crate::places::ARRIVAL_FILE);
        if let Err(e) = rrc_runtime::original::save(crate::places::ARRIVAL_FILE, &arrival) {
            unported(&format!("the arrival's text's file: {e}"));
        }
        self.player.state |= 0x100;
    }

    /// `world_map`'s end (`+27045`): unless in a dungeon of the main quest (`location_kind` 2) without a journey,
    /// `location_kind` by the place (0; a dungeon's 3, the main quest's to 21h 2), and for the staff's (20h) the
    /// palette black (`+16EF2`) and its screen (`+29612`: by the province the picture DS:7C6C picks of DS:7C74's,
    /// its text of dungeon.txt's, the presentation's) until a click in its button (x 110h to 13Ah, y B7h to C3h);
    /// `automap_entry_kept` 0 for the same place travelled to; DS:CD00 FFFFh, `walk_accel` 0. Then its caller's
    /// (`world_map_end`). True when it closed; false while the screen waits (`click`).
    fn world_map_closed(&mut self, tick: &Tick) -> bool {
        let Some(w) = &self.world_map else { return true };
        let ([id, kind, province], travelled) = (w.before, w.travelled);
        let mut text = false;
        let journey = if self.level.location_kind == 2 && !travelled {
            false
        } else {
            self.level.location_kind = 0;
            let same = if self.location.kind == 3 {
                self.level.location_kind = 3;
                if self.location.id <= 0x21 {
                    self.level.location_kind = 2;
                    text = self.location.id != 0x21;
                }
                kind == 3 && province == self.location.province
            } else {
                true
            };
            if !same || id != self.location.id {
                true
            } else if travelled {
                self.automap_file.kept = 0;
                true
            } else {
                false
            }
        };
        if let Some(w) = &mut self.world_map {
            w.journey = journey;
        }
        if text {
            // +27077: the palette black; +29612's screen, the pointer drawn (DS:A902 & FFFEh), then its waits.
            self.drawn.push(crate::drawn::Drawn::Darkened);
            self.dungeon_screen_drawn();
            if let Some(w) = &mut self.world_map {
                w.dungeon_text = true;
            }
            return self.dungeon_text_poll(tick, true);
        }
        self.world_map_end();
        true
    }

    /// `+29612`'s drawing with the location's province: DS:9288 FFh; the palette black and the screen cleared
    /// (`+16EF2`); its picture (DS:7C74's texts, the one DS:7C6C has for the province) drawn at its place; its text,
    /// dungeon.txt's (DS:7CEE) part after as many `#` as the picture's number (each `#` and its line's end skipped),
    /// to the next `#` less its line's end: each line (to a carriage return, its line feed skipped) centred on x A0h
    /// from y 85h, 9 apart, in DS:102E's font (`+05364`); the buffer copied; the palette faded to the picture's in
    /// 12 steps (`+05E3E`).
    fn dungeon_screen_drawn(&mut self) {
        use crate::drawn::Drawn;
        let program = rrc_runtime::original::program();
        let n = program.bytes(DS + 0x7C6C + u32::from(self.location.province), 1)[0];
        let picture = crate::texts::name(&crate::creation::nth_text(DS + 0x7C74, usize::from(n)));
        let file = crate::texts::name(program.bytes(DS + 0x7CEE, 13));
        let all = crate::texts::game_file(&file).unwrap_or_default();
        let mut at = 0;
        for _ in 0..n {
            at += all[at..].iter().position(|&b| b == b'#').map_or(all.len() - at, |i| i + 1);
            at += 2;
        }
        let start = at.min(all.len());
        let end = all[start..].iter().position(|&b| b == b'#').map_or(all.len(), |i| (start + i).saturating_sub(2));
        let text = &all[start..end.max(start)];
        let font = crate::interface::Font::named(crate::interface::TEENY_FONT);
        let texts = text
            .split(|&b| b == b'\r')
            .enumerate()
            .map(|(i, line)| {
                let line = if i > 0 { line.get(1..).unwrap_or(&[]) } else { line };
                let x = 0xA0u16.wrapping_sub(font.width(line) >> 1);
                (x, 0x85 + 9 * i as u16, line.to_vec())
            })
            .collect();
        self.drawn.extend([
            Drawn::Darkened,
            Drawn::Picture(picture.clone(), 0x10),
            Drawn::Texts { font: crate::interface::TEENY_FONT, colour: 0xFF, texts },
            Drawn::Copied,
            Drawn::FadedIn(picture, 12),
        ]);
    }

    /// `+296DB`: `wait_for_click` (`+16F8D`, its `click` ticks) until a click in the screen's button; then the palette
    /// black (`+16EF2`) and the world map's end. True when it closed.
    fn dungeon_text_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("click", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let clicked = crate::commands::Commands {
                keys: &mut self.keys,
                movement: &mut self.movement,
                mouse: &mut self.mouse,
                weapon: &mut self.weapon,
                player: &mut self.player,
                flags: &mut self.flags,
            }
            .poll_click(tick);
            // +16FA2: the pointer drawn at the mouse into the buffer (+077EC), the buffer copied.
            self.pointer_kept();
            if let Some((x, y)) = clicked
                && (0x110..=0x13A).contains(&x)
                && (0xB7..=0xC3).contains(&y)
            {
                self.drawn.push(crate::drawn::Drawn::Darkened);
                if let Some(w) = &mut self.world_map {
                    w.dungeon_text = false;
                }
                self.world_map_end();
                return true;
            }
        }
    }

    /// After `world_map` returns: its pictures let go (the presentation's); the level's map and floor back
    /// (`+0A6B5`); DS:CD00 FFFFh, `walk_accel` 0. From a dungeon's way out (`+04575`) or the key (`+25831`): a
    /// journey (the place another, or travelled) ends the world loop.
    fn world_map_end(&mut self) {
        let Some(mut w) = self.world_map.take() else { return };
        // +2585B, +25837: +0A6B5, the level's map and floor back.
        self.map = w.map.take();
        self.map_block(true);
        self.floor = w.floor.take();
        self.map2 = w.map2.take();
        self.drawn.push(crate::drawn::Drawn::PointerOff);
        let journey = w.journey;
        self.movement.accel = 0;
        self.liquid_forgotten();
        // +0457C, +045A4 (a dungeon's way out), +25837, +2585B (the key): view_clip, the view's rectangle the clip again.
        self.view_clip();
        // +04575 (from a dungeon's way out): with a journey the screen and the palette (`+09426`, `+09466`,
        // `+25866`), the piles let go (`+244C9`) and `world_flags` | 80h; else the palette alone.
        if w.from_dungeon {
            let name = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x1304, 13));
            // +045A9 (+0A6B5), no journey: the palette black, the screen kept back and copied, the palette faded back.
            // (With a journey, +04586's: the screen cleared after it, its pictures left out here.)
            if !journey {
                self.drawn.extend([
                    crate::drawn::Drawn::Black,
                    crate::drawn::Drawn::ScreenBack,
                    crate::drawn::Drawn::Copied,
                    crate::drawn::Drawn::PaletteBack,
                ]);
            }
            if journey {
                self.drawn.extend([crate::drawn::Drawn::Cleared, crate::drawn::Drawn::Copied]);
            }
            self.drawn.push(crate::drawn::Drawn::Palette(name));
            if journey {
                self.piles_let_go();
                self.flags.world |= 0x80;
            }
            self.level.number = self.level.number.wrapping_add(w.level_back);
            return;
        }
        if !journey {
            // +2585B (+0A6B5): as from a dungeon's way out, the town's screen back.
            self.drawn.extend([
                crate::drawn::Drawn::Black,
                crate::drawn::Drawn::ScreenBack,
                crate::drawn::Drawn::Copied,
                crate::drawn::Drawn::PaletteBack,
            ]);
        }
        if journey {
            if let Some(first) = self.town.back.first_mut() {
                *first = 0;
            }
            let name = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x1304, 13));
            self.drawn.extend([crate::drawn::Drawn::Cleared, crate::drawn::Drawn::Copied]);
            self.drawn.push(crate::drawn::Drawn::Palette(name));
            self.flags.world |= 0x80;
        }
    }
}

/// `+1621B`'s choice box (`+16229`): its title DS:6B1D, its letters DS:4B60 ("YN") and texts DS:4B63's (Yes, No), in
/// the world map's clip, tiles, colour (EEh, `+26FFC`) and font (DS:102C's, current since the destination's message).
/// The Search's list's rows' height: its font's (DS:102C's, current then).
fn list_row() -> u8 {
    crate::interface::Font::named(crate::interface::MENU_FONT).byte(0)
}

fn condition_box() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(
        0x6B1D,
        0x4B60,
        0x4B63,
        crate::interface::SCREEN_CLIP,
        crate::interface::PARCHMENT,
    );
    b.colour = 0xEE;
    b.font = crate::interface::MENU_FONT;
    b
}
