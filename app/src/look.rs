//! How the settings look in the game (Rrecreate D309): on the game menu's stone, in the game's letters and its gold, opened by
//! a cog on the main menu and one on the game menu. All of it is read from the player's own copy of the game.

use std::collections::BTreeMap;

use arena_core::{Arena, Screen, game_file, main_menu};
use rrc_platform::menu::look::{Colours, Font, Icon, Look, Picture, Style};
use rrc_platform::mods::Now;

/// A cog as large as the icons.
const COG: [&str; 15] = [
    "......###......",
    "..#...###...#..",
    ".#############.",
    "..###########..",
    "...#########...",
    "..####...####..",
    "#####.....#####",
    "#####.....#####",
    "#####.....#####",
    "..####...####..",
    "...#########...",
    "..###########..",
    ".#############.",
    "..#...###...#..",
    "......###......",
];
/// The game's screen's width.
const WIDTH: usize = 320;
/// The game menu's gold, which its words are written in; and that a shade up and the stone's darkest.
const GOLD: [u8; 3] = [215, 159, 7];
const LIT_GOLD: [u8; 3] = [255, 184, 0];
const DARK: [u8; 3] = [10, 10, 20];
/// The shadow of the game menu's words.
const WORDS_SHADOW: [u8; 3] = [101, 77, 24];

#[derive(Default)]
pub struct Settings {
    icons: Vec<Icon>,
}

impl Look<Arena, Screen> for Settings {
    fn style(&mut self) -> Result<Style, String> {
        // The game menu's picture, the stone of a message's box, the game's colours, its pointer.
        let (menu, stone) = (Img::read("OP.IMG")?, Img::read("POPUP11.IMG")?);
        let colours: Vec<u8> = game_file("PAL.COL")?.iter().skip(8).map(|c| c >> 2).collect();
        let pointer = game_file("ARENARW.IMG")?;
        self.icons = vec![main_menu_s(), game_menu_s(&menu, &colours)];

        let plate = |x, y| menu.part((x, y), (7, 6));
        let pictures = [
            stone.part((20, 13), (197, 93)),
            menu.part((0, 74), (WIDTH, 2)),
            menu.part((WIDTH - 2, 74), (2, menu.height() - 74)),
            plate(3, 119),
            plate(55, 119),
            plate(3, 139),
            plate(54, 139),
            Picture::of(16, 16, |x, y| pointer.get(y * 16 + x).copied().filter(|&c| c != 0)),
        ];
        // The page's own colours, where none of its pictures has one.
        let mut palette = colours;
        palette.resize(768, 0);
        let mut free = (1..=u8::MAX).filter(|c| !pictures.iter().any(|p| p.pixels.contains(&Some(*c))));
        let mut colour = |of: [u8; 3]| {
            let at = free.next().ok_or("no colour is left for the settings")?;
            palette[usize::from(at) * 3..][..3].copy_from_slice(&of.map(|c| c >> 2));
            Ok::<u8, String>(at)
        };
        let colours = Colours {
            text: colour(GOLD)?,
            lit: colour([255, 226, 130])?,
            dim: colour([140, 100, 24])?,
            value: colour([238, 226, 200])?,
            shadow: colour([0, 0, 0])?,
            line: colour(GOLD)?,
            inner: colour([110, 58, 30])?,
            inside: colour(DARK)?,
            picked: colour([92, 60, 18])?,
        };
        let [ground, top, side, first, second, third, last, pointer] = pictures;
        Ok(Style {
            size: (WIDTH, 200),
            palette,
            font: font("FONT_D.DAT")?,
            title: font("FONT_A.DAT")?,
            colours,
            ground,
            top,
            side,
            plates: [first, second, third, last],
            pointer: Some(pointer),
        })
    }

    fn icons(&self, _: &Now<Arena, Screen>) -> &[Icon] {
        &self.icons
    }
}

/// A picture of the game's stored as it is: its header (its width and height at +4 and +6), then its pixels.
struct Img {
    width: usize,
    pixels: Vec<u8>,
}

impl Img {
    fn read(name: &str) -> Result<Img, String> {
        let bytes = game_file(name)?;
        let word = |at: usize| Some(usize::from(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?])));
        let of = |width: usize, height: usize| Some((width, bytes.get(12..12 + width * height)?.to_vec()));
        let read = word(4).zip(word(6)).and_then(|(width, height)| of(width, height));
        let (width, pixels) = read.ok_or_else(|| format!("{name}: shorter than its picture"))?;
        Ok(Img { width, pixels })
    }

    fn height(&self) -> usize {
        self.pixels.len() / self.width.max(1)
    }

    fn part(&self, (x, y): (usize, usize), (width, height): (usize, usize)) -> Picture {
        Picture::of(width, height, |i, j| self.pixels.get((y + j) * self.width + x + i).copied())
    }
}

