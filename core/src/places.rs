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
//! (`+11EE9`); a grid of side Ã— side blocks, six of them one each of the first six kinds (`+11DFE`: a random free
//! cell), the rest drawn by DS:3731's weights; each block a MIF of 20 Ã— 20 cells (`+11CE2`: its kind's two letters,
//! "BD", a number and a letter for its turn, all random) whose FLOR, MAP1 and MAP2 are copied into the level's at the
//! block's place.

use rrc_runtime::original::program;
use rrc_runtime::{Tick, keeps};
use serde::{Deserialize, Serialize};

/// What a level read behind the view takes the original (`level_stairs`), in instructions: over the 53 passes of the
/// sessions that take stairs without a song started, 4.7 to 10.3 million past their session's middle pass by the level, 6.7 in the
/// middle.
const LEVEL_READ: u64 = 6_700_000;

use crate::{Arena, unported};

const DS: u32 = 0x3BA00;
/// A palace's text when it is closed (`+040DA`).
const PALACE_CLOSED: u32 = 0x88D0;
/// `+11CE2`'s blocks: each kind's two letters (DS:3723) and how many there are (DS:36FE, words).
/// Where the floor's block starts in the map's segment (quirk `snow_flats_read_past_the_map`): past the map's
/// 8000h bytes and the heap's paragraph before the next block.
const SNOW_FLOOR: u16 = 0x8010;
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
/// The start dungeon's leaving, DS:CD4E's task (`+044BD`, as `+00B4F` sets it: its segment the code's).
pub(crate) const START_LEAVE: u32 = 0x0118_44BD;
/// A dungeon's and a building's leaving (`+00B15` sets it: `+04537`).
pub(crate) const DUNGEON_LEAVE: u32 = 0x0118_4537;
/// The player's cell's text, DS:CD52's task (`+00628`: `+00B15`, `+00B4F` and `+009FA` set it, their segment the
/// code's); the view runs it while its segment is set (`+0A8EF`).
pub(crate) const CELL_TEXT_TASK: u32 = 0x0118_0628;
/// DS:876E: the buildings' MIFs' names by kind from 1 (`%s%d.mif`, DS:871C).
const BUILDINGS: u32 = DS + 0x876E;
/// DS:1351: where `+0506D` writes a building's MIF's name (DS:0D58 points at it).
const INTERIOR_NAME: u16 = 0x1351;
/// `+1EE9F`'s files deleted as the start dungeon is left (DS:5CC4, DS:5CCB).
const LEFT_DELETED: [&str; 2] = ["EQ*.??", "GL*.??"];

/// What a place comes back to as it is left (`Arena::place_caller`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caller {
    /// A game loaded from the main menu: the loop over places' `+00ED5` alone (quirk `menu_load_place_end_skipped`).
    Loaded,
    /// start_game's call of the start dungeon (`+00C95`): `+00C98`, without `+00ED5`.
    Start,
    /// The loop's call of a town (`+00D86`), of the wilderness (`+00DBC`): no tasks let go at their end.
    Town,
    Wild,
    /// Its call of any other place (`+00E2F`, `+00E7A`, `+00EB2`), whose ends are alike.
    Place,
}

/// The return addresses that tell the callers (`place_frames`).
const CALLERS: [(u16, Caller); 3] = [(0x0C98, Caller::Start), (0x0D89, Caller::Town), (0x0DBF, Caller::Wild)];

/// `place_frames` in a game loaded from the main menu until its first place is left: `+0A264`'s far return, by
/// DS:BA7A (0118h:0EBBh a dungeon's, `+26509`; the port tells the kinds by DS:4BD0), over the load screen's.
pub(crate) const LOADED_FRAMES: [u16; 4] = [0x0EBB, 0x0118, 0x11A7, 0x0118];

/// What the game's loop over places keeps (the town's grid, the place's weather, the leaving's task).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Town {
    /// DS:486B: the town's blocks, side Ã— side: 0 free, 1 reserved, else the block's kind + 2.
    #[serde(default)]
    pub grid: Vec<u8>,
    /// DS:3C8B: the sky's colours' step (`+22C81`: by `time_of_day`, 3 bytes each); DS:3C85: the colours' file
    /// (DS:42AD daytime.col, DS:42A2 dreary.col in bad weather; 0 none read). The presentation's colours by them.
    #[serde(default)]
    pub sky_step: u16,
    #[serde(default)]
    pub sky_file: u16,
    /// DS:3C89: the sky's dither's file as `+22C81` read it last into DS:CD04's segment (its name's DS offset:
    /// 428Bh dither.img before noon, 4296h dither2.img after; FFFFh none since `+0068A`): the segment keeps the last
    /// one read, so after a journey the view is drawn with it until the next light by the hour.
    #[serde(default)]
    pub sky_dither: u16,
    /// DS:4BD0: `location_kind` as `+00CAD` took it last.
    #[serde(default)]
    pub entered: u8,
    /// The horizon's pictures (`+231F9`).
    #[serde(default)]
    pub horizon: crate::outdoors::Horizon,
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
    /// DS:194D, DS:194F (`fog_drift`): the fog layer's drift, x and y, 4 more each at a pass that draws it (`+05104`);
    /// nothing sets them back.
    #[serde(default)]
    pub fog_drift: [u16; 2],
    /// DS:837A (`fog_texture`): FOG.TXT's EMS context while it holds the texture (11h, `+2CB48` reads the file
    /// into it), FFFFh to read it again (the fog by night, a new AUTOMAP entry, the automap packed under that context).
    #[serde(default = "no_fog_texture")]
    pub fog_texture: u16,
    /// FOG.TXT's first bytes as EMS handle 1's page 45h holds them (E000:4000 under context 11h, `fog_texture_head`):
    /// the file's as `+2CB48` read it, raised by `mark_seen` at the map's last rows past the seen record (`+034DD`).
    /// Empty: the file's own.
    #[serde(default)]
    pub fog_head: Vec<u8>,
    /// DS:CB66: the record's latitude.
    #[serde(default)]
    pub latitude: u16,
    /// DS:CB84: the INF's name read next (a DS offset; 0 the MIF's own).
    #[serde(default)]
    pub inf_at: u16,
    /// DS:CD4E: the task an exit wall up from the first level runs (a far pointer, 0 none).
    #[serde(default)]
    pub leave_task: u32,
    /// DS:CD52 (`cell_text_task`): the task the view runs for the player's cell's text (`CELL_TEXT_TASK`, 0 none),
    /// set and cleared with `leave_task`.
    #[serde(default)]
    pub cell_text_task: u32,
    /// DS:0D48: the kind of the building entered (1 a palace, 2 a house, 3 a noble's, 4 a tavern, 5 a temple, 6 an
    /// equipment store, 7 a mages' guild).
    #[serde(default)]
    pub building: u8,
    /// DS:0FF0: the building's song (a DS offset of its name).
    #[serde(default)]
    pub building_song: u16,
    /// DS:0FCE, DS:0FD0: where in the town the building was entered from (the view's place), 0 none.
    #[serde(default)]
    pub back: Vec<u16>,
    /// DS:0D58: the MIF of the building the loop over places enters next (a DS offset: DS:1351's), 0 none.
    #[serde(default)]
    pub interior_at: u16,
    /// DS:1351: that MIF's name.
    #[serde(default)]
    pub interior: Vec<u8>,
    /// DS:0FD2: the special wall clicked (`view_faced` as it was).
    #[serde(default)]
    pub door: u16,
    /// DS:191F: a building's greeting due (the command keys show it, `+04903`).
    #[serde(default)]
    pub greeting: u8,
    /// DS:137F: the service whose door was entered by day or whose screen runs (4 a tavern, 5 a temple, 6 an
    /// equipment store, 7 a mages' guild, 1 a palace), FFh none: `+168F8` sets it at the door, each service's menu
    /// again, its close FFh.
    #[serde(default = "no_service")]
    pub service: u8,
    /// DS:430F: the town's song plays (`+22E00` sets it; the music outdoors waits for its end).
    #[serde(default)]
    pub song_on: u8,
    /// DS:3C87: the light's step outdoors (`light_by_hour`: DS:3D46's at dawn and dusk, A00h by night, FFFFh by day).
    #[serde(default)]
    pub light_step: u16,
    /// `+157FF`'s lists: the taverns' (DS:1AB5's), the equipment stores' (DS:1008's) and the temples' (DS:1004's)
    /// doors, each its cell (y << 8 | x, little-endian) and two draws (its name's parts); their counts (DS:1387,
    /// DS:138B, DS:1389: the doors found, at most what the blocks' headers count); the mages' guild's door (DS:138D)
    /// and the palace's (DS:138F), the first in the map.
    #[serde(default)]
    pub lists: TownLists,
}

