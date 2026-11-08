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

use crate::movement::{Walker, sine};
use crate::spells::TARGET;
use crate::{Arena, unported};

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
/// None hit (`missile_hit`, DS:7A44), and the first of the enemies' actors.
const NONE: u16 = 0xFFFF;
const FIRST_ENEMY: u16 = 15;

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
    /// +0Ch: its flat.
    pub state: u8,
    pub flags: u16,
    /// +11h: the passes it has left; 0, the record is free.
    pub life: u8,
    /// +12h: its `active_spells` record (a DS offset).
    pub spell: u16,
    /// +1Ah: passes before it moves.
    pub delay: u16,
}

/// `missiles`, how many fly, the moving lights, what a spell's wait keeps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Missiles {
    /// `missiles`.
    #[serde(default)]
    pub records: Vec<Missile>,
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
    fn light_on(&mut self, x: u16, y: u16, radius: u16) -> u16 {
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
        let record = self.spells.active_record(spell);
        let flags = u16::from_le_bytes([record[0x27], record[0x28]]);
        if flags & 0x80 != 0 || record[TARGET] == 3 {
            unported("a spell at the place clicked (ACD.EXE+29D0F, +29D64)");
        } else {
            self.missile_launch(spell, &record);
        }
        // +29D9C.
        self.missiles.weapon_again = true;
        self.movement.input_flags =
            (self.movement.input_flags & 0xFF00) | u16::from(self.missiles.input_flags);
        self.weapon.kind = 0xFF;
        self.weapon.frame = 0x1E;
        self.weapon.blocked = 0;
        self.status.timer = 0;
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
        // +2A5CA: the hand's picture by the spell's element (its frames the delay), and a state by a roll.
        let element = usize::from(record[ELEMENT]);
        if element == 5 {
            unported("a thrown spell of element 5 (ACD.EXE+2A5D3)");
            return;
        }
        let name = crate::texts::nth_text(HANDS, element);
        let frames = crate::textures::hand_frames(&name);
        self.weapon.spell_shown = 0;
        self.weapon.spell_frames = frames;
        let roll = u32::from(self.random.word() & 1) * 2 + 1;
        let state = rrc_runtime::original::program().bytes(STATES + (element as u32 * 4) + roll, 1)[0];
        let position = &self.player.position;
        let (x, z, y) = (position.x, position.z, position.y);
        let light = missiles.light_on(x, y, RADIUS);
        let bursts = self.spells.active_flags(spell) & 0x20 != 0;
        let m = &mut missiles.records[slot];
        m.flags = FLAG_MISSILE | if bursts { FLAG_BURSTS } else { 0 };
        m.state = state.wrapping_add(FLYING);
        m.spell = spell;
        m.delay = u16::from(frames).wrapping_sub(1);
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
    let bottom = heights.get(at).copied().unwrap_or(0);
    let mut at = usize::from((high >> 3) & 0xF);
    if flags.world2 & 0x200 != 0 {
        at += 0x10;
    }
    let rise = heights.get(24 + at).copied().unwrap_or(0);
    (bottom, bottom.wrapping_add(rise))
}

/// `+2A11E`: a place's cell's offset in the map.
fn cell_of(x: u16, y: u16) -> u16 {
    (y >> 7 << 8) | (x >> 7 << 1)
}

