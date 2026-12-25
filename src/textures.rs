//! The level's textures and light tables as the 3D view reads them (M6): the EMS pages the INF loader
//! (ACD.EXE+0EC03) fills from the textures' first page (DS:C8F0), each 64 KB as the page frame (DS:9030's
//! segment) shows it: 15 textures of 64 × 64, a column after another, then the light tables at F000h.

use rrc_runtime::original::program;

use crate::texts::{game_file, name};

/// A texture: 64 columns of 64 texels.
const TEXTURE: usize = 0x1000;
const PER_PAGE: usize = 15;
const PAGE: usize = 0x10000;
/// The light tables' offset in a page (DS:BAF4), 256 bytes each.
pub const TABLES: u16 = 0xF000;
/// The light tables' file (DS:1A6D, `normal.lgt`), which +00B89 reads before the first pass: 13 tables.
const LIGHT_TABLES: u32 = 0x3D46D;
const FOG_TABLES: u32 = 0x3D478;
const LIGHT_TABLE_COUNT: usize = 13;

/// What `+0EC03` reads in an INF's lines that the view draws with, in order (`+0F1DE`: blanks before a line
/// and `#` comments skipped): a texture file, each line that isn't a section (`@`) or a keyword (`*`), its
/// first word, but those of the `@FLATS`, `@SOUND` and `@TEXT` sections (to the next section; a section's
/// 4th character tells it); `*CEILING` (+0EF7A), the next texture the ceiling's, and its numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Texture(String),
    Ceiling(Vec<u16>),
}

pub fn lines(inf: &[u8]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut elsewhere = false;
    for line in inf.split(|&b| b == b'\r') {
        let start = line.iter().position(|&b| b > b' ').unwrap_or(line.len());
        let line = &line[start..];
        match line.first() {
            None | Some(b'#') => {}
            Some(b'@') => {
                elsewhere = matches!(line.get(3).map(|b| b & 0xDF), Some(b'A' | b'U' | b'X'))
            }
            Some(b'*') if !elsewhere && line[1..].starts_with(b"CEILING") => {
                let numbers = line[8..]
                    .split(|&b| b <= b' ' || b == b',')
                    .map_while(|w| std::str::from_utf8(w).ok().filter(|w| !w.starts_with('#')))
                    .filter(|w| !w.is_empty())
                    .map_while(|w| w.parse::<u16>().ok())
                    .collect();
                lines.push(Line::Ceiling(numbers));
            }
            Some(b'*') => {}
            Some(_) if !elsewhere => {
                let end = line.iter().position(|&b| b <= b' ').unwrap_or(line.len());
                lines.push(Line::Texture(name(&line[..end])));
            }
            Some(_) => {}
        }
    }
    lines
}

/// The files of an INF's textures, in order.
#[cfg(test)]
fn texture_files(inf: &[u8]) -> Vec<String> {
    lines(inf)
        .into_iter()
        .filter_map(|l| match l {
            Line::Texture(file) => Some(file),
            Line::Ceiling(_) => None,
        })
        .collect()
}

/// A texture as `+0B15B` turns it: the file's rows (64 bytes each) become columns.
fn columns(rows: &[u8]) -> Vec<u8> {
    let mut out = vec![0; TEXTURE];
    for (c, column) in out.chunks_exact_mut(64).enumerate() {
        for (r, texel) in column.iter_mut().enumerate() {
            *texel = rows[r * 64 + c];
        }
    }
    out
}