/// The town's lists of its services (`+157FF`): the port's own but their counts and the two doors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TownLists {
    pub taverns: Vec<[u8; 4]>,
    pub stores: Vec<[u8; 4]>,
    pub temples: Vec<[u8; 4]>,
    pub tavern_count: u16,
    pub store_count: u16,
    pub temple_count: u16,
    pub guild_door: u16,
    pub palace_door: u16,
}

/// DS:137F with no service.
pub const NO_SERVICE: u8 = 0xFF;

fn no_service() -> u8 {
    NO_SERVICE
}

/// DS:837A as the program starts, and once FOG.TXT is to be read again.
pub const NO_FOG_TEXTURE: u16 = 0xFFFF;

fn no_fog_texture() -> u16 {
    NO_FOG_TEXTURE
}

impl Default for Town {
    fn default() -> Self {
        Town {
            grid: vec![0; crate::location::GRID],
            sky_step: 0,
            sky_file: 0,
            sky_dither: 0,
            entered: 0,
            horizon: crate::outdoors::Horizon::default(),
            climate_row: 0,
            weather: 0,
            fog: 0,
            fog2: 0,
            fog_drift: [0; 2],
            fog_head: Vec::new(),
            fog_texture: NO_FOG_TEXTURE,
            latitude: 0,
            inf_at: 0,
            leave_task: 0,
            cell_text_task: 0,
            building: 0,
            building_song: 0,
            back: vec![0; 2],
            interior_at: 0,
            interior: vec![0; 13],
            door: 0,
            greeting: 0,
            service: NO_SERVICE,
            song_on: 0,
            light_step: 0,
            lists: TownLists::default(),
        }
    }
}

/// The exit wall walked into, as `wall_hit` (+0F76F) found it, or a special wall clicked (`+043DC`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Exit {
    /// LEVELUP from the first level: DS:CD4E's task.
    Leave,
    /// LEVELUP to the level above, LEVELDOWN to the next.
    Up,
    Down,
    /// A special wall faced and clicked: its place in `special_walls`, and the faced cell (`view_faced`).
    Special(u8, u16),
    /// A house's or a noble's door clicked (`+042B4`, `+042C3`): its kind, the cell, and what its lock came to (the
    /// lock's text or the pilfering's shown already when not open).
    House(u8, u16, crate::clicks::Building),
}

/// DS:130C: the arrival's text's file (`+27867` writes it, the command keys read it back, `+04B05`).
pub(crate) const ARRIVAL_FILE: &str = "entercty.$$$";

/// `+28F72`: the entry of a town's list whose cell is the faced one's, among the first `count` (quirk
/// `faced_door_past_its_list_count`; fixed, every door the list holds). From a count of 0 its `loop` would go on
/// through the list's whole segment: noted.
fn faced_entry(list: &[[u8; 4]], count: u16, (x, y): (u8, u8)) -> Option<[u8; 4]> {
    let count = if rrc_runtime::keeps("faced_door_past_its_list_count") {
        if count == 0 {
            unported("a faced door looked up in a town's list of no count: through its segment (ACD.EXE+28F72)");
        }
        usize::from(count)
    } else {
        list.len()
    };
    list.iter().take(count).find(|e| e[..2] == [x, y]).copied()
}

impl Arena {
    /// An exit wall's work (`wall_hit`, +0F778 on): leaving runs DS:CD4E's task with `level_number` one less (FFh) for
    /// it; a level's change isn't ported.
    /// `+28E75`: the right button released with a cell faced (`view_faced`). In the wilderness, a wall of one texture
    /// (its map word positive, its bytes alike) that is a special wall (DS:C917's 16, the last when none) the table
    /// DS:67FE gives 4 or 5: "%nt" (DS:7ACF) or "%tem" (DS:7ACA) copied into DS:7979 (`+09CA0`) and filled
    /// (`+2DA2A`). In a town, the door looked up among the taverns', then the temples', then the stores' first count
    /// (`+28F72`; quirk `faced_door_past_its_list_count`) and named into DS:7979 (`+1FE79`, `+1FEFE`, `+1FF66`), or
    /// a wall of the guild's texture (`special_walls[2]`) named "Mages Guild" (DS:7AD3); then noted on the automap
    /// at its cell (`+23FB3`). Either in the status line for 14h passes.
    pub(crate) fn faced_named(&mut self, tick: &Tick, faced: u16) {
        let word = self.map.as_ref().and_then(|m| m.get(usize::from(faced >> 1))).copied().unwrap_or(0);
        let [low, high] = word.to_le_bytes();
        if self.flags.world2 & 0x200 != 0 {
            if (word as i16) <= 0 || high != low {
                return;
            }
            let walls = &self.level.special_walls;
            let index = (0..16).find(|&i| walls.get(i) == Some(&(low & 0x3F))).unwrap_or(15);
            let kind = program().bytes(0x3BA00 + 0x67FE + index as u32, 1)[0];
            if kind == 0xFF || kind == 2 {
                return;
            }
            let code: &[u8] = if kind == 5 { b"%tem" } else { b"%nt" };
            self.formatted.write(code);
            let text = self.codes_filled(tick, code, &crate::codes::Codes::default());
            self.status_formatted(text, 0x14);
            return;
        }
        if self.flags.world & 4 == 0 {
            return;
        }
        let (x, y) = ((faced as u8) >> 1, (faced >> 8) as u8);
        let lists = self.town.lists.clone();
        let looked = |list: &[[u8; 4]], count: u16| faced_entry(list, count, (x, y));
        let name = if let Some(e) = looked(&lists.taverns, lists.tavern_count) {
            self.place_name(0, &e)
        } else if let Some(e) = looked(&lists.temples, lists.temple_count) {
            self.place_name(1, &e)
        } else if let Some(e) = looked(&lists.stores, lists.store_count) {
            // +1FF66: DS:8A52 and 8A54 the entry's cell, its two parts, a space between, their codes filled with no
            // citizen (DS:CB5E FFFFh while they are).
            self.codes_kept.seeds = (u16::from(e[0]), u16::from(e[1]));
            let name = crate::codes::store_name(e[2], e[3]);
            self.formatted.write(&name);
            let codes = crate::codes::Codes { record: 0xFFFF, ..Default::default() };
            self.codes_filled(tick, &name, &codes)
        } else if Some(&(low & 0x3F)) == self.level.special_walls.get(2) {
            crate::choice::text(0x3BA00 + 0x7AD3)
        } else {
            return;
        };
        self.status_formatted(name, 0x14);
        self.automap_note(u16::from(x), u16::from(y));
    }

    pub(crate) fn exit_wall(&mut self, exit: Exit, tick: &Tick) {
        match exit {
            Exit::Leave => {
                // +0F791: the level one less (FFh) for DS:CD4E's task, one more again after it.
                self.level.number = self.level.number.wrapping_sub(1);
                match self.town.leave_task {
                    START_LEAVE => self.start_left(),
                    DUNGEON_LEAVE => self.dungeon_left(tick),
                    0 => {}
                    _ => unported("a level's leaving task the port doesn't know (DS:CD4E)"),
                }
                self.level_back(1);
            }
            Exit::Up | Exit::Down => self.level_stairs(exit == Exit::Down, tick),
            Exit::Special(index, cell) => {
                // +28C16: the handler runs inside the view's click, before `+28CAC` writes `view_click` from the
                // mouse: a box it waits in (a palace closed for the night) moves the mouse first. The click wrote it
                // where it is the mouse's place now.
                let at = |m: &crate::Mouse| vec![m.x.wrapping_add(4), m.y.wrapping_add(4)];
                let wrote = self.view.click == at(&self.mouse);
                self.special_wall(index, cell, tick);
                if wrote {
                    self.view.click = at(&self.mouse);
                }
                self.door_clicked();
            }
            Exit::House(kind, cell, lock) => {
                self.house_door(kind, cell, lock, tick);
                self.door_clicked();
            }
        }
    }

