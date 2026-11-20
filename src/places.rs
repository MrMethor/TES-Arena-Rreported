//! The game's places: a level left (world_loop's loop ends with `world_flags` & 80h, `+0A3C5`), the game's loop over
//! places (`+00CAD`) taking the next by `location_kind`, and a town made and entered.
//!
//! The start dungeon's exit wall runs its leaving (DS:CD4E's task, `+044BD`): `world_flags` | 80h and the stores' and
//! guilds' lists deleted (`+1EE9F`). world_loop ends after `move_player`; enter_level's end and the start's
//! (`+00997`, `+00C98`) make the place a town; `+00CAD` makes the location's record again (`+15428`), its weather
//! (`+00F05`), the town (`+11BD2`) and enters it (`+00A83`).
//!
//! A town (`+11BD2`, with the record's place on the province's map as the random generator's seed, the old seed kept
//! and given back): its base map (the record's MIF, `load_level`), the map's raised walls set by the map's edges
//! (`+11EE9`); a grid of side × side blocks, six of them one each of the first six kinds (`+11DFE`: a random free
//! cell), the rest drawn by DS:3731's weights; each block a MIF of 20 × 20 cells (`+11CE2`: its kind's two letters,
//! "BD", a number and a letter for its turn, all random) whose FLOR, MAP1 and MAP2 are copied into the level's at the
//! block's place.

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

const DS: u32 = 0x3BA00;
/// `+11CE2`'s blocks: each kind's two letters (DS:3723) and how many there are (DS:36FE, words).
const BLOCK_CODES: u32 = DS + 0x3723;
const BLOCK_COUNTS: u32 = DS + 0x36FE;
/// `+11BD2`'s draw of the rest's kinds (DS:3731: the word the roll is at most, then the kind).
const BLOCK_DRAW: u32 = DS + 0x3731;
/// A block's cells a side.
const BLOCK: usize = 20;
/// The map's rows, in bytes (128 cells).
const ROW: u16 = 0x100;
/// The town's map's name for enter_level (DS:1385): `#`, which level_load doesn't load.
const NO_MIF: &[u8] = b"#";
/// `+00896`'s INF names, 8 bytes each: a town's by the weather and the climate (DS:3C98), the wilderness's (DS:3CF8).
const TOWN_INFS: u16 = 0x3C98;
const WILD_INFS: u16 = 0x3CF8;
/// The start dungeon's leaving, DS:CD4E's task (`+044BD`, as `+00B4F` sets it: its segment the code's).
pub(crate) const START_LEAVE: u32 = 0x0118_44BD;
/// `+1EE9F`'s files deleted as the start dungeon is left (DS:5CC4, DS:5CCB).
const LEFT_DELETED: [&str; 2] = ["EQ*.??", "GL*.??"];

/// What the game's loop over places keeps (the town's grid, the place's weather, the leaving's task).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Town {
    /// DS:486B: the town's blocks, side × side: 0 free, 1 reserved, else the block's kind + 2.
    #[serde(default)]
    pub grid: Vec<u8>,
    /// DS:4BD0: `location_kind` as `+00CAD` took it last.
    #[serde(default)]
    pub entered: u8,
    /// DS:0DA8: the climate's row of INFs (0, 4 or 8).
    #[serde(default)]
    pub climate_row: u16,
    /// DS:BB09: the place's weather (0 clear, 1, 2, 81h, 82h).
    #[serde(default)]
    pub weather: u8,
    /// DS:0F81, DS:0F82: the fog (2 more by night).
    #[serde(default)]
    pub fog: u8,
    #[serde(default)]
    pub fog2: u8,
    /// DS:CB66: the record's latitude.
    #[serde(default)]
    pub latitude: u16,
    /// DS:CB84: the INF's name read next (a DS offset; 0 the MIF's own).
    #[serde(default)]
    pub inf_at: u16,
    /// DS:CD4E: the task an exit wall up from the first level runs (a far pointer, 0 none).
    #[serde(default)]
    pub leave_task: u32,
    /// DS:3C87: the light's step outdoors (`light_by_hour`: DS:3D46's at dawn and dusk, A00h by night, FFFFh by day).
    #[serde(default)]
    pub light_step: u16,
}

