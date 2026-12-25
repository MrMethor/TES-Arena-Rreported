//! A spell thrown: Fire Dart and its like. A click while a spell waits for one (`weapon_blocked` holds its
//! `active_spells` record, ACD.EXE+28BE2) runs `spell_thrown` (+29CF0): a spell whose target is 2 or 4 makes a missile
//! (`missile_launch` +29FD2) from where the player stands (+29DC2: the mouse's x off the view's middle turning the
//! player's angle), and the wait ends (`spell_wait_end` +29D9C).
//!
//! `missiles` (DS:7DBC) are 12 records of 1Ch, laid out as actors': each pass (`missiles_step` +2A131, after
//! update_actors) one waiting counts its delay down; else its life counts down (at 0 it is gone, its light with it)
//! and it moves twice by 50 along its angle, tested each time (`missile_blocked` +2A279): an enemy's cell or a
//! position that isn't free stops it, and it bursts where it stopped (+2A1FB). Its light is one of the moving lights
//! (`moving_lights` DS:BB0C, 32 of x, y, radius; x 8000h free). Its pictures are the presentation's.

use serde::{Deserialize, Serialize};

use crate::combat::Weapon;
use crate::creatures::Listing;
use crate::movement::Movement;
use crate::movement::{Walker, sine};
use crate::random::Random;
use crate::spell_effects::Target;
use crate::spells::TARGET;
use crate::{Arena, Status, unported};
use rrc_runtime::Tick;

/// The image's data segment.
const DS: u32 = 0x3BA00;
const MISSILES: usize = 12;
/// How far it moves, twice a pass, and the part of a sine that is (`imul` 32h's high word).
const STEP: i32 = 50;
const STEPS: usize = 2;
/// Its flags: always 200h; 1000h, it bursts where it stops (a spell that waited for a target).
const FLAG_MISSILE: u16 = 0x200;
const FLAG_BURSTS: u16 = 0x1000;
/// Its first life.
const LIFE: u8 = 0x1E;
/// Its state: the table's (DS:7F21, by the spell's element x 4 and a roll) + 0Ch; a burst's is the table's.
const STATES: u32 = DS + 0x7F21;
const FLYING: u8 = 0x0C;
/// A spell's element, and the hands' pictures by it (DS:7D49, `fire.cfa`...).
const ELEMENT: usize = 0x26;
const HANDS: u32 = DS + 0x7D49;
/// `play_sound`'s thrown and burst.
const SOUND_THROWN: u8 = 7;
const SOUND_BURST: u8 = 8;
/// The moving lights: 96 words, 32 of three; a free one's x; a missile's radius.
const LIGHT_WORDS: usize = 96;
const LIGHTS_AT: u16 = 0xBB0C;
const FREE: u16 = 0x8000;
const RADIUS: u16 = 0x1F4;
/// None hit (`missile_hit`, DS:7A44), the player (its record's offset), and the first of the enemies' actors.
const NONE: u16 = 0xFFFF;
const PLAYER_HIT: u16 = 0x01A4;
/// A creature's missile (flags 800h): it flies 3Ch higher.
const FLAG_CREATURE: u16 = 0x800;
/// The program's second data segment (3276h).
const TEXT_SEGMENT: u32 = 0x32760;
/// A touch spell's blood (`+29D73`).
const TOUCH_BLOOD: u8 = 0x19;
const FIRST_ENEMY: u16 = 15;
/// The bow's arrow (`+2A06F`): its spell's place holds FFFEh (no record); its flat (`+03951`: 1Bh), its pictures'
/// scale (+16h, 400h: four times), how far ahead it was to start (+2A0E3: 200) and its sound (2).
pub(crate) const ARROW: u16 = 0xFFFE;
const ARROW_STATE: u8 = 0x1B;
const ARROW_SCALE: u16 = 0x400;
const ARROW_AHEAD: i32 = 0xC8;
pub(crate) const SOUND_ARROW: u8 = 2;

/// A missile (the type `missile`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Missile {
    pub x: u16,
    pub z: i16,
    pub y: u16,
    /// +6: its light's DS offset (0 none).
    pub light: u16,
    /// +0Ah: its angle x 2, a word's place in the sine table; negative, it no longer moves.
    pub angle: u16,
    /// +0Ch: its flat; +0Dh, the frame of it the view's at; +0Eh, the last frame | 80h (`+0FDEA`).
    pub state: u8,
    #[serde(default)]
    pub frame: u8,
    #[serde(default)]
    pub look: u8,
    pub flags: u16,
    /// +11h: the passes it has left; 0, the record is free.
    pub life: u8,
    /// +12h: its `active_spells` record (a DS offset); FFFEh, an arrow (`ARROW`).
    pub spell: u16,
    /// +16h: its pictures' scale (x /256, none at 0): an arrow's 400h, which no other missile writes again.
    #[serde(default)]
    pub scale: u16,
    /// +1Ah: passes before it moves.
    pub delay: u16,
}

