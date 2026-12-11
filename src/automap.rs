//! The automap (`automap_key`, ACD.EXE+2587A: M; `automap`, +02CFE): the level's map drawn around the view's
//! place, and its own loop (+02DB5, the sync point `automap_wait`): the screen copied, update_mouse, the special
//! input device's moves (+2F6A5, DS:8BEC), then the joystick's button 10h, Esc (`key_down[1]`) or a click on the
//! exit's area (F0h-120h, A4h-BBh) leave it; a click on one of five buttons (DS:66CA's rectangles, DS:66F2's
//! handlers) scrolls the view and draws it again, with no wait for the release (held, it scrolls on); a click
//! elsewhere outside towns and the wilderness begins a note (`automap_note`, +031FE; not ported). It changes no mapped state of its own: its view and
//! drawing are the presentation's (not drawn yet).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::commands::Commands;
use crate::drawn::Drawn;
use crate::{Arena, header_word, unported};

/// `automap_buttons` (DS:66CA): five rectangles (x0, y0, x1, y1), the compass's up, down, right, left, middle.
const BUTTONS: u32 = 0x420CA;
/// The exit's area.
const EXIT_X: (u16, u16) = (0xF0, 0x120);
const EXIT_Y: (u16, u16) = (0xA4, 0xBB);
/// Esc's key.
const KEY_ESC: usize = 1;
/// The seen record's size: 128 x 128 cells, a byte each.
pub const SEEN: usize = 0x4000;
/// Where the wilderness's grid is in the page frame as the seen record's context maps it (page 47h's 3000h: F000h).
const GRID_IN_FRAME: usize = 0xF000;
/// The end of the page frame's second page under the seen record's context (45h: `+24088`'s packing scratch).
const PACKED_END: usize = 0x8000;
/// `seen_marks` (DS:6674): the 9 x 9 cells around the view's and how well each is seen from it, by row.
const MARKS: u32 = 0x42074;

/// The automap while it shows: the level it began on (DS:A889, the level number put back as it closes) and the
/// place the map is centred on (`automap_view`, DS:126C and DS:126E: x and y as moved_position's). The port's
/// own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Automap {
    pub level: u8,
    pub view: (i16, i16),
}

/// A poll of the automap's loop.
enum Polled {
    Again,
    Closed,
}

impl Arena {
    /// `automap_key` (+2587A): the pointer off, the clip's bottom 199 and DS:A91C 200 for it, and `automap`:
    /// DS:A866/A865 from `exit_walls`, DS:A888 & FDh, the level noted, the view at the player's place, its
    /// pictures read and drawn (+03796, +0377D, +02F10: the presentation's), then its loop. True when it closed
    /// in this pass.
    pub(crate) fn open_automap(&mut self, tick: &Tick) -> bool {
        // +02D0F: the seen record written into the AUTOMAP file first (+24055).
        self.write_automap_entry();
        let mut automap = Automap {
            level: self.level.number,
            view: (self.moved.x as i16, self.moved.y as i16),
        };
        self.automap_clamp(&mut automap);
        self.automap = Some(automap);
        // The screen kept (+0A69E) and the palette (+06E3C), the palette faded to black (+05E3E, 12 steps); the map
        // drawn (+02F10), the buffer copied (+0946A) and the palette faded to the picture's (+05E3E, 12 steps).
        self.drawn.extend([Drawn::KeepScreen, Drawn::FadedOut(12)]);
        self.draw_automap();
        self.drawn.extend([Drawn::Copied, Drawn::Picture(PICTURE.into(), 0xA0)]);
        self.run_automap(tick, true)
    }

    /// A tick at the automap's wait: its poll, and on. True when it closed.
    pub(crate) fn automap_tick(&mut self, tick: &Tick) -> bool {
        if self.automap.is_none() {
            unported("a wait in the automap the port didn't open (a transplant into it)");
            return false;
        }
        self.run_automap(tick, false)
    }

