//! A new game's start, the character made (the main menu's `+0113E` on): the story's cinematic (`+1ED99`), the
//! first game's set-up (`+2204C`: the clock, the provinces' weather), the new game's files (`+261E9`), then the game
//! (`+00C66`): the start dungeon's defaults (`+00997`), its load (`+00AA9`, world_loop's entry `+0A26F`, `+0A4ED`,
//! `load_level` `+0E880` reading START.MIF), to world_loop's first pass.

use rrc_runtime::Tick;
use rrc_runtime::original::program;

use crate::{Arena, Stage, unported};

/// The story's cinematic's FLC (DS:8085, `vision.flc`).
const CINEMATIC_FLC_NAME: &str = "VISION.FLC";

/// Where a cinematic's polls of the digital driver (7Ch) are in the pass's runs, from `start` (where the pass is) to
/// the song's fade after it (B1h): its frames' (with the narration, the callback's, `+230D1`) and the ask after the
/// loop (`+2F89E`'s `+23BAC`). The cinematics played one after another with no song between (the main quest's
/// ending's) are all there: each takes its own (`cinematic_of`).
fn polls(tick: &rrc_runtime::Tick, start: usize) -> Vec<usize> {
    let mut polls = Vec::new();
    for (i, (name, call)) in tick.inputs.runs().iter().enumerate().skip(start) {
        if name != "music_call" {
            continue;
        }
        match call.get("ax") as u16 {
            crate::music::VOC_PB_STAT => polls.push(i),
            crate::music::SET_REL_VOL => break,
            _ => {}
        }
    }
    polls
}

/// The cinematic's template (#1400): the story's text over its FLC; its song (DS:809A).
const STORY_TEMPLATE: u16 = 0x578;
const STORY_SONG: u16 = 0x809A;
/// The new game's start: the clock (`+013FC`): the minutes and the date's words (the year's as the original has
/// it: the next minute's date makes it the year again), the week.
const START_MINUTES: u32 = 0x548D0;
const START_DATE: [u16; 5] = [0xB7, 8, 0, 0x0C, 0];
const START_WEEK: u8 = 0x16;
/// The start dungeon (DS:4BD1): its MIF.
const START_LEVEL: &[u8] = b"start.mif";
/// The program's data segment's base in the image (DS:0).
const DS: u32 = 0x3BA00;
/// `+148F3`'s tables: each month's season (DS:3526), the 36 provinces' climates (DS:3532), and by climate the
/// weathers (DS:3556: a word, the five of each season after another).
const SEASONS: u32 = DS + 0x3526;
const CLIMATES: u32 = DS + 0x3532;
const WEATHERS: u32 = DS + 0x3556;
/// The weathers' places: 36 provinces' and cities' (DS:0A5A).
const PLACES: usize = 36;
/// The page frame's segment (DS:9030): the floor's words are its offsets, and the rows past a level's are it.
pub(crate) const PAGE_FRAME: u16 = 0xE000;
/// A level's map rows: 128 cells.
const ROW: usize = 128;
/// A creature's record's items (its +110: 40 of 19 bytes).
const CREATURE_ITEMS: usize = 40;

impl Arena {
    /// `+13EBB`'s end: the main menu's `+0113E` on, to the world's first pass.
    pub(crate) fn start_new_game(&mut self, tick: &Tick) {
        // +0113E: `cinematic_song_kept` 0 (the cinematic's song played), pointer_drawn's (the presentation's), DS:9288
        // 2Fh. Played live, the cinematic goes on at the ticks after (`cinematic_tick`), and this after it.
        self.music.cinematic_kept = 0;
        if self.cinematic(STORY_TEMPLATE, STORY_SONG, tick) {
            self.after_story(tick);
        }
    }

    /// The main menu's `+01162` on, the story's cinematic played: the game started.
    fn after_story(&mut self, tick: &Tick) {
        // +01162: the palette black (+16EF2).
        self.drawn.push(crate::drawn::Drawn::Darkened);
        self.player.state &= !4;
        self.first_game(tick);
        // +261E9: the running game's files the new game's, its slot the game's number.
        self.new_game_files();
        self.player.flags &= 0x7FFF;
        // +0102E: DS:CB8A the page frame, the music let go (+2FE28); then +00C66.
        self.music_driver.stop_song(tick);
        self.start_game(tick);
    }

