//! The weapon: the command keys (ACD.EXE+0481E) run the weapon code (ACD.EXE+038CE) after slowing the
//! walk. A readied weapon (`input_flags` 0x10) animates from frame 30 up to 32. With the right button
//! held, a drag of 64 mickeys or more starts a swing (`input_flags` 4) whose first frame its direction
//! picks; a swing runs five frames and on the fourth tries to hit every actor in reach (191 units, 48 of
//! 512 off the player's facing), measured from the view's position, 14 units behind the player.
//!
//! A bow (kind 6) shoots an arrow (`+03906`) while the right button is held over the view, one each
//! `bow_cooldown`, and is drawn only between them.
//!
//! Ported: the fists, a bow, and a swing that reaches no actor at a locked door or a breakable flat ahead
//! (ACD.EXE+03D43). Not yet: the boat's prow, a bash outside.

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::attack::Attack;
use crate::missiles::Missiles;
use crate::movement::{Movement, view_position};
use crate::random::Random;
use crate::{Actor, Creature, Flags, Level, Player};

/// A townsperson hit (`+03AED`): the blood's flat (18h), the sound (9), and the gold's text: its format
/// (DS:6728) and where it is formatted (DS:6702).
const BODY_BLOOD: u8 = 0x18;
const BODY_SOUND: u8 = 9;
const BODY_GOLD_FORMAT: u32 = 0x6728;
const BODY_GOLD: u16 = 0x6702;
/// A swing's first frame by its direction (16 of them): weapons, then kinds 7 to 9 (the fists).
const SWINGS: u32 = 0x421BA;
const FIST_SWINGS: u32 = 0x421CA;
/// The cell ahead's offset by the view's eighth of a turn (DS:E38C).
const CELL_AHEAD: u32 = 0x49D8C;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Weapon {
    /// `weapon_frame`: its animation; 30 to 32 readied, 0 to 29 a swing's frames.
    pub frame: u16,
    /// `weapon_kind`: 6 a bow; 7 to 9 swing as fists.
    pub kind: u8,
    /// `weapon_type`: negative, no weapon.
    pub r#type: i8,
    /// `weapon_blocked`: nonzero, the weapon code does nothing.
    pub blocked: u16,
    /// `spell_shown`: 0 and up, a spell's picture instead of the weapon.
    pub spell_shown: i8,
    /// That picture's frames (its CFA's +0Bh): the port's own, unmapped.
    #[serde(default)]
    pub spell_frames: u8,
    /// That picture's file, and the frame of it this pass drew (`+2A718`): the scene's, unmapped.
    #[serde(default)]
    pub spell_hand: String,
    #[serde(default)]
    pub hand_drawn: Option<u8>,
    pub bow_cooldown: u8,
    /// `attack_cooldown`: 20 after a hit.
    pub attack_cooldown: u16,
    /// The weapon's picture this pass drew (`+03B8E`): its kind and frame then. The scene's, unmapped.
    #[serde(default)]
    pub drawn: Option<(u8, u16)>,
    /// The weapon's page (DS:902E) holds the boat's prow (`boatprol.img`, read by `boat_enter`) until a weapon's
    /// picture is read into it (`weapon_kind_follow`): the port's own, unmapped.
    #[serde(default)]
    pub prow: bool,
}

impl Weapon {
    /// `weapon_kind_follow` (+03C4C): the weapon drawn follows the readied one's type (unless a spell's picture
    /// shows, or `player_flags` & 10h), its swing's frame 0; its picture read (the presentation's).
    pub fn follow_type(&mut self, player_flags: u16) {
        if self.r#type as u8 != self.kind && self.spell_shown < 0 && player_flags & 0x10 == 0 {
            self.kind = self.r#type as u8;
            if self.r#type >= 0 {
                self.frame = 0;
                self.prow = false;
            }
        }
    }
}

