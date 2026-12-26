//! The creatures: `update_actors` (ACD.EXE+01854), first in a pass. Each actor in use acts
//! (`update_actor` ACD.EXE+01D3C): a monster that sees the player turns to the view's position and comes
//! (`move_actor` ACD.EXE+02025, colliding as a creature); within 170 units it stops, and one pass in eight
//! starts an attack whose frame 10 bites (ACD.EXE+2AAE8). Then it stays active within 800 units
//! (ACD.EXE+02313), animates (ACD.EXE+0222D), and its state takes the side the viewer sees
//! (ACD.EXE+0FE7E). A pass with enemies about rolls for the level's ambient sound (ACD.EXE+02837).
//!
//! The draws, in a pass: each monster's wandering angle, its attack's one in eight when near, its
//! animation's idle sound (one in 32), the bite's rolls, the ambient sound's.
//!
//! Ported: monsters, as the start dungeon has them, put back into their flats out of range
//! (ACD.EXE+025CE; `wake.rs` wakes them). Not yet: NPCs, spells, poison and disease, creatures opening
//! doors.

use crate::attack::{hit_roll, location};
use crate::collision::Collider;
use crate::combat::{angle, distance};
use crate::movement::sine;
use crate::random::Random;
use crate::saves::Carried;
use crate::status_effects::{NewStatus, disease_on, status_new};
use crate::{Actor, Counts, Creature, Flags, Level, Player, Shake};

/// The creatures' records' size in their segment.
pub const RECORD: u16 = 1054;
/// The first enemy actor; the 15 before are NPCs.
pub const ENEMIES: usize = 15;
/// Monster races that see through the player's invisibility (ACD.EXE+01CEE).
const SEERS: [u8; 6] = [0x14, 0x0C, 0x0F, 0x17, 0x16, 0x2A];
/// A monster race's disease chance (DS:2DE6, a percentage; FEh an aura).
const DISEASE: u32 = 0x3E7E6;
/// The image's data segment.
const DS: u32 = 0x3BA00;

/// What the creatures see and change.
pub struct Creatures<'a> {
    pub actors: &'a mut [Actor],
    pub actor_cells: &'a mut [u16],
    pub creatures: &'a mut [Creature],
    pub hit_effects: &'a mut [Actor],
    pub player: &'a mut Player,
    pub counts: &'a mut Counts,
    pub creature_near: &'a mut u8,
    pub attack_cooldown: &'a mut u16,
    pub random: &'a mut Random,
    pub map: &'a mut [u16],
    pub floor: &'a [u16],
    pub level: &'a mut Level,
    pub flags: &'a mut Flags,
    /// `held_items` and `woken_flat` (`wake.rs`): a creature put back into its flat gives its item back.
    pub held_items: &'a mut [u8],
    pub woken_flat: u8,
    /// Which flat each enemy woke from: the port's own, for the fix of `flat_back_last_woken`.
    pub flats_woken: &'a [u8; 8],
    /// `world_frame_count`, this pass's.
    pub frames: u16,
    /// The view's position as the last pass left it, and the player's height.
    pub view: (u16, u16),
    /// The renderer's lists (DS:D330's, by map column): what update_actors puts in them, in order.
    pub listed: &'a mut Vec<Listing>,
    /// The hit's shake a bite begins.
    pub shake: &'a mut Shake,
    /// The sounds the actors ask play_sound for (ACD.EXE+23BCA): their numbers and cells.
    pub played: &'a mut Vec<(u8, u16)>,
    /// The spells (what a bite's paralysis or disease changes, `status_effects.rs`; a creature's cast) and the
    /// missiles.
    pub spells: &'a mut crate::spells::Spells,
    pub missiles: &'a mut crate::missiles::Missiles,
    pub saved: &'a mut Carried,
    /// A status effect's text (`+2EDD2`), which a bite's poison or disease writes.
    pub effect: &'a mut crate::Effect,
    pub interface_stale: &'a mut bool,
    /// An item a blow broke (`+2AC07`), for `item_breaks` after the actors.
    pub broken: &'a mut Option<usize>,
    /// DS:1299 (`creating.page_there`), the high byte of the word a blow leaves in DS:1298 (0 or 1): 0.
    pub page_there: &'a mut u8,
    /// The spells creatures cast on themselves this pass (their active record, their actor), for `spell_apply` after.
    pub self_casts: &'a mut Vec<(u16, usize)>,
    /// `missile_hit` (DS:7A44), which every actor test (`+28CE7`) writes.
    pub missile_hit: &'a mut u16,
    /// The player not walking, as a citizen near stops for it (`+026F5`): no mouse mover (77Eh), no speed or the
    /// left button up; `input_flags` without 10h; the record's flags2 without 1 (DS:05BE).
    pub still: bool,
    /// In the wilderness, whether the chunk the view is in has people (`+21808`).
    pub wild_peopled: bool,
}

/// A record in the renderer's lists (`+0FE58`): an actor's, or its hit effect's, at its cell then.
pub struct Listing {
    pub effect: bool,
    /// A missile's, by its place in `missiles`.
    pub missile: bool,
    pub index: usize,
    pub cell: (u16, u16),
    /// A person's attack's layer (`+01CB0`, DS:627C's list): 1 its attack's picture, 2 its weapon's; 0 the record
    /// itself.
    pub layer: u8,
}

/// `status_release` (+2EC54) on an actor's data (+0269E): the status records on it freed (a creature's spell on
/// itself; `status_free` sets `interface_state` | 80h at +2F115: whether any was, returned; a citizen's has none),
/// then the low byte of the word at the creature segment + data + 40Dh cleared (+2EC7D): a record's flags. A citizen's data is a seed, not a record's place (quirk `citizen_release_clears_memory`): the byte
/// is then one of the records' others, of the 3360 bytes after them (2E10h on is the draw buffer, DS:A8FE's), or of
/// the buffer. Fixed, only a record is released.
pub(crate) fn released(creatures: &mut [crate::Creature], carried: &mut [u8], status: &mut [u8], data: u16) -> bool {
    let freed = crate::status_effects::status_release(status, data);
    let at = usize::from(data.wrapping_add(0x40D));
    if data % RECORD == 0 {
        if let Some(c) = creatures.get_mut(usize::from(data / RECORD)) {
            c.flags &= 0xFF00;
        }
        return freed;
    }
    if !rrc_runtime::keeps("citizen_release_clears_memory") {
        return freed;
    }
    const RECORDS: usize = 8 * RECORD as usize;
    const BUFFER: usize = 0x2E10;
    /// The buffer's view rows (0 to 145): update_actors runs before the pass draws them again.
    const VIEW: usize = 146 * 320;
    match at {
        _ if at < RECORDS => {
            let (record, byte) = (at / RECORD as usize, at % RECORD as usize);
            if let Some(c) = creatures.get_mut(record) {
                record_byte_clear(c, carried.get_mut(record * RECORD as usize..).unwrap_or(&mut []), byte);
            }
        }
        _ if at < BUFFER => crate::unported("a citizen's release clearing a byte after the creature records (+2EC7D)"),
        // Changes nothing: the view's rows are cleared and drawn again later in the pass.
        _ if at - BUFFER < VIEW => {}
        _ => crate::unported("a citizen's release clearing a byte of the interface's rows in the buffer (+2EC7D)"),
    }
    freed
}