    /// wall_hit's way up (`+0F7A6`, the level number not the first) or down (`+0F83A`): DS:CD6E's task (`+051B8`), the
    /// level one less or one more (down past the dungeon's levels, the header's +19: DS:CD4E's task, the leaving,
    /// and the number as it was), the level read (`+0EBB5`), `level_changed` 1, DS:A850 FFFEh, the view turned round
    /// (`player_angle` + 100h), the planes' tables (`+0DA8E`), the INF if DS:CB84 names one, the buttons let go.
    fn level_stairs(&mut self, down: bool, tick: &Tick) {
        // The view this pass drew (before move_player) had the level as it is now.
        if self.level_drawn.is_none() {
            self.level_drawn = Some(Box::new(crate::LevelDrawn {
                level: self.level.clone(),
                map: self.map.clone(),
                floor: self.floor.clone(),
                map2: self.map2.clone(),
            }));
        }
        self.level_change_task();
        if down {
            let next = self.level.number.wrapping_add(1);
            if u16::from(next) >= crate::header_word(&self.level, 19) {
                // +0F842: the level one more for DS:CD4E's task, one less again after it.
                self.level.number = next;
                match self.town.leave_task {
                    START_LEAVE => self.start_left(),
                    DUNGEON_LEAVE => self.dungeon_left(tick),
                    _ => unported("a level's leaving task the port doesn't know (DS:CD4E)"),
                }
                self.level_back(0xFF);
                return;
            }
            self.level.number = next;
        } else {
            self.level.number = self.level.number.wrapping_sub(1);
        }
        let info = self.level_read();
        self.level.changed = 1;
        self.player.angle = self.player.angle.wrapping_add(0x100) & 0x1FF;
        let rows = self.level.table_rows(self.steps.bob);
        self.level.tables.build(self.flags.world, self.moved.z, self.player.angle, self.level.wall_height, rows);
        // +0F87F: the INF DS:CB84 names: a town's, or the level's INFO (DS:E2BE, which `read_level_chunks` names when
        // DS:CB84 named none).
        if self.town.inf_at != 0 {
            self.read_inf();
        } else if let Some(name) = info {
            self.read_inf_named(name);
        }
        let _ = self.release_buttons(tick, 0xFF);
        self.level_changed_task(tick);
        tick.inputs.worked_for(LEVEL_READ);
    }

    /// `+044D7`, DS:C3B8's task (world_setup's) after a level's change: the missiles none (`+2A9DF`: each record's
    /// passes 0, `missile_count` 0, DS:0D5A 0, each active spell's +0Ah bit 0 cleared), DS:7A46 0, each enemy not
    /// gone let go (`+0269E`: its record's flags' low byte cleared) and gone (4000h); its states (`+29C5C`), and as
    /// a dungeon's level entered from `+237D0`; the automap's entry (`+0368E`); then the player out of a door or wall
    /// (`+02631`).
    fn level_changed_task(&mut self, tick: &Tick) {
        crate::death::missiles_none(&mut self.missiles, &mut self.spells.active);
        let creatures = self.creatures.as_deref_mut().unwrap_or(&mut []);
        for actor in self.actors.iter_mut().skip(15).take(8) {
            if actor.flags & 0x4000 == 0 {
                if crate::creatures::released(creatures, &mut self.saved.enemies, &mut self.spells.status, actor.data) {
                    self.interface.stale = true;
                }
                actor.flags |= 0x4000;
            }
        }
        self.quest_states_read();
        self.dungeon_level_rest();
        self.automap_entry_again(tick);
        self.into_cell_middle();
    }

    /// `+0368E`: the automap's entry written and let go (`+2404C`), the level's taken (`+03503`): at a level's change,
    /// and as the Crystal Tower is entered (`+047BC`), whose entry `enter_level`'s `+03503` took at level 0 before
    /// `load_level` took its MHDR's starting level.
    pub(crate) fn automap_entry_again(&mut self, tick: &Tick) {
        self.write_automap_entry();
        self.automap_file.kept = 0;
        self.automap_files(tick);
    }

    /// `+051B8`, DS:CD6E's task (world_setup's) as a level is changed: the fog cleared (`+234CA`), a quest dungeon's
    /// level's texts and locks kept (`+29C0E`), DS:3C82 0.
    fn level_change_task(&mut self) {
        self.fog_cleared();
        self.quest_states_written();
        // +051C2: the cell's message's passes (`message_timer`) none.
        self.message.timer = 0;
    }

    /// `+0EBB5`: `level_text_count` 0; a made dungeon's level made (DS:CD32's task, `+02957`); else the MIF's level
    /// `level_number` read (`read_level_chunks`) and DS:CD32's task (`+00B0B`: the lights from the map, `walk_accel`
    /// 0).
    /// The level's INFO chunk's name, read into DS:E2BE where DS:CB84 named no INF (`+0EA7B`), is returned.
    fn level_read(&mut self) -> Option<Vec<u8>> {
        self.level.text_count = 0;
        let mut info = None;
        if self.level.mif_name().first() == Some(&b'#') {
            self.made_level();
            return info;
        }
        let name = crate::texts::name(self.level.mif_name());
        match crate::texts::game_file(&name) {
            Ok(mif) => {
                let (width, depth) = (
                    usize::from(crate::header_word(&self.level, 21)),
                    usize::from(crate::header_word(&self.level, 23)),
                );
                let levels: Vec<Vec<u8>> = crate::new_game::chunks(&mif)
                    .into_iter()
                    .filter(|(tag, _)| tag == b"LEVL")
                    .map(|(_, body)| body)
                    .collect();
                match levels.get(usize::from(self.level.number)) {
                    Some(levl) => {
                        for (tag, body) in crate::new_game::chunks(levl) {
                            if &tag == b"INFO" && self.town.inf_at == 0 {
                                info = Some(crate::to_nul(&body).to_vec());
                            }
                            self.level_chunk(&tag, &body, width, depth);
                        }
                    }
                    None => unported("a MIF without the level's LEVL"),
                }
            }
            Err(e) => unported(&format!("the level's MIF: {e}")),
        }
        self.lights_from_map();
        self.movement.accel = 0;
        info
    }

    /// `+0445E`, after any special wall's handler: `active_npcs` 0, so the command keys make the town's citizens
    /// again (`+04A7A`): a locked door clicked moves them all (quirk `door_click_replaces_citizens`); fixed, only as
    /// the place is left.
    fn door_clicked(&mut self) {
        if rrc_runtime::keeps("door_click_replaces_citizens") || self.flags.world & 0x80 != 0 {
            self.counts.npcs = 0;
        }
    }

    /// `+04ACD` (command_keys, after `+04A7A`): outside the wilderness, with `player_state` & 100h (a journey's
    /// arrival, `+27867`) past the level's third pass, that cleared and the arrival's text (read from its file,
    /// `+07428`) in a message box (`+0965E`) that waits for a key or a button (`message_wait`, +16E76);
    /// `interface_state` | 80h, DS:1404 5 (`quest_countdown`).
    pub(crate) fn arrival_told(&mut self, tick: &Tick) {
        if self.flags.world2 & 0x200 != 0 || self.player.state & 0x100 == 0 || self.clock.frames <= 3 {
            return;
        }
        self.player.state &= 0xFEFF;
        // +04B05 (+07428): the text read back from its file (DS:130C's, which `+27867` wrote) into DS:10A8, to its 0.
        let text = match rrc_runtime::original::saved(ARRIVAL_FILE) {
            Ok(bytes) => crate::to_nul(&bytes).to_vec(),
            Err(e) => {
                unported(&format!("the arrival's text's file: {e}"));
                Vec::new()
            }
        };
        // +0965E with CX 7 (kept, centred both ways) and DX 5 in the clip as the pass left it (the view's).
        let r = &self.level.view_rect;
        let clip = [0, 1, 2, 3].map(|i| r.get(i).copied().unwrap_or(0));
        self.drawn.extend([
            crate::drawn::Drawn::TextBox {
                text,
                flags: 7,
                clip,
                padding: 5,
                font: crate::sheet_page::FONT,
                tiles: crate::interface::MARBLE,
                colour: 0x60,
                current: false,
            },
            crate::drawn::Drawn::Copied,
        ]);
        let (answered, waited) = crate::clicks::key_or_click_waited(&mut self.mouse, &mut self.movement, tick);
        // The box as copied while waited on, before the pass's interface: a picture between ticks (Rrecreate D269:
        // mapsearch's tick 104, the arrival at Winterhold over the black view, 275 refreshes).
        if answered && waited {
            self.drawn.push(crate::drawn::Drawn::Held);
        }
        // The button that answered it is still down: the pass's clicks take it on the view (quirk
        // arrival_box_click_acts); fixed, its release waited for (+08FC4) as a message box does.
        if !rrc_runtime::keeps("arrival_box_click_acts") {
            let _ = self.release_buttons(tick, 0xFF);
        }
        self.interface.stale = true;
        self.quest_countdown = 5;
    }