    /// `+1ED99`: `song_playing` kept, the template `key` (`+2F969`: its speech's name), DS:137E 0, `minute_timers`'
    /// word at +2 the key, DS:101C 0, its text (`+1BCB4` with AX 2: a variant rolled; its lines, `+1EE80`); its song
    /// (the name at `song` in DS: the music let go, +2FE28, this one started, +2FA0F), the FLC played with it
    /// (`+23040`: its waits have no sync point, its frames and text the presentation's) and the narration
    /// (`narration.rs`); `song_playing` back, the music let go, `+04EFD`, and inside a building its song (`+264EF`), else the
    /// song that played (`song_playing`, if any) again.
    /// Whether it ended in the pass: a comparison plays it whole, as the run went; played live, it goes on frame by
    /// frame (`cinematic_tick`).
    fn cinematic(&mut self, key: u16, song: u16, tick: &Tick) -> bool {
        self.cinematic_of(CINEMATIC_FLC_NAME, key, song, tick, crate::cinematic::After::Story)
    }

    /// `cinematic` of the FLC `flc` (`+1ED9D`'s DI), what follows it played live `after`.
    pub(crate) fn cinematic_of(
        &mut self,
        flc: &str,
        key: u16,
        song: u16,
        tick: &Tick,
        after: crate::cinematic::After,
    ) -> bool {
        let playing = self.music.playing;
        let t = &mut self.clock.minute_timers;
        if t.len() >= 4 {
            t[2..4].copy_from_slice(&key.to_le_bytes());
        }
        let text = self.template_variant(key);
        // +1EE04: with `cinematic_song_kept` the song plays on as it was.
        if self.music.cinematic_kept == 0 {
            self.music_driver.stop_song(tick);
            self.music_driver.start_song(&crate::music::name_at(song), self.settings.music_volume);
        }
        // The FLC plays after what the pass drew so far (the creation's end: the palette black).
        self.drawn.push(crate::drawn::Drawn::Show);
        // +23040: the key queue emptied (+0710E); the FLC with its callback, frame by frame as the run went (the
        // driver's polls, the chunks after); `pointer_drawn` | 400h (+23086, after +1EE24 cleared it).
        crate::editor::empty_key_queue(tick);
        self.flc_over = 0x400;
        let text = crate::cinematic::text(&text, &self.player_name());
        let narrated = self.narrated.len();
        let mut cinematic = crate::cinematic::Cinematic::start(flc, &text, key, &mut self.narrated);
        // +2F75A's allocation of the narration's block: the heap's header it writes past the block's end.
        if cinematic.narration.is_some() {
            cinematic.block_end = tick.inputs.next_call("narration_block_end").map(|c| c.memory().to_vec());
            if cinematic.block_end.is_none() {
                unported("a narration's block allocated without the memory its end was left with (ACD.EXE+2F823)");
            }
        }
        // DS:9288: the taunt's F5h (`+1F28C`), the Imperial palace's 39h (`+041DA`).
        match after {
            crate::cinematic::After::Taunt { .. } => cinematic.colour = 0xF5,
            // +1ED2B: the vision's first part's 33h.
            crate::cinematic::After::Vision { first: true, .. } => cinematic.colour = 0x33,
            crate::cinematic::After::Palace { .. } => {
                cinematic.colour = 0x39;
                cinematic.in_order = true;
            }
            crate::cinematic::After::Ending { colour, loops, .. } => {
                cinematic.colour = colour;
                cinematic.loops = loops;
                cinematic.in_order = true;
            }
            // +00D32: DS:A902 | 200h, so it goes round till a key.
            crate::cinematic::After::Death { colour } => {
                cinematic.colour = colour;
                cinematic.loops = true;
                cinematic.before_show = true;
            }
            _ => {}
        }
        if !crate::story::recorded(tick) {
            self.live_cinematic =
                Some(crate::cinematic::Live { cinematic, playing, after, begins: self.narrated.split_off(narrated) });
            return false;
        }
        // The frames whose callback asked the driver whether the chunk still plays (with the digital driver, DS:8F62,
        // and no button down): each asks once, its answer the run's (hook `narration_status`).
        let mut polled = 0;
        if !self.digital_loaded {
            unported("a cinematic played without the digital driver (ACD.EXE+230BB: its text drawn till a key or a button)");
            cinematic.ended = true;
        }
        while !cinematic.ended {
            // Each frame as `cinematic_tick` plays it live: a key in the queue ends it (+065CD, +06697: the queue
            // emptied); else update_mouse (+065E0), whose buttons the callback tests. A frame's read of the mouse is
            // the original's (a click ends it; Rrecreate D198's play: the reads after it lined up only so).
            let queue = tick.inputs.at_site("ACD.EXE+065CD").bytes("key_queue").to_vec();
            if queue.get(0x6A..0x6C).is_some_and(|w| w != [0, 0]) {
                crate::story::flc_ended(tick);
                cinematic.cut();
                break;
            }
            self.mouse.update(&mut self.movement.buttons, tick);
            // +065F0: without DS:A902 200h any button ends it before the callback.
            if !cinematic.loops && self.movement.buttons != 0 {
                crate::story::flc_ended(tick);
                cinematic.cut();
                break;
            }
            let held = self.movement.buttons & 3 != 0;
            let mut ended = false;
            if !held {
                let Some(status) = tick.inputs.next_call("narration_status") else {
                    unported("a cinematic's frame past the driver's answers the run gave (ACD.EXE+230D9)");
                    break;
                };
                polled += 1;
                ended = status.get("ax") as u16 != 2;
            }
            cinematic.frame(ended, held, &mut self.narrated);
        }
        // The driver past what the cinematic made (its frames' polls and the ask after them), so what plays next
        // reads its own.
        if cinematic.narration.is_some()
            && let Some(&ask) = polls(tick, self.music_driver.position(tick.inputs.runs())).get(polled)
        {
            self.music_driver.passed(tick.inputs.runs(), ask);
        }
        // +0654A sets `timer_count` 0 as the FLC starts and after each frame's wait: the program's own write (Rrecreate
        // D97), which the reads after the cinematic see with what the timer counted since.
        tick.inputs.write("timer_count", 0, &[0, 0]);
        self.cinematic = Some(cinematic);
        self.cinematic_ended(tick, playing);
        true
    }

