//! Choice boxes (`choice_box`, ACD.EXE+11B4E: SI its title, BX its options' letters, DI its options' texts' near
//! pointers to a 0): while a button is down, update_mouse; the key queue emptied (+0710E); the title's and options'
//! boxes drawn (`+324BA`, flags 4006h, padding 5: the presentation's) and the mouse kept to the options' (+053AA);
//! update_mouse once (+3264E), then its poll (`+32658`, the sync point `choice_wait`) until an option is picked or
//! the box is cancelled. The rest's CAMP OPTIONS and the character's creation ask with it.

use rrc_runtime::Tick;

use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::editor;
use crate::interface::{Font, TextBox, Tiles};
use crate::view::WIDTH;
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The choice box's font (DS:1026's: the start-up's first, DS:3A7C) and its boxes' padding (+11B87's 5).
pub const FONT: u32 = 0x3F47C;
const PADDING: u16 = 5;
/// Its flags (+11B89's 4006h, `+324BA` or-ing 9 and clearing 4 once it has centred the boxes down).
const FLAGS: u16 = 0x400B;
/// The mouse's bounds' size a choice box leaves (+11BC2: 135h by C8h from 0, 0).
const SCREEN_BOUNDS: (u16, u16) = (0x135, 0xC8);
/// The mouse's read in update_mouse, where the late reads say when the original's waits ended.
const MOUSE_READ: &str = "ACD.EXE+09017";
const KEY_ESC: usize = 0x01;

/// A choice box's answer: an option's index, or none (cancelled).
pub type Choice = Option<usize>;

/// The texts' colour in the world (DS:9288).
pub const WORLD_COLOUR: u8 = 0xD4;

/// A choice box: its title, its options' letters and texts, the clip it is laid out in (`clip_rect`), the tiles
/// its boxes are made of (the tile set its caller made current, `+09AF8`), its texts' colour (DS:9288) and their
/// font (the current one, `+09AE6`: DS:1026's unless its caller made another current).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceBox {
    pub title: Vec<u8>,
    pub letters: Vec<u8>,
    pub options: Vec<Vec<u8>>,
    pub clip: [u16; 4],
    pub tiles: Tiles,
    pub colour: u8,
    #[serde(default = "font_a")]
    pub font: u32,
    /// Its title is made in the buffer at DS:1044 (`Arena::texts_first`).
    #[serde(default)]
    pub in_texts: bool,
}

fn font_a() -> u32 {
    FONT
}

/// DS:1044, the buffer the game makes its texts in: a title made there.
pub const TEXTS: u16 = 0x1044;

/// A box drawn into the buffer, and the buffer that was under it (`+08F2A`'s block).
#[derive(Clone)]
pub struct Kept {
    pub rect: [u16; 4],
    pub under: Vec<u8>,
}

impl Kept {
    /// The buffer under `rect` (clipped to the screen).
    pub fn of(buffer: &[u8], rect: [u16; 4]) -> Kept {
        let [x, y, w, h] = rect.map(usize::from);
        let under = (y..y + h)
            .flat_map(|row| {
                buffer
                    .get(row * WIDTH + x..row * WIDTH + x + w)
                    .unwrap_or(&[])
                    .to_vec()
            })
            .collect();
        Kept { rect, under }
    }

    /// `+0933C`: put back.
    pub fn put_back(&self, buffer: &mut [u8]) {
        let [x, y, w, h] = self.rect.map(usize::from);
        for (row, src) in (y..y + h).zip(self.under.chunks(w.max(1))) {
            if let Some(dst) = buffer.get_mut(row * WIDTH + x..row * WIDTH + x + src.len()) {
                dst.copy_from_slice(src);
            }
        }
    }
}

/// A NUL-ended text of the program's, at `at` (linear in the image).
pub fn text(at: u32) -> Vec<u8> {
    let b = rrc_runtime::original::program().bytes(at, 256);
    b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
}