    /// `+04A7A` (command_keys): in a town by day (`time_of_day` 110h to 2F0h), not peaceful, with no NPC and no enemy
    /// actor in use, the citizens made again (15 of speed 10, `+01793`; their pictures `+017F9`, the presentation's;
    /// the wilderness's not ported). A game just loaded has `enemies_in_use` 0 until the next pass counts them, so
    /// the citizens and their pictures come over enemies awake (quirk `load_citizens_over_guards`; fixed, none
    /// while an enemy isn't gone).
    pub(crate) fn citizens_again(&mut self) {
        let c = &self.counts;
        if c.npcs != 0 || c.enemies_in_use != 0 || self.level.peaceful != 0 || self.flags.world & 4 == 0 {
            return;
        }
        if self.enemies_gone() != 8 && !rrc_runtime::keeps("load_citizens_over_guards") {
            return;
        }
        if !(0x110..=0x2F0).contains(&self.clock.time_of_day) {
            return;
        }
        // In the wilderness 7, where the view's chunk has people (+21808), else none.
        let count = if self.flags.world2 & 0x200 == 0 {
            0x0F
        } else if self.wild_peopled() {
            7
        } else {
            return;
        };
        let view = (self.moved.x, self.moved.y);
        let (mut listed, mut played) = (Vec::new(), Vec::new());
        self.creatures_seen(view, &mut listed, &mut played).place_citizens(count, 0x0A);
    }

    /// `level_number` put back by `by` (wrapping) after the leaving task: at once, or as the world map it opened
    /// closes.
    fn level_back(&mut self, by: u8) {
        match &mut self.world_map {
            Some(w) if w.from_dungeon => w.level_back = by,
            _ => self.level.number = self.level.number.wrapping_add(by),
        }
    }

    /// `+04537`, a building's or a dungeon's leaving: a quest dungeon's level's texts and locks kept (`+29C0E`, with
    /// `level_number` one more for it: the leaving left it one less); a building's (`location_kind` 4), or with
    /// `player_state` & 80h, `world_flags` | 80h; with 4000h, that cleared and the same; else (`+04563`) the world
    /// map from where the dungeon is (the level's map kept, `+0A611`; DS:1A81 1 meanwhile, unmapped): the pass waits
    /// in it, and as it closes with a journey `world_flags` | 80h (DS:C994 1, unmapped), else the level goes on.
    fn dungeon_left(&mut self, tick: &Tick) {
        self.level.number = self.level.number.wrapping_add(1);
        self.quest_states_written();
        self.level.number = self.level.number.wrapping_sub(1);
        if self.level.location_kind == 4 || self.player.state & 0x80 != 0 {
            self.flags.world |= 0x80;
        } else if self.player.state & 0x4000 != 0 {
            self.player.state &= 0xBFFF;
            self.flags.world |= 0x80;
        } else {
            // +04565 (+0A611): the palette and the screen kept, for `+0A6B5` as the map closes; +04568 (+0A606): the
            // clip the pass's view_clip kept back.
            self.drawn.push(crate::drawn::Drawn::KeepScreen);
            self.clip = self.clip_kept.clone();
            self.world_map(tick);
            if let Some(w) = &mut self.world_map {
                w.from_dungeon = true;
            }
        }
    }

    /// `+043DC`'s handler for the special wall at `index` of `special_walls`, faced at `cell`: DL a hash of the cell
    /// (its bits turned by 4, its own xor'ed, the low byte modulo 8), DS:0FD2 the cell; a town's (DS:898B): the
    /// houses' (1Fh, 24h, 29h) and the nobles' (36h) entered, the shops, the temples, the guilds, the taverns and the
    /// palace by their hours (not ported), the gates out to the wilderness (`gate_clicked`); the wilderness's, `wild_wall`.
    fn special_wall(&mut self, index: u8, cell: u16, tick: &Tick) {
        let hash = ((cell.rotate_right(4) ^ cell) & 0xFF) % 8;
        self.town.door = cell;
        if self.flags.world & 4 == 0 {
            // Indoors (DS:89CB): every special wall the way out, +044BD (as the start dungeon's leaving).
            self.start_left();
            return;
        }
        if self.flags.world2 & 0x200 != 0 {
            self.wild_wall(index, hash, tick);
            return;
        }
        if matches!(index, 7 | 8) {
            self.gate_clicked();
            return;
        }
        match index {
            0 => self.service_door(0x87D5, 6, 4, hash, tick),
            // +1D988: the room's file read (`+1D98C`), then as a service's.
            1 => {
                self.room_file_read();
                let song = if (self.random.word() as i16) < 0 { 0x87FA } else { 0x87E2 };
                self.service_door(song, 4, 2, hash, tick);
            }
            2 => self.service_door(0x87C9, 7, 1, hash, tick),
            3 => self.service_door(0x87BE, 5, 3, hash, tick),
            // +04192: a palace's door: the Imperial palace's (`imperial_palace_door`); else as a service's, its
            // greeting's key 0, its song DS:87B3, kind 1, its hash the place's word at its record's +31h (DS:0A53)
            // modulo 3 (+04270).
            11..=13 if self.location.province == 8 => self.imperial_palace_door(tick),
            11..=13 => {
                let g = |i: usize| self.location.global.get(i).copied().unwrap_or(0);
                let word = (g(0) >> 8) | ((g(1) & 0xFF) << 8);
                self.service_door(0x87B3, 1, 0, word % 3, tick);
            }
            _ => {}
        }
    }

    /// The wilderness's handlers (DS:894B) for the special wall at `index`: 1 a crypt (`+04360`: kind 8) and 5 a
    /// tower (`+04374`: kind 0Bh), DS:191F 0 and the song DS:8805, through `+04054`; 2 a house (`clicks.rs`); 3 a
    /// tavern and 4 a temple as a town's; 6 and 7 the town's gates (`+0429B`): `world_flags` | 80h, `world_flags2` &
    /// FDFFh, `location_kind` 0, the view's rectangle cleared and the buffer copied; 8 and 9 a dungeon (`+008EC`): the
    /// window kept (`+21C8C`), `player_state` | 80h, `world_flags` | 80h, `world_flags2` & FDFFh, `location_kind` 3;
    /// the rest nothing.
    fn wild_wall(&mut self, index: u8, hash: u16, tick: &Tick) {
        match index {
            1 | 5 => {
                self.town.greeting = 0;
                let kind = if index == 1 { 8 } else { 0x0B };
                self.building_named(0x8805, kind, hash);
                if !self.open_now(kind) {
                    self.building_closed(kind, tick);
                    return;
                }
                self.building_entered(tick);
            }
            // +042D2 as a town's tavern's: +1D988's room file read, `player_state` & 4000h not set yet (+00DCE sets
            // it as the wilderness's loop ends), so under the name the last town's taverns' list gives (quirk
            // wild_inn_room_file_town_name; fixed, the chunk's, as the room is written inside).
            3 => {
                if rrc_runtime::keeps("wild_inn_room_file_town_name") {
                    self.room_file_read();
                } else {
                    self.room_file_read_as(self.wild_name_seed());
                }
                let song = if (self.random.word() as i16) < 0 { 0x87FA } else { 0x87E2 };
                self.service_door(song, 4, 2, hash, tick);
            }
            4 => self.service_door(0x87BE, 5, 3, hash, tick),
            6 | 7 => {
                self.flags.world |= 0x80;
                self.flags.world2 &= 0xFDFF;
                self.level.location_kind = 0;
                // +042AD: the view's rectangle cleared in the buffer (+04EFD) and the buffer copied (+0946A).
                let r = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
                let (x, y) = (r(0), r(1));
                let (w, h) = (r(2).wrapping_sub(x).wrapping_add(1), r(3).wrapping_sub(y).wrapping_add(1));
                self.drawn.extend([crate::drawn::Drawn::Clear(x, y, w, h), crate::drawn::Drawn::Copied]);
            }
            8 | 9 => self.wild_dungeon_entered(),
            _ => {}
        }
    }