impl Arena {
    /// `missiles_step` (+2A131): the sounds it makes come back for the pass's order.
    pub(crate) fn missiles_step(&mut self) -> Vec<(u8, u16)> {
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
                let light = m.light;
                self.missiles.light_off(light);
                self.missiles.count = self.missiles.count.wrapping_sub(1);
                continue;
            }
            if (m.angle as i16) >= 0 && self.missile_flies(i, &mut played) {
                continue;
            }
            // +2A1A7: the light where it is now.
            let m = &self.missiles.records[i];
            let (x, y, light) = (m.x, m.y, m.light);
            if m.life != 0
                && let Some(word) = self.missiles.light_word(light)
            {
                self.missiles.lights[word] = x;
                self.missiles.lights[word + 1] = y;
            }
        }
        played
    }

    /// Its two moves. True when it stopped.
    fn missile_flies(&mut self, i: usize, played: &mut Vec<(u8, u16)>) -> bool {
        for _ in 0..STEPS {
            let m = &mut self.missiles.records[i];
            let along = |at: u16| ((STEP * i32::from(sine(at >> 1))) >> 16) as u16;
            m.x = m.x.wrapping_add(along(m.angle));
            m.y = m.y.wrapping_add(along(m.angle.wrapping_add(0x100)));
            if self.missile_blocked(i) {
                self.missile_stopped(i, played);
                return true;
            }
        }
        false
    }

    /// `missile_blocked` (+2A279): an actor in its cell (+28CE7: `missile_hit` the actor), an enemy's stopping it,
    /// or the position not free (+0F4EB).
    fn missile_blocked(&mut self, i: usize) -> bool {
        let m = &self.missiles.records[i];
        let (x, z, y) = (m.x, m.z, m.y);
        let cell = cell_of(x, y);
        let hit = self.actor_cells.iter().take(23).position(|&c| c == cell);
        self.missile_hit = hit.map_or(NONE, |h| h as u16);
        if self.missile_hit != NONE && self.missile_hit >= FIRST_ENEMY {
            return true;
        }
        self.position_taken(x, z, y)
    }

    /// `+0F4EB`: whether a thing at this place can't be there: by its cell (`map_cell`): empty, not; a wall's with
    /// no platform, it can't; a platform's, between its bottom and top (`+0FCB9`); a high-bit cell: an open door's
    /// and a flat that isn't solid, it can.
    fn position_taken(&self, x: u16, z: i16, y: u16) -> bool {
        let Some(map) = self.map.as_deref() else {
            return false;
        };
        let at = usize::from(y >> 7) << 7 | usize::from(x >> 7);
        let cell = map.get(at).copied().unwrap_or(0);
        if cell == 0 {
            return false;
        }
        if cell & 0x8000 == 0 {
            let (low, high) = (cell as u8, (cell >> 8) as u8);
            if low == high {
                return true;
            }
            let (bottom, top) = self.platform(high);
            let height = (z as u16).wrapping_neg();
            return height >= bottom && height <= top;
        }
        match cell >> 12 {
            9 => cell & 0x100 == 0,
            0xB | 0xA => cell & 0xE00 == 0,
            8 => {
                let flat = (cell & 0xFF).wrapping_add(self.level.flat_base);
                let at = usize::from(flat) * 5 + 3;
                self.level.flats.get(at).is_none_or(|f| f & 1 != 0)
            }
            _ => true,
        }
    }

    /// `+0FCB9`: a platform's bottom (`box_heights` by the cell's high byte's low 3 bits, the outdoors' further
    /// on) and top (that plus DS:CBC4's by its next 4).
    pub(crate) fn platform(&self, high: u8) -> (u16, u16) {
        platform(&self.level.box_heights, &self.flags, high)
    }

    /// `+2A1D1`: it stops: one less. Bursting (+2A1FB): its sound, the middle of its cell, 10 up, the burst's state
    /// (the flying's less 0Ch) for as many passes as that picture has frames, one more again.
    fn missile_stopped(&mut self, i: usize, played: &mut Vec<(u8, u16)>) {
        let flats = (self.level.flat_base, self.level.file_name.clone());
        let m = &mut self.missiles.records[i];
        self.missiles.count = self.missiles.count.wrapping_sub(1);
        m.life = 0;
        if m.flags & FLAG_BURSTS == 0 {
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
        m.angle = 0xFFFF;
        let spell = m.spell;
        self.missiles.count = self.missiles.count.wrapping_add(1);
        self.missile_struck(spell, played);
    }

    /// `+2A6A8`: what it struck: none, nothing; an enemy (by `missile_hit`) its spell's effects (`spell_apply`). The
    /// spells on all around aren't ported.
    fn missile_struck(&mut self, spell: u16, played: &mut Vec<(u8, u16)>) {
        let record = self.spells.active_record(spell).to_vec();
        if matches!(record.get(TARGET), Some(3 | 4)) {
            unported("a spell's burst on all around (ACD.EXE+2D6A9)");
            return;
        }
        if self.missile_hit == NONE || self.missile_hit < FIRST_ENEMY {
            return;
        }
        let enemy = usize::from(self.missile_hit - FIRST_ENEMY);
        self.spell_apply(spell, &record, crate::spell_effects::Target::Enemy(enemy), played);
    }
}
