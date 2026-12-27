//! Collisions: `collide` (ACD.EXE+0F478) tries a move's new position, then sliding along x, then along y,
//! and keeps the first free one. `test_position` (ACD.EXE+0F60A) asks whether a creature stands in the
//! position's cell, then builds the 16 x 16 grid of the cell's sub-cells (8 units each,
//! `build_collision_grid` ACD.EXE+0FB3A): the 3 x 3 cells around it each stamp their shape, shifted 11
//! sub-cells toward it, so a wall keeps the player 40 units off. The position is free if its sub-cell
//! is empty.
//!
//! Ported for the player and the creatures: walls, doors, flats, diagonal walls, raised blocks, the level's
//! exit walls (which change the level when faced), the special walls (whose index a faced one leaves in DS:CB6A
//! for move_player's hook) and positions under the floor (pits, water).

use rrc_runtime::original::program;

use crate::{Flags, Level};

/// `collision_neighbours`: (columns, rows, map offset) for the 3 x 3 cells; the creatures' (shifted
/// by 13) follow at +0x36.
const NEIGHBOURS: u32 = 0x4A1B8;
/// `collision_shapes`: four 16 x 16 shapes, full, a flat's diamond, and the two diagonals.
const SHAPES: u32 = 0x49DA2;
const FULL: u8 = 0;
const DIAMOND: u8 = 1;
const DIAGONAL: u8 = 2;
const OTHER_DIAGONAL: u8 = 3;

/// What `collide` sees.
pub struct Collider<'a> {
    /// The level's cells, by row (y) then column (x).
    pub map: &'a [u16],
    /// Its floor's: below the ground the player's grid is of these (+0F6BD).
    pub floor: &'a [u16],
    pub level: &'a Level,
    /// `actor_cells`: each actor's cell key, the enemies from 15.
    pub actor_cells: &'a [u16],
    pub flags: &'a Flags,
    /// The height the player is at (60 standing): a climb out of a chasm raises it (`+0F955`).
    pub z: std::cell::Cell<i16>,
    /// The player's angle (DS:C3DA), for a climb.
    pub angle: u16,
    /// What a test did to `world_flags`' 200h (climbing), and whether a climb reached the ground (`fall_held` 6).
    pub climbing: std::cell::Cell<Option<bool>>,
    pub climbed: std::cell::Cell<bool>,
    /// A climb built the planes' tables at the height it raised the player to (+0F9A5), before putting it at 60.
    pub tables: std::cell::Cell<Option<i16>>,
    /// A creature moving (DS:E3A1 set, `+02566`): the shapes reach 13 sub-cells, no creature's cell is
    /// checked, and a hit cell just blocks.
    pub creature: bool,
    /// `player_cell`, for an exit wall faced (`+0FDAA`).
    pub cell: u16,
    /// An exit wall walked into and faced (`wall_hit`, +0F778): what it does is the caller's.
    pub exit: std::cell::Cell<Option<crate::places::Exit>>,
    /// Whether the way out's `wall_hit` returns (a dungeon's: its world map), so the candidates after it are tested
    /// as the original's `collide` does (it stops on `world_flags` & 80h alone), and how many walked into it.
    pub leave_again: bool,
    pub leaves: std::cell::Cell<u8>,
    /// DS:CB6A: a special wall walked into and faced (+0F642), its place in `special_walls` plus 1; 0 from `collide`'s
    /// start (+0F47B). A creature's never sets it (DS:E3A1 returns before `wall_hit`).
    pub special: std::cell::Cell<u16>,
    /// DS:E8C2 (`Level::door_met`): the map offset of the last door cell a grid met, open or shut (`+0FC48`).
    pub door_met: std::cell::Cell<u16>,
    /// The door a creature opened walking into a shut door's stamp (`+0F6F3`): opening it and its sound are the
    /// caller's.
    pub opened: std::cell::Cell<Option<u16>>,
}

/// What `test_position` answers: free, not, or (its carry) not and no more tests.
enum Test {
    Free,
    Blocked,
    Stopped,
}

/// `+0F913`: the player's angle within 10h of a quarter (0, 80h, 100h, 180h, 200h): CF clear below 10h, from 70h to
/// 90h, F0h to 110h, 170h to 190h, and from 1F0h.
fn faces_square(angle: u16) -> bool {
    let off = angle.wrapping_add(0x10) & 0x7F;
    angle < 0x10 || angle >= 0x1F0 || off < 0x20
}

/// DS:E8C0: how high a step up the player takes.
const STEP_UP: i16 = 0x30;

