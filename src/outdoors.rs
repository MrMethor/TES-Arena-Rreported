//! Outdoors: the light by the hour (`light_by_hour`, +00390) as a town is entered and every pass's command keys go;
//! a town's windows by day and by night (`+0033D`, `+22BCC`); the sky's task in the view's floor half (DS:CD1A's,
//! `+2339D`) with the fog (`+23441`, `+23576`, `+2352F`, `+234CA`); and the town's song as it is entered (`+22E00`).
//!
//! By day (`time_of_day` 110h to 2F0h) `player_state` | 200h once, the windows unlit (a wall of kind 80h's texture
//! 1Dh as 1Eh) and the level's lights none, and without fog `world_flags` | 8000h (the citizens put again out of
//! range); at dawn and dusk the light levels by DS:3D46's step, and by night 14, 13, 14: `player_state` | 400h once,
//! the windows lit (1Eh as 1Dh) each a light of 380h at its cell's middle. The pictures, the palette's steps and the
//! horizon (`+231F9`, its own seed kept and given back) are the presentation's.

use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// A picture on the horizon (`+232FA`, DS:42BA's and DS:4396's entries, 6 bytes each): its file, its place (10000
/// times the sine and the cosine of a drawn angle, each the product's high word doubled) and a cloud's own row (its
/// header's y, a draw & 3Fh).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OnHorizon {
    pub file: String,
    pub x: i16,
    pub z: i16,
    pub row: Option<u16>,
}

/// The horizon (`+231F9`): the terrain's pictures (DS:42B9 of them), the clouds' (DS:438C), and the light step they
/// were made again and recoloured by (`+0027A`, through DS:CCC2's tables), none as made by day or at a level's load.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Horizon {
    pub terrain: Vec<OnHorizon>,
    pub clouds: Vec<OnHorizon>,
    pub step: Option<u16>,
    /// DS:42B9, how many terrain pictures there are (mapped: a transplant gives it where the pictures, the
    /// presentation's, are none until made again).
    #[serde(default)]
    pub terrain_count: u8,
    /// DS:438C, the clouds' (`+232FA` skips one whose file finds no room left in the horizon's EMS entry).
    #[serde(default)]
    pub cloud_count: u8,
    /// The pictures the original holds, which a transplant couldn't make again (none drawn until made anew).
    #[serde(default)]
    pub missing: bool,
    /// DS:7BD2 (`horizon_volcano`), the volcano over Morrowind's horizon (`+2954A`): 0 none, else its file's number
    /// in DS:7BD3's names and one more (1 volcano1.dfa, 2 volcano2.dfa, 3 volcano3.img).
    #[serde(default)]
    pub volcano: u8,
    /// DS:7BCA and DS:7BCC (`horizon_volcano_x`, `_z`): its place, as a picture's on the horizon.
    #[serde(default)]
    pub volcano_x: i16,
    #[serde(default)]
    pub volcano_z: i16,
}

/// DS:7BD3: the volcano's files' names (`+16EDF`'s list): volcano1.dfa, volcano2.dfa, volcano3.img.
const VOLCANO_FILES: u32 = DS + 0x7BD3;

/// The horizon's pictures as the original holds them at a transplant (D110): its EMS context's 64 KB
/// (`horizon_pictures`, context `horizon_context` 0Eh at E000h) and the records `+2339D` draws them by
/// (`horizon_cloud_places`, `horizon_terrain_places`: 6 bytes each, the picture's offset there and its angle's x and z).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HorizonGiven {
    pub pictures: Vec<u8>,
    pub clouds: Vec<u8>,
    pub terrain: Vec<u8>,
}

