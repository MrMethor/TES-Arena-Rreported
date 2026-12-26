//! The character sheet's first page as the creation's attributes' screen draws it (`+14407`, `+12B8A`): the page
//! (`charstat.img`) and the bonus points' box (`bonus.img`), the texts (`+12721`: the name, race and class, the
//! attributes, the derived numbers, the health, fatigue, gold, experience and level), the arrows beside the
//! attribute picked (`+12C35`) and the character's figure (`+12707`): the body (the race's and gender's, which
//! `+12ECF` writes to CHARSHET.$$$ and `+12F87` reads back), the face (the n-th of the race's faces, SAVEFACE.$$$),
//! the pants and the shirt (`+13D25`).

use crate::Arena;

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The page's pictures (DS:3DE2, DS:3DFC), the arrows' (DS:3E06), the palette (DS:3DB2, `+12FD5`).
pub const PAGE: u32 = DS + 0x3DE2;
pub const BONUS: u32 = DS + 0x3DFC;
pub const ARROWS: u32 = DS + 0x3E06;
pub const PALETTE: u32 = DS + 0x3DB2;
/// The body's (a man's DS:4B90, a woman's DS:3DEF), the faces' (DS:3EFD, DS:3F09), the shirt's (DS:3E42) and the
/// pants' (DS:3E4E) names, which the code fills in.
const BODY: [u32; 2] = [DS + 0x4B90, DS + 0x3DEF];
const FACES: [u32; 2] = [DS + 0x3EFD, DS + 0x3F09];
const SHIRT: u32 = DS + 0x3E42;
const PANTS: u32 = DS + 0x3E4E;
/// The races' names on the sheet (DS:2B94, `+16EC5`'s n-th), the formats (DS:3E11 `%d/%d`; 3276:3A5C `+%u`,
/// 3276:3A60 `%d`).
const RACE_NAMES: u32 = DS + 0x2B94;
/// The record's gender (+7), its face (+6Bh), and the name (+9, DS:01AD); the gold (DS:05C2, a dword).
const GENDER: usize = 0x01AB;
const FACE: usize = 0x01A4 + 0x6B;
const NAME: usize = 0x01AD;
/// The texts' colour (DS:9288 FEh) and font (DS:102C's, `arenafnt.dat`: `+13EAA` makes it current).
pub const COLOUR: u8 = 0xFE;
pub const FONT: u32 = DS + 0x3A92;

/// The character's figure: its pictures' names, and the face's place among the faces.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Figure {
    pub body: String,
    pub faces: String,
    pub face: u8,
    pub pants: String,
    pub shirt: String,
    /// No face: a helm worn (`+13D41`).
    #[serde(default)]
    pub helmed: bool,
    /// The greaves worn, drawn between the pants and the shirt (`+13AC7`).
    #[serde(default)]
    pub greaves: Option<Piece>,
}

/// A worn piece on the figure (`+138CD`): the `n`-th picture of `<gender>equip.cif`, and a magic one's material (+10h
/// not FFh), in whose colours it is drawn (`+1393B`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Piece {
    pub file: String,
    pub n: u8,
    #[serde(default)]
    pub material: Option<u8>,
}

