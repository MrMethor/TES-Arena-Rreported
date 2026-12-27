//! What the pass draws over the 3D view into the off-screen buffer before `+0A7B4` copies it out (M6): the
//! game menu (the hotkeys' `game_menu`), the compass (command_keys' `+04D7C`) and the pointer (+04C8B).

use crate::texts::game_file;
use crate::view::{Clip, WIDTH};

/// The compass's pictures (DS:4376, DS:436A), which +22B31 reads whole (+0742C, not decoded): the slider,
/// headerless, 7 rows of 289; the frame, an IMG with its place (x, y, width, height) in its header and its
/// pixels stored after it.
const SLIDER: &str = "slider.img";
const FRAME: &str = "compass.img";
const SLIDER_ROW: usize = 289;
/// Where the slider's strip goes in the buffer (+04D94: DI = 950h), and its size.
const STRIP: (usize, usize) = (144, 7);
const STRIP_SIZE: (usize, usize) = (32, 7);

/// The compass's pictures, read once.
#[derive(Clone, Default)]
pub struct Compass {
    pub slider: Vec<u8>,
    pub frame: Vec<u8>,
}

impl Compass {
    pub fn load() -> Compass {
        let read = |name: &str| game_file(name).unwrap_or_else(|e| panic!("the compass: {e}"));
        Compass {
            slider: read(SLIDER),
            frame: read(FRAME),
        }
    }

    /// `+04D7C`: with `player_state` & 2000h, unless the level is peaceful, the slider's 32 columns from
    /// (angle + E0h) & 1FFh, halved, then the frame over it (`+05B08`: its colour 0 left out).
    pub fn draw(&self, buffer: &mut [u8], angle: u16, state: u16, peaceful: u8) {
        if state & 0x2000 == 0 || peaceful != 0 {
            return;
        }
        let from = usize::from((angle.wrapping_add(0xE0) & 0x1FF) >> 1);
        for row in 0..STRIP_SIZE.1 {
            let src = from + row * SLIDER_ROW;
            let dst = (STRIP.1 + row) * WIDTH + STRIP.0;
            if let (Some(s), Some(d)) = (
                self.slider.get(src..src + STRIP_SIZE.0),
                buffer.get_mut(dst..dst + STRIP_SIZE.0),
            ) {
                d.copy_from_slice(s);
            }
        }
        blit(buffer, &self.frame);
    }
}

/// `+28E12`, at `input_frame`'s end: what a place spell's clicks left say (`view_click_modes`' first word, else its
/// second), its format by the word's sign: "Create walls : %d" (DS:7A7E), "Destroy walls : %d" (DS:7A90), "Create
/// floors : %d" (DS:7AA3), "Destroy floors : %d" (DS:7AB6). It's formatted into DS:1044, which nothing maps; the
/// program draws it in DS:102C's font at (BEh, 2) in 70h, then at (BDh, 2) in 9Fh. None when both are 0.
pub fn place_clicks(modes: [u16; 2]) -> Option<Vec<u8>> {
    let (count, formats) = match modes {
        [0, 0] => return None,
        [0, floors] => (floors as i16, (0x7AA3, 0x7AB6)),
        [walls, _] => (walls as i16, (0x7A7E, 0x7A90)),
    };
    let at = if count < 0 { formats.1 } else { formats.0 };
    let bytes = rrc_runtime::original::program().bytes(0x3BA00 + at, 24);
    let format = &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())];
    // The format ends in "%d", and a word's negative is its own at 8000h, which %d shows as it is.
    let shown = format.strip_suffix(b"%d").unwrap_or(format);
    let mut text = shown.to_vec();
    text.extend(count.wrapping_abs().to_string().bytes());
    Some(text)
}

/// The keys' pictures (DS:4361, `keys.cif`, which +22B31 reads whole: not decoded): twelve, each a 12-byte
/// header (+4 its width, +6 its height, +0Ah its pixels' size) and its pixels, stored.
#[derive(Clone, Default)]
pub struct KeyPictures {
    pub pictures: Vec<u8>,
}

impl KeyPictures {
    pub fn load() -> KeyPictures {
        KeyPictures {
            pictures: game_file("keys.cif").unwrap_or_else(|e| panic!("the keys: {e}")),
        }
    }

    /// `+04D2F`: each key carried (`player_keys`' 12, C5h an empty slot), picture (key - 1) % 12, at (8, 16)
    /// and each next one 10 rows down (`+05B08`, its colour 0 left out).
    pub fn draw(&self, buffer: &mut [u8], keys: &[u8]) {
        let img = &self.pictures;
        let mut y = 16;
        for &key in keys.iter().take(12) {
            if key == 0xC5 {
                continue;
            }
            if key == 0 {
                // AX = FFFFh: the division by 12 overflows.
                crate::unported("key 0's picture (+04D46: #DE)");
                continue;
            }
            let mut at = 0;
            for _ in 0..(key - 1) % 12 {
                at += word(img, at + 0x0A) + 0x0C;
            }
            put(
                buffer,
                img.get(at + 0x0C..).unwrap_or(&[]),
                (8, y),
                (word(img, at + 4), word(img, at + 6)),
            );
            y += 10;
        }
    }
}

/// The pointer drawn on the screen itself (over the bar): its picture (DS:3AEA, `arenarw.img`, 16 x 16 read
/// whole, its hot spot 0: +21FC3), whether it is over the bar (DS:79A9) and drawn (`pointer_drawn` bit 0),
/// its place and size (`screen_pointer`), and the screen under it (`pointer_under`, rows of its width).
#[derive(Clone, Default)]
pub struct ScreenPointer {
    pub picture: Vec<u8>,
    pub on_bar: bool,
    pub drawn: bool,
    pub at: (usize, usize),
    pub size: (usize, usize),
    pub under: Vec<u8>,
    /// Drawn into the buffer (a screen's poll, `+077EC`, which the buffer's copy shows), not on the screen.
    pub in_buffer: bool,
}

/// Its picture's name in the program.
const SCREEN_POINTER: u32 = 0x3F4EA;
/// Its picture's side.
const POINTER_SIDE: usize = 16;

impl ScreenPointer {
    /// From a transplant (D110): `screen_pointer`'s place (+0, +2) and size (+12h, +14h), the screen under it,
    /// and the two flags.
    pub fn given(&mut self, place: &[u8], under: Vec<u8>, drawn: bool, on_bar: bool) {
        (self.at, self.size) = (
            (word(place, 0), word(place, 2)),
            (word(place, 0x12), word(place, 0x14)),
        );
        (self.under, self.drawn, self.on_bar) = (under, drawn, on_bar);
    }

    /// The screen it was drawn on copied over from the buffer, which doesn't hold it: nothing under it to put back.
    pub fn copied_over(&mut self) {
        if !self.in_buffer {
            self.drawn = false;
        }
    }

    /// `+05422` where it was drawn: the buffer or the screen.
    pub fn take_off_from(&mut self, buffer: &mut [u8], screen: &mut [u8]) {
        if self.in_buffer {
            self.take_off(buffer);
        } else {
            self.take_off(screen);
        }
    }

    /// Drawn at the mouse where the drawing goes: the screen (the world's bar), or the buffer (a screen's poll,
    /// `+077EC`: `+077F0` takes it off, `+05458` draws it, what is under it kept), taken off first where it was.
    pub fn put_on(&mut self, buffer: &mut [u8], screen: &mut [u8], (x, y): (u16, u16), in_buffer: bool) {
        self.take_off_from(buffer, screen);
        self.in_buffer = in_buffer;
        self.put(if in_buffer { buffer } else { screen }, x, y);
    }

    /// `+05422`: if it is drawn, the screen under it put back (`+059B5`).
    pub fn take_off(&mut self, screen: &mut [u8]) {
        if !self.drawn {
            return;
        }
        self.drawn = false;
        let (w, h) = self.size;
        for row in 0..h {
            let to = (self.at.1 + row) * WIDTH + self.at.0;
            if let (Some(s), Some(d)) = (
                self.under.get(row * w..row * w + w),
                screen.get_mut(to..to + w),
            ) {
                d.copy_from_slice(s);
            }
        }
    }

    /// The mouse zones with the mouse on the bar (+28693, the screen the drawing's): `+077F0` takes it off,
    /// then `+05458` draws it at the mouse (`+054AB`: 16 x 16, cut at the screen's right from 130h and bottom
    /// from B8h), the screen under it kept first (`+08F2A`), colour 0 left out (`+05B08`).
    pub fn put(&mut self, screen: &mut [u8], x: u16, y: u16) {
        self.on_bar = true;
        self.take_off(screen);
        if self.picture.is_empty() {
            self.picture = named(SCREEN_POINTER);
        }
        self.drawn = true;
        let (x, y) = (usize::from(x), usize::from(y));
        let w = if x >= 0x130 {
            0x140usize.saturating_sub(x)
        } else {
            POINTER_SIDE
        };
        let h = if y >= 0xB8 {
            0xC8usize.saturating_sub(y)
        } else {
            POINTER_SIDE
        };
        (self.at, self.size) = ((x, y), (w, h));
        self.under = (0..h)
            .flat_map(|row| {
                let from = (y + row) * WIDTH + x;
                screen.get(from..from + w).unwrap_or(&[]).to_vec()
            })
            .collect();
        let picture: Vec<u8> = (0..h)
            .flat_map(|row| {
                self.picture
                    .get(row * POINTER_SIDE..row * POINTER_SIDE + w)
                    .unwrap_or(&[])
                    .to_vec()
            })
            .collect();
        put(screen, &picture, (x, y), (w, h));
    }