impl ChoiceBox {
    /// The box whose title, letters and options' pointers are at these places in the data segment (DS offsets);
    /// as many letters as options.
    pub fn in_program(
        title: u16,
        letters: u16,
        options: u16,
        clip: [u16; 4],
        tiles: Tiles,
    ) -> ChoiceBox {
        let program = rrc_runtime::original::program();
        let options: Vec<Vec<u8>> = program
            .u16s(DS + u32::from(options), 8)
            .iter()
            .take_while(|&&p| p != 0)
            .map(|&p| text(DS + u32::from(p)))
            .collect();
        ChoiceBox {
            title: text(DS + u32::from(title)),
            letters: program
                .bytes(DS + u32::from(letters), options.len())
                .to_vec(),
            options,
            clip,
            tiles,
            colour: WORLD_COLOUR,
            font: FONT,
            in_texts: title == TEXTS,
        }
    }

    /// `+324BA`'s layout: the title and options measured (`+09A0C`), their heights' sum centred down on row 100,
    /// and each box (`text_box`, in whole tiles, centred across, as wide as the widest measured: flags & 8) below
    /// the one before: the options' boxes (x, y, width, height).
    pub fn boxes(&self) -> Vec<[u16; 4]> {
        let font = Font::named(self.font);
        let measured: Vec<(u16, u16)> = std::iter::once(&self.title)
            .chain(&self.options)
            .map(|t| TextBox::measure(&font, t, PADDING))
            .collect();
        let total = measured.iter().fold(0u16, |n, m| n.wrapping_add(m.1));
        let widest = measured.iter().map(|m| m.0).max().unwrap_or(0);
        let title_box = TextBox::rect(
            &font,
            &self.title,
            (0, 0x64u16.wrapping_sub(total >> 1)),
            FLAGS,
            PADDING,
            self.clip,
            widest,
            self.tiles.size,
        );
        let mut y = title_box[1].wrapping_add(title_box[3]);
        self.options
            .iter()
            .map(|o| {
                let b = TextBox::rect(
                    &font,
                    o,
                    (0, y),
                    FLAGS,
                    PADDING,
                    self.clip,
                    widest,
                    self.tiles.size,
                );
                y = b[1].wrapping_add(b[3]);
                b
            })
            .collect()
    }
}

impl ChoiceBox {
    /// `+324BA`'s drawing: the title's box, centred across and down on row 100 with the options' (their heights'
    /// sum), as wide as the widest (flags & 8), then each option's below the one before, each drawn (`text_box`)
    /// over the buffer kept under it (flags & 1): the boxes kept, the title's first; and what the last left in
    /// DS:A84C (`text_blink`).
    pub fn draw(&self, buffer: &mut [u8], boxes: &TextBox) -> (Vec<Kept>, u16) {
        let font = Font::named(self.font);
        let texts: Vec<&Vec<u8>> = std::iter::once(&self.title).chain(&self.options).collect();
        let measured: Vec<(u16, u16)> = texts
            .iter()
            .map(|t| TextBox::measure(&font, t, PADDING))
            .collect();
        let total = measured.iter().fold(0u16, |n, m| n.wrapping_add(m.1));
        let widest = measured.iter().map(|m| m.0).max().unwrap_or(0);
        let mut y = 0x64u16.wrapping_sub(total >> 1);
        let mut kept = Vec::new();
        let mut blink = 0;
        for text in texts {
            let rect = TextBox::rect(
                &font,
                text,
                (0, y),
                FLAGS,
                PADDING,
                self.clip,
                widest,
                self.tiles.size,
            );
            kept.push(Kept::of(buffer, rect));
            let (flags, drawn) = boxes.draw(
                buffer,
                &font,
                text,
                (0, y),
                FLAGS,
                PADDING,
                self.colour,
                self.clip,
                widest,
            );
            y = drawn[1].wrapping_add(drawn[3]);
            blink = flags;
        }
        (kept, blink)
    }
}

impl Arena {
    /// `choice_box` (+11B4E) to its poll: while a button is down, update_mouse; the key queue emptied; the boxes
    /// drawn (the presentation's), the mouse kept to the options' boxes (+053AA); update_mouse once before the
    /// poll's loop (+3264E). False when the late reads ran out in the release.
    pub(crate) fn open_choice(&mut self, tick: &Tick, b: &ChoiceBox) -> bool {
        if b.in_texts {
            self.texts_made(&b.title);
        }
        if !self.release_buttons(tick, 3) {
            return false;
        }
        editor::empty_key_queue(tick);
        self.drawn.push(Drawn::Choice(b.clone()));
        let boxes = b.boxes();
        if let (Some(first), Some(last)) = (boxes.first(), boxes.last()) {
            let height = last[1].wrapping_add(last[3]).wrapping_sub(first[1]);
            self.mouse
                .set_bounds(tick, (first[0], first[1]), (first[2], height));
        }
        self.mouse.update(&mut self.movement.buttons, tick);
        true
    }

