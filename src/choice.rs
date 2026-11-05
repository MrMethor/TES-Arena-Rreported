//! Choice boxes (`choice_box`, ACD.EXE+11B4E: SI its title, BX its options' letters, DI its options' texts' near
//! pointers to a 0): while a button is down, update_mouse; the key queue emptied (+0710E); the title's and options'
//! boxes drawn (`+324BA`, flags 4006h, padding 5: the presentation's) and the mouse kept to the options' (+053AA);
//! update_mouse once (+3264E), then its poll (`+32658`, the sync point `choice_wait`) until an option is picked or
//! the box is cancelled. The rest's CAMP OPTIONS and the character's creation ask with it.

use rrc_runtime::Tick;

use crate::editor;
use crate::interface::{Font, TextBox};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The choice box's font (DS:1026's: the start-up's first, DS:3A7C) and its boxes' padding (+11B87's 5).
const FONT: u32 = 0x3F47C;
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

/// A choice box: its title, its options' letters and texts, the clip it is laid out in (`clip_rect`), and the
/// size of the tiles its boxes are made of (the tile set its caller made current, `+09AF8`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceBox {
    pub title: Vec<u8>,
    pub letters: Vec<u8>,
    pub options: Vec<Vec<u8>>,
    pub clip: [u16; 4],
    pub tile: (u16, u16),
}

/// A NUL-ended text of the program's, at `at` (linear in the image).
pub fn text(at: u32) -> Vec<u8> {
    let b = rrc_runtime::original::program().bytes(at, 64);
    b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
}

impl ChoiceBox {
    /// The box whose title, letters and options' pointers are at these places in the data segment (DS offsets);
    /// as many letters as options.
    pub fn in_program(title: u16, letters: u16, options: u16, clip: [u16; 4], tile: (u16, u16)) -> ChoiceBox {
        let program = rrc_runtime::original::program();
        let options: Vec<Vec<u8>> = program
            .u16s(DS + u32::from(options), 8)
            .iter()
            .take_while(|&&p| p != 0)
            .map(|&p| text(DS + u32::from(p)))
            .collect();
        ChoiceBox {
            title: text(DS + u32::from(title)),
            letters: program.bytes(DS + u32::from(letters), options.len()).to_vec(),
            options,
            clip,
            tile,
        }
    }

    /// `+324BA`'s layout: the title and options measured (`+09A0C`), their heights' sum centred down on row 100,
    /// and each box (`text_box`, in whole tiles, centred across, as wide as the widest measured: flags & 8) below
    /// the one before: the options' boxes (x, y, width, height).
    pub fn boxes(&self) -> Vec<[u16; 4]> {
        let font = Font::named(FONT);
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
            self.tile,
        );
        let mut y = title_box[1].wrapping_add(title_box[3]);
        self.options
            .iter()
            .map(|o| {
                let b = TextBox::rect(&font, o, (0, y), FLAGS, PADDING, self.clip, widest, self.tile);
                y = b[1].wrapping_add(b[3]);
                b
            })
            .collect()
    }
}

impl Arena {
    /// `choice_box` (+11B4E) to its poll: while a button is down, update_mouse; the key queue emptied; the boxes
    /// drawn (the presentation's), the mouse kept to the options' boxes (+053AA); update_mouse once before the
    /// poll's loop (+3264E). False when the late reads ran out in the release.
    pub(crate) fn open_choice(&mut self, tick: &Tick, b: &ChoiceBox) -> bool {
        if !self.release_buttons(tick, 3) {
            return false;
        }
        editor::empty_key_queue(tick);
        let boxes = b.boxes();
        if let (Some(first), Some(last)) = (boxes.first(), boxes.last()) {
            let height = last[1].wrapping_add(last[3]).wrapping_sub(first[1]);
            self.mouse.set_bounds(tick, (first[0], first[1]), (first[2], height));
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
                    let letter = if key.is_ascii_lowercase() { key - 0x20 } else { key };
                    b.letters.iter().position(|&l| l == letter).map(Some)
                }
                _ => None,
            };
            let Some(choice) = picked else {
                self.mouse.update(&mut self.movement.buttons, tick);
                return None;
            };
            choice
        };
        let (x, y) = (self.mouse.x, self.mouse.y);
        let _ = self.release_buttons(tick, 0xFF);
        (self.mouse.x, self.mouse.y) = (x, y);
        // +326EF: the whole screen's bounds (+053AA), then the click's row.
        self.mouse.set_bounds(tick, (0, 0), (0x140, 0xC8));
        if clicked {
            let below = b.boxes().iter().filter(|r| self.mouse.y >= r[1]).count();
            choice = below.checked_sub(1);
        }
        // +11BC2: the bounds 135h wide.
        self.mouse.set_bounds(tick, (0, 0), SCREEN_BOUNDS);
        editor::empty_key_queue(tick);
        while tick.inputs.at_site("ACD.EXE+11BB6").u8_at("key_down", KEY_ESC) != 0 {
            if tick.inputs.read_out("ACD.EXE+11BB6") {
                unported("the choice box's wait for Esc, which the original left otherwise");
                break;
            }
        }
        Some(choice)
    }

    /// update_mouse and the joystick's mouse until no button of `mask` is down (no sync point: the pass waits).
    /// False when the late reads ran out first.
    pub(crate) fn release_buttons(&mut self, tick: &Tick, mask: u8) -> bool {
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            if self.movement.buttons & mask == 0 {
                return true;
            }
            if tick.inputs.read_out(MOUSE_READ) {
                unported("a wait for the buttons' release, which the original left otherwise");
                return false;
            }
        }
    }
}
