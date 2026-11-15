//! The music: Miles' AIL 2 XMIDI driver, `SBP2FM.ADV` (the OPL3's), which Arena loads at start-up (+2FBAF) and plays
//! its songs through (`notes/music.md`). The port is the driver, from its source (AIL V2.14, released by John Miles in
//! 2000 for any purpose; the binary Arena loads is the release's, byte for byte): `xmidi` is `XMIDI.ASM`, the
//! sequencer, and `yamaha` is `YAMAHA.INC` built for the Sound Blaster Pro 2 (`SBPRO2`: `YMF262`, the OPL3), the
//! synthesizer. It runs in the simulation, as a device the game talks to: each call where the game makes it, each
//! service where the run's interrupts put it (Rrecreate D174). What it writes to the OPL is `Driver::opl`, the pass's,
//! which the presentation sounds.

mod xmidi;
mod yamaha;

use serde::{Deserialize, Serialize};

pub use xmidi::Sequencer;
pub use yamaha::Synth;

/// The driver's file, in the game's folder: its own tables are read from it, as the program's are from the image.
pub const FILE: &str = "SBP2FM.ADV";

/// The driver: its sequencer and its synthesizer, and the OPL writes of the pass.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub xmidi: Sequencer,
    pub synth: Synth,
    /// The pass's OPL writes, in order: (register, value), bank 1's from 100h.
    #[serde(default)]
    pub opl: Vec<(u16, u8)>,
}

impl Driver {
    /// `init_driver` (AIL_INIT_DRVR, 66h): the sequencer's state cleared, the OPL3 reset (`reset_synth`), the
    /// synthesizer's state (`init_synth`), then the channels' controllers, pitch and programs to their defaults.
    pub fn init(&mut self) {
        let Driver { xmidi, synth, opl } = self;
        xmidi.init(synth, opl);
    }
}

/// The driver file's bytes at `offset`.
pub(crate) fn driver_bytes(offset: usize, len: usize) -> Vec<u8> {
    match rrc_runtime::original::file(FILE) {
        Ok(bytes) => bytes.get(offset..offset + len).map(<[u8]>::to_vec).unwrap_or_default(),
        Err(e) => {
            crate::unported(&format!("the music driver's file: {e}"));
            Vec::new()
        }
    }
}
