//! The current location (DS:0A22, 38h bytes: its name, its map's file name at +14h, `level_file_name`, its province
//! at +24h, its id at +2Ah, ...), which the start-up sets to location 23h (`+15428`, from the game's main `+0102E`),
//! the game's loop over places (`+00CAD`) sets again as it makes a town, and a journey or a load sets too.
//!
//! `+154C4` makes the record from the location's id: its kind and map by the id's place in its province (below 8 a
//! city-state, below 16 a town, else a village) and whether it is on the water (DS:47E2's list, `+15645`); the town's
//! reserved blocks (`+15613`, DS:48C8's lists); its map's file name (`+15B7B`: the kind's format with the id modulo
//! its count, plus 1); where its blocks start in the map (the kind's table of cells); its name and place on the
//! province's map (`CITYDATA.<save_slot>`, `+14758`: 1228 bytes a province, 25 a location); the side of its grid of
//! blocks (6 less its kind); the weather's place (`+157BC`), its climate (`+156D1`: TERRAIN.IMG under it), its
//! latitude (`+157DE`) and its place on the world's map (`+14AC3`).

use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The locations on the water (DS:47E2, 3Ah ids).
const ON_WATER: u32 = DS + 0x47E2;
const ON_WATER_COUNT: usize = 0x3A;
/// By kind and water (`+15645`): the map's format and how many there are, and the table of where their blocks start
/// (a cell's column and row a map). The Imperial City's (province 8) one map, its table DS:0000's.
const IMPERIAL: Layout = Layout { format: DS + 0x48BB, count: 1, starts: DS, inland: false, kind: 0 };
const CITY: Layout = Layout { format: DS + 0x484F, count: 5, starts: DS + 0x48AB, inland: true, kind: 0 };
const CITY_ON_WATER: Layout = Layout { format: DS + 0x485A, count: 3, starts: DS + 0x48B5, inland: false, kind: 0 };
const TOWN: Layout = Layout { format: DS + 0x481C, count: 5, starts: DS + 0x488F, inland: true, kind: 1 };
const TOWN_ON_WATER: Layout = Layout { format: DS + 0x4827, count: 2, starts: DS + 0x4899, inland: false, kind: 1 };
const VILLAGE: Layout = Layout { format: DS + 0x4833, count: 5, starts: DS + 0x489D, inland: true, kind: 2 };
const VILLAGE_ON_WATER: Layout = Layout { format: DS + 0x4841, count: 2, starts: DS + 0x48A7, inland: false, kind: 2 };
/// `+15613`'s lists of reserved blocks (DS:48C8: NUL-ended lists of grid cells, one a layout).
const RESERVED: u32 = DS + 0x48C8;
/// The town's grid of blocks (DS:486B, 36 cells).
pub(crate) const GRID: usize = 0x24;
/// The province the Imperial City is (DS:0A46, the record's +24h).
const IMPERIAL_PROVINCE: u8 = 8;
/// The map file name's length in the record.
const NAME: usize = 13;
/// The record's +25h for a dungeon.
const DUNGEON: u8 = 3;
/// CITYDATA's record of a province (`+14758`: 4CCh bytes): its map's place at +14h (x, y, width, height), its 32
/// locations from +1Ch, 19h bytes each (a name of 20, x, y, the visibility).
pub(crate) const PROVINCE: usize = 0x4CC;
pub(crate) const LOCATIONS: usize = 0x1C;
pub(crate) const LOCATION: usize = 0x19;
/// `+14BFB`'s climates: TERRAIN.IMG's colours (DS:1920, 7), the water's the last.
pub(crate) const CLIMATES: u32 = DS + 0x1920;
const WATER: usize = 6;
/// TERRAIN.IMG's width, and its header (an IMG's 12 bytes).
const TERRAIN_WIDTH: usize = 0x140;
const IMG_HEADER: usize = 12;

/// The current location's record (DS:0A22): `location_province`, `location_type` (+25h: 0 a city-state, 1 a town, 2
/// a village, 3 a main quest's dungeon) and `location_id`, and the rest of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub province: u8,
    pub kind: u8,
    pub id: u8,
    /// Its name (+0, 20 bytes).
    #[serde(default)]
    pub name: Vec<u8>,
    /// +21h: the side of its grid of blocks (6 less the kind).
    #[serde(default)]
    pub side: u8,
    /// +22h: where its blocks start in the map, as a byte offset in the map's segment.
    #[serde(default)]
    pub start: u16,
    /// +26h, +28h: its place on the province's map; +2Bh its visibility (its high nibble scales `global`).
    #[serde(default)]
    pub x: u16,
    #[serde(default)]
    pub y: u16,
    #[serde(default)]
    pub visibility: u8,
    /// +2Ch: 100 less its row on the world's map (`+157DE`), 9 bits.
    #[serde(default)]
    pub latitude: u16,
    /// +2Eh: its climate (`+156D1`); +2Fh: its place's weather (DS:0A5A's index, `+157BC`).
    #[serde(default)]
    pub climate: u8,
    #[serde(default)]
    pub weather_at: u8,
    /// +30h to +37h: its place on the world's map, scaled by the visibility; the row and the column (its low
    /// byte) times the province.
    #[serde(default)]
    pub global: Vec<u16>,
}

