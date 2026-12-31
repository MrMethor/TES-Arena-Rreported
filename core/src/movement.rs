//! The player's walking and turning: `move_player` (ACD.EXE+0F57C) runs `input_frame` (ACD.EXE+28262)
//! through a far pointer, which runs `key_movement` (ACD.EXE+286D3) and the movers; `walk`
//! (ACD.EXE+28F80) steps the position along an angle with the sine table.
//!
//! The movers take their speed from where the mouse is in their zone of the view (`move_zones`, a 3 x 3
//! grid); an arrow key runs one with the mouse put at the zone's edge, for its full speed. Here are
//! the arrow keys (with Ctrl, strafing), the mouse zones and their movers, walking, turning, strafing and
//! jumping; collisions are `collision.rs`'s and the floor `floor.rs`'s.

use rrc_runtime::actions::Action;

use crate::actions;
use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::clicks::View;
use crate::collision::Collider;
use crate::combat::Weapon;
use crate::{Flags, Level, Player};

/// `mouse_mover`'s value when the mouse's zone moves nothing (the middle one): ACD.EXE+289DE.
const NO_MOVER: u16 = 0x77E;
/// The movers, by their near address in the input code's segment (293Eh, ACD.EXE+28260 + it).
const MOVE_FORWARD: u16 = 0x55A;
const MOVE_BACK: u16 = 0x5A9;
const MOVE_FORWARD_LEFT: u16 = 0x750;
const MOVE_FORWARD_RIGHT: u16 = 0x768;
const TURN_LEFT: u16 = 0x6A0;
const TURN_RIGHT: u16 = 0x6FA;
const STRAFE_LEFT: u16 = 0x5FE;
const STRAFE_RIGHT: u16 = 0x651;


/// The sine table: sin(a) for a in 0..640 (512 a turn, 32767 = 1); cos(a) is sine(a + 128).
const SINE_TABLE: u32 = 0x46A3C;
/// `move_zones`: 9 zones of 6 words, mover, cursor, x0, y0, x1, y1.
const MOVE_ZONES: u32 = 0x433D8;
/// How far the mouse may move between a click's press and its release in the view, in the game's pixels, with
/// `click_counts_where_let_go` fixed: a hand's shake, not a move to another thing.
const CLICK_MOVES: u16 = 12;
/// The bar's buttons (DS:5BD2): 9 of x0, y0, x1, y1 and the handler (near, in segment 3542h).
const BAR_BUTTONS: u32 = 0x415D2;
const CROSSED_SWORDS: u16 = 0x486;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Movement {
    /// `walk_accel`: 0..0x100, what share of a mover's speed the walk takes.
    pub accel: u16,
    /// `mouse_mover`: the mover of the mouse's zone (`NO_MOVER` in the middle).
    pub mouse_mover: u16,
    /// `key_mover`: the mover an arrow key ran last.
    pub key_mover: u16,
    /// `move_buttons`: bit 0, a mover runs from the input this pass.
    pub buttons: u8,
    /// `input_flags`: 0x2000, an arrow key moved the player this pass; 0x40, the mouse is in no
    /// mover's zone.
    pub input_flags: u16,
    /// `jump_state`: nonzero while jumping.
    pub jump: u8,
    /// `walk_direction`: the way `move_forward` or `move_back` last walked the player (nothing reads it; a save holds it).
    #[serde(default)]
    pub direction: u16,
    /// `walk_speed`: the last mover's speed, before `accel`.
    pub speed: u16,
    pub max_speed: u16,
    pub turn_speed: u16,
    /// `walk_base_speed` (DS:C390): `max_speed` as the speeds last made it (`+23A65`), which world_loop's entry copies
    /// back into it.
    #[serde(default)]
    pub base_speed: u16,
    /// DS:CB6A: a special wall walked into and faced (`test_position` +0F642), its place in `special_walls` plus 1;
    /// `collide`'s start clears it (+0F47B), move_player's hook after the floor's step takes it (+0F5A7).
    #[serde(default)]
    pub special_wall: u16,
}

/// The game's mouse (`mouse_x`, `mouse_y`: 320 x 200).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mouse {
    pub x: u16,
    pub y: u16,
    /// `mouse_bounds`: x min, x max, y min, y max.
    pub bounds: Vec<u16>,
    /// `buttons_released`: the left (0) and right (1) button released this pass.
    pub released: Vec<u8>,
    /// `buttons_before`: the buttons at the pass's first read.
    pub before: u8,
    /// `pointer`: the pointer the pass draws over the view (command_keys, ACD.EXE+04C8B): x (FFFFh none),
    /// y, its picture's width and height, and where its pixels are in ARROWS.CIF.
    pub pointer: Vec<u16>,
    /// What the mouse zones (ACD.EXE+28542) did with the pointer on the screen this pass: 0 nothing (they
    /// didn't run), 1 moved it to the mouse on the bar, 2 took it off the bar (the mouse in the view): the
    /// scene's, unmapped.
    #[serde(default)]
    pub bar: u8,
    /// The mouse as the zones moved the pointer to it on the bar (the scene's, unmapped): what the pass does after may
    /// put the mouse elsewhere before its end (a choice box's, `+3264E`).
    #[serde(default)]
    pub bar_at: (u16, u16),
    /// What the mouse driver keeps that its device doesn't report, its ranges and granularity (Rrecreate D133): the
    /// port's own, unmapped (after a transplant mode 13h's, until `set_bounds` sets them).
    #[serde(default)]
    pub driver: rrc_runtime::mouse::MouseRanges,
    /// Buttons a wait for their release took as let go when its reads ran out (played live, a pass can't wait for
    /// the host's mouse): the program doesn't see them until they are (the port's own, unmapped).
    #[serde(default)]
    pub release_pending: u8,
    /// Where the button last pressed went down, as `update` saw it, for `click_counts_where_let_go` fixed (the port's
    /// own, unmapped); none once a screen closed back to the world: what was pressed in it is no click there.
    #[serde(default)]
    pub pressed_at: Option<(u16, u16)>,
    /// CX as the driver's handler (`+09012`) leaves it: INT 33h 03h's x halved, before `update_mouse` keeps it in
    /// its bounds; what reads CX after an `update_mouse` reads it (quirk `artifact_level_draws_by_pointer`). The
    /// port's own, unmapped: a transplant leaves it 0 until the next read.
    #[serde(default)]
    pub driver_cx: u16,
    /// A button of the bar clicked this pass that does what a hotkey does (`click_bar`), for the world's pass as
    /// `input_frame` returns.
    #[serde(skip)] // not fed: set by a click, taken by that pass as input_frame returns
    pub bar_key: Option<crate::commands::Hotkey>,
}

/// The pointers' pictures (DS:4356, `arrows.cif`, which +22B31 reads whole): one a zone, each a header of 6
/// words (x, y, width, height, flags, length) and its pixels.
const ARROWS: &str = "arrows.cif";

