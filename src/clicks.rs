//! A left click in the 3D view (ACD.EXE+289DE, the middle zone's mover) and what comes of it. A mode
//! waiting for a cell (a spell's) takes it, or a door the view found under the click opens; else the
//! click is kept for the view (`view_click`). In the next pass the view's flat drawer finds what is
//! under it as it draws and calls a hook with it (ACD.EXE+22DBB). The step finds what the view found by
//! walking it unpainted (`Arena::view_walks`): the pick, and the wall it faces and the door it found
//! (`view_faced`, `view_door`). The command keys then act on the pick (ACD.EXE+1F4AC): an item is picked up
//! (ACD.EXE+2998C).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::combat::distance;
use crate::movement::{Mouse, Movement, Walker};
use crate::{Actor, Flags, Level, Player, texts, view};

/// What the view's pick is for a still flat: `picked`, where the hook copies the view's record of it.
pub const PICKED: u16 = 0x3D96;
/// The actors' records in the data segment (`actors`, DS:0AB3), the enemies' from 0C57.
const ACTORS: u16 = 0x0AB3;
/// The first actor's record (DS:0AB3), for what tells an actor's pick from others.
pub(crate) const ACTORS_START: u16 = ACTORS;
/// The program's second data segment (3276h), which holds a locked door's texts.
const TEXTS: u32 = 0x32760;
pub(crate) const ENEMIES: u16 = 0x0C57;
/// "You see a worthless key..." (DS:7CD3): a key's flat clicked with no text at its cell (`+29BDC`).
const WORTHLESS_KEY: u16 = 0x7CD3;
pub(crate) const ACTORS_END: u16 = 0x0D37;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// `view_click`: the last click kept for the view, mouse_x + 4 and mouse_y + 4.
    pub click: Vec<u16>,
    /// `view_click_modes`: nonzero, a mode that takes the next click's cell (a spell's).
    pub click_modes: Vec<u16>,
    /// `moving_walls` (DS:C2C2): 32 cells whose walls are dissolving (FFFFh none), then a word for each, its mode (0, 1
    /// the way back) and how far it's got (0 to 0Dh).
    #[serde(default)]
    pub moving_walls: Vec<u16>,
    /// What the view's pick is in the pass (DS:CB5E): `PICKED` for a flat, an actor's record, 0 none.
    /// World_loop clears it at the pass's end (ACD.EXE+0A414), so the sync points never see it.
    #[serde(default)]
    pub pick: u16,
    /// `view_faced`: the cell of the last face the view drew under the mouse's column (FFFFh none).
    pub faced: u16,
    /// `view_door`: the last door face the view drew, its columns (x0, x1) and its cell (x, y).
    pub door: Vec<u16>,
    /// `cell_text_shown`, `cell_sound_played`: the camera cell's text and sound the view last gave
    /// (`+0D39B`), FFh none.
    pub text_shown: u8,
    pub sound_played: u8,
    /// `side_kind`, `side_direction`, `diagonal_direction`: what the view's walks leave to the next.
    pub side_kind: u8,
    pub side_direction: i16,
    pub diagonal_direction: i16,
    /// `view_flat_look` (DS:D7DE's +0Eh): the last animated flat's frames the view drew, which a still flat
    /// picked keeps (`view::Found::flat_look`).
    #[serde(default)]
    pub flat_look: u8,
    /// `face_steps` (DS:BAEE, and DS:BAF0 the same): the last face's steps the view drew (`+0AFD6`), kept between
    /// passes; `+0C2AA` moves a record by its bytes (quirk `renderer_moves_by_record`).
    #[serde(default)]
    pub face_steps: u16,
}

impl View {
    /// What the view's last walk left (`view::Side`).
    pub fn side(&self) -> view::Side {
        view::Side {
            kind: self.side_kind,
            direction: self.side_direction,
            diagonal: self.diagonal_direction,
        }
    }

    pub fn set_side(&mut self, side: view::Side) {
        (self.side_kind, self.side_direction, self.diagonal_direction) =
            (side.kind, side.direction, side.diagonal);
    }
}

/// The actors' and their hit effects' records in the data segment (`actors`, `hit_effects`), 28 bytes each.
const RECORD: u16 = 28;
const HIT_EFFECTS: u16 = 0x5F6A;

/// The flat drawer's hook for what is under a click (ACD.EXE+22DBB, at DS:CD3A), each time the view found
/// one (`view::Pick`): a still flat's record, the view's at D7DEh, is copied to `picked` (DS:3D96); an
/// actor stays what it is; anything else (a hit effect) is nothing.
pub fn pick(view: &mut View, picked: &mut Actor, found: view::Pick, listed: &[(bool, usize)]) {
    view.pick = match found {
        view::Pick::Flat {
            x,
            z,
            y,
            number,
            frame,
            look,
            scale,
        } => {
            // DS:D7DE as +0D18E leaves it (its other fields untouched since the start: 0), and +22DDA's, before
            // the copy: its x, its bytes swapped, plus its y.
            *picked = Actor {
                x,
                z,
                y,
                state: number,
                frame,
                look,
                scale,
                ..Actor::default()
            };
            picked.data = x.rotate_right(8).wrapping_add(y);
            PICKED
        }
        view::Pick::Listed(k) => {
            let (effect, index) = listed.get(k).copied().unwrap_or((true, 0));
            let at = if effect { HIT_EFFECTS } else { ACTORS }.wrapping_add(RECORD * index as u16);
            if (ACTORS..ACTORS_END).contains(&at) {
                at
            } else {
                0
            }
        }
    };
}