/// `missiles`, how many fly, the moving lights, what a spell's wait keeps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Missiles {
    /// `missiles`.
    #[serde(default)]
    pub records: Vec<Missile>,
    /// The record thrown in the walker's pass, for the view's lists after it.
    #[serde(skip)] // not fed: set and taken in one pass
    pub launched: Option<usize>,
    /// `missile_count`.
    #[serde(default)]
    pub count: u16,
    /// `moving_lights`.
    #[serde(default)]
    pub lights: Vec<u16>,
    /// `moving_light_count`.
    #[serde(default)]
    pub light_count: u16,
    /// `spell_input_flags`: `input_flags`' low byte as the wait began.
    #[serde(default)]
    pub input_flags: u8,
    /// `weapon_type` is to be worked out again (+29D9F): the port's own, as the walker can't.
    #[serde(default)]
    pub weapon_again: bool,
}

impl Missiles {
    /// `+0E122`, as a level is set up: no moving light.
    pub(crate) fn lights_off(&mut self) {
        self.lights = vec![FREE; LIGHT_WORDS];
    }

    /// `+292BE`, in the command keys: with no missile flying, no moving light.
    pub(crate) fn lights_quiet(&mut self) {
        if self.count == 0 {
            self.light_count = 0;
            self.lights_off();
        }
    }

    /// `+0E0CA`: a free moving light: its DS offset (the count's value when all 32 are taken, as the original's SI).
    pub(crate) fn light_on(&mut self, x: u16, y: u16, radius: u16) -> u16 {
        if self.light_count == 0x20 {
            return self.light_count;
        }
        self.lights.resize(LIGHT_WORDS, FREE);
        let Some(at) = (0..LIGHT_WORDS / 3).find(|i| self.lights[i * 3] == FREE) else {
            return LIGHTS_AT + (LIGHT_WORDS as u16) * 2;
        };
        self.lights[at * 3] = x;
        self.lights[at * 3 + 1] = y;
        self.lights[at * 3 + 2] = radius;
        self.light_count += 1;
        LIGHTS_AT + (at as u16) * 6
    }

    /// `+0E0F5`: a moving light off.
    fn light_off(&mut self, light: u16) {
        self.light_count = self.light_count.saturating_sub(1);
        if let Some(word) = self.light_word(light) {
            self.lights[word] = FREE;
        }
    }

    fn light_word(&self, light: u16) -> Option<usize> {
        let word = usize::from(light.checked_sub(LIGHTS_AT)?) / 2;
        (word < self.lights.len()).then_some(word)
    }
}

/// A spell the click at a place or on the caster threw, and the moved position then (`spell_thrown`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PendingCast {
    pub spell: u16,
    pub x: u16,
    pub z: i16,
    pub y: u16,
}

/// `+0FDEA`'s +0Eh: a flat's last frame with bit 7, from its picture's count (a CFA's +0Bh).
pub(crate) fn flat_look(state: u8, flat_base: u16, level: &[u8]) -> u8 {
    let count = crate::textures::flat_picture(state, flat_base, level)
        .and_then(|p| p.get(0x0B).copied())
        .unwrap_or(1);
    (count | 0x80).wrapping_sub(1)
}

/// `missile_picture` (+2A5CA) with AX 0: the hand's picture by the spell's element, shown from its first frame (its frames
/// the delay); and a state by a roll.
fn missile_picture(weapon: &mut Weapon, random: &mut Random, element: usize) -> (u8, u8) {
    let name = crate::texts::nth_text(HANDS, element);
    let frames = crate::textures::hand_frames(&name);
    weapon.spell_shown = 0;
    weapon.spell_frames = frames;
    weapon.spell_hand = name;
    let roll = u32::from(random.word() & 1) * 2 + 1;
    (
        frames,
        rrc_runtime::original::program().bytes(STATES + (element as u32 * 4) + roll, 1)[0],
    )
}

/// `spell_wait_end` (+29D9C): the weapon back; the type worked out again after the caller's done.
fn spell_wait_end(
    missiles: &mut Missiles,
    movement: &mut Movement,
    weapon: &mut Weapon,
    status: &mut Status,
) {
    missiles.weapon_again = true;
    movement.input_flags = (movement.input_flags & 0xFF00) | u16::from(missiles.input_flags);
    weapon.kind = 0xFF;
    weapon.frame = 0x1E;
    weapon.blocked = 0;
    status.timer = 0;
}