impl HorizonGiven {
    /// The clouds' then the terrain's, as `+233DD` draws them: each picture's header (x, y, width, height, flags,
    /// length) and pixels, recoloured as the original holds them; a cloud's row its header's y.
    pub fn pictures(&self, clouds: u8, terrain: u8) -> Vec<crate::planes::OnHorizon> {
        let word = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let placed = |places: &[u8], count: u8, cloud: bool| -> Vec<crate::planes::OnHorizon> {
            places
                .chunks_exact(6)
                .take(usize::from(count))
                .filter_map(|r| {
                    let at = usize::from(word(r, 0));
                    let header = self.pictures.get(at..at + 12)?;
                    let (width, height) = (word(header, 4), word(header, 6));
                    let pixels =
                        self.pictures.get(at + 12..at + 12 + usize::from(width) * usize::from(height))?.to_vec();
                    let (x, z) = (word(r, 2) as i16, word(r, 4) as i16);
                    Some(crate::planes::OnHorizon {
                        pixels,
                        size: (width, height),
                        x,
                        z,
                        row: cloud.then(|| word(header, 2)),
                    })
                })
                .collect()
        };
        let mut all = placed(&self.clouds, clouds, true);
        all.extend(placed(&self.terrain, terrain, false));
        all
    }
}

const DS: u32 = 0x3BA00;
/// DS:3D46: dawn's and dusk's light steps (16 words: the light levels' first by the high byte).
const LIGHT_STEPS: u32 = DS + 0x3D46;
/// DS:3D66: the windows' colour (the palette's 71h) by the same steps, 3 bytes each.
const WINDOW_STEPS: u32 = DS + 0x3D66;
/// The windows' colour (the palette's 71h) by night, and by day without fog.
const WINDOW_LIT: [u8; 3] = [0x3F, 0x29, 0];
const WINDOW_DARK: [u8; 3] = [0, 0, 0];
/// And in the fog (`+235E0`).
pub(crate) const FOG_COLOUR: [u8; 3] = [0x22, 0x22, 0x25];
/// The light levels by night, in fog and indoors.
const DARK_LEVELS: [u16; 3] = [0x0E, 0x0D, 0x0E];
/// DS:4310: the towns' songs, by the location's kind (+3 in the desert's climate).
const TOWN_SONGS: u32 = DS + 0x4310;
/// The sky's dithers' files (DS:428B dither.img, DS:4296 dither2.img).
pub(crate) const DITHER: u16 = 0x428B;
pub(crate) const DITHER2: u16 = 0x4296;
/// The sky's colours' files (DS:42AD daytime.col, DS:42A2 dreary.col).
const DAYTIME: u16 = 0x42AD;
const DREARY: u16 = 0x42A2;
/// A window's textures (a wall of kind 80h): lit, unlit.
const LIT: u8 = 0x1D;
const UNLIT: u8 = 0x1E;

impl Arena {
    /// At a transplant, the horizon's pictures the original keeps in EMS, which a transplant can't give (it gives
    /// their counts): the port's own when they agree with it, else made again as `+231F9` makes them for the place,
    /// recoloured at the light step held unless it is a day's (FFFFh), when that gives the counts given; else none
    /// drawn, the counts the original's, and said so (made for another place, or another day: the clouds' seed adds
    /// `day_cycle`).
    pub(crate) fn horizon_given(&mut self) {
        let given = (self.town.horizon.terrain_count, self.town.horizon.cloud_count);
        if given == (0, 0) {
            return;
        }
        let step = (self.town.light_step != 0xFFFF).then_some(self.town.light_step);
        // The port's own pictures, kept over a transplant onto its own state (lockstep's at each pass, a
        // correction's): made when the original made them, they stand while their counts and step are the given.
        // Or the ones it couldn't make, still missing (said once).
        let h = &self.town.horizon;
        let held = if h.missing { (0, 0) } else { (usize::from(given.0), usize::from(given.1)) };
        if (h.terrain.len(), h.clouds.len()) == held && h.step == step {
            return;
        }
        self.horizon_made(step);
        let h = &mut self.town.horizon;
        // Made for another place or day: the presentation draws the original's as a transplant gives them.
        if (h.terrain_count, h.cloud_count) != given {
            h.terrain.clear();
            h.clouds.clear();
            (h.terrain_count, h.cloud_count) = given;
            h.missing = true;
        }
    }