impl Walker<'_> {
    /// The middle zone's mover (ACD.EXE+289DE): a left click in the view.
    pub fn click_view(&mut self, tick: &Tick) {
        if !self.click_modes() {
            return;
        }
        // +28BE2: a click a spell waits for; one that isn't thrown (at a target it touches) goes on as any click.
        if self.weapon.blocked != 0 && self.spell_click_throws() {
            self.spell_thrown();
            return;
        }
        if self.player.record.flags & 0x40 != 0 {
            return;
        }
        self.faced_wall();
        self.movement.speed = 0;
        if self.flags.world & 4 == 0 && self.door(tick) {
            return;
        }
        // ACD.EXE+28CAC: kept for the view, which finds what is under it.
        self.flags.world2 |= 0x80;
        self.view.click = vec![self.mouse.x.wrapping_add(4), self.mouse.y.wrapping_add(4)];
    }

    /// `+289E8` to `+28BD5`: what a place spell's next click does (`view_click_modes`): Passwall takes the faced wall,
    /// Pitfalls makes a pit of the cell clicked, Open and Wizard Lock act on the faced door. False when it's all the click
    /// does; a refusal's text, and the click goes on.
    fn click_modes(&mut self) -> bool {
        let mode = |modes: &[u16], i: usize| modes.get(i).copied().unwrap_or(0);
        let modes = &self.view.click_modes;
        let (wall, pit, open, lock) = (
            mode(modes, 0),
            mode(modes, 1),
            mode(modes, 2),
            mode(modes, 4),
        );
        let faced = self.view.faced;
        if wall != 0 {
            if wall as i16 >= 0 {
                // +28A3B: a wall made at the clicked cell, empty and with no one in it (`+28CE7`): the floor's
                // texture and 1 its texture in both bytes (the floor's word is its texture's segment in the page
                // frame), rising (`moving_wall`, mode 1 from 0Dh), one wall fewer to make.
                let Some(cell) = self.clicked_cell() else {
                    self.spell_refused();
                    return true;
                };
                let at = usize::from(cell >> 1);
                if self.map[at] != 0 || crate::missiles::actor_in_cell(self.actor_cells, cell, self.missile_hit) {
                    self.spell_refused();
                    return true;
                }
                let floor = self.floor_cells[at].wrapping_sub(crate::new_game::PAGE_FRAME);
                let texture = ((floor >> 8) as u8).wrapping_add(1);
                self.map[at] = u16::from_le_bytes([texture, texture]);
                self.moving_wall(cell, 0x0D01);
                self.view.click_modes[0] = wall.wrapping_sub(1);
                return false;
            }
            if faced == 0xFFFF {
                return false;
            }
            let word = self.map[usize::from(faced >> 1)];
            let [lo, hi] = word.to_le_bytes();
            let texture = lo & 0x3F;
            if lo != hi
                || word == 0
                || self.level.exit_walls.contains(&texture)
                || self.level.special_walls.contains(&texture)
            {
                self.spell_refused();
                return true;
            }
            self.moving_wall(faced, 0);
            self.view.click_modes[0] = wall.wrapping_add(1);
            return false;
        }
        if self.player.position.z > 0 && pit != 0 {
            if pit as i16 >= 0 {
                // +28ACA: a pit or water at the clicked cell with no one in it (`+28CE7`) filled: its floor the
                // page frame's first texture, one fewer to fill.
                let Some(cell) = self.clicked_cell() else {
                    self.spell_refused();
                    return true;
                };
                let at = usize::from(cell >> 1);
                if crate::missiles::actor_in_cell(self.actor_cells, cell, self.missile_hit)
                    || self.floor_cells[at] < self.level.floor_limit
                {
                    self.spell_refused();
                    return true;
                }
                self.floor_cells[at] = crate::new_game::PAGE_FRAME;
                self.view.click_modes[1] = pit.wrapping_sub(1);
                return false;
            }
            let Some(cell) = self.clicked_cell() else {
                self.spell_refused();
                return true;
            };
            // +28AD4: `+28CE7`.
            if crate::missiles::actor_in_cell(self.actor_cells, cell, self.missile_hit)
                || self.map[usize::from(cell >> 1)] != 0
                || self.floor_cells[usize::from(cell >> 1)] >= self.level.floor_limit
            {
                self.spell_refused();
                return true;
            }
            self.floor_cells[usize::from(cell >> 1)] = self
                .level
                .floor_limit
                .wrapping_add(u16::from(self.sight_liquid) << 8);
            self.view.click_modes[1] = pit.wrapping_add(1);
            return false;
        }
        if open != 0 {
            if faced == 0xFFFF {
                self.flags.world2 |= 0x80;
                self.view.click = vec![self.mouse.x.wrapping_add(4), self.mouse.y.wrapping_add(4)];
                return false;
            }
            if self.map[usize::from(faced >> 1)] >> 12 == 0x0B {
                let Some(at) = self.lock_at(faced) else {
                    return true;
                };
                let held = self.level.locks[at * 3 + 2];
                let sure = held <= 0x19 && open == 0x7D0;
                let by = i32::from(mode(&self.view.click_modes, 3) as u8)
                    .wrapping_sub(i32::from(held)) as i8;
                let chance = (i16::from(by) * 5).wrapping_add(open as i16);
                let opens = sure || self.random.percent() as i16 <= chance;
                self.view.click_modes[2] = 0;
                if opens {
                    let cell = &mut self.map[usize::from(faced >> 1)];
                    *cell |= 0x200;
                    if let Some(&sound) = self.level.door_sounds.get(usize::from(*cell as u8 >> 6))
                    {
                        self.played.push((sound, self.player.cell));
                    }
                    self.level.locks[at * 3] = 0xFF;
                    self.level.locks[at * 3 + 1] = 0xFF;
                    self.spell_says(crate::spell_effects::TEXT_WORKED);
                } else {
                    self.spell_refused();
                }
            }
        }
        if lock != 0 {
            if faced == 0xFFFF || self.map[usize::from(faced >> 1)] >> 12 != 0x0B {
                return false;
            }
            if self.lock_at(faced).is_some() {
                return true;
            }
            let at = usize::from(self.level.lock_count) * 3;
            self.level
                .locks
                .resize(self.level.locks.len().max(at + 3), 0);
            self.level.locks[at] = (faced as u8) >> 1;
            self.level.locks[at + 1] = (faced >> 8) as u8;
            self.level.locks[at + 2] = lock as u8;
            self.level.lock_count += 1;
            self.view.click_modes[4] = 0;
            self.spell_says(crate::spell_effects::TEXT_WORKED);
            self.played.push((0x15, self.player.cell));
        }
        true
    }

    /// `+29706`: a click mode's failure.
    fn spell_refused(&mut self) {
        self.spell_says(crate::spell_effects::TEXT_FAILED);
    }

    fn spell_says(&mut self, text: u16) {
        *self.status = crate::Status::shown(text, crate::spell_effects::TEXT_TIMER);
    }

    /// `+28DF7`: the level's lock on a cell.
    fn lock_at(&self, faced: u16) -> Option<usize> {
        let (x, y) = ((faced as u8) >> 1, (faced >> 8) as u8);
        self.level
            .locks
            .chunks_exact(3)
            .take(usize::from(self.level.lock_count))
            .position(|l| l[0] == x && l[1] == y)
    }

    /// `+0D456`: a wall starts to dissolve (or, by the number, to come): in a free place of `moving_walls`, the cell's bits
    /// 4040h on.
    fn moving_wall(&mut self, at: u16, number: u16) {
        let walls = &mut self.view.moving_walls;
        walls.resize(64, 0);
        if let Some(i) = walls.iter().take(32).position(|&w| w == 0xFFFF) {
            walls[i] = at;
            walls[i + 32] = number;
            self.map[usize::from(at >> 1)] |= 0x4040;
        }
    }

    /// `+28DB2`, `+0DB43`: the floor's cell (a word's offset in the map) under the pointer: by the height the player's at,
    /// the rows below the horizon make a depth, the columns from the centre a side; turned by the player's angle.
    fn clicked_cell(&self) -> Option<u16> {
        let rect = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let row = self.mouse.y.wrapping_add(4).wrapping_sub(self.horizon) as i16;
        if row <= 0 || row >= rect(3) as i16 {
            return None;
        }
        let program = rrc_runtime::original::program();
        let focal = program.i16s(0x486F4, 2);
        let depth = (u32::from(self.player.position.z as u16) * u32::from(focal[1] as u16))
            / u32::from(row as u16);
        let column = self
            .mouse
            .x
            .wrapping_add(4)
            .wrapping_sub(rect(2).wrapping_add(rect(0)) >> 1) as i16;
        let side = (i32::from(depth as u16 as i16) * i32::from(column)) / i32::from(focal[0]);
        let angle = 0x1FFu16.wrapping_sub(self.player.angle) & 0x1FF;
        let (x, y) = crate::view::rotate(
            crate::movement::sines(),
            angle,
            side as i16,
            depth as u16 as i16,
        );
        let x = (x as u16).wrapping_add(self.player.position.x) as i16;
        let y = (y as u16).wrapping_add(self.player.position.y) as i16;
        if x < 0 || y < 0 {
            return None;
        }
        let (x, y) = ((x as u16) >> 7, (y as u16) >> 7);
        if y >= crate::header_word(self.level, 23) || x >= crate::header_word(self.level, 21) {
            return None;
        }
        Some((y << 8) | (x * 2))
    }

    /// ACD.EXE+043B1: the wall the view faces (`view_faced`), within 220 and one of the level's special
    /// walls, acts on the click (or on a wall bashed open, `Arena::wall_bashed_open`).
    pub(crate) fn faced_wall(&mut self) {
        let faced = self.view.faced;
        if faced == 0xFFFF || self.flags.world2 & 0x10 != 0 {
            return;
        }
        let x = u16::from(faced as u8 >> 1) << 7;
        let y = (faced >> 8) << 7;
        let p = &self.player.position;
        if distance(x.wrapping_sub(p.x), y.wrapping_sub(p.y)) > 0xDC {
            return;
        }
        let [low, high] = self.map[usize::from(faced >> 1)].to_le_bytes();
        if (high as i8) >= 0 && low != high {
            return;
        }
        let Some(index) = self.level.special_walls.iter().position(|&w| w == low & 0x3F) else {
            return;
        };
        // +04407: a town's handler (DS:898B), or the wilderness's (DS:894B): a house's and a noble's here; the rest
        // after the pass's walk (`places::special_wall`).
        let outdoors = self.flags.world & 4 != 0;
        let wild = outdoors && self.flags.world2 & 0x200 != 0;
        let house = if wild { index == 2 } else { outdoors && matches!(index, 4..=6 | 9) };
        if house {
            let kind = if index == 9 && !wild { 3 } else { 2 };
            let open = self.house_lock(kind, faced);
            *self.exit = Some(crate::places::Exit::House(kind, faced, open));
            return;
        }
        *self.exit = Some(crate::places::Exit::Special(index as u8, faced));
    }

    /// `+04054` for a house (kinds 2 and 3, `+050A9`'s carry): with `player_flags` & 800h open (+040FD); else the lock
    /// (`+0414E`, the lock's mode, `view_click_modes`' third: none shut, 7D0h a sure opening, cleared; else the
    /// level's chance by the kind, `+04166`). Shut: `+0402F`'s roll (1 to 10, the cell as the generator's seed, the old
    /// seed given back), DS:191F 0, and unless pilfering (`player_flags` & 1, `+040A2`) the lock's text (`+23775`).
    fn house_lock(&mut self, kind: u8, faced: u16) -> Building {
        let mut lock = Lock {
            player: self.player,
            view: self.view,
            random: self.random,
            status: self.status,
            status_own: self.status_own,
            pilfered: self.pilfered,
            drawn: self.boxes.drawn,
            scratch_level: self.scratch_level,
        };
        lock.building(faced, kind)
    }

    /// ACD.EXE+28C2B: the door the view found (`view_door`: its columns, x0 and x1, and its cell, x and y),
    /// under the click, closed and within two cells of the player's. True when the click was the door's.
    fn door(&mut self, tick: &Tick) -> bool {
        let door = |i: usize| self.view.door.get(i).copied().unwrap_or(0);
        let x = self.mouse.x.wrapping_add(4) as i16;
        if door(0) as i16 > x || (door(1) as i16) < x {
            return false;
        }
        let (cell_y, cell_x) = (door(3), door(2));
        let offset = (cell_y << 8 & 0xFF00) | u16::from((cell_x as u8).wrapping_add(cell_x as u8));
        if self.map[usize::from(offset >> 1)] & 0x0E00 != 0 {
            return false;
        }
        let near = |at: u16, cell: u16| ((at >> 7).wrapping_sub(cell) as i16).unsigned_abs() < 2;
        if !near(self.player.position.x, cell_x) || !near(self.player.position.y, cell_y) {
            return false;
        }
        let lock_key = self.lock_key(cell_x as u8, cell_y as u8);
        let key_used = match self.unlock(cell_x as u8, cell_y as u8) {
            Ok(key_used) => key_used,
            Err(lock) => {
                self.door_shut(lock);
                return true;
            }
        };
        if key_used {
            // ACD.EXE+24DD1 with AH 0: the key's message, in a message box while DS:12BC isn't 0 (+24E09: whatever
            // last wrote it, `Arena::loot_kind`; quirk key_message_boxed_by_leftover: fixed, never), else in the
            // status line for 1Eh passes.
            let text = key_text(lock_key, false);
            self.formatted.write(&text);
            if *self.loot_kind != 0 && rrc_runtime::keeps("key_message_boxed_by_leftover") {
                // +24E20: +15C2E's look of DS:102C's font, `message_box`.
                let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
                self.boxes.message(self.player.flags, (self.mouse, self.movement), tick, text, look);
            } else {
                *self.status_own = (crate::STATUS_FORMATTED, text);
                *self.status = crate::Status::shown(crate::STATUS_FORMATTED, 0x1E);
            }
        }
        // ACD.EXE+28C95: it opens (the view's DS:CCC8 is its cell in the map), with its sound (+28CCF: its
        // kind's, the cell's low byte >> 6, at the player's cell).
        let cell = &mut self.map[usize::from(offset >> 1)];
        *cell |= 0x200;
        let kind = usize::from((*cell & 0xFF) >> 6);
        if let Some(&sound) = self.level.door_sounds.get(kind) {
            self.played.push((sound, self.player.cell));
        }
        true
    }

    /// `+23775` (`Lock::shut`).
    fn door_shut(&mut self, lock: u8) {
        let mut l = Lock {
            player: self.player,
            view: self.view,
            random: self.random,
            status: self.status,
            status_own: self.status_own,
            pilfered: self.pilfered,
            drawn: self.boxes.drawn,
            scratch_level: self.scratch_level,
        };
        l.shut(lock);
    }
}