    /// The automap's loop from its wait (reached in the pass: `arrived`, it is the next tick if the hit counts).
    fn run_automap(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        loop {
            if arrived {
                if self.arrives("automap_wait", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            match self.automap_poll(tick) {
                Polled::Again => arrived = true,
                Polled::Closed => {
                    self.close_automap();
                    return true;
                }
            }
        }
    }

    /// `+02DB5` once: the screen copied, update_mouse, the special device's moves (DS:8BEC: not ported), DS:6700
    /// 1, then the ways out, the buttons and a click on the map.
    fn automap_poll(&mut self, tick: &Tick) -> Polled {
        // The buffer copied to the screen (+0946A).
        self.drawn.push(Drawn::Copied);
        let commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        commands.mouse.update(&mut commands.movement.buttons, tick);
        if commands.joystick_button(0x10) {
            return Polled::Closed;
        }
        // +036B6: the pointer at the mouse, in the clip (the view's, its bottom 199 for the automap: +2587A).
        let rect = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0) as i16;
        self.drawn.push(Drawn::AutomapPointer((self.mouse.x, self.mouse.y), [rect(0), rect(1), rect(2), 199]));
        // +036B6: the pointer over the map (the presentation's).
        if tick
            .inputs
            .at_site("ACD.EXE+02E20")
            .u8_at("key_down", KEY_ESC)
            != 0
        {
            return Polled::Closed;
        }
        if self.movement.buttons & 3 == 0 {
            return Polled::Again;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if (EXIT_X.0..=EXIT_X.1).contains(&x) && (EXIT_Y.0..=EXIT_Y.1).contains(&y) {
            return Polled::Closed;
        }
        let rects = rrc_runtime::original::program().u16s(BUTTONS, 5 * 4);
        if let Some(button) = rects
            .chunks_exact(4)
            .position(|r| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3])
        {
            // Its handler (`automap_scroll`), then +0377D and +02F10 draw the map again.
            self.automap_scroll(button);
            self.draw_automap();
            return Polled::Again;
        }
        if self.level.location_kind != 4
            && !(self.flags.world & 4 != 0 && self.flags.world2 & 0x200 != 0)
        {
            unported("a note on the automap (automap_note, ACD.EXE+031FE)");
        }
        Polled::Again
    }

    /// The buttons' handlers (`automap_handlers`, DS:66F2: `automap_up`, `_down`, `_right`, `_left`, `_centre`): up and down a cell (DS:126E -/+ 80h), right and left
    /// (DS:126C -/+ 80h), and back to the player's place (moved_position's x and y); each then `automap_clamp`.
    fn automap_scroll(&mut self, button: usize) {
        let Some(mut automap) = self.automap.take() else {
            return;
        };
        let (x, y) = &mut automap.view;
        match button {
            0 => *y = y.wrapping_sub(0x80),
            1 => *y = y.wrapping_add(0x80),
            2 => *x = x.wrapping_sub(0x80),
            3 => *x = x.wrapping_add(0x80),
            _ => automap.view = (self.moved.x as i16, self.moved.y as i16),
        }
        self.automap_clamp(&mut automap);
        self.automap = Some(automap);
    }

    /// `mark_seen` (+03491), every world pass after the view's pick (+049D6), but at a location of kind 4 and in the
    /// wilderness: the 9 x 9 cells centred on the view's (`moved_position`'s x and y over 80h) raised to `MARKS`'
    /// values. The cells are offsets in a 16-bit register, from the view's row's start plus its column, less four
    /// rows and four columns: a cell past a row's end is the next row's start, and before it the row before's end.
    pub(crate) fn mark_seen(&mut self) {
        if self.level.location_kind == 4 || (self.flags.world & 4 != 0 && self.flags.world2 & 0x200 != 0) {
            return;
        }
        if self.automap_seen.len() < SEEN {
            self.automap_seen.resize(SEEN, 0);
        }
        let marks = rrc_runtime::original::program().bytes(MARKS, 81);
        let start = (self.moved.y & 0xFF80).wrapping_add((self.moved.x >> 7) & 0x7F).wrapping_sub(0x204);
        for (row, marks) in marks.chunks_exact(9).enumerate() {
            for (column, &mark) in marks.iter().enumerate() {
                let at = usize::from(start.wrapping_add(row as u16 * 0x80 + column as u16));
                if mark == 0 {
                    continue;
                }
                // Past the record (the offset wrapped at the map's first rows): the page frame's last 4 KB are the
                // wilderness's grid (page 47h's F000h), which the wilderness makes again before it reads it
                // (changes nothing). Past its end at the map's last rows (up to 4203h): the frame's second page
                // (45h), which holds FOG.TXT while `fog_texture` is its context (`+2CB48` read it there): its first
                // bytes raised, which the fog layer draws by until the file is read again. Without it there, what
                // the page holds is written over before anything reads it (`+2CB48`'s next read, or `+24088`
                // packing the record there, `+2425E`) and changes nothing: left out.
                let seen = if at >= GRID_IN_FRAME {
                    self.wild.grid.get_mut(at - GRID_IN_FRAME)
                } else if (SEEN..PACKED_END).contains(&at) {
                    if self.town.fog_texture != crate::fog::CONTEXT {
                        continue;
                    }
                    if self.town.fog_head.is_empty() {
                        self.town.fog_head = crate::fog::head();
                    }
                    self.town.fog_head.get_mut(at - SEEN)
                } else {
                    self.automap_seen.get_mut(at)
                };
                match seen {
                    Some(seen) if *seen < mark => *seen = mark,
                    Some(_) => {}
                    None => unported("mark_seen past the seen record (ACD.EXE+034DD at the map's edge)"),
                }
            }
        }
    }

    /// `automap_clamp` (+03796): in a level at least 60 cells wide and 42 deep (the level header's +21 and +23,
    /// DS:C357 and DS:C359), the view kept from 15 cells inside its west and 10 inside its south (F00h, A7Fh) to
    /// 30 and 21 short of the far edges (the width times 80h less E80h, the depth's less A00h; there one cell
    /// back). Signed, as the original compares.
    fn automap_clamp(&self, automap: &mut Automap) {
        let (width, depth) = (
            header_word(&self.level, 21) as i16,
            header_word(&self.level, 23) as i16,
        );
        if width < 0x3C || depth < 0x2A {
            return;
        }
        let (x, y) = &mut automap.view;
        *x = (*x).max(0xF00);
        *y = (*y).max(0xA7F);
        let far = (width << 7).wrapping_sub(0xE80);
        if *x >= far {
            *x = far.wrapping_sub(0x80);
        }
        let far = (depth << 7).wrapping_sub(0xA00);
        if *y >= far {
            *y = far.wrapping_sub(0x80);
        }
    }

    /// `+02EAA`: its memory freed, the screen and palette back (+0A7A0), DS:8F96 and DS:8F98 0, the level number
    /// as it began; `automap_key`'s clip back and pointer_drawn & FFFEh.
    fn close_automap(&mut self) {
        if let Some(a) = self.automap.take() {
            self.level.number = a.level;
        }
        // The palette faded to black (+05E3E, 12 steps), the screen back (+0A7A0) and copied (+0946A), the palette
        // faded back to the one kept.
        self.drawn.extend([Drawn::FadedOut(12), Drawn::ScreenBack, Drawn::Copied, Drawn::PaletteBack]);
    }

    /// `+02F10`: `automap.img` into the buffer (+02FFD, +0582C); but at a location of kind 3, the place's name
    /// (DS:0A22) centred on x 7Bh at y 19h in colour 74h, then on 79h at 17h in 18h, in `font_a.dat` (+05368); the
    /// cells (`+0377D`'s window: the view's place over 80h, less 1Eh columns and 15h rows); the notes (+032FE).
    fn draw_automap(&mut self) {
        let Some(automap) = &self.automap else { return };
        let origin = (
            (automap.view.0 as u16 >> 7).wrapping_sub(0x1E),
            (automap.view.1 as u16 >> 7).wrapping_sub(0x15),
        );
        self.drawn.push(Drawn::Picture(PICTURE.into(), 0x10));
        if self.level.location_kind != 3 {
            let name: Vec<u8> =
                (0x0A22..0x0A22 + 20).map(|at| self.saved.engine_byte(at)).take_while(|&b| b != 0).collect();
            for (x, y, colour) in [(0x7B, 0x19, 0x74), (0x79, 0x17, 0x18)] {
                self.drawn.push(Drawn::Centred { font: TITLE_FONT, text: name.clone(), x, y, colour });
            }
        }
        let camera = self.view_camera.as_ref().map_or((self.moved.x, self.moved.y), |c| (c.x as u16, c.y as u16));
        let wall = |i: usize| self.level.exit_walls.get(i).copied().unwrap_or(0);
        let cells = Cells {
            origin,
            size: (header_word(&self.level, 21), header_word(&self.level, 23)),
            camera: (camera.0 >> 7, camera.1 >> 7),
            angle: self.player.angle,
            wild: self.flags.world & 4 != 0 && self.flags.world2 & 0x200 != 0,
            seen: self.automap_seen.clone(),
            map: self.map.clone().unwrap_or_default(),
            floor: self.floor.clone().unwrap_or_default(),
            floor_limit: self.level.floor_limit,
            exits: (wall(0), wall(1)),
            special: self.level.special_walls.clone(),
            keeper: self.level.keeper_flat,
        };
        self.drawn.push(Drawn::AutomapCells(Box::new(cells)));
        if self.level.location_kind != 4 && !(self.flags.world & 4 != 0 && self.flags.world2 & 0x200 != 0) {
            self.automap_notes();
        }
    }

    /// `+032FE`: the level's notes, from its AUTOMAP entry's first half (64 of a place and 60 characters), those in
    /// the window drawn in `font_s.dat`: not ported; none kept is what the sessions have.
    fn automap_notes(&self) {
        let Ok(bytes) = rrc_runtime::original::saved(&self.automap_file.name()) else { return };
        let at = self.automap_file.at as usize + 4;
        let notes = bytes.get(at..at + 0x1000).unwrap_or(&[]);
        if notes.chunks_exact(0x40).any(|note| note[..2] != [0, 0]) {
            unported("a note on the automap drawn (ACD.EXE+032FE)");
        }
    }
}

/// The AUTOMAP file's entries: 16, each a level's key (`automap_key`, +0386F) and 2000h bytes, the level's seen
/// cells packed into the second 1000h, four a byte.
const ENTRY: usize = 0x2004;
const ENTRIES: usize = 16;
/// The seen values a cell's two bits stand for (DS:4730).
const UNPACKED: u32 = 0x3BA00 + 0x4730;

/// The running game's AUTOMAP file as the level entered keeps it: `automap_next_entry` (DS:5DA, the entry a new
/// level takes, round), `automap_entry_kept` (DS:6636: the level has its entry), `automap_entry_at` (DS:66C6, where in
/// the file), `automap_key` (DS:6637) and `automap_file_digits` (DS:6643, the name's two digits, the save slot's).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AutomapFile {
    pub next: u8,
    pub kept: u8,
    pub at: u32,
    pub key: u32,
    pub digits: u16,
}