    /// `light_by_hour` (+00390): indoors the light levels 14, 13, 14; outdoors by the hour (see the module's top).
    pub(crate) fn light_by_hour(&mut self) {
        if self.flags.world & 4 == 0 {
            self.sight.light_levels = DARK_LEVELS.to_vec();
            return;
        }
        let t = self.clock.time_of_day;
        self.sky_step();
        if !(0x100..=0x300).contains(&t) {
            self.flags.world &= 0x7FFF;
            self.sight.light_levels = DARK_LEVELS.to_vec();
            self.town_night();
            // +00457: DS:3C87 A00h as it changes: the pictures' colours by the step (+0027A, +002F2: the
            // presentation's) and the windows' colour, the palette's 71h, lit.
            if self.town.light_step != 0xA00 {
                self.town.light_step = 0xA00;
                self.horizon_lit(0xA00);
                self.liquid_lit(0xA00);
                self.window_colour(WINDOW_LIT);
            }
            return;
        }
        if t < 0x110 || t > 0x2F0 {
            self.flags.world &= 0x7FFF;
            self.town_night();
            let step = if t < 0x110 { t - 0x100 } else { 0x300 - t };
            let v = program().u16s(LIGHT_STEPS + 2 * u32::from(step), 1)[0];
            if v != self.town.light_step {
                self.town.light_step = v;
                // +004D2: the windows' colour by the step (DS:3D66).
                let rgb = program().bytes(WINDOW_STEPS + 3 * u32::from(step), 3);
                self.drawn.push(crate::drawn::Drawn::Colour { index: 0x71, rgb: [rgb[0], rgb[1], rgb[2]] });
                self.horizon_lit(v);
                self.liquid_lit(v);
                let first = ((v >> 9) as i16 - 1).max(0) as u16 + (v >> 8);
                let second = (first as i16 - 1).max(0) as u16;
                self.sight.light_levels = vec![first, second, second + 2];
            }
            return;
        }
        self.town.light_step = 0xFFFF;
        if self.player.state & 0x200 != 0 {
            return;
        }
        self.player.state |= 0x200;
        self.town_day();
        // +003E5: DS:CD00 FFFFh and the water's animation read anew, as it is (`+0DFDB`).
        self.liquid_forgotten();
        self.liquid_read(crate::WATER_FILE);
        // +003F7: the windows' colour the fog's (22h, 22h, 25h), else unlit, `world_flags` | 8000h.
        if self.town.fog != 0 {
            self.window_colour(FOG_COLOUR);
            return;
        }
        self.flags.world |= 0x8000;
        self.window_colour(WINDOW_DARK);
    }

    /// `+09B5B` with AH 71h and CX 1: the palette's 71h, the windows' colour, from DS:1044's 3 bytes, where it is put
    /// (`texts_first` its red).
    fn window_colour(&mut self, rgb: [u8; 3]) {
        self.texts_made(&rgb);
        self.drawn.push(crate::drawn::Drawn::Colour { index: 0x71, rgb });
    }

    /// `+0033D`: by day, `player_state` & FBFFh, the level's lights none, a town's windows unlit; the horizon made
    /// again (`+231F9`).
    fn town_day(&mut self) {
        self.player.state &= 0xFBFF;
        self.level.light_count = 0;
        if self.flags.world2 & 0x200 == 0 {
            let (width, depth) = self.town_size();
            if let Some(map) = self.map.as_deref_mut() {
                for row in 0..depth {
                    for cell in map.iter_mut().skip(row * 128).take(width) {
                        if *cell == 0x8000 | u16::from(LIT) {
                            *cell = 0x8000 | u16::from(UNLIT);
                        }
                    }
                }
            }
        }
        self.horizon_made(None);
    }

