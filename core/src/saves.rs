//! Saved games (`notes/saves.md`, Rrecreate D126): a slot's `SAVEENGN.0N` and `SAVEGAME.0N` are blocks of the
//! original's memory, as `save_screen` (ACD.EXE+25FD2) writes them and `load_screen` (+26212) reads them back. The
//! port writes them from its state: the fields it models encoded as the knowledge's types lay them out, over the
//! bytes it carries as they came (`Carried`: from the save it loaded, or the original's memory at a start). It
//! reads them back the same way, so a save loads in either game.

use std::sync::OnceLock;

use rrc_runtime::serde_json::{self, Map, Value};
use rrc_runtime::types::Types;
use rrc_runtime::types::values::{Reader, at_path, decode, encode, size};
use serde::{Deserialize, Serialize};

use crate::Arena;
use crate::new_game::PAGE_FRAME;

/// The original's memory in a slot's blocks, as it came: what of it the port doesn't model leaves a save so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    /// `SAVEENGN`'s: the player's record and the world's state after it (DS:01A4, 3663 bytes), the enemies'
    /// records (8432), memory in the EMS page frame (EA000h, 5600), memory below the data segment (288).
    #[serde(default)]
    pub engine: Vec<u8>,
    #[serde(default, deserialize_with = "or_none")]
    pub enemies: Vec<u8>,
    #[serde(default)]
    pub expanded: Vec<u8>,
    #[serde(default)]
    pub below: Vec<u8>,
    /// `SAVEGAME`'s: the level's and the world's state (DS:BB08, 3559 bytes).
    #[serde(default)]
    pub game: Vec<u8>,
}

/// Bytes behind a pointer that may be null (the enemies' records before the first game): none then.
fn or_none<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
    Ok(Option::<Vec<u8>>::deserialize(from)?.unwrap_or_default())
}

/// `SAVEENGN.0N`'s size, and its blocks: where each is in the file and how long. The first is encrypted
/// ([`crypt`]).
pub const ENGINE_FILE: usize = 17983;
const ENGINE: (usize, usize) = (0, 3663);
const ENEMIES: (usize, usize) = (0xE4F, 8432);
const EXPANDED: (usize, usize) = (0x2F3F, 5600);
const BELOW: (usize, usize) = (0x451F, 288);
/// `SAVEGAME.0N`'s size, and its block the port carries; before it the screen's buffer (64000 bytes) and 768
/// bytes the original doesn't read back, after it the map, the floor, and a null far pointer's 32 KB (the
/// interrupt table: not read back either).
pub const GAME_FILE: usize = 166631;
const GAME: (usize, usize) = (0xFD00, 3559);
/// The part of `SAVEGAME` the original reads back: the game's block, the map and the floor.
pub const GAME_READ: std::ops::Range<usize> = 0xFD00..0x20AE7;

/// A file of a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum File {
    Engine,
    Game,
}

/// Where a modeled field lies in a slot: its path in the port's state, its file and offset there, its type, and
/// the bits of it the port models (the rest are carried).
struct Field {
    path: &'static str,
    file: File,
    at: usize,
    ty: &'static str,
    mask: Option<u64>,
}

const fn engine(path: &'static str, at: usize, ty: &'static str) -> Field {
    Field {
        path,
        file: File::Engine,
        at,
        ty,
        mask: None,
    }
}

const fn game(path: &'static str, at: usize, ty: &'static str) -> Field {
    Field {
        path,
        file: File::Game,
        at,
        ty,
        mask: None,
    }
}