    /// One poll of the choice box (`+32658`, `choice_wait`): the left button picks; the right button (its flags
    /// 4000h) or Esc cancels; a key that is an option's letter (`+09D74` uppercases a to z) picks that option; else
    /// update_mouse, the joystick's mouse, the pointer and the screen (the presentation's), and again (+326A4). A
    /// pick waits for the buttons to be let go, the mouse's place kept over the wait (DS:8F92, 8F94); a click's
    /// option is then the last box whose top the mouse is at or below (none above the first). Then `choice_box`'s
    /// end: the mouse's bounds the screen's again (+11BC2), the key queue emptied (+0710E), and while Esc is down,
    /// round (+11BB6). None: no answer yet.
    pub(crate) fn choice_poll(&mut self, tick: &Tick, b: &ChoiceBox) -> Option<Choice> {
        let clicked = self.movement.buttons & 1 != 0;
        let mut choice = if clicked || self.movement.buttons & 2 != 0 {
            None
        } else {
            let picked = match editor::take_key(tick) {
                Some(0x1B) => Some(None),
                Some(key) if key != 0 => {
                    let letter = if key.is_ascii_lowercase() {
                        key - 0x20
                    } else {
                        key
                    };
                    b.letters.iter().position(|&l| l == letter).map(Some)
                }
                _ => None,
            };
            let Some(choice) = picked else {
                self.mouse.update(&mut self.movement.buttons, tick);
                self.pointer_polled();
                return None;
            };
            choice
        };
        let (x, y) = (self.mouse.x, self.mouse.y);
        let _ = self.release_buttons(tick, 0xFF);
        // The option pressed, wherever the button is let go (quirk `press_acts_let_go_elsewhere`; fixed, none when it is
        // let go on another).
        let row = |y: u16| b.boxes().iter().filter(|r| y >= r[1]).count();
        if clicked && row(self.mouse.y) != row(y) && !rrc_runtime::keeps("press_acts_let_go_elsewhere") {
            self.pointer_polled();
            return None;
        }
        (self.mouse.x, self.mouse.y) = (x, y);
        // +326EF: the whole screen's bounds (+053AA), then the click's row.
        self.mouse.set_bounds(tick, (0, 0), (0x140, 0xC8));
        if clicked {
            choice = row(self.mouse.y).checked_sub(1);
        }
        // +3270F: the boxes taken off; `choice_box`'s dissolve to the buffer (+11BA9's +16937) and its copy (+09466).
        self.drawn.push(Drawn::ChoiceEnd);
        self.dissolve();
        self.drawn.push(Drawn::Copied);
        // +11BC2: the bounds 135h wide.
        self.mouse.set_bounds(tick, (0, 0), SCREEN_BOUNDS);
        editor::empty_key_queue(tick);
        while tick
            .inputs
            .at_site("ACD.EXE+11BB6")
            .u8_at("key_down", KEY_ESC)
            != 0
        {
            if tick.inputs.read_out("ACD.EXE+11BB6") {
                unported("the choice box's wait for Esc, which the original left otherwise");
                break;
            }
        }
        Some(choice)
    }

    /// update_mouse and the joystick's mouse until no button of `mask` is down (no sync point: the pass waits).
    /// When the reads ran out first (played live: the host's button still down; in a comparison the port no longer
    /// follows), the buttons held are taken as let go (`Mouse::let_go`). Always true now.
    pub(crate) fn release_buttons(&mut self, tick: &Tick, mask: u8) -> bool {
        let _ = self.buttons_released(tick, mask);
        true
    }

    /// `release_buttons`' wait: how many of its reads found a button of `mask` down.
    pub(crate) fn buttons_released(&mut self, tick: &Tick, mask: u8) -> u32 {
        let mut down = 0u32;
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons & mask == 0 {
                return down;
            }
            down = down.saturating_add(1);
            if tick.inputs.read_out(MOUSE_READ) {
                unported("a wait for the buttons' release read out (live: taken as let go)");
                self.mouse.let_go(&mut self.movement.buttons, mask);
                return down;
            }
        }
    }
}
