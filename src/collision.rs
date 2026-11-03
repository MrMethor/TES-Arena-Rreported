//! Collisions: `collide` (ACD.EXE+0F478) tries a move's new position, then sliding along x, then along y,
//! and keeps the first free one. `test_position` (ACD.EXE+0F60A) asks whether a creature stands in the
//! position's cell, then builds the 16 x 16 grid of the cell's sub-cells (8 units each,
//! `build_collision_grid` ACD.EXE+0FB3A): the 3 x 3 cells around it each stamp their shape, shifted 11
//! sub-cells toward it, so a wall keeps the player 40 units off. The position is free if its sub-cell
//! is empty.
//!
//! Ported for the player at standing height: walls, doors, flats, diagonal walls. Not yet: raised
//! blocks, the level's exit walls and the special walls (which change the level or act when faced),
//! and positions under the floor (pits, water).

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
    pub level: &'a Level,
    /// `actor_cells`: each actor's cell key, the enemies from 15.
    pub actor_cells: &'a [u16],
    pub flags: &'a Flags,
    /// The height the player is at (60 standing).
    pub z: i16,
    /// A creature moving (DS:E3A1 set, `+02566`): the shapes reach 13 sub-cells, no creature's cell is
    /// checked, and a hit cell just blocks.
    pub creature: bool,
}

impl Collider<'_> {
    /// `collide` (ACD.EXE+0F478): the first free of the new position, the new x with the old y and the
    /// old x with the new y; else the old position.
    pub fn collide(&self, new: (u16, u16), old: (u16, u16)) -> (u16, u16) {
        // test_position checks the creatures with AX and BX as the test before left them (a quirk): the
        // new position for the first candidate, then the grid's value and the sub-cell, which no
        // creature's cell matches; after a creature stopped one, AX | 1 and BX, the same cell again.
        let mut registers = new;
        for candidate in [new, (new.0, old.1), (old.0, new.1)] {
            if self.test(candidate, &mut registers) {
                return candidate;
            }
            if self.flags.world & 0x80 != 0 {
                break;
            }
        }
        old
    }

    /// `test_position` (ACD.EXE+0F60A): whether (x, y) is free.
    fn test(&self, (x, y): (u16, u16), registers: &mut (u16, u16)) -> bool {
        if self.creature {
            let sub = (y & 0x7F) >> 3 << 4 | (x & 0x7F) >> 3;
            let value = self.grid(x, y)[usize::from(sub)];
            if value == 0xB0 && self.flags.world2 & 2 != 0 {
                unported("a creature opening a door (ACD.EXE+0F6F3)");
            }
            return value == 0;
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
            return false;
        }
        // position_sub_cell (ACD.EXE+0F697).
        let sub = (y & 0x7F) >> 3 << 4 | (x & 0x7F) >> 3;
        let value = self.grid(x, y)[usize::from(sub)];
        *registers = (u16::from(value), sub);
        if value == 0 {
            return true;
        }
        if self.z < 0x3C {
            unported("a position under the floor (ACD.EXE+0F649)");
            return false;
        }
        if value & 0x80 == 0 {
            // wall_hit (ACD.EXE+0F76F).
            if self.level.exit_walls.contains(&value) {
                unported("an exit wall, which changes the level (ACD.EXE+0F778)");
            } else if self.level.special_walls.contains(&value) {
                unported("a special wall (ACD.EXE+0F8BD, ACD.EXE+0F913)");
            }
        }
        false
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
        for n in neighbours.chunks_exact(3) {
            let offset = at.wrapping_add(n[2] as u16);
            let cell = match self.map.get(usize::from(offset >> 1)) {
                Some(&cell) => cell,
                None => {
                    unported("a cell past the map, in its segment");
                    0
                }
            };
            if let Some((stamp, shape)) = self.cell_shape(cell) {
                stamp_shape(&mut grid, shape, n[0], n[1], stamp);
            }
        }
        grid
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
            unported("a raised block (ACD.EXE+0FBB3)");
            return None;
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