impl AutomapFile {
    fn name(&self) -> String {
        let [tens, ones] = self.digits.to_le_bytes();
        format!("AUTOMAP.{}{}", char::from(tens), char::from(ones))
    }
}

impl Arena {
    /// `+24059`: the kind of map a place keeps: 0 none, all of it seen (a location of kind 4, the wilderness), 1 a
    /// town's, 2 a dungeon's.
    fn automap_kind(&self) -> u8 {
        if self.flags.world & 4 == 0 {
            if self.level.location_kind == 4 { 0 } else { 2 }
        } else if self.flags.world2 & 0x200 != 0 {
            0
        } else {
            1
        }
    }

    /// `+0386F`: the level's key in the AUTOMAP file: C0000000h with `options` bit 0; else the location's type (3 for
    /// a location of kind 3 indoors), province and level number in the top byte, its id in the next, and in a
    /// wilderness's dungeon (`player_state` 4000h) the grid's chunk it was entered from in the low word.
    pub(crate) fn automap_key(&self) -> u32 {
        if self.shake.options & 1 != 0 {
            return 0xC000_0000;
        }
        let kind = if self.flags.world & 4 == 0 && self.level.location_kind == 3 { 3 } else { self.location.kind };
        let top = (kind << 3).wrapping_add(self.location.province) << 3 | self.level.number;
        // +0387D: the chunk of the wilderness's grid the player left it from (DS:060C/060E's window, a chunk on where
        // the kept view, DS:0610/0612, was past 2000h), its x low and y high.
        let low = if self.player.state & 0x4000 != 0 {
            let k = |i: usize| self.wild.kept.get(i).copied().unwrap_or(0);
            let x = (k(0) as u8).wrapping_add(u8::from(k(2) >= 0x2000));
            let y = (k(1) as u8).wrapping_add(u8::from(k(3) >= 0x2000));
            u32::from(u16::from_le_bytes([x, y]))
        } else {
            0
        };
        u32::from(top) << 24 | u32::from(self.location.id) << 16 | low
    }