/// ARROWS.CIF, read once.
pub fn arrows() -> &'static [u8] {
    static ARROWS_CIF: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    ARROWS_CIF.get_or_init(|| {
        crate::texts::game_file(ARROWS).unwrap_or_else(|e| panic!("the pointers: {e}"))
    })
}

impl Mouse {
    /// `update_mouse` (ACD.EXE+08FC8): the mouse driver's buttons (into `move_buttons`) and position
    /// (`read_mouse` ACD.EXE+09012, x halved), the position kept in `mouse_bounds`.
    pub fn update(&mut self, buttons: &mut u8, tick: &Tick) {
        let inputs = tick.inputs.at_site("ACD.EXE+09017");
        let mouse = inputs.bytes("mouse");
        let word = |i: usize| u16::from_le_bytes([mouse[2 * i], mouse[2 * i + 1]]);
        let down = word(0) as u8;
        self.release_pending &= down;
        let before = std::mem::replace(buttons, down & !self.release_pending);
        let within = |v: u16, min: u16, max: u16| {
            let v = if (v as i16) < 0 { 0 } else { v };
            if v < min {
                min
            } else if v >= max {
                max
            } else {
                v
            }
        };
        let b = &self.bounds;
        self.driver_cx = word(1) >> 1;
        self.x = within(word(1) >> 1, b[0], b[1]);
        self.y = within(word(2), b[2], b[3]);
        if before == 0 && *buttons != 0 {
            self.pressed_at = Some((self.x, self.y));
        }
    }

    /// `+077F0`'s call with a mouse driver (DS:B03A 1, as everywhere here): after a poll draws the pointer at the
    /// mouse (`+077EC`), the driver's position put there, `mouse_x` doubled (INT 33h 04h, kept in its ranges): the
    /// driver goes on from the clamped position, its x even. A move that comes between the poll's read and this call
    /// is undone, motion counted (Rrecreate D197's check found the port's driver kept one).
    pub fn pointer_drawn(&mut self, tick: &Tick) {
        let (x, y) = (self.x.wrapping_shl(1) as i16, self.y as i16);
        self.driver.set_position(tick.inputs, x, y);
    }

    /// A wait for the release of `mask`'s buttons whose reads ran out (played live: the button is still down on the
    /// host as the pass goes on): those held taken as let go, unseen until they are.
    pub fn let_go(&mut self, buttons: &mut u8, mask: u8) {
        self.release_pending |= *buttons & mask;
        *buttons &= !mask;
    }

    /// `+053AE` (`+053AA`): `mouse_bounds` from (x, y), `width` by `height`; with a mouse driver (DS:B03A 1), its
    /// ranges (INT 33h 07h, x doubled: to twice the right less 1; 08h: y to the bottom less 1), and if `mouse_x` or
    /// `mouse_y` is outside the bounds (signed), its position at their middle (04h, x not doubled: the driver's
    /// range takes it). The driver's calls are the runtime's (Rrecreate D133).
    pub fn set_bounds(&mut self, tick: &Tick, (x, y): (u16, u16), (width, height): (u16, u16)) {
        let x1 = x.wrapping_add(width).wrapping_sub(1);
        let y1 = y.wrapping_add(height).wrapping_sub(1);
        self.bounds = vec![x, x1, y, y1];
        let inputs = tick.inputs;
        self.driver.set_x_range(
            inputs,
            x.wrapping_add(x) as i16,
            x1.wrapping_add(x1).wrapping_sub(1) as i16,
        );
        self.driver
            .set_y_range(inputs, y as i16, y1.wrapping_sub(1) as i16);
        let outside =
            |v: u16, low: u16, high: u16| (v as i16) < low as i16 || (v as i16) > high as i16;
        if outside(self.x, x, x1) || outside(self.y, y, y1) {
            self.driver.set_position(
                inputs,
                (x1.wrapping_add(x) >> 1) as i16,
                (y1.wrapping_add(y) >> 1) as i16,
            );
        }
    }
}

/// A zone of `move_zones`.
struct Zone {
    mover: u16,
    /// Its pointer: an entry of ARROWS.CIF.
    cursor: u16,
    x0: u16,
    y0: u16,
    x1: u16,
    y1: u16,
}

/// How much of `turn_speed` a turner of `zone` takes with the mouse at `x`, of 100h: to the left by how far left in it
/// (+28911), to the right by how far right (+28969).
fn share_left(zone: &Zone, x: u16) -> u16 {
    let width = zone.x1.wrapping_sub(zone.x0);
    let from = x.wrapping_sub(zone.x0).wrapping_sub(width);
    (u32::from(from.wrapping_neg() << 8) / u32::from(width)) as u16
}

fn share_right(zone: &Zone, x: u16) -> u16 {
    let from = x.wrapping_sub(zone.x0);
    (u32::from(from << 8) / u32::from(zone.x1.wrapping_sub(zone.x0))) as u16
}

/// The turners' angle: `share` of `turn_speed`, halved in water (`world2` & 10h) but for Argonians (`race` 7).
fn turned(turn_speed: u16, world2: u16, race: u8, share: u16) -> u16 {
    let speed = if world2 & 0x10 != 0 && race != 7 { turn_speed >> 1 } else { turn_speed };
    (u32::from(share) * u32::from(speed) >> 8) as u16
}

/// What the player holds down: the keys by scan code, the mouse's buttons and where it is.
pub struct Held<'a> {
    pub keys: &'a [u8],
    pub buttons: u8,
    pub mouse: (u16, u16),
}

impl crate::Arena {
    /// How far a pass would turn the player with this held, to the right, as `input_frame` does: a turning key's zone's
    /// edge while the left button is up, else the mouse's zone; not in a jump or a fall, nor paralysed. For the pictures
    /// between passes alone (`between`): the pass's own turn is `Walker`'s.
    pub fn would_turn(&self, held: &Held) -> i32 {
        if self.movement.jump != 0 || self.flags.world & 0x800 != 0 || self.player.record.flags & 0x40 != 0 {
            return 0;
        }
        let zones = zones();
        let down = |action: &Action| action.held(held.keys, 0);
        let share = if held.buttons & 1 != 0 {
            let (x, y) = held.mouse;
            let bottom = self.level.view_rect.get(3).copied().unwrap_or(0);
            let inside = |z: &&Zone| (z.x0..=z.x1).contains(&x) && (z.y0..=z.y1).contains(&y);
            match zones.iter().find(inside).filter(|_| y < bottom) {
                Some(z) if matches!(z.mover, TURN_LEFT | MOVE_FORWARD_LEFT) => (share_left(z, x), -1),
                Some(z) if matches!(z.mover, TURN_RIGHT | MOVE_FORWARD_RIGHT) => (share_right(z, x), 1),
                _ => return 0,
            }
        } else if down(actions::SIDESTEP) {
            return 0;
        } else if down(actions::TURN_LEFT) {
            (share_left(&zones[3], 0), -1)
        } else if down(actions::TURN_RIGHT) {
            (share_right(&zones[5], 0x13C), 1)
        } else {
            return 0;
        };
        let turn = turned(self.movement.turn_speed, self.flags.world2, self.player.record.race, share.0);
        i32::from(turn) * share.1
    }
}