/// The modeled fields in a slot's blocks, as `mapping.toml` maps them to the original's memory: `SAVEENGN` from
/// DS:01A4 (`player_record`), the enemies' records at +E4F; `SAVEGAME` from DS:BB08 at +FD00, the map and the
/// floor after it.
const FIELDS: &[Field] = &[
    engine("player.record", 0x0000, "creature"),
    engine("player.gold", 0x041E, "u32"),
    engine("player.week_bonus", 0x0422, "u16"),
    engine("player.state", 0x0424, "u16"),
    engine("player.flags", 0x0426, "u16"),
    engine("clock.minutes", 0x0428, "u32"),
    engine("clock.date", 0x042C, "u16[5]"),
    engine("automap_file.next", 0x0436, "u8"),
    engine("movement.direction", 0x043A, "u16"),
    engine("movement.input_flags", 0x043C, "u16"),
    engine("woken_flat", 0x043E, "u8"),
    engine("movement.jump", 0x043F, "u8"),
    engine("shake.options", 0x0440, "u8"),
    engine("level.location_kind", 0x0442, "u8"),
    engine("made.stairs", 0x0444, "u8[20]"),
    engine("made.seed", 0x0458, "u32"),
    engine("made.quest_places", 0x0E3E, "u8[4]"),
    engine("main_quest", 0x0DD2, "u8[10]"),
    engine("jobs.tavern", 0x0C26, "u8[164]"),
    engine("jobs.palace", 0x0CCA, "u8[208]"),
    engine("jobs.done", 0x0D9A, "u8[52]"),
    engine("jobs.endings", 0x08DA, "u8[48]"),
    engine("jobs.record", 0x0DCE, "u16"),
    engine("jobs.day", 0x0E24, "u16"),
    engine("piles.count", 0x0E4E, "u8"),
    // The EMS page frame's EA000h block: the piles' table (context 6's 9030:A000).
    engine("piles.records", 0x2F3F, "u8[5600]"),
    engine("wild.last", 0x045C, "u16[2]"),
    engine("wild.chunks", 0x0460, "u8[4]"),
    engine("wild.window", 0x0464, "u16[2]"),
    engine("wild.kept", 0x0468, "u16[5]"),
    engine("wild.seed", 0x0472, "u32"),
    engine("status.text", 0x0476, "u16"),
    engine("status.segment", 0x0478, "u16"),
    engine("weapon.blocked", 0x047C, "u16"),
    engine("held_items", 0x047E, "u8[48]"),
    engine("pilfered", 0x0DE4, "u16[32]"),
    engine("player.keys", 0x04AE, "u8[12]"),
    engine("spells.known", 0x0367, "u8[162]"),
    engine("spells.status", 0x04BC, "u8[960]"),
    engine("clock.week", 0x087C, "u8"),
    engine("spells.aim", 0x087D, "u8"),
    engine("level.file_name", 0x0892, "u8[13]"),
    engine("location.province", 0x08A2, "u8"),
    engine("location.kind", 0x08A3, "u8"),
    engine("location.id", 0x08A8, "u8"),
    engine("location.name", 0x087E, "u8[20]"),
    engine("location.side", 0x089F, "u8"),
    engine("location.start", 0x08A0, "u16"),
    engine("location.x", 0x08A4, "u16"),
    engine("location.y", 0x08A6, "u16"),
    engine("location.visibility", 0x08A9, "u8"),
    engine("location.latitude", 0x08AA, "u16"),
    engine("location.climate", 0x08AC, "u8"),
    engine("location.weather_at", 0x08AD, "u8"),
    engine("location.global", 0x08AE, "u16[4]"),
    engine("town.climate_row", 0x0C04, "u16"),
    engine("town.building", 0x0BA4, "u8"),
    engine("town.interior_at", 0x0BB4, "u16"),
    engine("town.back", 0x0E2A, "u16[2]"),
    engine("town.door", 0x0E2E, "u16"),
    engine("town.building_song", 0x0E4C, "u16"),
    engine("town.fog", 0x0DDD, "u8"),
    engine("town.fog2", 0x0DDE, "u8"),
    engine("actors", 0x090F, "actor[23]"),
    engine("settings.detail", 0x0B93, "u16"),
    engine("settings.music_volume", 0x0B96, "u8"),
    engine("settings.sound_volume", 0x0B97, "u8"),
    engine("weapon.type", 0x0BA5, "i8"),
    engine("message.cell", 0x0C18, "u16"),
    engine("view.click_modes", 0x0C1C, "u16[5]"),
    engine("level.corpses_vanish", 0x0DDF, "u8"),
    engine("level.kind_scale", 0x0C1A, "u16"),
    engine("level.kind_colours", 0x0DD0, "u8[2]"),
    engine("creatures", 0x0E4F, "creature[8]"),
    engine("weather", 0x08B6, "u8[36]"),
    engine("status.timer", 0x047A, "u16"),
    Field {
        path: "interface",
        file: File::Engine,
        at: 0x0B95,
        ty: "u8",
        mask: Some(0x80),
    },
    engine("music.playing", 0x0BB2, "u16"),
    engine("spells.cost_paid", 0x0DE0, "u16"),
    game("town.weather", 0xFD01, "u8"),
    game("level.mif", 0x10577, "u8[13]"),
    game("level.inf", 0x104AD, "u8[13]"),
    game("missiles.lights", 0xFD04, "u16[96]"),
    game("missiles.light_count", 0xFE84, "u16"),
    game("movement.base_speed", 0x10588, "u16"),
    game("view.moving_walls", 0x104BA, "u16[64]"),
    game("level.number", 0xFD02, "u8"),
    game("level.light_count", 0xFE86, "u16"),
    game("level.lights", 0xFE88, "u16[768]"),
    game("level.header", 0x1053A, "u8[61]"),
    game("level.flat_base", 0x10586, "u16"),
    game("movement.turn_speed", 0x1058A, "u16"),
    game("sight.distance", 0x1058C, "u16"),
    game("sight.light_reach", 0x1058E, "u16"),
    Field {
        path: "flags.world",
        file: File::Game,
        at: 0x10590,
        ty: "u16",
        mask: Some(0xFFFD),
    },
    game("flags.world2", 0x10592, "u16"),
    game("level.view_rect", 0x10594, "u16[4]"),
    game("level.door_shut_sounds", 0x105B4, "u8[4]"),
    game("level.door_sounds", 0x105B8, "u8[4]"),
    game("steps.sound", 0x105BC, "i8"),
    game("sight.dark", 0x105BE, "u8[2]"),
    game("level.door_moving_sounds", 0x105C0, "u8[4]"),
    // DS:C3D0, moved_position: the player's position as the save left it (+0A961), which world_loop takes back
    // as it starts (+0A2A3).
    game("moved", 0x105C8, "position"),
    game("steps.bob", 0x105D0, "u16"),
    game("player.angle", 0x105D2, "u16"),
    game("sight.near_light_count", 0x105D4, "u16"),
    game("sight.camera", 0x105D6, "u16[2]"),
    game("sight.light_radius", 0x105DA, "u16"),
    game("sight.near_lights", 0x105DC, "u16[288]"),
    game("level.locks", 0x1081C, "u8[192]"),
    game("level.lock_count", 0x108DC, "u8"),
    game("level.targets", 0x108DD, "u16[64]"),
    game("level.target_count", 0x1095D, "u8"),
    game("level.texts", 0x1095E, "u16[128]"),
    game("level.text_count", 0x10A5E, "u8"),
    game("level.sound_numbers", 0x10A5F, "u8[64]"),
    game("sight.light_levels", 0x10ADF, "u16[3]"),
    game("sight.light_block", 0x10AE5, "u16"),
    game("map", 0x10AE7, "u16[16384]"),
    game("floor", 0x18AE7, "u16[16384]"),
    // +0A665, +0A72E: outdoors (`world_flags` & 4) the second map; else a null far pointer's 32 KB, not read back.
    game("map2", 0x20AE7, "u16[16384]"),
];

