//! The current location (DS:0A22: its name, its map's file name at +14h, `level_file_name`, its province at +24h,
//! its id at +2Ah, ...), which the start-up sets to location 23h (`+15428`, from the game's main `+0102E`) and a
//! journey or a load sets again.
//!
//! Ported: its map's file name (`+154C4` with `+15645`, `+15B7B`): by the id's place in its province (below 8 a
//! city-state, below 16 a town, else a village) and whether it is on the water (DS:47E2's list), a format
//! (`city%d.mif`, `cityw%d.mif`, `town%d.mif`...) and how many maps of it there are, the id modulo that, plus 1. Not
//! yet: the rest of the record (the province's city data from `CITYDATA.<slot>`, `+14758`; the world map's
//! coordinates, `+14AC3`; the terrain's climate, `+156D1`; the layout's counts at DS:486B, `+15613`), which no
//! mapped field holds yet.

use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The locations on the water (DS:47E2, 3Ah ids).
const ON_WATER: u32 = DS + 0x47E2;
const ON_WATER_COUNT: usize = 0x3A;
/// The Imperial City's (province 8) map, and the formats by kind and water: (format, how many) (`+15645`).
const IMPERIAL: u32 = DS + 0x48BB;
const CITY: (u32, u16) = (DS + 0x484F, 5);
const CITY_ON_WATER: (u32, u16) = (DS + 0x485A, 3);
const TOWN: (u32, u16) = (DS + 0x481C, 5);
const TOWN_ON_WATER: (u32, u16) = (DS + 0x4827, 2);
const VILLAGE: (u32, u16) = (DS + 0x4833, 5);
const VILLAGE_ON_WATER: (u32, u16) = (DS + 0x4841, 2);
/// The province the Imperial City is (DS:0A46, the record's +24h).
const IMPERIAL_PROVINCE: u8 = 8;
/// The map file name's length in the record.
const NAME: usize = 13;
/// The record's +25h for a main quest's dungeon.
const MAIN_QUEST: u8 = 3;

/// The current location's record's province (+24h), kind (+25h: 0 a city-state, 1 a town, 2 a village, 3 a main
/// quest's dungeon) and id (+2Ah) (`location_province`, `location_type`, `location_id`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub province: u8,
    pub kind: u8,
    pub id: u8,
}

impl Arena {
    /// `+15428` with location `id`: in a main quest's dungeon (the record's kind 3, `+1544C`) its own; else, where
    /// the record's province is the Imperial City's (8), 100h; and `+154C4`: the record's id (0 for 100h) and
    /// province (the id >> 5, or 8), its kind and map's name (`+15645`).
    pub(crate) fn set_location(&mut self, id: u16) {
        if self.location.kind == MAIN_QUEST {
            unported("a main quest dungeon's location (ACD.EXE+1544C)");
            return;
        }
        let id = if self.location.province == IMPERIAL_PROVINCE {
            0x100
        } else {
            id
        };
        let l = &mut self.location;
        if id == 0x100 {
            (l.id, l.province) = (0, IMPERIAL_PROVINCE);
        } else {
            (l.id, l.province) = (id as u8, (id as u8) >> 5);
        }
        let (name, kind) = map_name(l.id, l.province);
        l.kind = kind;
        let at = name.len().min(NAME - 1);
        self.level.file_name[..at].copy_from_slice(&name[..at]);
        self.level.file_name[at] = 0;
        unported(
            "the current location's record past its map's name (ACD.EXE+154C4: +14758, +14AC3, +156D1, +15613)",
        );
    }
}

/// `+154C4`'s map name for location `id` in `province`, and its kind: the Imperial City's own (a city-state);
/// else `+15645`'s format and kind by the id's place in its province and whether it is on the water, with the id
/// modulo its count, plus 1 (`+15B7B`).
fn map_name(id: u8, province: u8) -> (Vec<u8>, u8) {
    let program = program();
    let text = |at: u32| {
        let b = program.bytes(at, 16);
        b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
    };
    if province == IMPERIAL_PROVINCE {
        return (text(IMPERIAL), 0);
    }
    let on_water = program.bytes(ON_WATER, ON_WATER_COUNT).contains(&id);
    let ((format, count), kind) = match (id & 0x1F, on_water) {
        (0..8, true) => (CITY_ON_WATER, 0),
        (0..8, false) => (CITY, 0),
        (8..16, true) => (TOWN_ON_WATER, 1),
        (8..16, false) => (TOWN, 1),
        (_, true) => (VILLAGE_ON_WATER, 2),
        (_, false) => (VILLAGE, 2),
    };
    let number = u16::from(id) % count + 1;
    let format = text(format);
    let at = format
        .windows(2)
        .position(|w| w == b"%d")
        .unwrap_or(format.len());
    let mut name = format[..at].to_vec();
    name.extend(number.to_string().bytes());
    name.extend_from_slice(format.get(at + 2..).unwrap_or(&[]));
    (name, kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_location_s_map_is_named_by_its_kind_and_the_water() {
        // Taneth (23h: province 1, a city-state on the water), as the start-up names it.
        assert_eq!(map_name(0x23, 1), (b"cityw3.mif".to_vec(), 0));
        assert_eq!(map_name(0, 8), (b"imperial.mif".to_vec(), 0));
    }
}