impl Zone {
    /// Its pointer at the mouse (`Mouse::pointer`): the zone's entry of ARROWS.CIF (+2865A: each skipped by its length).
    fn pointer(&self, (x, y): (u16, u16)) -> [u16; 5] {
        let cif = arrows();
        let byte = |at: usize| cif.get(at).copied().unwrap_or(0);
        let word = |at: usize| u16::from_le_bytes([byte(at), byte(at + 1)]);
        let mut at = 0usize;
        for _ in 0..self.cursor {
            at += usize::from(word(at + 10)) + 12;
        }
        [x, y, word(at + 4), word(at + 6), (at + 12) as u16]
    }

    /// The mouse is in it (its edges are its own).
    fn has(&self, (x, y): (u16, u16)) -> bool {
        let (x, y) = (x as i16, y as i16);
        x >= self.x0 as i16 && x <= self.x1 as i16 && y >= self.y0 as i16 && y <= self.y1 as i16
    }
}

/// The pointer the mouse zones would draw with the mouse `at` in the view (`Mouse::pointer`); none in no zone, as they leave it.
pub(crate) fn zone_pointer(at: (u16, u16)) -> Option<[u16; 5]> {
    zones().iter().find(|zone| zone.has(at)).map(|zone| zone.pointer(at))
}

fn zones() -> Vec<Zone> {
    let words = program().u16s(MOVE_ZONES, 9 * 6);
    words
        .chunks_exact(6)
        .map(|z| Zone {
            mover: z[0],
            cursor: z[1],
            x0: z[2],
            y0: z[3],
            x1: z[4],
            y1: z[5],
        })
        .collect()
}

/// The view's position (`moved_position` after ACD.EXE+0A919, which runs after world_loop copies the
/// position back): 14 units behind the player.
pub fn view_position(player: &Player) -> (u16, u16) {
    let behind = (player.angle + 0x100) & 0x1FF;
    let back = |s: i16| ((30 * i32::from(s)) >> 16) as u16;
    let p = &player.position;
    (
        p.x.wrapping_add(back(sine(behind))),
        p.y.wrapping_add(back(sine(behind + 128))),
    )
}

/// sin(angle), from the original's table.
pub fn sine(angle: u16) -> i16 {
    sines()[usize::from(angle)]
}

/// The original's sine table: 640 words, a quarter turn past a whole one for the cosines.
pub fn sines() -> &'static [i16] {
    static TABLE: std::sync::OnceLock<Vec<i16>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| program().i16s(SINE_TABLE, 640))
}

/// Where `input_frame` stopped as a step's exit wall opened a screen (`wall_hit`'s leaving task: a dungeon's way out
/// opens the world map, `+04563`) or changed the level (the stairs: the level read inside the walk, `+0EBB5`): the
/// rest of it runs as the screen closes, or after the level's change (`Walker::resume`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paused {
    /// In `key_movement`, after the forward or back key's step: the mouse's y to put back, the key's mover, the
    /// buttons held.
    Walked { y: u16, mover: u16, held: u8 },
    /// In `key_movement`, after a strafe: the mouse's x to put back, the buttons held.
    Strafed { x: u16, held: u8 },
    /// At `input_frame`'s end (a mover's or a click's step, the last thing it did).
    Done,
}

/// What `input_frame` (ACD.EXE+28262) and the walking it runs see and change.
/// ACD.EXE+256AF on `player_flags` and the status text (`Walker::pilfering_ends`, and a lock picked: `clicks`).
pub(crate) fn pilfering_ended(flags: &mut u16, status: &mut crate::Status) {
    let mask = if rrc_runtime::keeps("pilfer_cancel_tests_other_flags") {
        0xFFFE
    } else {
        1
    };
    if *flags & mask != 0 {
        status.timer = 0;
        *flags &= !1;
    }
}

pub struct Walker<'a> {
    pub movement: &'a mut Movement,
    pub weapon: &'a mut Weapon,
    pub mouse: &'a mut Mouse,
    pub player: &'a mut Player,
    pub flags: &'a mut Flags,
    pub view: &'a mut View,
    /// What collisions read; a door clicked opens in it.
    pub map: &'a mut [u16],
    pub level: &'a mut Level,
    pub actor_cells: &'a [u16],
    /// The sounds the pass asks play_sound for (ACD.EXE+23BCA): their numbers and cells.
    pub played: &'a mut Vec<(u8, u16)>,
    /// A message box's drawing and waits (`+1730C`): a key's message, a door opened with it.
    pub boxes: crate::Boxes<'a>,
    /// A click a spell waits for throws it (`missiles.rs`); a right click gives it up.
    pub spells: &'a mut crate::spells::Spells,
    pub missiles: &'a mut crate::missiles::Missiles,
    pub random: &'a mut crate::random::Random,
    pub status: &'a mut crate::Status,
    /// `pilfered_cells` (DS:0F88): the cells a lock was picked at and failed.
    pub pilfered: &'a mut Vec<u16>,
    /// The floor's cells, for collisions below the ground.
    pub floor_cells: &'a mut [u16],
    /// `liquid_seen`, and the view's horizon (DS:C3D8).
    pub sight_liquid: u8,
    pub horizon: u16,
    /// DS:8BEC: a joystick (`keys.joystick`).
    pub joystick: u8,
    /// `world_frame_count`, this pass's (a jump's passes).
    pub frames: u16,
    /// `missile_hit` (DS:7A44), which the pit's actor test (`+28CE7`) writes.
    pub missile_hit: &'a mut u16,
    /// The rows the planes' tables are built to (`table_rows` at the pass's bob), for a jump's build.
    pub table_rows: i16,
    /// Levitating's bob and whether the player is held from falling.
    pub floor: &'a mut crate::floor::FloorStep,
    pub fall_held: &'a mut u8,
    pub pending_cast: &'a mut Option<crate::missiles::PendingCast>,
    /// A status text the program doesn't hold in the data segment: its offset, and its bytes.
    pub status_own: &'a mut (u16, Vec<u8>),
    /// DS:7979: a key's message formatted into it.
    pub formatted: &'a mut crate::Formatted,
    /// DS:12BC (`Arena::loot_kind`): a door's key message is boxed while it isn't 0.
    pub loot_kind: &'a mut u8,
    /// DS:13CC (`Arena::scratch_level`): a lock's level, the key a door takes (`+28D43`).
    pub scratch_level: &'a mut u8,
    /// The faced cell the right button named (`+28E75`), for `Arena::faced_named` after the walk.
    pub named: &'a mut Option<u16>,
    /// DS:CD4E's task, and the exit wall walked into in the pass.
    pub leave_task: u32,
    pub exit: &'a mut Option<crate::places::Exit>,
    /// Where input_frame stopped for a screen its step's exit opened.
    pub paused: &'a mut Option<Paused>,
    /// The last step's position tested (`moved_position` as `collide` tests it).
    pub stepped: Option<(u16, u16)>,
    /// A step whose candidates walked into a dungeon's way out more than once: the hits after the first, each the
    /// world map again as the last closes, and where `collide` then put the player (`Rest::leaves`).
    pub leaves_after: Option<(u8, (u16, u16))>,
    /// `water_flat` (DS:C942): the boat's flat less one, which a boat left puts back.
    pub water_flat: u8,
}