/// What a building's or a door's lock reads and writes: the player's flags and record, the click modes, the generator,
/// the status text, the cells pilfered.
pub(crate) struct Lock<'a> {
    pub player: &'a mut crate::Player,
    pub view: &'a mut View,
    pub random: &'a mut crate::random::Random,
    pub status: &'a mut crate::Status,
    pub status_own: &'a mut (u16, Vec<u8>),
    pub pilfered: &'a mut Vec<u16>,
    /// The pass's drawing: the chance's tiles made current (`skill_chance`).
    pub drawn: &'a mut Vec<crate::drawn::Drawn>,
    /// DS:13CC (`Arena::scratch_level`): the lock's level (`+04089`, `+23775`, `+29A0C`).
    pub scratch_level: &'a mut u8,
}

/// What a building's lock came to: opened (`+040FD`), shut, or a pilferer caught, the crime to begin (`+03EBE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Building {
    Open,
    Shut,
    Caught,
}

/// `pilfered_cells` (DS:0F88): the cells a lock was picked at and failed, 32 words (FFFFh none), made none as a level
/// is entered (`+22B9B`).
pub(crate) const PILFERED: usize = 32;

/// `+28D90`: whether `cell` is among the cells pilfered.
fn pilfered_at(pilfered: &[u16], cell: u16) -> bool {
    pilfered.iter().take(PILFERED).any(|&c| c == cell)
}