    /// `+231F9`: the horizon's pictures made with the place's own seed (DS:91F6 the location's `global` +4 as a
    /// dword, then put back): the terrain's by the climate (1 or 4 the mountains, mount0NN.img of 11; 3 or 5 the
    /// desert, desertN.img of 4; else temperate, tempNN.img of 10), 2 to 5 of them; then without weather the seed
    /// plus `day_cycle` and 7 clouds (cloudNN.img of 17). `step`: as `+0027A` makes them again at a light step.
    pub(crate) fn horizon_made(&mut self, step: Option<u16>) {
        let (prefix, count, name) = match self.location.climate {
            1 | 4 => (6, 0x0B, DS + 0x42DE),
            3 | 5 => (6, 4, DS + 0x42EB),
            _ => (4, 0x0A, DS + 0x42F7),
        };
        let g = |i: usize| u32::from(self.location.global.get(i).copied().unwrap_or(0));
        let mut random = crate::random::Random { seed: g(2) | g(3) << 16, ..Default::default() };
        // +2326A: the horizon's EMS entry (DS:C8F8's in DS:8FAA's table) all free, the others kept full while it
        // is made (+0FEF4, put back by +0FECE): its pictures' files take their room from its FFFFh bytes.
        let mut room = 0xFFFF;
        let (volcano, volcano_x, volcano_z) = self.volcano(&mut room);
        let terrain_count = (random.word() & 3) + 2;
        let terrain = horizon_pictures(&mut random, (name, prefix, count), terrain_count, (false, &mut room));
        let clouds = if self.town.weather == 0 {
            random.seed = random.seed.wrapping_add(u32::from(self.clock.day_cycle));
            horizon_pictures(&mut random, (DS + 0x4302, 5, 0x11), 7, (true, &mut room))
        } else {
            Vec::new()
        };
        let (terrain_count, cloud_count) = (terrain.len() as u8, clouds.len() as u8);
        self.town.horizon = Horizon {
            terrain,
            clouds,
            step,
            terrain_count,
            cloud_count,
            missing: false,
            volcano,
            volcano_x,
            volcano_z,
        };
    }

    /// `+2954A`, the volcano over the horizon from the third province's places outdoors (`world_flags` & 4): by the
    /// place's distance from (132, 52) on the world map (the shorter leg's quarter and the longer), within
    /// 80 the first file, within 150 the second, else the third (`volcano3.img`); its file read into the horizon's
    /// room before the terrain's (`+07428` with DI FFFDh); its place by the angle (`+01226`) from (132, the place's y)
    /// to (the place's x, 52), the world map's x and y as the view's (x growing west), each of 10000 times its sine and
    /// cosine the high word doubled. Elsewhere none, the place kept. Within 80 the original sets the second file too
    /// (quirk `volcano_near_never`).
    fn volcano(&self, room: &mut usize) -> (u8, i16, i16) {
        let h = &self.town.horizon;
        if self.location.province != 3 || self.flags.world & 4 == 0 {
            return (0, h.volcano_x, h.volcano_z);
        }
        let (x, y) = (self.location.x, self.location.y);
        let a = 0x84u16.wrapping_sub(x) as i16;
        let b = 0x34u16.wrapping_sub(y) as i16;
        let (a, b) = (a.unsigned_abs(), b.unsigned_abs());
        let (short, long) = if a > b { (b, a) } else { (a, b) };
        let distance = (short >> 2).wrapping_add(long);
        let file = if distance < 0x50 && !rrc_runtime::keeps("volcano_near_never") {
            0
        } else if distance < 0x96 {
            1
        } else {
            2
        };
        let name = crate::texts::nth_text(VOLCANO_FILES, file);
        match crate::texts::game_file(&name) {
            Ok(bytes) if bytes.len() <= *room => *room -= bytes.len(),
            _ => unported("the volcano's file found no room in the horizon's (ACD.EXE+2959F)"),
        }
        let angle = usize::from(crate::combat::angle(0x84, y, x, 0x34));
        let sines = crate::movement::sines();
        let scaled = |s: i16| (((i32::from(s) * 0x2710) >> 16) as i16).wrapping_mul(2);
        (file as u8 + 1, scaled(sines[angle]), scaled(sines[angle + 128]))
    }