impl Default for Location {
    fn default() -> Self {
        Location {
            province: 0,
            kind: 0,
            id: 0,
            name: vec![0; 0x14],
            side: 0,
            start: 0,
            x: 0,
            y: 0,
            visibility: 0,
            latitude: 0,
            climate: 0,
            weather_at: 0,
            global: vec![0; 4],
        }
    }
}

/// `+15645`'s answer for a location.
struct Layout {
    format: u32,
    count: u16,
    starts: u32,
    /// DX: 1 off the water.
    inland: bool,
    kind: u8,
}

impl Arena {
    /// `+15428` with location `id`: with a dungeon's record (kind 3) `+1544C` for `id`, of what the world map's
    /// destination (none, after a journey) and its last province hold; else, where the record's province is the
    /// Imperial City's (8), 100h; and `+154C4`.
    pub(crate) fn set_location(&mut self, id: u16) {
        if self.location.kind == DUNGEON {
            let place = |i: usize| self.destination_place.get(i).copied().unwrap_or(0);
            let (place, name) = ((place(0), place(1)), self.destination_name.clone());
            self.dungeon_location(id as u8, self.province_shown, place, &name);
            return;
        }
        let id = if self.location.province == IMPERIAL_PROVINCE {
            0x100
        } else {
            id
        };
        self.make_location(id);
    }

    /// `+154C4` into a record of its own (`+15803` for another place than the location's): the location (DS:0A22)
    /// and the level's file name left as they are; the town's grid cleared with the place's reserved cells and its
    /// province's record read (DS:191E), as for the location's own.
    pub(crate) fn location_of(&mut self, id: u16) -> Location {
        let kept = std::mem::take(&mut self.location);
        let name = self.level.file_name.clone();
        self.make_location(id);
        let made = std::mem::replace(&mut self.location, kept);
        self.level.file_name = name;
        made
    }

    /// `+1544C`, a dungeon's location (a journey's to one, `+2773D`): the record cleared (38h bytes), its id, kind 3,
    /// its place on the province's map and the province (the map's, DS:47E1), its latitude (`+157DE`) and climate
    /// (`+156D1`), its name; `global`'s second dword its place's x and y (x the low word, the province added to its low
    /// byte) rotated left 5 and inverted; the level's file name that dword's decimal digits (`+075B0`), the first 8,
    /// and ".mif" (DS:4866).
    pub(crate) fn dungeon_location(&mut self, id: u8, province: u8, (x, y): (u16, u16), name: &[u8]) {
        let slot = self.games.slot;
        let climate = climate(slot, x, y, province);
        let (gx, gy) = world_place(slot, x, y, province);
        self.climate_place = vec![gx, gy];
        // +14AC3 read the province's record last (DS:191E).
        self.province_loaded = province;
        let l = &mut self.location;
        *l = Location::default();
        (l.id, l.kind, l.x, l.y, l.province) = (id, 3, x, y, province);
        l.latitude = gy.wrapping_sub(0x64).wrapping_neg().wrapping_add(0x200) & 0x1FF;
        l.climate = climate;
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len()).min(0x13);
        l.name[..end].copy_from_slice(&name[..end]);
        let place = (u32::from(y) << 16) | u32::from((x & 0xFF00) | (x as u8).wrapping_add(province) as u16);
        let hash = !place.rotate_left(5);
        l.global[2] = hash as u16;
        l.global[3] = (hash >> 16) as u16;
        let mut file: Vec<u8> = hash.to_string().into_bytes();
        file.truncate(8);
        file.extend_from_slice(b".mif");
        file.push(0);
        let f = &mut self.level.file_name;
        f.resize(f.len().max(NAME), 0);
        f.fill(0);
        let n = file.len().min(NAME);
        f[..n].copy_from_slice(&file[..n]);
    }

    /// `+154C4`: the record made for location `id` (100h the Imperial City).
    fn make_location(&mut self, id: u16) {
        let p = program();
        let l = &mut self.location;
        if id == 0x100 {
            (l.id, l.province) = (0, IMPERIAL_PROVINCE);
        } else {
            (l.id, l.province) = (id as u8, (id as u8) >> 5);
        }
        let layout = layout(l.id, l.province);
        l.kind = layout.kind;
        let number = if l.province == IMPERIAL_PROVINCE {
            0x100
        } else {
            u16::from(l.id)
        } % layout.count;
        if l.province != IMPERIAL_PROVINCE {
            let index = number + if layout.inland { 0 } else { 5 };
            self.town.grid = reserved(index);
        }
        // +15B7B: the format with the number plus 1.
        let name = format_number(&text(layout.format), number + 1);
        let at = name.len().min(NAME - 1);
        self.level.file_name.resize(self.level.file_name.len().max(NAME), 0);
        self.level.file_name[..at].copy_from_slice(&name[..at]);
        self.level.file_name[at] = 0;
        let start = p.bytes(layout.starts + 2 * u32::from(number), 2);
        let l = &mut self.location;
        l.start = u16::from(start[0]) * 2 + (u16::from(start[1]) << 8);
        let in_province = if l.province == IMPERIAL_PROVINCE { 8 } else { l.id >> 5 };
        let Some(province) = province_record(self.games.slot, in_province) else {
            return;
        };
        let at = LOCATIONS + LOCATION * usize::from(l.id & 0x1F);
        let word = |at: usize| u16::from_le_bytes([province[at], province[at + 1]]);
        l.x = word(at + 0x14);
        l.y = word(at + 0x16);
        l.visibility = province[at + 0x18];
        // +09CA0: the name to its NUL.
        let name = &province[at..at + 0x14];
        let end = name.iter().position(|&b| b == 0).map_or(name.len(), |n| n + 1);
        l.name.resize(l.name.len().max(0x14), 0);
        l.name[..end].copy_from_slice(&name[..end]);
        l.side = 6u8.wrapping_sub(l.kind);
        let (x, y, province_number) = (l.x, l.y, l.province);
        l.weather_at = weather_place(x, y, province_number);
        let slot = self.games.slot;
        let climate = climate(slot, x, y, province_number);
        let (gx, gy) = world_place(slot, x, y, province_number);
        self.climate_place = vec![gx, gy];
        // +14AC3 read the province's record last (DS:191E).
        self.province_loaded = province_number;
        let l = &mut self.location;
        l.climate = climate;
        l.latitude = gy.wrapping_sub(0x64).wrapping_neg().wrapping_add(0x200) & 0x1FF;
        let shift = (l.visibility >> 4) * 2;
        let province = u16::from(l.province);
        l.global = vec![
            gx << shift,
            gy << shift,
            gy.wrapping_mul(province),
            (gx & 0xFF) * province,
        ];
    }
}

