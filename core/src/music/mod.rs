//! The music: Miles' AIL 2 XMIDI driver, `SBP2FM.ADV` (the OPL3's), which Arena loads at start-up (+2FBAF) and plays
//! its songs through (`notes/music.md`). The port is the driver, from its source (AIL V2.14, released by John Miles in
//! 2000 for any purpose; the binary Arena loads is the release's, byte for byte): `xmidi` is `XMIDI.ASM`, the
//! sequencer, and `yamaha` is `YAMAHA.INC` built for the Sound Blaster Pro 2 (`SBPRO2`: `YMF262`, the OPL3), the
//! synthesizer. It runs in the simulation, as a device the game talks to: each call where the game makes it, each
//! service where the run's interrupts put it (Rrecreate D174). What it writes to the OPL is `Driver::opl`, the pass's,
//! which the presentation sounds. The game's side of it (loading a song, its timbres, starting and letting it go) is
//! here too: `Driver::start_song`, `Driver::stop_song`.

mod xmidi;
mod yamaha;

use std::collections::VecDeque;

use rrc_runtime::Call;
use serde::{Deserialize, Serialize};

pub use xmidi::Sequencer;
pub use yamaha::Synth;

/// The driver's file, in the game's folder: its own tables are read from it, as the program's are from the image.
pub const FILE: &str = "SBP2FM.ADV";
/// The global timbre library the game opens for a song's timbres: `SAMPLE.` and the driver's data suffix (`OPL`).
const TIMBRES: &str = "SAMPLE.OPL";

/// AIL's functions the game calls on the music driver (AIL.INC's numbers), as the hook `music_call` sees them in AX.
const INIT_DRVR: u16 = 0x66;
const STATE_TAB_SIZE: u16 = 0x96;
const REG_SEQ: u16 = 0x97;
const REL_SEQ_HND: u16 = 0x98;
const T_CACHE_SIZE: u16 = 0x99;
const DEFINE_T_CACHE: u16 = 0x9A;
const T_REQ: u16 = 0x9B;
const INSTALL_T: u16 = 0x9C;
const START_SEQ: u16 = 0xAA;
const STOP_SEQ: u16 = 0xAB;
const SEQ_STAT: u16 = 0xAE;
pub const SET_REL_VOL: u16 = 0xB1;
/// The digitized sound's, through the same dispatcher: its status asked (AIL_VOC_PB_STAT).
pub const VOC_PB_STAT: u16 = 0x7C;
const SET_CON_VAL: u16 = 0xB7;

/// The service's period, in microseconds: AIL's timer 0 (120 Hz).
pub const SERVICE_US: u64 = 8333;

/// The hooks the driver follows (`knowledge/ticks.toml`): its service from the timer's interrupt, the game's calls.
const SERVICE: &str = "music_service";
const CALL: &str = "music_call";

/// A run of the pass the driver follows: its service, or a call of the game's (AX: the function).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Run {
    Service,
    Call(u16),
}

/// The driver: its sequencer and its synthesizer, the game's side of it, and the OPL writes of the pass.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub xmidi: Sequencer,
    pub synth: Synth,
    /// The song's file the game loaded (`song_file`, DS:EB8D: the sequence's data, 0, or none), and its
    /// sequence's handle (`song_handle`, DS:EB00).
    #[serde(default)]
    pub song_file: Option<u16>,
    #[serde(default)]
    pub song: u16,
    /// The pass's OPL writes, in order: (register, value), bank 1's from 100h.
    #[serde(default)]
    pub opl: Vec<(u16, u8)>,
    /// The pass's services and calls not yet made, in the order the run made them, and how many it made so far.
    #[serde(skip)] // not fed: set at each pass's start (`begin`)
    pub runs: VecDeque<Run>,
    #[serde(skip)] // not fed: set at each pass's start (`begin`)
    pub made: usize,
    /// Played live: the pass's services and calls as they came, for it to be run again by (Rrecreate D273).
    #[serde(skip)] // not fed: set at each pass's start (`begin`)
    pub log: Vec<Run>,
}

impl Driver {
    /// A pass begins: its services and the game's calls, as the hooks give them (D174).
    pub fn begin(&mut self, runs: &[(String, Call)]) {
        self.runs = runs
            .iter()
            .filter_map(|(name, call)| match name.as_str() {
                SERVICE => Some(Run::Service),
                CALL => Some(Run::Call(call.get("ax") as u16)),
                _ => None,
            })
            .collect();
        self.made = 0;
        self.log.clear();
    }

    /// The pass's services and calls so far as the hooks would have recorded them (Rrecreate D273).
    pub fn runs(&self) -> Vec<(String, Call)> {
        let call = |ax: u16| Call { registers: [("ax".to_owned(), u32::from(ax))].into(), ..Call::default() };
        let run = |run: &Run| match run {
            Run::Service => (SERVICE.to_owned(), Call::default()),
            Run::Call(function) => (CALL.to_owned(), call(*function)),
        };
        self.log.iter().map(run).collect()
    }

