//! The Elder Scrolls: Arena (`ACD.EXE`, the CD version), ported: its first dungeon's gameplay as a
//! simulation that `rrc compare` checks against the original tick by tick (Rrecreate's DESIGN.md §6, §7).
//!
//! A tick ends where `world_loop`'s wait for the timer is over (ACD.EXE+0A446); its inputs are the timer
//! count, the key states and queue, and the mouse (`knowledge/ticks.toml`). The state is what
//! `mapping.toml` maps; `notes/state.md` says what each part is and how it was found.
//!
//! A pass runs, from the sync point: the creatures (`update_actors`, not ported yet), the 3D view, the
//! player's movement (`move_player`, `movement.rs`), the command keys, then the wait for the timer
//! (`rrc pass cell --tick 404` lists it). The port starts from a transplant of the original's state.

mod attack;
mod calendar;
mod collision;
mod combat;
mod movement;
mod random;

use rrc_runtime::{Simulation, Tick};
use serde::{Deserialize, Serialize};

use calendar::{Calendar, Clock};
use combat::{Fighter, Weapon};
use movement::{Mouse, Movement, Walker, view_position};
use random::Random;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Arena {
    player: Player,
    /// The 15 NPCs and 8 enemies (`actors`).
    actors: Vec<Actor>,
    /// `hit_effects`: a hit's blood, one per actor.
    hit_effects: Vec<Actor>,
    /// `actor_cells`: each actor's cell key ((x >> 7) * 2 + (y >> 7) * 256), 0xFFFF for none.
    actor_cells: Vec<u16>,
    /// The enemies' records (`creature_data_segment`'s), when a level has them.
    creatures: Option<Vec<Creature>>,
    /// The level's 128 x 128 cells, by row (y) then column (x).
    map: Option<Vec<u16>>,
    random: Random,
    clock: Clock,
    counts: Counts,
    flags: Flags,
    movement: Movement,
    weapon: Weapon,
    mouse: Mouse,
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
    /// `player_record` (DS:01A4): the player as the creatures are; its race 7 the Argonians, its flags
    /// 0x40 no walking or turning.
    record: Creature,
    /// `player_flags`.
    flags: u16,
    /// `player_cell`: the player's cell as an offset in the map's segment.
    cell: u16,
    /// `week_bonus`: added to the chance to hit an NPC; cleared each week.
    week_bonus: u16,
    /// `player_state`: 0x20, no fatigue.
    state: u16,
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
    look: u8,
    /// 0x4000: not in use.
    flags: u16,
    /// Its record's offset in the creature data.
    data: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Creature {
    seed: u32,
    race: u8,
    class: u8,
    level: u8,
    attributes: [u8; 8],
    base_attributes: [u8; 8],
    damage_bonus: i16,
    defence: i16,
    to_hit: i16,
    fight_bonus: i16,
    hp: u16,
    max_hp: u16,
    stamina: u16,
    items: Vec<Item>,
    experience: u32,
    /// 0x40: no walking or turning (the player); 0x1000: a monster.
    flags: u16,
    flags2: u16,
}

/// An inventory slot: flags 0x40 in use, 0x80 equipped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    kind: u8,
    low: u8,
    high: u8,
    condition: u16,
    flags: u8,
    material: u8,
}

/// update_actors' counts of the actors in use (DS:0FF7 to 0FFB).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    /// NPC actors in use.
    pub npcs: u16,
    /// Enemy actors in use.
    pub enemies_in_use: u16,
    /// Enemy actors in use, alive and not gone.
    pub enemies: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Level {
    header: Vec<u8>,
    file_name: Vec<u8>,
    /// `flat_base`: the level's flats start at this record of `flats`.
    flat_base: u16,
    /// `flat_records`: 5 bytes a flat; +3 bit 0, solid.
    flats: Vec<u8>,
    /// `gone_state`: an actor whose state is this plus `flat_base` is gone.
    gone_state: u8,
    /// `peaceful`: nonzero, no fatigue and no creatures acting.
    peaceful: u8,
    /// `location_kind`: 2 in the start dungeon.
    location_kind: u8,
    /// `view_rect`: the 3D view's x0, y0, x1, y1 (the drawing clip while move_player runs).
    view_rect: Vec<u16>,
    /// Walls that change the level, and walls that act when faced.
    exit_walls: Vec<u8>,
    special_walls: Vec<u8>,
}

impl Simulation for Arena {
    /// The port starts from a transplant of the original (the dungeon's state at a tick).
    fn start() -> Arena {
        Arena::default()
    }

    /// world_loop (ACD.EXE+0A26F): one pass, from the sync point (ACD.EXE+0A446) to the next.
    fn step(&mut self, tick: &Tick) {
        self.clock.frames = self.clock.frames.wrapping_add(1);
        // update_actors' counts (ACD.EXE+01854: its two loops, before any actor acts).
        let gone = (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8;
        let in_use = |a: &&Actor| a.flags & 0x4000 == 0;
        self.counts = Counts {
            npcs: self.actors.iter().take(15).filter(in_use).count() as u16,
            enemies_in_use: self.actors.iter().skip(15).filter(in_use).count() as u16,
            enemies: self
                .actors
                .iter()
                .skip(15)
                .filter(in_use)
                .filter(|a| a.state != 0xC5 && a.state != gone)
                .count() as u16,
        };
        // update_actors and the 3D view: not ported, but for the player's cell the view finds
        // (ACD.EXE+0C923), from the view's position as the last pass left it.
        let (x, y) = view_position(&self.player);
        self.player.cell = (y >> 7 << 8) | (x >> 7 << 1);
        // move_player (ACD.EXE+0F57C), on a copy of the position that world_loop copies back.
        self.flags.world &= !0x2000;
        let mut walker = Walker {
            movement: &mut self.movement,
            weapon: &mut self.weapon,
            mouse: &mut self.mouse,
            player: &mut self.player,
            flags: &mut self.flags,
            map: self.map.as_deref().unwrap_or(&[]),
            level: &self.level,
            actor_cells: &self.actor_cells,
        };
        walker.input_frame(tick);
        // The command keys (ACD.EXE+0481E, through ACD.EXE+0A8EF).
        walker.slow_down();
        // The weapon (ACD.EXE+038CE), after the slowing in the command keys.
        Fighter {
            weapon: &mut self.weapon,
            movement: &mut self.movement,
            player: &mut self.player,
            flags: &self.flags,
            actors: &mut self.actors,
            level: &self.level,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            hit_effects: &mut self.hit_effects,
            random: &mut self.random,
        }
        .weapon(tick);
        // The game's minute (ACD.EXE+04BB9), later in the command keys.
        Calendar {
            clock: &mut self.clock,
            player: &mut self.player,
            flags: &self.flags,
            level: &self.level,
            counts: &self.counts,
            actors: &self.actors,
            creatures: self.creatures.as_deref().unwrap_or(&[]),
        }
        .minute_due(tick);
        // The loop's top keeps the timer count; its wait ends when the count passes it, and a second
        // time (a count later) unless world_flags2 & 0x400.
        let timer = tick.inputs.u16("timer_count");
        self.clock.pass_start = if self.flags.world2 & 0x400 == 0 {
            timer.wrapping_add(1)
        } else {
            timer
        };
    }
}

fn main() -> std::process::ExitCode {
    rrc_runtime::main::<Arena>()
}