    /// `+008EC`: a dungeon of the wilderness's entered (a special wall 8 or 9, a den's flat clicked): the window kept
    /// (`+21C8C`), `player_state` | 80h, `world_flags` | 80h, `world_flags2` & FDFFh, `location_kind` 3; the loop's
    /// top makes it.
    pub(crate) fn wild_dungeon_entered(&mut self) {
        self.wild_left();
        self.player.state |= 0x80;
        self.flags.world |= 0x80;
        self.flags.world2 &= 0xFDFF;
        self.level.location_kind = 3;
    }

    /// `+04054` with the building's song and kind (DS:0FF0, DS:0D48): DS:191D 0; its MIF's name (`+0506D`: the
    /// kind's name, a palace's by the place's kind, and the hash + 1, at DS:1351); a house or a noble's entered
    /// (`+050A9`; the others by their hours, `+168F8`, not ported): `player_flags` & F7FFh, the music let go
    /// (`+0418C`), the fade (`+16EF2`, the presentation's), the automap's entry written (`+24055`), `location_kind` 4,
    /// DS:0FCE/0FD0 the player's place (move_player's moved_position), `world_flags` | 80h, DS:0D58 the name's, and the automap's entry let go
    /// (`+2404C`).
    /// A house's or a noble's door (`+042B4`, `+042C3`: the song DS:87ED, the kind) through `+04054`: the name, then
    /// (`+050A9`'s carry for 2 and 3) opened by the lock's mode (the walker's `+0414E`): `+040FD`, the door's sound
    /// (15h at the player's cell), DS:191F 0, DS:191D 1, then entered; else the lock's text was shown.
    fn house_door(&mut self, kind: u8, cell: u16, lock: crate::clicks::Building, tick: &Tick) {
        let hash = ((cell.rotate_right(4) ^ cell) & 0xFF) % 8;
        self.town.door = cell;
        self.building_named(0x87ED, kind, hash);
        match lock {
            crate::clicks::Building::Open => self.lock_opened(tick),
            crate::clicks::Building::Shut => {}
            // +040C9: a pilferer caught (`+03EBE`).
            crate::clicks::Building::Caught => self.crime(),
        }
    }

    /// `+03DCB`: a wall bashed open outside (`combat`'s `wall_bashed`: `player_flags` | 800h, `view_faced` its cell)
    /// acts as one clicked (`+043B1`, the walker's `faced_wall`), its handler after it (`exit_wall`). Both read
    /// `moved_position` (DS:C3D0: `+043D4`, `+04130`), inside move_player the copy of `player_position` the walker
    /// works on as `player.position`, here after it the view's place: the two are swapped for them. `+043B1` refuses
    /// a cell whose corner is over 220 from there (the wall to the west or the north, the view at the cell's far side,
    /// or across a corner): 800h stays set, and the next lock of a building tried opens at once (quirk
    /// `bash_open_flag_kept`; fixed, 800h taken off again).
    pub(crate) fn wall_bashed_open(&mut self, tick: &Tick) {
        std::mem::swap(&mut self.player.position, &mut self.moved);
        let (mut played, mut exit, mut paused) = (Vec::new(), None, None);
        self.walker(&mut played, &mut exit, &mut paused).faced_wall();
        match exit {
            Some(exit) => self.exit_wall(exit, tick),
            None => {
                if !rrc_runtime::keeps("bash_open_flag_kept") {
                    self.player.flags &= !0x800;
                }
            }
        }
        std::mem::swap(&mut self.player.position, &mut self.moved);
    }

    /// `+040FD`: a shut building's lock opened: the door's sound (15h at the player's cell), DS:191F 0, DS:191D 1,
    /// `+29719` (the status line's "spell worked" text, DS:7C05, for 0Fh passes), then entered (`+04118`).
    fn lock_opened(&mut self, tick: &Tick) {
        let at = self.player.cell;
        self.play_sound(0x15, at, tick);
        self.status = crate::Status::shown(crate::spell_effects::TEXT_WORKED, crate::spell_effects::TEXT_TIMER);
        self.town.greeting = 0;
        self.games.loaded_80 = 1;
        self.building_entered(tick);
    }

    /// A service's door (`+04322` equipment, `+042D2` a tavern, `+04341` a mages' guild, `+04303` a temple): DS:191F 1
    /// (the greeting), the template DS:137A, DS:137E 0, then `+04054`: the name, and by its hours (`+168F8`) entered
    /// (`+04118`); closed, `building_closed`.
    fn service_door(&mut self, song: u16, kind: u8, template: u16, hash: u16, tick: &Tick) {
        self.town.greeting = 1;
        if let Some(t) = self.clock.minute_timers.get_mut(2..4) {
            t.copy_from_slice(&template.to_le_bytes());
        }
        self.building_named(song, kind, hash);
        if self.open_now(kind) {
            self.building_entered(tick);
            return;
        }
        self.building_closed(kind, tick);
    }

    /// `+0406B`: a building closed by its hours (or on its holiday): a palace's box (`+040DA`: DS:191F 0, DS:1036's
    /// tiles and DS:102C's font, DS:88D0's text in colour 60h, `message_box`); another's lock as a house's
    /// (`clicks::Lock::building`, with the door's cell, DS:0FD2, and the kind), opened (`lock_opened`) or shut
    /// (DS:191F 0).
    fn building_closed(&mut self, kind: u8, tick: &Tick) {
        if kind == 1 {
            self.town.greeting = 0;
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxed_message_over_view(tick, crate::choice::text(DS + PALACE_CLOSED), look);
            return;
        }
        let mut lock = crate::clicks::Lock {
            player: &mut self.player,
            view: &mut self.view,
            random: &mut self.random,
            status: &mut self.status,
            status_own: &mut self.status_own,
            pilfered: &mut self.pilfered,
            drawn: &mut self.drawn,
            scratch_level: &mut self.scratch_level,
        };
        match lock.building(self.town.door, kind) {
            crate::clicks::Building::Open => {
                self.lock_opened(tick);
                return;
            }
            crate::clicks::Building::Caught => self.crime(),
            crate::clicks::Building::Shut => {}
        }
        self.town.greeting = 0;
    }

    /// `+168F8` (`+050A9` for kinds but 2 and 3): DS:137F the kind; closed on the kind's holiday (`+1638A`: today one
    /// of DS:33AD's days, its entry at DS:3353 the kind, with its next byte 0), DS:137F FFh; kinds 1, 5, 6 and 7 open
    /// by day (`time_of_day` 100h to 2FFh), DS:137F kept (closed by night too); the others always, DS:137F FFh.
    fn open_now(&mut self, kind: u8) -> bool {
        open_by_hours(&mut self.town.service, &self.clock, kind)
    }

    /// `+04054`'s first part: DS:0FF0 the building's song, DS:0D48 its kind, its MIF's name (`+0506D`).
    fn building_named(&mut self, song: u16, kind: u8, hash: u16) {
        self.games.loaded_80 = 0;
        self.town.building_song = song;
        self.town.building = kind;
        let mut which = usize::from(kind);
        if kind == 1 && self.location.kind != 0 {
            which = if self.location.kind == 1 { 9 } else { 10 };
        }
        let name = format!("{}{}.mif", crate::texts::nth_text(BUILDINGS, which - 1), hash + 1);
        let at = name.len().min(12);
        self.town.interior.resize(13, 0);
        self.town.interior[..at].copy_from_slice(&name.as_bytes()[..at]);
        self.town.interior[at] = 0;
    }

    /// `+04118`: a building entered (see `building_named`'s caller).
    fn building_entered(&mut self, tick: &Tick) {
        self.player.flags &= 0xF7FF;
        self.music_driver.stop_song(tick);
        self.drawn.push(crate::drawn::Drawn::Darkened);
        self.write_automap_entry();
        self.level.location_kind = 4;
        self.town.back = vec![self.player.position.x, self.player.position.y];
        self.flags.world |= 0x80;
        self.town.interior_at = INTERIOR_NAME;
        self.write_automap_entry();
        self.automap_file.kept = 0;
    }

    /// `+044BD`, the start dungeon's or a building's leaving: `world_flags` | 80h (world_loop ends its loop);
    /// `+1EE9F`: while the main quest's vision is due, DS:0F7E 1 and with the favour taken DS:0F7C 1 (set out), and
    /// the stores' and guilds' lists deleted (`+166D1`); the piles let go (`+244C9`).
    fn start_left(&mut self) {
        self.flags.world |= 0x80;
        self.quest_left();
        for pattern in LEFT_DELETED {
            for name in rrc_runtime::original::saved_names(pattern) {
                if let Err(e) = rrc_runtime::original::delete(&name) {
                    unported(&format!("the start dungeon's files deleted: {e}"));
                }
            }
        }
        self.piles_let_go();
    }

