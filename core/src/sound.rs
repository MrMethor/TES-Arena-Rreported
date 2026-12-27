//! The game's sound effects (Rrecreate D108, D121): `play_sound` (ACD.EXE+23BCA) and what calls it, the walk's
//! steps (ACD.EXE+0FCF6) first. A sound is a number in the level's `@SOUND` list (its INF's, which names its
//! VOC), played unless the sound driver still plays another: the driver (SBPDIG.ADV, loaded at run time) isn't
//! ported, so a comparison gives its answer (the hook `sample_status`, the instruction after its call), and a
//! live platform its own. Each sound started is a digitized sound at its VOC's rate.

use std::collections::BTreeMap;

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

/// `step_bobs` (DS:E7A8): what each of the walk's phases adds to `bob_height`.
const STEP_BOBS: u32 = 0x4A1A8;
/// The driver's answer while its sample still plays.
const PLAYING: u32 = 2;
/// The creatures' sounds (DS:43D7, one after another), of which `ambient_sound` names the level's: `+23D67`
/// loads it as sound 20h's sample.
const AMBIENTS: u32 = 0x3FDD7;
/// The level's ambient sound's number.
const AMBIENT: u8 = 0x20;

/// The walk's steps: `step_from` (the position at the last step: x, y), `step_phase`, `step_foot`, `step_sound`
/// and `bob_height`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Steps {
    pub from: [u16; 2],
    pub phase: u16,
    pub foot: u8,
    pub sound: i8,
    pub bob: u16,
}

impl Steps {
    /// ACD.EXE+0FCF6 (from world_loop, +0A2D7): a step when the position has gone more than 46h (its octagonal
    /// distance) from the last, which moves the phase on; then each pass, a phase that adds something moves on
    /// to the next (the bob runs through the phases after a step, to phase 0's nothing), and unless
    /// world_flags2 & 40h that phase's bob is added to `bob_height`. A step's sound, `step_sound`, unless
    /// world_flags & 400h; the foot flips, and with world_flags2 10h and 4000h the step it flips to 1 is silent.
    /// Nothing with world_flags & 800h.
    pub fn walk(&mut self, (x, y): (u16, u16), world: u16, world2: u16) -> Option<u8> {
        let apart = |a: u16, b: u16| (a.wrapping_sub(b) as i16).unsigned_abs();
        let (a, b) = (apart(self.from[0], x), apart(self.from[1], y));
        let (near, far) = if a < b { (a, b) } else { (b, a) };
        let step = (near >> 2).wrapping_add(far) > 0x46;
        if step {
            self.phase = (self.phase + 1) & 7;
            self.from = [x, y];
        }
        if world & 0x800 != 0 {
            return None;
        }
        let bob = |phase: u16| program().u16s(STEP_BOBS + 2 * u32::from(phase), 1)[0];
        let mut add = bob(self.phase);
        if add != 0 {
            self.phase = (self.phase + 1) & 7;
            add = bob(self.phase);
        }
        if world2 & 0x40 == 0 {
            self.bob = self.bob.wrapping_add(add);
        }
        if !step || world & 0x400 != 0 || self.sound < 0 {
            return None;
        }
        self.foot ^= 1;
        if self.foot != 0 && world2 & 0x10 != 0 && world2 & 0x4000 != 0 {
            return None;
        }
        Some(self.sound as u8)
    }
}

/// A sound the pass started: its number, its VOC, the cell it was played at (`player_cell` for a step), and the
/// volume `play_sound` set for it (`+23C88`, AIL's `+10D40`); a VOC started by `+23CCB` sets none, the driver's last
/// standing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Started {
    pub sound: u8,
    pub name: String,
    pub cell: u16,
    #[serde(default)]
    pub volume: Option<u8>,
    /// It goes on where the one playing ends (the fix of `speech_gaps`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    /// None started: the one playing is cut off (`Started::cut_off`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

impl Started {
    /// The sound playing cut off (`+10D2E`).
    fn cut_off() -> Self {
        Started { sound: 0xFF, name: String::new(), cell: 0, volume: None, joined: false, cut: true }
    }
}