impl Walker<'_> {
    /// `+28BE2`: whether the click that a spell waits for throws it.
    pub(crate) fn spell_click_throws(&self) -> bool {
        let record = self.spells.active_record(self.weapon.blocked);
        let Some(&target) = record.get(TARGET) else {
            return false;
        };
        let flags = u16::from_le_bytes([record[0x27], record[0x28]]);
        flags & 0x80 != 0 || target == 2 || target == 3 || target == 4
    }

    /// `spell_thrown` (+29CF0).
    pub(crate) fn spell_thrown(&mut self) {
        let spell = self.weapon.blocked;
        let record = self.spells.active_record(spell).to_vec();
        let flags = u16::from_le_bytes([record[0x27], record[0x28]]);
        if flags & 0x80 != 0 || record[TARGET] == 3 {
            // +29D0F, +29D64: at the place or on the caster, as the port's spell code is the whole game's: straight after.
            let p = &self.player.position;
            *self.pending_cast = Some(PendingCast {
                spell,
                x: p.x,
                z: p.z,
                y: p.y,
            });
            return;
        }
        self.missile_launch(spell, &record);
        spell_wait_end(self.missiles, self.movement, self.weapon, self.status);
    }

    /// `missile_launch` (+29FD2) by the player: from +29DC2's place and angle (moved_position is the player's in
    /// `move_player`; the view's middle DS:C3D6).
    fn missile_launch(&mut self, spell: u16, record: &[u8]) {
        let missiles = &mut *self.missiles;
        missiles.records.resize_with(MISSILES, Default::default);
        let Some(slot) = missiles.records.iter().position(|m| m.life == 0) else {
            unported("no free missile (ACD.EXE+29FD7 goes on past the records)");
            return;
        };
        let middle = self.level.view_rect[0].wrapping_add(self.level.view_rect[2]) >> 1;
        let off = (self.mouse.x.wrapping_sub(middle) as i16) >> 1;
        let angle = (off as u16).wrapping_add(self.player.angle) & 0x1FF;
        // +2A5CA: the hand's picture by the spell's element (its frames the delay), and a state by a roll. Element 5,
        // none (+2A5D3): state 5, no hand's picture and no roll, and DX as it came, the pointer's height the mouse
        // zones left in it (+28667, the view's zone matched in this pass for its mover to throw it), so the missile
        // hangs that less one passes (quirk `missile_no_element_held_by_pointer`).
        let element = usize::from(record[ELEMENT]);
        let (frames, state) = if element == 5 {
            let held = if rrc_runtime::keeps("missile_no_element_held_by_pointer") {
                self.mouse.pointer.get(3).copied().unwrap_or(0)
            } else {
                1
            };
            (held, 5)
        } else {
            let (frames, state) = missile_picture(self.weapon, self.random, element);
            (u16::from(frames), state)
        };
        let position = &self.player.position;
        let (x, z, y) = (position.x, position.z, position.y);
        let light = missiles.light_on(x, y, RADIUS);
        let bursts = self.spells.active_flags(spell) & 0x20 != 0;
        let m = &mut missiles.records[slot];
        m.flags = FLAG_MISSILE | if bursts { FLAG_BURSTS } else { 0 };
        m.state = state.wrapping_add(FLYING);
        m.frame = 0;
        m.look = flat_look(m.state, self.level.flat_base, self.level.inf_key());
        m.spell = spell;
        missiles.launched = Some(slot);
        m.delay = frames.wrapping_sub(1);
        m.angle = angle << 1;
        m.x = x;
        // +2A03D, and +0FDEA writes it over what +2A043 added it to: half the view's height, up.
        m.z = z.wrapping_neg() >> 1;
        m.y = y;
        m.light = light;
        m.life = LIFE;
        missiles.count = missiles.count.wrapping_add(1);
        self.played.push((SOUND_THROWN, cell_of(x, y)));
    }
}

/// `missile_launch` (+29FD2) from a creature's actor at `from` (x, z, y) turned `angle`: the first free record, flags
/// 200h | 800h | 1000h (it bursts: its active spell's +0Ah has 20h), half the actor's height up (+0FDEA's, over
/// +2A001's 3Ch and +2A043's sum); `missile_picture` (+2A5CA) with AX 1: a state by the spell's element and a roll, one frame
/// (no delay); element 5 state 5, no roll, and DX as it came, `held` (the angle's remainder, +01226's), its delay
/// that less one: the player's own bug (`missile_no_element_held_by_pointer`), which changes nothing here, as no
/// general spell that reaches (+24h above 0) is of element 5 (SPELLSG's), and a creature casts those alone; its angle
/// the actor's doubled, its light (radius 1F4h) and its look (`+0FDEA`), 1Eh passes; one more flies. The record and
/// the cell, for the view's lists and the sound thrown (7).
pub(crate) fn creature_launch(
    missiles: &mut Missiles,
    random: &mut Random,
    (flat_base, inf): (u16, &[u8]),
    (x, z, y): (u16, i16, u16),
    (angle, held): (u16, u16),
    spell: u16,
    record: &[u8],
) -> Option<(usize, u16)> {
    missiles.records.resize_with(MISSILES, Default::default);
    let Some(slot) = missiles.records.iter().position(|m| m.life == 0) else {
        unported("no free missile (ACD.EXE+29FD7 goes on past the records)");
        return None;
    };
    let element = usize::from(record.get(ELEMENT).copied().unwrap_or(0));
    let (state, frames) = if element == 5 {
        (5, held)
    } else {
        let roll = u32::from(random.word() & 1) * 2 + 1;
        (rrc_runtime::original::program().bytes(STATES + (element as u32 * 4) + roll, 1)[0], 1)
    };
    let light = missiles.light_on(x, y, RADIUS);
    let m = &mut missiles.records[slot];
    m.flags = FLAG_MISSILE | FLAG_CREATURE | FLAG_BURSTS;
    m.state = state.wrapping_add(FLYING);
    m.spell = spell;
    m.delay = frames.wrapping_sub(1);
    m.angle = angle << 1;
    m.x = x;
    // +2A001 sets 3Ch and +2A043 adds half the actor's height, up; +0FDEA writes the half over it.
    m.z = z.wrapping_neg() >> 1;
    m.y = y;
    m.frame = 0;
    m.look = flat_look(m.state, flat_base, inf);
    m.light = light;
    m.life = LIFE;
    missiles.count = missiles.count.wrapping_add(1);
    Some((slot, cell_of(x, y)))
}