    /// `+03503`, as a level is entered, a game loaded or a town's game saved: the file's name from the save slot, the
    /// seen record cleared (+034F1), then by the place's kind (+24059): none, all of it seen (+03536, 15h); else the
    /// level's entry read (+03546), and a town's all seen too.
    pub(crate) fn automap_files(&mut self, tick: &Tick) {
        let slot = self.games.slot;
        self.automap_file.digits = u16::from_le_bytes([b'0' + slot / 10, b'0' + slot % 10]);
        self.automap_seen = vec![0; SEEN];
        let kind = self.automap_kind();
        if kind != 0 {
            self.read_automap_entry(tick);
        }
        if kind != 2 {
            self.automap_seen.fill(0x15);
        }
    }

    /// `+03546`: the level's entry in the AUTOMAP file, made if the file isn't there or isn't 20040h bytes long
    /// (`+0356C`, [`Arena::new_automap_file`]), found by its key, or else made in the next entry (zeros, the seen record
    /// cleared).
    fn read_automap_entry(&mut self, tick: &Tick) {
        use rrc_runtime::original::{saved, save};
        let file = &mut self.automap_file;
        if file.next >= ENTRIES as u8 {
            file.next = 0;
        }
        let name = file.name();
        let mut bytes = match saved(&name) {
            Ok(bytes) if bytes.len() == ENTRY * ENTRIES => bytes,
            _ => self.new_automap_file(tick),
        };
        let key = self.automap_key();
        let file = &mut self.automap_file;
        file.kept = 1;
        let found = (0..ENTRIES).find(|&i| bytes[i * ENTRY..i * ENTRY + 4] == key.to_le_bytes());
        match found {
            Some(i) => {
                file.at = (i * ENTRY) as u32;
                file.key = key;
                let packed = bytes[i * ENTRY + 0x1004..i * ENTRY + ENTRY].to_vec();
                self.automap_seen = unpack(&packed);
            }
            None => {
                let at = usize::from(file.next) * ENTRY;
                file.next = (file.next + 1) & 0x0F;
                (file.at, file.key) = (at as u32, key);
                bytes[at..at + 4].copy_from_slice(&key.to_le_bytes());
                bytes[at + 4..at + ENTRY].fill(0);
                self.automap_seen = vec![0; SEEN];
                // +03639: FOG.TXT to be read again at the fog layer's next pass (DS:837A FFFFh).
                self.town.fog_texture = crate::places::NO_FOG_TEXTURE;
            }
        }
        if let Err(e) = save(&name, &bytes) {
            unported(&format!("the AUTOMAP file written: {e}"));
        }
    }