/// What the weapon code sees and changes.
pub struct Fighter<'a> {
    pub weapon: &'a mut Weapon,
    pub movement: &'a mut Movement,
    pub player: &'a mut Player,
    pub flags: &'a Flags,
    pub actors: &'a mut [Actor],
    /// The level: a bash breaks a flat or opens a lock (`level_locks`).
    pub level: &'a mut Level,
    /// The map, which a bash changes.
    pub map: &'a mut [u16],
    /// What the attack changes.
    pub creatures: &'a mut [Creature],
    pub hit_effects: &'a mut [Actor],
    pub random: &'a mut Random,
    /// The sounds the weapon asks play_sound for (ACD.EXE+23BCA): their numbers and cells.
    pub played: &'a mut Vec<(u8, u16)>,
    /// `status_records`: a kill lets go of those on the creature; Volendrung's blow makes one.
    pub status: &'a mut Vec<u8>,
    /// What a status record made keeps beside it (`Attack::saved`, `effect`, `creature_segment`).
    pub saved: &'a mut crate::saves::Carried,
    pub effect: &'a mut crate::Effect,
    pub creature_segment: u16,
    pub interface_stale: &'a mut bool,
    /// `spell_timers`: a blow may end Sanctuary.
    pub timers: &'a mut [u8],
    /// The palaces' jobs (DS:0E6E), which a kill may mark slain.
    pub palace_jobs: &'a mut [u8],
    /// The status line, which a critical blow sets.
    pub status_line: &'a mut crate::Status,
    /// A capture job's person beaten in a blow (`Attack::capture`).
    pub capture: &'a mut Option<usize>,
    /// The player's weapon broken in a blow (`Attack::broken`), for `Arena::item_breaks` after the weapon's code.
    pub broken: &'a mut Option<usize>,
    /// DS:1299 (`creating.page_there`), the high byte of the word a blow leaves in DS:1298 (0 or 1): 0.
    pub page_there: &'a mut u8,
    /// `missiles`, which a bow's arrow joins (its record left in `launched` for the view's lists).
    pub missiles: &'a mut Missiles,
    /// `moved_position` (x, z, y): the view's place, which an arrow flies from.
    pub moved: (u16, i16, u16),
    /// The mouse's x (DS:8F92), which turns an arrow off the player's facing.
    pub mouse_x: u16,
    /// The crime's call to come, which a townsperson hit and seen sets (`+03F21`).
    pub crime: &'a mut crate::theft::Crime,
    /// DS:0FF9, the enemies in use: with any, a deed seen calls no one.
    pub enemies_in_use: u16,
    /// A status text formatted outside the program's texts (`Arena::status_own`): a body's gold (DS:6702).
    pub status_own: &'a mut (u16, Vec<u8>),
    /// The clock, by whose hours a building bashed outside is open (`+168F8`).
    pub clock: &'a crate::calendar::Clock,
    /// DS:137F, the service `+168F8` writes.
    pub service: &'a mut u8,
    /// `view_faced` (DS:CB92), which a wall bashed outside sets to its cell.
    pub faced: &'a mut u16,
    /// What a blow leaves for the pass to do after the weapon.
    pub after: &'a mut Option<BlowAfter>,
}

/// What a blow leaves for the pass to do after the weapon's code, which nothing in it reads in between: the crime it is
/// seen as (`+03EBE`, `Arena::crime`), or a building's wall bashed open (`+043B1`, the walker's `faced_wall`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlowAfter {
    Crime,
    Opened,
}

impl Weapon {
    /// `+03B8E`, the weapon's picture drawn at its frame now (the presentation's); a bow's (`+03B9D`) only while no
    /// arrow is being readied (`bow_cooldown` 0).
    fn draw(&mut self) {
        if self.kind == 6 && self.bow_cooldown != 0 {
            return;
        }
        self.drawn = Some((self.kind, self.frame));
    }
}