    /// `+05458` drawing it at (x, y) into `surface` (16 x 16, cut at the right from 130h and the bottom from B8h,
    /// colour 0 left out) where `+0541E` takes it off again before anything else draws there: what is under it
    /// isn't kept.
    pub fn draw_on(&mut self, surface: &mut [u8], x: u16, y: u16) {
        if self.picture.is_empty() {
            self.picture = named(SCREEN_POINTER);
        }
        let (x, y) = (usize::from(x), usize::from(y));
        let w = if x >= 0x130 {
            0x140usize.saturating_sub(x)
        } else {
            POINTER_SIDE
        };
        let h = if y >= 0xB8 {
            0xC8usize.saturating_sub(y)
        } else {
            POINTER_SIDE
        };
        let picture: Vec<u8> = (0..h)
            .flat_map(|row| {
                self.picture
                    .get(row * POINTER_SIDE..row * POINTER_SIDE + w)
                    .unwrap_or(&[])
                    .to_vec()
            })
            .collect();
        put(surface, &picture, (x, y), (w, h));
    }

    /// `pointer_drawn` & FFFEh with the screen under it left (`+266E8`): the screen is drawn again after.
    pub fn forget(&mut self) {
        self.drawn = false;
    }

    /// The mouse zones with the mouse in the view (+285E9): if it was over the bar, taken off (`+0541E`).
    pub fn leave_bar(&mut self, buffer: &mut [u8], screen: &mut [u8]) {
        if std::mem::take(&mut self.on_bar) {
            self.take_off_from(buffer, screen);
        }
    }
}

/// The weapons' pictures' names (DS:674E, by `weapon_type`: `+03C4C` reads the one readied whole into EMS page
/// DS:C8F4).
const WEAPON_FILES: u32 = 0x4214E;

/// The file of weapon kind `kind`'s pictures at frame `frame` (a bow's, kind 6, `arrowhlf.cfa`). None past the hands
/// (`+03C11` for kind 10, spell.img, and
/// above: picture `weapon_frame` of what the weapon's page holds, no frame taken off). With kind FFh at frame 1Eh, as
/// every session reaches it (one pass each), that writes nothing (a-26's tick 30: the view's buffer watched whole,
/// `+0582C` in none of its writes): nothing drawn.
pub fn weapon_file(kind: u8, frame: u16) -> Option<String> {
    if kind > 9 {
        if (kind, frame) != (0xFF, 0x1E) {
            crate::unported("a weapon's picture past the hands (+03C11: spell.img, or the page's picture at the frame)");
        }
        return None;
    }
    let list = rrc_runtime::original::program().bytes(WEAPON_FILES, 160);
    list.split(|&b| b == 0)
        .nth(usize::from(kind))
        .map(|n| String::from_utf8_lossy(n).into_owned())
}

/// `+03B8E` (not a bow): the weapon's picture of frame `frame` (for kinds 7 to 9 from 1Eh on, 14h less),
/// its entry in the file (`+03C94`: each a 12-byte header, x, y, width, height, flags, length, and its
/// data), drawn by `+0582C`: with flags 2 by rows (`+05B9A`).
pub fn weapon(buffer: &mut [u8], cif: &[u8], kind: u8, frame: u16) {
    let mut picture = frame;
    if (7..=9).contains(&kind) && frame >= 0x1E {
        picture -= 0x14;
    }
    let mut at = 0;
    for _ in 0..picture {
        at += word(cif, at + 0x0A) + 0x0C;
    }
    let flags = word(cif, at + 8);
    if flags & 0x0F != 2 {
        crate::unported("a weapon's picture not coded by rows (+0582C)");
        return;
    }
    rows(
        buffer,
        cif.get(at + 0x0C..).unwrap_or(&[]),
        (word(cif, at), word(cif, at + 2)),
        (word(cif, at + 4), word(cif, at + 6)),
    );
}

/// `+2A718`: a spell's hands: frame `frame` of the CFA, at its own place (+6, +8) and mirrored at x 9Fh.
pub fn spell_hand(buffer: &mut [u8], picture: &[u8], frame: u8) {
    let x = picture.get(6..8).map_or(0, |w| u16::from_le_bytes([w[0], w[1]]));
    hand_drawn(buffer, picture, frame, &[(x as i16, false), (0x9F, true)]);
}

/// `+03BA6`, a bow's picture (`arrowhlf.cfa`, the weapon's page): its first frame unpacked (`+05B65`) and drawn as a
/// spell's hand is (`+078A8`), at its own place alone.
pub fn bow(buffer: &mut [u8], picture: &[u8]) {
    let x = picture.get(6..8).map_or(0, |w| u16::from_le_bytes([w[0], w[1]]));
    hand_drawn(buffer, picture, 0, &[(x as i16, false)]);
}

/// A CFA's frame unpacked (`+05B65`: its width (+4) by its height (+2)) and drawn by `+078A8` at each of `places` (x,
/// mirrored) and its y (+8), unscaled, its colour 0 left out, through its colours (+4Ch) when fewer than 8 bits.
fn hand_drawn(buffer: &mut [u8], picture: &[u8], frame: u8, places: &[(i16, bool)]) {
    let at = |i: usize| {
        picture
            .get(i..i + 2)
            .map_or(0, |w| u16::from_le_bytes([w[0], w[1]]))
    };
    let (width, height) = (at(0), at(2));
    let data = usize::from(at(0x0C + 2 * usize::from(frame)));
    let pixels = crate::view::unpack(
        picture.get(data..).unwrap_or(&[]),
        at(4).wrapping_mul(height),
    );
    let bits = picture.get(0x0A).copied().unwrap_or(8);
    let colours = picture
        .get(0x4C..0x4C + (1usize << bits.min(8)))
        .unwrap_or(&[]);
    let table = (bits != 8).then_some(colours);
    let clip = crate::view::Clip {
        left: 0,
        top: 0,
        right: 319,
        bottom: 199,
    };
    let on = (width as i16, height as i16);
    for &(x, mirrored) in places {
        crate::view::sprite(
            buffer,
            &pixels,
            (width, height),
            (x, at(8) as i16),
            on,
            &clip,
            true,
            mirrored,
            table,
            bits,
        );
    }
}

/// `+05B9A`: a picture coded by rows at (x, y) in the buffer, unclipped: each of its `height` rows runs to its
/// `width` in counted runs (`rrc_runtime::codecs::rle`), 0 left out. A run past a row's end would go on
/// (+05BF4); none of the game's 277 pictures coded by rows has one, so its rows decode as one picture.
fn rows(buffer: &mut [u8], data: &[u8], (x, y): (usize, usize), (width, height): (usize, usize)) {
    let mut pixels = rrc_runtime::codecs::rle(data, width * height);
    pixels.resize(width * height, 0);
    for (row, texels) in pixels.chunks(width.max(1)).enumerate() {
        let to = (y + row) * WIDTH + x;
        for (p, &texel) in buffer
            .iter_mut()
            .skip(to)
            .zip(texels)
            .filter(|(_, t)| **t != 0)
        {
            *p = texel;
        }
    }
}

/// A word of `bytes`, 0 past their end.
fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([
        bytes.get(at).copied().unwrap_or(0),
        bytes.get(at + 1).copied().unwrap_or(0),
    ]))
}

/// `+05B08`: an IMG's stored pixels at its header's place.
fn blit(buffer: &mut [u8], img: &[u8]) {
    put(
        buffer,
        img.get(12..).unwrap_or(&[]),
        (word(img, 0), word(img, 2)),
        (word(img, 4), word(img, 6)),
    );
}

/// `+05B08`'s drawing: `pixels`, rows of `width`, at (x, y), their colour 0 left out.
fn put(buffer: &mut [u8], pixels: &[u8], (x, y): (usize, usize), (width, height): (usize, usize)) {
    for row in 0..height {
        for column in 0..width {
            let texel = pixels.get(row * width + column).copied().unwrap_or(0);
            if texel != 0 {
                if let Some(p) = buffer.get_mut((y + row) * WIDTH + x + column) {
                    *p = texel;
                }
            }
        }
    }
}

/// The game menu's picture (DS:5B49, `op.img`, which `game_menu` reads whole, +25447): an IMG, stored.
const MENU: u32 = 0x41549;
/// Its font (DS:102C's, which `game_menu` makes the current one: the third the start-up loads, +21F5F, DS:3A92
/// `arenafnt.dat`).
pub const MENU_FONT: u32 = 0x3F492;
/// The volumes' boxes (x0, y0, x1, y1): the sound's (DS:5C9A), the music's (DS:5C92).
const SOUND_BOX: u32 = 0x4169A;
const MUSIC_BOX: u32 = 0x41692;
/// The boxes' and the bar's background and their figures' colours (+25C3B, +25C4E).
const BOX: u8 = 0x70;
const FIGURES: u8 = 0xA5;