/// `+157BC`: the weather's place, a quarter of the province by the location's x (from A0h) and y (from 64h), signed.
fn weather_place(x: u16, y: u16, province: u8) -> u8 {
    let mut place = u16::from(province) << 2;
    if x as i16 >= 0xA0 {
        place += 1;
    }
    if y as i16 >= 0x64 {
        place += 2;
    }
    place as u8
}

/// `+14758`: CITYDATA's record of `province` (`CITYDATA.<slot>`, 4CCh bytes from province × 4CCh).
pub(crate) fn province_record(slot: u8, province: u8) -> Option<Vec<u8>> {
    let name = format!("CITYDATA.{slot:02}");
    let bytes = match rrc_runtime::original::saved(&name) {
        Ok(bytes) => bytes,
        Err(e) => {
            unported(&format!("the province's record: {e}"));
            return None;
        }
    };
    let at = PROVINCE * usize::from(province);
    let Some(record) = bytes.get(at..at + PROVINCE) else {
        unported("CITYDATA shorter than its province's record");
        return None;
    };
    Some(record.to_vec())
}

/// A location's place on its province's map: the province's record's location `index` (its +14h and +16h).
pub(crate) fn place_of(slot: u8, province: u8, index: u8) -> (u16, u16) {
    let Some(r) = province_record(slot, province) else { return (0, 0) };
    let at = LOCATIONS + LOCATION * usize::from(index);
    let word = |o: usize| r.get(at + o..at + o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    (word(0x14), word(0x16))
}

/// `+14AC3`: a location's place on the world's map: the province's map's place (its record's +14h on) and its x and y
/// scaled by the province's width over 320 and height over 200, in hundredths, each a 16-bit unsigned division.
pub(crate) fn world_place(slot: u8, x: u16, y: u16, province: u8) -> (u16, u16) {
    let Some(record) = province_record(slot, province) else {
        return (0, 0);
    };
    let word = |at: usize| u16::from_le_bytes([record[at], record[at + 1]]);
    let (left, top, width, height) = (word(0x14), word(0x16), word(0x18), word(0x1A));
    let across = (u32::from(width) * 100 / 0x140) as u16;
    let down = (u32::from(height) * 100 / 200) as u16;
    let gy = (u32::from(y) * u32::from(down) / 100) as u16;
    let gx = (u32::from(x) * u32::from(across) / 100) as u16;
    (gx.wrapping_add(left), gy.wrapping_add(top))
}

/// `+156D1`: the climate under a location: TERRAIN.IMG's byte at its place on the world's map (`+14BFB`: its index in
/// DS:1920's colours, 7 for none); on the water (`+15732`) the nearest other around it, looked for in the picture.
fn climate(slot: u8, x: u16, y: u16, province: u8) -> u8 {
    let (gx, gy) = world_place(slot, x, y, province);
    let terrain = match crate::texts::game_file("TERRAIN.IMG") {
        Ok(bytes) => bytes,
        Err(e) => {
            unported(&format!("the climate: {e}"));
            return 0;
        }
    };
    let at = usize::from(gy) * TERRAIN_WIDTH + usize::from(gx);
    // The file's byte, its header not skipped (quirk `terrain_header_read`): the pixel 12 before.
    let byte_at = if rrc_runtime::keeps("terrain_header_read") { at } else { at + IMG_HEADER };
    let colour = terrain.get(byte_at).copied().unwrap_or(0);
    let found = climate_of(colour);
    if found != WATER {
        return found as u8;
    }
    // +15732: in the picture (its header skipped), out from the place until a colour other than the water's.
    let pixels = terrain.get(IMG_HEADER..).unwrap_or(&[]);
    let water = program().bytes(CLIMATES + WATER as u32, 1)[0];
    let pixel = |offset: isize| -> u8 {
        let i = (at as isize + offset).rem_euclid(0x10000) as usize;
        pixels.get(i).copied().unwrap_or(0)
    };
    let (mut row, mut column) = (TERRAIN_WIDTH as isize, 1isize);
    loop {
        for offset in [row, -row, column, -column] {
            if pixel(offset) != water {
                return climate_of(pixel(offset)) as u8;
            }
        }
        row += TERRAIN_WIDTH as isize;
        column += 1;
    }
}

/// `+14BFB`: a terrain colour's place in DS:1920's 7, else 7.
fn climate_of(colour: u8) -> usize {
    let colours = program().bytes(CLIMATES, 7);
    colours.iter().position(|&c| c == colour).unwrap_or(7)
}

/// `+15613`: the grid cleared, then each cell of the layout's list of reserved blocks counted up.
fn reserved(index: u16) -> Vec<u8> {
    let mut grid = vec![0u8; GRID];
    let p = program();
    let mut at = RESERVED;
    // +16EC5: past `index` lists, each to its NUL.
    for _ in 0..index {
        while p.bytes(at, 1)[0] != 0 {
            at += 1;
        }
        at += 1;
    }
    loop {
        let cell = p.bytes(at, 1)[0];
        if cell == 0 {
            break;
        }
        if let Some(c) = grid.get_mut(usize::from(cell)) {
            *c = c.wrapping_add(1);
        } else {
            unported("a reserved block past the grid (ACD.EXE+1563A)");
        }
        at += 1;
    }
    grid
}

/// A NUL-ended text of the program's at `at`.
fn text(at: u32) -> Vec<u8> {
    let b = program().bytes(at, 16);
    b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
}

/// A format's `%d` with `number`.
fn format_number(format: &[u8], number: u16) -> Vec<u8> {
    let Some(at) = format.windows(2).position(|w| w == b"%d") else {
        return format.to_vec();
    };
    let mut name = format[..at].to_vec();
    name.extend(number.to_string().bytes());
    name.extend_from_slice(format.get(at + 2..).unwrap_or(&[]));
    name
}

/// `+15645`: the kind, map and table of a location, by its id's place in its province and the water.
fn layout(id: u8, province: u8) -> Layout {
    if province == IMPERIAL_PROVINCE {
        return IMPERIAL;
    }
    let on_water = program().bytes(ON_WATER, ON_WATER_COUNT).contains(&id);
    match (id & 0x1F, on_water) {
        (0..8, true) => CITY_ON_WATER,
        (0..8, false) => CITY,
        (8..16, true) => TOWN_ON_WATER,
        (8..16, false) => TOWN,
        (_, true) => VILLAGE_ON_WATER,
        (_, false) => VILLAGE,
    }
}

/// A location's map's name and kind (`+15645`, `+15B7B`).
#[cfg(test)]
fn map_name(id: u8, province: u8) -> (Vec<u8>, u8) {
    let layout = layout(id, province);
    let number = if province == IMPERIAL_PROVINCE { 0x100 } else { u16::from(id) } % layout.count;
    (format_number(&text(layout.format), number + 1), layout.kind)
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

impl Location {
    /// `location_name`'s first dword (the wilderness's grid's seed, `+21834`).
    pub fn name_seed(&self) -> u32 {
        let b = |i: usize| self.name.get(i).copied().unwrap_or(0);
        u32::from_le_bytes([b(0), b(1), b(2), b(3)])
    }
}