    /// `+244C9`: with piles on the levels (`pile_count`, DS:0FF2), their table (`pile_table`, EMS context 6 at
    /// E000:A000) cleared, its 15E0h bytes, and the count 0; the context mapped before is put back (DS:4D77 keeps it,
    /// a scratch each of the piles' routines writes before it reads: `+24970`, `+24B2A`, `+24BBC`).
    pub(crate) fn piles_let_go(&mut self) {
        if self.piles.count == 0 {
            return;
        }
        self.piles.records = vec![0; crate::making::PILES * crate::making::PILE];
        self.piles.count = 0;
    }

    /// world_loop's end as its loop ends (`+0A45D`): the level's segments let go (`+0C8FE`, `+0A5A0`); enter_level's
    /// (`+00AD7`): the automap's entry written if kept (`+2404C`), `interface_state` | 80h, DS:CD2A none, the palette
    /// faded to black (`+05E3E`, the presentation's), `+04EFD`; then its caller's: a dungeon's (`+00997`'s end: DS:CD32,
    /// DS:CD52 and DS:CD4E none, `player_state` & F7FFh), a new game's start (`+00C98`: `options` & FEh, the place a
    /// town); then the loop over places.
    pub(crate) fn level_left(&mut self, tick: &Tick) {
        // +0A460: `flat_frames` from `flat_base` to its end (9Eh) cleared.
        let base = usize::from(self.level.flat_base).min(crate::FLAT_FRAMES);
        self.level.flat_frames.0.resize(crate::FLAT_FRAMES, 0);
        self.level.flat_frames.0[base..].fill(0);
        self.level.flats_without_file.retain(|&f| usize::from(f) < base);
        // The loop ended before `clear_pass_tables`: the renderer's lists stay for the next place's first pass.
        self.stale_shown = std::mem::take(&mut self.shown);
        self.map = None;
        self.floor = None;
        self.map2 = None;
        self.map_let_go();
        // What called the place ends it, by the stack: not by the place's kind, once a game was loaded in it.
        let caller = match self.place_caller() {
            Caller::Loaded if keeps("menu_load_place_end_skipped") => Caller::Loaded,
            caller if caller != Caller::Loaded && keeps("load_place_end_by_caller") => caller,
            _ if self.shake.options & 1 != 0 => Caller::Start,
            _ => match self.town.entered {
                0 => Caller::Town,
                1 => Caller::Wild,
                _ => Caller::Place,
            },
        };
        if caller != Caller::Loaded {
            self.enter_level_ended(caller);
        }
        if caller == Caller::Start {
            // start_game's: +00C98: in the start dungeon the place a town.
            if self.shake.options & 1 != 0 {
                self.shake.options &= 0xFE;
                self.level.location_kind = 0;
            }
        } else {
            match self.town.entered {
                // A town: +00A83's end (+23B32, the heap checked), +00ED5's +00D8C.
                0 => {}
                // The wilderness: +00ED5's +00DC2: its window and view kept (+21C8C), `player_state` | 4000h if a
                // building in it was entered, `world_flags2` & FDFFh.
                1 => {
                    self.wild_left();
                    if self.level.location_kind == 4 {
                        self.player.state |= 0x4000;
                    }
                    self.flags.world2 &= 0xFDFF;
                }
                // A made dungeon: +00ED5's +00E35.
                3 => self.made_left(),
                // A dungeon: +00ED5's +00EBE; the start dungeon (`options` & 1) of a game loaded in it: the place a
                // town (+00ECD).
                2 => {
                    self.player.state &= 0xFF7F;
                    if self.shake.options & 1 != 0 {
                        self.level.location_kind = 0;
                    }
                }
                // A building: +00ED5's +00E80: the music let go, `location_kind` 1 with `player_state` & 4000h
                // (cleared, `world_flags2` | 2000h), else 0.
                4 => {
                    if self.player.state & 0x4000 != 0 {
                        self.player.state &= 0xBFFF;
                        self.level.location_kind = 1;
                        self.flags.world2 |= 0x2000;
                    } else {
                        self.level.location_kind = 0;
                    }
                    // Past where it goes, which the original writes after: the wait in it shows the black for as long as
                    // that place's load does (Rrecreate D274), and nothing in it reads the kind.
                    self.music_driver.stop_song(tick);
                }
                kind => {
                    unported(&format!("a place of kind {kind} left (ACD.EXE+00ED5)"));
                    return;
                }
            }
        }
        self.places(tick);
    }

    /// enter_level's end (`+00AD7`): the automap's entry written if kept (`+2404C`), `interface_state` | 80h, the palette
    /// faded to black in 12 steps (DS:929E's bytes 0, `+05E3E`), the view's rectangle cleared in the buffer
    /// (`+04EFD`) and the buffer copied (`+0946A`); then its caller's: but a town's and the wilderness's, the tasks
    /// none and `player_state` & F7FFh (`+00968`, `+009D8`, `+00A61`).
    fn enter_level_ended(&mut self, caller: Caller) {
        self.write_automap_entry();
        self.automap_file.kept = 0;
        self.interface.stale = true;
        let r = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let (x, y) = (r(0), r(1));
        let (w, h) = (r(2).wrapping_sub(x).wrapping_add(1), r(3).wrapping_sub(y).wrapping_add(1));
        self.drawn.extend([
            crate::drawn::Drawn::FadedOut(12),
            crate::drawn::Drawn::Clear(x, y, w, h),
            crate::drawn::Drawn::Copied,
        ]);
        if !matches!(caller, Caller::Town | Caller::Wild) {
            self.town.leave_task = 0;
            self.town.cell_text_task = 0;
            self.player.state &= 0xF7FF;
        }
    }

    /// What the place the game is in comes back to as it is left, by the return addresses kept (`place_frames`).
    fn place_caller(&self) -> Caller {
        let frames = &self.place_frames;
        if frames.get(1..3) == Some(&LOADED_FRAMES[1..3]) {
            return Caller::Loaded;
        }
        CALLERS.iter().find(|(at, _)| frames.contains(at)).map_or(Caller::Place, |&(_, caller)| caller)
    }

    /// `place_frames` as the loop over places calls a place of this kind (`+00CAD`'s round), or start_game the start
    /// dungeon (none).
    pub(crate) fn place_called(&mut self, kind: Option<u8>) {
        let back = match kind {
            None => 0x0C98,
            Some(0) => 0x0D89,
            Some(1) => 0x0DBF,
            Some(_) => 0x0CAC,
        };
        self.place_frames = vec![0, 0, 0, back];
    }