/// `+2A06F` with BX 0, the bow's arrow (`+03956`): the first record whose life is 0 (the original looks on past the 12
/// with no bound), its flat 1Bh, `ARROW` for its spell, no delay, its flags kept but 800h and 1000h (it neither bursts
/// nor flies as a creature's), its pictures' scale 400h; its angle `angle` doubled, at `moved_position` (the view's
/// place, its height negated), frame 0, 1Eh passes. +2A0E3 adds 200 along its angle to x and y, which +0FDEA writes
/// over with the place the registers kept (quirk `arrow_start_ahead_lost`); no light (DI 0), its look (`+0FDEA`).
/// One more flies. The record and its cell, for the view's lists and the sound (2, `+2A105`).
pub(crate) fn arrow_launch(
    missiles: &mut Missiles,
    (flat_base, inf): (u16, &[u8]),
    (x, z, y): (u16, i16, u16),
    angle: u16,
) -> Option<(usize, u16)> {
    missiles.records.resize_with(MISSILES, Default::default);
    let Some(slot) = missiles.records.iter().position(|m| m.life == 0) else {
        unported("no free missile for an arrow (ACD.EXE+2A072 goes on past the records)");
        return None;
    };
    let m = &mut missiles.records[slot];
    m.state = ARROW_STATE;
    m.spell = ARROW;
    m.delay = 0;
    m.flags &= !(FLAG_CREATURE | FLAG_BURSTS);
    m.scale = ARROW_SCALE;
    m.angle = angle << 1;
    (m.x, m.z, m.y) = (x, z.wrapping_neg(), y);
    if !rrc_runtime::keeps("arrow_start_ahead_lost") {
        let ahead = |at: u16| ((ARROW_AHEAD * i32::from(sine(at >> 1))) >> 16) as u16;
        m.x = m.x.wrapping_add(ahead(m.angle));
        m.y = m.y.wrapping_add(ahead(m.angle.wrapping_add(0x100)));
    }
    m.frame = 0;
    m.life = LIFE;
    m.light = 0;
    m.look = flat_look(m.state, flat_base, inf);
    let cell = cell_of(m.x, m.y);
    missiles.count = missiles.count.wrapping_add(1);
    Some((slot, cell))
}

/// `+0FCB9`: a platform's bottom (`box_heights` by the cell's high byte's low 3 bits, the outdoors' further on) and top
/// (that plus DS:CBC4's, `box_heights` from its 24th word, by its next 4).
pub(crate) fn platform(heights: &[u16], flags: &crate::Flags, high: u8) -> (u16, u16) {
    let mut at = usize::from(high & 7);
    if flags.world & 4 != 0 {
        at += 8;
        if flags.world2 & 0x200 != 0 {
            at += 8;
        }
    }
    let bottom = heights.get(at).copied().unwrap_or_else(|| {
        crate::unported("a missile's height past its table: the original reads on (missiles)");
        0
    });
    let mut at = usize::from((high >> 3) & 0xF);
    if flags.world2 & 0x200 != 0 {
        at += 0x10;
    }
    let rise = heights.get(24 + at).copied().unwrap_or_else(|| {
        crate::unported("a missile's rise past its table: the original reads on (missiles)");
        0
    });
    (bottom, bottom.wrapping_add(rise))
}

/// The BX `+0FCB9` leaves: its rise's byte offset in DS:CBC4 (the high byte's bits 3 to 6, doubled, the outdoors' 20h
/// on).
fn platform_index(flags: &crate::Flags, high: u8) -> u16 {
    let at = u16::from((high >> 3) & 0xF) << 1;
    if flags.world2 & 0x200 != 0 { at + 0x20 } else { at }
}

/// `+2A11E`: a place's cell's offset in the map.
fn cell_of(x: u16, y: u16) -> u16 {
    (y >> 7 << 8) | (x >> 7 << 1)
}