/// The knowledge's types, which the blocks' records are laid out as.
fn types() -> &'static Types {
    static TYPES: OnceLock<Types> = OnceLock::new();
    TYPES.get_or_init(|| {
        toml::from_str(include_str!("../../knowledge/types.toml"))
            .unwrap_or_else(|e| panic!("knowledge/types.toml: {e}"))
    })
}

impl Carried {
    /// A byte of the player's block (DS:01A4 on) by its offset in the data segment, as carried: 0 if not there.
    pub fn engine_byte(&self, ds: usize) -> u8 {
        ds.checked_sub(PLAYER_BLOCK)
            .and_then(|at| self.engine.get(at))
            .copied()
            .unwrap_or(0)
    }

    /// The original's write of bytes of the game's block (DS:BB08 on) the port doesn't model, at `ds`.
    pub fn set_game_bytes(&mut self, ds: usize, bytes: &[u8]) {
        let at = ds - usize::from(GAME_BLOCK_AT);
        for (to, &byte) in self.game.iter_mut().skip(at).zip(bytes) {
            *to = byte;
        }
    }

    /// The original's write of a byte of the player's block the port doesn't model (where it is carried).
    pub fn set_engine_byte(&mut self, ds: usize, value: u8) {
        if let Some(b) = ds
            .checked_sub(PLAYER_BLOCK)
            .and_then(|at| self.engine.get_mut(at))
        {
            *b = value;
        }
    }
}