impl Default for Town {
    fn default() -> Self {
        Town {
            grid: vec![0; crate::location::GRID],
            entered: 0,
            climate_row: 0,
            weather: 0,
            fog: 0,
            fog2: 0,
            latitude: 0,
            inf_at: 0,
            leave_task: 0,
            light_step: 0,
        }
    }
}

/// The exit wall walked into, as `wall_hit` (+0F76F) found it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Exit {
    /// LEVELUP from the first level: DS:CD4E's task.
    Leave,
    /// LEVELUP to the level above, LEVELDOWN to the next.
    Up,
    Down,
}

impl Arena {
    /// An exit wall's work (`wall_hit`, +0F778 on): leaving runs DS:CD4E's task with `level_number` one less (FFh) for
    /// it; a level's change isn't ported.
    pub(crate) fn exit_wall(&mut self, exit: Exit) {
        match exit {
            Exit::Leave => {
                if self.town.leave_task == START_LEAVE {
                    self.start_left();
                } else if self.town.leave_task != 0 {
                    unported("a level's leaving task other than the start dungeon's (DS:CD4E)");
                }
            }
            Exit::Up | Exit::Down => {
                unported("a level changed by its exit wall (ACD.EXE+0EBB5, DS:CD6E's task)");
            }
        }
    }

    /// `+044BD`, the start dungeon's leaving: `world_flags` | 80h (world_loop ends its loop); `+1EE9F`: with DS:0F76 the
    /// vision's flags (not ported), and the stores' and guilds' lists deleted (`+166D1`); `+244C9`: the EMS list
    /// (DS:0FF2, not ported).
    fn start_left(&mut self) {
        self.flags.world |= 0x80;
        for pattern in LEFT_DELETED {
            for name in rrc_runtime::original::saved_names(pattern) {
                if let Err(e) = rrc_runtime::original::delete(&name) {
                    unported(&format!("the start dungeon's files deleted: {e}"));
                }
            }
        }
    }

    /// world_loop's end as its loop ends (`+0A45D`): the level's segments let go (`+0C8FE`, `+0A5A0`); enter_level's
    /// (`+00AD7`): the automap's entry written if kept (`+2404C`), `interface_state` | 80h, DS:CD2A none, the palette
    /// faded to black (`+05E3E`, the presentation's), `+04EFD`; then its caller's: a dungeon's (`+00997`'s end: DS:CD32,
    /// DS:CD52 and DS:CD4E none, `player_state` & F7FFh), a new game's start (`+00C98`: `options` & FEh, the place a
    /// town); then the loop over places.
    pub(crate) fn level_left(&mut self, tick: &Tick) {
        self.map = None;
        self.floor = None;
        self.map2 = None;
        self.write_automap_entry();
        self.automap_file.kept = 0;
        self.interface.stale = true;
        self.drawn.push(crate::drawn::Drawn::Black);
        match self.level.location_kind {
            2 => {
                self.town.leave_task = 0;
                self.player.state &= 0xF7FF;
                if self.shake.options & 1 != 0 {
                    self.shake.options &= 0xFE;
                    self.level.location_kind = 0;
                } else {
                    self.player.state &= 0xFF7F;
                }
            }
            kind => {
                unported(&format!("a place of kind {kind} left (ACD.EXE+00ED5)"));
                return;
            }
        }
        self.places(tick);
    }

