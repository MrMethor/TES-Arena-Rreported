//! The level's INF as the level's load reads it (`+0EC03`), for what the logic keeps of it: the platforms'
//! heights, the flats' records (`@FLATS`: each line's options) and kinds (`*ITEM n`: the next flat's number, the
//! creatures' from 32), the walls' keywords (each the next texture's number: `*LEVELUP`, `*LEVELDOWN`, `*MENU n`,
//! `*BOXSIDE n`, `*BOXCAP n`, the chasms'), `*CEILING`'s numbers; at its end, DS:CD2E's task (`+04531`): the
//! creatures' flats marked in the map. The textures' pages, the flats' pictures, the sounds' and the texts' lists
//! are the presentation's and `texts.rs`'s, which read the same file.
//!
//! The loader walks the file as one text (`+0F1DE`: blanks before a line and `#` comments to the line's end
//! skipped; `+0F204`: to the next line): a line `@` a section by its 4th letter (`A` the flats, `U` the sounds,
//! `X` the texts, read to the next `@`; `O` the floors, `L` the walls: how their textures are turned), `*` a keyword
//! (the first of DS:E35B's ten its line begins with, else none), any other a texture's file: as many textures as
//! it has, numbered from 1 through the floors' and the walls'.

use crate::Arena;
use crate::texts::{game_file, level_inf};

/// The program's data segment's base in the image (DS:0).
const DS: u32 = 0x3BA00;
/// The platforms' heights as a level begins (DS:CC04: 56 words, copied to `box_heights`).
const BOX_HEIGHTS: u32 = DS + 0xCC04;
/// A texture: 64 by 64.
const TEXTURE: usize = 4096;
/// The expanded memory's page frame (DS:9030).
pub const PAGE_FRAME: u16 = 0xE000;
/// `wild_inf`'s place (DS:3895), which DS:CB84 names as the wilderness is made again.
const WILD_INF: u16 = 0x3895;
/// The kinds of flat `*ITEM n` names (DS:C934..C994: `level_flat_kinds` the first 14, `level_creature_flats` from
/// 32), all FFh first.
const KINDS: usize = 96;
const FLAT_KINDS: usize = 14;
const CREATURE_KINDS: usize = 32;
/// `+25EA0` looks a flat up in the first 50 creatures' flats.
const CREATURES_MARKED: usize = 50;

/// DS:E35B's keywords, in their order (a line is the first its text begins with).
#[derive(Clone, Copy)]
enum Keyword {
    Ceiling,
    DryChasm,
    WetChasm,
    LavaChasm,
    LevelUp,
    LevelDown,
    Menu,
    BoxSide,
    BoxCap,
    Top,
}

const KEYWORDS: [(&[u8], Keyword); 10] = [
    (b"CEILING", Keyword::Ceiling),
    (b"DRYCHASM", Keyword::DryChasm),
    (b"WETCHASM", Keyword::WetChasm),
    (b"LAVACHASM", Keyword::LavaChasm),
    (b"LEVELUP", Keyword::LevelUp),
    (b"LEVELDOWN", Keyword::LevelDown),
    (b"MENU", Keyword::Menu),
    (b"BOXSIDE", Keyword::BoxSide),
    (b"BOXCAP", Keyword::BoxCap),
    (b"TOP", Keyword::Top),
];

/// The INF as the loader walks it: the text and where it is.
pub struct Text<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
}