    /// `+00CAD`'s round: DS:0AB2 FFh, `moving_light_count` 0, `player_flags` & FDFFh, `options` & FEh, `level_number`
    /// 0, DS:4BD0 the place's kind, the music let go (`+2FE28`) and `song_playing` none; the game ended (`player_flags`
    /// & 8000h, the game menu's NEW GAME: `+00CDF`, the main menu again: `game_over`), the player
    /// dead (the record's 100h, `+00CE1`: `death_cinematic`); the light's tables
    /// (`+00D44`: normal.lgt, the presentation's); then the place: a town (0) made and entered.
    fn places(&mut self, tick: &Tick) {
        self.missiles.light_count = 0;
        self.player.flags &= 0xFDFF;
        self.shake.options &= 0xFE;
        self.level.number = 0;
        self.town.entered = self.level.location_kind;
        self.music_driver.stop_song(tick);
        self.music.playing = 0xFFFF;
        if self.player.flags & 0x8000 != 0 {
            self.game_over(tick);
            return;
        }
        if self.player.record.flags & 0x100 != 0 {
            self.death_cinematic(tick);
            return;
        }
        self.place_called(Some(self.level.location_kind));
        // +00D44: normal.lgt read into the light tables' buffer.
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: false });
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
            1 => self.enter_wild(tick),
            3 => self.enter_made(tick),
            _ if self.town.interior_at != 0 => {
                self.town.interior_at = 0;
                self.enter_interior(tick);
            }
            _ => self.enter_dungeon(tick),
        }
    }

    /// `+00EA9`, any other place (a dungeon of the main quest's, kind 2): `world_flags` & 7FFBh, then `+00993` with
    /// the location's file name (DS:0A36): the tasks (`+00B15`: DS:CD4E a dungeon's leaving), the fog none, DS:CB84
    /// none, and `+00997`'s.
    fn enter_dungeon(&mut self, tick: &Tick) {
        self.flags.world &= 0x7FFB;
        self.town.leave_task = DUNGEON_LEAVE;
        self.town.cell_text_task = CELL_TEXT_TASK;
        self.town.fog = 0;
        self.town.inf_at = 0;
        let file = self.level.file_name.clone();
        self.level.set_mif(&file);
        self.level_defaults(tick);
    }

    /// `+00936`, a building entered: the light's table (`+00B89`, the presentation's), the fog none, DS:C8FC 0Dh and
    /// DS:C8FD 2, `player_state` | 800h, `world_flags` & 7FFBh, `world_flags2` & FDFFh, the dark colours 70h, the
    /// tasks (`+00B15`: DS:CD4E a dungeon's leaving), DS:CB84 none; enter_level with its MIF (DS:1351).
    fn enter_interior(&mut self, tick: &Tick) {
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: false });
        self.town.fog = 0;
        self.player.state |= 0x800;
        self.flags.world &= 0x7FFB;
        self.flags.world2 &= 0xFDFF;
        self.sight.dark = vec![0x70, 0x70];
        self.town.leave_task = DUNGEON_LEAVE;
        self.town.cell_text_task = CELL_TEXT_TASK;
        self.town.inf_at = 0;
        let name = self.town.interior.clone();
        self.level.set_mif(&name);
        self.enter_level(tick);
    }

    /// `+00F05`: the place's weather: DS:0DA8 the climate's row of INFs (0 for climates 1 and 4, 4 for 3 and 5, else
    /// 8), DS:CB66 the latitude, a random word (DS:A836); the weather where the place is (DS:0A5A's) as the fog (by
    /// it, the moons' phase or the word) and DS:BB09 (a desert's snow rain), the dark colours 70h; with BB09's 81h a
    /// roll for the thunder (`player_state` | 1); with fog by night both fogs | 2 (and FOG.TXT to be read again), and
    /// the dark colours 64h (FOG.LGT read: the presentation's); the palette (`+07534`, `+09B56`).
    pub(crate) fn place_weather(&mut self) {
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
            // +00FF4: by night FOG.TXT read again at the fog layer's next pass (DS:837A FFFFh).
            if self.clock.day_cycle & 8 != 0 {
                self.town.fog |= 2;
                self.town.fog2 |= 2;
                self.town.fog_texture = NO_FOG_TEXTURE;
            }
            self.sight.dark = vec![100, 100];
            // +0101A: fog.lgt (DS:1A78) read into the light tables' buffer.
            self.drawn.push(crate::drawn::Drawn::LightTables { fog: true });
        }
        let name = crate::texts::name(program().bytes(DS + 0x1304, 13));
        self.drawn.push(crate::drawn::Drawn::Palette(name));
        // The place loads now, for seconds: the screen under that palette (the interface, where it was on it).
        self.drawn.push(crate::drawn::Drawn::Held);
    }

    /// `+11BD2`: the town made (see the module's top): `world_flags` | 8000h; the Imperial City's map loaded as it
    /// is.
    fn make_town(&mut self) {
        self.flags.world |= 0x8000;
        let seed = self.random.seed;
        if self.location.province == 8 {
            self.load_record_mif();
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
        self.load_record_mif();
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

    /// `+0E87C` with SI 0A36h: load_level of the record's own MIF (`level_file_name`), DS:C37F as it was.
    fn load_record_mif(&mut self) {
        let mif = std::mem::take(&mut self.level.mif);
        let file = self.level.file_name.clone();
        self.level.set_mif(&file);
        self.load_level();
        self.level.mif = mif;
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
        let name = self.block_name(kind);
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

    /// A block's MIF's name (`+11CE2`, `+15AC9`): the kind's letters and BD, a random turn's letter, then a random
    /// number below the kind's count (above 9 two digits, else one, 0 as 1).
    fn block_name(&mut self, kind: u8) -> String {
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
        String::from_utf8_lossy(&name).to_string()
    }

    /// `+157FF` (`+15803`) for the town the player is in (DS:0A22's record; `+14758` reads its province's record:
    /// the port reads it where it needs it): the game's random state kept; the town's seed (its +26h << 16 | +28h,
    /// kept at DS:8B98); the grid made again as `make_town` makes it (`+15B5C`, DS:3731's draw); each block named
    /// as `read_block` names it (`+15AC9`), its MIF's header (6 on, 3Dh bytes) adding its taverns, stores and temples
    /// (+1Bh, +1Dh, +1Fh) to the counts; then the doors in the map (`+15A0F`): the taverns' (texture
    /// `special_walls[1]`, draws below 17h and 17h) from the seed the grid left, the stores' (`[0]`, 14h and 0Ah) and
    /// the temples' (`[3]`, 3 and 5, 9 or 0Ah by the first) each from the town's seed, each scan's own draws undone
    /// after it, each count at most the doors found; the guild's door (`[2]`) and the palace's (`[11]`), the first
    /// of each; the temples' first entry's draws 0802h or 0701h in the towns 2 and E0h.
    /// After a transplant outdoors in a town, the lists' doors (the port's own, not mapped) made again from the town's
    /// map and seed as `+157FF` made them, the mapped counts and doors kept. Inside a building or in the wilderness
    /// (the map not the town's) they stay as they came.
    pub(crate) fn town_lists_again(&mut self) {
        let lists = &self.town.lists;
        let outdoors = self.flags.world & 4 != 0 && self.flags.world2 & 0x200 == 0 && self.level.location_kind == 0;
        if !outdoors || !(lists.taverns.is_empty() && lists.stores.is_empty() && lists.temples.is_empty()) {
            return;
        }
        let kept = self.town.lists.clone();
        let grid = self.town.grid.clone();
        self.town_lists();
        let l = &mut self.town.lists;
        (l.tavern_count, l.store_count, l.temple_count) = (kept.tavern_count, kept.store_count, kept.temple_count);
        (l.guild_door, l.palace_door) = (kept.guild_door, kept.palace_door);
        self.town.grid = grid;
    }

    pub(crate) fn town_lists(&mut self) {
        // +1582F: the location's province's record read (DS:191E).
        self.province_loaded = self.location.province;
        let l = self.location.clone();
        self.town.lists = self.lists_of(&l);
    }

    /// `+15834` on, the lists of the place of record `l` (its place on the province's map the seed, its side, its id):
    /// the grid made again in the town's (DS:486B), the blocks' counts, the doors as the map in memory has them (the
    /// level's, whichever place `l` is), the guild's and the palace's first; the random seed kept.
    pub(crate) fn lists_of(&mut self, l: &crate::location::Location) -> TownLists {
        let kept = self.random.seed;
        let seed = u32::from(l.x) << 16 | u32::from(l.y);
        self.random.seed = seed;
        let side = usize::from(l.side);
        let cells = side * side;
        self.town.grid.resize(crate::location::GRID.max(cells), 0);
        for cell in self.town.grid.iter_mut().take(cells) {
            if *cell != 1 {
                *cell = 0;
            }
        }
        for kind in 0..6 {
            self.place_block(kind, cells);
        }
        let free = self.town.grid[..cells].iter().filter(|&&c| c == 0).count();
        let draw = program().bytes(BLOCK_DRAW, 30);
        for _ in 0..free {
            let roll = self.random.word();
            let kind = draw
                .chunks_exact(3)
                .find(|e| roll <= u16::from_le_bytes([e[0], e[1]]))
                .map_or(0, |e| e[2]);
            self.place_block(kind, cells);
        }
        let mut lists = TownLists::default();
        for cell in 0..cells {
            let Some(kind) = self.town.grid[cell].checked_sub(2) else { continue };
            let name = self.block_name(kind);
            match crate::texts::game_file(&name) {
                Ok(mif) => {
                    let word = |at: usize| u16::from_le_bytes([mif.get(6 + at).copied().unwrap_or(0), mif.get(7 + at).copied().unwrap_or(0)]);
                    lists.tavern_count = lists.tavern_count.wrapping_add(word(0x1B));
                    lists.store_count = lists.store_count.wrapping_add(word(0x1D));
                    lists.temple_count = lists.temple_count.wrapping_add(word(0x1F));
                }
                Err(e) => unported(&format!("a town's block's header: {e}")),
            }
        }
        let walls = self.level.special_walls.clone();
        let wall = |i: usize| walls.get(i).copied().unwrap_or(0xFF);
        lists.taverns = self.doors(wall(1), 0x17, 0x17, false);
        self.random.seed = seed;
        lists.stores = self.doors(wall(0), 0x14, 0x0A, false);
        self.random.seed = seed;
        lists.temples = self.doors(wall(3), 3, 2, true);
        lists.tavern_count = lists.tavern_count.min(lists.taverns.len() as u16);
        lists.store_count = lists.store_count.min(lists.stores.len() as u16);
        lists.temple_count = lists.temple_count.min(lists.temples.len() as u16);
        let first = |texture: u8, map: &[u16]| {
            let w = u16::from_le_bytes([texture, texture]);
            let i = map.iter().take(0x4000).position(|&m| m == w).unwrap_or(0x3FFF);
            ((i / 128) << 8 | (i % 128)) as u16
        };
        let map = self.map.as_deref().unwrap_or(&[]);
        lists.guild_door = first(wall(2), map);
        lists.palace_door = first(wall(11), map);
        let special = match l.id {
            2 => Some([0x01, 0x07]),
            0xE0 => Some([0x02, 0x08]),
            _ => None,
        };
        if let (Some(d), Some(t)) = (special, lists.temples.first_mut()) {
            t[2..4].copy_from_slice(&d);
        }
        self.random.seed = kept;
        lists
    }

    /// `+15A0F`: each word of the map that is `texture` twice, in order: its cell (y << 8 | x) and a draw below
    /// `first`, then below `second` (a temple's by its first: 0 below 5, 1 below 9, 2 below 0Ah, kept for the next),
    /// both drawn again while that pair is an earlier door's; the seed as it was after.
    fn doors(&mut self, texture: u8, first: u16, second: u16, temple: bool) -> Vec<[u8; 4]> {
        let kept = self.random.seed;
        let w = u16::from_le_bytes([texture, texture]);
        let cells: Vec<usize> = match self.map.as_deref() {
            Some(map) => map.iter().take(0x4000).enumerate().filter(|(_, m)| **m == w).map(|(i, _)| i).collect(),
            None => Vec::new(),
        };
        let mut second = second;
        let mut list: Vec<[u8; 4]> = Vec::new();
        for i in cells {
            let cell = ((i / 128) << 8 | (i % 128)) as u16;
            let pair = loop {
                let a = self.random.range(0, first) as u8;
                if temple {
                    second = match a {
                        0 => 5,
                        1 => 9,
                        2 => 0x0A,
                        _ => second,
                    };
                }
                let b = self.random.range(0, second) as u8;
                if !list.iter().any(|e| e[2] == a && e[3] == b) {
                    break [a, b];
                }
            };
            let [lo, hi] = cell.to_le_bytes();
            list.push([lo, hi, pair[0], pair[1]]);
        }
        self.random.seed = kept;
        list
    }

    /// `+11EE9`: the map's raised walls of kind 9 with 34h or 35h (`+0A5xx`, A5h above): by the map's edges, the
    /// first row's turned (80h), the last's as they are, the first column's 40h, else turned and C0h; in the snow
    /// (82h or 2) the flats (kind 8) of the INF's kinds 17 to 20 and 29, none. The snow and those flats are read with
    /// DS still the map's segment (quirk `snow_flats_read_past_the_map`): [BB09h] and [C945h].. past the map's 8000h,
    /// in the floor's block, which `+0A72E` and load_level allocate right after it (its segment the map's + 801h,
    /// past the heap's paragraph between them). And it runs on the town's frame before its blocks are read, where no
    /// town's MIF has any of them (they come with the blocks): fixed, `people_out_of_the_snow` once the town is made.
    fn raised_walls(&mut self) {
        let width = crate::header_word(&self.level, 21);
        let depth = crate::header_word(&self.level, 23);
        let floor = self.floor.as_deref().unwrap_or(&[]);
        let past = |at: u16| {
            let i = usize::from(at - SNOW_FLOOR);
            floor.get(i / 2).map_or(0, |w| w.to_le_bytes()[i % 2])
        };
        let (snow, cleared) = (past(0xBB09), [0xC945, 0xC946, 0xC947, 0xC948, 0xC951].map(past));
        let snow = rrc_runtime::keeps("snow_flats_read_past_the_map") && (snow == 0x82 || snow == 2);
        let Some(map) = self.map.as_deref_mut() else { return };
        for (i, cell) in map.iter_mut().enumerate().take(0x4000) {
            let w = *cell;
            if w & 0x8000 == 0 {
                continue;
            }
            let si = (2 * i as u16).wrapping_add(2);
            match w >> 12 {
                8 if snow => {
                    if cleared.contains(&(w as u8)) {
                        *cell = 0;
                    }
                }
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
        self.town.inf_at = self.town_inf();
        self.level.set_mif(NO_MIF);
        self.enter_level(tick);
        if !rrc_runtime::keeps("snow_flats_read_past_the_map") {
            self.people_out_of_the_snow();
        }
    }

    /// The fix of quirk `snow_flats_read_past_the_map`: in the snow (DS:BB09 82h or 2) the town's flats of its INF's
    /// kinds 17 to 20 and 29, none.
    fn people_out_of_the_snow(&mut self) {
        if !matches!(self.town.weather, 0x82 | 2) {
            return;
        }
        let kind = |k: usize| self.level.town_flat_kinds.get(k - 16).copied().unwrap_or(0xFF);
        let cleared = [17, 18, 19, 20, 29].map(kind);
        for cell in self.map.iter_mut().flatten() {
            if *cell >> 12 == 8 && cleared.contains(&(*cell as u8)) {
                *cell = 0;
            }
        }
    }
}

/// `+2EB3C`: today's holiday's place in DS:33AD's days of the year (sorted words, to day 158h), if today is one.
/// `+168F8` (`Arena::open_now`), with DS:137F as `service`: whether a building of `kind` is open by its hours.
pub(crate) fn open_by_hours(service: &mut u8, clock: &crate::calendar::Clock, kind: u8) -> bool {
    *service = kind;
    if let Some(holiday) = holiday(clock.minutes) {
        let entry = program().bytes(DS + 0x3353 + 6 * u32::from(holiday), 2);
        if entry[0] == kind && entry[1] == 0 {
            *service = NO_SERVICE;
            return false;
        }
    }
    if matches!(kind, 1 | 5 | 6 | 7) {
        return (0x100..0x300).contains(&clock.time_of_day);
    }
    *service = NO_SERVICE;
    true
}

pub(crate) fn holiday(minutes: u32) -> Option<u16> {
    next_holiday(minutes).ok()
}

/// `+2EB3C` whole: the day of the year (the minutes' day, 360 a year) a holiday, its index (CF set); else the next
/// holiday's index and day (CX, DX), and past day 158h (none after it this year) CX 0 and DX the word at the
/// caller's DS:SI, which it never set (quirk `holiday_date_read_astray`, its one reader of DX past it, `%nhd`, has
/// it): here the first holiday's day, as the fix has it.
pub(crate) fn next_holiday(minutes: u32) -> Result<u16, (u16, u16)> {
    let day = (minutes % 0x7E900 / 0x5A0) as i16;
    let days = program().i16s(DS + 0x33AD, 64);
    if day > 0x158 {
        return Err((0, days[0] as u16));
    }
    for (i, &d) in days.iter().enumerate() {
        if d == day {
            return Ok(i as u16);
        }
        if d > day {
            return Err((i as u16, d as u16));
        }
    }
    Err((0, days[0] as u16))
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

/// A block's 20 Ã— 20 words into a layer of 128-word rows from the byte offset `at`.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `faced_door_past_its_list_count` both ways: a list of two doors whose count is one, the second faced: kept, it
    /// isn't found (the next list is looked in); fixed, it is.
    #[test]
    fn a_faced_door_past_its_list_s_count_both_ways() {
        let list = [[3, 4, 1, 2], [9, 8, 0, 1]];
        assert_eq!(faced_entry(&list, 1, (3, 4)), Some([3, 4, 1, 2]));
        assert_eq!(faced_entry(&list, 1, (9, 8)), None);
        rrc_runtime::fix("faced_door_past_its_list_count");
        assert_eq!(faced_entry(&list, 1, (9, 8)), Some([9, 8, 0, 1]));
    }
}