    /// `+0027A`: at a light step, while the horizon has pictures, made again and recoloured by the step.
    fn horizon_lit(&mut self, step: u16) {
        let h = &self.town.horizon;
        if h.terrain_count == 0 && h.cloud_count == 0 {
            return;
        }
        self.horizon_made(Some(step));
    }

    /// `+22BCC`: by night, once (`player_state` & 400h): the fog cleared (`+234CA`), `player_state` | 400h and & FDFFh,
    /// the lights from the map (`+00810`); in a town the windows lit, each a light of 380h at its cell's middle.
    fn town_night(&mut self) {
        if self.player.state & 0x400 != 0 {
            return;
        }
        self.fog_cleared();
        self.player.state |= 0x400;
        self.player.state &= 0xFDFF;
        self.lights_from_map();
        if self.flags.world2 & 0x200 != 0 {
            return;
        }
        let (width, depth) = self.town_size();
        let Some(map) = self.map.as_deref_mut() else { return };
        for row in 0..depth {
            for column in 0..width {
                let cell = &mut map[row * 128 + column];
                if *cell >> 8 != 0x80 {
                    continue;
                }
                if *cell as u8 == UNLIT {
                    *cell = 0x8000 | u16::from(LIT);
                }
                if *cell as u8 == LIT {
                    let at = 3 * usize::from(self.level.light_count);
                    let light = [column as u16 * 0x80 + 0x40, row as u16 * 0x80 + 0x40, 0x380];
                    if let Some(slot) = self.level.lights.get_mut(at..at + 3) {
                        slot.copy_from_slice(&light);
                    } else {
                        unported("a window's light past level_lights (ACD.EXE+22C42)");
                    }
                    self.level.light_count += 1;
                }
            }
        }
    }

    /// The level's columns and rows (its header's +21, +23), at most 128.
    fn town_size(&self) -> (usize, usize) {
        let width = usize::from(crate::header_word(&self.level, 21)).min(128);
        let depth = usize::from(crate::header_word(&self.level, 23)).min(128);
        (width, depth)
    }

