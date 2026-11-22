//! The world map and the journey (roadmap phase 8; notes/systems.md, "The world map and the journey").
//!
//! `world_map` (ACD.EXE+26F70, from `world_map_key`) runs a screen of regions (`regions.rs`: tamriel.mnu, DS:6C56),
//! a region a province: its handler (`+270E6`) runs the province's own (mapbtns.mnu, DS:6C7C) inside it, whose
//! round (`+27595`) takes the place nearest the mouse (`+27AEA`) and, a button down, picks it (`+27334`) and says
//! how far it is (`+273F3`, the days by `journey.rs`); its Travel button (`+2773D`) makes the journey: the days
//! (and for a long one a draw of five either way, kept by rangers only: quirk `journey_days_variation_lost`), a
//! ranger's fewer (`+27CC0`), each 1440 minutes (`+148A9`), then some hours, and the place set (`+15428`) with
//! its text of arrival made (`+27867`). Its Back closes it; the world map then opens again, or after a journey
//! closes too, and `world_map` ends (its `location_kind` by the place) as `world_map_key` ends the world loop.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::clicks::message_box;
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
/// `+27AEA`'s nearest to begin with.
const FAR: u16 = 0x3E8;
/// A ranger's class (`+27CC0`).
const RANGER: u8 = 0x0E;
/// `+148A9`'s days, at most.
const MOST_DAYS: i16 = 0x7D0;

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
        // +26F7A: the clip the screen (the presentation's); +08FC4: the buttons let go.
        let _ = self.release_buttons(tick, 0xFF);
        self.world_map = Some(WorldMap {
            before: [self.location.id, self.location.kind, self.location.province],
            map: self.map.take(),
            floor: self.floor.take(),
            map2: self.map2.take(),
            ..WorldMap::default()
        });
        // +26F99: the palette faded to black, the buffer and the screen cleared (+16EF2); +26FFC: DS:B7E4 0, DS:9288
        // EEh (the presentation's).
        self.buttons.flags |= SHOWN;
        self.drawn.extend([crate::drawn::Drawn::Darkened, crate::drawn::Drawn::PointerOff]);
        self.open_regions(tick, WORLD);
        self.world_map_drawn();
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
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut arrived = false;
        let mut from = 0;
        loop {
            if arrived {
                // +315C9: the poll's `button_flags` & 1 ends the loop there; with it set, the hit is a tick only
                // where the next tick is this wait and the gate counts it (a journey's click), else the loop ends
                // (the pass goes on past a hit Clockwork's gate passed over).
                let closing = self.buttons.flags & CLOSE != 0;
                let waits = if closing && tick.next.is_some_and(|next| next != "region_wait") {
                    tick.inputs.go_round("region_wait");
                    false
                } else {
                    self.arrives("region_wait", tick, polled, passed)
                };
                if waits {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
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
                    if let Some(w) = &mut self.world_map {
                        w.inner = step;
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

    /// The handler of the world map's provinces (`+270E6`): DS:A8BA the first place, DS:A8C4 0, the province the
    /// region's place, its record read (`+14754`), its map drawn (the presentation's), `+3241A` (`button_flags` & FEh,
    /// the key queue emptied, the flags kept), `button_flags` | 2, the pointer off, and its screen of regions.
    pub(crate) fn province_opened(&mut self, tick: &Tick) {
        let province = self.buttons.index as u8;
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
        // palette (84h), then the picture (4); DS:B7E4 1: its screen of regions fades nothing.
        self.drawn.extend([
            crate::drawn::Drawn::Darkened,
            crate::drawn::Drawn::Picture(crate::texts::name(&name), 0x84),
            crate::drawn::Drawn::Picture(crate::texts::name(&name), 4),
        ]);
        self.buttons.flags |= SHOWN;
        self.drawn.push(crate::drawn::Drawn::PointerOff);
        self.open_regions(tick, PROVINCE_MAP);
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
        self.nearest_place();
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

    /// `+27ACB`: "You are already in %s." in a message box; DS:6C28 none (`+27374`).
    fn already_here(&mut self, tick: &Tick) {
        if let Some(w) = &mut self.world_map {
            w.home = false;
            w.picked = false;
        }
        message_box(&mut self.mouse, &mut self.movement, tick);
    }

    /// `+273F3`, but for the town the player is outside of: the destination's message (its name and province,
    /// today's date, the days and the arrival's: the presentation's), the days by the path (`+147A9`), in a message
    /// box that waits for a click.
    fn destination_message(&mut self, tick: &Tick) {
        if self.world_map.as_ref().is_some_and(|w| w.home) {
            return;
        }
        self.journey_days();
        message_box(&mut self.mouse, &mut self.movement, tick);
    }

    /// `+2773D`, the province map's Travel: nothing picked, "Select a destination..." (DS:5024); the town the player
    /// is outside of, back to it; with the record's flags & 7 (the main quest's), its question (`+1621B`: not
    /// ported). Else the province the destination's, `player_state` | 20h (no rolls of encounters on the way), the
    /// days (`+147A9`), over 20 a draw of five either way (`+16EE3`), a ranger's fewer (`+27CC0`), each 1440 minutes
    /// (`+148A9`); then a draw of 1 to 23 hours; `location_type` the destination's, and for a city, town or village
    /// the province and the place set (`+15428`); its arrival's text (`+27867`), the selection cleared (`+27719`),
    /// DS:6C28 none. Then (`+27842`) the screen closed, `jobs_day` FFFFh, `player_state` & FFDFh, DS:12A2 1.
    pub(crate) fn travel(&mut self, tick: &Tick) {
        let Some(w) = &self.world_map else { return };
        if !w.picked {
            message_box(&mut self.mouse, &mut self.movement, tick);
            return;
        }
        if !w.home {
            if self.player.record.flags & 7 != 0 {
                unported("the main quest's question before a journey (ACD.EXE+1621B)");
                return;
            }
            let destination = w.destination.clone();
            if let Some(w) = &mut self.world_map {
                w.province = destination.province;
            }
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
            self.arrival_text(destination.kind);
            if let Some(w) = &mut self.world_map {
                w.destination = Destination::default();
                w.picked = false;
            }
        }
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

    /// `+148A9`: the days 1 to 2000 (`+1488D`), each 1440 minutes (`+14A31`, a picture of the journey's between them:
    /// the presentation's).
    fn journey_made(&mut self, tick: &Tick, days: u16) {
        let days = (days as i16).clamp(1, MOST_DAYS) as u16;
        if let Some(w) = &mut self.world_map {
            w.days = days;
        }
        for _ in 0..days {
            let _ = self.advance_minutes(tick, 0x5A0);
        }
    }

    /// `+27867`: but for a dungeon, DS:10A8 the text the town shows as it is entered (`player_state` | 100h): its
    /// name, province and date, and a template's (`+1BCAC`): DS:137A a village's 58Fh, a town's 58Eh, a city's its
    /// own (`+27A17`: 258h + its province × 8 + its place); a variant drawn (the codes filled by their own seed).
    fn arrival_text(&mut self, kind: u8) {
        if kind == 3 {
            return;
        }
        let index = u16::from(self.location.id) % PLACES;
        let key = match index {
            16.. => 0x58F,
            8.. => 0x58E,
            _ => (u16::from(self.location.province) << 3).wrapping_add(index).wrapping_add(0x258),
        };
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(4, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
        // The name, province and date before it (`+08D14`, `+01508`): the presentation's, not yet.
        self.arrival = self.template_variant(key);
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
            if let Some(w) = &mut self.world_map {
                w.dungeon_text = true;
            }
            return self.dungeon_text_poll(tick, true);
        }
        self.world_map_end();
        true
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
        self.floor = w.floor.take();
        self.map2 = w.map2.take();
        self.drawn.push(crate::drawn::Drawn::PointerOff);
        let journey = w.journey;
        self.movement.accel = 0;
        // +04575 (from a dungeon's way out): with a journey the screen and the palette (`+09426`, `+09466`,
        // `+25866`), the EMS list (`+244C9`, not ported) and `world_flags` | 80h; else the palette alone.
        if w.from_dungeon {
            let name = crate::texts::name(rrc_runtime::original::program().bytes(DS + 0x1304, 13));
            self.drawn.push(crate::drawn::Drawn::Palette(name));
            if journey {
                unported("the EMS list let go as a dungeon is left by a journey (ACD.EXE+244C9)");
                self.flags.world |= 0x80;
            }
            self.level.number = self.level.number.wrapping_add(w.level_back);
            return;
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