impl crate::Arena {
    /// `+23BAC`: the digitized sound stopped, if it plays (the driver's status 2, `+10D22`; `+10D2E`): as a cinematic
    /// ends and as a game is loaded.
    pub(crate) fn voice_stopped(&mut self, tick: &rrc_runtime::Tick) {
        let live = tick.inputs.is_live();
        let status = match live {
            true => tick.inputs.calls("sample_status").first(),
            false => tick.inputs.next_call("voice_status"),
        };
        // Played live, the status is the platform's as the pass began: what the pass started since plays too.
        if status.is_some_and(|c| c.get("ax") as u16 == PLAYING as u16) || live && !self.narrated.is_empty() {
            self.narrated.push(Started::cut_off());
        }
    }
}

/// What `play_sound` reads besides the sound: the player's jump and record flags, the world's flags, the
/// level's sounds by number (its INF's `@SOUND`) and its ambient sound, and the sounds the pass started so far.
pub struct Player<'a> {
    pub jumping: bool,
    pub record_flags2: u16,
    pub world2: u16,
    pub sounds: &'a BTreeMap<u8, String>,
    pub ambient: i8,
    /// `player_cell` (DS:CB90) and the game menu's `sound_volume` (DS:0D3B), which the volume is worked out from.
    pub player_cell: u16,
    pub sound_volume: u8,
    pub started: &'a mut Vec<Started>,
    /// Where the pass's own sounds begin among those started (the tick's before it).
    pub pass_from: usize,
}

impl Player<'_> {
    /// play_sound (ACD.EXE+23BCA): sound `id` at `cell`. None for FFh (nor with sound off, DS:8F64: on here); a
    /// step's (0 or 1) none while jumping or with the player's flags2 & 80h, and the splash (16h) instead with
    /// world_flags2 & 10h. Then the level's sound of that number, if it has one, unless the driver still plays
    /// a sample (its status 2): a sound started earlier in the pass is still playing.
    pub fn play(&mut self, mut id: u8, cell: u16, tick: &Tick) {
        if id == 0xFF {
            return;
        }
        if id < 2 {
            if self.jumping || self.record_flags2 & 0x80 != 0 {
                return;
            }
            if self.world2 & 0x10 != 0 {
                id = 0x16;
            }
        }
        let name = match id {
            AMBIENT => ambient_name(self.ambient),
            _ => self.sounds.get(&id).cloned(),
        };
        let Some(name) = name else { return };
        let status = tick
            .inputs
            .next_call("sample_status")
            .map_or(0, |call| call.get("ax") & 0xFF);
        if status == PLAYING || self.started.len() > self.pass_from {
            return;
        }
        self.started.push(Started {
            sound: id,
            name,
            cell,
            volume: Some(volume(cell, self.player_cell, self.sound_volume)),
            joined: false,
            cut: false,
        });
    }
}

/// `+23C88`: a sound's volume for the driver (0 to 127): 7Fh at the player's cell; elsewhere 7Fh less 8 times the
/// cells' distance (each axis's difference in a byte, its sign taken off by the byte's; the nearer's quarter and the
/// farther added in a byte), 14h where that is below 0; then times the menu's `sound_volume`, a hundredth of it.
pub fn volume(cell: u16, player: u16, sound_volume: u8) -> u8 {
    let mut level: u16 = 0x7F;
    if cell != player {
        let apart = |a: u8, b: u8| {
            let d = a.wrapping_sub(b);
            if (d as i8) < 0 { d.wrapping_neg() } else { d }
        };
        let [cx, cy] = cell.to_le_bytes();
        let [px, py] = player.to_le_bytes();
        let (mut near, mut far) = (apart(cx, px), apart(cy, py));
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        let distance = u16::from((near >> 2).wrapping_add(far)) << 3;
        level = 0x7Fu16.wrapping_sub(distance);
        if (level as i16) < 0 {
            level = 0x14;
        }
    }
    // `mul byte ptr [0D3Bh]`, `div cl` by 100: the quotient's byte.
    ((u16::from(level as u8) * u16::from(sound_volume)) / 100) as u8
}

/// The level's ambient sound's VOC: the `ambient`-th of the creatures' sounds (none below 0).
fn ambient_name(ambient: i8) -> Option<String> {
    let index = usize::try_from(ambient).ok()?;
    let list = program().bytes(AMBIENTS, 400);
    let name = list
        .split(|&b| b == 0)
        .nth(index)
        .filter(|n| !n.is_empty())?;
    Some(String::from_utf8_lossy(name).into_owned())
}