impl Creatures<'_> {
    /// `update_actors` (ACD.EXE+01854).
    pub fn update_actors(&mut self) {
        let listed_from = self.listed.len();
        *self.attack_cooldown = self.attack_cooldown.saturating_sub(1);
        *self.creature_near = 0;
        *self.counts = Counts::default();
        let gone = self.gone();
        // DS:6206 (+018C2): the last active enemy's cell, where the ambient sound plays.
        let mut enemy_cell = 0;
        for (i, a) in self.actors.iter().enumerate() {
            let mut cell = 0xFFFF;
            if a.flags & 0x4000 == 0 && a.state != 0xC5 && a.state != gone {
                cell = cell_key(a.x, a.y);
                if i >= ENEMIES {
                    self.counts.enemies += 1;
                    enemy_cell = cell;
                }
            }
            self.actor_cells[i] = cell;
        }
        for i in 0..self.actors.len() {
            if self.actors[i].flags & 0x4000 != 0 {
                continue;
            }
            if i < ENEMIES {
                self.counts.npcs += 1;
            } else {
                self.counts.enemies_in_use += 1;
            }
            self.actor_cells[i] = 0xFFFF;
            self.update_actor(i);
            // Out of range, a citizen in a town (`world_flags` & 8000h) is put somewhere else near (+02054) and goes on
            // as one in range.
            let in_range = self.in_range(i);
            let placed_again = !in_range
                && self.actors[i].state != gone
                && self.actors[i].flags & 4 == 0
                && self.flags.world & 0x8000 != 0
                // In the wilderness only where the view's chunk has people (+01936: +21808).
                && (self.flags.world2 & 0x200 == 0 || self.wild_peopled)
                && {
                    self.place_citizen(i);
                    true
                };
            if in_range || placed_again {
                self.actors[i].flags &= !0x4000;
                self.animate(i);
                if self.actors[i].flags & 0x4000 == 0 {
                    self.face(i);
                    self.list(i);
                }
            } else if self.actors[i].state == gone {
                self.actors[i].state = 0xC0;
                self.actors[i].flags |= 0x4000;
                self.retire(i);
            } else {
                self.actors[i].flags |= 0x4000;
                if self.actors[i].flags & 4 != 0 && i >= ENEMIES {
                    self.back_into_flat(i);
                }
            }
            self.age_effect(i);
            let a = &self.actors[i];
            if a.flags & 0x4000 == 0 && a.state != 0xC5 && a.state != gone {
                self.actor_cells[i] = cell_key(a.x, a.y);
            }
        }
        if self.counts.enemies != 0 && self.level.ambient_sound >= 0 {
            // ACD.EXE+02837: below 2001, the ambient sound plays (20h: the level's own sample, not in its list), at
            // the last active enemy's cell (DS:6206, +0284E): an enemy is active, so the loop above set it. Its number
            // is its own index first (+02846: `inf_sound_numbers`' 20h, 20h).
            if self.random.word() <= 2000 {
                if let Some(n) = self.level.sound_numbers.get_mut(0x20) {
                    *n = 0x20;
                }
                self.played.push((0x20, enemy_cell));
            }
        }
        // +01A31: the list at DS:627C goes to the renderer after the actors (+0FE58), unless the level is peaceful.
        let (mut kept, layers): (Vec<Listing>, Vec<Listing>) =
            self.listed.drain(listed_from..).partition(|l| l.layer == 0);
        if self.level.peaceful == 0 {
            kept.extend(layers);
        }
        self.listed.extend(kept);
    }

    /// ACD.EXE+019C2 and +01B7F: an actor in range goes in the renderer's lists, a dead or gone one too, an
    /// enemy only if its record's flags2 bit 0 is clear and the level isn't peaceful; a person among the
    /// enemies attacking by its pictures' layers (+01B93, not ported). DS:627C's list goes in after the actors (not
    /// ported).
    fn list(&mut self, i: usize) {
        let gone = self.gone();
        let a = &self.actors[i];
        if i >= ENEMIES && a.state != gone && a.state != 0xC5 {
            let hidden = self
                .record(i)
                .is_some_and(|c| self.creatures[c].flags2 & 1 != 0);
            if hidden || self.level.peaceful != 0 {
                return;
            }
        }
        let cell = (a.x >> 7, a.y >> 7);
        // +01B93: a person among the enemies in its frames from 6 (its attack's) goes in DS:627C's list instead, as
        // copies (`+01CB0`): its attack's picture, then with its record's flags 400h its weapon's (`+01BD4`); the
        // presentation makes them (the pictures' places). Its shield's (flags 800h, `+01C38`) isn't: the test's
        // result is let go (+01C3F), which changes nothing.
        let person = i >= ENEMIES && !self.record(i).is_some_and(|c| self.creatures[c].flags & 0x1000 != 0);
        if person && a.frame as i8 >= 6 {
            let weapon = self.record(i).is_some_and(|c| self.creatures[c].flags & 0x400 != 0);
            for layer in 1..=1 + u8::from(weapon) {
                self.listed.push(Listing { effect: false, missile: false, index: i, cell, layer });
            }
            return;
        }
        self.listed.push(Listing {
            effect: false,
            missile: false,
            index: i,
            cell,
            layer: 0,
        });
    }

    /// `update_actor` (ACD.EXE+01D3C).
    fn update_actor(&mut self, i: usize) {
        let gone = self.gone();
        if self.actors[i].flags & 4 == 0 {
            if self.actors[i].state == gone {
                self.actors[i].frame = 0xFF;
            } else {
                self.citizen_walk(i);
            }
            return;
        }
        let a = &self.actors[i];
        if a.state == 0xC5 || a.state == gone {
            return;
        }
        let Some(c) = self.record(i) else { return };
        let (c_flags, speed) = (self.creatures[c].flags, self.creatures[c].attributes[4]);
        if c_flags & 0x40 != 0 {
            self.actors[i].frame = 0;
            return;
        }
        let monster = c_flags & 0x1000 != 0;
        self.actors[i].speed = (u16::from(speed) * 20 >> 8) + 20;
        if monster && self.actors[i].frame >= 8 {
            if self.actors[i].frame == 10 {
                self.bite(c);
            }
            return;
        }
        // Wandering: a turn of up to a quarter either way.
        let turn = (self.random.word() as i16 >> 13) as u16;
        let mut heading = turn.wrapping_add(self.actors[i].angle) & 0x1FF;
        let mut wanders = true;
        if self.cant_see(c) || self.player.record.flags2 & 2 != 0 {
            self.actors[i].frame = 0;
        } else {
            let a = &self.actors[i];
            heading = angle(a.x, a.y, self.view.0, self.view.1);
            wanders = false;
        }
        if monster {
            self.actors[i].flags &= !0x10;
        }
        self.actors[i].angle = heading;
        let near = {
            let a = &self.actors[i];
            distance(a.x.wrapping_sub(self.view.0), a.y.wrapping_sub(self.view.1)) <= 0xAA
        };
        let below = self.player.position.z < 0
            && self
                .map
                .get(usize::from(self.player.cell >> 1))
                .is_some_and(|&cell| (cell as i16) > 0);
        if wanders || !near || below {
            self.move_actor(i, wanders);
            self.actors[i].flags &= !1;
            if self.cant_see(c) {
                return;
            }
            // +01EE2: not silenced (the record's +41Ah bit 9); a person of a casting class (+5 & 20h, +01EFD): seen
            // from the player's cell (`sees_player`: `+0234B`, the actor's flags 800h) and a spell it can pay for
            // (`+01FA2`), else the actor's flags without 1; then | 1, and one pass in 22 (a draw) its spell points
            // less the cost and the spell cast (`+29E35`). A monster with spells (+01F43): seen so, unless of race
            // 15h while the player's record's flags have 40h; then the actor's flags | 1, and one pass in 22 one of
            // its spells drawn and cast.
            let r = &self.creatures[c];
            if r.flags2 & 0x200 != 0 {
                return;
            }
            if !monster {
                if r.class & 0x20 == 0 {
                    return;
                }
                self.actors[i].flags &= !0x800;
                let seen = self.sees_player(i);
                if seen {
                    self.actors[i].flags |= 0x800;
                }
                let Some((spell, cost)) = seen.then(|| self.person_spell(c)).flatten() else {
                    self.actors[i].flags &= !1;
                    return;
                };
                self.actors[i].flags |= 1;
                if self.random.word() % 0x16 != 0 {
                    return;
                }
                self.creatures[c].magic = self.creatures[c].magic.wrapping_sub(cost);
                self.creature_casts(i, c, spell);
                return;
            }
            if r.spells == 0 {
                return;
            }
            self.actors[i].flags &= !0x800;
            if !self.sees_player(i) {
                return;
            }
            self.actors[i].flags |= 0x800;
            if self.creatures[c].race == 0x15 && self.player.record.flags & 0x40 != 0 {
                return;
            }
            self.actors[i].flags |= 1;
            if self.random.word() % 0x16 != 0 {
                return;
            }
            let count = u16::from(self.creatures[c].spells);
            let k = usize::from(self.random.range(0, count));
            let spell = self.creatures[c].spell_list.0.get(k).copied().unwrap_or(0);
            self.creature_casts(i, c, spell);
            return;
        }
        *self.creature_near = 1;
        let a = &mut self.actors[i];
        if monster {
            a.flags |= 0x10;
            a.flags &= !1;
            if a.frame >= 6 {
                return;
            }
        } else if a.flags & 0x10 != 0 {
            return;
        }
        a.frame = 0;
        if self.random.word() & 7 != 0 {
            return;
        }
        let a = &mut self.actors[i];
        if monster {
            a.frame = 8;
        } else {
            a.frame = 5;
            a.flags |= 0x10;
        }
    }

    /// `move_actor` (ACD.EXE+02025): a chasing creature steps along its angle (its turn toward the view,
    /// which it computes again and drops); stuck, it tries 100/512 to either side.
    fn move_actor(&mut self, i: usize, wanders: bool) {
        if wanders {
            return;
        }
        if self.actors[i].flags & 1 != 0 {
            self.actors[i].frame = 0;
            return;
        }
        let at = self.step_toward(i);
        if !self.blocked(i, at) {
            let a = &mut self.actors[i];
            (a.x, a.y) = at;
        }
    }

    /// ACD.EXE+024BE. Its choice between the two side steps measures each one's own coordinates (the
    /// distance routine takes only AX and BX), not their distance to the view (quirk `side_step_own_coordinates`);
    /// and with both blocked the creature lands at (6000h, 6000h).
    fn step_toward(&mut self, i: usize) -> (u16, u16) {
        let heading = self.actors[i].angle;
        let (at, blocked) = self.step_cleared(i, heading);
        if blocked {
            return at;
        }
        if !self.stuck(i, at) {
            let a = &mut self.actors[i];
            (a.x, a.y) = at;
            return at;
        }
        let mut sides = [(0x6000, 0x6000); 2];
        for (side, turn) in sides.iter_mut().zip([100u16, 100u16.wrapping_neg()]) {
            let (at, blocked) = self.step_cleared(i, heading.wrapping_add(turn));
            if !blocked {
                *side = at;
            }
        }
        let view = self.view;
        let measure = |s: (u16, u16)| {
            if rrc_runtime::keeps("side_step_own_coordinates") {
                distance(s.0, s.1)
            } else {
                distance(s.0.wrapping_sub(view.0), s.1.wrapping_sub(view.1))
            }
        };
        let chosen = if measure(sides[0]) < measure(sides[1]) {
            sides[0]
        } else {
            sides[1]
        };
        let a = &mut self.actors[i];
        (a.x, a.y) = chosen;
        chosen
    }

    /// ACD.EXE+02566: twice the speed along `heading`, through `collide` as a creature; and whether the
    /// result is a place it can't be (ACD.EXE+020DC).
    fn step(&mut self, i: usize, heading: u16) -> ((u16, u16), bool) {
        let a = &self.actors[i];
        let old = (a.x, a.y);
        let twice = a.speed.wrapping_add(a.speed) as i16;
        let along = |s: i16| ((i32::from(twice) * i32::from(s)) >> 16) as u16;
        let heading = heading & 0x1FF;
        let new = (
            a.x.wrapping_add(along(sine(heading))),
            a.y.wrapping_add(along(sine(heading + 128))),
        );
        let collider = Collider {
            map: self.map,
            level: self.level,
            actor_cells: self.actor_cells,
            flags: self.flags,
            floor: &[],
            z: std::cell::Cell::new(self.player.position.z),
            angle: self.player.angle,
            climbing: std::cell::Cell::new(None),
            climbed: std::cell::Cell::new(false),
            tables: std::cell::Cell::new(None),
            creature: true,
            cell: 0,
            exit: std::cell::Cell::new(None),
            leave_again: false,
            leaves: std::cell::Cell::new(0),
            special: std::cell::Cell::new(0),
            door_met: std::cell::Cell::new(self.level.door_met),
            opened: std::cell::Cell::new(None),
        };
        let at = collider.collide(new, old);
        let (door_met, opened) = (collider.door_met.get(), collider.opened.get());
        self.level.door_met = door_met;
        // +0F70D: the door opened, its sound (DS:C3C0's by its kind, the cell's low byte >> 6) played at its cell.
        if let Some(door) = opened {
            if let Some(cell) = self.map.get_mut(usize::from(door >> 1)) {
                *cell |= 0x200;
                let kind = usize::from((*cell as u8) >> 6);
                if let Some(&sound) = self.level.door_sounds.get(kind) {
                    self.played.push((sound, door));
                }
            }
        }
        (at, self.blocked(i, at))
    }

    /// `step` and `collide`'s first write (`+0F478`): `level_changed` 0.
    fn step_cleared(&mut self, i: usize, heading: u16) -> ((u16, u16), bool) {
        self.level.changed = 0;
        self.step(i, heading)
    }

    /// ACD.EXE+02542: the step covered less than a quarter of the speed.
    fn stuck(&self, i: usize, (x, y): (u16, u16)) -> bool {
        let a = &self.actors[i];
        distance(x.wrapping_sub(a.x), y.wrapping_sub(a.y)) < a.speed >> 2
    }

    /// ACD.EXE+020DC: off the level, the player's cell, water or lava for a creature on the ground (the
    /// floor's cell `floor_limit` or more), or another actor's cell.
    fn blocked(&mut self, i: usize, (x, y): (u16, u16)) -> bool {
        let header = &self.level.header;
        let width = u16::from_le_bytes([header[21], header[22]]) << 7;
        let height = u16::from_le_bytes([header[23], header[24]]) << 7;
        if (x as i16) < 0
            || (y as i16) < 0
            || (x as i16) >= (width as i16)
            || (y as i16) >= (height as i16)
        {
            return true;
        }
        let key = cell_key(x, y);
        if key == self.player.cell {
            return true;
        }
        if self.actors[i].z == 0
            && self
                .floor
                .get(usize::from(key >> 1))
                .is_some_and(|&f| f >= self.level.floor_limit)
        {
            return true;
        }
        // +02128: `+28CE7`.
        crate::missiles::actor_in_cell(self.actor_cells, key, self.missile_hit)
    }

    /// ACD.EXE+02313: an enemy stays active within 800 of the view, an NPC within 3072.
    fn in_range(&self, i: usize) -> bool {
        let a = &self.actors[i];
        let d = distance(self.view.0.wrapping_sub(a.x), self.view.1.wrapping_sub(a.y));
        d < if i >= ENEMIES { 0x320 } else { 0xC00 }
    }

    /// ACD.EXE+0222D: the animation. A citizen's (+02233): gone, none (FFh); walking, its frames 0 to 5; standing,
    /// frame 6 (one in eight from 6 to 7), then on to 8 one pass in eight, and back to 6.
    fn animate(&mut self, i: usize) {
        if i < ENEMIES {
            let gone = self.gone();
            let frames = self.frames;
            let a = &mut self.actors[i];
            if a.state == gone {
                a.frame = 0xFF;
            } else if a.flags & 1 == 0 {
                a.frame = a.frame.wrapping_add(1);
                if a.frame >= 6 {
                    a.frame = 0;
                }
            } else if a.frame <= 6 {
                if self.random.word() & 7 == 0 {
                    self.actors[i].frame += 1;
                }
            } else if frames & 7 == 0 {
                a.frame = a.frame.wrapping_add(1);
                if a.frame > 8 {
                    a.frame = 6;
                }
            }
            return;
        }
        let Some(c) = self.record(i) else { return };
        let r = &self.creatures[c];
        if r.flags & 0x40 != 0 {
            return;
        }
        if r.flags & 0x1000 == 0 {
            self.person_animated(i, c);
            return;
        }
        let (hp, race) = (r.hp as i16, r.race);
        if self.actors[i].state == 0xC5 {
            let a = &mut self.actors[i];
            if hp > 0 {
                a.frame = a.frame.wrapping_sub(1);
                if (a.frame as i8) < 0 {
                    a.state = 0xC0;
                    self.creatures[c].flags &= !0x100;
                    a.frame = 0;
                }
                return;
            }
            a.frame = a.frame.wrapping_add(1);
            if a.frame < 3 {
                return;
            }
            if self.level.corpses_vanish != 0 {
                a.flags |= 0x4000;
                a.frame = 0;
                return;
            }
            a.frame = 2;
            if a.death_sound == 0 {
                a.death_sound += 1;
                // ACD.EXE+021C7: its fall's sound (14h), at the player's cell.
                self.played.push((0x14, self.player.cell));
            }
            return;
        }
        if self.actors[i].flags & 1 != 0 {
            return;
        }
        let frame = self.actors[i].frame;
        if frame < 6 {
            if self.random.word() & 0x1F == 0 && race != 0x10 {
                self.actors[i].flags |= 0x40;
            }
            if self.frames & 1 == 0 || self.actors[i].flags & 0x10 != 0 {
                return;
            }
            if self.cant_see(c) {
                self.actors[i].frame = 0;
                return;
            }
            let a = &mut self.actors[i];
            a.frame += 1;
            if a.frame >= 6 {
                a.frame = 0;
            }
            return;
        }
        let a = &mut self.actors[i];
        if frame < 8 {
            let sound = a.flags & 0xC0;
            if sound == 0 {
                a.frame = 0;
                return;
            }
            a.frame = match sound {
                0x40 => 6,
                0x80 => 0,
                _ => 7,
            };
            a.flags = a.flags & 0xFF3F | (sound + 0x40);
            return;
        }
        a.state = 0xC0;
        a.frame += 1;
        if a.frame >= 12 {
            a.frame = 0;
        }
    }

    /// `+022A6`, a person's animation: dead (its record's flags 100h), gone (frame FFh, the gone state, flags 20h
    /// off); not attacking (flags 10h), a frame on while it walks and the player can be seen (`+01CEE`), back to 0 at
    /// 6 or when it stands (flags 1) or can't see; attacking, a frame on to 9, then its blow (`+2AAE8` with the player
    /// the defender) and frame 8, the attack over.
    fn person_animated(&mut self, i: usize, c: usize) {
        if self.creatures[c].flags & 0x100 != 0 {
            let gone = self.gone();
            let a = &mut self.actors[i];
            a.frame = 0xFF;
            a.state = gone;
            a.flags &= !0x20;
            return;
        }
        if self.actors[i].flags & 0x10 == 0 {
            if self.actors[i].frame == 8 {
                return;
            }
            if self.actors[i].flags & 1 == 0 && !self.cant_see(c) {
                let a = &mut self.actors[i];
                a.frame += 1;
                if a.frame < 6 {
                    return;
                }
            }
            self.actors[i].frame = 0;
            return;
        }
        let a = &mut self.actors[i];
        a.frame += 1;
        if a.frame < 9 {
            return;
        }
        self.bite(c);
        let a = &mut self.actors[i];
        a.frame = 8;
        a.flags &= !0x10;
    }

    /// After the animation (ACD.EXE+0195C): the state takes the side of the actor the viewer sees
    /// (ACD.EXE+0FE7E); a side but the front stops a frame beyond the walk's (an attack's, for monsters).
    fn face(&mut self, i: usize) {
        let gone = self.gone();
        self.actors[i].look = 0xFF;
        let a = &self.actors[i];
        if a.state == gone || a.state == 0xC5 {
            return;
        }
        let side = if a.flags & 1 != 0 && i < ENEMIES {
            0xC0
        } else {
            self.side(i) | 0xC0
        };
        self.actors[i].state = side;
        if side & 7 != 0 {
            let monster = self
                .record(i)
                .is_some_and(|c| self.creatures[c].flags & 0x1000 != 0);
            let a = &mut self.actors[i];
            if a.frame >= if monster { 8 } else { 6 } {
                a.frame = 0;
            }
        }
    }

    /// ACD.EXE+0FE7E: which of 5 sides (0 the front) the viewer sees, in eighths of a turn; flag 2
    /// mirrors it.
    fn side(&mut self, i: usize) -> u8 {
        let a = &mut self.actors[i];
        a.flags &= !2;
        let toward = (angle(a.x, a.y, self.view.0, self.view.1) + 0x20) >> 6;
        let facing = (a.angle + 0x20) >> 6;
        let d = toward as i16 - facing as i16;
        let side = if d < 0 {
            if -d <= 4 {
                a.flags |= 2;
                -d
            } else {
                8 + d
            }
        } else if d > 4 {
            a.flags |= 2;
            8 - d
        } else {
            d
        };
        side as u8
    }

    /// ACD.EXE+027BF: a hit's blood is done once its frames are shown.
    fn age_effect(&mut self, i: usize) {
        let e = &mut self.hit_effects[i];
        if e.flags & 0x4000 == 0 {
            if e.frame >= e.look & 0x7F {
                e.flags |= 0x4000;
            } else {
                // Its frames running, it goes in the renderer's lists.
                let cell = (e.x >> 7, e.y >> 7);
                self.listed.push(Listing {
                    effect: true,
                    missile: false,
                    index: i,
                    cell,
                    layer: 0,
                });
            }
        }
    }

    /// The bite (ACD.EXE+2AAE8): monster `c` attacks the player.
    fn bite(&mut self, c: usize) {
        *self.page_there = 0;
        let blow = location(self.random);
        let attacker = self.creatures[c].clone();
        let hit = hit_roll(
            self.random,
            &attacker,
            &self.player.record,
            blow,
            self.player.record.level,
            self.player.week_bonus,
        );
        if hit {
            // ACD.EXE+2AB07: the blow's sound (0Ah), at the player's cell.
            self.played.push((0x0A, self.player.cell));
            let damage = if attacker.flags & 0x1000 != 0 {
                self.disease(&attacker, blow);
                self.random.range(
                    u16::from(attacker.damage_low),
                    u16::from(attacker.damage_high),
                )
            } else {
                self.person_blow(c)
            };
            self.armour_worn(blow, damage, &attacker);
            self.shake.begin(damage);
            // ACD.EXE+2A93F: a shield spell takes the blow first.
            let p = &mut self.player.record;
            let mut taken = damage;
            if p.flags & 0x1000 == 0 && p.shield != 0 {
                taken = 0;
                p.shield = p.shield.wrapping_sub(damage);
                if (p.shield as i16) < 0 {
                    taken = p.shield.wrapping_neg();
                    p.shield = 0;
                }
            }
            p.hp = p.hp.wrapping_sub(taken);
            // +2AB6F: at 0 or below, the player's death (+26B14).
            if (p.hp as i16) <= 0 {
                crate::death::player_dies(
                    &mut self.player.record.flags,
                    &mut self.flags.world,
                    &mut self.spells.status,
                    self.missiles,
                    &mut self.spells.active,
                    self.interface_stale,
                );
            }
        }
        // ACD.EXE+2AB76: a tenth of the hit points or less flags the bar's warning (DS:0D39).
        let p = &self.player.record;
        if p.hp <= p.max_hp / 10 {
            *self.interface_stale = true;
        }
    }

    /// `+2AB39`, a person's blow: the multiplier (`+2B262`, `attack::multiplier_of`: DS the creatures' segment, so no
    /// message), the damage (`+2AEB5`): its worn weapon's range (`+18E50`: the first worn of category 1 among the items
    /// present; none, the fists'), and with a weapon its race's bonus (`+1532D`, `attack::race_bonus`), its damage bonus
    /// (+39h), times the multiplier; class 0Eh's more (`+2AF35`, not ported: its reads go to the creatures' segment);
    /// its weapon worn by the blow (`+2AB8C`).
    fn person_blow(&mut self, c: usize) -> u16 {
        let r = &self.creatures[c];
        let present = r.items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
        let weapon = r.items.iter().take(present).position(|i| i.flags & 0x80 != 0 && crate::items::category(i) == 1);
        let special = weapon.and_then(|w| crate::attack::special_left(r.items[w].kind));
        let (class, level) = (r.class, r.level);
        let (multiplier, _) = crate::attack::multiplier_of(class, level, special, self.random);
        let r = &self.creatures[c];
        let (low, high) = match weapon {
            Some(w) => (u16::from(r.items[w].low), u16::from(r.items[w].high)),
            // +2AF66 with DS the creatures' segment: the fists (DS:8270's second pair) or worn gauntlets' (their hand's
            // pair), looked for at DS:212h, the player's items' place (quirk `person_gauntlets_misread`; fixed, the
            // person's own).
            None => {
                let gauntlets = if rrc_runtime::keeps("person_gauntlets_misread") {
                    let carried = self.saved.enemies.get(..usize::from(RECORD)).unwrap_or(&[]);
                    misread_gauntlets(&self.creatures[0], carried)
                } else {
                    own_gauntlets(r)
                };
                let pair = u32::from(gauntlets.unwrap_or(1));
                let range = rrc_runtime::original::program().bytes(DS + 0x8270 + 2 * pair, 2);
                (u16::from(range[0]), u16::from(range[1]))
            }
        };
        let roll = self.random.range(low, high);
        let (flags, race, damage_bonus) = {
            let r = &self.creatures[c];
            (r.flags, r.race, r.damage_bonus)
        };
        let mut damage = roll;
        if weapon.is_some() {
            // +15342: the flag "not of the three" kept in DS:12B8 with DS the creatures' segment: record 4's 25th
            // item's price's low word (quirk `person_race_flag_in_record`; fixed, the data segment's word).
            if flags & 0x1000 == 0 && race != 3 && rrc_runtime::keeps("person_race_flag_in_record") {
                let flag = u32::from(special.is_none());
                if let Some(item) = self.creatures.get_mut(4).and_then(|r4| r4.items.get_mut(24)) {
                    item.price = item.price & 0xFFFF_0000 | flag;
                }
            }
            damage = damage.wrapping_add(crate::attack::race_bonus(&self.creatures[c], special.is_some()));
        }
        damage = damage.wrapping_add(damage_bonus as u16).wrapping_mul(multiplier);
        if self.player.flags & 0x20 == 0 && self.creatures[c].class == 0x0E {
            // +2AF3C with DS the creatures' segment: DS:1402 read there (record 4's spell list), the word at it +40Dh
            // and the seven races at DS:8298 too.
            unported("a person's class 0Eh blow (ACD.EXE+2AF35, DS the creatures' segment)");
        }
        match weapon {
            Some(w) => self.creature_item_worn(c, w, damage),
            // +2AF13: without a weapon, with the player's flags 20h (a blow at a door or a flat, which a person's blow
            // never meets), the player's hit points one less at a percentage of 20 or more.
            None => {
                if self.player.flags & 0x20 != 0 && self.random.percent() >= 20 {
                    self.player.record.hp = self.player.record.hp.wrapping_sub(1);
                }
            }
        }
        damage
    }

    /// `+2AE7E`: a blow at a place wears the worn shield covering it, or else the worn armour of the place's class
    /// (`armour_at`).
    fn armour_worn(&mut self, place: u16, damage: u16, attacker: &Creature) {
        let Some(at) = armour_at(&self.player.record.items, place) else {
            return;
        };
        self.item_worn(at, damage, attacker);
    }

    /// `+2AB8C`: an item takes a blow on its condition (+6): by the creature in the first record: races 11h to 13h and
    /// from 14h, unless the item's material stands up to them, take only what they are; else the blow, doubled for 7 races
    /// (DS:8298) on material 2, by the material's table (DS:8276, without `player_flags` 20h); half for a kind from 80h. At
    /// 0, or past C350h, it's broken. The first record's race, not the attacker's: quirk `checks_read_record_0`.
    fn item_worn(&mut self, at: usize, damage: u16, attacker: &Creature) {
        let wear = self.wear(&self.player.record.items[at], damage, attacker);
        let item = &mut self.player.record.items[at];
        item.condition = item.condition.wrapping_sub(wear);
        if item.condition == 0 {
            *self.broken = Some(at);
        } else if (item.condition as i16) < 0 && item.condition > 0xC350 {
            item.condition = 0;
            *self.broken = Some(at);
        }
    }

    /// `+2AB8C` on a creature's own item (its weapon's blow): the wear as the player's items take it, the item at 0
    /// past C350h; its breaking (`item_breaks`) only for the player's (DS the data segment).
    fn creature_item_worn(&mut self, c: usize, at: usize, damage: u16) {
        let attacker = self.creatures[c].clone();
        let wear = self.wear(&self.creatures[c].items[at], damage, &attacker);
        let item = &mut self.creatures[c].items[at];
        item.condition = item.condition.wrapping_sub(wear);
        if item.condition != 0 && (item.condition as i16) < 0 && item.condition > 0xC350 {
            item.condition = 0;
        }
    }

    /// `+2AB8C`'s wear of `item` by a blow of `damage` from `attacker` (`item_wear`).
    fn wear(&self, item: &crate::Item, damage: u16, attacker: &Creature) -> u16 {
        let first = if rrc_runtime::keeps("checks_read_record_0") {
            self.creatures.first()
        } else {
            Some(attacker)
        };
        let first = first.filter(|c| c.flags & 0x1000 != 0).map(|c| c.race);
        item_wear(item, damage, first, self.player.flags)
    }

    /// ACD.EXE+2AD6D: a monster's bite may poison or sicken: its race's chance (DS:2DE6), then the
    /// player's resistance.
    fn disease(&mut self, attacker: &Creature, blow: u16) {
        let chance = if attacker.race == 0x16 {
            5
        } else {
            rrc_runtime::original::program()
                .bytes(DISEASE + u32::from(attacker.race.wrapping_sub(1)), 1)[0] as i8
        };
        if chance <= 0 {
            return;
        }
        if self.random.percent() > chance as u16 {
            return;
        }
        let roll = self.random.percent() as u8;
        let p = &self.player.record;
        let immune = p.flags2 & 0x40 != 0;
        if !immune
            && p.race != 4
            && p.class != 0x11
            && [3, 9].contains(&attacker.race)
            && roll < p.resistance
        {
            // +2ADE9: paralysis, 1 to 6 minutes.
            let lasting = self.random.below(6).wrapping_add(1);
            let new = NewStatus {
                mask: 0x40,
                period: 1,
                lasting,
                second: 1,
                mode: 0xFFFD,
            };
            let p = &mut self.player.record;
            if status_new(&mut self.spells.status, self.saved, p, (0x01A4, 0x3BA0 + 0x118), new, self.effect).is_some() {
                *self.interface_stale = true;
            }
            return;
        }
        if !immune && p.class != 0x0F && roll < p.resistance {
            // +2AE21 looks for a worn item at the blow's place with +18D89's category 4, of which there is none (a
            // category is 0 to 3): so no armour (DS:8298's races) ever protects (quirk `armour_never_stops_disease`).
            // A disease by the race's list.
            let program = rrc_runtime::original::program();
            if !rrc_runtime::keeps("armour_never_stops_disease") {
                use crate::items::{category, class_word};
                let items = &self.player.record.items;
                let worn = items.iter().take(40).any(|i| {
                    i.flags & 0x40 != 0
                        && i.flags & 0x80 != 0
                        && class_word(i.kind) == blow
                        && category(i) == 0
                });
                if worn && program.bytes(DS + 0x8298, 7).contains(&attacker.race) {
                    return;
                }
            }
            let Some(row) = program
                .bytes(DS + 0x82BB, 4)
                .iter()
                .position(|&r| r == attacker.race)
            else {
                return;
            };
            let list = program.bytes(DS + 0x82BF + 2 * row as u32, 2);
            let list = DS + u32::from(u16::from_le_bytes([list[0], list[1]]));
            let count = (0..)
                .take_while(|&i| program.bytes(list + i, 1)[0] != 0xFF)
                .count() as u16;
            let pick = u32::from(self.random.below(count));
            let number = program.bytes(list + pick, 1)[0];
            let p = &mut self.player.record;
            let (status, general) = (&mut self.spells.status, &self.spells.general);
            if disease_on(status, self.saved, p, self.random, number, self.effect, general).is_some() {
                *self.interface_stale = true;
            }
        }
    }

    /// `+01FA2`: a casting class's spell: none with spell points under 200 over its level and one; else one of
    /// DS:6259's sixteen drawn (`+06EEA`) until one it can pay for (its cost, +32h, over the level and one): the
    /// spell and that.
    fn person_spell(&mut self, c: usize) -> Option<(u8, u16)> {
        let per = u16::from(self.creatures[c].level) + 1;
        if self.creatures[c].magic < 200 / per {
            return None;
        }
        loop {
            let k = self.random.range(0, 0x10);
            let spell = rrc_runtime::original::program().bytes(0x3BA00 + 0x6259 + u32::from(k), 1)[0];
            let cost = self.spells.cost(spell) / per;
            if self.creatures[c].magic >= cost {
                return Some((spell, cost));
            }
        }
    }

    /// `+29E35`: actor `i`'s creature (record `c`) casts spell `number`, unless silenced (its +41Ah bit 9): a free
    /// active spell (`Spells::creature_slot`); one that reaches (the spell's +24h above 0) is thrown at the player
    /// (+0Ah | 20h, +14h FFFEh; the actor turned at the view's place, `+01226`, for `missile_launch` +29FD2, then
    /// back: `missiles::creature_launch`); one that doesn't, on the player at once (`spell_apply`, blood 19h).
    fn creature_casts(&mut self, i: usize, c: usize, number: u8) {
        let r = &self.creatures[c];
        if r.flags2 & 0x200 != 0 {
            return;
        }
        let level = u16::from(r.level) + 1;
        let caster = self.actors[i].data;
        let segment = self.spells.creature_segment;
        let Some((slot, record)) = self.spells.creature_slot(number, caster, level, segment) else {
            return;
        };
        if (record.get(crate::spells::TARGET).copied().unwrap_or(0) as i8) <= 0 {
            // +29E93: on its caster at once (DS:0D5A 1, DS:0D5C the record: `spell_apply` +2A631, done after the
            // creatures' turns, `Arena::self_casts_applied`), then blood 19h on it (+027E5).
            self.self_casts.push((slot, i));
            let at = (self.actors[i].x, self.actors[i].y);
            crate::attack::blood(self.hit_effects, at, i, 0x19, (self.level.flat_base, self.level.inf_key()));
            return;
        }
        self.spells.active_or(slot, 0x0A, 0x20);
        self.spells.active_set(slot, 0x14, 0xFFFE);
        let a = &self.actors[i];
        let towards = crate::combat::angle(a.x, a.y, self.view.0, self.view.1);
        let held = crate::combat::angle_remainder(a.x, a.y, self.view.0, self.view.1);
        let from = (a.x, a.z, a.y);
        let flats = (self.level.flat_base, self.level.inf_key().to_vec());
        let launched = crate::missiles::creature_launch(
            self.missiles,
            self.random,
            (flats.0, &flats.1),
            from,
            (towards, held),
            slot,
            &record,
        );
        if let Some((index, cell)) = launched {
            self.listed.push(Listing { effect: false, missile: true, index, cell: (from.0 >> 7, from.2 >> 7), layer: 0 });
            self.played.push((7, cell));
        }
    }

    /// `+0234B`'s `+02373`: whether actor `i` sees the player: the map's cells on the line between the player's
    /// cell (the view's place) and the actor's, its larger axis stepped a cell at a time and the other as its share
    /// adds up (a cell more each time it does), from the end with the lesser y (the player's for equal ones), each
    /// letting it through (`+02443`): empty; a door's (9) open (bit 8); a flat's (8) not solid (its record's +3 bit 0
    /// clear); a hollow wall's (B) with bits 9 to 11; any other of the high bit's but D. None tested twice.
    fn sees_player(&self, i: usize) -> bool {
        let a = &self.actors[i];
        let (mut x1, mut y1, mut x2, mut y2) = (self.view.0 >> 7, self.view.1 >> 7, a.x >> 7, a.y >> 7);
        if y1 >= y2 {
            std::mem::swap(&mut x1, &mut x2);
            std::mem::swap(&mut y1, &mut y2);
        }
        let dy = y2.wrapping_sub(y1) as i16;
        let dx = x2.wrapping_sub(x1) as i16;
        if dx == 0 && dy == 0 {
            return true;
        }
        let mut at = i32::from(x1) + (i32::from(y1) << 7);
        let open = |at: i32| self.cell_lets_through(at);
        let (major, minor, step_major, step_minor) = if dx.unsigned_abs() >= dy as u16 {
            (dx.unsigned_abs(), dy as u16, if dx < 0 { -1 } else { 1 }, 128)
        } else {
            (dy as u16, dx.unsigned_abs(), 128, if dx < 0 { -1 } else { 1 })
        };
        // +0248C: a count one more than the larger axis; the share starts at less it.
        let mut share = -(major as i32);
        for _ in 0..=major {
            if !open(at) {
                return false;
            }
            share += i32::from(minor);
            if share >= 0 {
                share -= i32::from(major);
                at += step_minor;
                if !open(at) {
                    return false;
                }
            }
            at += step_major;
        }
        true
    }

    /// `+02443`: whether the map's word at `at` (in words) lets a sight through.
    fn cell_lets_through(&self, at: i32) -> bool {
        let word = self.map.get((at as usize) & 0x7FFF).copied().unwrap_or(0);
        if word == 0 {
            return true;
        }
        if (word as i16) > 0 {
            return false;
        }
        let high = (word >> 8) as u8;
        match high >> 4 {
            0x0D => false,
            9 => high & 1 != 0,
            8 => {
                let flat = u16::from(word as u8).wrapping_add(self.level.flat_base);
                self.level.flats.get(usize::from(flat) * 5 + 3).is_none_or(|f| f & 1 == 0)
            }
            0x0B => high & 0x0E != 0,
            _ => true,
        }
    }

    /// ACD.EXE+01CEE: the player's invisibility (flags2 bit 1) hides it from creature `c`, unless a
    /// cooldown runs or a monster of the seeing races.
    fn cant_see(&self, c: usize) -> bool {
        if self.player.record.flags2 & 1 == 0 || *self.attack_cooldown != 0 {
            return false;
        }
        let r = &self.creatures[c];
        r.flags & 0x1000 == 0 || !SEERS.contains(&r.race)
    }

    /// ACD.EXE+025CE: creature `i`, out of range, back into a flat while creatures are awake: the enemies
    /// in use counted again (ACD.EXE+025AD, the later ones of this pass counted once more as they come), the
    /// item it held back on its cell's text, and a flat in the map at its cell or the first free one next to
    /// it (ACD.EXE+02675): the last woken flat's (`woken_flat`), whatever flat it woke from (quirk
    /// `flat_back_last_woken`).
    fn back_into_flat(&mut self, i: usize) {
        if self.player.state & 0x1000 != 0 && self.actors[i].state != 0xC5 {
            self.counts.enemies_in_use = self.actors[ENEMIES..]
                .iter()
                .filter(|a| a.flags & 0x4000 == 0)
                .count() as u16;
            let (x, y) = (self.actors[i].x >> 7, self.actors[i].y >> 7);
            let actor_at = (0x0AB3 + 28 * i as u16).to_le_bytes();
            if let Some(held) = self
                .held_items
                .chunks_exact_mut(6)
                .find(|h| h[0..2] == actor_at)
            {
                held[0..2].copy_from_slice(&[0xFF, 0xFF]);
                let entry = u16::from_le_bytes([held[2], held[3]]);
                self.level.texts[usize::from(entry / 2)] = y << 8 | x;
            }
            let mut cell = y << 8 | u16::from((x as u8).wrapping_add(x as u8));
            let free =
                |cell: u16, map: &[u16]| map.get(usize::from(cell >> 1)).is_some_and(|&w| w == 0);
            let placed = if free(cell, self.map) {
                true
            } else {
                // DS:0DAA: the nine cells around, as offsets.
                let next = rrc_runtime::original::program().u16s(0x3BA00 + 0xDAA, 9);
                match next
                    .iter()
                    .find(|&&off| free(cell.wrapping_add(off), self.map))
                {
                    Some(&off) => {
                        cell = cell.wrapping_add(off);
                        true
                    }
                    None => false,
                }
            };
            if placed {
                let own = self
                    .flats_woken
                    .get(i.wrapping_sub(ENEMIES))
                    .copied()
                    .unwrap_or(0);
                let flat = if rrc_runtime::keeps("flat_back_last_woken") || own == 0 {
                    self.woken_flat
                } else {
                    own
                };
                self.map[usize::from(cell >> 1)] = 0x8200 | u16::from(flat);
            }
        }
        self.retire(i);
    }

    /// ACD.EXE+0269E: an actor out of range: its record's spell effects end (ACD.EXE+2EC54's DS:0660) and its flags'
    /// low byte is cleared. A citizen's data isn't a record's place: `released`.
    fn retire(&mut self, i: usize) {
        let data = self.actors[i].data;
        if released(self.creatures, &mut self.saved.enemies, &mut self.spells.status, data) {
            *self.interface_stale = true;
        }
    }

    /// `+01793`: in a town (`world_flags` & 4) `count` citizens, the first actors: their cells none first, each put
    /// near (`+02054`), its cell, `speed`, flags 2008h and pictures 34h, one in two (a draw's bit 0) 39h and flags |
    /// 1000h.
    pub fn place_citizens(&mut self, count: u16, speed: u16) {
        if self.flags.world & 4 == 0 || count == 0 {
            return;
        }
        // +017F9: their pictures read from page 34h, over the people's.
        self.level.people_pictures.clear();
        self.level.citizens_over = true;
        self.actor_cells.iter_mut().take(23).for_each(|c| *c = 0xFFFF);
        for i in 0..usize::from(count) {
            self.place_citizen(i);
            let a = &mut self.actors[i];
            self.actor_cells[i] = cell_key(a.x, a.y);
            a.speed = speed;
            a.flags = 0x2008;
            a.picture = 0x34;
            if self.random.word() & 1 != 0 {
                let a = &mut self.actors[i];
                a.picture = 0x39;
                a.flags |= 0x1000;
            }
        }
    }

    /// `+02054`: a citizen put at a random place 2048 to 3071 from the view, at a random angle (three draws a try),
    /// inside the level (signed) and in a cell's middle with no wall and a floor below the limit (`+026DC`); then a
    /// draw: a citizen's +12h its low 15 bits, and its heading its 180h.
    fn place_citizen(&mut self, i: usize) {
        let (vx, vy) = self.view;
        let width = crate::header_word(self.level, 21).wrapping_mul(0x80) as i16;
        let depth = crate::header_word(self.level, 23).wrapping_mul(0x80) as i16;
        let reach = |r: u16, s: i16| ((i32::from(((r & 0x3FF) + 0x800) as i16) * i32::from(s)) >> 16) as u16;
        let (x, y) = loop {
            let (x, y) = loop {
                let turn = self.random.word() & 0x1FF;
                let rx = self.random.word();
                let ry = self.random.word();
                let x = reach(rx, sine(turn)).wrapping_add(vx);
                if (x as i16) < 0 || width <= x as i16 {
                    continue;
                }
                let y = reach(ry, sine(turn + 128)).wrapping_add(vy);
                if (y as i16) < 0 || depth <= y as i16 {
                    continue;
                }
                break (x, y);
            };
            let (x, y) = ((x & 0xFF80) + 0x40, (y & 0xFF80) + 0x40);
            if !self.walled(cell_key(x, y)) {
                break (x, y);
            }
        };
        let r = self.random.word();
        let a = &mut self.actors[i];
        (a.x, a.y) = (x, y);
        let r = if i < ENEMIES {
            a.data = r & 0x7FFF;
            r & 0x7FFF
        } else {
            r
        };
        a.angle = r & 0x180;
    }

    /// `+026DC`: a cell (its offset in the map's segment) with a wall, or a floor at the limit or past it.
    fn walled(&self, key: u16) -> bool {
        let at = usize::from(key >> 1);
        match (self.map.get(at), self.floor.get(at)) {
            (Some(&wall), Some(&floor)) => wall != 0 || floor >= self.level.floor_limit,
            _ => {
                unported("a cell past the level's 128 rows (ACD.EXE+026DC)");
                true
            }
        }
    }

    /// `+026F5`: a citizen within 200 of the view while the player stands (`still`) stops (flags | 1, its frame from
    /// 6); else it walks: across its row or column, in a cell's middle (31h to 4Fh), the cell ahead taken by an actor
    /// (+28CE7) or walled (`+026DC`) turns it a quarter, a draw's sign which way; else a step of 16 (DS:61F6).
    fn citizen_walk(&mut self, i: usize) {
        let (vx, vy) = self.view;
        let a = &mut self.actors[i];
        let dx = (vx.wrapping_sub(a.x) as i16).unsigned_abs();
        let dy = (vy.wrapping_sub(a.y) as i16).unsigned_abs();
        let (near, far) = if dy <= dx { (dy, dx) } else { (dx, dy) };
        let d = (near >> 2).wrapping_add(far);
        if d < 200 && self.still {
            a.flags |= 1;
            if a.frame < 6 {
                a.frame = 6;
            }
            return;
        }
        a.flags &= !1;
        let along = if a.angle & 0x80 == 0 {
            a.x = (a.x & 0xFF80) + 0x40;
            a.y
        } else {
            a.y = (a.y & 0xFF80) + 0x40;
            a.x
        };
        let quarter = u32::from(a.angle >> 7);
        let p = rrc_runtime::original::program();
        if (0x32..0x4F).contains(&(along & 0x7F)) {
            let step = p.u16s(DS + 0x61EE + 2 * quarter, 1)[0];
            let ahead = cell_key(a.x, a.y).wrapping_add(step);
            // +026D1: `+28CE7`.
            if crate::missiles::actor_in_cell(self.actor_cells, ahead, self.missile_hit) || self.walled(ahead) {
                let r = self.random.word();
                let a = &mut self.actors[i];
                let turn: u16 = if r & 0x8000 != 0 { 0x80u16.wrapping_neg() } else { 0x80 };
                a.angle = a.angle.wrapping_add(turn) & 0x1FF;
                return;
            }
        }
        let step = p.i16s(DS + 0x61F6 + 4 * quarter, 2);
        let a = &mut self.actors[i];
        a.x = a.x.wrapping_add(step[0] as u16);
        a.y = a.y.wrapping_add(step[1] as u16);
    }

    /// The actor's record in the creatures' segment (a citizen's data, not a record's place: none).
    fn record(&self, i: usize) -> Option<usize> {
        let data = self.actors[i].data;
        if data % RECORD != 0 {
            return None;
        }
        Some(usize::from(data / RECORD)).filter(|&c| c < self.creatures.len())
    }

    /// An actor whose state is this is gone.
    fn gone(&self) -> u8 {
        (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8
    }
}