    /// Played live (Rrecreate D176): a cinematic's next frame (`+0654A`'s round): a key in the queue ends it before
    /// the frame (`+06697`: the keys let go, the queue emptied); else the frame, its callback told whether the narration's
    /// chunk still plays (the platform's digitized sound: the driver's status 2) and whether a button is down. Ended,
    /// the rest of `+1ED99`, then the game.
    pub(crate) fn cinematic_tick(&mut self, tick: &Tick) {
        let Some(mut live) = self.live_cinematic.take() else { return };
        let queue = tick.inputs.bytes("key_queue");
        let key = queue.get(0x6A..0x6C).is_some_and(|w| w != [0, 0]);
        // What this tick shows.
        live.cinematic.shown.clear();
        if !key {
            let begins = std::mem::take(&mut live.begins);
            let status = tick.inputs.calls("sample_status").first();
            let playing = !begins.is_empty() || status.is_some_and(|c| c.get("ax") == 2);
            let left = status.filter(|_| begins.is_empty() && playing).map(|c| c.get("left_ms"));
            let joins = crate::cinematic::joins(left, live.cinematic.speaks_on());
            self.narrated.extend(begins);
            let before = self.narrated.len();
            // +065E0: update_mouse (move_buttons), which the callback tests.
            self.mouse.update(&mut self.movement.buttons, tick);
            let held = self.movement.buttons & 3 != 0;
            live.cinematic.frame(!playing || joins, held, &mut self.narrated);
            self.narrated.iter_mut().skip(before).for_each(|chunk| chunk.joined = joins);
        }
        if key || live.cinematic.ended {
            if key {
                live.cinematic.cut();
                crate::story::flc_ended(tick);
            }
            self.cinematic = Some(live.cinematic);
            self.cinematic_ended(tick, live.playing);
            match live.after {
                crate::cinematic::After::Story => self.after_story(tick),
                crate::cinematic::After::Vision { first: true, site } => {
                    if self.vision_second(tick, site) {
                        self.vision_done(tick, site);
                    }
                }
                crate::cinematic::After::Vision { first: false, site } => {
                    self.vision_ended();
                    self.vision_done(tick, site);
                }
                crate::cinematic::After::Palace { playing } => {
                    self.imperial_palace_entered(tick, playing);
                    // +0A3C5: the pass's end, the world left (`world_flags` 80h). What the town did between (its
                    // creatures', its floor's and its weather's step) is not made: the town is let go.
                    self.moved = self.player.position.clone();
                    self.level_left(tick);
                }
                crate::cinematic::After::Ending { stage, .. } => self.ending_from(tick, stage),
                crate::cinematic::After::Death { .. } => self.game_over(tick),
                crate::cinematic::After::Taunt { kind, level } => {
                    self.taunt_ended();
                    let quests = self.quests();
                    self.encounter_made(tick, kind, level, &quests, true);
                    unported("the pass's rest after Jagar Tharn's taunt played live (ACD.EXE+1A34E on)");
                }
            }
            return;
        }
        self.cinematic = Some(live.cinematic.clone());
        self.live_cinematic = Some(live);
    }

    /// `+04EFD`: the view's rectangle (`view_rect`, its ends inclusive) filled with colour 0 in the buffer (DS:9288 0,
    /// the fill's colour, which each drawing sets again before reading it).
    pub(crate) fn view_cleared(&mut self) {
        let r = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let (x, y) = (r(0), r(1));
        let (w, h) = (r(2).wrapping_sub(x).wrapping_add(1), r(3).wrapping_sub(y).wrapping_add(1));
        self.drawn.push(crate::drawn::Drawn::Clear(x, y, w, h));
    }