    /// `+00CAD`'s round: DS:0AB2 FFh, `moving_light_count` 0, `player_flags` & FDFFh, `options` & FEh, `level_number`
    /// 0, DS:4BD0 the place's kind, the music let go (`+2FE28`) and `song_playing` none; the game ended (`player_flags`
    /// & 8000h) or won (DS:05B1 & 100h) not ported; the light's table (`+0742C`, the presentation's); then the place:
    /// a town (0) made and entered.
    fn places(&mut self, tick: &Tick) {
        self.missiles.light_count = 0;
        self.player.flags &= 0xFDFF;
        self.shake.options &= 0xFE;
        self.level.number = 0;
        self.town.entered = self.level.location_kind;
        self.music_driver.stop_song();
        self.music.playing = 0xFFFF;
        if self.player.flags & 0x8000 != 0 {
            unported("the game ended in the loop over places (ACD.EXE+00CDF)");
            return;
        }
        match self.level.location_kind {
            0 => {
                self.location.kind = 0;
                self.player.state &= 0xFDFF;
                let id = if self.location.province == 8 {
                    0x100
                } else {
                    u16::from(self.location.id)
                };
                self.set_location(id);
                self.place_weather();
                self.make_town();
                self.enter_town(tick);
            }
            kind => unported(&format!("a place of kind {kind} entered (ACD.EXE+00D8F on)")),
        }
    }

    /// `+00F05`: the place's weather: DS:0DA8 the climate's row of INFs (0 for climates 1 and 4, 4 for 3 and 5, else
    /// 8), DS:CB66 the latitude, a random word (DS:A836); the weather where the place is (DS:0A5A's) as the fog (by
    /// it, the moons' phase or the word) and DS:BB09 (a desert's snow rain), the dark colours 70h; with BB09's 81h a
    /// roll for the thunder (`player_state` | 1); with fog by night more (DS:837A), and the dark colours 64h (FOG.LGT
    /// read: the presentation's); the palette (`+07534`, `+09B56`).
    fn place_weather(&mut self) {
        let climate = self.location.climate;
        self.town.climate_row = match climate {
            1 | 4 => 0,
            3 | 5 => 4,
            _ => 8,
        };
        self.town.latitude = self.location.latitude;
        let drawn = self.random.word();
        let weather = self
            .weather
            .get(usize::from(self.location.weather_at))
            .copied()
            .unwrap_or(0);
        let phase = u8::from(self.clock.day_cycle & 3 == 0);
        let (fog, kind) = match weather {
            0 => (0, 0),
            1 | 6 => (1, 1),
            2 => (phase, 0x81),
            3 => (phase, 0x82),
            4 => (1, 2),
            7 => (u8::from(drawn < 0x3E80), 2),
            5 => (1, 0x81),
            _ => (1, 1),
        };
        self.town.fog = fog;
        self.town.fog2 = fog;
        self.town.weather = kind;
        if climate == 3 && (kind == 0x82 || kind == 2) {
            self.town.weather = 0x81;
        }
        self.sight.dark = vec![0x70, 0x70];
        self.player.state &= !1;
        if kind == 0x81 && self.random.word() <= 0x5DC0 {
            self.player.state |= 1;
        }
        if fog != 0 {
            if self.clock.day_cycle & 8 != 0 {
                unported("the fog by night (DS:837A FFFFh)");
                self.town.fog |= 2;
                self.town.fog2 |= 2;
            }
            self.sight.dark = vec![100, 100];
        }
        let name = crate::texts::name(program().bytes(DS + 0x1304, 13));
        self.drawn.push(crate::drawn::Drawn::Palette(name));
    }

    /// `+11BD2`: the town made (see the module's top): `world_flags` | 8000h; the Imperial City's map loaded as it
    /// is.
    fn make_town(&mut self) {
        self.flags.world |= 0x8000;
        let seed = self.random.seed;
        if self.location.province == 8 {
            self.load_level();
            self.raised_walls();
            self.random.seed = seed;
            return;
        }
        self.random.seed = u32::from(self.location.x) << 16 | u32::from(self.location.y);
        let side = usize::from(self.location.side);
        let cells = side * side;
        self.town.grid.resize(crate::location::GRID.max(cells), 0);
        for cell in self.town.grid.iter_mut().take(cells) {
            if *cell != 1 {
                *cell = 0;
            }
        }
        let mut at = self.location.start;
        self.load_level();
        self.raised_walls();
        for kind in 0..6 {
            self.place_block(kind, cells);
        }
        let free = self.town.grid[..cells].iter().filter(|&&c| c == 0).count();
        if free == 0 {
            unported("a town with no free block for its draw (ACD.EXE+11C8E: 65536 rounds)");
        }
        let draw = program().bytes(BLOCK_DRAW, 30);
        for _ in 0..free {
            let roll = self.random.word();
            let kind = draw
                .chunks_exact(3)
                .find(|e| roll <= u16::from_le_bytes([e[0], e[1]]))
                .map_or(0, |e| e[2]);
            self.place_block(kind, cells);
        }
        for row in 0..side {
            for column in 0..side {
                let value = self.town.grid[row * side + column];
                self.read_block(value, at);
                at = at.wrapping_add(2 * BLOCK as u16);
            }
            at = at
                .wrapping_sub((side * 2 * BLOCK) as u16)
                .wrapping_add(ROW * BLOCK as u16);
        }
        self.random.seed = seed;
    }