/// A cell's key, its offset in the map's segment: (y >> 7) * 256 + (x >> 7) * 2.
pub fn cell_key(x: u16, y: u16) -> u16 {
    (y >> 7 << 8).wrapping_add(x >> 7 << 1)
}

/// A creature record's byte at `at` as memory holds it: a mapped field's (types.toml's `creature`), else what is carried
/// of the record (`carried`, its 1054 bytes).
pub(crate) fn record_byte(c: &Creature, carried: &[u8], at: usize) -> u8 {
    let le16 = |v: u16, i: usize| v.to_le_bytes()[i];
    match at {
        0..=3 => c.seed.to_le_bytes()[at],
        4 => c.race,
        5 => c.class,
        6 => c.level,
        9 => c.damage_low,
        10 => c.damage_high,
        41..=48 => c.attributes[at - 41],
        49..=56 => c.base_attributes[at - 49],
        57..=58 => le16(c.damage_bonus as u16, at - 57),
        59..=60 => le16(c.carry_most, at - 59),
        61..=62 => le16(c.magic_derived, at - 61),
        63..=64 => le16(c.intelligence_bonus as u16, at - 63),
        67..=68 => le16(c.magic_defence as u16, at - 67),
        69..=70 => le16(c.willpower_half, at - 69),
        71..=72 => le16(c.defence as u16, at - 71),
        73..=74 => le16(c.to_hit as u16, at - 73),
        75..=76 => le16(c.armour_agility as u16, at - 75),
        77..=78 => le16(c.speed_factor as u16, at - 77),
        79..=80 => le16(c.health_shown as u16, at - 79),
        81..=82 => le16(c.endurance_double, at - 81),
        83..=84 => le16(c.health_bonus as u16, at - 83),
        85..=86 => le16(c.charisma as u16, at - 85),
        87..=88 => le16(c.fight_bonus as u16, at - 87),
        89..=90 => le16(c.hp, at - 89),
        91..=92 => le16(c.max_hp, at - 91),
        93..=94 => le16(c.stamina, at - 93),
        95 => c.willpower_endurance,
        98 => c.resistance,
        100 => c.magic_defence_low,
        102..=103 => le16(c.magic, at - 102),
        104..=105 => le16(c.max_magic, at - 104),
        106 => c.strength_intelligence,
        110..=869 => c.items.get((at - 110) / 19).map_or(0, |i| i.to_record()[(at - 110) % 19]),
        870 => c.spells,
        871..=1030 => c.spell_list.0.get(at - 871).copied().unwrap_or(0),
        1031..=1032 => le16(c.gold, at - 1031),
        1033..=1036 => c.experience.to_le_bytes()[at - 1033],
        1037..=1038 => le16(c.flags, at - 1037),
        1049 => c.encumbrance,
        1050..=1051 => le16(c.flags2, at - 1050),
        1052..=1053 => le16(c.shield, at - 1052),
        _ => carried.get(at).copied().unwrap_or(0),
    }
}