/// The pages of the level whose INF is `inf`, from the textures' first: each texture file 4 KB at a time
/// (`+0F0BC`: a SET's textures one after another; a short read leaves the rest of the buffer as the read
/// before left it), turned (`+0B15B`), 15 a page; and in each page the light tables (`+0B174`): NORMAL.LGT's
/// 13, then 3 all of `dark` (DS:C3C6). With `world_flags2` & 400h the loader reloads only the textures a
/// table marks; those it doesn't keep what EMS held, which no map cell shows.
pub fn pages(inf: &[u8], dark: u8, fog: bool) -> Textures {
    // A level's load reads NORMAL.LGT (`+00997`'s `+00B89`) before its pages copy their tables; the fog's
    // FOG.LGT (`+23576`) comes after and remakes the flats' block alone (`+0AAA2`).
    let lgt = light_file(fog);
    let tables = game_file(&lgt).unwrap_or_else(|e| panic!("the light tables: {e}"));
    let mut textures = Vec::new();
    let mut buffer = vec![0u8; TEXTURE];
    // DS:CB64 from +21EE0 (the frame's first texture) unless `*CEILING` names the next.
    let (mut ceiling, mut ceiling_drawn) = (0, true);
    for line in lines(inf) {
        let file = match line {
            Line::Texture(file) => file,
            Line::Ceiling(numbers) => {
                ceiling = ((textures.len() % PER_PAGE) * TEXTURE) as u16;
                ceiling_drawn = numbers.get(2).is_none_or(|&n| n == 0);
                continue;
            }
        };
        let bytes = game_file(&file).unwrap_or_else(|e| panic!("a texture of the level: {e}"));
        for chunk in bytes.chunks(TEXTURE) {
            buffer[..chunk.len()].copy_from_slice(chunk);
            textures.push(columns(&buffer));
        }
    }
    let count = textures.len().div_ceil(PER_PAGE).max(1);
    let pages = (0..count)
        .map(|p| {
            let mut page = vec![0u8; PAGE];
            for (i, texture) in textures
                .iter()
                .skip(p * PER_PAGE)
                .take(PER_PAGE)
                .enumerate()
            {
                page[i * TEXTURE..][..TEXTURE].copy_from_slice(texture);
            }
            for (i, table) in page[usize::from(TABLES)..]
                .chunks_exact_mut(256)
                .enumerate()
            {
                match tables
                    .get(i * 256..(i + 1) * 256)
                    .filter(|_| i < LIGHT_TABLE_COUNT)
                {
                    Some(from) => table.copy_from_slice(from),
                    None => table.fill(dark),
                }
            }
            page
        })
        .collect();
    Textures {
        pages,
        ceiling,
        ceiling_drawn,
        flats: flats(inf),
        sprite_lights: sprite_lights(dark, fog),
    }
}

/// The level's textures in their pages, the ceiling's texture's offset in the page frame (DS:CB64), and
/// whether the ceiling half is drawn (`*CEILING`'s third number zero: DS:CB5C clear); the flats.
#[derive(Clone)]
pub struct Textures {
    pub pages: Vec<Vec<u8>>,
    pub ceiling: u16,
    pub ceiling_drawn: bool,
    /// The flats' pictures, and the tables they are lit through.
    pub flats: Vec<Flat>,
    pub sprite_lights: Vec<u8>,
}

/// A flat's picture as `+0BED8` reads it into EMS, whole: an IMG (its header, then its pixels), or an animation
/// (a DFA, a CFA: its frames are `flat_frames`', the simulation's). Some flats name no file there is (the
/// creatures', `rat.dfa`, whose pictures their code reads by other names): none. Reading a level again
/// (`world_flags2` & 400h), a flat `+0BED8` doesn't load keeps what EMS held before; the port reads each anew (no
/// map cell shows one: only an actor listed with it would).
#[derive(Clone)]
pub struct Flat {
    pub bytes: Option<Vec<u8>>,
}

/// The flats of an INF's `@FLATS` section in order (`+0EC03`'s flats loop, `+0F22D`): each line that isn't a
/// keyword (`*`: those mark the next flat), its first word a file (a leading `-` dropped), read whole
/// (`+0BED8`). The flat's options on its line (Y, H, N, F, and another) are its record's (`flat_records`,
/// the simulation's).
pub fn flats(inf: &[u8]) -> Vec<Flat> {
    let mut flats = Vec::new();
    let mut inside = false;
    for line in inf.split(|&b| b == b'\r') {
        let start = line.iter().position(|&b| b > b' ').unwrap_or(line.len());
        let line = &line[start..];
        match line.first() {
            None | Some(b'#') | Some(b'*') => {}
            Some(b'@') => inside = line.get(3).map(|b| b & 0xDF) == Some(b'A'),
            Some(_) if inside => {
                let line = line.strip_prefix(b"-").unwrap_or(line);
                let end = line.iter().position(|&b| b <= b' ').unwrap_or(line.len());
                let file = name(&line[..end]);
                flats.push(Flat {
                    bytes: game_file(&file).ok(),
                });
            }
            Some(_) => {}
        }
    }
    flats
}