impl Text<'_> {
    fn byte(&self) -> u8 {
        self.bytes.get(self.at).copied().unwrap_or(0)
    }

    fn ended(&self) -> bool {
        self.at >= self.bytes.len()
    }

    /// `+0F1DE`: past blanks and `#` comments (to their CR); false at the text's end.
    fn skip_blanks(&mut self) -> bool {
        loop {
            if self.ended() {
                return false;
            }
            match self.byte() {
                b if b <= b' ' => self.at += 1,
                b'#' => {
                    while !self.ended() && self.byte() != b'\r' {
                        self.at += 1;
                    }
                }
                _ => return true,
            }
        }
    }

    /// `+0F204`: to the line's CR, then past blanks.
    fn next_line(&mut self) -> bool {
        while !self.ended() && self.byte() != b'\r' {
            self.at += 1;
        }
        self.skip_blanks()
    }

    /// `+0F211`: past the word (to a byte not above a blank).
    fn skip_word(&mut self) {
        while !self.ended() && self.byte() > b' ' {
            self.at += 1;
        }
    }

    /// The word here (to a byte not above a blank), not moving.
    fn word(&self) -> &[u8] {
        let rest = &self.bytes[self.at.min(self.bytes.len())..];
        &rest[..rest.iter().position(|&b| b <= b' ').unwrap_or(rest.len())]
    }

    /// `+0F21B` (`+052BA`): the number here, `-` or `+` before its digits, not moving.
    fn number(&self) -> u16 {
        let rest = &self.bytes[self.at.min(self.bytes.len())..];
        let (negative, digits) = match rest.first() {
            Some(b'-') => (true, &rest[1..]),
            Some(b'+') => (false, &rest[1..]),
            _ => (false, rest),
        };
        let n = digits
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .fold(0u16, |n, b| {
                n.wrapping_mul(10).wrapping_add(u16::from(b - b'0'))
            });
        if negative { n.wrapping_neg() } else { n }
    }

    /// `+0F06B`: the next number on the line, past what isn't a digit (there, not past it); 0 at a `#` or the line's
    /// end. `after` the byte after the one that ends it (DX), as it was without one.
    fn next_number(&mut self, after: &mut usize) -> u16 {
        loop {
            match self.byte() {
                b'#' | b'\r' => return 0,
                b'0'..=b'9' => break,
                _ if self.ended() => return 0,
                _ => self.at += 1,
            }
        }
        *after = self.at + self.word().len() + 1;
        self.number()
    }
}

impl Arena {
    /// `+00896`'s INF for the place: the wilderness's (DS:3CF8) or a town's (DS:3C98) by the climate's row and the
    /// weather (81h's 1 as 3).
    pub(crate) fn town_inf(&self) -> u16 {
        let weather = u16::from(self.town.weather & 0x7F);
        let row = self.town.climate_row;
        if self.flags.world2 & 0x200 != 0 {
            (((row >> 2) & 0xFF) * 3 + weather) * 8 + 0x3CF8
        } else {
            let kind = if self.town.weather & 0x80 != 0 && weather == 1 { 3 } else { weather };
            (kind + row) * 8 + 0x3C98
        }
    }

    /// `+0EC03`: the level's INF (its MIF's `INFO`) read.
    pub(crate) fn read_inf(&mut self) {
        // DS:CB84's name (a town's by its weather, `+00896`), else the MIF's INFO.
        let name = if self.town.inf_at == WILD_INF {
            // The wilderness made again (+21834): the INF kept as it was left (`wild_inf`, +21C8C).
            crate::to_nul(&self.wild.inf).to_vec()
        } else if self.town.inf_at != 0 {
            let at = 0x3BA00 + u32::from(self.town.inf_at);
            crate::texts::name(rrc_runtime::original::program().bytes(at, 13)).into_bytes()
        } else {
            crate::texts::info_name(self.level.mif_name(), self.level.number).into_bytes()
        };
        self.read_inf_named(name);
    }

    /// `read_inf` (+0EC03) with SI the INF's name: a load's (`+0AA4E`: DS:C2B5, the name the save kept).
    pub(crate) fn read_inf_named(&mut self, name: Vec<u8>) {
        // +0EC0B: the name through its NUL into DS:C2B5, the rest as an older name left it.
        let name = crate::to_nul(&name).to_vec();
        self.level.inf.resize(self.level.inf.len().max(13).max(name.len() + 1), 0);
        self.level.inf[..name.len()].copy_from_slice(&name);
        self.level.inf[name.len()] = 0;
        let inf = level_inf(self.level.inf_key());
        self.inf_read(&inf);
        // +23E0C (with a digital driver, DS:8F64): the entry of the sample that stays loaded (DS:45F0: its EMS context 15h
        // and its place) put by in DS:1044 while the level's are cleared.
        if self.digital_loaded {
            self.texts_first = 0x15;
        }
        // +0EF68: DS:CB84 cleared.
        self.town.inf_at = 0;
        // +23DB7, its samples for the driver: each is loaded, then +23E68 reads its far pointer and +23E6C the driver through
        // DS still the file buffer's (+23E5B), so what AIL's 85h gets isn't the sample. The driver isn't ported: the
        // port plays a sample from its file either way, and the slip changes nothing the game does (Rrecreate D163).
    }