/// `+284A4`: a boat left (`world_flags2` 4000h): the flag and `player_flags` 10h off, and the flat after
/// `water_flat` (the boat on the water) put in the map at the player's cell (`player_cell`), wherever that is.
pub(crate) fn boat_leave(flags: &mut Flags, player: &mut Player, map: &mut [u16], water_flat: u8) {
    if flags.world2 & 0x4000 == 0 {
        return;
    }
    flags.world2 &= !0x4000;
    player.flags &= !0x10;
    if let Some(c) = map.get_mut(usize::from(player.cell >> 1)) {
        *c = 0x8000 | u16::from(water_flat.wrapping_add(1));
    }
}

/// DS:7F35: "Pick spell target."
const PICK_TARGET: u16 = 0x7F35;
/// Levitating's bob: 8 words (DS:7A6E).
const LEVITATE_BOB: u32 = 0x3BA00 + 0x7A6E;
/// A jump's rise and fall: 10 words (DS:7A58), the last first.
const JUMP_TABLE: u32 = 0x3BA00 + 0x7A58;
/// The Shift keys' scan codes.
const KEY_SHIFT_LEFT: usize = 0x2A;
const KEY_SHIFT_RIGHT: usize = 0x36;

impl Walker<'_> {
    /// `+2829A` with `world_flags2` & 1 (Levitate: the command keys set it): the height by the bob's next phase, 8 more
    /// below the ground; held from falling (`fall_held`) up to 46h.
    fn levitating(&mut self) {
        if self.flags.world2 & 1 == 0 {
            return;
        }
        let phase = (self.floor.levitate + 1) & 7;
        self.floor.levitate = phase;
        let bob = program().i16s(LEVITATE_BOB + 2 * u32::from(phase), 1)[0];
        let z = &mut self.player.position.z;
        *z = z.wrapping_add(bob);
        if *z < 0x3C {
            *z = z.wrapping_add(8);
        }
        // +282C4: DS:127C 1, the tables due at input_frame's end.
        self.level.tables.due = true;
        if *self.fall_held == 0 && *z <= 0x46 {
            *self.fall_held = 1;
        }
    }

    /// `input_frame` (ACD.EXE+28262), its movement.
    pub fn input_frame(&mut self, tick: &Tick) {
        self.input_frame_inner(tick);
        if self.paused.is_none() && self.exit_pauses() {
            *self.paused = Some(Paused::Done);
        }
    }

    /// Whether the step's exit wall stops `input_frame` for its work: the stairs up or down (`+0F7A6`, `+0F83A`: the
    /// level read in `wall_hit`, its `walk_accel` 0 and the buttons let go before `input_frame`'s movers), or a screen
    /// opened in `wall_hit` (`+04537`'s `+04563`): the way out of a dungeon the world map leads from (the leaving task
    /// a dungeon's, not a building's, nor the start's or the wilderness's), up from the first level or down past the
    /// last.
    fn exit_pauses(&self) -> bool {
        let past = || u16::from(self.level.number.wrapping_add(1)) >= crate::header_word(self.level, 19);
        let leaving = match *self.exit {
            Some(crate::places::Exit::Up) => return true,
            Some(crate::places::Exit::Down) if !past() => return true,
            Some(crate::places::Exit::Leave | crate::places::Exit::Down) => true,
            _ => false,
        };
        leaving
            && self.leave_task == crate::places::DUNGEON_LEAVE
            && self.level.location_kind != 4
            && self.player.state & 0x80 == 0
            && self.player.state & 0x4000 == 0
    }

    /// Whether the way out's leaving task returns from `wall_hit` (`+04563`: a dungeon's, its world map), as
    /// `exit_pauses` but before the exit is known.
    fn leave_returns(&self) -> bool {
        self.leave_task == crate::places::DUNGEON_LEAVE
            && self.level.location_kind != 4
            && self.player.state & 0x80 == 0
            && self.player.state & 0x4000 == 0
    }

    /// The rest of `input_frame` from where it stopped (`Paused`), the screen closed.
    pub fn resume(&mut self, paused: Paused, tick: &Tick) {
        match paused {
            Paused::Walked { y, mover, held } => {
                self.mouse.y = y;
                self.movement.key_mover = mover;
                if self.key_turns(tick, held) {
                    return;
                }
                self.movement.buttons = held;
                self.after_keys(tick);
            }
            Paused::Strafed { x, held } => {
                self.mouse.x = x;
                self.movement.buttons = held;
                self.after_keys(tick);
            }
            Paused::Done => {}
        }
    }

    fn input_frame_inner(&mut self, tick: &Tick) {
        if let Some(x) = self.mouse.pointer.first_mut() {
            *x = 0xFFFF;
        }
        // ACD.EXE+290B8 draws the bars of health, fatigue and magic.
        // +2826D: "Pick spell target." for as long as a spell's number waits for a cell (Open's).
        if self.status.timer == 0xFFFE {
            self.status.timer = 0;
        }
        if self.view.click_modes.get(2).is_some_and(|&m| m != 0) {
            *self.status = crate::Status::shown(PICK_TARGET, 0xFFFE);
        }
        self.movement.input_flags &= !0x40;
        self.mouse_buttons(tick);
        self.levitating();
        self.flags.world &= !0x200;
        // ACD.EXE+284CA: a jump (its rise and fall below) answers in the carry.
        self.flags.world2 &= 0x7FFF;
        self.flags.world &= !0x100;
        if self.movement.jump != 0 {
            // The carry set: on to +283EA, past input_frame's movers.
            self.jump_pass();
            return;
        }
        self.flags.world2 &= !0x80;
        if self.flags.world & 0x100 != 0 {
            self.flags.world &= !0x100;
            return;
        }
        // +28436: falling, the walk goes on as it was (+286C8), which may climb out.
        if self.flags.world & 0x800 != 0 {
            self.walk(self.movement.speed, self.player.angle);
            // Its end is past input_frame's check of DS:127C (+283EA): no tables built but by a climb.
            self.level.tables.due = false;
            return;
        }
        self.update_mouse(tick);
        self.key_movement(tick);
        if self.paused.is_some() {
            return;
        }
        self.after_keys(tick);
    }

    /// `input_frame` after `key_movement`: the mouse zones and their movers, a click in the view.
    fn after_keys(&mut self, tick: &Tick) {
        // The mouse zones (ACD.EXE+28542) answer in the carry: the mouse on the bar below the view.
        if self.mouse_zones(tick) {
            if self.movement.accel != 0 && self.movement.mouse_mover != NO_MOVER {
                self.run_mover(self.movement.mouse_mover);
            }
            return;
        }
        if self.movement.mouse_mover == NO_MOVER {
            self.movement.input_flags |= 0x40;
            // +28355: the right button released with a cell faced: in the wilderness or a town, what is faced is
            // named in the status line (`+28E75`, `Arena::faced_named`, after the walk: the rest of input_frame
            // reads nothing it writes, and writes what it does only by a left click).
            let clicked = self.clicked_in_view();
            if self.mouse.released[1] != 0 && clicked && self.view.faced as i16 > 0 {
                *self.named = Some(self.view.faced);
                if self.mouse.released[0] != 0 {
                    unported("both buttons released in one pass: the faced named before the left click (ACD.EXE+28369)");
                }
            }
            if self.mouse.released[0] == 0 || !clicked {
                self.movement.speed = 0;
            } else if self.movement.input_flags & 0x2000 == 0 {
                self.click_view(tick);
            }
        } else if (self.movement.accel != 0 || self.movement.buttons & 1 != 0)
            && self.movement.input_flags & 0x2000 == 0
        {
            self.run_mover(self.movement.mouse_mover);
        } else if self.movement.accel == 0 && self.movement.buttons & 1 == 0 {
            self.movement.speed = 0;
        }
        self.jump_start(tick);
    }

    /// `input_frame` at +283C2, past the movers: the joystick's walk (`+2F710`, with DS:8BEC), then J, or both
    /// buttons with the weapon away (`input_flags` 10h), at `+2843B`: none while jumping or held up (`fall_held`),
    /// from a boat the boat left first (`+284A4`), none below the ground (a height under 3Ch) or over water or lava
    /// (a floor cell from `floor_limit` under an empty map cell); else the jump (`jump_state` 0Ah; with a Shift held
    /// the speed at least 1Eh), its passes `jump_pass`'s.
    fn jump_start(&mut self, tick: &Tick) {
        if self.joystick != 0 {
            unported("the joystick's walk (ACD.EXE+2F710)");
            return;
        }
        let j = actions::JUMP.held(tick.inputs.at_site("ACD.EXE+283C9").bytes("key_down"), 0);
        if !j && (self.movement.input_flags & 0x10 != 0 || self.movement.buttons != 3) {
            return;
        }
        if self.movement.jump != 0 || *self.fall_held != 0 {
            return;
        }
        if self.flags.world2 & 0x4000 != 0 {
            // +2849A: the boat left (+284A4), and the jump's passes.
            boat_leave(self.flags, self.player, self.map, self.water_flat);
            self.movement.jump = 0x0A;
            return;
        }
        // +28451: not below the ground (in a chasm, water or lava).
        if self.player.position.z < 0x3C {
            return;
        }
        let at = usize::from(self.player.cell >> 1);
        let wall = self.map.get(at).copied().unwrap_or(0);
        if wall == 0 {
            let floor = self.floor_cells.get(at).copied().unwrap_or(0);
            if floor >= self.level.floor_limit {
                return;
            }
        }
        // +28473: the jump's ten passes; with a Shift held, a walk slower than 1Eh made 1Eh at three quarters' pace.
        self.movement.jump = 0x0A;
        let key = |at: &str, k: usize| tick.inputs.at_site(at).u8_at("key_down", k) != 0;
        if (key("ACD.EXE+28478", KEY_SHIFT_LEFT) || key("ACD.EXE+2847F", KEY_SHIFT_RIGHT))
            && self.movement.speed < 0x1E
        {
            self.movement.speed = 0x1E;
            self.movement.accel = 0xC0;
        }
    }

    /// `+284DD`, a jump's pass (`jump_state` its passes left): `world_flags2` | 8000h, the height raised by the jump
    /// table's entry (DS:7A58: 10, 8, 6, 4, 2 up, then 2, 4, 6, 8, 10 down) up to the walls' height, DS:127C 0 and
    /// the planes' tables built at once (`+0DA8A`), a walk at the speed's low byte by the strength over 128, the
    /// player's way, and `world_flags` | 100h. A pass is counted unless the player is an acrobat (class C9h) or has
    /// `player_flags` 1000h, and `world_frame_count` is odd: theirs take each entry twice, every other pass.
    fn jump_pass(&mut self) {
        self.flags.world2 |= 0x8000;
        let rise = program().i16s(JUMP_TABLE + 2 * u32::from(self.movement.jump - 1), 1)[0];
        let top = self.level.wall_height as i16;
        let z = &mut self.player.position.z;
        *z = z.wrapping_add(rise);
        if *z >= top {
            *z = top;
        }
        self.level.tables.due = false;
        let z = self.player.position.z;
        self.level.tables.build(self.flags.world, z, self.player.angle, self.level.wall_height, self.table_rows);
        let strength = u16::from(self.player.record.attributes[0]);
        self.walk(((self.movement.speed & 0xFF) * strength) >> 7, self.player.angle);
        self.flags.world |= 0x100;
        let held = (self.player.flags & 0x1000 != 0 || self.player.record.class == 0xC9) && self.frames & 1 != 0;
        if !held {
            self.movement.jump -= 1;
        }
    }

    /// `key_movement` (ACD.EXE+286D3): an arrow key runs a mover as if the mouse were at its zone's
    /// edge (Ctrl with Left or Right strafes).
    fn key_movement(&mut self, tick: &Tick) {
        self.movement.input_flags &= !0x2000;
        if self.movement.buttons & 1 != 0 {
            return;
        }
        let held = self.movement.buttons;
        self.movement.buttons = 1;
        // Each key as its own instruction read it: a key pressed during the pass is seen by the reads after.
        let down = |action: &Action, site: &str| action.held(tick.inputs.at_site(site).bytes("key_down"), 0);
        if down(actions::FORWARD, "ACD.EXE+286ED") {
            self.movement.input_flags |= 0x2000;
            let y = std::mem::replace(&mut self.mouse.y, 0);
            self.move_forward();
            if self.exit_pauses() {
                *self.paused = Some(Paused::Walked { y, mover: MOVE_FORWARD, held });
                return;
            }
            self.mouse.y = y;
            self.movement.key_mover = MOVE_FORWARD;
        } else if down(actions::BACK, "ACD.EXE+28713") {
            self.movement.input_flags |= 0x2000;
            let y = std::mem::replace(&mut self.mouse.y, 0x90);
            self.move_back();
            if self.exit_pauses() {
                *self.paused = Some(Paused::Walked { y, mover: MOVE_BACK, held });
                return;
            }
            self.mouse.y = y;
            self.movement.key_mover = MOVE_BACK;
        }
        if self.key_turns(tick, held) {
            return;
        }
        self.movement.buttons = held;
    }

    /// `key_movement`'s turning keys (with Ctrl, strafing). True when a strafe's exit stopped `input_frame`.
    fn key_turns(&mut self, tick: &Tick, held: u8) -> bool {
        let down = |action: &Action, site: &str| action.held(tick.inputs.at_site(site).bytes("key_down"), 0);
        if down(actions::TURN_LEFT, "ACD.EXE+28737") {
            self.movement.input_flags |= 0x2000;
            let x = std::mem::replace(&mut self.mouse.x, 0);
            if down(actions::SIDESTEP, "ACD.EXE+2873E") {
                self.strafe_left();
                if self.exit_pauses() {
                    *self.paused = Some(Paused::Strafed { x, held });
                    return true;
                }
            } else {
                self.turn_left();
            }
            self.mouse.x = x;
        } else if down(actions::TURN_RIGHT, "ACD.EXE+28777") {
            self.movement.input_flags |= 0x2000;
            let x = std::mem::replace(&mut self.mouse.x, 0x13C);
            if down(actions::SIDESTEP, "ACD.EXE+2877E") {
                self.strafe_right();
                if self.exit_pauses() {
                    *self.paused = Some(Paused::Strafed { x, held });
                    return true;
                }
            } else {
                self.turn_right();
            }
            self.mouse.x = x;
        }
        false
    }

    fn update_mouse(&mut self, tick: &Tick) {
        self.mouse.update(&mut self.movement.buttons, tick);
    }

    /// `mouse_buttons` (ACD.EXE+28FE5): `update_mouse`, then which button was released since the last.
    fn mouse_buttons(&mut self, tick: &Tick) {
        self.update_mouse(tick);
        let before = std::mem::replace(&mut self.mouse.before, self.movement.buttons);
        let now = self.movement.buttons;
        for (button, released) in self.mouse.released.iter_mut().enumerate() {
            let bit = 1 << button;
            *released = u8::from(now & bit == 0 && before & bit != 0);
        }
    }

    /// Whether a button let go in the view's middle was pressed there: by the original wherever it was pressed (walking by
    /// the mouse and moved into the middle, in a screen since closed: quirk `click_counts_where_let_go`); fixed, only
    /// within `CLICK_MOVES` of where it is let go, in the middle zone.
    fn clicked_in_view(&self) -> bool {
        if rrc_runtime::keeps("click_counts_where_let_go") {
            return true;
        }
        let Some((x, y)) = self.mouse.pressed_at else { return false };
        let middle =
            zones().iter().any(|z| z.mover == NO_MOVER && (z.x0..=z.x1).contains(&x) && (z.y0..=z.y1).contains(&y));
        middle && x.abs_diff(self.mouse.x) <= CLICK_MOVES && y.abs_diff(self.mouse.y) <= CLICK_MOVES
    }

    /// ACD.EXE+28542: the right button let go gives up what waits for a click. A sure opening
    /// (`view_click_modes`' third 7D0h) only ends. Else, with a mode or a spell waiting (`weapon_blocked`; not the
    /// fourth mode, the lock's level), the modes cleared (with the first or the second, `spell_cost_paid` first),
    /// the spell points `spell_cost_paid` holds given back unless 8000h (quirk `right_click_refunds_last_cast`:
    /// the last cast's, again, past the most), and the weapon back as `spell_wait_end` has it, `spell_aim` 0. Then
    /// `+256AF`, pilfering's end.
    fn right_click(&mut self) {
        let modes = &mut self.view.click_modes;
        modes.resize(modes.len().max(5), 0);
        if modes[2] == 0x7D0 {
            modes[2] = 0;
        } else if modes[0] != 0
            || modes[1] != 0
            || modes[2] != 0
            || modes[4] != 0
            || self.weapon.blocked != 0
        {
            if modes[0] != 0 || modes[1] != 0 {
                self.spells.cost_paid = 0;
            }
            (modes[0], modes[1], modes[2], modes[4]) = (0, 0, 0, 0);
            let cost = self.spells.cost_paid;
            if cost != 0x8000 {
                let record = &mut self.player.record;
                if rrc_runtime::keeps("right_click_refunds_last_cast") {
                    record.magic = record.magic.wrapping_add(cost);
                } else {
                    record.magic = record
                        .magic
                        .saturating_add(cost)
                        .min(record.max_magic.max(record.magic));
                    self.spells.cost_paid = 0;
                }
            }
            self.weapon.blocked = 0;
            self.spells.aim = 0;
            self.movement.input_flags =
                (self.movement.input_flags & 0xFF00) | u16::from(self.missiles.input_flags);
            self.weapon.kind = 0xFF;
            self.weapon.frame = 0x1E;
            // +285CF: `weapon_type_set` (+18C56), at the input frame's end here.
            self.missiles.weapon_again = true;
        }
        self.pilfering_ends();
    }

    /// ACD.EXE+256AF: pilfering (`player_flags` bit 0) ends, and the status text with it (`status_timer` 0) — but
    /// tested against every other bit (quirk `pilfer_cancel_tests_other_flags`): with pilfering alone nothing ends,
    /// with any other flag the text is cleared, pilfering or not.
    pub(crate) fn pilfering_ends(&mut self) {
        pilfering_ended(&mut self.player.flags, self.status);
    }

    /// The mouse zones (ACD.EXE+28542, from ACD.EXE+28379): the zone the mouse is in chooses
    /// `mouse_mover`. True with the mouse on the bar below the view.
    fn mouse_zones(&mut self, tick: &Tick) -> bool {
        if self.mouse.released[1] != 0 {
            self.right_click();
        }
        // The clip's bottom: the view's while move_player runs (ACD.EXE+0A5D1 set it).
        if self.mouse.y >= self.level.view_rect[3] {
            // The pointer moved to the mouse on the screen itself (ACD.EXE+286AF, the presentation's), and the driver's
            // position put there (`+077F0`): the mouse a paused walk's key put back (`key_movement`'s pop, past a
            // journey) is where the driver goes on from.
            self.mouse.bar = 1;
            self.mouse.bar_at = (self.mouse.x, self.mouse.y);
            self.mouse.pointer_drawn(tick);
            self.movement.mouse_mover = NO_MOVER;
            if self.mouse.released.iter().any(|&r| r != 0) {
                self.click_bar();
            }
            return true;
        }
        // Off the bar: the pointer taken off the screen if it is there (ACD.EXE+285E9).
        self.mouse.bar = 2;
        if let Some(zone) = zones().iter().find(|zone| zone.has((self.mouse.x, self.mouse.y))) {
            let old = std::mem::replace(&mut self.movement.mouse_mover, zone.mover);
            if old != NO_MOVER && self.movement.buttons & 1 != 0 {
                self.movement.key_mover = old;
            }
            self.mouse.pointer = zone.pointer((self.mouse.x, self.mouse.y)).to_vec();
        }
        false
    }

    /// A click on the bar (ACD.EXE+254DA, ACD.EXE+25AEE): the button under the mouse. The crossed swords act here;
    /// the others call what the hotkeys call (`hotkeys`, +25520): the world's pass does it as `input_frame` returns
    /// (`Arena::hotkey_screen`), the screen opened before the rest of move_player and the command keys.
    fn click_bar(&mut self) {
        use crate::commands::Hotkey;
        let buttons = program().u16s(BAR_BUTTONS, 9 * 5);
        let at =
            |(x, y): (u16, u16)| buttons.chunks_exact(5).position(|b| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3]);
        let Some(on) = at((self.mouse.x, self.mouse.y)) else { return };
        // The button the mouse is let go on, wherever it was pressed (quirk `click_counts_where_let_go`; fixed, only the
        // one it was pressed on).
        if self.mouse.pressed_at.and_then(at) != Some(on) && !rrc_runtime::keeps("click_counts_where_let_go") {
            return;
        }
        let button = &buttons[on * 5..][..5];
        match button[4] {
            // The crossed swords (ACD.EXE+258A6): ready the weapon, or put it away.
            CROSSED_SWORDS => {
                if self.flags.world2 & 0x4000 == 0 {
                    self.movement.input_flags ^= 0x10;
                    self.weapon.frame = 0x1E;
                }
            }
            // +257A0: the map, a left click the automap, else the world map.
            0x380 if self.mouse.released.first().is_some_and(|&r| r != 0) => self.bar_key(Hotkey::Automap),
            0x380 => self.bar_key(Hotkey::WorldMap),
            // +25699 (key_p), +2579C (the status), +256C3 (logbook_key), +2576D (key_u), +25606 (rest_key), +254DE
            // (character_sheet).
            0x279 => self.bar_key(Hotkey::Steal),
            0x37C => self.bar_key(Hotkey::Status),
            0x2A3 => self.bar_key(Hotkey::Logbook),
            0x34D => self.bar_key(Hotkey::Use),
            0x1E6 => self.bar_key(Hotkey::Rest),
            0xBE => self.bar_key(Hotkey::Sheet),
            // +2568D: cast_spell unless player_flags & 8 (none to cast).
            0x26D if self.player.flags & 8 == 0 => self.bar_key(Hotkey::Cast),
            0x26D => {}
            other => unported(&format!("the bar's button at 3542:{other:04X}")),
        }
    }

    /// A bar button's hotkey (`click_bar`), for the world's pass as `input_frame` returns.
    fn bar_key(&mut self, key: crate::commands::Hotkey) {
        self.mouse.bar_key = Some(key);
    }

    fn run_mover(&mut self, mover: u16) {
        match mover {
            MOVE_FORWARD => self.move_forward(),
            MOVE_BACK => self.move_back(),
            MOVE_FORWARD_LEFT => self.forward_left(),
            MOVE_FORWARD_RIGHT => self.forward_right(),
            TURN_LEFT => self.turn_left(),
            TURN_RIGHT => self.turn_right(),
            STRAFE_LEFT => self.strafe_left(),
            STRAFE_RIGHT => self.strafe_right(),
            NO_MOVER => {}
            other => unported(&format!("the mover at 293E:{other:04X}")),
        }
    }

    /// A mover's full speed, slowed in water (`world_flags2` 0x10) unless water walking (0x4000), where
    /// Argonians (race 7) go twice as fast.
    fn swimming(&self, speed: u16, shift: u32) -> u16 {
        let mut speed = speed;
        if self.flags.world2 & 0x10 != 0 && self.flags.world2 & 0x4000 == 0 {
            speed >>= shift;
            if self.player.record.race == 7 {
                speed = speed.wrapping_add(speed);
            }
        }
        speed
    }

    /// `move_forward` (ACD.EXE+287BA): the speed from how high the mouse is in the forward zone.
    fn move_forward(&mut self) {
        let zone = &zones()[1];
        let height = zone.y1.wrapping_sub(zone.y0);
        let below = self
            .mouse
            .y
            .wrapping_sub(zone.y0)
            .wrapping_sub(height)
            .wrapping_neg();
        let share = (u32::from(below << 8) / u32::from(height)) as u16;
        let full = self.swimming(self.movement.max_speed, 2);
        self.movement.speed = (u32::from(share) * u32::from(full) >> 8) as u16;
        self.movement.direction = self.player.angle;
        self.walk(self.movement.speed, self.player.angle);
    }

    /// `move_back` (ACD.EXE+28809): half the forward speed, from how low the mouse is in the back zone.
    fn move_back(&mut self) {
        let zone = &zones()[7];
        let height = zone.y1.wrapping_sub(zone.y0);
        let share = (u32::from(self.mouse.y.wrapping_sub(zone.y0) << 8) / u32::from(height)) as u16;
        let full = self.swimming(self.movement.max_speed >> 1, 2);
        self.movement.speed = (u32::from(share) * u32::from(full) >> 8) as u16;
        self.movement.direction = self.player.angle.wrapping_add(0x100) & 0x1FF;
        self.walk(self.movement.speed, self.movement.direction);
    }

    /// The top left zone's mover (ACD.EXE+289B0): `turn_left` by how far left the mouse is in it,
    /// then `move_forward`.
    fn forward_left(&mut self) {
        self.turn_left_in(&zones()[0]);
        self.move_forward();
    }

    /// The top right zone's mover (ACD.EXE+289C8): `turn_right` by how far right the mouse is in it,
    /// then `move_forward`.
    fn forward_right(&mut self) {
        self.turn_right_in(&zones()[2]);
        self.move_forward();
    }

    /// `strafe_left` (ACD.EXE+2885E): sideways to the left, by how far left the mouse is in the bottom
    /// left zone (Ctrl Left puts it at 0, for the full speed).
    fn strafe_left(&mut self) {
        let zone = &zones()[6];
        let width = zone.x1.wrapping_sub(zone.x0);
        let from = self
            .mouse
            .x
            .wrapping_sub(zone.x0)
            .wrapping_sub(width)
            .wrapping_neg();
        let share = (u32::from(from << 8) / u32::from(width)) as u16;
        let full = self.swimming(self.movement.max_speed, 2);
        self.movement.speed = (u32::from(share) * u32::from(full) >> 8) as u16;
        self.walk(
            self.movement.speed,
            self.player.angle.wrapping_sub(0x80) & 0x1FF,
        );
    }

    /// `strafe_right` (ACD.EXE+288B1): sideways to the right, by how far right the mouse is in the
    /// bottom right zone (Ctrl Right puts it at 316).
    fn strafe_right(&mut self) {
        let zone = &zones()[8];
        let width = zone.x1.wrapping_sub(zone.x0);
        let from = self.mouse.x.wrapping_sub(zone.x0);
        let share = (u32::from(from << 8) / u32::from(width)) as u16;
        let full = self.swimming(self.movement.max_speed, 2);
        self.movement.speed = (u32::from(share) * u32::from(full) >> 8) as u16;
        self.walk(
            self.movement.speed,
            self.player.angle.wrapping_add(0x80) & 0x1FF,
        );
    }

    /// `turn_left` (ACD.EXE+28900): by how far left the mouse is in the left zone.
    fn turn_left(&mut self) {
        self.turn_left_in(&zones()[3]);
    }

    /// `turn_left` from ACD.EXE+28911, by how far left the mouse is in `zone`; with a button held (a
    /// key holds it).
    fn turn_left_in(&mut self, zone: &Zone) {
        if self.movement.buttons & 1 == 0 {
            return;
        }
        let turn = self.turn_by(share_left(zone, self.mouse.x));
        if self.player.record.flags & 0x40 == 0 {
            self.player.angle = self.player.angle.wrapping_sub(turn);
        }
        self.player.angle &= 0x1FF;
        // DS:127C 0 and the tables built at the angle turned to (+28954).
        self.level.tables.due = false;
        let rows = self.level.table_rows(self.horizon);
        self.level.tables.build(
            self.flags.world,
            self.player.position.z,
            self.player.angle,
            self.level.wall_height,
            rows,
        );
    }

    /// `turn_right` (ACD.EXE+2895A): by how far right the mouse is in the right zone. The zone is 84
    /// wide and the key puts the mouse at 316, so a key turns by 17 where Left turns by 18.
    fn turn_right(&mut self) {
        self.turn_right_in(&zones()[5]);
    }

    /// `turn_right` from ACD.EXE+28969, by how far right the mouse is in `zone`.
    fn turn_right_in(&mut self, zone: &Zone) {
        if self.movement.buttons & 1 == 0 {
            return;
        }
        let turn = self.turn_by(share_right(zone, self.mouse.x));
        if self.player.record.flags & 0x40 == 0 {
            self.player.angle = self.player.angle.wrapping_add(turn);
        }
        self.player.angle &= 0x1FF;
        // DS:127C 0 and the tables built at the angle turned to (+28954).
        self.level.tables.due = false;
        let rows = self.level.table_rows(self.horizon);
        self.level.tables.build(
            self.flags.world,
            self.player.position.z,
            self.player.angle,
            self.level.wall_height,
            rows,
        );
    }

    /// The turners' angle: their share of `turn_speed`, halved in water but for Argonians.
    fn turn_by(&self, share: u16) -> u16 {
        turned(self.movement.turn_speed, self.flags.world2, self.player.record.race, share)
    }

    /// `walk` (ACD.EXE+28F80): `speed` (scaled by `walk_accel`, which rises while a button or key
    /// moves) along `angle`.
    fn walk(&mut self, speed: u16, angle: u16) {
        if self.player.record.flags & 0x40 != 0 {
            return;
        }
        if self.movement.jump == 0 {
            if self.movement.buttons & 1 != 0 {
                if self.movement.accel < 0x100 {
                    self.movement.accel += 0x20;
                }
            } else {
                self.movement.accel = self.movement.accel.saturating_sub(0x40);
            }
        }
        // The product's low word: MUL, then SHR AX, 8.
        let speed = (u32::from(speed) * u32::from(self.movement.accel)) as u16 >> 8;
        self.step_position(speed, angle);
    }

    /// `step_position` (ACD.EXE+0F8E1): x and y by twice the speed times the sine and cosine (the
    /// product's high word), then `collide` from the old position.
    fn step_position(&mut self, speed: u16, angle: u16) {
        let twice = speed.wrapping_add(speed) as i16;
        let along = |s: i16| ((i32::from(twice) * i32::from(s)) >> 16) as u16;
        let old = (self.player.position.x, self.player.position.y);
        let new = (
            old.0.wrapping_add(along(sine(angle))),
            old.1.wrapping_add(along(sine(angle + 128))),
        );
        // +0F478: `level_changed` 0 (a wall walked into may change the level again, setting it).
        self.level.changed = 0;
        self.stepped = Some(new);
        let collider = Collider {
            map: &*self.map,
            level: self.level,
            actor_cells: self.actor_cells,
            flags: self.flags,
            floor: &*self.floor_cells,
            z: std::cell::Cell::new(self.player.position.z),
            angle: self.player.angle,
            climbing: std::cell::Cell::new(None),
            climbed: std::cell::Cell::new(false),
            tables: std::cell::Cell::new(None),
            creature: false,
            cell: self.player.cell,
            exit: std::cell::Cell::new(None),
            leave_again: self.leave_returns(),
            leaves: std::cell::Cell::new(0),
            special: std::cell::Cell::new(0),
            door_met: std::cell::Cell::new(self.level.door_met),
            opened: std::cell::Cell::new(None),
        };
        let mut at = collider.collide(new, old);
        let door_met = collider.door_met.get();
        // +0F47B: `collide` clears DS:CB6A; a special wall faced sets it (+0F642).
        self.movement.special_wall = collider.special.get();
        // Walked into a dungeon's way out more than once: `collide` goes on after each world map, so the player stays
        // where it was until the last has closed.
        let leaves = collider.leaves.get();
        if leaves > 1 {
            self.leaves_after = Some((leaves - 1, at));
            at = old;
        }
        let (z, climbing, climbed, tables, exit) = (
            collider.z.get(),
            collider.climbing.get(),
            collider.climbed.get(),
            collider.tables.get(),
            collider.exit.get(),
        );
        self.level.door_met = door_met;
        // An exit wall: the start dungeon's leaving sets `world_flags` | 80h at once (DS:CD4E's task), its files
        // deleted after the pass's walk (`places::exit_wall`).
        if let Some(exit) = exit {
            if exit == crate::places::Exit::Leave && self.leave_task == crate::places::START_LEAVE {
                self.flags.world |= 0x80;
            }
            *self.exit = Some(exit);
        }
        if let Some(z) = tables {
            let rows = self.level.table_rows(self.horizon);
            self.level.tables.build(self.flags.world, z, self.player.angle, self.level.wall_height, rows);
        }
        (self.player.position.x, self.player.position.y) = at;
        self.player.position.z = z;
        match climbing {
            Some(true) => self.flags.world |= 0x200,
            Some(false) => self.flags.world &= !0x200,
            None => {}
        }
        if climbed {
            *self.fall_held = 6;
        }
    }
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}