/// A file the program names (NUL-ended, at `at` in its image), read whole.
fn named(at: u32) -> Vec<u8> {
    let name = crate::texts::name(rrc_runtime::original::program().bytes(at, 13));
    game_file(&name).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A font (`+066F6`, `+09E0A`): its height, then each character's width from 21h ('!', its index 1; a
/// space is '!''s and 1 more), then from 5Fh each character's rows, a 16-bit word each, its leftmost pixel
/// the top bit.
#[derive(Clone)]
pub struct Font {
    pub bytes: Vec<u8>,
}

impl Font {
    /// A font made of its bytes, for tests.
    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Font {
        Font { bytes }
    }

    /// The font the program names at `at` (NUL-ended, in its image), read whole: as the start-up loads each
    /// (+21F46 on: DS:3A7C into DS:1026, DS:3A87 into DS:1028, DS:3A92 into DS:102C...).
    pub fn named(at: u32) -> Font {
        Font { bytes: named(at) }
    }

    pub fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(0)
    }

    /// `+05368`: a text centred on x (its width halved before it).
    pub fn centred(&self, buffer: &mut [u8], text: &[u8], x: u16, y: u16, colour: u8) {
        let x = x.wrapping_sub(self.width(text) >> 1);
        self.draw(buffer, text, x, y, colour);
    }

    /// `+09370` (`+09374`): a text ending at x (its width before it).
    pub fn right(&self, buffer: &mut [u8], text: &[u8], x: u16, y: u16, colour: u8) {
        self.draw(buffer, text, x.wrapping_sub(self.width(text)), y, colour);
    }

    /// `+066F6`: a text's width (characters below a space or from 80h count nothing), to its first 0 (a colour code's
    /// 0 too: Edit Effects' Add, its colours 0 with no slot free, is measured as none and drawn from its box's middle).
    pub fn width(&self, text: &[u8]) -> u16 {
        text.iter()
            .take_while(|&&c| c != 0)
            .map(|&c| match c {
                b' ' => u16::from(self.byte(1)) + 1,
                0x21..=0x7F => u16::from(self.byte(usize::from(c - 0x20))),
                _ => 0,
            })
            .sum()
    }

    /// `+09E0A`: a text at (x, y) in the buffer in `colour`, each character's set bits; a byte below a space or
    /// from A0h (below 0 less 20h, signed) skipped.
    pub fn draw(&self, buffer: &mut [u8], text: &[u8], x: u16, y: u16, colour: u8) {
        let height = usize::from(self.byte(0));
        let mut x = usize::from(x);
        for &c in text {
            match c {
                b' ' => x += usize::from(self.byte(1)) + 1,
                0x21..=0x9F => {
                    let index = usize::from(c - 0x21);
                    let width = usize::from(self.byte(index + 1));
                    let rows = 0x5F + index * 2 * height;
                    for r in 0..height {
                        let bits = u16::from_le_bytes([
                            self.byte(rows + 2 * r),
                            self.byte(rows + 2 * r + 1),
                        ]);
                        for col in 0..width.min(16) {
                            if bits & (0x8000 >> col) != 0 {
                                if let Some(p) =
                                    buffer.get_mut((usize::from(y) + r) * WIDTH + x + col)
                                {
                                    *p = colour;
                                }
                            }
                        }
                    }
                    x += width;
                }
                _ => {}
            }
        }
    }
}

/// The game menu (`game_menu`, ACD.EXE+2542A) as it is drawn into the buffer: its picture, the volumes in
/// their boxes, the detail's bar.
#[derive(Clone)]
pub struct Menu {
    pub picture: Vec<u8>,
    pub font: Font,
}

impl Menu {
    pub fn load() -> Menu {
        Menu {
            picture: named(MENU),
            font: Font {
                bytes: named(MENU_FONT),
            },
        }
    }

    /// Its font (DS:102C's), the messages' too.
    pub fn font(&self) -> &Font {
        &self.font
    }

    /// `game_menu` to its click: the picture (`+0582C`: stored, at its header's place), the sound's and the
    /// music's volumes (`+25C28`), the detail (`+25C68`). The pointer the click wait draws is put back
    /// before the menu closes (`+0541E`).
    pub fn draw(&self, buffer: &mut [u8], sound: u8, music: u8, detail: u16) {
        blit_opaque(buffer, &self.picture);
        let program = rrc_runtime::original::program();
        for (at, value) in [(SOUND_BOX, sound), (MUSIC_BOX, music)] {
            let b = program.u16s(at, 4);
            self.volume(buffer, [b[0], b[1], b[2], b[3]], value);
        }
        // +25C68: the bar's 100 x 3 at (203, 94), then (detail - 6) x 5 of it.
        fill(buffer, 203, 94, 100, 3, BOX);
        fill(
            buffer,
            203,
            94,
            detail.wrapping_sub(6).wrapping_mul(5),
            3,
            FIGURES,
        );
    }

    /// `+25C28`: a box filled, its number (`+07028`) centred on its middle a row down (`+05368`).
    fn volume(&self, buffer: &mut [u8], b: [u16; 4], value: u8) {
        fill(
            buffer,
            b[0],
            b[1],
            b[2].wrapping_sub(b[0]).wrapping_add(1),
            b[3].wrapping_sub(b[1]).wrapping_add(1),
            BOX,
        );
        let text = value.to_string();
        let middle = b[2].wrapping_add(b[0]) >> 1;
        let x = middle.wrapping_sub(self.font.width(text.as_bytes()) >> 1);
        self.font
            .draw(buffer, text.as_bytes(), x, b[1].wrapping_add(1), FIGURES);
    }
}

/// The slot list's picture (DS:5E7B, `loadsave.img`, `+266E8` reads it whole and draws it with `+0582C`).
const SLOT_LIST: u32 = 0x4187B;
/// The names' colour, and the rows' cleared before them (`+2674E`, `+2675B`).
const NAMES: u8 = 0x0F;
const CLEARED: u8 = 0;

/// The save and load screens' slot list (`+266E8`) as it is drawn into the buffer: its picture, each name not
/// empty centred on x A0h in its row (from y 4, 14 apart), over the row cleared from x 5, 136h x 6.
#[derive(Clone)]
pub struct SlotList {
    pub picture: Vec<u8>,
}

impl SlotList {
    pub fn load() -> SlotList {
        SlotList {
            picture: named(SLOT_LIST),
        }
    }

    pub fn draw(&self, buffer: &mut [u8], font: &Font, names: &[u8]) {
        blit_opaque(buffer, &self.picture);
        let rows = (crate::saving::ROW_TOP..).step_by(usize::from(crate::saving::ROW));
        for (name, y) in names.chunks(crate::saving::NAME).zip(rows) {
            if name.first().is_none_or(|&b| b == 0) {
                continue;
            }
            fill(buffer, 5, y, 0x136, 6, CLEARED);
            let text = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
            font.centred(buffer, text, 0xA0, y, NAMES);
        }
    }
}

/// The text editor's box (`+09EE9`): its place and size, and the buffer under it as it began (`+08F2A`), which
/// each drawing of the text puts back first (`+059A4`). Its rows run on past the screen's right into the next.
#[derive(Clone, Default)]
pub struct EditBox {
    pub at: (u16, u16),
    pub size: (u16, u16),
    pub under: Vec<u8>,
    /// Its font (its name's place) and its text's colour (DS:9288).
    pub font: u32,
    pub colour: u8,
}

/// The save screen's editor's text's colour (DS:9288, `+26063`), and its font (the menu's, DS:102C).
pub const EDITED: u8 = 0x0F;
pub const EDITED_FONT: u32 = MENU_FONT;

impl EditBox {
    /// `+08F2A`: the buffer under the box kept.
    pub fn keep(buffer: &[u8], at: (u16, u16), size: (u16, u16), font: u32, colour: u8) -> EditBox {
        let under = (0..usize::from(size.1))
            .flat_map(|row| {
                let from = (usize::from(at.1) + row) * WIDTH + usize::from(at.0);
                buffer
                    .get(from..from + usize::from(size.0))
                    .unwrap_or(&[])
                    .to_vec()
            })
            .collect();
        EditBox {
            at,
            size,
            under,
            font,
            colour,
        }
    }

    /// `+0A0AE`: the box's background put back, the text drawn at its place.
    pub fn text(&self, buffer: &mut [u8], font: &Font, text: &[u8]) {
        let w = usize::from(self.size.0);
        for row in 0..usize::from(self.size.1) {
            let to = (usize::from(self.at.1) + row) * WIDTH + usize::from(self.at.0);
            if let (Some(s), Some(d)) = (
                self.under.get(row * w..row * w + w),
                buffer.get_mut(to..to + w),
            ) {
                d.copy_from_slice(s);
            }
        }
        font.draw(buffer, text, self.at.0, self.at.1, self.colour);
    }