    /// `+0356C`: a new AUTOMAP file, the 64 KB at `level_map_segment` from 0 written twice (FFFFh bytes each, `+03575`,
    /// `+0357D`), then its first 42h (`+03585`). At a new game's first level the segment is still 0, so the file is the
    /// machine's first 64 KB: the interrupt table, the BIOS's and DOS's data and the program's loaded code, which a
    /// later level's key can match in entries 1 to 15 (quirk `automap_new_file_low_memory`). The port doesn't model
    /// that memory: hook `automap_low_memory` gives it as the original's run held it. Without it (a port playing on its
    /// own) the port writes the map it keeps and zeros past it, noted. Fixed, the new file is zeros.
    fn new_automap_file(&self, tick: &Tick) -> Vec<u8> {
        let call = tick.inputs.next_call("automap_low_memory");
        if !rrc_runtime::keeps("automap_new_file_low_memory") {
            return vec![0; ENTRY * ENTRIES];
        }
        let mut memory = match call {
            Some(call) => call.memory().to_vec(),
            None => {
                unported(
                    "a new AUTOMAP file without the memory it is written from (ACD.EXE+0356C): the map the port keeps, zeros past it",
                );
                self.map.iter().flatten().flat_map(|w| w.to_le_bytes()).collect()
            }
        };
        memory.resize(0xFFFF, 0);
        [&memory[..], &memory[..], &memory[..0x42]].concat()
    }

    /// `+23FB3`: a place's name noted on the automap at cell (`x`, `y`): the 60 bytes from DS:7979 (the 48 formatted,
    /// `bar_pointer_shown`, which the mouse zones cleared with the mouse in the view, `+285E4`, and the program's
    /// bytes from DS:79AA, its texts) copied to DS:1044, and written into the level's entry of the AUTOMAP file (its first half
    /// after the key: 64 notes of the cell's two words and 60 bytes) in the first note whose x word is 0, none past
    /// 64; unless a note has the cell and the name already (`+23F1E`: the names compared to their NULs, case aside,
    /// `+09C30`). A note's x word 0 is a free one, so a place in the column 0 would be noted again: a town's door is
    /// never there (changes nothing).
    pub(crate) fn automap_note(&mut self, x: u16, y: u16) {
        use rrc_runtime::original::{program, save, saved};
        let mut note = self.formatted.0.clone();
        note.resize(crate::Formatted::SIZE, 0);
        // `bar_pointer_shown`: cleared, the button released in the view.
        note.push(0);
        note.extend(program().bytes(0x3BA00 + 0x79AA, 11));
        let name = self.automap_file.name();
        let Ok(mut bytes) = saved(&name) else {
            unported("a note written into an AUTOMAP file that isn't there (ACD.EXE+23FC2)");
            return;
        };
        let at = self.automap_file.at as usize + 4;
        if bytes.len() < at + 0x1000 {
            bytes.resize(at + 0x1000, 0);
        }
        let upper = |b: u8| if b.is_ascii_lowercase() { b - 0x20 } else { b };
        let same = |a: &[u8], b: &[u8]| {
            (0..).find_map(|i| {
                let (p, q) = (upper(a.get(i).copied().unwrap_or(0)), upper(b.get(i).copied().unwrap_or(0)));
                (p != q || p == 0).then_some(p == q)
            }) == Some(true)
        };
        let word = |bytes: &[u8], i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let noted = (0..64).map(|i| at + i * 0x40).any(|n| {
            word(&bytes, n) != 0 && (word(&bytes, n), word(&bytes, n + 2)) == (x, y) && same(&note, &bytes[n + 4..n + 0x40])
        });
        if noted {
            return;
        }
        let Some(n) = (0..64).map(|i| at + i * 0x40).find(|&n| word(&bytes, n) == 0) else { return };
        bytes[n..n + 2].copy_from_slice(&x.to_le_bytes());
        bytes[n + 2..n + 4].copy_from_slice(&y.to_le_bytes());
        bytes[n + 4..n + 0x40].copy_from_slice(&note);
        if let Err(e) = save(&name, &bytes) {
            unported(&format!("the AUTOMAP file written: {e}"));
        }
    }