/// The player's block's place in the data segment (`SAVEENGN`'s first).
const PLAYER_BLOCK: usize = 0x01A4;

impl Arena {
    /// The slot's `SAVEENGN` and `SAVEGAME` as the original writes them: the carried blocks, each modeled field
    /// over them; the screen's buffer, the 768 bytes after it and the null pointer's block (none read back) zero.
    pub fn saved_files(&self) -> Result<(Vec<u8>, Vec<u8>), String> {
        let state = serde_json::to_value(self).map_err(|e| format!("the state: {e}"))?;
        let mut engine = vec![0; ENGINE_FILE];
        let mut game = vec![0; GAME_FILE];
        let c = &self.saved;
        for (file, (at, len), block) in [
            (File::Engine, ENGINE, &c.engine),
            (File::Engine, ENEMIES, &c.enemies),
            (File::Engine, EXPANDED, &c.expanded),
            (File::Engine, BELOW, &c.below),
            (File::Game, GAME, &c.game),
        ] {
            let file = match file {
                File::Engine => &mut engine,
                File::Game => &mut game,
            };
            if block.len() == len {
                file[at..at + len].copy_from_slice(block);
            }
        }
        let types = types();
        let r = Reader::new(types);
        for f in FIELDS {
            let Some(value) = at_path(&state, f.path).filter(|v| !v.is_null()) else {
                continue;
            };
            let file = match f.file {
                File::Engine => &mut engine,
                File::Game => &mut game,
            };
            // +0A665: the floor's cells are offsets from the page frame in the file (+0A653).
            let shifted;
            let value = if f.path == "floor" {
                shifted = floor_shifted(value, PAGE_FRAME.wrapping_neg());
                &shifted
            } else if f.path == "interface" {
                // `interface_flags`: bit 80h alone is the port's (`stale`), the rest the drawing's, as carried.
                shifted = Value::from(if value["stale"].as_bool() == Some(true) { 0x80 } else { 0 });
                &shifted
            } else {
                value
            };
            let pieces = encode(&fit(value, f.ty, types), f.ty, &r)
                .map_err(|e| format!("{}: {e}", f.path))?;
            for (offset, bytes) in pieces {
                let at = f.at + offset as usize;
                let to = file
                    .get_mut(at..at + bytes.len())
                    .ok_or_else(|| format!("{}: past the file", f.path))?;
                match f.mask {
                    // The bits modeled, the rest as carried.
                    Some(mask) => {
                        for (i, (old, new)) in to.iter_mut().zip(&bytes).enumerate() {
                            let m = (mask >> (8 * i)) as u8;
                            *old = (*old & !m) | (new & m);
                        }
                    }
                    None => to.copy_from_slice(&bytes),
                }
            }
        }
        crypt(&mut engine[ENGINE.0..ENGINE.0 + ENGINE.1]);
        Ok((engine, game))
    }
}

impl Arena {
    /// The level's and the world's state as the original keeps it from DS:BB08 (`SAVEGAME`'s block, 3559 bytes): the
    /// carried bytes, each modeled field over them, as `saved_files` writes them; empty if it can't be made.
    pub fn game_block(&self) -> Vec<u8> {
        match self.saved_files() {
            Ok((_, game)) => game[GAME.0..GAME.0 + GAME.1].to_vec(),
            Err(e) => {
                crate::unported(&format!("the game's block made from the state: {e}"));
                Vec::new()
            }
        }
    }
}

/// Where `game_block` starts in the data segment.
pub const GAME_BLOCK_AT: u16 = 0xBB08;

/// `+26802`: a block encrypted in place, or decrypted (the same XOR): byte i of n with the low byte of n - i
/// rotated right by its own low 4 bits. `save_screen` encrypts `SAVEENGN`'s first block, writes it, and
/// decrypts it again.
fn crypt(block: &mut [u8]) {
    let n = block.len();
    for (i, byte) in block.iter_mut().enumerate() {
        let c = (n - i) as u16;
        *byte ^= c.rotate_right(u32::from(c & 15)) as u8;
    }
}