/// `+28D9E`: `cell` into the first free one (FFFFh) of the cells pilfered; none free, nothing.
fn pilfered_add(pilfered: &mut [u16], cell: u16) {
    if let Some(c) = pilfered.iter_mut().take(PILFERED).find(|c| **c == 0xFFFF) {
        *c = cell;
    }
}

impl Lock<'_> {
    /// `+04054`'s lock for a building shut (a house, kinds 2 and 3, always; another by its hours, `+0406B`): with
    /// `player_flags` & 800h open (+040FD); else the lock (`+0414E`, the lock's mode, `view_click_modes`' third: none
    /// shut, 7D0h a sure opening, cleared; else the level's chance, `+04166`: the player's level less AL, the
    /// building's `kind` (`+050A9` and `+168F8` leave it there), times 5 as bytes (`imul cl`), and the mode, against
    /// a percent roll (`+16EAE`), the mode cleared). Shut: `+0402F`'s roll (1 to 10, the door's cell as the
    /// generator's seed, the old seed given back), DS:191F 0 (the caller's), and unless pilfering (`player_flags` &
    /// 1, `+040A2`) the lock's text (`+23775`).
    pub(crate) fn building(&mut self, cell: u16, kind: u8) -> Building {
        if self.player.flags & 0x800 != 0 {
            return Building::Open;
        }
        // AL, unset by +0406B, is the kind (quirk `building_open_by_kind`); fixed, the lock's level its text tells.
        let against = |lock: &mut Self| {
            if rrc_runtime::keeps("building_open_by_kind") { kind } else { lock.lock_level(cell) }
        };
        if self.opened_by_mode(against) {
            return Building::Open;
        }
        let roll = self.lock_level(cell);
        // +04089: DS:13CC the roll.
        *self.scratch_level = roll;
        if self.player.flags & 1 != 0 {
            return self.pilfer(cell, roll);
        }
        self.shut(roll);
        Building::Shut
    }

    /// `+040A2`: pilfering a building. Pilfering ends (`+256AF`); a cell pilfered before (`+28D90`) gets away by 50;
    /// else the lock's level (DS:13CC, `+0402F`'s roll) against the player's chance (`+16D39`, `skill_chance`, a
    /// percent roll at most it) opens it (`+040FD`), or the cell is put among those pilfered (`+28D9E`) and the chance
    /// is what gets away by. Then `+03F6E`: a percent roll below 100 less it is caught (`+03EBE`, the caller's), else
    /// the click's failure (`+29706`).
    fn pilfer(&mut self, cell: u16, level: u8) -> Building {
        crate::movement::pilfering_ended(&mut self.player.flags, self.status);
        let by = if pilfered_at(self.pilfered, cell) {
            0x32
        } else {
            let chance = skill_chance(&self.player.record, level, self.drawn);
            if self.random.percent() <= chance as u16 {
                return Building::Open;
            }
            pilfered_add(self.pilfered, cell);
            chance as u16
        };
        if self.random.percent() < 100u16.wrapping_sub(by) {
            return Building::Caught;
        }
        *self.status = crate::Status::shown(crate::spell_effects::TEXT_FAILED, crate::spell_effects::TEXT_TIMER);
        Building::Shut
    }

    /// `+0414E`: the lock's mode (`view_click_modes`' third, DS:0DC4, Open's): none, shut; 7D0h a sure opening; else the
    /// player's level less AL (`against`, asked only then) times 5 as bytes (`imul cl`), and the mode, against a percent
    /// roll (`+16EAE`). The mode is cleared. True when it opened.
    fn opened_by_mode(&mut self, against: impl FnOnce(&mut Self) -> u8) -> bool {
        let mode = self.view.click_modes.get(2).copied().unwrap_or(0);
        if mode == 0 {
            return false;
        }
        self.view.click_modes[2] = 0;
        if mode == 0x7D0 {
            return true;
        }
        let by = self.player.record.level.wrapping_sub(against(self)) as i8;
        let chance = (i16::from(by) * 5).wrapping_add(mode as i16);
        self.random.percent() as i16 <= chance
    }

    /// `+299E6`: the lock of a chest of no errand's at `cell` (its byte place in the map, `+29977` with DS:CB5E, the
    /// pick's record). Its level (DS:13CC), 1 to 14 (`+06EEA` with AX 0, BX 0Eh), rolled with the cell as the
    /// generator's seed, its high word 0 (a building's is the cell twice, `+0402F`), the old seed given back; then the
    /// lock's mode (`+0414E` with AL the level). Shut: the player's chance against it (`+16D39`) rolled and its carry
    /// dropped (quirk `chest_lock_roll_dropped`); not pilfering (`player_flags` & 1), the lock's text (`+23775`, its
    /// own roll). Pilfering: ended (`+256AF`); the cell looked up among those pilfered (`+28D90`) is made from SI as
    /// `+16D39` left it, DS:01A4, the player's record (quirk `chest_pilfered_check_player_record`): found, the click's
    /// failure (`+29706`); else the chance rolled (`+16D39`): opened, or the chest's cell among those pilfered
    /// (`+28D9E`, through `view_faced`, which it leaves 0) and the failure. True when it opened.
    pub(crate) fn chest(&mut self, cell: u16) -> bool {
        let seed = self.random.seed;
        self.random.seed = u32::from(cell);
        let level = self.random.below(0x0E) as u8 + 1;
        self.random.seed = seed;
        // +29A0C: DS:13CC the level.
        *self.scratch_level = level;
        if self.opened_by_mode(|_| level) {
            return true;
        }
        if rrc_runtime::keeps("chest_lock_roll_dropped") {
            self.random.percent();
        }
        if self.player.flags & 1 == 0 {
            self.shut(level);
            return false;
        }
        crate::movement::pilfering_ended(&mut self.player.flags, self.status);
        let looked = if rrc_runtime::keeps("chest_pilfered_check_player_record") {
            // +29977 with SI DS:01A4: its +0 word (the seed's low word) as x, its +4 word (race, class) as y.
            let r = &self.player.record;
            let (x, y) = (r.seed as u16 >> 7, u16::from_le_bytes([r.race, r.class]) >> 7);
            (y & 0xFF) << 8 | u16::from((x as u8).wrapping_add(x as u8))
        } else {
            cell
        };
        let failed = crate::Status::shown(crate::spell_effects::TEXT_FAILED, crate::spell_effects::TEXT_TIMER);
        if pilfered_at(self.pilfered, looked) {
            *self.status = failed;
            return false;
        }
        let chance = skill_chance(&self.player.record, level, self.drawn);
        if self.random.percent() <= chance as u16 {
            return true;
        }
        pilfered_add(self.pilfered, cell);
        self.view.faced = 0;
        *self.status = failed;
        false
    }

    /// `+0402F` with AX 0Ah: a building's lock's level, 1 to 10, rolled with the door's cell as the generator's seed
    /// (the old seed given back).
    fn lock_level(&mut self, cell: u16) -> u8 {
        let seed = self.random.seed;
        self.random.seed = u32::from(cell) << 16 | u32::from(cell);
        let roll = (self.random.word() % 10) as u8 + 1;
        self.random.seed = seed;
        roll
    }

    /// `+23775`: a locked door's text (unless a failure's showing): by what `+16D39` makes of the lock (with its roll), one
    /// of 13 (3276:5074), or at lock 14h and over another (3276:528B); its segment 3276h's.
    fn shut(&mut self, lock: u8) {
        // +23775: DS:13CC the lock, before the failure's test.
        *self.scratch_level = lock;
        if self.status.timer != 0 && self.status.text == crate::spell_effects::TEXT_FAILED {
            return;
        }
        // +16D39's chance of the lock (`skill_chance`), after its roll.
        let chance = skill_chance(&self.player.record, lock, self.drawn);
        self.random.word();
        let row = (i32::from((chance as u8) / 5) - 6).clamp(0, 0x0C) as usize;
        let place = if lock >= 0x14 {
            TEXTS + 0x528B
        } else {
            crate::texts::nth_place(TEXTS + 0x5074, row)
        };
        let at = (place - TEXTS) as u16;
        let bytes = rrc_runtime::original::program().bytes(place, 80);
        *self.status_own = (
            at,
            bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(80)].to_vec(),
        );
        *self.status = crate::Status {
            segment: crate::spells::RECORDS_SEGMENT,
            ..crate::Status::shown(at, crate::spell_effects::TEXT_TIMER)
        };
    }
}

