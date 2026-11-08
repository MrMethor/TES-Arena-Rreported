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
const PICKED: u16 = 0x3D96;
/// The actors' records in the data segment (`actors`, DS:0AB3), the enemies' from 0C57.
const ACTORS: u16 = 0x0AB3;
const ENEMIES: u16 = 0x0C57;
const ACTORS_END: u16 = 0x0D37;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// `view_click`: the last click kept for the view, mouse_x + 4 and mouse_y + 4.
    pub click: Vec<u16>,
    /// `view_click_modes`: nonzero, a mode that takes the next click's cell (a spell's).
    pub click_modes: Vec<u16>,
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
        view::Pick::Flat { x, z, y, number } => {
            // DS:D7DE as +0D18E leaves it (its other fields untouched since the start: 0), and +22DDA's, before
            // the copy: its x, its bytes swapped, plus its y.
            *picked = Actor {
                x,
                z,
                y,
                state: number,
                frame: 0xFF,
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
        let modes = &self.view.click_modes;
        if modes[0] != 0
            || (self.player.position.z > 0 && modes[1] != 0)
            || modes[2] != 0
            || modes[4] != 0
        {
            unported("a mode that takes the clicked cell (ACD.EXE+289E8 to ACD.EXE+28BD5)");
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

    /// ACD.EXE+043B1: the wall the view faces (`view_faced`), within 220 and one of the level's special
    /// walls, acts on the click.
    fn faced_wall(&mut self) {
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
        if self.level.special_walls.contains(&(low & 0x3F)) {
            unported("a special wall faced and clicked (ACD.EXE+04407)");
        }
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
        let Some(key_used) = self.unlock(cell_x as u8, cell_y as u8) else {
            unported("a door that stays shut: its message (ACD.EXE+23775)");
            return true;
        };
        if key_used {
            // ACD.EXE+24DD1: the key's message ("the lock opens") in a message box.
            message_box(self.mouse, self.movement, tick);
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

    /// ACD.EXE+28D0B: the level's lock on the door at (`x`, `y`). None: it stays shut; Some(true): a key
    /// of the player's opened it, used up (the lock is gone); Some(false): it has none.
    fn unlock(&mut self, x: u8, y: u8) -> Option<bool> {
        let level = &mut *self.level;
        let count = usize::from(level.lock_count);
        let Some(lock) = level
            .locks
            .chunks_exact_mut(3)
            .take(count)
            .find(|l| l[0] == x && l[1] == y)
        else {
            return Some(false);
        };
        if level.locks_held != 0 {
            return None;
        }
        let Some(slot) = self.player.keys.iter().position(|&k| k == lock[2]) else {
            // ACD.EXE+28D43: DS:13CC is the key it takes.
            if self.player.flags & 1 != 0 {
                unported("picking a lock (ACD.EXE+28D4E)");
            }
            return None;
        };
        self.player.keys[slot] = 0xC5;
        (lock[0], lock[1]) = (0xFF, 0xFF);
        Some(true)
    }
}

/// The message box a message waits in (ACD.EXE+1730C): until the mouse buttons are let go, then (unless
/// `input_flags` & 0x800) until a key or a click (ACD.EXE+16E76), then until they are let go again
/// (ACD.EXE+17761). Each wait empties the keyboard's queue first (ACD.EXE+07112). It is drawn and the
/// screen faded out and in (not ported).
pub fn message_box(mouse: &mut Mouse, movement: &mut Movement, tick: &Tick) -> bool {
    let site = "ACD.EXE+09017";
    // `update_mouse` and the joystick's mouse (ACD.EXE+2F501, none here), as a modal wait polls them.
    let read_mouse = |mouse: &mut Mouse, movement: &mut Movement| {
        mouse.update(&mut movement.buttons, tick);
        movement.buttons
    };
    while read_mouse(mouse, movement) != 0 {
        if tick.inputs.read_out(site) {
            unported("a message box's wait for the buttons' release read out (live: taken as let go)");
            mouse.let_go(&mut movement.buttons, 0xFF);
        }
    }
    empty_key_queue(tick);
    if movement.input_flags & 0x800 != 0 {
        return true;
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
        if tick.inputs.read_out(site) && tick.inputs.read_out("ACD.EXE+16E85") {
            unported("a message box unanswered in the pass (live: it waits)");
            return false;
        }
    }
    while read_mouse(mouse, movement) != 0 {
        if tick.inputs.read_out(site) {
            unported("a message box's wait for the buttons' release read out (live: taken as let go)");
            mouse.let_go(&mut movement.buttons, 0xFF);
        }
    }
    true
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
/// text in the level's INF (ACD.EXE+29C06). A message shows (kinds 4 to 6, and an item 123's): 40 passes
/// (`message_timer`), its text's place, its height, the cell; a one-time one (kind 5) is taken: its entry's
/// cell becomes FFFFh.
pub fn cell_text(level: &mut Level, message: &mut crate::Message, player_cell: u16) {
    let Some(found) = texts::at_cell(level, player_cell) else {
        // No entry: ACD.EXE+006BE leaves AX the cell, which this takes for the kind (a quirk).
        unported("the player's cell without a text, taken for a kind (ACD.EXE+00634)");
        return;
    };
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
    if kind == 4 {
        unported("a riddle (ACD.EXE+0073A, DS:7C5E)");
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
}

impl Picking<'_> {
    /// ACD.EXE+1F4AC, in the command keys: the view's pick acted on.
    pub fn act_on_pick(&mut self, tick: &Tick) {
        let pick = self.view.pick;
        if pick == 0 {
            return;
        }
        if (ENEMIES..ACTORS_END).contains(&pick) {
            unported("a click on a creature: what it is, then ACD.EXE+2998C (ACD.EXE+1F4C6)");
            return;
        }
        if !self.pick_up(pick, tick) {
            unported("a click on a flat or an NPC that isn't picked up (ACD.EXE+1F531)");
        }
    }

    /// ACD.EXE+2998C: the flat the view picked, within 230, picked up by its kind (the level's
    /// `level_flat_kinds`). True when it was done with.
    fn pick_up(&mut self, pick: u16, tick: &Tick) -> bool {
        if pick != PICKED {
            if pick >= ENEMIES {
                unported("a creature's body clicked (ACD.EXE+29B4D)");
                return true;
            }
            return false;
        }
        let p = &self.player.position;
        if distance(
            self.picked.x.wrapping_sub(p.x),
            self.picked.y.wrapping_sub(p.y),
        ) > 0xE6
        {
            return false;
        }
        if self.flags.world & 4 != 0 {
            return false;
        }
        let kinds = &self.level.flat_kinds;
        let kind = (u16::from(self.picked.state).wrapping_sub(self.level.flat_base)) as u8;
        if kind == kinds[8] || kind == kinds[7] {
            unported("a treasure or a chest (ACD.EXE+299C5, ACD.EXE+299D5: ACD.EXE+23873)");
            return true;
        }
        if kind == kinds[11] || kind == kinds[12] || !kinds.contains(&kind) {
            return false;
        }
        if kind != kinds[1] {
            unported("another kind of flat picked (ACD.EXE+29B1C)");
            return true;
        }
        // ACD.EXE+29AD0: an item on a cell with a text, the flat's cell's (ACD.EXE+29BF2): `+` its number.
        let Some(found) = texts::at(self.level, self.picked.x, self.picked.y) else {
            unported("nothing here: the message DS:7CD3 (ACD.EXE+29BDC)");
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
    /// message ("you find the ... key", ACD.EXE+24DD1) in a message box.
    fn give(&mut self, key: u8, tick: &Tick) {
        if let Some(slot) = self.player.keys.iter_mut().find(|k| **k == 0xC5) {
            *slot = key;
        }
        if key != 0 {
            message_box(self.mouse, self.movement, tick);
        }
    }
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}