/// `+28CE7`: whether an actor (of the 23 `actor_cells`) is in the cell `key`; `missile_hit` (DS:7A44) left its index,
/// or FFFFh. Every call writes it: a creature's step (`+020DC`), a citizen's walk (`+026D1`), a free cell's search
/// (`+01B5D`), the pit's click (`+28AD4`) and a missile's step (`+2A293`), so a creature's missile stopped at a wall
/// strikes what the last of them left (quirk `creature_missile_wall_strikes_player`).
pub(crate) fn actor_in_cell(actor_cells: &[u16], key: u16, missile_hit: &mut u16) -> bool {
    let hit = actor_cells.iter().take(23).position(|&c| c == key);
    *missile_hit = hit.map_or(NONE, |h| h as u16);
    hit.is_some()
}

impl Arena {
    /// `missiles_step` (+2A131): the sounds it makes come back for the pass's order.
    pub(crate) fn missiles_step(&mut self, listed: &mut Vec<Listing>, tick: &Tick) -> Vec<(u8, u16)> {
        let mut played = Vec::new();
        for i in 0..self.missiles.records.len().min(MISSILES) {
            let m = &mut self.missiles.records[i];
            if m.life == 0 {
                continue;
            }
            if m.delay != 0 {
                m.delay -= 1;
                continue;
            }
            m.life -= 1;
            if m.life == 0 {
                // +2A153: an arrow has no light to let go of.
                let (light, arrow) = (m.light, m.spell == ARROW);
                if !arrow {
                    self.missiles.light_off(light);
                }
                self.missiles.count = self.missiles.count.wrapping_sub(1);
                continue;
            }
            if (m.angle as i16) >= 0 && self.missile_flies(i, &mut played, tick) {
                continue;
            }
            // +2A1A7: the light where it is now; `+0FDEA`: in the view's lists.
            let flats = (self.level.flat_base, self.level.inf_key().to_vec());
            let m = &mut self.missiles.records[i];
            m.look = flat_look(m.state, flats.0, &flats.1);
            let (x, y, light, arrow) = (m.x, m.y, m.light, m.spell == ARROW);
            if m.life != 0 {
                listed.push(Listing {
                    effect: false,
                    missile: true,
                    index: i,
                    cell: (x >> 7, y >> 7),
                    layer: 0,
                });
                // +2A1B2: an arrow's light isn't moved.
                if !arrow && let Some(word) = self.missiles.light_word(light) {
                    self.missiles.lights[word] = x;
                    self.missiles.lights[word + 1] = y;
                }
            }
        }
        played
    }

    /// A missile's record as the view's lists hold it (`+0BFC0`).
    pub(crate) fn missile_shown(&self, i: usize) -> crate::Shown {
        let m = &self.missiles.records[i];
        crate::Shown {
            cell: (m.x >> 7, m.y >> 7),
            record: crate::Actor {
                x: m.x,
                z: m.z,
                y: m.y,
                state: m.state,
                frame: m.frame,
                look: m.look,
                flags: m.flags,
                scale: m.scale,
                ..crate::Actor::default()
            },
            race: 0,
            effect: false,
            missile: true,
            index: i,
            layer: None,
        }
    }

    /// Its two moves. True when it stopped.
    fn missile_flies(&mut self, i: usize, played: &mut Vec<(u8, u16)>, tick: &Tick) -> bool {
        for _ in 0..STEPS {
            let m = &mut self.missiles.records[i];
            let along = |at: u16| ((STEP * i32::from(sine(at >> 1))) >> 16) as u16;
            m.x = m.x.wrapping_add(along(m.angle));
            m.y = m.y.wrapping_add(along(m.angle.wrapping_add(0x100)));
            if self.missile_blocked(i) {
                self.missile_stopped(i, played, tick);
                return true;
            }
        }
        false
    }

    /// `missile_blocked` (+2A279): an actor in its cell (+28CE7: `missile_hit` the actor), an enemy's stopping it,
    /// or the position not free (+0F4EB). A creature's (flags 800h): the position not free (`missile_hit` left as
    /// it was: quirk `creature_missile_wall_strikes_player`), else `missile_hit` the player, stopped in its cell.
    fn missile_blocked(&mut self, i: usize) -> bool {
        let m = &self.missiles.records[i];
        let (x, z, y) = (m.x, m.z, m.y);
        let cell = cell_of(x, y);
        if m.flags & FLAG_CREATURE != 0 {
            let (taken, bx) = self.position_test(x, z, y);
            if taken {
                if !rrc_runtime::keeps("creature_missile_wall_strikes_player") {
                    self.missile_hit = NONE;
                }
                return true;
            }
            self.missile_hit = PLAYER_HIT;
            // +2A2C9: the player's cell against BX as +0F4EB left it, the cell only through some cells.
            let compared = if rrc_runtime::keeps("creature_missile_cell_lost") { bx } else { cell };
            return compared == self.player.cell;
        }
        actor_in_cell(&self.actor_cells, cell, &mut self.missile_hit);
        if self.missile_hit != NONE && self.missile_hit >= FIRST_ENEMY {
            return true;
        }
        self.position_taken(x, z, y)
    }