    /// `+0EC03` on the INF's text.
    fn inf_read(&mut self, inf: &[u8]) {
        let level = &mut self.level;
        // The platforms' heights, three quarters outdoors.
        let mut heights = rrc_runtime::original::program().u16s(BOX_HEIGHTS, 56);
        if self.flags.world2 & 0x200 != 0 {
            heights
                .iter_mut()
                .for_each(|h| *h = ((u32::from(*h) * 0xC0) >> 8) as u16);
        }
        level.box_heights = heights;
        // +0EE13: the texts read into their page again, without a riddle's zeros (`+0073A`).
        level.text_zeros = Some(Vec::new());
        // DS:CB5C, the noon light, is set only by a `*CEILING` line (+0EF7A): an INF without one keeps the last
        // level's (quirk `noon_light_kept_past_its_level`); fixed, it is cleared first.
        if !rrc_runtime::keeps("noon_light_kept_past_its_level") {
            level.noon_light = 0;
        }
        // So is DS:CB64, the ceiling's texture (quirk `ceiling_texture_kept_past_its_level`).
        if !rrc_runtime::keeps("ceiling_texture_kept_past_its_level") {
            level.ceiling_texture = PAGE_FRAME;
        }
        // +0F366: the textures and flats the map uses, marked to be read again (the presentation's).
        level.flats.iter_mut().for_each(|b| *b = 0);
        level.exit_walls = vec![0xFF; 2];
        let mut kinds = vec![0xFFu8; KINDS];
        level.special_walls = vec![0xFF; 16];
        // +0EC91: the sounds' numbers none.
        level.sound_numbers = vec![0xFF; SOUND_NUMBERS];
        // The texture the next line is (DS:A86A, from 1), and the flat (DS:A86C).
        let mut texture: u8 = 1;
        let reload = self.flags.world2 & 0x400 != 0;
        // +0F366: reading again, the flats the map uses marked (DS:A2DE on); only those are loaded (`+0F25E`).
        let mut marks = reload.then(|| flats_marked(self.flags.world, self.flags.world2, level, self.map.as_deref(), self.floor.as_deref()));
        let level = &mut self.level;
        let mut text = Text { bytes: inf, at: 0 };
        let mut more = text.skip_blanks();
        while more {
            match text.byte() {
                b'@' => {
                    let section = text.bytes.get(text.at + 3).map_or(0, |b| b & 0xDF);
                    more = text.next_line();
                    match section {
                        b'A' if more => more = flats(&mut text, level, &mut kinds, marks.as_deref_mut()),
                        b'U' if more => more = sounds(&mut text, &mut level.sound_numbers),
                        b'X' if more => more = to_section(&mut text),
                        _ => {}
                    }
                }
                b'*' => {
                    text.at += 1;
                    let keyword = KEYWORDS
                        .iter()
                        .find(|(name, _)| text.bytes[text.at..].starts_with(name));
                    if let Some(&(name, keyword)) = keyword {
                        // The handler reads numbers on, even into the next line (`*CEILING` with one); the
                        // loader goes on from its own line.
                        let line = text.at + name.len();
                        text.at = line;
                        keyword_line(&mut text, level, keyword, texture);
                        text.at = line;
                    }
                    more = text.next_line();
                }
                _ => {
                    texture = texture.wrapping_add(textures(&text, reload));
                    // The rest of the line (a SET's `#` and count) a comment.
                    text.skip_word();
                    more = text.skip_blanks();
                }
            }
        }
        level.flat_kinds = kinds[..FLAT_KINDS].to_vec();
        // `gone_state` is the third (`*ITEM 2`: a corpse's flat).
        level.gone_state = kinds[2];
        level.creature_flats = kinds[CREATURE_KINDS..].to_vec();
        // The fifteenth (DS:C942, a `*` flat of kind 14): `water_flat`, the wilderness's water.
        self.water_flat = kinds[FLAT_KINDS];
        // The sixteenth (DS:C943, kind 15's first): a building's keeper, the wilderness's den (`ndent1.img`).
        self.level.keeper_flat = kinds[FLAT_KINDS + 1];
        // Kinds 16 to 31 (DS:C944..): a town's snow clears 17 to 20 and 29 (`+11EE9`).
        self.level.town_flat_kinds = kinds[FLAT_KINDS + 2..CREATURE_KINDS].to_vec();
        // +0EE6E: each text's place among them at its number (nothing reads it but a save).
        for (place, number) in crate::texts::numbers(inf).into_iter().enumerate().filter(|(_, n)| *n < 64) {
            self.saved.set_game_bytes(TEXT_NUMBERS + usize::from(number), &[place as u8]);
        }
        // DS:CD2E's task (+04531), then DS:CB84 0 (the INF read).
        self.creature_flats_marked();
    }