    /// `+264EF`: inside a building (`location_kind` 4) its song (DS:0FF0's name) started (`+2FA0F`: none with the driver
    /// not loaded or the offset FFFFh), `song_playing` left as it was, so the pass's own song (`+22EB0`) starts it again
    /// where that differs.
    pub(crate) fn building_song_started(&mut self) {
        let offset = self.town.building_song;
        if offset == 0xFFFF {
            return;
        }
        let name = crate::music::name_at(offset);
        self.music_driver.start_song(&name, self.settings.music_volume);
    }

    /// `+1EE48` on: `song_playing` back, the music let go, `+04EFD`, and inside a building its song (`+264EF`), else the
    /// one that played.
    fn cinematic_ended(&mut self, tick: &Tick, playing: u16) {
        // Its last frame stays meanwhile.
        tick.inputs.worked_for(crate::cinematic::LEFT);
        // +2F89E: what is still said is cut off.
        self.voice_stopped(tick);
        self.music.playing = playing;
        // +1EE50: with `cinematic_song_kept`, nothing more.
        if self.music.cinematic_kept != 0 {
            return;
        }
        self.music_driver.stop_song(tick);
        self.view_cleared();
        if self.level.location_kind == 4 {
            self.building_song_started();
        } else if self.music.playing != 0 && self.music.playing != 0xFFFF {
            // +2FA20: a name's offset of FFFFh starts nothing (the death's path, +00CD3, sets it).
            let name = self.song_name(self.music.playing);
            self.music_driver.start_song(&name, self.settings.music_volume);
        }
    }

    /// `+2204C`, the first game (unless DS:3B07 & 1, `first_game_done`, then set): the allocations (the creatures' records: 8, all 0), the
    /// table at DS:1B94 (unmapped), the clock (`+013FC`), the weapon's kind (`+03C4C`), the weather (`+148F3`), the
    /// spells' files (`+2A381`: not ported), `player_state` | 2000h, the start-up's flats (`+22014`: not ported),
    /// DS:CD00 FFFFh.
    pub(crate) fn first_game(&mut self, tick: &Tick) {
        if self.first_game_done & 1 != 0 {
            return;
        }
        self.first_game_done |= 1;
        self.liquid_forgotten();
        let record = crate::Creature {
            items: vec![Default::default(); CREATURE_ITEMS],
            ..Default::default()
        };
        self.creatures = Some(vec![record; 8]);
        self.saved.enemies = vec![0; 8 * usize::from(crate::creatures::RECORD)];
        self.clock.minutes = START_MINUTES;
        self.clock.date = START_DATE.to_vec();
        self.clock.week = START_WEEK;
        crate::calendar::light(&mut self.clock, self.level.noon_light != 0);
        self.weapon.follow_type(self.player.flags);
        self.weather();
        self.read_spells(self.games.slot);
        self.player.state |= 0x2000;
        // +22014: the start-up's flats read (their pictures the presentation's; their frames into `flat_frames` from
        // its first, `+0BED8`), the level's after them.
        let start = crate::textures::start_flats();
        self.level.flat_base = start as u16;
        // +22084: the creatures' records' 20F0h bytes allocated, their segment kept; live, where DOS gives it.
        let segment = tick.inputs.next_call("creatures_allocated").map_or(0x6B4E, |c| c.get("dx") as u16);
        self.spells.creature_segment = segment;
        for n in 0..start.min(crate::FLAT_FRAMES) {
            let name = crate::textures::start_flat(n as u8).unwrap_or_default();
            self.level.flat_loaded(n, &name);
        }
    }

    /// `+148F3`: each of the 36 places' weather, by its climate and the season (`+14C16`: the month, DS:3526's):
    /// a roll of 100 (`+161D2`), above 89 the fifth, above 69 the fourth, below 10 the first, below 30 the second,
    /// else the third.
    pub(crate) fn weather(&mut self) {
        let p = program();
        let year = self.clock.minutes % 518_400;
        let month = (year / 43_200).min(12);
        let season = u32::from(p.bytes(SEASONS + month, 1)[0]);
        let climates = p.bytes(CLIMATES, PLACES);
        let mut weather = Vec::with_capacity(PLACES);
        for &climate in climates {
            let at = p.u16s(WEATHERS + 2 * u32::from(climate), 1)[0];
            let five = p.bytes(DS + u32::from(at) + 5 * season, 5);
            let r = crate::attributes::roll(&mut self.random, 100);
            // In the original's order: above 89, above 69, below 10, below 30.
            let pick = if r > 89 {
                4
            } else if r > 69 {
                3
            } else if r < 10 {
                0
            } else if r < 30 {
                1
            } else {
                2
            };
            weather.push(five[pick]);
        }
        self.weather = weather;
    }

