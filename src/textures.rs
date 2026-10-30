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
const LIGHT_TABLE_COUNT: usize = 13;

/// The files of an INF's textures in order, as `+0EC03` reads its lines (`+0F1DE`: blanks before a line
/// and `#` comments skipped): each line that isn't a section (`@`) or a keyword (`*`), its first word, but
/// those of the `@FLATS`, `@SOUND` and `@TEXT` sections (to the next section; a section's 4th character
/// tells it).
pub fn texture_files(inf: &[u8]) -> Vec<String> {
    let mut files = Vec::new();
    let mut elsewhere = false;
    for line in inf.split(|&b| b == b'\r') {
        let start = line.iter().position(|&b| b > b' ').unwrap_or(line.len());
        let line = &line[start..];
        match line.first() {
            None | Some(b'#') => {}
            Some(b'@') => elsewhere = matches!(line.get(3).map(|b| b & 0xDF), Some(b'A' | b'U' | b'X')),
            Some(b'*') => {}
            Some(_) if !elsewhere => {
                let end = line.iter().position(|&b| b <= b' ').unwrap_or(line.len());
                files.push(name(&line[..end]));
            }
            Some(_) => {}
        }
    }
    files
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
pub fn pages(inf: &[u8], dark: u8) -> Vec<Vec<u8>> {
    let lgt = program().bytes(LIGHT_TABLES, 13);
    let lgt = name(lgt);
    let tables = game_file(&lgt).unwrap_or_else(|e| panic!("the light tables: {e}"));
    let mut textures = Vec::new();
    let mut buffer = vec![0u8; TEXTURE];
    for file in texture_files(inf) {
        let bytes = game_file(&file).unwrap_or_else(|e| panic!("a texture of the level: {e}"));
        for chunk in bytes.chunks(TEXTURE) {
            buffer[..chunk.len()].copy_from_slice(chunk);
            textures.push(columns(&buffer));
        }
    }
    let count = textures.len().div_ceil(PER_PAGE).max(1);
    (0..count)
        .map(|p| {
            let mut page = vec![0u8; PAGE];
            for (i, texture) in textures.iter().skip(p * PER_PAGE).take(PER_PAGE).enumerate() {
                page[i * TEXTURE..][..TEXTURE].copy_from_slice(texture);
            }
            for (i, table) in page[usize::from(TABLES)..].chunks_exact_mut(256).enumerate() {
                match tables.get(i * 256..(i + 1) * 256).filter(|_| i < LIGHT_TABLE_COUNT) {
                    Some(from) => table.copy_from_slice(from),
                    None => table.fill(dark),
                }
            }
            page
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inf_s_textures_are_its_floors_and_walls() {
        let inf = b"@FLOORS\r\n*BOXCAP 0\r\nfloor.set #2\r\n\r\n  # a comment\r\n@WALLS\r\nwall.img\r\n@FLATS\r\n*ITEM 1\r\nflat.img\r\n@SOUND\r\nx.voc\r\n@WALLS\r\nlast.set\r\n";
        assert_eq!(texture_files(inf), ["floor.set", "wall.img", "last.set"]);
    }

    #[test]
    fn a_texture_s_rows_become_columns() {
        let rows: Vec<u8> = (0..TEXTURE).map(|i| (i / 64) as u8).collect();
        let turned = columns(&rows);
        assert_eq!(&turned[..4], &[0, 1, 2, 3], "column 0 runs down the rows");
        assert_eq!(turned[64], 0, "column 1 starts at row 0 again");
    }
}
