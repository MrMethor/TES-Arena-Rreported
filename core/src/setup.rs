//! The world set up for play (`+22946`): after a game is loaded (`+2631B`), and as the game starts. Its
//! defaults (the doors' and steps' sounds, the view's distance from the detail, world_loop's task lists, the
//! weapon drawn none, the frame count 0), then the player's cell from the view's place, and the player
//! moved to its cell's middle if they stand in a door or wall (`+02631`). And the level's creatures' class
//! (`+19FBE`), which a load sets up again.

use crate::Arena;

/// The doors' sounds as a dungeon starts (`+229FF`..`+22A36`): as one shuts, goes its way out of reach, and opens,
/// by the door's kind.
const DOOR_SHUT_SOUNDS: [u8; 4] = [5, 0xFF, 0xFF, 0xFF];
const DOOR_MOVING_SOUNDS: [u8; 4] = [0xFF, 0x0E, 0x0F, 0xFF];
const DOOR_SOUNDS: [u8; 4] = [6, 0x0E, 0x0F, 0xFF];

impl Arena {
    /// `+22946`: the cell's message gone, DS:680F 0, the frame count 0; with `player_state` & 4, a load inside
    /// it (`+2295E`, not ported); outdoors with all 8 enemies' records gone (`+25E86`), `+017F9` (the citizens' pictures);
    /// DS:0D39 | 80h; without `player_state` & 800h, the music and the texts let go (`+0068A`); `world_flags2` |
    /// 42h; an awake creature's height factor C8h (DS:D434, the port's constant); no weapon drawn; world_loop's
    /// task lists (DS:C3A4.., DS:CD1A..: the port's passes run them); `world_flags` & FF7Fh; the doors' and the
    /// steps' sounds; the view's distance the detail; DS:C396 800h, DS:8848 0; `walk_accel` 0; `world_flags2` |
    /// 400h; the player's cell from the view's place; `+02631`.
    pub(crate) fn world_setup(&mut self) {
        self.message.timer = 0;
        self.crime.timer = 0;
        self.clock.frames = 0;
        // +2295E: with player_state & 4, a load from the main menu, saveengn_read here (the port's `read_slot`),
        // the bit cleared, DS:BA78 0 (unmapped) and the light's time from the game read (+016F7).
        if self.player.state & 4 != 0 {
            self.player.state &= !4;
            crate::calendar::light(&mut self.clock, self.level.noon_light != 0);
        }
        // +017F9 outdoors with every enemy gone: the citizens' pictures read (DS:6270's offsets), the presentation's.
        if self.flags.world & 4 != 0 && self.enemies_gone() == 8 {
            self.level.people_pictures.clear();
            self.level.citizens_over = true;
        }
        if self.player.state & 0x800 == 0 {
            // +0068A: the music's level none, the texts shown none, the sky's colours' file and step and the
            // dither's file none (DS:3C85, 3C8B, 3C89), the light's step none, then `+22D68` (the sky's colours,
            // outdoors: read again, from the step none, which the light by the hour sets again).
            self.music.level = 0xFF;
            self.music.playing = 0xFFFF;
            self.town.light_step = 0xFFFF;
            self.town.sky_file = 0xFFFF;
            self.town.sky_step = 0xFFFF;
            self.town.sky_dither = 0xFFFF;
            self.sky_colours();
        }
        self.flags.world2 |= 0x42;
        self.weapon.kind = 0xFF;
        // +22A63: world_loop's level task `dungeon_loaded` (DS:C3B0; the port's passes run the others).
        self.level_task = 0x4632;
        self.flags.world &= 0xFF7F;
        self.level.door_shut_sounds = DOOR_SHUT_SOUNDS.to_vec();
        self.level.door_moving_sounds = DOOR_MOVING_SOUNDS.to_vec();
        self.level.door_sounds = DOOR_SOUNDS.to_vec();
        self.steps.sound = 0;
        // +22A40, a byte nothing reads but a save.
        self.saved.set_game_bytes(0xC3C5, &[1]);
        self.sight.distance = self.settings.detail;
        // +22A9F.
        self.sight.light_reach = 0x800;
        self.water_flags = 0;
        self.movement.accel = 0;
        self.flags.world2 |= 0x400;
        let (x, y) = (self.moved.x, self.moved.y);
        self.player.cell = (y >> 7 << 8) | (x >> 7 << 1);
        self.into_cell_middle();
    }

    /// `+25E86`: how many of the 8 enemies' actors are gone (`flags` & 4000h).
    pub(crate) fn enemies_gone(&self) -> usize {
        let enemies = self.actors.get(crate::creatures::ENEMIES..).unwrap_or(&[]);
        enemies
            .iter()
            .take(8)
            .filter(|a| a.flags & 0x4000 != 0)
            .count()
    }