    /// `+00C66`: the task lists (`+00B4F`: world_loop's), `level_file_name` the start dungeon's MIF and DS:0A22 its
    /// name ("Imperial Dungeons", unmapped), `world_flags` & 7FFBh, `location_kind` 2, `level_number` 0,
    /// `options` | 1 (a new game's: +00C98 takes it back as the level is left); then `+00997`.
    fn start_game(&mut self, tick: &Tick) {
        self.menu_return = crate::FROM_START;
        self.place_called(None);
        let name = &mut self.level.file_name;
        name.resize(name.len().max(START_LEVEL.len() + 1), 0);
        name[..START_LEVEL.len()].copy_from_slice(START_LEVEL);
        name[START_LEVEL.len()] = 0;
        // +00C74: the record's name the start dungeon's (DS:4BDB), to its NUL (`+09CA4`).
        let start_name = program().bytes(DS + 0x4BDB, 0x14);
        let end = start_name.iter().position(|&b| b == 0).map_or(start_name.len(), |n| n + 1);
        let record = &mut self.location.name;
        record.resize(record.len().max(0x14), 0);
        record[..end].copy_from_slice(&start_name[..end]);
        self.flags.world &= 0x7FFB;
        self.level.location_kind = 2;
        self.level.number = 0;
        self.shake.options |= 1;
        // +00B4F: the start dungeon's leaving task (DS:CD4E); enter_level's MIF the record's (SI 0A36h).
        self.town.leave_task = crate::places::START_LEAVE;
        self.town.cell_text_task = crate::places::CELL_TEXT_TASK;
        let file = self.level.file_name.clone();
        self.level.set_mif(&file);
        self.level_defaults(tick);
    }

    /// `+00997`: the light's tables (`+00B89`: NORMAL.LGT, the presentation's), DS:0F81 0, DS:C8FC 0Dh, DS:C8FD 2,
    /// `player_state` | 800h, `world_flags` & 7FFBh, `world_flags2` & FDFFh, `dark_colours` 70h, DS:CB84 0 (the
    /// INF none yet), `music_level` FFh, DS:430E 0; then `+00AA9`.
    pub(crate) fn level_defaults(&mut self, tick: &Tick) {
        self.drawn.push(crate::drawn::Drawn::LightTables { fog: false });
        self.player.state |= 0x800;
        self.flags.world &= 0x7FFB;
        self.flags.world2 &= 0xFDFF;
        self.sight.dark = vec![0x70, 0x70];
        self.music.level = 0xFF;
        self.music.hold = 0;
        self.enter_level(tick);
    }

    /// `+00AA9`: the buttons let go (`+08FC4`), `interface_state` | 80h, `level_text_count` 0, DS:C37F the level's
    /// MIF; `+22B9B`: the weapon's frame 0, DS:C38C 0, `world_setup`, `+05D70`, the held items none (and DS:0F88's
    /// 32 words); the actors' flags (`+01776`); the automap's files (`+03503`); then world_loop.
    pub(crate) fn enter_level(&mut self, tick: &Tick) {
        // Read out (a live play: the button still down) it goes on, the comparison showing where it no longer
        // follows the original.
        let _ = self.release_buttons(tick, 0xFF);
        self.interface.stale = true;
        self.level.text_count = 0;
        self.weapon.frame = 0;
        self.world_setup();
        self.held_items.iter_mut().for_each(|b| *b = 0xFF);
        self.pilfered = vec![0xFFFF; crate::clicks::PILFERED];
        // +01776: each actor gone (4000h), the 8 enemies' from the 15th also not drawn (8000h).
        for (i, actor) in self.actors.iter_mut().enumerate() {
            actor.flags = if i < crate::creatures::ENEMIES {
                0x4000
            } else {
                0xC000
            };
        }
        self.automap_files(tick);
        self.world_entry(tick);
    }

    /// world_loop's entry (`+0A26F`): `timer_count` 0, DS:D80A FF9Ch and `wall_height` 100, `max_walk_speed`
    /// DS:C390's, the view's height 60; the view's rectangle (`+0A5D1`, the presentation's); the level (`+0A4ED`);
    /// its INF (`+0EC03`); the doors (`+0A8EF` with DS:CD42: `level_entered`); the player where the view is; the
    /// first pass from the loop's top.
    fn world_entry(&mut self, tick: &Tick) {
        tick.inputs.write("timer_count", 0, &[0, 0]);
        self.level.wall_height = 100;
        // +0A281: `max_walk_speed` the speeds' last (`walk_base_speed`).
        self.movement.max_speed = self.movement.base_speed;
        self.moved.z = 60;
        // +0A28D: view_clip, its clip put back after the doors' task (+0A2A0): interface_redraw's doesn't outlast it.
        self.view_clip();
        self.level_load(tick);
        self.read_inf();
        // DS:CD42's task, which world_setup set.
        self.level_entered(tick);
        self.clip = self.clip_kept.clone();
        self.player.position.x = self.moved.x;
        self.player.position.z = self.moved.z;
        self.player.position.y = self.moved.y;
        self.stage = Stage::Game;
        // The first pass draws from where the level put the view, as the loop's top finds it.
        self.drawn.push(crate::drawn::Drawn::ViewStart {
            camera: crate::view::Camera {
                x: self.moved.x as i16,
                z: self.moved.z,
                y: self.moved.y as i16,
                angle: self.player.angle,
            },
            sight: self.sight.clone(),
            flags: self.flags.clone(),
            before: self.view_drawn.map(|_| self.view_liquid.unwrap_or(0)),
        });
        self.from_top(tick);
    }