impl Walker<'_> {
    /// The key the level's lock on the door at (`x`, `y`) takes (its third byte), 0 with none.
    fn lock_key(&self, x: u8, y: u8) -> u8 {
        let count = usize::from(self.level.lock_count);
        self.level.locks.chunks_exact(3).take(count).find(|l| l[0] == x && l[1] == y).map_or(0, |l| l[2])
    }

    /// ACD.EXE+28D0B: the level's lock on the door at (`x`, `y`). Err: it stays shut, the lock's number; Ok(true): a key
    /// of the player's opened it, used up (the lock is gone); Ok(false): it has none.
    fn unlock(&mut self, x: u8, y: u8) -> Result<bool, u8> {
        let level = &mut *self.level;
        let count = usize::from(level.lock_count);
        let Some(lock) = level
            .locks
            .chunks_exact_mut(3)
            .take(count)
            .find(|l| l[0] == x && l[1] == y)
        else {
            return Ok(false);
        };
        if level.locks_held != 0 {
            return Err(lock[2]);
        }
        let Some(slot) = self.player.keys.iter().position(|&k| k == lock[2]) else {
            // ACD.EXE+28D43: DS:13CC is the key it takes; pilfering (`player_flags` & 1), the lock picked (+28D4E):
            // pilfering ends (`+256AF`); a cell pilfered before (`+28D90`, the faced cell DS:CB92) the click's failure
            // (`+29706`); else the player's chance against the key (`+16D39`): opened, `+29719`'s text and the lock
            // gone (AH 1, no key's message); not, the failure and the cell among those pilfered (`+28D9E`).
            let key = lock[2];
            *self.scratch_level = key;
            if self.player.flags & 1 == 0 {
                return Err(key);
            }
            crate::movement::pilfering_ended(&mut self.player.flags, self.status);
            let cell = self.view.faced;
            let failed = crate::Status::shown(crate::spell_effects::TEXT_FAILED, crate::spell_effects::TEXT_TIMER);
            if pilfered_at(self.pilfered, cell) {
                *self.status = failed;
                return Err(key);
            }
            let chance = skill_chance(&self.player.record, key, self.boxes.drawn);
            if self.random.percent() <= chance as u16 {
                *self.status = crate::Status::shown(crate::spell_effects::TEXT_WORKED, crate::spell_effects::TEXT_TIMER);
                (lock[0], lock[1]) = (0xFF, 0xFF);
                return Ok(false);
            }
            *self.status = failed;
            pilfered_add(self.pilfered, cell);
            return Err(key);
        };
        self.player.keys[slot] = 0xC5;
        (lock[0], lock[1]) = (0xFF, 0xFF);
        Ok(true)
    }
}