    /// `+25EA0`: each of the map's flats (its high byte 8xh) whose number is one of the first 50 creatures' flats,
    /// marked (the high byte's bit 1).
    pub(crate) fn creature_flats_marked(&mut self) {
        let creatures =
            &self.level.creature_flats[..CREATURES_MARKED.min(self.level.creature_flats.len())];
        let Some(map) = self.map.as_mut() else {
            return;
        };
        for cell in map.iter_mut() {
            if *cell >> 12 == 8 && creatures.contains(&(*cell as u8)) {
                *cell |= 0x200;
            }
        }
    }
}

/// A keyword's handler (DS:E35B's), `texture` the next texture's number.
fn keyword_line(text: &mut Text, level: &mut crate::Level, keyword: Keyword, texture: u8) {
    let set = |list: &mut Vec<u8>, i: usize| {
        if let Some(b) = list.get_mut(i) {
            *b = texture;
        }
    };
    let mut after = text.at;
    match keyword {
        // +0EF7A: the walls' height (above 20h, else 100), the platforms' heights in 256ths (from 20h), the light
        // noon's and no ceiling drawn (a third number not 0, unless the second ended the line); the next texture the
        // ceiling's (DS:A868, its place in its page). Each number from the byte after the one that ended the one before.
        Keyword::Ceiling => {
            let place = usize::from(texture.wrapping_sub(1)) % crate::textures::PER_PAGE;
            level.ceiling_texture = PAGE_FRAME + ((place * TEXTURE) >> 4) as u16;
            let height = text.next_number(&mut after);
            level.wall_height = if height <= 0x20 { 100 } else { height };
            text.at = after;
            let scale = text.next_number(&mut after);
            if scale >= 0x20 {
                level
                    .box_heights
                    .iter_mut()
                    .for_each(|h| *h = ((u32::from(*h) * u32::from(scale)) >> 8) as u16);
            }
            text.at = after;
            level.noon_light = 0;
            if text.byte() != b'\n' && text.next_number(&mut after) != 0 {
                level.noon_light = 1;
            }
        }
        Keyword::DryChasm => set(&mut level.chasm_walls, 0),
        Keyword::WetChasm => set(&mut level.chasm_walls, 1),
        Keyword::LavaChasm => set(&mut level.chasm_walls, 2),
        Keyword::LevelUp => set(&mut level.exit_walls, 0),
        Keyword::LevelDown => set(&mut level.exit_walls, 1),
        Keyword::Menu => {
            let n = usize::from(text.next_number(&mut after) & 0xF);
            set(&mut level.special_walls, n);
        }
        Keyword::BoxSide => {
            let n = usize::from(text.next_number(&mut after) & 0xF);
            set(&mut level.box_sides, n);
        }
        Keyword::BoxCap => {
            let n = usize::from(text.next_number(&mut after) & 0xF);
            set(&mut level.box_caps, n);
        }
        // +0F021: `top_texture` (DS:CD06) the number's low byte, signed (`cbw`); the texture DS:A86A marked used
        // (DS:A29D's, as the other keywords' textures: `textures`).
        Keyword::Top => level.top_texture = text.next_number(&mut after) as u8 as i8 as i16 as u16,
    }
}