    /// `+0F4EB`: whether a thing at this place can't be there: by its cell (`map_cell`): empty, not; a wall's with
    /// no platform, it can't; a platform's, between its bottom and top (`+0FCB9`); a high-bit cell: an open door's
    /// and a flat that isn't solid, it can.
    fn position_taken(&self, x: u16, z: i16, y: u16) -> bool {
        self.position_test(x, z, y).0
    }

    /// `+0F4EB` with the BX it leaves when the place is free: the cell's offset (`map_cell`'s), but an open door's
    /// (A, B) pops its saved AX and BX swapped (+0F518, +0F526), leaving `map_cell`'s AX, the x's cell doubled; and
    /// a platform's free height leaves `+0FCB9`'s index of its top (quirk `creature_missile_cell_lost`).
    fn position_test(&self, x: u16, z: i16, y: u16) -> (bool, u16) {
        let offset = cell_of(x, y);
        let Some(map) = self.map.as_deref() else {
            return (false, offset);
        };
        let at = usize::from(y >> 7) << 7 | usize::from(x >> 7);
        let cell = map.get(at).copied().unwrap_or_else(|| {
            crate::unported(
                "a missile past the map: the original reads on in its segment (missiles)",
            );
            0
        });
        if cell == 0 {
            return (false, offset);
        }
        if cell & 0x8000 == 0 {
            let (low, high) = (cell as u8, (cell >> 8) as u8);
            if low == high {
                return (true, offset);
            }
            let (bottom, top) = self.platform(high);
            let height = (z as u16).wrapping_neg();
            return (height >= bottom && height <= top, platform_index(&self.flags, high));
        }
        match cell >> 12 {
            9 => (cell & 0x100 == 0, offset),
            0xB | 0xA => (cell & 0xE00 == 0, (x >> 7) << 1),
            8 => {
                let flat = (cell & 0xFF).wrapping_add(self.level.flat_base);
                let at = usize::from(flat) * 5 + 3;
                (self.level.flats.get(at).is_none_or(|f| f & 1 != 0), offset)
            }
            _ => (true, offset),
        }
    }

    /// `+0FCB9`: a platform's bottom (`box_heights` by the cell's high byte's low 3 bits, the outdoors' further
    /// on) and top (that plus DS:CBC4's by its next 4).
    pub(crate) fn platform(&self, high: u8) -> (u16, u16) {
        platform(&self.level.box_heights, &self.flags, high)
    }

    /// `+2A1D1`: it stops: one less. Not bursting, its light off, or an arrow stopped by an enemy in its cell
    /// (`missile_blocked`'s AX 1) strikes it (`+2A258`). Bursting (+2A1FB): its sound, the middle of its cell, 10 up,
    /// the burst's state (the flying's less 0Ch) for as many passes as that picture has frames, one more again.
    fn missile_stopped(&mut self, i: usize, played: &mut Vec<(u8, u16)>, tick: &Tick) {
        let flats = (self.level.flat_base, self.level.inf_key().to_vec());
        let m = &mut self.missiles.records[i];
        self.missiles.count = self.missiles.count.wrapping_sub(1);
        m.life = 0;
        if m.flags & FLAG_BURSTS == 0 {
            if m.spell == ARROW {
                if self.missile_hit != NONE && self.missile_hit >= FIRST_ENEMY {
                    self.arrow_hit(played, tick);
                }
                return;
            }
            let light = m.light;
            self.missiles.light_off(light);
            return;
        }
        played.push((SOUND_BURST, cell_of(m.x, m.y)));
        m.x = (m.x & 0xFF80) + 0x40;
        m.y = (m.y & 0xFF80) + 0x40;
        m.z = m.z.wrapping_sub(0x0A);
        m.state = m.state.wrapping_sub(FLYING);
        let frames = crate::textures::flat_picture(m.state, flats.0, &flats.1)
            .and_then(|p| p.get(0x0B).copied())
            .unwrap_or(1);
        m.life = (frames & 0x7F).wrapping_sub(1);
        m.frame = 0;
        m.look = m.life;
        m.angle = 0xFFFF;
        let (spell, at) = (m.spell, (m.x, m.y));
        self.missiles.count = self.missiles.count.wrapping_add(1);
        self.missile_struck(spell, at, played);
    }