    /// `+24088`, as the automap opens and before a game is saved or loaded: where the place keeps a map and its
    /// entry is kept, the seen record packed (+2425E) into the entry's second half.
    pub(crate) fn write_automap_entry(&mut self) {
        use rrc_runtime::original::{saved, save};
        if self.automap_kind() == 0 || self.automap_file.kept == 0 {
            return;
        }
        // +24098: the record is packed under FOG.TXT's EMS context, so the file is read again at the fog layer's next
        // pass (DS:837A FFFFh).
        self.town.fog_texture = crate::places::NO_FOG_TEXTURE;
        let name = self.automap_file.name();
        let Ok(mut bytes) = saved(&name) else {
            unported("the automap written into an AUTOMAP file that isn't there (ACD.EXE+240AE)");
            return;
        };
        let at = self.automap_file.at as usize + 0x1004;
        if bytes.len() < at + 0x1000 {
            bytes.resize(at + 0x1000, 0);
        }
        let mut seen = self.automap_seen.clone();
        seen.resize(SEEN, 0);
        bytes[at..at + 0x1000].copy_from_slice(&pack(&seen));
        if let Err(e) = save(&name, &bytes) {
            unported(&format!("the AUTOMAP file written: {e}"));
        }
    }
}

/// `+2425E`: four cells a byte, the first in the top two bits: 0 as 0, 7 as 1, 0Eh as 2, any other as 3.
fn pack(seen: &[u8]) -> Vec<u8> {
    seen.chunks_exact(4)
        .map(|cells| {
            cells.iter().fold(0u8, |byte, &cell| {
                let code = match cell {
                    0 => 0,
                    7 => 1,
                    0x0E => 2,
                    _ => 3,
                };
                byte << 2 | code
            })
        })
        .collect()
}

/// `+2428A`: each byte's four cells by DS:4730, its low two bits first, so each four come back reversed
/// (`automap_cells_reversed`); fixed, in the order `pack` packed them.
fn unpack(packed: &[u8]) -> Vec<u8> {
    let values = rrc_runtime::original::program().bytes(UNPACKED, 4);
    let reversed = rrc_runtime::keeps("automap_cells_reversed");
    packed
        .iter()
        .flat_map(|&byte| {
            let codes = [byte & 3, byte >> 2 & 3, byte >> 4 & 3, byte >> 6];
            let codes = if reversed { codes } else { [codes[3], codes[2], codes[1], codes[0]] };
            codes.map(|code| values[usize::from(code)])
        })
        .collect()
}

/// The automap's picture and fonts (`automap.img`, DS:6646; `font_a.dat`, DS:665D, the place's name; `font_s.dat`,
/// DS:6652, the notes').
pub const PICTURE: &str = "automap.img";
pub const TITLE_FONT: u32 = 0x3BA00 + 0x665D;