/// Clears a creature record's byte at `at`, as `record_byte` reads it.
fn record_byte_clear(c: &mut Creature, carried: &mut [u8], at: usize) {
    /// The word `v` without its byte `i`.
    fn cut(v: u16, i: usize) -> u16 {
        v & if i == 0 { 0xFF00 } else { 0x00FF }
    }
    let signed = |v: i16, i: usize| cut(v as u16, i) as i16;
    let long = |v: u32, i: usize| v & !(0xFF << (8 * i));
    match at {
        0..=3 => c.seed = long(c.seed, at),
        4 => c.race = 0,
        5 => c.class = 0,
        6 => c.level = 0,
        9 => c.damage_low = 0,
        10 => c.damage_high = 0,
        41..=48 => c.attributes[at - 41] = 0,
        49..=56 => c.base_attributes[at - 49] = 0,
        57..=58 => c.damage_bonus = signed(c.damage_bonus, at - 57),
        59..=60 => c.carry_most = cut(c.carry_most, at - 59),
        61..=62 => c.magic_derived = cut(c.magic_derived, at - 61),
        63..=64 => c.intelligence_bonus = signed(c.intelligence_bonus, at - 63),
        67..=68 => c.magic_defence = signed(c.magic_defence, at - 67),
        69..=70 => c.willpower_half = cut(c.willpower_half, at - 69),
        71..=72 => c.defence = signed(c.defence, at - 71),
        73..=74 => c.to_hit = signed(c.to_hit, at - 73),
        75..=76 => c.armour_agility = signed(c.armour_agility, at - 75),
        77..=78 => c.speed_factor = signed(c.speed_factor, at - 77),
        79..=80 => c.health_shown = signed(c.health_shown, at - 79),
        81..=82 => c.endurance_double = cut(c.endurance_double, at - 81),
        83..=84 => c.health_bonus = signed(c.health_bonus, at - 83),
        85..=86 => c.charisma = signed(c.charisma, at - 85),
        87..=88 => c.fight_bonus = signed(c.fight_bonus, at - 87),
        89..=90 => c.hp = cut(c.hp, at - 89),
        91..=92 => c.max_hp = cut(c.max_hp, at - 91),
        93..=94 => c.stamina = cut(c.stamina, at - 93),
        95 => c.willpower_endurance = 0,
        98 => c.resistance = 0,
        100 => c.magic_defence_low = 0,
        102..=103 => c.magic = cut(c.magic, at - 102),
        104..=105 => c.max_magic = cut(c.max_magic, at - 104),
        106 => c.strength_intelligence = 0,
        110..=869 => {
            if let Some(item) = c.items.get_mut((at - 110) / 19) {
                let mut bytes = item.to_record();
                bytes[(at - 110) % 19] = 0;
                *item = crate::Item::from_record(&bytes);
            }
        }
        870 => c.spells = 0,
        871..=1030 => {
            if let Some(b) = c.spell_list.0.get_mut(at - 871) {
                *b = 0;
            }
        }
        1031..=1032 => c.gold = cut(c.gold, at - 1031),
        1033..=1036 => c.experience = long(c.experience, at - 1033),
        1037..=1038 => c.flags = cut(c.flags, at - 1037),
        1049 => c.encumbrance = 0,
        1050..=1051 => c.flags2 = cut(c.flags2, at - 1050),
        1052..=1053 => c.shield = cut(c.shield, at - 1052),
        _ => {
            if let Some(b) = carried.get_mut(at) {
                *b = 0;
            }
        }
    }
}