/// A slot's `SAVEENGN` and `SAVEGAME` read into a state's serialization: each modeled field decoded from where it
/// lies, the blocks carried as they are.
pub fn read_files(state: &mut Value, engine: &[u8], game: &[u8]) -> Result<(), String> {
    if engine.len() != ENGINE_FILE || game.len() != GAME_FILE {
        return Err(format!(
            "a slot's SAVEENGN is {ENGINE_FILE} bytes and its SAVEGAME {GAME_FILE}: these are {} and {}",
            engine.len(),
            game.len()
        ));
    }
    let mut engine = engine.to_vec();
    crypt(&mut engine[ENGINE.0..ENGINE.0 + ENGINE.1]);
    let engine = &engine[..];
    let types = types();
    let r = Reader::new(types);
    for f in FIELDS {
        let file = match f.file {
            File::Engine => engine,
            File::Game => game,
        };
        let n = size(f.ty, types)? as usize;
        let value =
            decode(&file[f.at..f.at + n], f.ty, &r).map_err(|e| format!("{}: {e}", f.path))?;
        // +0A72E's +0A653: the floor's cells the page frame's offsets again.
        let value = if f.path == "floor" {
            floor_shifted(&value, PAGE_FRAME)
        } else if f.path == "interface" {
            serde_json::json!({ "stale": value.as_u64().is_some_and(|b| b & 0x80 != 0) })
        } else {
            value
        };
        set_path(state, f.path, value);
    }
    // +0A76C: the second map only outdoors (the read state's `world_flags` & 4).
    let outdoors = at_path(state, "flags.world").and_then(Value::as_u64).is_some_and(|w| w & 4 != 0);
    if !outdoors {
        set_path(state, "map2", Value::Null);
    }
    let block = |file: &[u8], (at, len): (usize, usize)| file[at..at + len].to_vec();
    let carried = Carried {
        engine: block(engine, ENGINE),
        enemies: block(engine, ENEMIES),
        expanded: block(engine, EXPANDED),
        below: block(engine, BELOW),
        game: block(game, GAME),
    };
    set_path(
        state,
        "saved",
        serde_json::to_value(carried).map_err(|e| e.to_string())?,
    );
    Ok(())
}