    /// `+11DFE`: a random free cell of the grid (not above 0, signed) given `kind` + 2.
    fn place_block(&mut self, kind: u8, cells: usize) {
        loop {
            let cell = usize::from(self.random.word() % cells as u16);
            if (self.town.grid[cell] as i8) < 1 {
                self.town.grid[cell] = kind + 2;
                return;
            }
        }
    }

    /// `+11CE2`: a block of the grid's `value` (from 2) read at the map's byte offset `at`: its MIF's name (the kind's
    /// letters and BD, a random turn's letter, then a random number below the kind's count: above 9 two digits, else
    /// one, 0 as 1), its chunks after MHDR and LEVL: FLOR (0C00h and 0E00h as 0D00h, the page frame's segment
    /// added), MAP1 and MAP2 copied, 20 words a row.
    fn read_block(&mut self, value: u8, at: u16) {
        let Some(kind) = value.checked_sub(2) else { return };
        let p = program();
        let code = p.bytes(BLOCK_CODES + 2 * u32::from(kind), 2);
        let count = p.u16s(BLOCK_COUNTS + 2 * u32::from(kind), 1)[0];
        let turn = b'a' + (self.random.word() & 3) as u8;
        let mut number = self.random.word() % count;
        // The number drawn below the count, 0 named 1 (quirk `town_block_numbers`): each kind's last block never
        // built, its first twice as often; fixed, the number plus 1.
        if !rrc_runtime::keeps("town_block_numbers") {
            number += 1;
        }
        let (tens, units) = (number / 10, number % 10);
        let mut name = code.to_vec();
        name.extend_from_slice(b"bd");
        if number > 9 {
            name.extend([b'0' + tens as u8, b'0' + units as u8]);
        } else {
            name.push(if units == 0 { b'1' } else { b'0' + units as u8 });
        }
        name.push(turn);
        name.extend_from_slice(b".mif");
        let name = String::from_utf8_lossy(&name).to_string();
        let mif = match crate::texts::game_file(&name) {
            Ok(mif) => mif,
            Err(e) => {
                unported(&format!("a town's block: {e}"));
                return;
            }
        };
        // Past MHDR (6 and 3Dh) and LEVL's tag and length (6), the level's chunks.
        let body = mif.get(6 + 0x3D + 6..).unwrap_or(&[]);
        for (tag, chunk) in crate::new_game::chunks(body) {
            let words = block_words(&chunk);
            match &tag {
                b"FLOR" => {
                    let words: Vec<u16> = words
                        .iter()
                        .map(|&w| {
                            let w = if w == 0xC00 || w == 0xE00 { 0xD00 } else { w };
                            w.wrapping_add(crate::new_game::PAGE_FRAME)
                        })
                        .collect();
                    if let Some(floor) = self.floor.as_deref_mut() {
                        copy_block(floor, &words, at);
                    }
                }
                b"MAP1" => {
                    if let Some(map) = self.map.as_deref_mut() {
                        copy_block(map, &words, at);
                    }
                }
                b"MAP2" => match self.map2.as_deref_mut() {
                    Some(map2) => copy_block(map2, &words, at),
                    None => unported("a block's MAP2 with no second map (ACD.EXE+11E5A: segment 0)"),
                },
                _ => {}
            }
        }
    }