/// What `+02F10` draws the cells from: the cells' window (`A880`, `A882`: its first column and row), the level's size
/// (DS:C357, C359), the camera's cell as the view last walked (DS:CCA4, CCA6), `player_angle`, the wilderness's
/// way (+03161: not ported), the seen record, the map and floor layers, `floor_limit`, `exit_walls` (DS:A866, A865)
/// and `special_walls` (DS:C917).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cells {
    pub origin: (u16, u16),
    pub size: (u16, u16),
    pub camera: (u16, u16),
    pub angle: u16,
    pub wild: bool,
    pub seen: Vec<u8>,
    pub map: Vec<u16>,
    pub floor: Vec<u16>,
    pub floor_limit: u16,
    pub exits: (u8, u8),
    pub special: Vec<u8>,
    /// `keeper_flat` (DS:C943): the wilderness's tents and haystacks.
    #[serde(default)]
    pub keeper: u8,
}

/// The player's arrow (+24129).
const ARROW: u8 = 0x96;
/// A cell drawn whole in both passes (a special wall's, a door's of kind 0Bh).
const WHOLE: u8 = 0x4A;

impl Cells {
    /// `+0303C`: a cell's colour, or none (out of the level, not seen, or nothing drawn there).
    fn colour(&self, x: u16, y: u16) -> Option<u8> {
        if (x as i16) < 0 || (y as i16) < 0 || x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        if (x, y) == self.camera {
            return Some(ARROW);
        }
        let at = usize::from(y & 0xFF) << 7 | usize::from(x & 0x7F);
        let seen = self.seen.get(at).copied().unwrap_or(0);
        if seen == 0 {
            return None;
        }
        let dark = 0x15u8.wrapping_sub(seen);
        let word = self.map.get(at).copied().unwrap_or(0);
        let solid = (word as i16) > 0;
        let [low, high] = word.to_le_bytes();
        if (word as i16) >= 0 && high != low {
            return shade(0xF4, dark);
        }
        if (word as i16) < 0 {
            match word >> 12 {
                8 => {}
                9 if high & 1 != 0 => return None,
                9 | 0x0A => return Some(0x3F - (seen >> 1)),
                0x0B => return Some(WHOLE),
                _ => return None,
            }
        }
        // +030D3: by the floor layer.
        let floor = self.floor.get(at).copied().unwrap_or(0);
        if floor < self.floor_limit {
            if !solid {
                return None;
            }
            // +03825: an exit's wall, a special wall, or the wall's shade.
            let wall = (word & 0x3F) as u8;
            return Some(if wall == self.exits.1 {
                0x97
            } else if wall == self.exits.0 {
                0x95
            } else if self.special.contains(&wall) {
                WHOLE
            } else {
                0x3F - (seen >> 1)
            });
        }
        if floor == self.floor_limit {
            return shade(if solid { 0xF4 } else { 0xD4 }, dark);
        }
        shade(if floor == self.floor_limit.wrapping_add(0x100) { 0xB4 } else { 0x94 }, dark)
    }

    /// `+03161`: a cell's colour in the wilderness, seen or not (`automap_seen` isn't read): a wall (a word above 0)
    /// of special walls 1, 5, 8 or 9 (DS:C918, C91C, C91F, C920) 94h, another 30h; a flat (8xxxh) of `keeper_flat`
    /// 94h; else by the floor, whose words are its textures' segments in the page frame: the second texture's
    /// (DS:9030's frame and 100h) 30h, from `floor_limit` B4h, else none.
    fn wild_colour(&self, x: u16, y: u16) -> Option<u8> {
        if (x as i16) < 0 || (y as i16) < 0 || x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        if (x, y) == self.camera {
            return Some(ARROW);
        }
        let at = usize::from(y & 0xFF) << 7 | usize::from(x & 0x7F);
        let word = self.map.get(at).copied().unwrap_or(0);
        let texture = word as u8 & 0x3F;
        if (word as i16) > 0 {
            let special = [1, 5, 8, 9].iter().any(|&i| self.special.get(i) == Some(&texture));
            return Some(if special { 0x94 } else { 0x30 });
        }
        if word >> 12 == 8 && texture == self.keeper {
            return Some(0x94);
        }
        let floor = self.floor.get(at).copied().unwrap_or(0);
        if floor == crate::new_game::PAGE_FRAME + 0x100 {
            Some(0x30)
        } else if floor >= self.floor_limit {
            Some(0xB4)
        } else {
            None
        }
    }

