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
    /// A rectangle filled with a colour (`+09A6E` with DS:9288 set for it): x, y, width, height, the colour.
    Fill(u16, u16, u16, u16, u8),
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
    /// name's place), the tiles and a colour, centred on the clip as its flags say; and taken off again (`+0933C`).
    TextBox {
        text: Vec<u8>,
        flags: u16,
        clip: [u16; 4],
        padding: u16,
        font: u32,
        tiles: crate::interface::Tiles,
        colour: u8,
        /// In the colour texts are drawn in as the last that set it left it (DS:9288), not `colour`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        current: bool,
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
    /// A message box (`+17308`) that doesn't wait (input_flags & 800h): its text, from the program's image, its
    /// colour (DS:9288) and the clip it is centred in (`clip_rect` then).
    Message(u32, u8, [u16; 4]),
    /// A show or a cinematic plays here (the scene's `story`, `cinematic`): what the pass drew before it is drawn
    /// first, what it drew after it after.
    Show,
    /// The palette black at once (DS:929E's 300h bytes 0 to the DAC, `+09B56`).
    Black,
    /// `+16EF6`: the palette faded to black in 8 steps (DS:929E's 300h bytes 0, `+05E3E`), the buffer and the screen
    /// cleared (`+16F19`).
    Darkened,
    /// A journey of so many days shown (`+2779C`, `+148B9`): `tamriel.mnu` (DS:6C35) into the buffer, its palette faded in
    /// over the black screen in 12 steps (`+056C8` with 24h), and for each day the next of `horse.dfa`'s first 11
    /// pictures (DS:4096, `+14A31`) over it, the buffer copied.
    Journey(u16),
    /// `+17498`: the provinces' map scrolled in under a scroll's top (`scroll`, a DFA), from DS:902E's page with the map
    /// and what is over it drawn in (`map`, `over`): `creation::map_scrolled`.
    MapScroll {
        scroll: String,
        map: String,
        over: String,
    },
    /// The palette faded to black (DS:929E's bytes 0, `+05E3E`) in so many steps, the screen kept.
    FadedOut(i16),
    /// The palette faded to the IMG's own (read after its picture, `+05E3E`) in so many steps: a screen of regions'
    /// set-up (`+31A24`) while DS:B7E4 is 0.
    FadedIn(String, i16),
    /// The buffer dissolved to the screen (`+16937`, the whole screen: `transitions::dissolve`), which F4's pixelation
    /// leaves out (`player_flags` & 2): recorded only where it runs. The buffer copied after it (`+09466`) is its own.
    Dissolve,
    /// The buffer dissolved to the screen in a rectangle (`+16937` with x, y, width and height:
    /// `transitions::dissolve_in`), recorded only where it runs, as `Dissolve`.
    DissolveIn([u16; 4]),
    /// The buffer cleared to colour 0 (`+09426`).
    Cleared,
    /// The buffer copied to the screen (`+09466`).
    Copied,
    /// The screen as it is while the original drew so many instructions of what comes next, which nothing else paced
    /// (Rrecreate D278).
    Stays(u64),
    /// So many of the buffer's rows copied to the screen from `top` (`+094EE`), as a loop that waits for nothing does each
    /// time round (a question's scroll held): a picture, there for as long as its round's `instructions` take.
    CopiedRows {
        top: u16,
        rows: u16,
        instructions: u64,
    },
    /// The pointer drawn into the buffer at the mouse, what is under it kept (`+05454`), the buffer not copied.
    PointerInto(u16, u16),
    /// The pointer taken off (`+0541E`): what was under it put back into the buffer, wherever it was drawn.
    PointerOff,
    /// The mouse zones' pointer on the screen itself at the mouse on the bar (`+286AF`'s `+077EC`, DS:A900 A000h), the
    /// screen under it kept, as a walk a screen paused goes on (`key_movement` after the world map a way out opened).
    BarPointer(u16, u16),
    /// A picture (`+056CC`, by `+17619` with flags | 4): the IMG named so drawn into the buffer at its place
    /// (`+0582C`) unless flags & 80h; with 40h the buffer copied to the screen (`+0946A`); its palette, if it has
    /// one and flags lack 10h, to the DAC (`+09B56`; with 20h faded to it in 12 steps, `+05E50`).
    Picture(String, u16),
    /// A choice box's boxes drawn into the buffer (`+324BA`), each over the buffer kept under it (flags & 1).
    Choice(ChoiceBox),
    /// The choice box's boxes taken off the buffer (`+3270F`), the options' then the title's: what was under them
    /// put back (`+0933C`).
    ChoiceEnd,
    /// A choice box's poll (`+326A4`): the pointer drawn into the buffer at the mouse (`+05454`), the buffer copied
    /// to the screen (`+09466`), the pointer taken off the buffer again (`+0541E`).
    PointerPoll(u16, u16),
    /// A screen of buttons' poll (`+17742`'s `+077EC`): the pointer taken off where it was, drawn into the buffer at
    /// the mouse with what is under it kept, the buffer copied; it stays there until `+0541E` takes it off, so a copy
    /// of the buffer before that (a message box's) shows it.
    PointerKept(u16, u16),
    /// The screen kept (`+0A69E`: the buffer written to a file, DS:BA3D) and the palette (`+06E38`: the DAC's, into
    /// DS:9A6E); the buffer read back (`+0A7A0`); the palette faded back to the one kept (`+05E3E` with 12 steps).
    KeepScreen,
    ScreenBack,
    PaletteBack,
    /// The level written away (`+0A611`): the screen kept (`+0A69E`), the palette into DS:A39E (`+06E3C`), apart from
    /// `KeepScreen`'s; and the palette faded back to that one (`+0A6B5`'s `+05E3E`).
    LevelKept,
    LevelPaletteBack,
    /// Lines (`+07338`, each from where the last ended) in a colour.
    Lines {
        colour: u8,
        lines: Vec<((u16, u16), (u16, u16))>,
    },
    /// `pointer_drawn` & FFFEh: the pointer forgotten where it was drawn, what is under it left.
    PointerForgotten,
    /// The main menu's round begun in the pass (`+010C9`), its picture copied to the screen, the pass ending at its
    /// wait before a poll (the player's death, `main_menu_again`): no pointer drawn yet.
    MainMenu,
    /// A raw block's pixels drawn at (x, y) over the buffer, its colour 0 too (`+05998`).
    Block { x: u16, y: u16, size: (u16, u16), pixels: Vec<u8> },
    /// An IMG drawn at (x, y) (`+05828` with its place set), the buffer not copied.
    PicturePlaced(String, u16, u16),
    /// An effect's panel kept (`+08F26` into a block: `+17A45`), and a figure's number's place put back from it
    /// (`+17E53`: 1Ah by 0Ch at the place given).
    PanelKept { at: (u16, u16), size: (u16, u16) },
    PanelCell(u16, u16),
    /// A text ending at x (`+09370`) in a font (its name's place) and a colour.
    RightText { font: u32, colour: u8, text: Vec<u8>, x: u16, y: u16 },
    /// A spell's page's name kept (`+18267`: (45h, 30h), 83h by 9, into the page's block) and put back (`+17F55`).
    NameKept,
    NameBack,
    /// The buffer written to MENU.$$$ (`+177A3`: DS:710A's name in the running files' folder, `+26814`, its 64000
    /// bytes, `+09DD2`), and read back (`+177B7`: PAL.COL's palette to the DAC, `+07530`, `+09B4E`; the pointer
    /// taken off, `+0541E`; the buffer copied, `+09466`).
    MenuKept,
    MenuBack,
    /// The buffer written to LOG.$$$ at a logbook's page (`+28206`: DS:78E7's name in the running files' folder,
    /// `+26814`, its 64000 bytes, `+09DD2`), and read back as a page is turned (`+28230`) and copied (`+09466`).
    LogKept,
    LogBack,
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
    /// Texts drawn (`+09E06`) at their places in a font (its name's place) and a colour.
    Texts {
        font: u32,
        colour: u8,
        texts: Vec<(u16, u16, Vec<u8>)>,
    },
    /// The character's figure (`+12707`): the body put over the buffer, its colour 0 left out (CHARSHET.$$$ read
    /// back, `+05B04`), then the face (SAVEFACE.$$$), the pants and the shirt as `+17619` with 0 draws them.
    Figure(crate::sheet_page::Figure),
    /// A palette file (`+12FD5`: `+07530` reads it, `+09B4E` gives it to the DAC).
    Palette(String),
    /// The services' bar kept (`+178CC`: (0Bh, 91h), 12Ah by 1Fh of the buffer, into DS:9030's page at 7530h), and
    /// put back (`+17900`: the pointer taken off, `+0541E`; the bar put back, `+0599C`; the buffer copied).
    BarKept,
    BarBack,
    /// An IMG drawn at (x, y) (`+164CE`: its place set, `+05828`), the buffer copied (`+09466`).
    PictureAt(String, u16, u16),
    /// A service's name over its banner (`+1653F`): in font_c.dat (DS:4B03; past 118h wide DS:102C's font), its
    /// width's sixteens of menu_ctr.img (DS:4AD8) from x A0h less half of them, menu_lft.img (DS:4AF1) 5 left of
    /// them and menu_rt.img (DS:4AE5) after, at the top; the name centred on x A0h at y 3 (4 in DS:102C's font) in
    /// colour 70h; the buffer copied.
    Banner(Vec<u8>),
    /// A raw picture's file (`+27295`: read whole, `size` its width and height) drawn centred on each place (half
    /// its size back, each half rounded down), colour 0 left out (`+05A66`, in the screen's clip).
    Icons { file: String, size: (u16, u16), at: Vec<(u16, u16)> },
    /// The buffer kept in page 4 as a province's map is drawn (`+270E6`), and put back at each of its rounds
    /// (`+27595`).
    RegionsKept,
    RegionsBack,
    /// A CIF's `index`-th IMG with its place set to (x, y) less half its size (each half rounded down), drawn
    /// (`+2768F`'s `+05828`).
    Marked { file: String, index: u8, x: u16, y: u16 },
    /// A rectangle of the buffer through a table (`+09D84`) that makes colour `from` colour `to`, the rest kept.
    Remapped { x: u16, y: u16, size: (u16, u16), from: u8, to: u8 },
    /// B, Q and X's map over the buffer (`+04F72`): the level's map, the moved position and the actors in use.
    MapOverlay { map: Vec<u16>, player: (u16, u16), actors: Vec<(u16, u16)> },
    /// A place's name over it (`+27595`): in DS:102C's font, at x less half its width (`+066F2`; 2 where that is
    /// negative, 13Eh less the width rounded down to even where it would reach 140h), in CEh a column right, then in
    /// DFh.
    PlaceName { text: Vec<u8>, x: u16, y: u16 },
    /// The sky's eight colours outdoors (`+22C81`, `+22D68`: `+09B52` from 1): DS:43C0's block's 24 bytes from `at`;
    /// with `file`, the colour file read into the block first (`+22D68`: `+07530`, then its first 24 again past its
    /// end). Without, the block as it is: the file read last, whatever DS:3C85 says since.
    SkyColours { file: Option<String>, at: u16 },
    /// One of the palette's colours set (`+09B52` with CX 1).
    Colour { index: u8, rgb: [u8; 3] },
    /// A question of the class's (`+2251A`): its first lines (to 8) written into context 3's page (DS:40F2, cleared:
    /// `+2260C`, at x 14h, 8 apart, in DS:102E's font and DS:9288 EEh); the scroll's frame (`+22671`: DS:129C's, of
    /// scroll01.dfa below 8, else scroll02.dfa, & 7) drawn at its place (`+05526`); the page's 3C00h bytes from `top`
    /// put into the buffer at its row 136, colour 0 left out.
    QuestionPage {
        lines: Vec<Vec<u8>>,
        top: u16,
        scroll: u16,
    },
    /// The light tables' buffer (3AAC:0240, `light_tables_buffer`) read: normal.lgt (DS:1A6D) by a level's defaults
    /// (`+00B89`) or the fog cleared (`+234CA`), fog.lgt (DS:1A78) by the fog put on (`+23576`); the light tables'
    /// block and the textures' pages are made from it (`+0AAA2`, `read_inf`'s `+0B174`) until the next read.
    LightTables {
        fog: bool,
    },
    /// A blended creature placed (`+25DCE`): the light tables' block's 15th and 16th tables (DS:CCC2's E00h and
    /// F00h) filled with DS:0F74 and DS:0F75, which its pixels of value 14 and 15 draw whatever is under them.
    BlendColours(u8, u8),
    /// The light tables' block's 14th table (DS:CCC2's D00h) made again: its first 16 entries zeros, as `+0AAA2`
    /// makes it (a level's load, `+0A561`; a game's, `+2640F`), or `dark_colours` as its others, as the fog cleared
    /// or put on fills it whole after (`+2350B`, `+235DD`): a flat's pixels of value 1 to 15 at the farthest light.
    DarkTable {
        filled: bool,
    },
    /// The arrows (`+12C35`: `updown.img` read whole into DS:902E's segment at 67B9h; `+12C94` puts its first 8 by
    /// 10h bytes over the buffer at (26h, y), colour 0 left out).
    Arrows(u16),
    /// The sheet's page kept (`+12BFE`: (0, 0), A7h by 9Fh, into DS:902E's segment in DS:1032's page) and put back
    /// (`+12DDD`); the arrows' column kept (`+12C35`: (26h, 30h), 8 by 48h, in page 5) and put back (`+12E05`).
    KeepPage,
    PagePutBack,
    KeepArrows,
    ArrowsPutBack,
    /// The equipment list's region kept as its page opens, after `equip.img` (`+130CA`: (0Ch, 2Fh), 92h by 58h, into
    /// DS:9030's segment at C350h), and put back as the selection moves (`+13B02`).
    KeepList,
    ListPutBack,
    /// The message's region below the list kept with it (`+130F2`: (0, 8Fh), ABh by 2Ch, page DS:1032, written to
    /// BACKMSG.$$$), and put back after a message (`+13B7A`).
    KeepMessage,
    MessagePutBack,
    /// The head's place kept from the body as `+143A9` drew it (`+143DD`: (DAh, 0), 4Ah by 37h, page 1) and put back
    /// (`+145D6`).
    KeepHead,
    HeadPutBack,
    /// The `n`-th face of the faces' file drawn at its place (`+05828`: no palette).
    Face(String, u8),
    /// A worn piece on the figure (`+138CD`), a magic one in its material's colours (`interface::piece`).
    Piece(crate::sheet_page::Piece),
    /// A rectangle of the buffer through a table of 256 colours (`+09D84`).
    Through {
        x: u16,
        y: u16,
        size: (u16, u16),
        table: Vec<u8>,
    },
    /// The automap's cells (`+02F10`'s two passes over them, into the buffer).
    AutomapCells(Box<crate::automap::Cells>),
    /// The automap's pointer at the mouse (`+036B6`), in the clip (left, top, right, bottom).
    AutomapPointer((u16, u16), [i16; 4]),
    /// The automap's pointer taken off (`+03698`): what was under it put back, DS:A888 & FDh.
    AutomapPointerBack,
    /// A message box waits here for a key or a click (played live: unanswered in the pass, `Arena::message_wait`):
    /// what was drawn after it shows once it is answered, a `message` tick.
    Wait,
    /// Played live, the pass stopped here, at a wait in its middle or past its work (`Live::stopped`, Rrecreate D273):
    /// what the screen shows until it goes on, whatever is drawn of the pass past it.
    Stops,
    /// The screen as it shows while a wait is answered in the pass (a message's key read late): a picture between
    /// ticks (Rrecreate D240), held from the copy before it.
    Held,
    /// The box tiles made current (`+09AF8`, DS:B038) where no box drawn in them follows: the presentation's
    /// `box_tiles`, which a box drawn in `CURRENT_TILES` takes (the tavern's refusal of a rest, `+1D333`).
    Tiles(crate::interface::Tiles),
    /// Where the command keys draw the compass (`+04D7C` at `+04957`, after the hotkeys): the presentation draws it
    /// from the scene, a message box shown before it (a building's greeting, `+04903`) first.
    Compass,
    /// Where the weapon's code (`+038CE`) has drawn the weapon (`+03B8E`) and goes on with the blow: a message box
    /// shown after it (a capture's, `+2B1ED`) is drawn over the weapon's picture, a building entered by a bashed wall
    /// (`+03DCB`) darkens the screen after it.
    Weapon,
    /// Where the hotkeys began (`+25520`, after the weapon's picture `+0493A`), recorded when one showed a message box
    /// (a refusal's, `+1730C`): it is drawn over the weapon's picture, as one after `Weapon`.
    Hotkeys,
    /// `+15E6F`'s copy (`+09466`): a room's rest's hours drawn in the status line (the scene's `rest`) and the buffer
    /// copied to the screen, before its message box: drawn with the box that follows it.
    RestShown,
    /// Where a pass of the world's draws its view next, after the actors' and the missiles' steps: a message box shown
    /// before it (an artifact a creature's blow broke, a job's person an arrow captured) is over the buffer and the
    /// screen as the last pass left them. Listed only after such a box.
    ViewNext,
    /// The view as world_loop's top finds it (its place, the light, the flags): a level's first pass draws from it.
    ViewStart {
        camera: crate::view::Camera,
        sight: crate::Sight,
        flags: crate::Flags,
        /// `liquid_seen` as the pass began, when it drew the view before the level was entered (a door's way out:
        /// world_loop's top, `+0DEA8` under the floor when nonzero); none when it drew none.
        #[serde(default)]
        before: Option<u8>,
    },
    /// The interface drawn again (`interface_redraw` +04DD6): the clip the whole screen (`+09A9C`); `p1.img` read
    /// whole into the buffer from row 147 (DS:B7C0); with `no_spells`, `nospell.img` read whole and put at (5Bh, B1h), 19h by 13h
    /// (`+295DA`); the name's first word at (11h, 9Ah) in DS:102E's font in F0h (`+1650C`); the status (`+04E81`:
    /// `status.cif`'s n-th IMG at its place); the portrait (`+146A0`: the faces' file's n-th face at (0Eh, A6h));
    /// the buffer copied; the gauges, on the screen and in the buffer (`+290B8`).
    Interface {
        no_spells: bool,
        name: Vec<u8>,
        status: u8,
        faces: String,
        face: u8,
        gauges: [u16; 6],
    },
}

impl Drawn {
    /// Whether it shows picture after picture, or waits: a pass that drew it goes on later than it began.
    pub(crate) fn takes_time(&self) -> bool {
        matches!(
            self,
            Drawn::Darkened
                | Drawn::MapScroll { .. }
                | Drawn::Journey(_)
                | Drawn::FadedOut(_)
                | Drawn::FadedIn(..)
                | Drawn::Dissolve
                | Drawn::DissolveIn(_)
                | Drawn::PaletteBack
                | Drawn::LevelPaletteBack
                | Drawn::Show
        )
    }
}