    /// Where the pass is in its runs (`runs`, every hook's): past the services and calls the driver made so far.
    pub fn position(&self, runs: &[(String, Call)]) -> usize {
        let mut left = self.made;
        for (i, (name, _)) in runs.iter().enumerate() {
            if left == 0 {
                return i;
            }
            if name == SERVICE || name == CALL {
                left -= 1;
            }
        }
        runs.len()
    }

    /// The pass's runs not made yet, taken out (the state rebuilt in the pass: a load), and given back.
    pub fn take_runs(&mut self) -> VecDeque<Run> {
        std::mem::take(&mut self.runs)
    }

    pub fn give_runs(&mut self, runs: VecDeque<Run>) {
        self.runs = runs;
    }

    /// The pass ends: the services after the game's last call.
    pub fn finish(&mut self) {
        while let Some(run) = self.runs.pop_front() {
            self.made += 1;
            if run == Run::Service {
                self.serve();
            }
        }
    }

    /// The pass's runs to `at` (an index in `runs`, every hook's) made: the services among them served, the calls the
    /// port made elsewhere (a cinematic's polls of the digitized sound) passed over.
    pub fn passed(&mut self, runs: &[(String, Call)], at: usize) {
        let from = self.position(runs);
        let count = runs.iter().take(at + 1).skip(from).filter(|(name, _)| name == SERVICE || name == CALL).count();
        for run in self.runs.drain(..count.min(self.runs.len())).collect::<Vec<_>>() {
            self.made += 1;
            if run == Run::Service {
                self.serve();
            }
        }
    }

    /// The game calls `function`: the services the timer made before it, in order; the call taken off (the
    /// digitized sound's calls through the same dispatcher, and the music's the port doesn't make, passed over).
    fn call(&mut self, function: u16) {
        if let Some(at) = self.runs.iter().position(|run| *run == Run::Call(function)) {
            let before: Vec<Run> = self.runs.drain(..=at).collect();
            self.made += before.len();
            for run in before {
                if run == Run::Service {
                    self.serve();
                }
            }
        }
        self.log.push(Run::Call(function));
    }

    /// Played live, while the game waits: `count` services (D176), their OPL writes apart from the pass's.
    pub fn serve_live(&mut self, count: u64) -> Vec<(u16, u8)> {
        let pass = std::mem::take(&mut self.opl);
        for _ in 0..count {
            self.serve();
        }
        std::mem::replace(&mut self.opl, pass)
    }

    /// `serve_driver`, from the timer's interrupt.
    fn serve(&mut self) {
        let Driver { xmidi, synth, opl, log, .. } = self;
        log.push(Run::Service);
        xmidi.serve(synth, opl);
    }

    /// +2FBAF's driver after it is loaded and detected: `init_driver` (AIL_INIT_DRVR, 66h: the sequencer's state
    /// cleared, the OPL3 reset, the synthesizer's state, the channels' defaults); then the state table's size (96h,
    /// for the game's allocation), the timbre cache's (99h: 3584) and the cache the game allocates given it (9Ah).
    /// The description's data suffix isn't `AD` (it is `OPL`), so `fixed_music` stays.
    pub fn init(&mut self) {
        // The driver loaded and initialized: `init_OK` (the game's own test is DS:8F5E's pointer to its image).
        self.call(INIT_DRVR);
        let Driver { xmidi, synth, opl, .. } = self;
        xmidi.init(synth, opl);
        self.call(STATE_TAB_SIZE);
        self.call(T_CACHE_SIZE);
        self.call(DEFINE_T_CACHE);
        self.synth.define_cache(yamaha::DEF_TC_SIZE);
    }

    /// The driver loaded (+2FBAF; the game tests DS:8F5E's pointer to its image, set with `init_OK`).
    pub fn loaded(&self) -> bool {
        self.xmidi.init_ok != 0
    }

