//! What the screens' code drew in a pass, in order: the simulation records it as the original's code drew, and
//! the presentation draws it so (the off-screen buffer, the screen, the palette).

use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::listbox::Spec;

/// What a screen drew in a pass, in order (the scene's, unmapped): the presentation draws it so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Drawn {
    /// The slot list into the buffer (`+266E8`): `loadsave.img`, each name not empty over a cleared row
    /// (`+09A6E`, `+05364`); the buffer copied to the screen (`+09466`).
    Slots(Vec<u8>),
    /// A poll of `wait_for_click`: the pointer drawn at the mouse (`+077EC`), the buffer copied.
    Poll(u16, u16),
    /// The pointer taken off (`+0541E`).
    TakeOff,
    /// A rectangle filled with colour 0 (`+09A6E`): x, y, width, height.
    Clear(u16, u16, u16, u16),
    /// The editor's box kept from the buffer as it begins (`+08F2A`): x, y, width, height (the save screen's:
    /// in the menu's font, colour 0Fh).
    Keep(u16, u16, u16, u16),
    /// The same, in a font (its name's place) and a colour (DS:9288).
    EditorBox {
        at: (u16, u16),
        size: (u16, u16),
        font: u32,
        colour: u8,
    },
    /// A text box (`text_box`) drawn into the buffer over the buffer kept under it (flags & 1), in a font (its
    /// name's place), the tiles and a colour; and taken off again (`+0933C`).
    TextBox {
        text: Vec<u8>,
        flags: u16,
        padding: u16,
        font: u32,
        tiles: crate::interface::Tiles,
        colour: u8,
    },
    TextBoxEnd,
    /// The editor's text drawn over its box's background (`+0A0AE`), the buffer copied after it or not; the
    /// cursor where it is, for the blinks.
    Text {
        text: Vec<u8>,
        cursor: u16,
        copied: bool,
    },
    /// Polls of the editor's key wait, each the cursor's blink (`+0A0D9`, every 8th of `text_blink`'s count) and
    /// the buffer copied (`+0A18F`).
    Polls(u64),
    /// An arrow moved the cursor: `text_blink` 0 (`+0A005`, `+0A026`).
    Arrow,
    /// A message box (`+17308`) that doesn't wait (input_flags & 800h): its text, from the program's image, and
    /// its colour (DS:9288).
    Message(u32, u8),
    /// The palette black (`+16EF6`: DS:929E's 300h bytes 0, given to the DAC).
    Black,
    /// The buffer cleared to colour 0 (`+09426`).
    Cleared,
    /// The buffer copied to the screen (`+09466`; a dissolve's end, `+16937`, is the buffer too).
    Copied,
    /// The pointer taken off the screen where it was drawn (`+0541E`).
    PointerOff,
    /// A picture (`+056CC`, by `+17619` with flags | 4): the IMG named so drawn into the buffer at its place
    /// (`+0582C`) unless flags & 80h; with 40h the buffer copied to the screen (`+0946A`); its palette, if it has
    /// one and flags lack 10h, to the DAC (`+09B56`; with 20h faded to it, `+05E50`: its end).
    Picture(String, u16),
    /// A choice box's boxes drawn into the buffer (`+324BA`), each over the buffer kept under it (flags & 1).
    Choice(ChoiceBox),
    /// The choice box's boxes taken off the buffer (`+3270F`), the options' then the title's: what was under them
    /// put back (`+0933C`).
    ChoiceEnd,
    /// A choice box's poll (`+326A4`): the pointer drawn into the buffer at the mouse (`+05454`), the buffer copied
    /// to the screen (`+09466`), the pointer taken off the buffer again (`+0541E`).
    PointerPoll(u16, u16),
    /// The buffer kept whole (`+17074`: into DS:902E's segment), and put back.
    KeepBuffer,
    PutBackBuffer,
    /// A text centred on x (`+05364`) in the font named at the place given, in a colour (DS:9288).
    Centred {
        font: u32,
        text: Vec<u8>,
        x: u16,
        y: u16,
        colour: u8,
    },
    /// A list box set up (`+31CA8`): its list's region kept from the buffer (`+08F26`), and its bar's (`+32205`).
    ListOpen(Spec),
    /// Its input's end (`+31FE8`): the list's region put back, its rows from the top (each its text in the
    /// spec's colour, past the texts' count in +2Bh's), the selected row's colours remapped (`+32174`, DS:B80E)
    /// and the arrows' (DS:B90E); and its bar's thumb (`+3228F`).
    ListRows {
        spec: Spec,
        texts: Vec<Vec<u8>>,
        font: u32,
        colours: [u8; 5],
        rows: Vec<u16>,
        thumb: Vec<u16>,
    },
    /// Its end (`+31D63`): the list's region put back (the spec's flags & 1), and the bar's.
    ListEnd(Spec),
}