    /// `+0A0D9`: the cursor's character XORed with the text's colour, the font's height less a row: from the
    /// text's width before the cursor (`+0A1F6`), as wide as the character there (a space's, or past the text's
    /// end).
    pub fn blink(&self, buffer: &mut [u8], font: &Font, text: &[u8], cursor: u16) {
        let before = font.width(text.get(..usize::from(cursor)).unwrap_or(text));
        let c = text.get(usize::from(cursor)).copied().unwrap_or(0);
        let width = match c.wrapping_sub(0x20) as i8 {
            n if n > 0 => font.byte(usize::from(n as u8)),
            _ => font.byte(1).wrapping_add(1),
        };
        let x = usize::from(self.at.0.wrapping_add(before));
        for row in 0..usize::from(font.byte(0).saturating_sub(1)) {
            let at = (usize::from(self.at.1) + row) * WIDTH + x;
            if let Some(r) = buffer.get_mut(at..at + usize::from(width)) {
                for p in r {
                    *p ^= self.colour;
                }
            }
        }
    }
}

/// A set of tiles text boxes are made of (`+09AF8` makes one current, DS:B038): its file, read whole (`+0756C`),
/// nine tiles one after another, the corners and sides by rows (top left, top, top right, left, middle, right,
/// bottom left, bottom, bottom right); and their size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tiles {
    /// The file's name, in the program's data.
    pub name: u32,
    pub size: (u16, u16),
}

/// DS:1034's, `brass.cif` (DS:3AC0, read at the start-up, +21F83): 8 by 8.
pub const BRASS: Tiles = Tiles { name: 0x3F4C0, size: (8, 8) };
/// DS:1284's and DS:A89C's, `sppart.cif` (DS:5AE8, read by the spell book's question, +16C4A, and the Spellmaker,
/// +179E1).
pub const SPPARTS: Tiles = Tiles { name: 0x3BA00 + 0x5AE8, size: (3, 3) };
/// A box's tiles that ask for those current (DS:B038, as the last `+09AF8` made them: the presentation's
/// `box_tiles`), a name no file has.
pub const CURRENT_TILES: Tiles = Tiles { name: 0, size: (0, 0) };
/// DS:1036's, `marble.cif` (DS:3AD5, read at the start-up, +21FA5): the world's boxes.
pub const MARBLE: Tiles = Tiles {
    name: 0x3F4D5,
    size: (3, 3),
};
/// DS:1038's, `parch.cif` (DS:3AE0, read by the creation's start, +13DD8): its boxes.
pub const PARCHMENT: Tiles = Tiles {
    name: 0x3F4E0,
    size: (20, 20),
};
/// DS:103A's, `marble2.cif` (DS:3AF6).
pub const MARBLE2: Tiles = Tiles {
    name: 0x3F4F6,
    size: (3, 3),
};
/// The clip a screen's text box centres on (`clip_rect`, the whole screen out of the 3D view's drawing).
pub const SCREEN_CLIP: [u16; 4] = [0, 0, 319, 199];

/// A text box's flags (`+0965A`'s CX): kept under it (1), centred across (2) and down (4) on the clip; drawing
/// (80h); a line ended with CR, centred on the box (40h).
const BOX_DRAWING: u16 = 0x80;
const LINE_CENTRED: u16 = 0x40;
/// Its text's codes: 0Ch n, the n-th font; 09h n, colour n from there on.
const FONT_CODE: u8 = 0x0C;
const COLOUR_CODE: u8 = 0x09;

/// The text box (`+0965A`) in its tiles.
#[derive(Clone)]
pub struct TextBox {
    pub tiles: Vec<u8>,
    pub size: (u16, u16),
}

impl TextBox {
    /// In the world's tiles.
    pub fn load() -> TextBox {
        TextBox::of(MARBLE)
    }

    pub fn of(tiles: Tiles) -> TextBox {
        TextBox {
            tiles: named(tiles.name),
            size: tiles.size,
        }
    }

    /// `+09A0C`: `text` measured as a box would hold it, `padding` on each side (`+098A0`), not yet in whole tiles:
    /// its width and height.
    pub fn measure(font: &Font, text: &[u8], padding: u16) -> (u16, u16) {
        let lines = lines(text);
        let widest = lines.iter().map(|(l, _)| font.width(l)).max().unwrap_or(0);
        let row = u16::from(font.byte(0)) + 1;
        (
            padding.wrapping_mul(2).wrapping_add(widest),
            padding
                .wrapping_mul(2)
                .wrapping_add((lines.len() as u16).wrapping_mul(row)),
        )
    }

    /// The box `+0965E` makes for `text` (as `draw` places it): x, y, width and height, in whole tiles (the tile
    /// set's, DS:B038's: `tile`), at (x, y) or centred on `clip` as `flags` say; with flags & 8, `width` in place
    /// of the text's (its FS, +096C0).
    #[allow(clippy::too_many_arguments)]
    pub fn rect(
        font: &Font,
        text: &[u8],
        (x, y): (u16, u16),
        flags: u16,
        padding: u16,
        clip: [u16; 4],
        width: u16,
        (tw, th): (u16, u16),
    ) -> [u16; 4] {
        let (measured, mut height) = TextBox::measure(font, text, padding);
        let mut width = if flags & 8 != 0 { width } else { measured };
        if width % tw != 0 {
            width = width.wrapping_add(tw - width % tw);
        }
        if height % th != 0 {
            height = height.wrapping_add(th - height % th);
        }
        let left = if flags & 2 != 0 {
            middle(clip[0], clip[2]).wrapping_sub(width >> 1)
        } else {
            x
        };
        let top = if flags & 4 != 0 {
            middle(clip[1], clip[3]).wrapping_sub(height >> 1)
        } else {
            y
        };
        [left, top, width, height]
    }