/// The message box a message waits in (ACD.EXE+1730C): until the mouse buttons are let go, then (unless
/// `input_flags` & 0x800) until a key or a click (ACD.EXE+16E76), then until they are let go again
/// (ACD.EXE+17761). Each wait empties the keyboard's queue first (ACD.EXE+07112). It is drawn and dissolved in and
/// out around these waits by `Boxes::message` (`Arena::boxed_message`).
pub fn message_box(mouse: &mut Mouse, movement: &mut Movement, tick: &Tick) -> bool {
    message_box_waited(mouse, movement, tick).0
}

/// `message_box`, and whether a poll of its waits didn't end the one it was in: the box showed while waited on.
pub fn message_box_waited(mouse: &mut Mouse, movement: &mut Movement, tick: &Tick) -> (bool, bool) {
    let site = "ACD.EXE+09017";
    let mut waited = false;
    // `update_mouse` and the joystick's mouse (ACD.EXE+2F501, none here), as a modal wait polls them.
    let read_mouse = |mouse: &mut Mouse, movement: &mut Movement| {
        mouse.update(&mut movement.buttons, tick);
        movement.buttons
    };
    while read_mouse(mouse, movement) != 0 {
        waited = true;
        if tick.inputs.read_out(site) {
            unported(
                "a message box's wait for the buttons' release read out (live: taken as let go)",
            );
            mouse.let_go(&mut movement.buttons, 0xFF);
        }
    }
    empty_key_queue(tick);
    if movement.input_flags & 0x800 != 0 {
        return (true, waited);
    }
    empty_key_queue(tick);
    loop {
        let buttons = read_mouse(mouse, movement);
        let keys = tick
            .inputs
            .at_site("ACD.EXE+16E85")
            .u16_at("key_queue", KEY_COUNT);
        if keys != 0 || buttons != 0 {
            break;
        }
        waited = true;
        if tick.inputs.read_out(site) && tick.inputs.read_out("ACD.EXE+16E85") {
            unported("a message box unanswered in the pass (live: it waits)");
            return (false, waited);
        }
    }
    while read_mouse(mouse, movement) != 0 {
        waited = true;
        if tick.inputs.read_out(site) {
            unported(
                "a message box's wait for the buttons' release read out (live: taken as let go)",
            );
            mouse.let_go(&mut movement.buttons, 0xFF);
        }
    }
    (true, waited)
}

/// `message_wait` (ACD.EXE+16E76) alone: the keyboard's queue emptied, then until a key or a button. True when
/// answered in the pass.
pub fn key_or_click(mouse: &mut Mouse, movement: &mut Movement, tick: &Tick) -> bool {
    key_or_click_waited(mouse, movement, tick).0
}

/// `key_or_click`, and whether a poll didn't answer it: what it waits over showed while waited on.
pub fn key_or_click_waited(mouse: &mut Mouse, movement: &mut Movement, tick: &Tick) -> (bool, bool) {
    empty_key_queue(tick);
    let mut waited = false;
    loop {
        mouse.update(&mut movement.buttons, tick);
        let keys = tick.inputs.at_site("ACD.EXE+16E85").u16_at("key_queue", KEY_COUNT);
        if keys != 0 || movement.buttons != 0 {
            return (true, waited);
        }
        waited = true;
        if tick.inputs.read_out("ACD.EXE+09017") && tick.inputs.read_out("ACD.EXE+16E85") {
            unported("a key's or a click's wait unanswered in the pass (live: it waits)");
            return (false, waited);
        }
    }
}

/// `key_queue`'s count of keys waiting (DS:ACB0), in words.
const KEY_COUNT: usize = 53;

/// ACD.EXE+07112: the keyboard's queue emptied, the program's own write to an input (Rrecreate D97):
/// nothing waiting, its head and tail at its start (ACD.EXE+46646 + 6, DS:AC4C).
fn empty_key_queue(tick: &Tick) {
    tick.inputs.write("key_queue", 0, &[0, 0]);
    tick.inputs.write("key_queue", 2 * KEY_COUNT, &[0, 0]);
    tick.inputs.write("key_queue", 2, &0xAC4Cu16.to_le_bytes());
    tick.inputs.write("key_queue", 4, &0xAC4Cu16.to_le_bytes());
}

/// ACD.EXE+00628, which the view calls through its slot DS:CD52 (`+0D39B`, `Arena::cell_text`): the player's cell's
/// text in the level's INF (ACD.EXE+29C06). A message shows (kinds 4 to 6, and an item 123's; a riddle's question,
/// whose answer `+00550` then asks): 40 passes
/// (`message_timer`), its text's place, its height, the cell; a one-time one (kind 5) is taken: its entry's
/// cell becomes FFFFh.
pub fn cell_text(level: &mut Level, message: &mut crate::Message, player_cell: u16) {
    let Some(found) = texts::at_cell(level, player_cell) else {
        no_cell_text(level, message, player_cell);
        return;
    };
    // +00630: SI as +006BE left it, the entry's place.
    level.text_entry = LEVEL_TEXTS.wrapping_add(4 * found.entry as u16);
    let mut kind = found.kind;
    if kind == 3 {
        if found.number != 0x7B {
            return;
        }
        kind = 5;
    }
    if kind < 4 {
        return;
    }
    let Some((at, height)) = texts::message(
        level,
        &texts::Found {
            kind: found.kind,
            ..found
        },
    ) else {
        return;
    };
    message.timer = 40;
    message.text = level.texts_offset.wrapping_add(at);
    if kind == 5 {
        level.texts[2 * found.entry] = 0xFFFF;
    }
    message.height = height;
    message.cell = player_cell;
}