/// `+0F0BC`: how many textures a texture's line is. Reading the level again (`world_flags2` & 400h), an IMG's
/// one and a SET's the digit after its `#`, unless one the map uses is among them (`+0F366`'s marks), read again
/// as the file has them; else the file's 4 KB reads (a short last one too). A well-formed INF's numbers are its
/// files', so the port counts the file's but for a SET's number reading again.
fn textures(text: &Text, reload: bool) -> u8 {
    let name = crate::texts::name(text.word());
    let set = !name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.as_bytes().first().map(|b| b & 0xDF) == Some(b'I'));
    if reload && set {
        let line = &text.bytes[text.at..];
        let end = line.iter().position(|&b| b == b'\r').unwrap_or(line.len());
        if let Some(hash) = line[..end].iter().position(|&b| b == b'#') {
            return line.get(hash + 1).map_or(0, |d| d.wrapping_sub(b'0'));
        }
    }
    if reload {
        return 1;
    }
    game_file(&name).map_or(0, |bytes| bytes.len().div_ceil(TEXTURE) as u8)
}

/// The `@FLATS` section (`+0ED0D`), to the next `@`: a `*` line's number (`*ITEM n`) the next flat's kind; any other
/// a flat (`+0F22D`): its record (`flat_base` on, 5 bytes: the first four 0) from its options (a letter, `:`, a
/// number: `Y` +0, `H` +1, `N` +2, `F` +3, any other +4). False at the text's end.
fn flats(text: &mut Text, level: &mut crate::Level, kinds: &mut [u8], mut marks: Option<&mut [u8]>) -> bool {
    let mut flat: u8 = 0;
    loop {
        match text.byte() {
            b'@' => return true,
            b'*' => {
                text.skip_word();
                text.skip_blanks();
                let n = usize::from(text.number());
                if let Some(k) = kinds.get_mut(n) {
                    *k = flat;
                }
                // +0ED35: a kind's flat is loaded whether the map uses it or not; with kind 14, the next too (+0ED3E).
                if let Some(m) = &mut marks {
                    let last = usize::from(flat) + usize::from(n == 0xE);
                    if let Some(m) = m.get_mut(usize::from(flat)..=last) {
                        m.iter_mut().for_each(|m| *m = m.wrapping_add(1));
                    }
                }
                if !text.next_line() {
                    return false;
                }
            }
            _ => {
                let record = 5 * (usize::from(flat) + usize::from(level.flat_base));
                if let Some(r) = level.flats.get_mut(record..record + 4) {
                    r.fill(0);
                }
                // A `-` before the name (not reading again): the name after it (the presentation's). Reading again,
                // a flat not marked gets one (`+0F25E`), and a `-` stays: `+0BED8` loads neither (`+0BEE7`), its
                // `flat_frames` left as it was. A loaded one's frames go there, by `DS:CCC0` (every flat counted).
                let word = text.word();
                let dashed = word.first() == Some(&b'-');
                let loaded = match &marks {
                    Some(m) => m.get(usize::from(flat)).is_some_and(|&b| b != 0) && !dashed,
                    None => true,
                };
                if loaded {
                    let name = crate::texts::name(if dashed { &word[1..] } else { word });
                    let at = usize::from(flat).wrapping_add(usize::from(level.flat_base)) & 0xFF;
                    if !level.flat_loaded(at, &name) {
                        crate::unported("a flat past flat_frames' 158 (+0BF7D writes on into DS:CB35)");
                    }
                }
                text.skip_word();
                flat = flat.wrapping_add(1);
                loop {
                    match text.byte() {
                        b'\r' => break,
                        _ if text.ended() => break,
                        b if b <= b' ' => text.at += 1,
                        letter => {
                            text.at += 2;
                            let value = text.number() as u8;
                            let at = match letter & 0xDF {
                                b'Y' => 0,
                                b'H' => 1,
                                b'N' => 2,
                                b'F' => 3,
                                _ => 4,
                            };
                            if let Some(b) = level.flats.get_mut(record + at) {
                                *b = value;
                            }
                            text.skip_word();
                        }
                    }
                }
                if !text.next_line() {
                    return false;
                }
            }
        }
    }
}