/// The floor's cells (`+0A653`), each with `by` added, as 16 bits.
fn floor_shifted(value: &Value, by: u16) -> Value {
    match value {
        Value::Array(cells) => Value::Array(
            cells
                .iter()
                .map(|c| Value::from(c.as_u64().map_or(0, |c| (c as u16).wrapping_add(by))))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `value` with only what the type has: a structure's fields the type declares (the port's own left out), its
/// elements so for an array.
fn fit(value: &Value, ty: &str, types: &Types) -> Value {
    if let Some(s) = types.structs.iter().find(|s| s.name == ty)
        && let Value::Object(fields) = value
    {
        let kept: Map<String, Value> = s
            .fields
            .iter()
            .filter_map(|f| {
                fields
                    .get(&f.name)
                    .map(|v| (f.name.clone(), fit(v, &f.ty, types)))
            })
            .collect();
        return Value::Object(kept);
    }
    if let Some((element, _)) = rrc_runtime::types::values::array_of(ty, types)
        && let Value::Array(items) = value
    {
        return Value::Array(items.iter().map(|v| fit(v, element, types)).collect());
    }
    value.clone()
}

/// Sets the field at `path` (names joined by dots) in a state's serialization.
fn set_path(state: &mut Value, path: &str, value: Value) {
    let mut at = state;
    let names: Vec<&str> = path.split('.').collect();
    for name in &names[..names.len() - 1] {
        if !at.is_object() {
            *at = Value::Object(Map::new());
        }
        at = at
            .as_object_mut()
            .expect("an object")
            .entry(*name)
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if !at.is_object() {
        *at = Value::Object(Map::new());
    }
    at.as_object_mut()
        .expect("an object")
        .insert(names[names.len() - 1].to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's files of the session `saveload` (`notes/saves.md`), when they're there.
    fn original_slot() -> Option<(Vec<u8>, Vec<u8>)> {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.rrc/saves-original/slot2");
        Some((
            std::fs::read(dir.join("SAVEENGN.02")).ok()?,
            std::fs::read(dir.join("SAVEGAME.02")).ok()?,
        ))
    }

    /// Every field `mapping.toml` maps into the saved blocks (DS:01A4's 3663 bytes, DS:BB08's 3559) is written and
    /// read with them: one left out is saved as the block carried it, stale (`hagglesave`: the song and the INF
    /// as the store had them).
    #[test]
    fn every_mapped_field_in_the_saved_blocks_is_saved() {
        let mapping: toml::Value = toml::from_str(include_str!("../../mapping.toml")).unwrap();
        let data: std::collections::HashMap<&str, usize> = include_str!("../../knowledge/data.tsv")
            .lines()
            .filter_map(|l| {
                let mut p = l.split('\t');
                let id = p.next()?.strip_prefix("ACD.EXE+")?;
                Some((p.next()?, usize::from_str_radix(id, 16).ok()?))
            })
            .collect();
        let mut left = Vec::new();
        for map in mapping["map"].as_array().unwrap() {
            let (Some(field), Some(at)) = (map["field"].as_str(), map.get("at").and_then(|a| a.as_str())) else {
                continue;
            };
            let Some(ds) = data.get(at).and_then(|a| a.checked_sub(0x3BA00)) else {
                continue;
            };
            let saved = (PLAYER_BLOCK..PLAYER_BLOCK + ENGINE.1).contains(&ds)
                || (usize::from(GAME_BLOCK_AT)..usize::from(GAME_BLOCK_AT) + GAME.1).contains(&ds);
            let written = FIELDS
                .iter()
                .any(|f| field == f.path || field.starts_with(&format!("{}.", f.path)));
            if saved && !written {
                left.push(format!("{field} (DS:{ds:04X})"));
            }
        }
        assert!(left.is_empty(), "mapped in the saved blocks, not saved: {left:?}");
    }

    #[test]
    fn a_files_floor_is_offsets_from_the_page_frame() {
        // +0A665 and +0A72E: in memory the page frame's offsets (E200h), in the file without it (0200h).
        let memory = serde_json::json!([0xE200, 0xE400]);
        let file = floor_shifted(&memory, PAGE_FRAME.wrapping_neg());
        assert_eq!(file, serde_json::json!([0x0200, 0x0400]));
        assert_eq!(floor_shifted(&file, PAGE_FRAME), memory);
    }

    #[test]
    fn a_slot_of_the_original_is_read_and_written_again_as_it_was() {
        let Some((engine, game)) = original_slot() else {
            eprintln!("no .rrc/saves-original/slot2: notes/saves.md says how it was made");
            return;
        };
        let mut state = serde_json::to_value(Arena::default()).unwrap();
        read_files(&mut state, &engine, &game).unwrap();
        let arena: Arena = serde_json::from_value(state).unwrap();
        assert_eq!(
            arena.player.record.max_hp, 29,
            "the player's record decoded"
        );
        let (engine2, game2) = arena.saved_files().unwrap();
        assert_eq!(engine2.len(), ENGINE_FILE);
        let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).position(|(x, y)| x != y);
        assert_eq!(
            differ(&engine2, &engine),
            None,
            "SAVEENGN: all of it is read back"
        );
        assert_eq!(
            differ(&game2[GAME_READ], &game[GAME_READ]),
            None,
            "SAVEGAME's part read back"
        );
        // What the port changes is what the save has: the fields it models written over what it carries.
        let mut changed = arena.clone();
        changed.player.record.hp = 7;
        changed.player.angle = 300;
        let (engine3, game3) = changed.saved_files().unwrap();
        let mut state = serde_json::to_value(Arena::default()).unwrap();
        read_files(&mut state, &engine3, &game3).unwrap();
        let again: Arena = serde_json::from_value(state).unwrap();
        assert_eq!((again.player.record.hp, again.player.angle), (7, 300));
        assert_eq!(
            again.saved_files().unwrap(),
            (engine3.clone(), game3),
            "read and written again, the same"
        );
        assert_ne!(engine3, engine, "the hit points are in SAVEENGN");
    }
}