    /// +2FA0F: the song `name` (a file of the game: the folder's or GLOBAL.BSA's, +07412) loaded, its sequence 0
    /// registered (97h); each timbre it asks for (9Bh) read from the global timbre library (`SAMPLE.OPL`, opened
    /// for it: +16283) and installed (9Ch); then each channel's part volume 127 (B7h, channels 1 to 16), the
    /// sequence started (AAh) and its volume the game menu's (`volume`, B1h, at once). Nothing without the driver.
    pub fn start_song(&mut self, name: &[u8], volume: u8) {
        if !self.loaded() {
            return;
        }
        let name = String::from_utf8_lossy(name).into_owned();
        let data = match crate::texts::game_file(&name) {
            Ok(data) => data,
            Err(_) => return,
        };
        self.song_file = Some(0);
        let library = rrc_runtime::original::file(TIMBRES).ok();
        self.call(REG_SEQ);
        self.song = self.xmidi.register(data, 0);
        if self.song == 0xFFFF {
            crate::unported("a song the driver can't register (ACD.EXE+2FA0F: AIL_shutdown)");
            return;
        }
        loop {
            self.call(T_REQ);
            let request = self.xmidi.request(&self.synth, self.song);
            if request == 0xFFFF {
                break;
            }
            let (bank, patch) = ((request >> 8) as u8, request as u8);
            let Some(timbre) = library.as_deref().and_then(|l| global_timbre(l, bank, patch)) else {
                crate::unported("a song's timbre not in SAMPLE.OPL (ACD.EXE+2FA0F: AIL_shutdown)");
                return;
            };
            self.call(INSTALL_T);
            let Driver { synth, opl, .. } = self;
            synth.install_timbre(opl, bank, patch, Some(&timbre));
        }
        for chan in 1..=16 {
            self.call(SET_CON_VAL);
            let Driver { xmidi, synth, opl, song, .. } = self;
            xmidi.set_control_val(synth, opl, *song, chan, yamaha::PART_VOLUME, 127);
        }
        self.call(START_SEQ);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.start(synth, opl, *song);
        self.call(SET_REL_VOL);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.set_rel_volume(synth, opl, *song, u16::from(volume), 0);
    }

    /// `+10DB8` (B1h, `set_rel_volume`) from the game menu's music buttons (`+25BDD`, `+25C1F`): the song's volume
    /// `volume` at once (0 ms), for the last song registered (DS:EB00, playing or not); none with no driver (`+1050C`
    /// finds no function).
    pub fn volume_set(&mut self, volume: u8) {
        if !self.loaded() {
            return;
        }
        self.call(SET_REL_VOL);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.set_rel_volume(synth, opl, *song, u16::from(volume), 0);
    }

    /// +2F9FD: the song's sequence's status (AEh: 1 playing).
    pub fn song_status(&mut self) -> u16 {
        self.call(SEQ_STAT);
        self.xmidi.status(self.song)
    }

    /// +2FE28: a loaded song faded out (B1h: volume 0 over 800 ms), a second's wait (+06B98 with 70), stopped (ABh),
    /// released (98h) and its file freed.
    pub fn stop_song(&mut self, tick: &rrc_runtime::Tick) {
        if self.song_file.is_none() {
            return;
        }
        self.call(SET_REL_VOL);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.set_rel_volume(synth, opl, *song, 0, 800);
        // The wait by the display (+06B98), a second on any PC: the song fades in it.
        tick.inputs.waited_for(70);
        self.call(STOP_SEQ);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.stop(synth, opl, *song);
        self.call(REL_SEQ_HND);
        self.xmidi.release(self.song);
        self.song_file = None;
        self.xmidi.table.file_freed();
    }
}

/// `+16283` (AIL's `load_global_timbre`): the library's entries (patch, bank, a 32-bit offset) read from its start
/// until a bank of FFh; the one for `bank`:`patch`, its timbre at its offset: its size's word, then the size less 2
/// bytes. None where it isn't there.
fn global_timbre(library: &[u8], bank: u8, patch: u8) -> Option<Vec<u8>> {
    let mut at = 0;
    let offset = loop {
        let entry = library.get(at..at + 6)?;
        if entry[1] == 0xFF {
            return None;
        }
        if entry[1] == bank && entry[0] == patch {
            break u32::from_le_bytes([entry[2], entry[3], entry[4], entry[5]]) as usize;
        }
        at += 6;
    };
    let size = usize::from(u16::from_le_bytes([*library.get(offset)?, *library.get(offset + 1)?]));
    library.get(offset..offset + size.max(2)).map(<[u8]>::to_vec)
}

/// The driver file's bytes at `offset`; the file read once, as the original loads it.
pub(crate) fn driver_bytes(offset: usize, len: usize) -> Vec<u8> {
    static DRIVER: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();
    match DRIVER.get_or_init(|| rrc_runtime::original::file(FILE)) {
        Ok(bytes) => bytes.get(offset..offset + len).map(<[u8]>::to_vec).unwrap_or_default(),
        Err(e) => {
            crate::unported(&format!("the music driver's file: {e}"));
            Vec::new()
        }
    }
}

/// The data segment's offset in the image.
pub const DS: u32 = 0x3BA00;

/// A song's name in the data segment (at `offset`, to its NUL), as the image has it.
pub fn name_at(offset: u16) -> Vec<u8> {
    let bytes = rrc_runtime::original::program().bytes(DS + u32::from(offset), 13);
    bytes.iter().take_while(|&&b| b != 0).copied().collect()
}