    /// `+11EE9`: the map's raised walls of kind 9 with 34h or 35h (`+0A5xx`, A5h above): by the map's edges, the
    /// first row's turned (80h), the last's as they are, the first column's 40h, else turned and C0h; with the
    /// weather's snow (DS:BB09 82h or 2) the walls of kind 8 whose texture is one of DS:C945's five, none.
    fn raised_walls(&mut self) {
        let width = crate::header_word(&self.level, 21);
        let depth = crate::header_word(&self.level, 23);
        let snow = self.town.weather == 0x82 || self.town.weather == 2;
        let Some(map) = self.map.as_deref_mut() else { return };
        for (i, cell) in map.iter_mut().enumerate().take(0x4000) {
            let w = *cell;
            if w & 0x8000 == 0 {
                continue;
            }
            let si = (2 * i as u16).wrapping_add(2);
            match w >> 12 {
                8 if snow => unported("a town's walls in the snow (ACD.EXE+11F14: DS:C945's five)"),
                9 => {
                    let low = w as u8;
                    if !(0x34..=0x35).contains(&low) {
                        continue;
                    }
                    let ax = (w & 0x3F) | 0xA500;
                    let mut al = (ax as u8) ^ 1;
                    let mut dl = 0x80u8;
                    if si > width.wrapping_mul(2) {
                        al ^= 1;
                        let limit = width
                            .wrapping_mul(2)
                            .wrapping_mul(depth)
                            .wrapping_sub(width)
                            .wrapping_sub(width);
                        dl = 0;
                        if si < limit {
                            dl = 0x40;
                            if width != 0 && si.wrapping_sub(2) % width != 0 {
                                if al & 0x3F != 0x33 {
                                    al ^= 1;
                                }
                                dl = 0xC0;
                            }
                        }
                    }
                    *cell = (ax & 0xFF00) | u16::from(al | dl);
                }
                _ => {}
            }
        }
    }

    /// `+00A83`: the town entered: `player_state` & F1FFh, DS:C8FC 0Dh and DS:C8FD 1, `world_flags` | 4; `+00896`: the
    /// INF by the weather and the climate (DS:CB84; the wilderness's by its own), and the citizens' pictures
    /// (`+017F9`, the presentation's); then enter_level with the map `#`.
    fn enter_town(&mut self, tick: &Tick) {
        self.player.state &= 0xF1FF;
        self.flags.world |= 4;
        let weather = u16::from(self.town.weather & 0x7F);
        let row = self.town.climate_row;
        if self.flags.world2 & 0x200 != 0 {
            self.town.inf_at = (((row >> 2) & 0xFF) * 3 + weather) * 8 + WILD_INFS;
        } else {
            let mut kind = weather;
            if self.town.weather & 0x80 != 0 && kind == 1 {
                kind = 3;
            }
            self.town.inf_at = (kind + row) * 8 + TOWN_INFS;
        }
        self.level.mif = NO_MIF.to_vec();
        self.enter_level(tick);
    }
}

/// A block's chunk decoded: its size and LZHUF (`+11DC8`, `+3137D`), 400 words.
fn block_words(chunk: &[u8]) -> Vec<u16> {
    let size = usize::from(u16::from_le_bytes([
        chunk.first().copied().unwrap_or(0),
        chunk.get(1).copied().unwrap_or(0),
    ]));
    let bytes = rrc_runtime::codecs::lzhuf(chunk.get(2..).unwrap_or(&[]), size);
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&w| u16::from_le_bytes(w))
        .collect()
}

/// A block's 20 × 20 words into a layer of 128-word rows from the byte offset `at`.
fn copy_block(layer: &mut [u16], words: &[u16], at: u16) {
    for row in 0..BLOCK {
        for column in 0..BLOCK {
            let to = usize::from(at.wrapping_add(row as u16 * ROW)) / 2 + column;
            if let (Some(cell), Some(&w)) = (layer.get_mut(to), words.get(row * BLOCK + column)) {
                *cell = w;
            }
        }
    }
}