    /// `+0A561`'s planes' tables' blocks, allocated on what the heap held there, which their rows past a build keep:
    /// hooks `planes_floor_memory` and `planes_ceiling_memory` give it, for the presentation; then (`+0A59C`) the
    /// light tables' block made, its 14th table's first 16 entries zeros (`Drawn::DarkTable`).
    pub(crate) fn planes_allocated(&mut self, tick: &Tick) {
        self.drawn.push(crate::drawn::Drawn::DarkTable { filled: false });
        let floor = tick.inputs.next_call("planes_floor_memory");
        let ceiling = tick.inputs.next_call("planes_ceiling_memory");
        match (floor, ceiling) {
            (Some(f), Some(c)) => {
                let at = self.level.tables.builds.len();
                self.level.tables.allocated = Some((at, f.memory().to_vec(), c.memory().to_vec()));
            }
            _ => unported(
                "the planes' tables' blocks without the memory they were allocated on (ACD.EXE+0A561): the rows the \
                 presentation kept",
            ),
        }
    }

    /// `+0A4ED`: `floor_limit` the page frame's C00h on (its water and lava), DS:C2C2's 32 words FFFFh, the rain
    /// (`+0E322`: none but in DS:BB09's 82h), DS:? 60h words 8000h (`+0E122`), `liquid_seen` 1, the water's
    /// animation, the view's tables (`+0A561`, `+0DA8E`); then, without a loader of the level's own (DS:CD5E),
    /// `load_level` from DS:C37F, unless it begins with `#`; then DS:CD2A's task and `+0E5C9`.
    fn level_load(&mut self, tick: &Tick) {
        self.level.floor_limit = PAGE_FRAME + 0xC00;
        self.view.moving_walls.resize(64, 0);
        self.view.moving_walls[..32].fill(0xFFFF);
        self.missiles.lights_off();
        self.sight.liquid = 1;
        self.snow_set();
        // +0A513: the water's animation (`+0DFDB`), read unless DS:CD00 names it.
        self.liquid_read(crate::WATER_FILE);
        // +0E122: DS:BB0C's 60h words 8000h, no moving light (`missiles.lights_off` above). +0DFDB: the liquid's
        // animation read into the pages from DS:C8F2's (5 frames), unless DS:CD00 names the one read last: the
        // presentation's (`textures::animation`). +0A561: the renderer's own (its unrolled code `+0DE1F` makes,
        // DS:CD8A..CD90; its buffers, DS:CD76..CD86, which only the walls' walk, the floor's half and the planes'
        // tables read) and the flats' light block (`+0AAA2`): the port's renderer and `textures::pages` have their own.
        self.planes_allocated(tick);
        // +0A523: the planes' tables built.
        let rows = self.level.table_rows(self.steps.bob);
        self.level.tables.build(self.flags.world, self.moved.z, self.player.angle, self.level.wall_height, rows);
        // +0A529: DS:C3B0's task (`+04632`), then DS:C37F's MIF, unless it begins with `#` (a town's, made before),
        // then DS:CD2A's task (`+045B2`).
        self.dungeon_loaded(tick);
        if self.level.mif_name().first() != Some(&b'#') {
            self.load_level();
        }
        self.level_settled();
        // +0E5C9, outdoors: the sky's pictures read into their pages again (the sun, the moons, the stars'), its 40
        // stars made again (+0E77A, from the program's own seed, DS:CB6E: the game's seed put back after) and DS:CB36
        // FFh, so that the moons' frames are decoded again for the day. All of it is the presentation's (`sky::Sky`,
        // made at the first outdoor pass): the same files, seed and day give the same sky.
    }