/// `level_texts`' place in the data segment (DS:C766): `cell_text_entry` is one of its entries'.
pub(crate) const LEVEL_TEXTS: u16 = 0xC766;

/// `+00628` when no entry of `level_texts` is the player's cell: `+006BE` leaves AX the cell's key and SI past
/// the table (DS:C766 + 4 x `level_text_count`), and `+00628` takes them for the kind and the entry (quirk
/// `cell_text_kind_from_cell`): from 4 on, a message of the text `+006BE` last placed (DS:7C60, as it was)
/// shows, for the cell, and for 5 the word past the table's entries is taken (FFFFh). The fix shows nothing.
fn no_cell_text(level: &mut Level, message: &mut crate::Message, player_cell: u16) {
    let count = usize::from(level.text_count);
    if count == 0 {
        // +006BE's jcxz goes straight to its stc: SI is what the view's +0D39B left.
        unported("no entry of level_texts in a level with none: SI the caller's (ACD.EXE+00630)");
    } else {
        level.text_entry = LEVEL_TEXTS.wrapping_add(4 * count as u16);
    }
    if !rrc_runtime::keeps("cell_text_kind_from_cell") {
        return;
    }
    let key = texts::cell_key(player_cell);
    match key {
        0..=2 => return,
        3 => {
            unported("cell 3 without a text, taken for an item: BX the caller's (ACD.EXE+00639)");
            return;
        }
        _ => {}
    }
    message.timer = 40;
    message.text = level.text_place;
    if key == 5 {
        match level.texts.get_mut(2 * count) {
            Some(word) if count != 0 => *word = 0xFFFF,
            _ => unported("cell 5 without a text: [SI] past level_texts written (ACD.EXE+00658)"),
        }
    }
    message.height = texts::height(level, level.text_place.wrapping_sub(level.texts_offset));
    message.cell = player_cell;
}

/// What the command keys' handling of the view's pick sees and changes.
pub struct Picking<'a> {
    pub view: &'a mut View,
    pub picked: &'a mut Actor,
    pub player: &'a mut Player,
    pub flags: &'a Flags,
    pub level: &'a mut Level,
    pub map: &'a mut [u16],
    pub floor: &'a mut [u16],
    pub mouse: &'a mut Mouse,
    pub movement: &'a mut Movement,
    /// A pile's flat picked (`+29B1C`): its kind and its cell, for `Arena::pile_clicked`.
    pub pile: &'a mut Option<(u8, u16)>,
    /// A chest's flat picked (`+299D5`): its cell, for `Arena::chest_clicked`.
    pub chest: &'a mut Option<u16>,
    /// The INF's ninth flat kind picked (`+299BF`, DS:C93C): its cell, for `+23873` (`Arena::errand_flat_clicked`);
    /// `past_errand` when that found no errand's chest there, the pick going on as any other flat's (`+29AAB`).
    pub errand: &'a mut Option<u16>,
    pub past_errand: bool,
    /// `moved_position`'s x and y (DS:C3D0, C3D4), the view's place, which the reach is measured from.
    pub moved: (u16, u16),
    /// DS:7979, a key's message formatted into it.
    pub formatted: &'a mut crate::Formatted,
    /// A message box's drawing and waits (`+1730C`): a key's message.
    pub boxes: crate::Boxes<'a>,
    /// DS:12BC (`Arena::loot_kind`): a key given sets it to its number.
    pub loot_kind: &'a mut u8,
    /// The status line (DS:061A, DS:061E): a key with no text at its cell is worthless (`+29BDC`).
    pub status: &'a mut crate::Status,
}

impl Picking<'_> {
    /// ACD.EXE+1F4AC, in the command keys: the view's pick acted on.
    /// True when it wasn't done with: `+1F531` runs (`Arena::npc_clicked`).
    pub fn act_on_pick(&mut self, tick: &Tick) -> bool {
        let pick = self.view.pick;
        if pick == 0 {
            return false;
        }
        !self.pick_up(pick, tick)
    }

    /// ACD.EXE+2998C: the flat the view picked, within 230 of `moved_position`, picked up by its kind (the level's
    /// `level_flat_kinds`). True when it was done with.
    fn pick_up(&mut self, pick: u16, tick: &Tick) -> bool {
        if pick != PICKED {
            // +29B3D: an actor's record below the enemies' (DS:0C57) isn't done with (+29BF0); an enemy's, its body
            // (+29B4D), is taken before the pick (`Arena::creature_picked`).
            return false;
        }
        let (x, y) = self.moved;
        if distance(self.picked.x.wrapping_sub(x), self.picked.y.wrapping_sub(y)) > 0xE6
        {
            return false;
        }
        if self.flags.world & 4 != 0 {
            return false;
        }
        let kinds = &self.level.flat_kinds;
        let kind = (u16::from(self.picked.state).wrapping_sub(self.level.flat_base)) as u8;
        if kind == kinds[8] {
            // +299BF: `+23873` first (the artifact's errand's chest); not the errand's, on at +29AAB.
            if !self.past_errand {
                let x = (self.picked.x >> 7) as u8;
                *self.errand = Some((self.picked.y >> 7) << 8 | u16::from(x.wrapping_add(x)));
                return true;
            }
        } else if kind == kinds[7] {
            // +299D5: `+23873` asks the artifact's errand, then the lock (`Arena::chest_clicked`).
            let x = (self.picked.x >> 7) as u8;
            *self.chest = Some((self.picked.y >> 7) << 8 | u16::from(x.wrapping_add(x)));
            return true;
        }
        if kind == kinds[11] || kind == kinds[12] || !kinds.contains(&kind) {
            return false;
        }
        if kind != kinds[1] {
            // +29B1C: `+19456` with AH 0Fh, the flat's kind and its cell.
            let x = (self.picked.x >> 7) as u8;
            let cell = (self.picked.y >> 7) << 8 | u16::from(x.wrapping_add(x));
            *self.pile = Some((kind, cell));
            return true;
        }
        // ACD.EXE+29AD0: an item on a cell with a text, the flat's cell's (ACD.EXE+29BF2): `+` its number.
        let Some(found) = texts::at(self.level, self.picked.x, self.picked.y) else {
            // +29BDC: "You see a worthless key..." (DS:7CD3) for 0Fh passes.
            *self.status = crate::Status::shown(WORTHLESS_KEY, crate::spell_effects::TEXT_TIMER);
            return true;
        };
        self.level.texts[2 * found.entry] = 0xFFFF;
        // ACD.EXE+29AE6: the flat goes, from the floor's low byte, or the map where it is a wall's.
        let x = self.picked.x >> 7;
        let cell =
            usize::from((self.picked.y >> 7 << 8 | (x as u8).wrapping_add(x as u8) as u16) >> 1);
        if (self.map[cell] as i16) < 0 {
            self.map[cell] = 0;
        } else {
            self.floor[cell] &= 0xFF00;
        }
        self.give(found.number as u8, tick);
        true
    }

    /// ACD.EXE+19456 with AH 3 (ACD.EXE+248C5): key `key` in the first empty slot of `player_keys`, and its
    /// message (ACD.EXE+24DD1 with AH 1: "You have found %s key.") in a message box.
    fn give(&mut self, key: u8, tick: &Tick) {
        // +248B3's +24658: DS:12BC the key's number, so its message is boxed.
        *self.loot_kind = key;
        if let Some(slot) = self.player.keys.iter_mut().find(|k| **k == 0xC5) {
            *slot = key;
        }
        if key != 0 {
            // +24DD1 with AH 1, boxed (+24E20: +15C2E's look of DS:102C's font, `message_box`).
            let text = key_text(key, true);
            self.formatted.write(&text);
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxes.message(self.player.flags, (self.mouse, self.movement), tick, text, look);
        }
    }
}