/// `+18D89` (category 1, flags' class 0: gauntlets) as `+2AF66` runs it for a person, DS the creatures' segment: as
/// many as are present from SI FFFFh (`+18DAE`: record 0's bytes at 0Dh + 13h·k, k below 40, with 40h), from DS:212h,
/// the player's items' place in the data segment (record 0's item 22's +2 on, 13h bytes each: an item's +0 there its
/// count's high byte, its +0Eh the item's +10h), the first present of that kind and class, worn: its hand.
fn misread_gauntlets(first: &Creature, carried: &[u8]) -> Option<u8> {
    let byte = |at: usize| record_byte(first, carried, at);
    let count = (0..40).filter(|k| byte(0x0D + 0x13 * k) & 0x40 != 0).count();
    (0..count).find_map(|j| {
        let at = 0x212 + 0x13 * j;
        let (kind, flags) = (byte(at), byte(at + 0x0E));
        let gauntlets = flags & 0x40 != 0
            && crate::items::item_class(kind) == Some(1)
            && (flags & 0x0C) >> 2 == 0
            && flags & 0x80 != 0;
        gauntlets.then_some((flags & 0x30) >> 4)
    })
}

/// A person's own worn gauntlets (`+18D89` on its record): among its items present, the first of category 1 and
/// flags' class 0 that is worn: its hand.
fn own_gauntlets(c: &Creature) -> Option<u8> {
    let present = c.items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
    c.items.iter().take(present).find_map(|i| {
        let gauntlets = i.flags & 0x40 != 0
            && crate::items::item_class(i.kind) == Some(1)
            && (i.flags & 0x0C) >> 2 == 0
            && i.flags & 0x80 != 0;
        gauntlets.then_some(crate::items::hand(i))
    })
}