/// A font of the game's: its height, each character's width from '!' on (a space is a pixel wider than that one), and
/// from 5Fh each character's rows, 16 bits each.
fn font(name: &str) -> Result<Font, String> {
    let bytes = game_file(name)?;
    let short = || format!("{name}: shorter than its letters");
    let height = usize::from(*bytes.first().ok_or_else(short)?);
    let letter = |i: usize| {
        let rows = bytes.get(0x5F + i * 2 * height..)?.get(..2 * height)?;
        let rows = rows.chunks_exact(2).map(|row| u32::from(u16::from_le_bytes([row[0], row[1]])) << 16).collect();
        Some((usize::from(*bytes.get(1 + i)?), rows))
    };
    let letters = ('!'..='~').enumerate().map(|(i, c)| Some((c, letter(i)?)));
    let letters: BTreeMap<_, (usize, Vec<u32>)> = letters.collect::<Option<_>>().ok_or_else(short)?;
    Ok(Font { height, space: letters.get(&'!').map_or(0, |(width, _)| width + 1), letters })
}

/// Whether the cog has this pixel.
fn cog((x, y): (i32, i32)) -> bool {
    let row = usize::try_from(y).ok().and_then(|y| COG.get(y));
    row.zip(usize::try_from(x).ok()).is_some_and(|(row, x)| row.as_bytes().get(x) == Some(&b'#'))
}

/// The game menu's: the cog in its words' gold, with their shadow, a pixel down and a pixel left.
fn game_menu_s(menu: &Img, palette: &[u8]) -> Icon {
    let shadow = Style::nearest(palette, WORDS_SHADOW);
    let of = |gold: [u8; 3]| {
        let gold = Style::nearest(palette, gold);
        Picture::of(16, 16, |x, y| {
            let (x, y) = (x as i32, y as i32);
            if cog((x - 1, y)) { Some(gold) } else { cog((x, y - 1)).then_some(shadow) }
        })
    };
    let at = (296, 13);
    Icon { at, picture: of(GOLD), lit: of(LIT_GOLD), over: menu.part(at, (16, 16)) }
}

/// The main menu's: the cog drawn in the picture's ink, a red stone in its middle.
fn main_menu_s() -> Icon {
    let (mut screen, mut palette) = (vec![0; WIDTH * 200], vec![0; 768]);
    main_menu(&mut screen, &mut palette);
    let of = |[ink, light, shade, red, shine, deep]: [[u8; 3]; 6]| {
        Picture::of(15, 15, |x, y| {
            let (x, y) = (x as i32, y as i32);
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(i, j)| !cog((x + i, y + j)));
            let colour = match (x - 7).pow(2) + (y - 7).pow(2) {
                _ if cog((x, y)) && edge => ink,
                _ if cog((x, y)) => [shade, light][usize::from(x + y < 15)],
                _ if (x, y) == (6, 6) => shine,
                0..=5 => [deep, red][usize::from(x + y < 15)],
                _ => return None,
            };
            Some(Style::nearest(&palette, colour))
        })
    };
    let ink = [[58, 14, 22], [122, 76, 38], [96, 54, 28], [170, 22, 24], [226, 70, 56], [96, 10, 16]];
    let lit = [[58, 14, 22], [186, 124, 62], [150, 92, 46], [232, 52, 40], [255, 170, 130], [150, 16, 22]];
    let at = (277, 27);
    let over = Picture::of(15, 15, |x, y| screen.get((at.1 + y) * WIDTH + at.0 + x).copied());
    Icon { at, picture: of(ink), lit: of(lit), over }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cog_is_whole_and_the_same_all_round() {
        for (x, y) in (0..15).flat_map(|y| (0..15).map(move |x| (x, y))) {
            assert!(cog((x, y)) == cog((14 - x, y)) && cog((x, y)) == cog((y, x)) || (x, y) != (y, x), "{x} {y}");
        }
        assert!(cog((6, 0)) && !cog((7, 7)) && !cog((-1, 7)) && !cog((7, 15)));
    }

    /// With the game's files there (`RRC_GAME`): its page is made of them, and everything said on it has room.
    #[test]
    fn the_page_is_made_of_the_game_s_files() {
        if std::env::var_os("RRC_GAME").is_none() {
            return;
        }
        let mut look = Settings::default();
        let style = look.style().unwrap();
        assert_eq!((style.font.height, style.title.height, style.font.width("a b")), (7, 11, 14));
        assert_eq!(look.icons.len(), 2);
        let abouts: Vec<_> = arena_mods::all().iter().map(|it| it.about()).collect();
        let bugs = rrc_platform::settings::bugs(<Arena as rrc_platform::Live>::QUIRKS).unwrap();
        assert_eq!(rrc_platform::menu::unfit(&style, &abouts, &bugs), Vec::<String>::new());
    }
}