/// The light tables' file the buffer at 3AAC:0240 holds: NORMAL.LGT (DS:1A6D, `+00B89` as a level is loaded,
/// `+234CA` as the fog clears), or FOG.LGT (DS:1A78) once the fog put on read it (`+23576`).
fn light_file(fog: bool) -> String {
    name(program().bytes(if fog { FOG_TABLES } else { LIGHT_TABLES }, 13))
}

/// Whether the light tables' buffer as given (`light_tables_buffer`) holds fog.lgt's tables rather than normal.lgt's.
pub fn fog_tables_held(buffer: &[u8]) -> bool {
    let fog = game_file(&light_file(true)).unwrap_or_default();
    !fog.is_empty() && buffer.get(..fog.len()) == Some(&fog[..])
}

/// The light tables the flats are drawn through (DS:CCC2's block, `+0AAA2`): NORMAL.LGT's 13, then a 14th
/// and a 15th each of 16 zeros and `dark` (DS:C3C6).
pub fn sprite_lights(dark: u8, fog: bool) -> Vec<u8> {
    let lgt = light_file(fog);
    let mut block = game_file(&lgt).unwrap_or_else(|e| panic!("the light tables: {e}"));
    block.resize(LIGHT_TABLE_COUNT * 256, 0);
    for _ in 0..2 {
        block.extend(std::iter::repeat_n(0, 16).chain(std::iter::repeat_n(dark, 240)));
    }
    block.resize(TEXTURE, 0);
    block
}

/// The block's 15th table (+E00h) as a blended creature's placing filled it (or given at a transplant), else as
/// `+0AAA2` makes it; and its 16th (+F00h), which the level's load doesn't write: what a placing filled it with or
/// DS:CCC2's memory held before (given at a transplant).
/// The 14th's first 16 entries (+D00h): `dark_colours`, as its others, once the fog cleared or put on filled it
/// (`Drawn::DarkTable`), else zeros.
pub fn tables_past(block: &mut [u8], dark_filled: bool, blend: Option<&[u8]>, last: Option<&[u8]>) {
    if let Some(&dark) = block.get(0xD10) {
        if let Some(to) = block.get_mut(0xD00..0xD10) {
            to.fill(if dark_filled { dark } else { 0 });
        }
    }
    if let Some(to) = block.get_mut(0xE00..0xF00) {
        match blend {
            Some(table) => {
                let n = table.len().min(to.len());
                to[..n].copy_from_slice(&table[..n]);
            }
            // `+0AAA2`'s: 16 zeros and the dark colour (the 14th's 16th entry on, which the fog's fill leaves).
            None => {
                let dark = block.get(0xD10).copied().unwrap_or(0);
                let to = &mut block[0xE00..0xF00];
                to[..16].fill(0);
                to[16..].fill(dark);
            }
        }
    }
    if let (Some(table), Some(to)) = (last, block.get_mut(0xF00..0x1000)) {
        let n = table.len().min(to.len());
        to[..n].copy_from_slice(&table[..n]);
    }
}

/// The liquids' animations (DS:BA17 `waterani.rci`, DS:BA24 `lavaani.rci`), which `+0DFDB` reads into the
/// pages from DS:C8F2's: 5 frames of 320 x 100, one after another.
pub fn animation(water: bool) -> Vec<u8> {
    let at = if water { 0x47417 } else { 0x47424 };
    let file = name(program().bytes(at, 13));
    game_file(&file).unwrap_or_else(|e| panic!("a liquid's animation: {e}"))
}

/// The liquid's animation's byte at context 6's 4D76h, where its 5th frame starts.
pub fn liquid_byte(water: bool) -> u8 {
    animation(water).get(4 * FRAME + 0x4D76).copied().unwrap_or(0)
}