fn unported(what: &str) {
    rrc_runtime::note(what);
}

/// `+2AE7E`'s item among `items`: the worn shield (classes 7 to 10) whose table (DS:5DC5) marks the place (bit 7), or
/// else the worn armour of the place's class.
pub(crate) fn armour_at(items: &[crate::Item], place: u16) -> Option<usize> {
    use crate::items::{category, class_word};
    let present = items.iter().take(40).filter(|i| i.flags & 0x40 != 0).count();
    let worn = |class: u16| {
        items.iter().take(present).position(|i| {
            i.flags & 0x40 != 0 && i.flags & 0x80 != 0 && class_word(i.kind) == class && category(i) == 0
        })
    };
    let program = rrc_runtime::original::program();
    let shield = (7..11u16).find_map(|class| worn(class).map(|at| (class, at)));
    let covering = shield.filter(|&(class, _)| {
        let table = program.u16s(DS + 0x5DC5 + u32::from(class - 7) * 2, 1)[0];
        program.bytes(DS + u32::from(table) + u32::from(place), 1)[0] & 0x80 != 0
    });
    covering.map(|(_, at)| at).or_else(|| worn(place))
}

/// `+2AB8C`: the wear of `item` by a blow of `damage`, `first` the race of the monster the checks read (the first
/// record's, quirk `checks_read_record_0`), `player_flags` as they are: races 11h to 13h and from 14h, unless the
/// item's material stands up to them, take only what they are; else the blow, doubled for 7 races (DS:8298) on material
/// 2, by the material's table (DS:8276, without `player_flags` 20h); half for a kind from 80h.
pub(crate) fn item_wear(item: &crate::Item, damage: u16, first: Option<u8>, player_flags: u16) -> u16 {
    let program = rrc_runtime::original::program();
    let (magic, material) = (item.flags & 1 != 0, item.material);
    let mut wear = damage;
    let mut scaled = true;
    match first {
        Some(race @ 0x11..=0x13) => {
            let n = u16::from(race - 0x11);
            if !(magic && (material as i8) >= (n as i8) + 3) && n != 0 {
                (wear, scaled) = (n, false);
            }
        }
        Some(race @ 0x14..) => {
            // +2ACEB: a material at the race's number (DS:829F): wears by that number, which only stops at 0.
            let n = u32::from(race - 0x14);
            if magic && !(n == 2 && material == 2) {
                let number = program.bytes(DS + 0x829F + n, 1)[0];
                if number == 0 && material as i8 >= 0 {
                    (wear, scaled) = (0, false);
                }
            }
        }
        _ => {}
    }
    if scaled {
        let doubled = first.is_some_and(|race| program.bytes(DS + 0x8298, 7).contains(&race));
        if doubled && material == 2 {
            wear = wear.wrapping_shl(1);
        }
        if player_flags & 0x20 == 0 {
            let row = if magic && material != 0xFF {
                u32::from(material)
            } else {
                1
            };
            let by = u16::from(program.bytes(DS + 0x8276 + row, 1)[0]);
            wear = wear.wrapping_mul(by).wrapping_add(0x32) / 100;
        }
    }
    if item.kind & 0x80 != 0 {
        wear >>= 1;
    }
    wear
}