impl Collider<'_> {
    /// `+0FDAA`: the cell ahead (by the player's angle's quarter, DS:E384's steps) has the wall `value` (its low
    /// byte).
    fn faces(&self, value: u8) -> bool {
        let quarter = (self.angle.wrapping_add(0x40) & 0x1FF) >> 7;
        let step = program().u16s(0x3BA00 + 0xE384 + 2 * u32::from(quarter), 1)[0];
        let at = self.cell.wrapping_add(step);
        self.map.get(usize::from(at >> 1)).is_some_and(|&w| w as u8 == value)
    }

    /// `+0FCB9`: a raised block's bottom and top, as `Arena::platform`.
    fn block(&self, high: u8) -> (u16, u16) {
        crate::missiles::platform(&self.level.box_heights, self.flags, high)
    }

    /// `collide` (ACD.EXE+0F478): the first free of the new position, the new x with the old y and the
    /// old x with the new y; else the old position.
    pub fn collide(&self, new: (u16, u16), old: (u16, u16)) -> (u16, u16) {
        // test_position checks the creatures with AX and BX as the test before left them (quirk
        // `collision_stale_registers`): the
        // new position for the first candidate, then the grid's value and the sub-cell, which no
        // creature's cell matches; after a creature stopped one, AX | 1 and BX, the same cell again.
        let mut registers = new;
        for candidate in [new, (new.0, old.1), (old.0, new.1)] {
            if !rrc_runtime::keeps("collision_stale_registers") {
                registers = candidate;
            }
            match self.test(candidate, old, &mut registers) {
                Test::Free => return candidate,
                Test::Stopped => return old,
                Test::Blocked => {}
            }
            let left = self.exit.get() == Some(crate::places::Exit::Leave) && !self.leave_again;
            if self.flags.world & 0x80 != 0 || left {
                break;
            }
        }
        old
    }

    /// `test_position` (ACD.EXE+0F60A): whether (x, y) is free.
    fn test(&self, (x, y): (u16, u16), old: (u16, u16), registers: &mut (u16, u16)) -> Test {
        if self.creature {
            let sub = (y & 0x7F) >> 3 << 4 | (x & 0x7F) >> 3;
            let value = self.grid(x, y)[usize::from(sub)];
            // +0F6E0: a shut door's stamp, with `world_flags2` 2: the creature opens the door at DS:E8C2, the last
            // door the grid met (quirk `creature_opens_last_door`), unless `+28D0B` finds its lock (with `locks_held`,
            // a creature's, a locked door stays shut), and goes on.
            if value == 0xB0 && self.flags.world2 & 2 != 0 {
                let door = if rrc_runtime::keeps("creature_opens_last_door") {
                    Some(self.door_met.get())
                } else {
                    self.door_stamped(x, y, sub)
                };
                if let Some(door) = door.filter(|&d| !self.locked(d)) {
                    self.opened.set(Some(door));
                    return Test::Free;
                }
            }
            return if value == 0 {
                Test::Free
            } else {
                Test::Blocked
            };
        }
        // creature_in_cell (ACD.EXE+04009), through the far pointer at DS:CD6A.
        let (ax, bx) = *registers;
        let key = u16::from(((ax >> 7) as u8).wrapping_add((ax >> 7) as u8))
            | u16::from((bx >> 7) as u8) << 8;
        if self
            .actor_cells
            .iter()
            .skip(15)
            .take(8)
            .any(|&cell| cell == key)
        {
            registers.0 |= 1;
            return Test::Blocked;
        }
        // position_sub_cell (ACD.EXE+0F697).
        let sub = (y & 0x7F) >> 3 << 4 | (x & 0x7F) >> 3;
        let value = self.grid(x, y)[usize::from(sub)];
        *registers = (u16::from(value), sub);
        if value == 0 {
            return Test::Free;
        }
        // +0F649, from every way to it: not climbing, and below the ground a climb.
        if self.z.get() < 0x3C {
            self.climbing.set(Some(false));
            return self.climb((x, y), old);
        }
        if value & 0x80 != 0 {
            self.climbing.set(Some(false));
        }
        if value & 0x80 == 0 {
            // wall_hit returns 0 for an exit wall and a plain one, so test_position goes on at +0F649 (not climbing);
            // a special wall's place plus 1 (+0F8BD), so it doesn't: faced (+0F913), DS:CB6A takes it.
            if let Some(index) = self.level.special_walls.iter().position(|&w| w == value) {
                if !self.exit_wall(value) {
                    if faces_square(self.angle) {
                        self.special.set(index as u16 + 1);
                    }
                    return Test::Blocked;
                }
            }
            self.climbing.set(Some(false));
            // wall_hit (ACD.EXE+0F76F): LEVELUP, then LEVELDOWN (not with `world_flags2` & 100h), each faced and with
            // no level changed just before (DS:E39E).
            let exits = &self.level.exit_walls;
            if exits.first() == Some(&value) {
                if self.faces(value) && self.level.changed == 0 {
                    let up = if (self.level.number.wrapping_sub(1) as i8) < 0 {
                        crate::places::Exit::Leave
                    } else {
                        crate::places::Exit::Up
                    };
                    if up == crate::places::Exit::Leave {
                        self.leaves.set(self.leaves.get().wrapping_add(1));
                    }
                    self.exit.set(Some(up));
                }
            } else if exits.get(1) == Some(&value) {
                if self.faces(value) && self.level.changed == 0 && self.flags.world2 & 0x100 == 0 {
                    self.exit.set(Some(crate::places::Exit::Down));
                }
            }
        }
        Test::Blocked
    }

    /// Whether `wall_hit` takes `value` as an exit wall (LEVELUP, LEVELDOWN: DS:C932, C933) before the special walls.
    fn exit_wall(&self, value: u8) -> bool {
        self.level.exit_walls.iter().take(2).any(|&w| w == value)
    }

    /// `+0F655` and `+0F955`: blocked below the ground: by the way it moves most (y, x) and the player's angle, facing
    /// along it (within 10h, the other way round moving back), and with the place free at the ground: up by 6 (18 more
    /// for `world_flags` & 1); at the ground (a pass's `fall_held` 6: free only if exactly there), else climbing on.
    fn climb(&self, (x, y): (u16, u16), (old_x, old_y): (u16, u16)) -> Test {
        let (dx, dy) = (x.wrapping_sub(old_x) as i16, y.wrapping_sub(old_y) as i16);
        let (back, angle) = if dx.unsigned_abs() < dy.unsigned_abs() {
            (dy < 0, self.angle)
        } else {
            (dx < 0, self.angle.wrapping_sub(0x80) & 0x1FF)
        };
        let angle = if back {
            angle.wrapping_sub(0x100) & 0x1FF
        } else {
            angle
        };
        if angle >= 0x10 && angle < 0x1F0 {
            return Test::Blocked;
        }
        let z = self.z.get();
        self.z.set(0x3C);
        let sub = (y & 0x7F) >> 3 << 4 | (x & 0x7F) >> 3;
        let value = self.grid(x, y)[usize::from(sub)];
        self.z.set(z);
        if value != 0 || self.flags.world2 & 0x4000 != 0 {
            return Test::Blocked;
        }
        let mut up = z.wrapping_add(6);
        if self.flags.world & 1 != 0 {
            up = up.wrapping_add(0x12);
        }
        // +0F99D: the tables built at the raised height.
        if up > 0 {
            self.tables.set(Some(up));
        }
        if up < 0x3C {
            self.z.set(up);
            self.climbing.set(Some(true));
            return Test::Stopped;
        }
        self.z.set(0x3C);
        self.climbed.set(true);
        if up == 0x3C {
            Test::Free
        } else {
            Test::Blocked
        }
    }

    /// `build_collision_grid` (ACD.EXE+0FB3A): the position's cell's 16 x 16 sub-cells with the shapes
    /// of the 3 x 3 cells around it stamped in.
    fn grid(&self, x: u16, y: u16) -> [u8; 256] {
        let mut grid = [0u8; 256];
        // The cell's offset in the map's segment: a row is 128 words.
        let at = (y >> 7 << 8).wrapping_add(x >> 7 << 1);
        let table = if self.creature {
            NEIGHBOURS + 0x36
        } else {
            NEIGHBOURS
        };
        let neighbours = program().i16s(table, 27);
        // Below the ground (+0FB88), each neighbour floor that isn't water or a chasm a wall, its stamp +0FB5B's count.
        if !self.creature && self.z.get() < 0x3C {
            for (i, n) in neighbours.chunks_exact(3).enumerate() {
                let offset = at.wrapping_add(n[2] as u16);
                let cell = self
                    .floor
                    .get(usize::from(offset >> 1)) .copied() .unwrap_or_else(|| {
 crate::unported("a cell past the floor's layer: the original reads on in its segment (ACD.EXE+0FB81)");
 0
 });
                if cell < self.level.floor_limit {
                    stamp_shape(&mut grid, FULL, n[0], n[1], 9 - i as u8);
                }
            }
            return grid;
        }
        for n in neighbours.chunks_exact(3) {
            let offset = at.wrapping_add(n[2] as u16);
            let cell = match self.map.get(usize::from(offset >> 1)) {
                Some(&cell) => cell,
                None => {
                    unported("a cell past the map, in its segment");
                    0
                }
            };
            if cell >> 12 == 0xB {
                self.door_met.set(offset);
            }
            if let Some((stamp, shape)) = self.cell_shape(cell) {
                stamp_shape(&mut grid, shape, n[0], n[1], stamp);
            }
        }
        grid
    }

    /// The cell whose stamp is the last in a creature's grid's sub-cell `sub`, if a door's: the door it walks into.
    fn door_stamped(&self, x: u16, y: u16, sub: u16) -> Option<u16> {
        let at = (y >> 7 << 8).wrapping_add(x >> 7 << 1);
        let (row, column) = ((sub >> 4) as i16, (sub & 15) as i16);
        let mut last = None;
        for n in program().i16s(NEIGHBOURS + 0x36, 27).chunks_exact(3) {
            let offset = at.wrapping_add(n[2] as u16);
            let Some(&cell) = self.map.get(usize::from(offset >> 1)) else {
                continue;
            };
            let Some((_, shape)) = self.cell_shape(cell) else {
                continue;
            };
            let (r, c) = (row - n[1], column - n[0]);
            let shape = program().bytes(SHAPES + 256 * u32::from(shape), 256);
            if (0..16).contains(&r) && (0..16).contains(&c) && shape[(r * 16 + c) as usize] != 0 {
                last = Some((offset, cell));
            }
        }
        last.filter(|&(_, cell)| cell >> 12 == 0xB).map(|(offset, _)| offset)
    }

    /// ACD.EXE+28D0B for a creature (`locks_held` set): the level has a lock on the door at the map offset `door`.
    fn locked(&self, door: u16) -> bool {
        let (x, y) = ((door as u8) >> 1, (door >> 8) as u8);
        self.level.locks.chunks_exact(3).take(usize::from(self.level.lock_count)).any(|l| l[0] == x && l[1] == y)
    }

    /// `cell_shape` (ACD.EXE+0FB81), for the player at standing height: what a cell stamps, and its
    /// shape; none for a cell nothing stops at.
    fn cell_shape(&self, cell: u16) -> Option<(u8, u8)> {
        let [low, high] = cell.to_le_bytes();
        if cell == 0 {
            return None;
        }
        if cell & 0x8000 == 0 {
            if high == low || (self.flags.world2 & 0x400 != 0 && self.creature) {
                return Some((low, FULL));
            }
            // +0FBB3: a raised block: nothing while it's over the player, or a step low enough (DS:E8C0, 30h) to go
            // up onto (but above the walls' height, outside the wilderness).
            let (bottom, top) = self.block(high);
            if bottom as i16 > self.z.get() {
                return None;
            }
            let wild = self.flags.world2 & 0x200 != 0;
            let top = if wild { top } else { top.wrapping_add(0x3C) };
            if !wild && top >= self.level.wall_height {
                return Some((top as u8, FULL));
            }
            let rise = top.wrapping_sub(self.z.get() as u16);
            return ((rise as i16) > STEP_UP).then_some((rise as u8, FULL));
        }
        match cell >> 12 {
            0x8 => {
                // A flat: solid as its record says.
                if cell & 0x200 != 0 {
                    return None;
                }
                let record = usize::from(low) + usize::from(self.level.flat_base);
                let solid = self
                    .level
                    .flats
                    .get(record * 5 + 3)
                    .is_some_and(|f| f & 1 != 0);
                solid.then_some(((0x80 | low).wrapping_add(1), DIAMOND))
            }
            0xD => Some((
                0x80 | low,
                if cell & 0x100 != 0 {
                    OTHER_DIAGONAL
                } else {
                    DIAGONAL
                },
            )),
            0xA => (cell & 0x100 != 0).then_some((low, FULL)),
            0x9 => (cell & 0x100 == 0).then_some((low, FULL)),
            // A door, solid while closed (its state is in bits 8-11).
            0xB => (cell & 0xF00 == 0).then_some((0xB0, FULL)),
            _ => None,
        }
    }
}

/// `stamp_shape` (ACD.EXE+0FC5B): `shape`'s nonzero sub-cells into `grid` as `stamp`, shifted by
/// `columns` and `rows`.
fn stamp_shape(grid: &mut [u8; 256], shape: u8, columns: i16, rows: i16, stamp: u8) {
    let shape = program().bytes(SHAPES + 256 * u32::from(shape), 256);
    for row in 0..16 {
        let to = (rows + row) * 16;
        if !(0..256).contains(&to) {
            continue;
        }
        let (to, from, count) = match columns {
            0 => (to, 0, 16),
            c if c > 0 => (to + c, 0, 16 - c),
            c => (to, -c, 16 + c),
        };
        for k in 0..count {
            if shape[(row * 16 + from + k) as usize] != 0 {
                grid[(to + k) as usize] = stamp;
            }
        }
    }
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}