/// The SB Pro mixer probed (Rrecreate D250): its microphone's level (0Ah) 0, 6 (read back) and 0 again, by the digital
/// driver's detection and set-up (`+62EE1` on) and the music driver's detection (`+64910`).
pub const MIXER_PROBE: [(u8, u8); 3] = [(0x0A, 0), (0x0A, 6), (0x0A, 0)];

/// The digital driver's volume as its set-up ends (`+625E0`): the voice's level DDh.
pub const DRIVER_VOLUME: (u8, u8) = (0x04, 0xDD);

/// The digital driver's writes to the SB Pro mixer (Rrecreate D250) as a sample starts: with a volume set
/// (`play_sound`'s, AIL's `+10D40`), the voice's (register 04h) its high nibble on both sides; then the output's
/// (0Eh) 0, mono, as the playback starts (AIL's `+10D28`). The driver sets 0Eh again at each DMA block a sample is
/// split into, at each 64 KB page (`+628D0`, `+62946`), at the card's interrupt: writes of what the register holds,
/// which aren't compared (Rrecreate D251) and the port doesn't make.
pub fn mixer_writes(volume: Option<u8>) -> Vec<(u8, u8)> {
    let mut writes = Vec::new();
    if let Some(volume) = volume {
        let level = volume >> 3;
        writes.push((0x04, level << 4 | level));
    }
    writes.push((0x0E, 0));
    writes
}

/// The check the digital driver (SBPDIG.ADV, loaded by `+2FD54`) plays as it detects the card and as it sets it
/// up (its `+62F05` on): time constant A6h (1,000,000 / (256 - A6h) Hz), 4 bytes from 0000:0000, then waits for the
/// card's interrupt. Those bytes are the PC's interrupt table's first entry (INT 0's: the program's handler where
/// DOS loaded it, `+001BA`), which the port doesn't have: it plays silence there, as many.
pub fn driver_check() -> (u32, std::sync::Arc<Vec<u8>>) {
    const TIME_CONSTANT: u32 = 0xA6;
    const BYTES: usize = 4;
    (
        1_000_000 / (256 - TIME_CONSTANT),
        std::sync::Arc::new(vec![0x80; BYTES]),
    )
}

/// The digitized sound a started sound plays: its VOC's rate and samples, read once.
pub fn voice(name: &str) -> Option<&'static (u32, std::sync::Arc<Vec<u8>>)> {
    static VOICES: std::sync::Mutex<
        BTreeMap<String, &'static Option<(u32, std::sync::Arc<Vec<u8>>)>>,
    > = std::sync::Mutex::new(BTreeMap::new());
    let mut voices = VOICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let voice = voices.entry(name.to_uppercase()).or_insert_with(|| {
        let voice = crate::texts::game_file(name)
            .ok()
            .and_then(|bytes| rrc_runtime::audio::voc(&bytes).ok());
        Box::leak(Box::new(
            voice.map(|v| (v.rate, std::sync::Arc::new(v.samples))),
        ))
    });
    voice.as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_s_volume_falls_with_its_cells_distance() {
        // At the player's cell, the loudest, scaled by the menu's volume.
        assert_eq!(volume(0x0F0C, 0x0F0C, 100), 0x7F);
        assert_eq!(volume(0x0F0C, 0x0F0C, 50), 0x3F);
        // 2 cells across and 5 along: the nearer's quarter (0) and 5, 8 times: 7Fh less 40.
        assert_eq!(volume(0x0A0A, 0x0F0C, 100), 0x7F - 40);
        // Far (a riddle's loop counter, near the map's corner): 14h.
        assert_eq!(volume(0x0001, 0x2E2F, 100), 0x14);
    }

    #[test]
    fn a_step_comes_every_46h_and_flips_the_foot() {
        let mut steps = Steps {
            from: [274, 3383],
            phase: 2,
            ..Steps::default()
        };
        // Not far enough: no step; the bob runs on (phase 2 adds 1: on to 3); world_flags2 & 40h: no bob added.
        assert_eq!(steps.walk((274 + 60, 3383), 3, 0x442), None);
        assert_eq!((steps.phase, steps.bob), (3, 0));
        // Far enough: a step, its sound, the foot flipped.
        assert_eq!(steps.walk((274 + 80, 3383 + 4), 3, 0x442), Some(0));
        assert_eq!((steps.from, steps.foot), ([354, 3387], 1));
        // world_flags & 400h: the step without its sound.
        assert_eq!(steps.walk((354 + 80, 3387), 0x403, 0x442), None);
    }
}