    /// `+0965E`: `text`'s lines measured (`+098A0`), the box around them `padding` wide on each side (with flags &
    /// 8, `fixed` wide: its FS), rounded up to whole tiles (`+09798`) and drawn (`+09727`), at (x, y) or centred on
    /// `clip` as `flags` say, and the lines drawn in it from `colour` on, each centred on the box if it ended with
    /// CR, else from its left. What it leaves in DS:A84C (`text_blink`): the flags, as it changed them; and the box
    /// (x, y, width, height).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        buffer: &mut [u8],
        font: &Font,
        text: &[u8],
        (x, y): (u16, u16),
        flags: u16,
        padding: u16,
        colour: u8,
        clip: [u16; 4],
        fixed: u16,
    ) -> (u16, [u16; 4]) {
        let mut flags = flags;
        let (mut text_x, mut text_y) = (padding, padding);
        let (mut width, mut height) = (padding.wrapping_mul(2), padding.wrapping_mul(2));
        let lines = lines(text);
        // +098A0 measuring: the widest line, and a row of the font's height and 1 a line.
        let widest = lines.iter().map(|(l, _)| font.width(l)).max().unwrap_or(0);
        let row = u16::from(font.byte(0)) + 1;
        width = width.wrapping_add(widest);
        height = height.wrapping_add((lines.len() as u16).wrapping_mul(row));
        // +096C0: flags & 8, the width given.
        if flags & 8 != 0 {
            width = fixed;
        }
        if lines.last().is_some_and(|(_, centred)| *centred) {
            flags |= LINE_CENTRED;
        } else {
            flags &= !LINE_CENTRED;
        }
        // +096D0: across, from the box's x or centred on the clip, as measured.
        let mut left = x;
        if flags & 2 != 0 {
            left = middle(clip[0], clip[2]).wrapping_sub(width >> 1);
        }
        text_x = text_x.wrapping_add(left);
        if flags & 4 == 0 {
            text_y = text_y.wrapping_add(y);
        }
        let centre = (width >> 1).wrapping_add(left);
        // +09798: whole tiles, half of what the rounding added before the text.
        let (tw, th) = self.size;
        let mut across = width / tw;
        if width % tw != 0 {
            let more = tw - width % tw;
            width = width.wrapping_add(more);
            text_x = text_x.wrapping_add(more >> 1);
            across += 1;
        }
        let mut down = height / th;
        if height % th != 0 {
            let more = th - height % th;
            height = height.wrapping_add(more);
            text_y = text_y.wrapping_add((more + 1) >> 1);
            down += 1;
        }
        let mut left = x;
        if flags & 2 != 0 {
            left = middle(clip[0], clip[2]).wrapping_sub(width >> 1);
        }
        let mut top = y;
        if flags & 4 != 0 {
            top = middle(clip[1], clip[3]).wrapping_sub(height >> 1);
            text_y = text_y.wrapping_add(top);
        }
        // Kept under it (flag 1, +09824): its background into the caller's buffer, for the caller to put back
        // (the presentation keeps none: no box it draws is taken off yet).
        if flags & 1 != 0 {
            flags |= 0x20;
        }
        self.tiles(buffer, (left, top), across, down);
        // +098A0 drawing: each line, from its left or centred, its colours as its codes change them.
        flags |= BOX_DRAWING;
        let mut colour = colour;
        for (line, centred) in &lines {
            let mut at = if *centred {
                centre.wrapping_sub(font.width(line) >> 1)
            } else {
                text_x
            };
            let mut start = 0;
            let mut i = 0;
            while i < line.len() {
                match line[i] {
                    COLOUR_CODE => {
                        let piece = &line[start..i];
                        font.draw(buffer, piece, at, text_y, colour);
                        if *centred {
                            at = at.wrapping_add(font.width(piece));
                        }
                        colour = line.get(i + 1).copied().unwrap_or(colour);
                        i += 2;
                        start = i;
                    }
                    FONT_CODE => {
                        crate::unported("a text box's text changing its font (+09974)");
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            font.draw(buffer, line.get(start..).unwrap_or(&[]), at, text_y, colour);
            text_y = text_y.wrapping_add(row);
        }
        (flags, [left, top, width, height])
    }

    /// `+09727`: the box's tiles, `across` x `down` from (x, y), the corners and sides in their places; each
    /// tile's colour 0 left out (`+09A34`). The middle runs are done at least once, as the original's loops.
    fn tiles(&self, buffer: &mut [u8], (x, y): (u16, u16), across: u16, down: u16) {
        let (tw, th) = self.size;
        let mut tile_row = |row: u16, (first, middle, last): (usize, usize, usize)| {
            let top = y.wrapping_add(row.wrapping_mul(th));
            let mut left = x;
            self.tile(buffer, first, (left, top));
            let mut n = across.wrapping_sub(2);
            loop {
                left = left.wrapping_add(tw);
                self.tile(buffer, middle, (left, top));
                n = n.wrapping_sub(1);
                if n == 0 {
                    break;
                }
            }
            self.tile(buffer, last, (left.wrapping_add(tw), top));
        };
        tile_row(0, (0, 1, 2));
        let middles = down.wrapping_sub(2) as i16;
        for row in 0..middles.max(0) as u16 {
            tile_row(row + 1, (3, 4, 5));
        }
        tile_row(1 + middles.max(0) as u16, (6, 7, 8));
    }

    /// `+09A34`: tile `n` at (x, y), its colour 0 left out.
    fn tile(&self, buffer: &mut [u8], n: usize, (x, y): (u16, u16)) {
        let (tw, th) = (usize::from(self.size.0), usize::from(self.size.1));
        let at = n * tw * th;
        put(
            buffer,
            self.tiles.get(at..at + tw * th).unwrap_or(&[]),
            (usize::from(x), usize::from(y)),
            (tw, th),
        );
    }
}

/// `(a + b) / 2`, as `+096DF` takes a clip's middle.
fn middle(a: u16, b: u16) -> u16 {
    a.wrapping_add(b) >> 1
}

/// A text box's lines (`+098A0`): each to a 0, CR or LF (the codes 0Ch and 09h take the byte after them along),
/// and whether CR ended it (centred). After a line, the text goes on unless it ended or the next is 0.
fn lines(text: &[u8]) -> Vec<(Vec<u8>, bool)> {
    let mut lines = Vec::new();
    let mut i = 0;
    loop {
        let mut line = Vec::new();
        let end = loop {
            let b = text.get(i).copied().unwrap_or(0);
            i += 1;
            match b {
                FONT_CODE | COLOUR_CODE => {
                    line.push(b);
                    line.push(text.get(i).copied().unwrap_or(0));
                    i += 1;
                }
                0 | b'\r' | b'\n' => break b,
                _ => line.push(b),
            }
        };
        lines.push((line, end == b'\r'));
        if end == 0 || text.get(i).copied().unwrap_or(0) == 0 {
            return lines;
        }
    }
}

/// The message's colours (+00570, +0061F) and its shadow's (+00610).
const MESSAGE: u8 = 0xF0;
const SHADOW: u8 = 0x70;

/// `+00550` (its drawing) and `+005B5`: the message at `at` in the texts, a line at a time from row `top`,
/// 10 apart, each centred on x 160 in its shadow's colour, then a column right in its own (`+00605`); to its 0
/// or a line starting with `:`. A `%` would be the player's name, but `+005D3` copies it from DS:01AD with DS the
/// texts' segment (DS:9030), its 0 too, which ends the line there: no level's texts hold a `%` (the INFs' @TEXT), so
/// it changes nothing the game does (not ported).
pub fn message(buffer: &mut [u8], font: &Font, texts: &[u8], at: u16, top: u16) {
    let mut at = usize::from(at);
    let mut y = top;
    loop {
        let mut line = Vec::new();
        let ended = loop {
            let b = texts.get(at).copied().unwrap_or(0);
            at += 1;
            match b {
                b':' if at >= 2 && matches!(texts.get(at - 2), Some(0) | Some(b'\r')) => return,
                b'%' => {
                    crate::unported("a message naming the player (+005CF)");
                    at += 3;
                }
                0 => break true,
                b'\r' => break false,
                _ => line.push(b),
            }
        };
        let x = 0xA0u16.wrapping_sub(font.width(&line) >> 1);
        font.draw(buffer, &line, x, y, SHADOW);
        font.draw(buffer, &line, x.wrapping_add(1), y, MESSAGE);
        if ended {
            return;
        }
        y = y.wrapping_add(10);
    }
}

/// `+09A72`: a rectangle filled.
pub fn fill(buffer: &mut [u8], x: u16, y: u16, width: u16, height: u16, colour: u8) {
    for row in 0..usize::from(height) {
        let at = (usize::from(y) + row) * WIDTH + usize::from(x);
        if let Some(r) = buffer.get_mut(at..at + usize::from(width)) {
            r.fill(colour);
        }
    }
}

/// The weapon's page as a boat's prow (`boatprol.img`, `+0582C`): the IMG whole at its header's place, its colour 0
/// left out.
pub fn prow(buffer: &mut [u8], img: &[u8]) {
    blit_opaque(buffer, img);
}

/// `+0582C`'s IMG at its header's place: with its flags' 800h its colour 0 left out (`+05B08`), else opaque
/// (`+059D8`, clipped to the whole screen).
fn blit_opaque(buffer: &mut [u8], img: &[u8]) {
    let word = |at: usize| usize::from(word_at(img, at));
    let (x, y, width, flags) = (word(0), word(2), word(4), word(8));
    let Some(pixels) = img_pixels(img) else {
        return;
    };
    if flags & 0x800 != 0 {
        put(buffer, &pixels, (x, y), (width, word(6)));
        return;
    }
    for (row, src) in pixels.chunks_exact(width.max(1)).enumerate() {
        let to = (y + row) * WIDTH + x;
        if let Some(dst) = buffer.get_mut(to..to + width) {
            dst.copy_from_slice(src);
        }
    }
}

/// `+07338`: a line from `from` to `to` in `colour`: from the upper end (the target's when level), as many pixels
/// as the longer side (the far end left out), the shorter side stepped by the error's sign.
pub fn line(buffer: &mut [u8], from: (u16, u16), to: (u16, u16), colour: u8) {
    let (mut start, mut end) = (to, from);
    if to.1 >= from.1 {
        (start, end) = (from, to);
    }
    let dy = i32::from(end.1.wrapping_sub(start.1));
    let dx = i32::from(end.0 as i16) - i32::from(start.0 as i16);
    let (major, minor, along_x) = if dx.abs() >= dy {
        (dx.abs(), dy, true)
    } else {
        (dy, dx.abs(), false)
    };
    let step_x = if dx < 0 { -1 } else { 1 };
    let (mut x, mut y) = (i32::from(start.0), i32::from(start.1));
    let mut error = -major;
    for _ in 0..major {
        if let Some(p) = buffer.get_mut((y * WIDTH as i32 + x) as usize) {
            *p = colour;
        }
        error += minor;
        let stepped = error >= 0;
        if stepped {
            error -= major;
        }
        if along_x {
            x += step_x;
            if stepped {
                y += 1;
            }
        } else {
            y += 1;
            if stepped {
                x += step_x;
            }
        }
    }
}

/// `+09D88`: a rectangle's colours remapped through `table`.
pub fn remap(buffer: &mut [u8], [x, y, w, h]: [u16; 4], table: &[u8]) {
    for row in 0..usize::from(h) {
        let at = (usize::from(y) + row) * WIDTH + usize::from(x);
        if let Some(r) = buffer.get_mut(at..at + usize::from(w)) {
            for p in r {
                *p = table.get(usize::from(*p)).copied().unwrap_or(*p);
            }
        }
    }
}

fn word_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([
        bytes.get(at).copied().unwrap_or(0),
        bytes.get(at + 1).copied().unwrap_or(0),
    ])
}

/// `+0582C`'s decoding of an IMG (its 12-byte header: x, y, width, height, flags, length) by its flags' low
/// bits: none, the pixels as they are; 4, `+07608`'s LZSS (lzss.c's); 8, `+3137D`'s LZHUF after a word of the
/// size. Width × height pixels; the counted runs (1, 2: drawn as they are decoded) aren't here.
pub fn img_pixels(img: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| usize::from(word_at(img, at));
    let (width, height, flags, length) = (word(4), word(6), word(8), word(10));
    let size = width * height;
    let data = img.get(12..(12 + length).min(img.len())).unwrap_or(&[]);
    let mut pixels = match flags & 0x0F {
        0 => data.get(..size).unwrap_or(data).to_vec(),
        4 => rrc_runtime::codecs::Lzss::OKUMURA.decode(data, size),
        8 => rrc_runtime::codecs::lzhuf(
            data.get(2..).unwrap_or(&[]),
            size.min(word_at(data, 0).into()),
        ),
        _ => {
            crate::unported("an IMG coded by counted runs for a screen (+0582C)");
            return None;
        }
    };
    pixels.resize(size, 0);
    Some(pixels)
}

/// An IMG's palette (flags & 100h: 768 bytes after its data, `+056CC` gives it to the DAC with `+09B56`).
pub fn img_palette(img: &[u8]) -> Option<&[u8]> {
    let word = |at: usize| usize::from(word_at(img, at));
    (word(8) & 0x100 != 0)
        .then(|| img.get(12 + word(10)..12 + word(10) + 768))
        .flatten()
}

/// `+056CC`: the IMG named `name` drawn into the buffer at its place (`+0582C`) unless flags & 80h; with 40h the
/// buffer copied to the screen (`+0946A`); its palette, if it has one and flags lack 10h, to the DAC (`+09B56`:
/// each value's low 6 bits; with 20h faded to it, `+05E50`: the presentation's records fade it, `transitions`).
pub fn picture(buffer: &mut [u8], frame: &mut rrc_runtime::present::Frame, name: &str, flags: u16) {
    let img = crate::textures::picture(name);
    if flags & 0x80 == 0 {
        blit_opaque(buffer, img);
    }
    if flags & 0x40 != 0 {
        let n = frame.pixels.len().min(buffer.len());
        frame.pixels[..n].copy_from_slice(&buffer[..n]);
    }
    if flags & 0x10 == 0
        && let Some(p) = img_palette(img)
    {
        for (to, from) in frame.palette.iter_mut().zip(p) {
            *to = from & 0x3F;
        }
    }
}

/// `+0582C` with an IMG's own bytes: drawn at its place by its flags (+056CC's 0: no copy; its palette, if it
/// has one, to the DAC).
fn picture_bytes(buffer: &mut [u8], frame: &mut rrc_runtime::present::Frame, img: &[u8]) {
    blit_opaque(buffer, img);
    if let Some(p) = img_palette(img) {
        for (to, from) in frame.palette.iter_mut().zip(p) {
            *to = from & 0x3F;
        }
    }
}

/// The character's figure (`+12707`): the body drawn into a cleared screen (`+12ECF`'s CHARSHET.$$$) put over the
/// buffer with its colour 0 left out (`+05B04`); the face, the `face`-th of the faces' file's IMGs one after
/// another (`+1760C`; SAVEFACE.$$$), at its place, none under a helm (`+13D25`); the pants, the greaves worn
/// (`+13AC7`) and the shirt (`+17619` with 0).
pub fn figure(
    buffer: &mut [u8],
    frame: &mut rrc_runtime::present::Frame,
    f: &crate::sheet_page::Figure,
) {
    let mut body = vec![0u8; WIDTH * 200];
    blit_opaque(&mut body, crate::textures::picture(&f.body));
    put(buffer, &body, (0, 0), (WIDTH, 200));
    if !f.helmed
        && let Some(img) = nth_face(&f.faces, f.face)
    {
        picture_bytes(buffer, frame, img);
    }
    picture(buffer, frame, &f.pants, 4);
    if let Some(greaves) = &f.greaves {
        piece(buffer, greaves);
    }
    picture(buffer, frame, &f.shirt, 4);
}

/// `+138CD`'s piece: the `n`-th picture of its file drawn at its place by its flags (`+05828`); a magic one's
/// (`+1393B`, `+139FF`) decompressed alone into EMS context 4's pages (DS:9030's frame cleared for 50000 bytes, the
/// liquid's first frames: the sheet's close lets them go, `liquid_file` FFFFh), its colours through `piece_table`, and
/// put at its place with its colour 0 left out (`+05B04`).
pub fn piece(buffer: &mut [u8], p: &crate::sheet_page::Piece) {
    let Some(img) = nth_face(&p.file, p.n) else {
        return;
    };
    let Some(material) = p.material else {
        blit_opaque(buffer, img);
        return;
    };
    let Some(pixels) = img_pixels(img) else {
        return;
    };
    let table = piece_table(material);
    let tinted: Vec<u8> = pixels.iter().map(|&c| table[usize::from(c)]).collect();
    put(buffer, &tinted, (word(img, 0), word(img, 2)), (word(img, 4), word(img, 6)));
}

/// `+139FF`'s table (DS:929E): every colour its own but EEh to FAh, the material's colour (DS:3EA0's, by the material
/// as a signed byte) and the 12 after it; material 2's EEh to F4h only, F5h to F9h 80h to 84h.
pub fn piece_table(material: u8) -> [u8; 256] {
    let mut table: [u8; 256] = std::array::from_fn(|c| c as u8);
    let at = 0x3EA0u16.wrapping_add(material as i8 as u16);
    let mut colour = rrc_runtime::original::program().bytes(0x3BA00 + u32::from(at), 1)[0];
    let first = if material == 2 { 7 } else { 13 };
    for entry in &mut table[0xEE..0xEE + first] {
        *entry = colour;
        colour = colour.wrapping_add(1);
    }
    if material == 2 {
        for (k, entry) in table[0xF5..0xFA].iter_mut().enumerate() {
            *entry = 0x80 + k as u8;
        }
    }
    table
}

/// `+09D84`: the rectangle at `place` of `size` through a table of 256 colours.
pub fn through(buffer: &mut [u8], place: (u16, u16), size: (u16, u16), table: &[u8]) {
    for row in 0..usize::from(size.1) {
        let at = (usize::from(place.1) + row) * WIDTH + usize::from(place.0);
        if let Some(r) = buffer.get_mut(at..at + usize::from(size.0)) {
            for p in r.iter_mut() {
                *p = table.get(usize::from(*p)).copied().unwrap_or(*p);
            }
        }
    }
}

/// `+1760C`: the `n`-th of a faces' file's IMGs, one after another.
pub fn nth_face(faces: &str, n: u8) -> Option<&'static [u8]> {
    let bytes = crate::textures::picture(faces);
    let mut at = 0usize;
    for _ in 0..n {
        at += 12 + usize::from(word_at(bytes, at + 10));
    }
    bytes.get(at..)
}