/// `+24DD1`'s text, formatted into DS:7979 (`+08D14`): key `key`'s name (DS:342B's, by (key − 1) % 12) in "You have
/// found %s key." (DS:4CA5, AH nonzero, `found`) or "You open door with %s key." (DS:4CBC). Its message box follows
/// with DS:12BC nonzero (`Arena::loot_kind`: a found key's number, so always), else the status line for 1Eh passes.
/// A key 0 would divide out of range (`+24DDA`): its callers give none.
pub(crate) fn key_text(key: u8, found: bool) -> Vec<u8> {
    let name = crate::texts::nth_text(0x3BA00 + 0x342B, usize::from(key.wrapping_sub(1) % 12));
    let format = crate::choice::text(0x3BA00 + if found { 0x4CA5 } else { 0x4CBC });
    let at = format.windows(2).position(|w| w == b"%s").unwrap_or(format.len());
    let mut text = format[..at].to_vec();
    text.extend(name.as_bytes());
    text.extend(format.get(at + 2..).unwrap_or(&[]));
    text
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}

/// `+16D39`'s chance against DS:13CC's `level` (a lock's, a store's or a tavern's): the second and fourth attributes'
/// percent over the class's number (DS:2A3E), times the player's level and one, over the level (each × 100), kept
/// within 0 to 100. A level of 0 would divide by 0.
pub(crate) fn skill_chance(r: &crate::Creature, level: u8, drawn: &mut Vec<crate::drawn::Drawn>) -> i16 {
    // +16D44: DS:1034's tiles made current (DS:102C's font too).
    drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
    let sum = u16::from(r.attributes[1]) + u16::from(r.attributes[3]);
    let per = rrc_runtime::original::program().bytes(0x3BA00 + 0x2A3E + u32::from(r.class & 0x1F), 1)[0];
    if per == 0 || level == 0 {
        unported("a lock's chance: the original divides by zero and stops (ACD.EXE+16D6E, +16D7F)");
    }
    let quotient = (crate::items::percent(sum as i16) as u16) / u16::from(per.max(1)) & 0xFF;
    let scaled = u32::from(quotient) * (u32::from(r.level) + 1) * 100;
    let chance = (scaled / (u32::from(level).max(1) * 100)) as i16;
    chance.clamp(0, 100)
}

#[cfg(test)]
mod tests {
    use super::{Building, Lock, View};

    /// `building_open_by_kind` both ways: Open's chance on a closed house (kind 2) whose lock's level is 10: kept,
    /// the chance is the kind's and the roll opens it; fixed, the lock's level's, 40 less, and it stays shut.
    #[test]
    fn a_closed_building_s_open_both_ways() {
        let opens = |mode_for: &dyn Fn(i16) -> u16| {
            let mut player = crate::Player::default();
            player.record.level = 12;
            // Pilfering a cell pilfered before: neither a shut lock's text nor the player's chance (which read the
            // program) is drawn.
            player.flags = 1;
            let mut random = crate::random::Random::default();
            let mut view = View::default();
            let (mut status, mut own) = (crate::Status::default(), (0, Vec::new()));
            let mut pilfered = vec![0xFFFF; super::PILFERED];
            let mut lock = Lock {
                player: &mut player,
                view: &mut view,
                random: &mut random,
                status: &mut status,
                status_own: &mut own,
                pilfered: &mut pilfered,
                drawn: &mut Vec::new(),
                scratch_level: &mut 0,
            };
            let cell = (0u16..).find(|&c| lock.lock_level(c) == 10).unwrap();
            lock.pilfered[0] = cell;
            let roll = lock.random.clone().percent() as i16;
            let mode = mode_for(roll);
            assert!(mode != 0 && mode != 0x7D0, "a mode that goes to the chance");
            lock.view.click_modes = vec![0, 0, mode, 0, 0];
            lock.building(cell, 2) == Building::Open
        };
        // The kind's chance (12 − 2) × 5 and the mode is the roll itself.
        let mode = |roll: i16| (roll - 50) as u16;
        assert!(opens(&mode));
        rrc_runtime::fix("building_open_by_kind");
        assert!(!opens(&mode));
    }

    /// `cell_text_kind_from_cell` both ways, where the original reaches it: a camera cell x of 128 or more, whose
    /// `player_cell` (+0C960, x doubled in its low byte) is another cell's, here the camera's (128, 20) with a text
    /// and `player_cell` 1400h. Kept, the key 1400h is taken for the kind and the text last placed shows for 40
    /// passes; fixed, nothing shows.
    #[test]
    fn a_cell_without_its_text_both_ways() {
        let shown = || {
            let mut level = crate::Level {
                inf: b"START.INF\0".to_vec(),
                texts: vec![0x1480, 0x0001],
                text_count: 1,
                ..Default::default()
            };
            let mut message = crate::Message::default();
            super::cell_text(&mut level, &mut message, 0x1400);
            assert_eq!(level.text_entry, super::LEVEL_TEXTS + 4, "SI past the table's one entry");
            message
        };
        let kept = shown();
        assert_eq!((kept.timer, kept.cell), (40, 0x1400));
        rrc_runtime::fix("cell_text_kind_from_cell");
        assert_eq!(shown().timer, 0);
    }
}