    /// DS:CD2A's task, which world_setup set (`+045B2`): coming back to a town from inside, the view where the building
    /// was entered from (DS:0FCE); with
    /// `player_state` & 800h (a dungeon's) no citizens (`+01793` with none) and with `world_flags2` & 800h `+02974`;
    /// else in a town by day (`time_of_day` 100h to 300h) 15 citizens of speed 10 (`+01793`) and their pictures
    /// (`+017F9`, the presentation's); in the wilderness its chunks read first (`+21934`), and 7 citizens where the
    /// view's chunk has people (`+21808`).
    fn level_settled(&mut self) {
        // +045B2: outside a building or a dungeon, the place a building was entered from (DS:0FCE, taken), the view
        // there.
        let kind = self.level.location_kind;
        if kind != 4 && kind != 2 && self.town.back.first().is_some_and(|&x| x != 0) {
            self.moved.x = std::mem::replace(&mut self.town.back[0], 0);
            self.moved.y = self.town.back.get(1).copied().unwrap_or(0);
        }
        if self.player.state & 0x800 != 0 {
            // +045E7: a made dungeon's level made and the view at its way up (+02974).
            if self.flags.world2 & 0x800 != 0 {
                self.made_settled();
            }
            return;
        }
        if self.flags.world & 4 == 0 {
            return;
        }
        // +04607: the wilderness's chunks read (+21934), and its citizens 7 where the view's chunk has people
        // (+21808), else none.
        let mut count = 0x0F;
        if self.flags.world2 & 0x200 != 0 {
            self.wild_chunks(false);
            if !self.wild_peopled() {
                return;
            }
            count = 7;
        }
        if !(0x100..=0x300).contains(&self.clock.time_of_day) {
            return;
        }
        let view = (self.moved.x, self.moved.y);
        let (mut listed, mut played) = (Vec::new(), Vec::new());
        self.creatures_seen(view, &mut listed, &mut played).place_citizens(count, 0x0A);
    }

    /// DS:C3B0's task, which world_setup set (`+04632`): `world_flags` | 1 for a race 6 or a class C9h (the player's
    /// record's +4, +5), DS:42B9 0, the horizon (`+231F9` outdoors, unless `player_state` & 800h; else the palette:
    /// the presentation's), `minute_start` the clock's count.
    pub(crate) fn dungeon_loaded(&mut self, tick: &Tick) {
        let r = &self.player.record;
        if r.class == 0xC9 || r.race == 6 {
            self.flags.world |= 1;
        }
        // +0464A: DS:42B9 0, the terrain's pictures none.
        self.town.horizon.terrain_count = 0;
        self.town.horizon.terrain.clear();
        let outdoors = self.flags.world2 & 0x200 != 0 || self.flags.world & 4 != 0;
        if self.player.state & 0x800 == 0 && outdoors {
            self.horizon_made(None);
        } else {
            // +0466E: `pal.col` (DS:1304) to the DAC.
            let name =
                crate::texts::name(rrc_runtime::original::program().bytes(0x3BA00 + 0x1304, 13));
            self.drawn.push(crate::drawn::Drawn::Palette(name));
        }
        self.clock.minute_start = tick.inputs.at_site("ACD.EXE+04684").u16("timer_count");
    }

    /// `load_level` (`+0E880`): the level's MIF (`level_file_name`) opened, DS:C765 0, DS:BC90's 0x600 bytes 0 (the
    /// lights), the map's and the floor's segments; its MHDR into `level_header`, `level_number` its +18 (DS:BB0B's
    /// next level none: FFh); the level's chunks (`read_level_chunks`, past its `LEVL`s to the level's: `+0EB88`);
    /// then the view where MHDR's first start is (its +2 and +10), unless outdoors (`world_flags2` & 200h).
    pub(crate) fn load_level(&mut self) {
        let name = self.level.mif_name().to_vec();
        self.load_level_named(&name);
    }

    /// `load_level` with the MIF `name` (its SI: a made dungeon's blank.mif, `+028BC`).
    pub(crate) fn load_level_named(&mut self, name: &[u8]) {
        // +0E88B: the view's lights are taken again; +0E899: the level's lights (DS:BC90's 600h bytes) none.
        self.sight.light_block = 0xFFFF;
        self.level.lights.iter_mut().for_each(|w| *w = 0);
        self.level.target_count = 0;
        // +0E89E: the map's 8000h bytes allocated, its segment `level_map_segment` (+0E8A1); the floor's (+0E8A8) the
        // port's own vector.
        self.map_block(false);
        let name = crate::texts::name(name);
        let mif = match crate::texts::game_file(&name) {
            Ok(mif) => mif,
            Err(e) => {
                unported(&format!("the level's MIF: {e}"));
                return;
            }
        };
        let chunks = chunks(&mif);
        let mut chunks = chunks.iter();
        let Some((b"MHDR", header)) = chunks.next().map(|(t, b)| (t, b)) else {
            unported("a MIF that doesn't begin with its MHDR");
            return;
        };
        let header_len = self.level.header.len();
        self.level.header = header.clone();
        self.level.header.resize(header_len.max(61), 0);
        self.level.number = self.level.header[18];
        let width = usize::from(crate::header_word(&self.level, 21));
        let depth = usize::from(crate::header_word(&self.level, 23));
        // +0EB88: past `level_number` LEVLs (each its tag and length read, then skipped), into the level's.
        let mut levels = chunks.filter(|(tag, _)| tag == b"LEVL");
        let Some((_, levl)) = levels.nth(usize::from(self.level.number)) else {
            unported("a MIF without the level's LEVL");
            return;
        };
        for (tag, body) in self::chunks(levl) {
            self.level_chunk(&tag, &body, width, depth);
        }
        // +06766: the MIF's file let go: its DOS handle closed, or for a GLOBAL.BSA member the flag ACD.EXE+06839 its
        // open set cleared (back to 0 after every file, cell's tick 95). The port reads a file whole and holds no
        // handle: nothing to let go.
        if self.flags.world2 & 0x200 == 0 {
            self.moved.x = crate::header_word(&self.level, 2);
            self.moved.y = crate::header_word(&self.level, 10);
        }
    }