/// `+297E0` (command_keys, `+04C86`), each pass: the companions' faces (DS:0FD5's eight slots, FFh none) into the
/// buffer, the first at DS:7BAA's first place, the next at its next (8 of them, x and y words), each by `+05B08`
/// (colour 0 left out). Each face is the slot's value mod 10's picture of `faces0N.cif` (`facesf0N.cif` with 80h, a
/// woman's), N the value (less 80h) / 10, as `interface_redraw` loads them (`+2973F`, into the page frame's context
/// 19h, decompressed): drawn from the slots as they are, which a change of sets the interface to be drawn again.
pub fn party_faces(buffer: &mut [u8], faces: &[u8; 8]) {
    let places = rrc_runtime::original::program().bytes(0x3BA00 + 0x7BAA, 32);
    let mut drawn = 0;
    for &v in faces {
        if v == 0xFF {
            continue;
        }
        let (file, value) = if v & 0x80 != 0 {
            ("facesf0", v & 0x7F)
        } else {
            ("faces0", v)
        };
        let name = format!("{file}{}.cif", char::from(b'0'.wrapping_add(value / 10)));
        if let Some(img) = nth_face(&name, value % 10)
            && let Some(pixels) = img_pixels(img)
        {
            let at = |i: usize| usize::from(word_at(places, 4 * drawn + i));
            let size = (usize::from(word_at(img, 4)), usize::from(word_at(img, 6)));
            put(buffer, &pixels, (at(0), at(2)), size);
        }
        drawn += 1;
    }
}

/// `+05828` with an IMG's place set to `place` (its header's x and y written first).
pub fn picture_at(buffer: &mut [u8], name: &str, (x, y): (u16, u16)) {
    let mut img = crate::textures::picture(name).to_vec();
    if img.len() < 4 {
        return;
    }
    img[0..2].copy_from_slice(&x.to_le_bytes());
    img[2..4].copy_from_slice(&y.to_le_bytes());
    blit_opaque(buffer, &img);
}

/// `+05A66` in the screen's clip: a raw picture's `size` pixels at `place`, colour 0 left out.
pub fn raw_picture(buffer: &mut [u8], pixels: &[u8], place: (i16, i16), size: (u16, u16)) {
    let clip = Clip { left: 0, top: 0, right: 319, bottom: 199 };
    blit_clipped(buffer, pixels, 0, place, (size.0 as i16, size.1 as i16), &clip);
}

/// The sky's colours' file as DS:43C0's block holds it: 300h bytes (a COL's from +8, each >> 2), then its first 24
/// again.
pub fn sky_table(name: &str) -> Vec<u8> {
    let bytes = crate::textures::picture(name);
    let mut table: Vec<u8> = if bytes.len() == 0x300 {
        bytes.to_vec()
    } else {
        bytes.get(8..776).unwrap_or(&[]).iter().map(|b| b >> 2).collect()
    };
    table.resize(0x300, 0);
    let first: Vec<u8> = table[..0x18].to_vec();
    table.extend(first);
    table
}