    /// `+02F6D`, twice: the 60 by 42 cells at (25, 40) on, 3 by 3 pixels each, the columns from the window's last to
    /// its first; the first pass fills each cell, the second edges each with its neighbours' (+241E1). The player's
    /// cell is its arrow in both. In the wilderness (`+02F9E`) the colours are `+03161`'s, and one pass (`+02F30`).
    pub fn draw(&self, buffer: &mut [u8]) {
        for pass in 0..if self.wild { 1 } else { 2 } {
            for row in 0..0x2Au16 {
                let y = self.origin.1.wrapping_add(row);
                let base = 0x3219 + usize::from(row) * 0x3C0;
                for column in 0..0x3Cu16 {
                    let x = self.origin.0.wrapping_add(0x3B - column);
                    let at = base + usize::from(column) * 3;
                    let colour = if self.wild { self.wild_colour(x, y) } else { self.colour(x, y) };
                    match colour {
                        None => {}
                        Some(ARROW) => arrow(buffer, at, self.angle),
                        Some(colour) if pass == 0 || colour == WHOLE => fill(buffer, at, colour),
                        Some(colour) => edge(buffer, at, colour),
                    }
                }
            }
        }
    }
}

/// A shade of `base` `dark` steps darker, if it stays in base's 64 colours (compared signed, as the original does).
fn shade(base: u8, dark: u8) -> Option<u8> {
    let colour = base.wrapping_sub(dark);
    ((colour as i8) >= ((base & 0xC0) as i8)).then_some(colour)
}

/// A cell's 3 by 3 pixels in one colour (+02FD4).
fn fill(buffer: &mut [u8], at: usize, colour: u8) {
    for row in 0..3 {
        for x in 0..3 {
            if let Some(p) = buffer.get_mut(at + row * 0x140 + x) {
                *p = colour;
            }
        }
    }
}

/// The player's arrow (+24129), in colour 96h, by the angle's eighth (`player_angle` + 20h, of 200h).
fn arrow(buffer: &mut [u8], at: usize, angle: u16) {
    let points: &[(usize, usize)] = match (angle.wrapping_add(0x20) & 0x1FF) >> 6 {
        0 => &[(0, 1), (1, 2), (2, 1)],
        1 => &[(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)],
        2 => &[(1, 0), (0, 1), (1, 2)],
        3 => &[(1, 0), (2, 0), (0, 0), (0, 1), (0, 2)],
        4 => &[(1, 0), (0, 1), (2, 1)],
        5 => &[(0, 0), (1, 0), (2, 0), (2, 2), (2, 1)],
        6 => &[(1, 0), (2, 1), (1, 2)],
        _ => &[(2, 0), (2, 1), (0, 2), (1, 2), (2, 2)],
    };
    for &(x, y) in points {
        if let Some(p) = buffer.get_mut(at + y * 0x140 + x) {
            *p = ARROW;
        }
    }
}

/// `+241E1`: a cell's pixels in its colour, those at its edges blended with a neighbouring cell's pixel where they are
/// alike (+240F1); a corner tries a second neighbour where the first isn't. The middle is its colour.
fn edge(buffer: &mut [u8], at: usize, colour: u8) {
    let get = |buffer: &[u8], p: usize, offset: isize| buffer.get(p.wrapping_add_signed(offset)).copied().unwrap_or(0);
    // +240F1 at `p` with the neighbour's pixel: true where it blended.
    let mix = |buffer: &mut [u8], p: usize, neighbour: u8| -> bool {
        let blends = (neighbour as i8) >= 0x30
            && neighbour != ARROW
            && neighbour.wrapping_sub(0xF4) & 0x80 == 0
            && colour >> 5 == neighbour >> 5;
        if let Some(px) = buffer.get_mut(p) {
            *px = if blends { neighbour.wrapping_add(colour) >> 1 } else { colour };
        }
        blends
    };
    // A pixel from one neighbour, or where it isn't alike, the same pixel from a second.
    let corner = |buffer: &mut [u8], p: usize, first: isize, second: isize| {
        let n = get(buffer, p, first);
        if !mix(buffer, p, n) {
            let n = get(buffer, p, second);
            mix(buffer, p, n);
        }
    };
    let (row1, row2) = (at + 0x140, at + 0x280);
    corner(buffer, at, 0x13D, -0x27F);
    let n = get(buffer, at + 1, -0x27F);
    mix(buffer, at + 1, n);
    corner(buffer, at + 2, 0x144, 0x501);
    let n = get(buffer, row1, 0x13D);
    mix(buffer, row1, n);
    if let Some(p) = buffer.get_mut(row1 + 1) {
        *p = colour;
    }
    let n = get(buffer, row1 + 2, 0x144);
    mix(buffer, row1 + 2, n);
    corner(buffer, row2, 0x13D, 0x501);
    let n = get(buffer, row2 + 1, 0x501);
    mix(buffer, row2 + 1, n);
    corner(buffer, row2 + 2, 0x144, 0x501);
}