impl Fighter<'_> {
    /// The weapon code (ACD.EXE+038CE).
    pub fn weapon(&mut self, tick: &Tick) {
        let w = &mut *self.weapon;
        w.drawn = None;
        w.hand_drawn = None;
        w.bow_cooldown = w.bow_cooldown.saturating_sub(1);
        // +2A718: a spell's picture instead of the weapon (the presentation's), as many passes as it has frames.
        if w.spell_shown >= 0 {
            if w.spell_shown as u8 >= w.spell_frames {
                w.spell_shown = -1;
            } else {
                w.hand_drawn = Some(w.spell_shown as u8);
                w.spell_shown += 1;
            }
            // The pass it ends in, the weapon's code goes on (+038DE reads it after).
            if w.spell_shown >= 0 {
                return;
            }
        }
        if w.blocked != 0 {
            return;
        }
        if self.flags.world2 & 0x10 != 0 {
            if self.flags.world2 & 0x4000 != 0 {
                w.draw();
            }
            return;
        }
        if w.kind == 6 {
            self.bow();
            return;
        }
        if self.player.flags & 0x10 != 0 {
            // +03966: in a boat on the ground, the weapon's page (the prow) drawn whole at its own place.
            w.drawn = Some((w.kind, 0));
            return;
        }
        if w.r#type < 0 {
            w.draw();
            return;
        }
        let flags = &mut self.movement.input_flags;
        if *flags & 0x10 == 0 {
            // Put away: back down from 30.
            if w.frame >= 30 {
                w.draw();
                w.frame -= 1;
            }
            return;
        }
        if w.frame >= 30 && w.frame != 32 {
            w.draw();
            w.frame += 1;
            return;
        }
        if *flags & 4 != 0 {
            if w.frame >= 30 {
                *flags &= !4;
            } else {
                w.draw();
                w.frame += 1;
                match w.frame % 5 {
                    4 => self.reach(),
                    0 => {
                        self.movement.input_flags &= !4;
                        self.weapon.frame = 0;
                    }
                    _ => {}
                }
                // INT 33h 0Bh (+03A93): the mouse's motion counts from here, read and cleared (Rrecreate D133).
                rrc_runtime::mouse::read_motion(tick.inputs, "ACD.EXE+03A98");
                return;
            }
        }
        if self.swing_start(tick) {
            // +03A9F: the motion read again, the swing begun.
            rrc_runtime::mouse::read_motion(tick.inputs, "ACD.EXE+03AA4");
            self.weapon.draw();
            return;
        }
        // ACD.EXE+2F474, the joystick's swing: none without one (DS:8BEC 0); +03AC5, the motion read, frame 32.
        rrc_runtime::mouse::read_motion(tick.inputs, "ACD.EXE+03ACA");
        self.weapon.frame = 32;
        self.weapon.draw();
    }

    /// `+03906`, a bow: put away (`input_flags` without 10h), nothing; without the right button held
    /// (`move_buttons` 2), or with the record's flags 40h, drawn. Else, with the mouse in the view (`input_flags` 40h:
    /// in no mover's zone) and no arrow being readied, the next readied (`bow_cooldown`: (100h less the speed) / 16
    /// + 4 passes) and an arrow shot (`+2A06F`): its angle the mouse's x off the view's middle (DS:C3D6) halved, on
    /// the player's facing.
    fn bow(&mut self) {
        let flags = self.movement.input_flags;
        if flags & 0x10 == 0 {
            return;
        }
        if self.movement.buttons & 2 == 0 || self.player.record.flags & 0x40 != 0 {
            self.weapon.draw();
            return;
        }
        if flags & 0x40 == 0 || self.weapon.bow_cooldown != 0 {
            return;
        }
        let speed = u16::from(self.player.record.attributes[4]);
        self.weapon.bow_cooldown = (((0x100 - speed) >> 4) + 4) as u8;
        let rect = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        let middle = rect(0).wrapping_add(rect(2)) >> 1;
        let off = (self.mouse_x.wrapping_sub(middle) as i16) >> 1;
        let angle = (off as u16).wrapping_add(self.player.angle) & 0x1FF;
        let flats = (self.level.flat_base, self.level.inf_key());
        if let Some((slot, cell)) = crate::missiles::arrow_launch(self.missiles, flats, self.moved, angle) {
            self.missiles.launched = Some(slot);
            self.played.push((crate::missiles::SOUND_ARROW, cell));
        }
    }

    /// The swing's start (ACD.EXE+03C9F): with the right button held, the mouse's motion since its last
    /// read (INT 33h 0Bh), if it is 64 mickeys or more.
    fn swing_start(&mut self, tick: &Tick) -> bool {
        if self.player.record.flags & 0x40 != 0 || self.movement.buttons & 2 == 0 {
            self.movement.input_flags &= !4;
            return false;
        }
        // INT 33h 0Bh (+03CAE): the motion since its last read, which the call clears.
        let (mx, my) = rrc_runtime::mouse::read_motion(tick.inputs, "ACD.EXE+03CB3");
        let (mx, my) = (mx as u16, my as u16);
        if distance(mx, my) < 0x40 {
            self.movement.input_flags &= !4;
            return false;
        }
        self.movement.input_flags |= 4;
        // The direction of (x, -y): a drag down is 255, index 7.
        let direction = angle(0, my, mx, 0) >> 5;
        let table = if (7..=9).contains(&self.weapon.kind) {
            FIST_SWINGS
        } else {
            SWINGS
        };
        self.weapon.frame = u16::from(program().bytes(table + u32::from(direction), 1)[0]);
        // ACD.EXE+03D02: the swing's sound (0Bh), at the player's cell.
        self.played.push((0x0B, self.player.cell));
        true
    }

    /// The swing's fourth frame (ACD.EXE+039D8): a hit attempt on every actor in reach, from the view's
    /// position (ACD.EXE+0A919 put it 14 units behind the player).
    fn reach(&mut self) {
        let (x, y) = view_position(self.player);
        if self.player.position.z <= 0 {
            return;
        }
        let gone = (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8;
        let mut hits = 0;
        let mut enemies = Vec::new();
        for (i, actor) in self.actors.iter().enumerate() {
            if actor.flags & 0x4000 != 0 || actor.state == 0xC5 || actor.state == gone {
                continue;
            }
            if distance(x.wrapping_sub(actor.x), y.wrapping_sub(actor.y)) > 0xBE {
                continue;
            }
            let mut off = angle(x, y, actor.x, actor.y).wrapping_sub(self.player.angle);
            if (off as i16) < 0 {
                off = off.wrapping_neg();
            }
            if off >= 0x100 {
                off = 0x200 - off;
            }
            if off > 0x30 {
                continue;
            }
            hits += 1;
            // ACD.EXE+03B6D (an enemy, from record 15): its side check (ACD.EXE+03D17: the actor's heading against
            // the way to what its +6 links) is lost to the XOR at +03B73, which clears the carry: the attack always
            // gets 0 at DS:1298, which nothing reads in play, where a check that failed gave 1; and DS:1299, the
            // word's high byte, is 0 either way. The original's slip changes nothing the game does (Rrecreate D163). The hits are taken in the actors' order after the look (each looks at its own actor).
            enemies.push(i);
        }
        for i in enemies {
            if i < 15 {
                self.citizen_hit(i);
                continue;
            }
            self.attacker().attack(i);
            // +2AC2B's `+18C56`: a weapon broken in the blow, the weapon's type again for the next.
            if self.broken.is_some()
                && let Some(r#type) = crate::items::weapon_type_of(&self.player.record.items)
            {
                self.weapon.r#type = r#type;
            }
        }
        if hits == 0 {
            self.bash();
        }
    }

    /// `+03AED` with AX 0, a townsperson (actor below 15) in the swing's reach: made the level's gone state's flat
    /// (DS:C936 + `flat_base`), its flags' 20h off, its +0Dh FFh; a hit's blood (18h, `+027E5`); 1 to 4 gold (`+06EEA`
    /// below 4, plus 1) to `player_gold`, "On this body you find %d gold pieces." (DS:6728) formatted at DS:6702
    /// (`+08D14`); seen (`+03F50`), the crime's second call (`+03F21`); sound 9 at its cell (`+29977`); the text in
    /// the status line for 1Eh passes (DS:061A, 061C, 061E).
    fn citizen_hit(&mut self, i: usize) {
        let gone = (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8;
        let actor = &mut self.actors[i];
        actor.state = gone;
        actor.flags &= !0x20;
        actor.frame = 0xFF;
        let at = (actor.x, actor.y);
        crate::attack::blood(self.hit_effects, at, i, BODY_BLOOD, (self.level.flat_base, self.level.inf_key()));
        let gold = u32::from(self.random.range(0, 4)) + 1;
        self.player.gold = self.player.gold.wrapping_add(gold);
        let format = crate::choice::text(0x3BA00 + BODY_GOLD_FORMAT);
        *self.status_own = (BODY_GOLD, crate::status::sprintf(&format, &[crate::status::Arg::D(gold as i16)]));
        if crate::theft::seen(self.random, self.player.record.level) {
            crate::theft::halt_called(self.crime, self.enemies_in_use);
        }
        let cell = ((at.1 >> 7) << 8) | (((at.0 >> 7) as u8).wrapping_add((at.0 >> 7) as u8) as u16);
        self.played.push((BODY_SOUND, cell));
        *self.status_line = crate::Status::shown(BODY_GOLD, 0x1E);
    }

    /// The attack's view of the fight.
    fn attacker(&mut self) -> Attack<'_> {
        let player = &mut *self.player;
        Attack {
            player: &mut player.record,
            player_flags: &mut player.flags,
            creatures: &mut *self.creatures,
            actors: &mut *self.actors,
            hit_effects: &mut *self.hit_effects,
            random: &mut *self.random,
            attack_cooldown: &mut self.weapon.attack_cooldown,
            weapon_type: self.weapon.r#type,
            week_bonus: player.week_bonus,
            flats: (self.level.flat_base, self.level.inf_key()),
            played: &mut *self.played,
            cell: player.cell,
            status: &mut *self.status,
            saved: &mut *self.saved,
            effect: &mut *self.effect,
            creature_segment: self.creature_segment,
            interface_stale: &mut *self.interface_stale,
            timers: &mut *self.timers,
            map: &*self.map,
            palace_jobs: &mut *self.palace_jobs,
            status_line: &mut *self.status_line,
            capture: &mut *self.capture,
            broken: &mut *self.broken,
            page_there: &mut *self.page_there,
        }
    }

    /// ACD.EXE+03D43: a swing that reached no actor, at the cell in front (`+0FDCA`: `player_cell` and the
    /// offset of the view's eighth of a turn, DS:E38C). A wall outside (`world_flags` 4): `wall_bashed`. A
    /// flat of the level's breakable kind (`level_flat_kinds`'s eighth) resists 50; a door of the level's locks
    /// (kind 0Bh) its lock × 5. Then the blow's sound (1Bh) and its damage (`Attack::bash`): under 6 nothing
    /// more; else the crime check (`+03EBE`), and a percentage at most the strength × 100 / 256 less the
    /// resistance breaks it: the flat becomes the kinds' ninth (sound 15h); the lock opens (FFFFh) and the door
    /// with it (bit 200h, the door's sound).
    fn bash(&mut self) {
        enum Bashed {
            Flat,
            Lock(usize),
        }
        let eighth = usize::from((self.player.angle.wrapping_add(0x20) & 0x1FF) >> 6);
        let ahead = program().u16s(CELL_AHEAD, 8)[eighth];
        let cell = self.player.cell.wrapping_add(ahead);
        let at = usize::from(cell >> 1);
        let word = self.map.get(at).copied().unwrap_or(0);
        if word & 0x8000 == 0 {
            if self.flags.world & 4 != 0 {
                self.wall_bashed(cell, word);
            }
            return;
        }
        let (bashed, resists) = match word >> 12 {
            8 => {
                if self.level.flat_kinds.get(7) != Some(&(word as u8)) {
                    return;
                }
                (Bashed::Flat, 50)
            }
            0x0B => {
                let (x, y) = ((cell as u8) >> 1, (cell >> 8) as u8);
                let Some(lock) = self
                    .level
                    .locks
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .take(usize::from(self.level.lock_count))
                    .position(|l| l[0] == x && l[1] == y)
                else {
                    return;
                };
                let held = self.level.locks.get(lock * 3 + 2).copied().unwrap_or(0);
                (Bashed::Lock(lock), u16::from(held) * 5)
            }
            _ => return,
        };
        self.played.push((0x1B, self.player.cell));
        if self.attacker().bash() < 6 {
            return;
        }
        self.crime_check();
        let roll = self.random.percent() as i16;
        let strength = u16::from(self.player.record.attributes[0]);
        let most = ((strength * 100) >> 8).wrapping_sub(resists) as i16;
        if most < 0 || roll > most {
            return;
        }
        let Some(cell_word) = self.map.get_mut(at) else {
            return;
        };
        match bashed {
            Bashed::Flat => {
                *cell_word = 0x8000 | u16::from(self.level.flat_kinds.get(8).copied().unwrap_or(0));
                self.played.push((0x15, self.player.cell));
            }
            Bashed::Lock(lock) => {
                self.level.locks[lock * 3] = 0xFF;
                self.level.locks[lock * 3 + 1] = 0xFF;
                *cell_word |= 0x200;
                let kind = usize::from((*cell_word as u8) >> 6);
                if let Some(&sound) = self.level.door_sounds.get(kind) {
                    self.played.push((sound, self.player.cell));
                }
            }
        }
    }

    /// ACD.EXE+03EBE: a blow at a door or a flat with no enemy about, in a town (`world_flags` 4) or a place of kind
    /// 4 (and DS:0D48 not 8 or 0Bh), is a crime (`Arena::crime`, after the weapon's code).
    fn crime_check(&mut self) {
        *self.after = Some(BlowAfter::Crime);
    }

    /// ACD.EXE+03D5E: a wall outside, its bytes alike and among the level's 16 special walls (`level_special_walls`,
    /// the whole byte): the blow's sound (1Bh at the player's cell); the building's kind by the wall's place in it
    /// (DS:67EE's table in a town, DS:67FE's in the wilderness); a house or a noble's (2, 3) or a building closed by
    /// its hours (`+050A9`, `+168F8`) is bashed, any other left. Bashed: `view_faced` its cell; seen (`+03F50`, the
    /// chance as a spell's, quirk `spell_seen_chance_wraps`) the crime (`+03EBE`); else a percent (`+16EAE`) at most
    /// the strength (DS:01CD) / 8 opens it: `player_flags` | 800h, a lock's sure opening, and the faced wall acts
    /// (`+043B1`, after the weapon's code).
    fn wall_bashed(&mut self, cell: u16, word: u16) {
        let [low, high] = word.to_le_bytes();
        if low != high {
            return;
        }
        let Some(index) = self.level.special_walls.iter().take(16).position(|&w| w == low) else {
            return;
        };
        self.played.push((0x1B, self.player.cell));
        let table = if self.flags.world2 & 0x200 != 0 { 0x67FE } else { 0x67EE };
        let kind = program().bytes(0x3BA00 + table + index as u32, 1)[0];
        if !matches!(kind, 2 | 3) && crate::places::open_by_hours(self.service, self.clock, kind) {
            return;
        }
        *self.faced = cell;
        if crate::theft::seen(self.random, self.player.record.level) {
            self.crime_check();
            return;
        }
        let roll = self.random.percent() as i16;
        if roll > i16::from(self.player.record.attributes[0] >> 3) {
            return;
        }
        self.player.flags |= 0x800;
        *self.after = Some(BlowAfter::Opened);
    }
}

/// ACD.EXE+0122A: a vector's length, roughly: the shorter leg / 4 + the longer (of the absolute values).
pub fn distance(dx: u16, dy: u16) -> u16 {
    let (a, b) = ((dx as i16).unsigned_abs(), (dy as i16).unsigned_abs());
    let (short, long) = if a < b { (a, b) } else { (b, a) };
    (short >> 2).wrapping_add(long)
}

/// ACD.EXE+0E06A: the angle (0 to 511) from (x1, y1) to (x2, y2): the shorter leg over the longer
/// times 64, folded into a quarter by the signs.
pub fn angle(x1: u16, y1: u16, x2: u16, y2: u16) -> u16 {
    let mut quarter = 0;
    let mut dx = x2.wrapping_sub(x1);
    if (x2 as i16) < (x1 as i16) {
        quarter |= 1;
        dx = dx.wrapping_neg();
    }
    let mut dy = y2.wrapping_sub(y1);
    if (y2 as i16) < (y1 as i16) {
        quarter |= 2;
        dy = dy.wrapping_neg();
    }
    let ratio = |a: u16, b: u16| (u32::from(a) * 64 / u32::from(b.max(1))) as u16;
    let mut a = if dx <= dy {
        ratio(dx, dy)
    } else {
        127u16.wrapping_sub(ratio(dy, dx))
    };
    if quarter & 2 != 0 {
        a = 255u16.wrapping_sub(a);
    }
    if quarter & 1 != 0 {
        a = 511u16.wrapping_sub(a);
    }
    a
}

/// What ACD.EXE+0E06A leaves in DX: its division's remainder, the shorter leg times 64 over the longer (1 for 0).
pub fn angle_remainder(x1: u16, y1: u16, x2: u16, y2: u16) -> u16 {
    let leg = |a: u16, b: u16| if (b as i16) < (a as i16) { a.wrapping_sub(b) } else { b.wrapping_sub(a) };
    let (dx, dy) = (leg(x1, x2), leg(y1, y2));
    let (short, long) = if dx <= dy { (dx, dy) } else { (dy, dx) };
    (u32::from(short) * 64 % u32::from(long.max(1))) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_fold_by_the_signs() {
        assert_eq!(angle(0, 0, 0, 100), 0, "y grows: 0");
        assert_eq!(angle(0, 0, 100, 0), 127, "x grows: a quarter less one");
        assert_eq!(angle(0, 100, 0, 0), 255, "y falls: a drag down");
        assert_eq!(angle(100, 0, 0, 0), 384, "x falls");
        assert_eq!(distance(0xFFF6, 40), 42, "10 left, 40 down: 10 / 4 + 40");
    }
}