    /// `+02631`: standing (the view's height not below 0) where the map's cell is a door or wall (its two bytes
    /// the same, not 0), the player and the view moved to the middle of the first empty cell around it
    /// (`+02675`), if there is one.
    pub(crate) fn into_cell_middle(&mut self) {
        if self.moved.z < 0 {
            return;
        }
        let map = self.map.as_deref().unwrap_or(&[]);
        let word = |cell: u16| map.get(usize::from(cell / 2)).copied().unwrap_or(0);
        let here = word(self.player.cell);
        if here == 0 || here >> 8 != here & 0xFF {
            return;
        }
        let around = rrc_runtime::original::program().i16s(NEIGHBOURS, 9);
        let Some(cell) = around
            .iter()
            .map(|&d| self.player.cell.wrapping_add(d as u16))
            .find(|&c| word(c) == 0)
        else {
            return;
        };
        let x = ((cell >> 1) & 0x7F) << 7 | 0x40;
        let y = (cell >> 8) << 7 | 0x40;
        self.moved.x = x;
        self.moved.y = y;
        self.player.position.x = x;
        self.player.position.y = y;
    }
}

impl Arena {
    /// `+19FBE`: the level's creatures' class, from the first record's race (2Ah, the final boss: `+1A814` on it, then
    /// as 18h) and flags: the level's ambient sound (a monster's, by race, DS:2BF2; none else) and
    /// DS:0FF3 (by race, DS:2C0A); no enemies in use; then `+1A452` and `+25CA0`: by the record of the first enemy
    /// actor not gone (`+25E10`; the first record with none), a monsters' level (its flags 1000h) marks the eight
    /// enemies' actors as monsters' (flags 8000h; its kind's name copied into the text buffer, DS:0FFF 1, its
    /// pictures read from page 34h and its sound loaded: the presentation's, which picks them by the kind's name); a
    /// people's (`+1A473`) names that record's people (`+26C83`, its +7 the gender, as the save carried it), puts its
    /// flags' 400h and 800h on all eight records (`+1A4AF`) and clears the actors' 8000h (`+25CA0` with AL 1, the
    /// pictures by the names, `+01AF9`); `active_enemies` 1 if one of the 8 enemies' actors isn't gone, else 0.
    pub(crate) fn creature_class(&mut self, tick: &rrc_runtime::Tick) {
        let Some(first) = self.creatures.as_ref().and_then(|c| c.first()) else {
            return;
        };
        let (flags, mut race) = (first.flags, u32::from(first.race));
        if race == 0x2A {
            // +19FE0: `+1A814` on the first record (DI 0).
            if let Some(first) = self.creatures.as_mut().and_then(|c| c.first_mut()) {
                crate::wake::boss_made(&mut self.spells.timers, first, 0);
            }
            race = 0x18;
        }
        let at = race.wrapping_sub(1);
        let program = rrc_runtime::original::program();
        self.level.ambient_sound = if flags & 0x1000 != 0 {
            program.bytes(AMBIENT_SOUNDS + at, 1)[0] as i8
        } else {
            -1
        };
        self.counts.enemies_in_use = 0;
        let enemies = crate::creatures::ENEMIES;
        let named = (0..8)
            .find(|&i| {
                self.actors
                    .get(enemies + i)
                    .is_some_and(|a| a.flags & 0x4000 == 0)
            })
            .unwrap_or(0);
        let monsters = self
            .creatures
            .as_ref()
            .and_then(|c| c.get(named))
            .is_some_and(|r| r.flags & 0x1000 != 0);
        if monsters {
            self.level.creature_kind = self.creatures.as_ref().and_then(|c| c.get(named)).map(|r| r.race);
            if let Some(race) = self.level.creature_kind {
                self.texts_first = crate::creature_name_first(race);
            }
            self.level.citizens_over = false;
            for actor in self.actors.iter_mut().skip(enemies).take(8) {
                actor.flags |= 0x8000;
            }
        } else {
            let gender = self.saved.enemies.get(named * crate::creatures::RECORD as usize + 7).copied().unwrap_or(0);
            self.waking(tick, |w| {
                let names = w.people_described(named, gender);
                let flags = w.creatures.get(named).map_or(0, |c| c.flags & 0x0C00);
                for c in w.creatures.iter_mut().take(8) {
                    c.flags |= flags;
                }
                w.people_woken(names);
            });
        }
        let enemies = self.actors.get(enemies..).unwrap_or(&[]);
        self.counts.enemies = u16::from(enemies.iter().take(8).any(|a| a.flags & 0x4000 == 0));
    }
}

/// The creatures' ambient sounds by race (DS:2BF2).
const AMBIENT_SOUNDS: u32 = 0x3E5F2;

/// `+02675`'s cells around (DS:0DAA): nine offsets in the map, by bytes.
const NEIGHBOURS: u32 = 0x3C7AA;