/// `+05A6A` in a clip: a raw picture's `size` pixels at `place`, colour 0 left out.
pub fn raw_clipped(buffer: &mut [u8], pixels: &[u8], place: (i16, i16), size: (u16, u16), clip: &Clip) {
    blit_clipped(buffer, pixels, 0, place, (size.0 as i16, size.1 as i16), clip);
}

/// `+2768F`'s: a CIF's `n`-th IMG with its place set to (x, y) less half its size, drawn by its flags (`+05828`).
pub fn centred(buffer: &mut [u8], file: &str, n: u8, (x, y): (u16, u16)) {
    let Some(img) = nth_face(file, n) else {
        return;
    };
    let mut img = img.to_vec();
    let (width, height) = (word_at(&img, 4), word_at(&img, 6));
    let place = [x.wrapping_sub(width >> 1), y.wrapping_sub(height >> 1)];
    for (i, w) in place.iter().enumerate() {
        if let Some(to) = img.get_mut(2 * i..2 * i + 2) {
            to.copy_from_slice(&w.to_le_bytes());
        }
    }
    blit_opaque(buffer, &img);
}

/// `+09D84`: the rectangle at `place` of `size` through a table that makes colour `from` colour `to`.
pub fn remapped(buffer: &mut [u8], place: (u16, u16), size: (u16, u16), from: u8, to: u8) {
    for row in 0..usize::from(size.1) {
        let at = (usize::from(place.1) + row) * WIDTH + usize::from(place.0);
        if let Some(r) = buffer.get_mut(at..at + usize::from(size.0)) {
            for p in r.iter_mut().filter(|p| **p == from) {
                *p = to;
            }
        }
    }
}

/// `+05828` with the `n`-th face: drawn at its place by its flags, no palette.
pub fn face(buffer: &mut [u8], faces: &str, n: u8) {
    if let Some(img) = nth_face(faces, n) {
        blit_opaque(buffer, img);
    }
}

/// `+07534`: a palette file to the DAC (`+09B56`): 300h bytes as they are, else past an 8-byte header (a .COL's),
/// each of 8 bits made the DAC's 6.
pub fn palette_file(frame: &mut rrc_runtime::present::Frame, name: &str) {
    let bytes = crate::textures::picture(name);
    if bytes.len() == 0x300 {
        frame.palette[..0x300].copy_from_slice(bytes);
        return;
    }
    let p = bytes.get(8..776).unwrap_or(&[]);
    for (to, from) in frame.palette.iter_mut().zip(p) {
        *to = from >> 2;
    }
}

/// `+22D68`'s table (the colour file read by `+07530`, as `palette_file` takes it, its first 24 bytes again at 300h)
/// and `+09B52` from it: the palette's colours 1 to 8 its 24 bytes from `at`.
pub fn sky_colours(frame: &mut rrc_runtime::present::Frame, block: &[u8], at: u16) {
    let at = usize::from(at);
    if let (Some(from), Some(to)) = (block.get(at..at + 24), frame.palette.get_mut(3..27)) {
        to.copy_from_slice(from);
    }
}

/// The interface's pictures and its font (DS:12E4 `p1.img`, DS:7CFA `nospell.img`, DS:8856 `status.cif`; DS:102E's
/// `teenyfnt.dat`, DS:3A9F).
const BAR: u32 = 0x3BA00 + 0x12E4;
const NO_SPELLS: u32 = 0x3BA00 + 0x7CFA;
const STATUS: u32 = 0x3BA00 + 0x8856;
pub const TEENY_FONT: u32 = 0x3BA00 + 0x3A9F;
const NAME_COLOUR: u8 = 0xF0;

/// `interface_redraw`'s drawing (`drawn::Drawn::Interface`).
#[allow(clippy::too_many_arguments)]
pub fn interface(
    buffer: &mut [u8],
    screen: &mut [u8],
    no_spells: bool,
    name: &[u8],
    status: u8,
    (faces, face): (&str, u8),
    gauge_values: &[u16; 6],
) {
    let named_file = |at: u32| {
        crate::textures::picture(&crate::texts::name(
            rrc_runtime::original::program().bytes(at, 13),
        ))
    };
    // +09A9C: the clip the whole screen (nothing drawn).
    let bar = named_file(BAR);
    let to = 0xB7C0usize;
    let n = bar.len().min(buffer.len().saturating_sub(to));
    buffer[to..to + n].copy_from_slice(&bar[..n]);
    if no_spells {
        let icon = named_file(NO_SPELLS);
        // +0599C: the file's bytes as they are, row by row.
        for (row, src) in icon.chunks(0x19).take(0x13).enumerate() {
            let to = (0xB1 + row) * WIDTH + 0x5B;
            if let Some(dst) = buffer.get_mut(to..to + src.len()) {
                dst.copy_from_slice(src);
            }
        }
    }
    Font::named(TEENY_FONT).draw(buffer, name, 0x11, 0x9A, NAME_COLOUR);
    let icons = named_file(STATUS);
    let mut at = 0usize;
    for _ in 0..status {
        at += 12 + usize::from(word_at(icons, at + 10));
    }
    if let Some(img) = icons.get(at..) {
        blit_opaque(buffer, img);
    }
    if let Some(img) = nth_face(faces, face) {
        let mut placed = img.to_vec();
        placed[0..2].copy_from_slice(&0x0Eu16.to_le_bytes());
        placed[2..4].copy_from_slice(&0xA6u16.to_le_bytes());
        blit_opaque(buffer, &placed);
    }
    let n = screen.len().min(buffer.len());
    screen[..n].copy_from_slice(&buffer[..n]);
    gauges(buffer, screen, gauge_values);
}

/// `+12C94`: the arrows' file's first 8 by 10h bytes over the buffer at (26h, y), colour 0 left out.
pub fn arrows(buffer: &mut [u8], y: u16) {
    let name =
        crate::texts::name(rrc_runtime::original::program().bytes(crate::sheet_page::ARROWS, 13));
    let bytes = crate::textures::picture(&name);
    put(
        buffer,
        bytes.get(..0x80).unwrap_or(bytes),
        (0x26, usize::from(y)),
        (8, 0x10),
    );
}

/// The main menu's picture (DS:4E0D, `menu.img`).
const MAIN_MENU: u32 = 0x4080D;

/// The main menu's screen (`+010C9`'s round): the clip the whole screen (`+09A9C`), the buffer cleared (`+0942A`),
/// and `+056CC` with flags 40h: the
/// picture at its place, the buffer copied to the screen (`+0946A`), its palette to the DAC (`+09B56`: each
/// value's low 6 bits, the DAC's).
pub fn main_menu(buffer: &mut [u8], palette: &mut [u8]) {
    let img = crate::textures::picture(&crate::texts::name(
        rrc_runtime::original::program().bytes(MAIN_MENU, 13),
    ));
    buffer.fill(0);
    blit_opaque(buffer, img);
    if let Some(p) = img_palette(img) {
        for (to, from) in palette.iter_mut().zip(p) {
            *to = from & 0x3F;
        }
    }
}

/// The gauges' columns (+290BB..+290E4), their colours, and where they are: 4 wide, 26 high from row 168.
const GAUGES: [(usize, u8); 3] = [(0x39, 0x1A), (0x43, 0x9F), (0x4D, 0x3E)];
const GAUGE_TOP: usize = 0xD200 / WIDTH;
const GAUGE_ROWS: u16 = 0x1A;

/// `+290B8`: the player's gauges (health, fatigue, magic: each its value and its most), on the screen and in
/// the buffer alike (`+290F4`): of 26 rows, (value << 8) / most × 26 >> 8 from the bottom in its colour, the
/// rest black; all black with a most of 0. A value is at least 0 and at most its most.
pub fn gauges(buffer: &mut [u8], screen: &mut [u8], values: &[u16; 6]) -> Option<u8> {
    // +29116: DS:9288 each gauge's colour, but for one whose most is 0.
    let mut text_colour = None;
    for (i, &(x, colour)) in GAUGES.iter().enumerate() {
        let (value, most) = (values[2 * i], values[2 * i + 1]);
        let value = if (value as i16) < 0 {
            0
        } else {
            value.min(most)
        };
        let filled = if most == 0 {
            0
        } else {
            let share = (u32::from(value) << 8) / u32::from(most);
            ((share * u32::from(GAUGE_ROWS)) >> 8) as u16
        };
        let colour = if most == 0 { 0 } else { colour };
        if most != 0 {
            text_colour = Some(colour);
        }
        for row in 0..usize::from(GAUGE_ROWS) {
            let c = if row < usize::from(GAUGE_ROWS - filled.min(GAUGE_ROWS)) {
                0
            } else {
                colour
            };
            let at = (GAUGE_TOP + row) * WIDTH + x;
            for pixels in [&mut *buffer, &mut *screen] {
                if let Some(p) = pixels.get_mut(at..at + 4) {
                    p.fill(c);
                }
            }
        }
    }
    text_colour
}