    /// `+2A258`: an arrow struck the enemy `missile_hit` names (its byte, by 1Ch from DS:0AB3: DS:0C57 on, an enemy):
    /// the player attacks it as a swing does (`+03B6D`, `Attack::attack`, with the bow's weapon type). Within the
    /// blow, the bow broken (`+2AC2B`) and a capture job's person beaten (`+2B1ED`), as a swing's are, the sounds so
    /// far played before; the view not drawn yet, a box goes over the last pass's.
    fn arrow_hit(&mut self, played: &mut Vec<(u8, u16)>, tick: &Tick) {
        let actor = usize::from(self.missile_hit as u8);
        let (mut capture, mut broken) = (None, None);
        crate::attack::Attack {
            player: &mut self.player.record,
            player_flags: &mut self.player.flags,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            actors: &mut self.actors,
            hit_effects: &mut self.hit_effects,
            random: &mut self.random,
            attack_cooldown: &mut self.weapon.attack_cooldown,
            weapon_type: self.weapon.r#type,
            week_bonus: self.player.week_bonus,
            flats: (self.level.flat_base, self.level.inf_key()),
            played,
            cell: self.player.cell,
            status: &mut self.spells.status,
            saved: &mut self.saved,
            effect: &mut self.effect,
            creature_segment: self.spells.creature_segment,
            interface_stale: &mut self.interface.stale,
            timers: &mut self.spells.timers,
            map: self.map.as_deref().unwrap_or(&[]),
            palace_jobs: &mut self.jobs.palace,
            status_line: &mut self.status,
            capture: &mut capture,
            broken: &mut broken,
            page_there: &mut self.creating.page_there,
        }
        .attack(actor);
        if broken.is_some() || capture.is_some() {
            for (id, cell) in std::mem::take(played) {
                self.play_sound(id, cell, tick);
            }
        }
        if let Some(at) = broken {
            self.item_breaks(tick, at, false);
        }
        if let Some(defender) = capture {
            self.person_captured(tick, defender);
        }
    }

    /// `+2A6A8`: what it struck: none, nothing; an enemy (by `missile_hit`) its spell's effects (`spell_apply`). The
    /// spells on all around aren't ported.
    fn missile_struck(&mut self, spell: u16, at: (u16, u16), played: &mut Vec<(u8, u16)>) {
        let record = self.spells.active_record(spell).to_vec();
        if matches!(record.get(TARGET), Some(3 | 4)) {
            let targets = self.spell_area(at.0, at.1);
            self.spell_apply(spell, &record, &targets, played);
            return;
        }
        if self.missile_hit == PLAYER_HIT {
            // +2A6F2: on the player (DS:0D5C its record).
            self.spell_apply(spell, &record, &[Target::Player], played);
            return;
        }
        if self.missile_hit == NONE || self.missile_hit < FIRST_ENEMY {
            return;
        }
        let enemy = usize::from(self.missile_hit - FIRST_ENEMY);
        self.spell_apply(spell, &record, &[Target::Enemy(enemy)], played);
    }

    /// `+2D6A9`: what's around a place: the player first, if in the 21 cells about it (DS:8451: offsets in the map's
    /// words), then each of the 8 enemies there, not gone and not dead.
    fn spell_area(&self, x: u16, y: u16) -> Vec<Target> {
        let centre = cell_of(x, y);
        let around = rrc_runtime::original::program().u16s(DS + 0x8451, 21);
        let near = |cell: u16| {
            around
                .iter()
                .any(|&offset| centre.wrapping_add(offset) == cell)
        };
        let mut targets = Vec::new();
        if near(self.player.cell) {
            targets.push(Target::Player);
        }
        for enemy in 0..8 {
            let a = &self.actors[usize::from(FIRST_ENEMY) + enemy];
            if a.flags & 0x4000 == 0 && a.state != 0xC5 && near(cell_of(a.x, a.y)) {
                targets.push(Target::Enemy(enemy));
            }
        }
        targets
    }

    /// `spell_thrown`'s other two: target 3 (+29D25: the hand, its sound at the player's cell, all around the moved
    /// position) and flags 80h (+29D64: on the caster).
    pub(crate) fn spell_at_place(&mut self, cast: PendingCast, tick: &Tick) {
        let PendingCast { spell, x, z, y } = cast;
        let record = self.spells.active_record(spell).to_vec();
        self.cast_place = (x, z, y);
        let mut played = Vec::new();
        if record[TARGET] == 3 {
            // +29D11: an active record's +14h at or over 0 would put it at what that names (+29D18); its writers are
            // spell_begin's FFFFh (+29E07) and a creature's cast's FFFEh (+29E67) alone, so it is never taken.
            let element = usize::from(record[ELEMENT]);
            if element != 5 {
                missile_picture(&mut self.weapon, &mut self.random, element);
            }
            played.push((SOUND_BURST, self.player.cell));
            let targets = self.spell_area(x, y);
            self.spell_apply(spell, &record, &targets, &mut played);
        } else {
            self.spell_apply(spell, &record, &[Target::Player], &mut played);
        }
        self.spell_thrown_end(played, tick);
    }

