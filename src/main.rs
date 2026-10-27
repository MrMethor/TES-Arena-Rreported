//! The Elder Scrolls: Arena (`ACD.EXE`, the CD version), ported: its first dungeon's gameplay as a
//! simulation that `rrc compare` checks against the original tick by tick (Rrecreate's DESIGN.md §6, §7).
//!
//! A tick ends where `world_loop`'s wait for the timer is over (ACD.EXE+0A446); its inputs are the timer
//! count, the key states and queue, and the mouse (`knowledge/ticks.toml`). The state is what
//! `mapping.toml` maps; `notes/state.md` says what each part is and how it was found.
//!
//! So far the port only holds the state: it starts from a transplant and its step changes nothing, so
//! the comparison lists what a pass of the original changes (Rrecreate's M4, step 1).

mod random;

use rrc_runtime::{Simulation, Tick};
use serde::{Deserialize, Serialize};

use random::Random;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Arena {
    player: Player,
    /// The 15 NPCs and 8 enemies (`actors`).
    actors: Vec<Actor>,
    /// The enemies' records (`creature_data_segment`'s), when a level has them.
    creatures: Option<Vec<Creature>>,
    /// The level's 128 x 128 cells, by row (y) then column (x).
    map: Option<Vec<u16>>,
    random: Random,
    clock: Clock,
    flags: Flags,
    level: Level,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Flags {
    /// world_flags: 0x80 leaves the world loop.
    world: u16,
    /// world_flags2: 0x400, one wait for the timer a pass instead of two.
    world2: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Player {
    position: Position,
    /// 0..511: 0 south, 128 west, 256 north, 384 east.
    angle: u16,
}

/// 128 units a cell; x grows west, y south; z is the height (60 standing).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Position {
    x: u16,
    z: i16,
    y: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Actor {
    x: u16,
    z: i16,
    y: u16,
    /// 0xC5: dead.
    state: u8,
    frame: u8,
    /// 0x4000: not in use.
    flags: u16,
    /// Its record's offset in the creature data.
    data: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Creature {
    seed: u32,
    race: u8,
    class: u8,
    level: u8,
    attributes: [u8; 8],
    base_attributes: [u8; 8],
    hp: u16,
    max_hp: u16,
    stamina: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Clock {
    /// The timer count when the pass began (and one more when it waits twice).
    pass_start: u16,
    /// Passes of the world loop.
    frames: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Level {
    header: Vec<u8>,
    file_name: Vec<u8>,
}

impl Simulation for Arena {
    /// The port starts from a transplant of the original (the dungeon's state at a tick).
    fn start() -> Arena {
        Arena::default()
    }

    /// world_loop (ACD.EXE+0A26F): one pass. Ported so far: its clock.
    fn step(&mut self, tick: &Tick) {
        // The loop's top keeps the timer count; its wait ends when the count passes it, and a second
        // time (a count later) unless world_flags2 & 0x400.
        let timer = tick.inputs.u16("timer_count");
        self.clock.pass_start = if self.flags.world2 & 0x400 == 0 { timer.wrapping_add(1) } else { timer };
        self.clock.frames = self.clock.frames.wrapping_add(1);
    }
}

fn main() -> std::process::ExitCode {
    rrc_runtime::main::<Arena>()
}