/// command_keys from +04C8B: the pointer (`pointer`, its pixels in ARROWS.CIF) through `+05A6A` (clipped
/// to `clip` with its bottom at 92h, colour 0 left out), unless its x is negative; then the buffer's row under
/// the view (`view_rect`'s bottom) cleared (+04CC6).
pub fn pointer(buffer: &mut [u8], arrows: &[u8], pointer: &[u16], clip: &Clip) {
    let at = |i: usize| pointer.get(i).copied().unwrap_or(0);
    if at(0) as i16 >= 0 {
        let clip = Clip {
            bottom: 0x92,
            ..*clip
        };
        blit_clipped(
            buffer,
            arrows,
            usize::from(at(4)),
            (at(0) as i16, at(1) as i16),
            (at(2) as i16, at(3) as i16),
            &clip,
        );
    }
    let row = clip.bottom.max(0) as usize * WIDTH;
    if let Some(r) = buffer.get_mut(row..row + WIDTH) {
        r.fill(0);
    }
}

/// `+05A6A`: `size` pixels from `pixels[from..]` at `place`, clipped to `clip` (its bottom and right
/// inclusive), colour 0 left out.
fn blit_clipped(
    buffer: &mut [u8],
    pixels: &[u8],
    from: usize,
    place: (i16, i16),
    size: (i16, i16),
    clip: &Clip,
) {
    let (mut x, mut y) = place;
    let (mut width, mut height) = size;
    let mut from = from as isize;
    if y < clip.top {
        let skipped = clip.top - y;
        height -= skipped;
        from += isize::from(width) * isize::from(skipped);
        y = clip.top;
    }
    if y + height > clip.bottom {
        height = clip.bottom - y + 1;
    }
    let mut skip = 0i16;
    if x < clip.left {
        let skipped = clip.left - x;
        from += isize::from(skipped);
        width -= skipped;
        skip += skipped;
        x = clip.left;
    }
    if x + width > clip.right {
        let over = x + width - clip.right;
        width -= over - 1;
        skip += over - 1;
    }
    if width <= 0 || height <= 0 {
        return;
    }
    for row in 0..height as usize {
        let at = (y as usize + row) * WIDTH + x as usize;
        for column in 0..width as usize {
            let texel = pixels
                .get((from + column as isize) as usize)
                .copied()
                .unwrap_or(0);
            if texel != 0 {
                if let Some(p) = buffer.get_mut(at + column) {
                    *p = texel;
                }
            }
        }
        from += isize::from(width) + isize::from(skip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_s_strip_follows_the_angle() {
        let slider: Vec<u8> = (0..SLIDER_ROW * 7)
            .map(|i| (i % SLIDER_ROW) as u8)
            .collect();
        let frame = [&[0u8, 0, 0, 0, 2, 0, 1, 0, 0, 0, 2, 0][..], &[0, 9]].concat();
        let compass = Compass { slider, frame };
        let mut buffer = vec![0xFFu8; WIDTH * 200];
        compass.draw(&mut buffer, 0x120, 0x2000, 0);
        // (120h + E0h) & 1FFh = 0, halved: the strip from column 0.
        assert_eq!(&buffer[7 * WIDTH + 144..][..3], &[0, 1, 2]);
        assert_eq!(buffer[0], 0xFF, "the frame's colour 0 is left out");
        assert_eq!(buffer[1], 9);
        let mut untouched = vec![0xFFu8; WIDTH * 200];
        compass.draw(&mut untouched, 0, 0, 0);
        assert!(
            untouched.iter().all(|&p| p == 0xFF),
            "without player_state & 2000h, no compass"
        );
    }

    #[test]
    fn a_font_s_text_is_measured_and_drawn_by_its_bits() {
        // Height 2; '!' 3 wide, '"' 2; '!' rows 101 and 010, '"' rows 11 and 00.
        let mut bytes = vec![0u8; 0x5F + 8];
        (bytes[0], bytes[1], bytes[2]) = (2, 3, 2);
        bytes[0x5F..0x5F + 8].copy_from_slice(&[0x00, 0xA0, 0x00, 0x40, 0x00, 0xC0, 0x00, 0x00]);
        let font = Font { bytes };
        assert_eq!(font.width(b"! \""), 3 + 4 + 2, "a space is '!' and 1 more");
        let mut buffer = vec![0u8; WIDTH * 4];
        font.draw(&mut buffer, b"!\"", 1, 1, 9);
        assert_eq!(&buffer[WIDTH + 1..WIDTH + 6], &[9, 0, 9, 9, 9]);
        assert_eq!(&buffer[2 * WIDTH + 1..2 * WIDTH + 6], &[0, 9, 0, 0, 0]);
    }

    #[test]
    fn a_gauge_fills_from_the_bottom_by_its_share() {
        let mut buffer = vec![0xFFu8; WIDTH * 200];
        let mut screen = vec![0xFFu8; WIDTH * 200];
        // Health half full (13 of 26 rows), fatigue over its most (all), magic with no most (black).
        let _ = gauges(&mut buffer, &mut screen, &[50, 100, 300, 200, 5, 0]);
        let column = |x: usize| {
            (0..26)
                .map(|r| screen[(168 + r) * WIDTH + x])
                .collect::<Vec<u8>>()
        };
        assert_eq!(column(0x39), [vec![0; 13], vec![0x1A; 13]].concat());
        assert_eq!(column(0x43), vec![0x9F; 26]);
        assert_eq!(column(0x4D), vec![0; 26]);
        assert_eq!(
            buffer[168 * WIDTH + 0x39..][..4],
            screen[168 * WIDTH + 0x39..][..4],
            "the buffer too"
        );
    }

    #[test]
    fn the_pointer_is_clipped_to_the_view() {
        // A 3 x 2 picture after 2 bytes, at (318, 145): two columns and both rows inside (the clip's right and
        // bottom are drawn), and the row under the view cleared after.
        let pixels = [9, 9, 1, 2, 3, 4, 5, 6];
        let clip = Clip {
            left: 0,
            top: 0,
            right: 319,
            bottom: 146,
        };
        let mut buffer = vec![0xFFu8; WIDTH * 200];
        blit_clipped(&mut buffer, &pixels, 2, (318, 145), (3, 2), &clip);
        assert_eq!(&buffer[145 * WIDTH + 318..][..2], &[1, 2]);
        assert_eq!(
            &buffer[146 * WIDTH + 318..][..2],
            &[4, 5],
            "the next row skips what the clip left out"
        );
        pointer(&mut buffer, &pixels, &[318, 145, 3, 2, 2], &clip);
        assert!(buffer[146 * WIDTH..147 * WIDTH].iter().all(|&p| p == 0));
        assert_eq!(buffer[145 * WIDTH + 318], 1);
    }
}

/// The automap's pointer (`+036B6`, each poll of its loop): what was under it last put back (`+03698`, `+059A4`);
/// `pointer.img` at the mouse, its bottom row there, moved back where it would pass the clip's right or its bottom
/// (the bottom's own row left out, as the original reckons it), what is under it kept (`+08F2A`) and its pixels drawn
/// through `+05A6A`, colour 0 left out.
pub fn automap_pointer(buffer: &mut [u8], kept: &mut Option<crate::choice::Kept>, mouse: (u16, u16), clip: &Clip) {
    if let Some(kept) = kept.take() {
        kept.put_back(buffer);
    }
    let img = crate::textures::picture("pointer.img");
    let Some(pixels) = img_pixels(img) else { return };
    let (width, height) = (word_at(img, 4) as i16, word_at(img, 6) as i16);
    let (mut x, mut y) = (mouse.0 as i16, (mouse.1 as i16).wrapping_sub(height));
    let (mut kept_x, mut kept_y) = (x.max(0), y.max(0));
    let over = x.wrapping_add(width).wrapping_sub(1).wrapping_sub(clip.right);
    if over > 0 {
        kept_x = kept_x.wrapping_sub(over);
        x = x.wrapping_sub(over);
    }
    let over = y.wrapping_add(height).wrapping_sub(clip.bottom);
    if over > 0 {
        kept_y = kept_y.wrapping_sub(over);
        y = y.wrapping_sub(over);
    }
    *kept = Some(crate::choice::Kept::of(buffer, [kept_x as u16, kept_y as u16, width as u16, height as u16]));
    blit_clipped(buffer, &pixels, 0, (x, y), (width, height), clip);
}

/// `+17E53`: 0Ch rows of 1Ah bytes from an effect's panel kept (`at`, `size`: its block) into the buffer at (x, y),
/// the block read from (y less its top) times its width and (x less its left), a word, a width a row on.
pub fn panel_cell(
    buffer: &mut [u8],
    kept: &crate::choice::Kept,
    (at, size): ((u16, u16), (u16, u16)),
    (x, y): (u16, u16),
) {
    let start = y.wrapping_sub(at.1).wrapping_mul(size.0).wrapping_add(x.wrapping_sub(at.0));
    for row in 0..0x0C {
        let src = usize::from(start.wrapping_add((row as u16).wrapping_mul(size.0)));
        let dst = (usize::from(y) + row) * WIDTH + usize::from(x);
        for i in 0..0x1A {
            if let (Some(&b), Some(d)) = (kept.under.get(src + i), buffer.get_mut(dst + i)) {
                *d = b;
            }
        }
    }
}