    /// `read_level_chunks`' chunk: LOCK the locks (3 bytes each), TRIG the texts' cells (4 bytes each), TARG
    /// DS:C6E5 (2 bytes each), TEXT the texts in EMS, LITE the lights (6 bytes each), FLOR the floor, MAP1 the map,
    /// MAP2 the second map (`world_flags` | 4), NAME DS:C294, INFO the INF's name (DS:E2BE, unless DS:CB84 has one);
    /// any other skipped.
    pub(crate) fn level_chunk(&mut self, tag: &[u8], body: &[u8], width: usize, depth: usize) {
        let into = |to: &mut Vec<u8>| {
            let n = body.len().min(to.len());
            to[..n].copy_from_slice(&body[..n]);
        };
        match tag {
            b"LOCK" => {
                into(&mut self.level.locks);
                self.level.lock_count = (body.len() / 3) as u8;
            }
            b"TRIG" => {
                let words = body.len() / 2;
                for (i, w) in body
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .take(words.min(self.level.texts.len()))
                    .enumerate()
                {
                    self.level.texts[i] = u16::from_le_bytes(*w);
                }
                self.level.text_count = (body.len() >> 2) as u8;
            }
            b"LITE" => {
                self.level.light_count = (body.len() / 6) as u16;
                if self.level.lights.len() * 2 < body.len() {
                    unported(
                        "more lights than `level_lights` holds: the original reads on (ACD.EXE+0E9CB)",
                    );
                }
                for (word, light) in self.level.lights.iter_mut().zip(body.chunks_exact(2)) {
                    *word = u16::from_le_bytes([light[0], light[1]]);
                }
            }
            b"FLOR" => self.floor = Some(map_layer(body, PAGE_FRAME, width, depth)),
            b"MAP1" => self.map = Some(map_layer(body, 0, width, depth)),
            b"MAP2" => {
                self.flags.world |= 4;
                self.map2 = Some(map_layer(body, 0, width, depth));
            }
            b"TARG" => {
                self.level.targets.resize(64, 0);
                for (t, w) in self.level.targets.iter_mut().zip(body.as_chunks::<2>().0) {
                    *t = u16::from_le_bytes(*w);
                }
                self.level.target_count = (body.len() >> 1) as u8;
            }
            // +0EA67: the level's name, which nothing reads but a save.
            b"NAME" => self.saved.set_game_bytes(LEVEL_NAME, body),
            b"TEXT" => unported("a MIF's TEXT chunk"),
            _ => {}
        }
    }
}

/// DS:C294, the level's name as its MIF's NAME chunk has it.
const LEVEL_NAME: usize = 0xC294;

/// A MIF's chunks: a tag of 4 bytes, a u16 length, the body.
pub(crate) fn chunks(bytes: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 6 <= bytes.len() {
        let tag = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
        let len = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
        let body = bytes
            .get(at + 6..at + 6 + len)
            .unwrap_or(&bytes[at + 6..])
            .to_vec();
        out.push((tag, body));
        at += 6 + len;
    }
    out
}

/// `+0EAE4` and `+0F321`: a map's layer: its size, then LZHUF, `width` words a row for `depth` rows, each word `add`
/// more, into rows of 128; the rest of each row and the rows past the depth the page frame's segment.
fn map_layer(body: &[u8], add: u16, width: usize, depth: usize) -> Vec<u16> {
    let size = usize::from(u16::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
    ]));
    let bytes = rrc_runtime::codecs::lzhuf(body.get(2..).unwrap_or(&[]), size);
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&w| u16::from_le_bytes(w))
        .collect();
    let mut layer = vec![PAGE_FRAME; ROW * ROW];
    for row in 0..depth.min(ROW) {
        for x in 0..width.min(ROW) {
            let word = words.get(row * width + x).copied().unwrap_or(0);
            layer[row * ROW + x] = word.wrapping_add(add);
        }
    }
    layer
}