/// `+0F366`'s flats (DS:A2DE on, 1C0h of them): in the wilderness (`world_flags2` & 200h) all; else the first two, in a
/// town (`world_flags` & 4) 1Dh and 1Eh too, then the map's (`+0F3CF` over the level's width and depth): a floor
/// cell's low byte less 1 where it isn't 0 (`+0F3F2`), a wall cell of kind 8 (its high bit, its top nibble 8) its low
/// byte (`+0F41F`).
fn flats_marked(world: u16, world2: u16, level: &crate::Level, map: Option<&[u16]>, floor: Option<&[u16]>) -> Vec<u8> {
    const MARKS: usize = 0x1C0;
    if world2 & 0x200 != 0 {
        return vec![1; MARKS];
    }
    let mut marks = vec![0u8; MARKS];
    marks[0] = 1;
    marks[1] = 1;
    if world & 4 != 0 {
        marks[0x1D] = 1;
        marks[0x1E] = 1;
    }
    let (width, depth) = (usize::from(crate::header_word(level, 21)), usize::from(crate::header_word(level, 23)));
    for row in 0..depth {
        for column in 0..width {
            let at = row * 0x80 + column;
            if let Some(&cell) = floor.and_then(|f| f.get(at))
                && cell as u8 != 0
            {
                marks[usize::from((cell as u8).wrapping_sub(1))] = 1;
            }
            if let Some(&cell) = map.and_then(|m| m.get(at))
                && cell >> 12 == 8
            {
                marks[usize::from(cell as u8)] = 1;
            }
        }
    }
    marks
}

/// The `@SOUND` and `@TEXT` sections, to the next `@` (the presentation's and `texts.rs`'s). False at the text's
/// end.
/// DS:C8A7: each text's place by its number.
const TEXT_NUMBERS: usize = 0xC8A7;

/// `inf_sound_numbers`' size (DS:C867, `+0EC91`'s 16 dwords).
const SOUND_NUMBERS: usize = 64;

/// `+0EDAD`, `@SOUND`: each line a VOC's name (into DS:929E, the list `+23DB7` loads) and its number (`+0F2EA`); the
/// number's entry of `inf_sound_numbers` is the line's place among them (DS:A86C less one), a line without a number
/// 0's. To the next section (`@`) or the text's end.
fn sounds(text: &mut Text, numbers: &mut Vec<u8>) -> bool {
    let mut count: u8 = 0;
    loop {
        if text.ended() {
            return false;
        }
        match text.byte() {
            b'@' => return true,
            b'\r' => text.at += 2,
            b'#' => {
                if !text.next_line() {
                    return false;
                }
            }
            _ => {
                text.skip_word();
                count = count.wrapping_add(1);
                let mut number = 0u8;
                while !text.ended() && text.byte() != b'\r' {
                    if text.byte() > b' ' {
                        number = text.number() as u8;
                        break;
                    }
                    text.at += 1;
                }
                let more = text.next_line();
                match numbers.get_mut(usize::from(number)) {
                    Some(n) => *n = count.wrapping_sub(1),
                    None => crate::unported(&format!(
                        "an @SOUND number past inf_sound_numbers' 64 ({number}): the original writes on (ACD.EXE+0EDF1)"
                    )),
                }
                if !more {
                    return false;
                }
            }
        }
    }
}