    /// `+234CA`: the fog cleared: the light levels 14, 13, 14, the dark colours 70h, the fog none, DS:3C8B FFFFh
    /// (NORMAL.LGT read again: the presentation's).
    pub(crate) fn fog_cleared(&mut self) {
        self.sight.light_levels = DARK_LEVELS.to_vec();
        self.sight.dark = vec![0x70, 0x70];
        self.town.fog = 0;
        self.town.fog2 = 0;
        self.town.sky_step = 0xFFFF;
        // +234F4: normal.lgt read again, the block and pages made from it (`+0AAA2`); +2350B: the block's 14th table
        // filled whole with the dark colour.
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: false });
        self.drawn.push(crate::drawn::Drawn::DarkTable { filled: true });
    }

    /// `+22C81`: the sky's colours' step by the time (by day the time past 100h halved, 3 bytes a step; else 0), the
    /// colours set again as it changes; then the dither's file by noon (`+22CBB`), read into DS:CD04's segment as it
    /// changes (the presentation's). Outdoors from `light_by_hour`, and after the vision at a camp's or a healed rest's
    /// end wherever it is, the step FFFFh first, so the colours are set again (indoors too: the palette's colours 1 to
    /// 8 the sky's, a drawing slip the game goes on the same through).
    pub(crate) fn sky_step(&mut self) {
        let t = self.clock.time_of_day;
        let step = if t > 0x100 && t < 0x300 { ((t - 0x100) >> 1) * 3 } else { 0 };
        if self.town.sky_step != step {
            self.town.sky_step = step;
            self.sky_colours_drawn(false);
        }
        self.town.sky_dither = if t < 0x200 { DITHER } else { DITHER2 };
    }

    /// `+22D68`, each pass of the command keys outdoors: the sky's colours' file by the place's weather (dreary.col
    /// with any, else daytime.col); as it changes, read and the colours set from the step.
    pub(crate) fn sky_colours(&mut self) {
        if self.flags.world & 4 == 0 {
            return;
        }
        let file = if self.town.weather != 0 { DREARY } else { DAYTIME };
        if self.town.sky_file == file {
            return;
        }
        self.town.sky_file = file;
        self.sky_colours_drawn(true);
    }

    /// The sky's colours given to the presentation, from the step: from DS:43C0's block as it is (`+22C81`, also
    /// before the place's file is read, DS:3C85 0 or FFFFh), or with the file `+22D68` reads into it first. Before
    /// the place's file, a pass has the last place's colours (changes nothing the game does: a pass's palette, the
    /// next pass's `+22D68` reads the place's).
    fn sky_colours_drawn(&mut self, read: bool) {
        let file = read.then(|| crate::texts::name(program().bytes(DS + u32::from(self.town.sky_file), 13)));
        self.drawn.push(crate::drawn::Drawn::SkyColours { file, at: self.town.sky_step });
    }

    /// DS:CD1A's task (`+2339D`), in the view's floor half outdoors (`+0D513`): `+23441`, the fog: with the INF's
    /// noon light, or by day with fog (or by night the fog's second flag, `+2352F`), fogged: the light levels 14, 13,
    /// 14, `+23576`, the camera's light 280h and the near lights one, `world_flags` & 7FFFh, `world_flags2` | 20h;
    /// else `world_flags2` & FFDFh and with fog `+234CA`. Not fogged, the sky (`+294B1`, `+233DD`, `+22EE6`) is the
    /// presentation's. What it draws: 1 fogged (the rows above the horizon filled, `+2347C`), 2 nothing (the fog's
    /// second flag, `+2352F`), 0 the horizon (`+2339D`'s rest).
    pub(crate) fn sky_task(&mut self) -> u8 {
        let t = self.clock.time_of_day;
        let fogged = if self.level.noon_light != 0 {
            true
        } else if self.flags.world & 4 == 0 || !(0x100..=0x300).contains(&t) {
            false
        } else if self.town.fog == 0 {
            if self.town.fog2 != 0 {
                self.fog_again();
                return 2;
            }
            false
        } else {
            true
        };
        if !fogged {
            self.flags.world2 &= 0xFFDF;
            if self.town.fog != 0 {
                self.fog_cleared();
            }
            return 0;
        }
        self.sight.light_levels = DARK_LEVELS.to_vec();
        self.fog_on();
        self.sight.light_radius = 0x280;
        self.sight.near_light_count = 1;
        self.flags.world &= 0x7FFF;
        self.flags.world2 |= 0x20;
        1
    }

    /// `+23576`: the fog put on once (the INF's noon light | 80h, else the fog | 80h): the light levels 14, 13, 14
    /// (FOG.LGT, its colours and the palette's 71h: the presentation's).
    fn fog_on(&mut self) {
        if self.level.noon_light != 0 {
            if self.level.noon_light & 0x80 != 0 {
                return;
            }
            self.level.noon_light |= 0x80;
            self.fog_again();
        } else {
            if self.town.fog & 0x80 != 0 {
                return;
            }
            self.town.fog |= 0x80;
        }
        self.sight.light_levels = DARK_LEVELS.to_vec();
        // +235B6: fog.lgt read into the light tables' buffer, its block and pages made from it (`+0AAA2`); +235CD:
        // the block's 14th table filled whole with the dark colour.
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: true });
        self.drawn.push(crate::drawn::Drawn::DarkTable { filled: true });
        // +235E0: the fog's colour, the palette's 71h (22h, 22h, 25h).
        self.window_colour(FOG_COLOUR);
    }

    /// `+2352F`: the light levels 14, 13, 14, the fog its second flag's, the dark colours 64h, and `+23576` with the
    /// fog 1 for it, the fog given back after.
    fn fog_again(&mut self) {
        self.sight.light_levels = DARK_LEVELS.to_vec();
        self.town.fog = self.town.fog2;
        self.sight.dark = vec![0x64, 0x64];
        let fog = self.town.fog;
        self.town.fog = 1;
        self.fog_on();
        self.town.fog = fog;
    }

    /// `+22E3D` (command_keys' music outdoors): `creature_near` 0; while the town's song plays (DS:430F, `+2F9FD`'s
    /// status 1) none; else the song by the place: swimming's, by night (`time_of_day` to 10Ch, from 2F4h) the
    /// night's, else the weather's (DS:BB09: 0, 1, 81h, 2, else), started unless it plays (`+239F6`).
    pub(crate) fn outdoor_music(&mut self, tick: &rrc_runtime::Tick) {
        self.creature_near = 0;
        if self.town.song_on != 0 {
            if self.music_driver.song_status() == 1 {
                return;
            }
            self.town.song_on = 0;
        }
        let t = self.clock.time_of_day;
        let song = if self.flags.world2 & 0x10 != 0 {
            0x4265
        } else if t <= 0x10C || t >= 0x2F4 {
            0x421C
        } else {
            match self.town.weather {
                0 => 0x4226,
                1 => 0x4233,
                0x81 => 0x4240,
                2 => 0x424C,
                _ => 0x4259,
            }
        };
        self.play_song(song, tick);
    }

    /// `+22E00`, a town entered: the music let go (`+2FE28`), DS:430F 1, and the town's song by its kind (+3 in the
    /// desert's climate, DS:4310's names) started (`+2FA0F`).
    pub(crate) fn town_song(&mut self, tick: &rrc_runtime::Tick) {
        if self.level.location_kind != 0 {
            return;
        }
        self.music_driver.stop_song(tick);
        self.town.song_on = 1;
        let mut kind = u32::from(self.location.kind);
        if self.town.climate_row == 4 {
            kind += 3;
        }
        let name = crate::texts::nth_text(TOWN_SONGS, kind as usize);
        self.music_driver.start_song(name.as_bytes(), self.settings.music_volume);
    }
}