/// A picture of the game's read once for the run, by name: what the step measures and the screen draws.
pub fn picture(name: &str) -> &'static [u8] {
    static PICTURES: std::sync::Mutex<std::collections::BTreeMap<String, &'static [u8]>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    let mut pictures = PICTURES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    pictures.entry(name.to_owned()).or_insert_with(|| {
        let bytes = crate::texts::game_file(name).unwrap_or_else(|e| panic!("a picture: {e}"));
        Box::leak(bytes.into_boxed_slice())
    })
}

/// The start-up flats' names (DS:3B08: `+22014` reads them as flats 0 on, before the level's, `flat_base`).
const START_FLATS: u32 = 0x3F508;

/// How many start-up flats there are (`+0BED8` reads the list to an empty name): the level's flats' base.
pub fn start_flats() -> usize {
    let list = program().bytes(START_FLATS, 400);
    list.split(|&b| b == 0)
        .take_while(|name| !name.is_empty())
        .count()
}

/// The name of start-up flat `n` (the hit effects', `bloodexp.cfa`...).
pub fn start_flat(n: u8) -> Option<String> {
    let list = program().bytes(START_FLATS, 400);
    let name = list
        .split(|&b| b == 0)
        .nth(usize::from(n))
        .filter(|name| !name.is_empty())?;
    Some(String::from_utf8_lossy(name).into_owned())
}

/// A hand's picture's frames (a CFA's +0Bh, `+2A602`).
pub fn hand_frames(name: &str) -> u8 {
    crate::texts::game_file(name)
        .ok()
        .and_then(|p| p.get(0x0B).copied())
        .unwrap_or(1)
}

/// Flat `n`'s picture (DS:D0B8 + 4n's): a start-up flat's under `flat_base`, else the level's (`level`, its
/// MIF's name).
pub fn flat_picture(n: u8, flat_base: u16, level: &[u8]) -> Option<&'static [u8]> {
    if u16::from(n) < flat_base {
        return start_flat(n).map(|name| picture(&name));
    }
    level_flats(level)
        .get(usize::from(u16::from(n) - flat_base))
        .and_then(|f| f.bytes.as_deref())
}

/// A level's flats' pictures (`flats`, its INF's), read once for the run.
pub fn level_flats(file_name: &[u8]) -> &'static [Flat] {
    static FLATS: std::sync::Mutex<std::collections::BTreeMap<Vec<u8>, &'static [Flat]>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    let mut levels = FLATS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    levels
        .entry(file_name.to_vec())
        .or_insert_with(|| Box::leak(flats(&crate::texts::level_inf(file_name)).into_boxed_slice()))
}

/// A frame of an animation, as `+0DEA8` finds it (page C8F2 + frame / 2, at 7D00h for an odd frame).
pub const FRAME: usize = 320 * 100;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inf_s_textures_are_its_floors_and_walls() {
        let inf = b"@FLOORS\r\n*BOXCAP 0\r\nfloor.set #2\r\n\r\n  # a comment\r\n@WALLS\r\nwall.img\r\n@FLATS\r\n*ITEM 1\r\nflat.img\r\n@SOUND\r\nx.voc\r\n@WALLS\r\nlast.set\r\n";
        assert_eq!(texture_files(inf), ["floor.set", "wall.img", "last.set"]);
        let ceiling = b"@WALLS\r\n*CEILING 120, 3 1\r\nc.img\r\n";
        assert_eq!(
            lines(ceiling),
            [
                Line::Ceiling(vec![120, 3, 1]),
                Line::Texture("c.img".into())
            ]
        );
    }

    #[test]
    fn a_texture_s_rows_become_columns() {
        let rows: Vec<u8> = (0..TEXTURE).map(|i| (i / 64) as u8).collect();
        let turned = columns(&rows);
        assert_eq!(&turned[..4], &[0, 1, 2, 3], "column 0 runs down the rows");
        assert_eq!(turned[64], 0, "column 1 starts at row 0 again");
    }
}