    fn spell_thrown_end(&mut self, played: Vec<(u8, u16)>, tick: &Tick) {
        spell_wait_end(
            &mut self.missiles,
            &mut self.movement,
            &mut self.weapon,
            &mut self.status,
        );
        if std::mem::take(&mut self.missiles.weapon_again) {
            self.weapon_type();
        }
        self.step_sounds(played, tick);
    }

    /// Wanderlight (+29F60): a missile of flags 200h from the moved position along the player's angle, with a light of
    /// its number's strength; its sound; another missile counted.
    pub(crate) fn wanderlight(&mut self, word: u16) {
        let radius = (word << 8).wrapping_add(0x64);
        let (x, z, y) = self.cast_place;
        let angle = self.player.angle;
        let missiles = &mut self.missiles;
        missiles.records.resize_with(MISSILES, Default::default);
        let Some(slot) = missiles.records.iter().position(|m| m.life == 0) else {
            unported("no free missile (ACD.EXE+29F6A goes on past the records)");
            return;
        };
        let light = missiles.light_on(x, y, radius);
        let m = &mut missiles.records[slot];
        m.flags = FLAG_MISSILE;
        m.state = 0x16;
        m.frame = 0;
        m.look = flat_look(0x16, self.level.flat_base, self.level.inf_key());
        m.spell = 1;
        m.angle = angle << 1;
        m.x = x;
        m.z = z.wrapping_neg() >> 1;
        m.y = y;
        m.light = light;
        m.life = LIFE;
        missiles.count = missiles.count.wrapping_add(1);
        self.harm_played.push((SOUND_THROWN, cell_of(x, y)));
        let shown = self.missile_shown(slot);
        self.shown.push(shown);
    }

    /// `+1F4C6`, in the command keys: the view's pick is an enemy. Within a cell (`+20042`), a spell that waits is thrown
    /// at it: a touch spell's blood on it (`+027E5`) and its effects (`+29D6D`). Else its name in the status line; and a
    /// dead one in reach (`+2998C`, +29B3D) gives what it had. True when its list waits.
    pub(crate) fn creature_picked(&mut self, pick: u16, tick: &Tick) -> bool {
        let actor = usize::from((pick - 0x0AB3) / 0x1C);
        let (x, y, data) = {
            let a = &self.actors[actor];
            (a.x, a.y, a.data)
        };
        // `moved_position` (DS:C3D0, C3D4), the view's place: the reach is measured from it.
        let (px, py) = (self.moved.x, self.moved.y);
        let (a, b) = (
            ((x >> 7) as i16 - (px >> 7) as i16).unsigned_abs(),
            ((y >> 7) as i16 - (py >> 7) as i16).unsigned_abs(),
        );
        let (short, long) = if a <= b { (a, b) } else { (b, a) };
        if (short >> 2) + long <= 1 && self.weapon.blocked != 0 {
            self.spell_touched(actor, tick);
            return false;
        }
        let name = self
            .creatures
            .as_deref()
            .and_then(|c| c.get(usize::from(data / 1054)))
            .map_or_else(String::new, |c| {
                if c.flags & 0x1000 != 0 {
                    crate::texts::nth_text(TEXT_SEGMENT + 0x465D, usize::from(c.race))
                } else {
                    crate::texts::nth_text(DS + 0x2A62, usize::from(c.class & 0x1F))
                }
            });
        self.status_formatted(format!("You see a {name}...").into_bytes(), 0x0F);
        let a = &self.actors[actor];
        if crate::combat::distance(x.wrapping_sub(px), y.wrapping_sub(py)) <= 0xE6
            && a.flags & 0x4000 == 0
            && (a.state == 0xC5
                || a.state
                    == self
                        .level
                        .gone_state
                        .wrapping_add(self.level.flat_base as u8))
        {
            return self.body_clicked(actor, tick);
        }
        false
    }

    /// `spell_thrown` with a target (+29D6D). The same click's view mover (+28BE2) has thrown any spell that a click
    /// throws before the command keys pick the enemy (spellnoelementnear), so only a touch's waits here, unless a
    /// click mode (+289DE's Passwall, Pitfalls, a lock) took the click first.
    fn spell_touched(&mut self, actor: usize, tick: &Tick) {
        let spell = self.weapon.blocked;
        let record = self.spells.active_record(spell).to_vec();
        if record[TARGET] != 1 {
            unported(
                "a spell other than a touch's waiting as an enemy within a cell is clicked: a click mode took the \
                 view's click (ACD.EXE+29D0A)",
            );
            return;
        }
        let (x, y) = (self.actors[actor].x, self.actors[actor].y);
        let flats = (self.level.flat_base, self.level.inf_key().to_vec());
        crate::attack::blood(
            &mut self.hit_effects,
            (x, y),
            actor,
            TOUCH_BLOOD,
            (flats.0, &flats.1),
        );
        let mut played = Vec::new();
        self.spell_apply(
            spell,
            &record,
            &[Target::Enemy(actor - usize::from(FIRST_ENEMY))],
            &mut played,
        );
        self.spell_thrown_end(played, tick);
    }
}