/// A name the program holds, with characters put in at places counted from its start, or back from its dot.
fn name_with(at: u32, from_start: &[(usize, u8)], before_dot: &[(usize, u8)]) -> String {
    let mut bytes = rrc_runtime::original::program().bytes(at, 13).to_vec();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes.truncate(end);
    for &(i, c) in from_start {
        if let Some(b) = bytes.get_mut(i) {
            *b = c;
        }
    }
    if let Some(dot) = bytes.iter().position(|&b| b == b'.') {
        for &(back, c) in before_dot {
            if let Some(b) = dot.checked_sub(back).and_then(|i| bytes.get_mut(i)) {
                *b = c;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `+07024`: a number's digit (a race's, below 10).
fn digit(n: u8) -> u8 {
    b'0' + n % 10
}

/// `+16EC5`: the n-th of the texts one after another from `at`.
fn nth_text(at: u32, n: usize) -> Vec<u8> {
    let bytes = rrc_runtime::original::program().bytes(at, 0x400);
    bytes.split(|&b| b == 0).nth(n).unwrap_or(&[]).to_vec()
}

/// `+16235`: a signed number, `+%u` from 0, else `%d`.
pub(crate) fn signed(v: i16) -> Vec<u8> {
    if v >= 0 {
        format!("+{v}").into_bytes()
    } else {
        format!("{v}").into_bytes()
    }
}

impl Arena {
    /// The figure (`+12F5A`: the body, its name's character before the dot the race; `+146EF`: the faces, the race
    /// and DS:12BA's 1 in the creation; `+13662`: the shirt's and pants' first character the gender, the shirt's
    /// second `r` for a class with 20h, else `s`).
    pub(crate) fn figure(&self) -> Figure {
        let woman = self.saved.engine_byte(GENDER) != 0;
        let race = digit(self.player.record.race);
        let gender = if woman { b'f' } else { b'm' };
        let cloth = if self.player.record.class & 0x20 != 0 {
            b'r'
        } else {
            b's'
        };
        let mut figure = Figure {
            body: name_with(BODY[usize::from(woman)], &[], &[(1, race)]),
            faces: name_with(FACES[usize::from(woman)], &[], &[(1, race), (2, b'1')]),
            face: self.saved.engine_byte(FACE),
            pants: name_with(PANTS, &[(0, gender)], &[]),
            shirt: name_with(SHIRT, &[(0, gender), (1, cloth)], &[]),
            helmed: false,
            greaves: None,
        };
        self.figure_worn(&mut figure);
        figure
    }

    /// `+12C26`: the bonus points.
    pub(crate) fn bonus_text(&self) -> crate::drawn::Drawn {
        crate::drawn::Drawn::Texts {
            font: FONT,
            colour: COLOUR,
            texts: vec![(0x5C, 0x71, self.creating.bonus.to_string().into_bytes())],
        }
    }

    /// `+12721`'s texts, each at its place: in the creation (`player_state` & 10h) the attributes as they are
    /// (0-100) and the health its most.
    pub(crate) fn page_texts(&self) -> crate::drawn::Drawn {
        crate::drawn::Drawn::Texts {
            font: FONT,
            colour: COLOUR,
            texts: self.page_texts_at(),
        }
    }

    /// `+12721` as it leaves DS:1044 (`texts_made`): its last number's text, the charisma's reaction (`+16235`).
    pub(crate) fn page_texts_made(&mut self) {
        let last = signed(crate::items::percent(self.player.record.charisma) / 5);
        self.texts_made(&last);
    }

    /// `+12759`: the name, the race, the class.
    pub(crate) fn name_texts(&self) -> Vec<(u16, u16, Vec<u8>)> {
        let r = &self.player.record;
        let name: Vec<u8> = (NAME..)
            .map(|at| self.saved.engine_byte(at))
            .take_while(|&b| b != 0)
            .take(0x40)
            .collect();
        vec![
            (0x0B, 7, name),
            (0x0B, 0x10, nth_text(RACE_NAMES, usize::from(r.race))),
            (0x0B, 0x19, nth_text(DS + 0x2A62, usize::from(r.class & 0x1F))),
        ]
    }

    fn page_texts_at(&self) -> Vec<(u16, u16, Vec<u8>)> {
        let r = &self.player.record;
        let creating = self.player.state & 0x10 != 0;
        let number = |v: u32| v.to_string().into_bytes();
        let mut texts = Vec::new();
        let gold = self.player.gold;
        texts.push((0x2D, 0x90, number(gold)));
        texts.extend(self.name_texts());
        // +12793: the attributes, 8 apart.
        for (i, &a) in r.attributes.iter().enumerate() {
            let v = if creating {
                u16::from(a)
            } else {
                crate::items::percent(i16::from(a)) as u16
            };
            texts.push((0x1A, 0x34 + 8 * i as u16, number(u32::from(v))));
        }
        // +127C6: the health, the fatigue, the spell points, the level, the experience.
        let hp = if creating { r.max_hp } else { r.hp };
        texts.push((0x2D, 0x7F, format!("{hp}/{}", r.max_hp).into_bytes()));
        let sum = u16::from(r.attributes[0]) + u16::from(r.attributes[5]);
        let most = if creating { sum } else { percent_up(sum) };
        texts.push((
            0x2D,
            0x87,
            format!("{}/{most}", percent_up(r.stamina >> 6)).into_bytes(),
        ));
        texts.push((
            0x56,
            0x3C,
            format!("{}/{}", r.magic, r.max_magic).into_bytes(),
        ));
        texts.push((0x2D, 0xA7, number(u32::from(r.level) + 1)));
        texts.push((0x2D, 0x9E, number(r.experience)));
        // +12848: the derived numbers; then four of them as percentages fifths (+1293B, +12967).
        let fifth = |v: i16| crate::items::percent(v) / 5;
        texts.push((0x91, 0x34, number(u32::from(percent_up(r.carry_most)))));
        texts.push((0x56, 0x34, signed(r.damage_bonus)));
        texts.push((0x56, 0x5C, signed(r.health_shown)));
        texts.push((0x91, 0x5C, signed(r.health_bonus)));
        texts.push((0x56, 0x44, signed(-fifth(r.magic_defence))));
        texts.push((0x91, 0x4C, signed(fifth(r.defence))));
        texts.push((0x56, 0x4C, signed(fifth(r.to_hit))));
        texts.push((0x56, 0x64, signed(fifth(r.charisma))));
        texts
    }
}

/// `+173E9`: `v` × 100 / 256, rounded up from half.
pub(crate) fn percent_up(v: u16) -> u16 {
    let p = u32::from(v) * 100;
    let q = (p / 256) as u16;
    if p % 256 >= 0x80 {
        q.wrapping_add(1)
    } else {
        q
    }
}