/// `+232FA`: `n` pictures, each a draw modulo the count (0 the count) written as its number into the name (one digit
/// at `prefix` below 10, else two), the file read into EMS (`+07428` with DI FFFDh: `+05C26` takes its size from the
/// first entry of DS:8FAA's with that many bytes free; none, or no file: no picture, the draw spent); a cloud's row a
/// draw & 3Fh; its angle a draw & 1FFh.
fn horizon_pictures(
    random: &mut crate::random::Random,
    (name, prefix, count): (u32, usize, u16),
    n: u16,
    (cloud, room): (bool, &mut usize),
) -> Vec<OnHorizon> {
    let sines = crate::movement::sines();
    let mut name = crate::to_nul(program().bytes(name, 13)).to_vec();
    let mut out = Vec::new();
    for _ in 0..n {
        let mut k = random.word() % count;
        if k == 0 {
            k = count;
        }
        let digits = [b'0' + (k / 10) as u8, b'0' + (k % 10) as u8];
        if count < 10 {
            if let Some(d) = name.get_mut(prefix) {
                *d = digits[1];
            }
        } else if let Some(d) = name.get_mut(prefix..prefix + 2) {
            d.copy_from_slice(&digits);
        }
        let file = String::from_utf8_lossy(&name).into_owned();
        let Ok(bytes) = crate::texts::game_file(&file) else { continue };
        if bytes.len() > *room {
            continue;
        }
        *room -= bytes.len();
        let row = cloud.then(|| random.word() & 0x3F);
        let angle = usize::from(random.word() & 0x1FF);
        let scaled = |s: i16| (((i32::from(s) * 0x2710) >> 16) as i16).wrapping_mul(2);
        out.push(OnHorizon { file, x: scaled(sines[angle]), z: scaled(sines[angle + 128]), row });
    }
    out
}
