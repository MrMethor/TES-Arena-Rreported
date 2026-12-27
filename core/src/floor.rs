//! The floor under the player (ACD.EXE+0F9C4, `move_player`'s after `input_frame`): the height the place wants
//! (`floor_target`): the wall's top it stands on, the ground (3Ch), a chasm's depth, water's, and how a player falls to
//! it (`fall_speed`, doubling every other pass; `world_flags` 800h as it falls, which stops `input_frame`; a fall below
//! the ground nudging it into its cell's middle) or rises at once. In water (`world_flags2` 10h) the view bobs
//! (`swim_phase`, DS:E824's shift and DS:E844's height).

use serde::{Deserialize, Serialize};

use crate::Arena;

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The heights: the ground; a dry chasm's bottom; water's, in a dungeon, on a boat, outdoors, in the wilderness.
const GROUND: i16 = 0x3C;
const CHASM: i16 = -80;
const WATER: i16 = -25;
const WATER_BOAT: i16 = -10;
const WATER_OUTDOORS: i16 = -50;
const WATER_WILD_BOAT: i16 = -1;
/// A floor cell past `floor_limit`, as an offset in the page frame: a dry chasm's.
const FRAME: u16 = 0xE000;
const DRY: u16 = 0x0C00;
/// A fall's first speed.
const FIRST_SPEED: u16 = 4;
/// How the view bobs in water, 16 phases of words: its shift and its height.
const SWIM_SHIFT: u32 = DS + 0xE824;
const SWIM_HEIGHT: u32 = DS + 0xE844;

/// `floor_target`, `fall_speed`, `swim_phase`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FloorStep {
    pub target: i16,
    pub speed: u16,
    pub swim: u16,
    /// `levitate_phase`: Levitate's bob's place (`Walker::levitating`).
    #[serde(default)]
    pub levitate: u16,
}

/// `+0FB21`: a place's part in its cell, kept 10h from its edges, or the middle from 32h to 4Eh.
fn nudged(at: u16) -> u16 {
    let part = at & 0x7F;
    let part = if part < 0x32 {
        part + 0x10
    } else if part > 0x4E {
        part - 0x10
    } else {
        0x40
    };
    (at & 0xFF80).wrapping_add(part)
}

impl Arena {
    /// `+0F9C4`.
    pub(crate) fn floor_step(&mut self) {
        self.flags.world2 &= !0x10;
        self.flags.world &= !0x800;
        self.shake.shift = 0;
        let p = &self.player.position;
        let (x, z, y) = (p.x, p.z, p.y);
        let at = usize::from(y >> 7) << 7 | usize::from(x >> 7);
        let cell = self
            .map
            .as_deref()
            .and_then(|m| m.get(at)) .copied() .unwrap_or_else(|| {
 crate::unported("the floor's step past the map: the original reads on in its segment (ACD.EXE+0F5A4)");
 0
 });
        let mut water = false;
        // +0F748: a flat's word (8xxxh) leaves floor_target as the last pass set it (quirk
        // `flat_cell_keeps_floor_target`; fixed, the floor's height as for an empty cell).
        let flat = cell & 0x8000 != 0 && (cell >> 8) as u8 != cell as u8;
        let platform = cell != 0 && !(flat && !rrc_runtime::keeps("flat_cell_keeps_floor_target"));
        if z >= GROUND && platform {
            if (cell >> 8) as u8 == cell as u8 {
                self.floor_state.target = GROUND;
            } else {
                self.platform_top(cell, z);
            }
        } else {
            let floor = self
                .floor
                .as_deref()
                .and_then(|f| f.get(at)) .copied() .unwrap_or_else(|| {
 crate::unported("the floor's step past the floor's layer: the original reads on in its segment (ACD.EXE+0F5A4)");
 0
 });
            if floor < self.level.floor_limit || (self.flags.world2 & 1 != 0 && z <= 0x3E) {
                self.floor_state.target = GROUND;
            } else if floor.wrapping_sub(FRAME) == DRY {
                self.floor_state.target = CHASM;
            } else {
                water = true;
                let boat = self.flags.world2 & 0x4000 != 0;
                self.floor_state.target = if self.flags.world & 4 == 0 {
                    if boat { WATER_BOAT } else { WATER }
                } else if self.flags.world2 & 0x200 == 0 {
                    WATER_OUTDOORS
                } else if boat {
                    WATER_WILD_BOAT
                } else {
                    WATER_BOAT
                };
            }
        }
        let target = self.floor_state.target;
        if target >= z {
            self.floor_reached(target, z, water);
            return;
        }
        // Falling, unless the player is held up (`world_flags` 200h, jumping; DS:E39F; `world_flags2` 8000h, moved).
        if self.flags.world & 0x200 != 0 || self.flags.world2 & 0x8000 != 0 || self.fall_held != 0 {
            return;
        }
        self.flags.world |= 0x800;
        let fallen = z.wrapping_sub(self.floor_state.speed as i16);
        if target >= fallen {
            self.floor_reached(target, z, water);
            return;
        }
        if self.clock.frames & 1 != 0 {
            self.floor_state.speed <<= 1;
        }
        if z == fallen {
            return;
        }
        self.player.position.z = fallen;
        if fallen < GROUND {
            self.player.position.x = nudged(x);
            self.player.position.y = nudged(y);
        }
        // +0FAD6: the tables built at the height fallen to.
        let rows = self.level.table_rows(self.steps.bob);
        self.level.tables.build(self.flags.world, fallen, self.player.angle, self.level.wall_height, rows);
    }

    /// `+0F73B`: a platform's top under the player as the height it wants: unless it's over the player, or (but in the
    /// wilderness) above the walls' height.
    fn platform_top(&mut self, cell: u16, z: i16) {
        if cell & 0x8000 != 0 {
            return;
        }
        let (bottom, top) = self.platform((cell >> 8) as u8);
        if bottom as i16 > z {
            return;
        }
        let top = top.wrapping_add(GROUND as u16);
        if self.flags.world2 & 0x200 == 0 && top > self.level.wall_height {
            return;
        }
        self.floor_state.target = top as i16;
    }

    /// `+0FADA`: at the height it wants, the tables built there (+0FAE7: levitating's bob is undone so, before
    /// `input_frame` builds them); in water, the view's bob, the next phase every other pass.
    fn floor_reached(&mut self, target: i16, z: i16, water: bool) {
        if z != target {
            self.player.position.z = target;
            let rows = self.level.table_rows(self.steps.bob);
            self.level.tables.build(self.flags.world, target, self.player.angle, self.level.wall_height, rows);
            self.floor_state.speed = FIRST_SPEED;
        }
        if !water {
            return;
        }
        self.flags.world2 |= 0x10;
        let phase = self.floor_state.swim;
        if self.clock.frames & 1 != 0 {
            self.floor_state.swim = (phase + 1) & 0x0F;
        }
        let program = rrc_runtime::original::program();
        let at = 2 * u32::from(phase);
        self.shake.shift = program.i16s(SWIM_SHIFT + at, 1)[0];
        self.steps.bob = self
            .steps
            .bob
            .wrapping_add(program.u16s(SWIM_HEIGHT + at, 1)[0]);
    }
}