fn to_section(text: &mut Text) -> bool {
    loop {
        if text.ended() {
            return false;
        }
        if text.byte() == b'@' {
            return true;
        }
        if !text.next_line() {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `+050B9` on a made-up map (no session opens a house's door to go in): the keeper's flat and the people's
    /// (`*ITEM 83` to `90`) taken out of the map, other flats and walls kept.
    #[test]
    fn a_house_opened_to_enter_it_has_no_people() {
        let mut arena = Arena::default();
        arena.level.keeper_flat = 0x21;
        arena.level.creature_flats = vec![0xFF; 64];
        arena.level.creature_flats[51] = 0x30;
        arena.level.creature_flats[58] = 0x31;
        arena.level.creature_flats[59] = 0x32;
        let mut map = vec![0u16; 0x4000];
        map[100] = 0x8021;
        map[101] = 0x8030;
        map[102] = 0x8031;
        map[103] = 0x8032;
        map[104] = 0x0021;
        arena.map = Some(map);
        arena.house_emptied();
        let map = arena.map.as_ref().unwrap();
        assert_eq!(map[100..105], [0, 0, 0, 0x8032, 0x0021], "the keeper, *ITEM 83 and 90 out; 91 and a wall kept");
    }

    /// A level as the INF finds it: the lists' sizes as the original's.
    fn arena() -> Arena {
        let mut arena = Arena::default();
        let level = &mut arena.level;
        level.flats = vec![0x55; 790];
        level.box_caps = vec![0; 16];
        level.box_sides = vec![0; 16];
        level.chasm_walls = vec![0; 3];
        level.flat_base = 2;
        arena.flags.world2 = 0x400;
        arena
    }

    /// An INF's text: its lines, each ended by CR LF.
    fn inf(lines: &[&str]) -> Vec<u8> {
        lines
            .iter()
            .flat_map(|l| [l.as_bytes(), b"\r\n"].concat())
            .collect()
    }

    #[test]
    fn the_walls_keywords_take_the_next_texture() {
        let mut arena = arena();
        arena.inf_read(&inf(&[
            "@FLOORS",
            "*BOXCAP 0",
            "floora.set\t#4",
            "# a comment",
            "@WALLS",
            "*DOOR 0",
            "door.img",
            "*LEVELDOWN",
            "ssd.img",
            "*LEVELUP",
            "gate.img",
            "*MENU 3",
            "*BOXSIDE 1",
            "  walla.set\t#5",
            "*WETCHASM",
            "swater.img",
        ]));
        let level = &arena.level;
        assert_eq!(level.box_caps[0], 1, "the floors' first texture");
        // floora's 4 (1-4), door 5, ssd 6, gate 7, walla's 5 (8-12), swater 13.
        assert_eq!(level.exit_walls, [7, 6], "*LEVELUP's, *LEVELDOWN's");
        assert_eq!(level.special_walls[3], 8);
        assert_eq!(level.box_sides[1], 8);
        assert_eq!(level.chasm_walls, [0, 13, 0]);
        let unset = level.special_walls.iter().filter(|&&w| w == 0xFF).count();
        assert_eq!(unset, 15);
    }

    #[test]
    fn a_flat_s_record_is_its_options_and_an_item_the_next_flat() {
        let mut arena = arena();
        arena.inf_read(&inf(&[
            "@FLATS NOSHOW",
            "bagage1.img\tF:1",
            "brazier.dfa\tS:4",
            "*ITEM 2",
            "deadbody.img",
            "roots1.img\tY:-35 H:7",
            "*ITEM 33",
            "goblin.dfa",
            "@SOUND",
            "bash.voc 27",
            "@TEXT",
            "*TEXT 0",
            "A text.",
        ]));
        let level = &arena.level;
        let record = |flat: usize| &level.flats[5 * (2 + flat)..5 * (3 + flat)];
        assert_eq!(record(0), [0, 0, 0, 1, 0], "F");
        assert_eq!(record(1), [0, 0, 0, 0, 4], "S, any other letter, the fifth");
        assert_eq!(record(3), [(-35i8) as u8, 7, 0, 0, 0]);
        assert_eq!(
            &level.flats[..10],
            [0; 10],
            "all the records cleared, the start-up's too"
        );
        assert_eq!(level.flat_kinds[2], 2, "the corpse's flat");
        assert_eq!(level.gone_state, 2);
        assert_eq!(level.creature_flats[1], 4, "*ITEM 33, the goblin");
        assert_eq!(level.flat_kinds.iter().filter(|&&k| k == 0xFF).count(), 13);
    }

    #[test]
    fn the_ceiling_sets_the_walls_height_and_the_light() {
        let mut arena = arena();
        arena.inf_read(&inf(&["@WALLS", "*CEILING 120, 128, 1", "wall.img"]));
        let defaults = rrc_runtime::original::program().u16s(BOX_HEIGHTS, 56);
        let level = &arena.level;
        assert_eq!(level.wall_height, 120);
        assert_eq!(
            level.box_heights[1],
            defaults[1] / 2,
            "the heights in 256ths"
        );
        assert_eq!(level.noon_light, 1);
        arena.inf_read(&inf(&["@WALLS", "*CEILING 16"]));
        let level = &arena.level;
        assert_eq!(
            (level.wall_height, level.noon_light),
            (100, 0),
            "at most 20h: 100"
        );
    }

    #[test]
    fn a_level_without_a_ceiling_line_keeps_the_last_s_texture() {
        let mut arena = arena();
        arena.level.ceiling_texture = PAGE_FRAME;
        arena.inf_read(&inf(&["@WALLS", "a.img", "b.img", "*CEILING", "c.img"]));
        assert_eq!(arena.level.ceiling_texture, 0xE200, "the third's");
        arena.inf_read(&inf(&["@WALLS", "a.img"]));
        assert_eq!(arena.level.ceiling_texture, 0xE200);
    }
}
