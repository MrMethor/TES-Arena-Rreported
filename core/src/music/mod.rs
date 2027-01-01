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

/// What of the driver isn't state ([`Driver::take_runs`]).
pub type Runs = (VecDeque<Run>, usize, Vec<Run>, bool, Vec<[u8; 3]>);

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
    /// The port's own: the song (its name's offset in DS, 0 none) that begins once the one playing has faded out, the world
    /// going on meanwhile (quirk `song_change_holds_world`, fixed: [`Driver::fade_to`]).
    #[serde(default)]
    pub next: u16,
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
    #[serde(skip)] // not fed: set at each pass's start (`begin`)
    pub live: bool,
}

impl Driver {
    /// A pass begins: its services and the game's calls, as the hooks give them (D174).
    pub fn begin(&mut self, inputs: &rrc_runtime::Inputs) {
        self.live = inputs.is_live();
        self.runs = inputs
            .runs()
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

    /// What isn't state, taken out (the state rebuilt in the pass: a load) and given back: the pass's runs not made yet, how
    /// many were, those made as they came, whether it is played live, and the notes sent in it so far. A pass that went on
    /// after a load without one of the last three made its song's sound otherwise as it was run again.
    pub fn take_runs(&mut self) -> Runs {
        let notes = std::mem::take(&mut self.synth.notes);
        (std::mem::take(&mut self.runs), self.made, std::mem::take(&mut self.log), self.live, notes)
    }

    pub fn give_runs(&mut self, runs: Runs) {
        (self.runs, self.made, self.log, self.live, self.synth.notes) = runs;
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
        let found = self.runs.iter().position(|run| *run == Run::Call(function)).map(|at| at + 1);
        // Played live, a pass that goes on after a wait has the runs until it alone: a call past them comes after them all,
        // the services the wait took. Left to the pass's end they came after the song's stop, whose notes off then counted
        // as heard before the wait: its held notes sounded on into the next song.
        if let Some(to) = found.or_else(|| self.live.then_some(self.runs.len())) {
            let before: Vec<Run> = self.runs.drain(..to).collect();
            self.made += before.len();
            for run in before {
                if run == Run::Service {
                    self.serve();
                }
            }
        }
        self.log.push(Run::Call(function));
    }

    /// Played live, while the game waits: `count` services (D176), their OPL writes and the notes of them apart from the
    /// pass's.
    pub fn serve_live(&mut self, count: u64) -> (Vec<(u16, u8)>, Vec<[u8; 3]>) {
        let pass = (std::mem::take(&mut self.opl), std::mem::take(&mut self.synth.notes));
        for _ in 0..count {
            self.serve();
        }
        (std::mem::replace(&mut self.opl, pass.0), std::mem::replace(&mut self.synth.notes, pass.1))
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
        self.next = 0;
        if self.song_file.is_none() {
            return;
        }
        self.call(SET_REL_VOL);
        let Driver { xmidi, synth, opl, song, .. } = self;
        xmidi.set_rel_volume(synth, opl, *song, 0, 800);
        // The wait by the display (+06B98), a second on any PC: the song fades in it.
        tick.inputs.waited_for(70);
        self.let_go();
    }

    /// The song playing faded out as `stop_song` does, with no wait: `next` (its name's offset in DS) is to begin after it
    /// ([`Driver::faded`]).
    pub fn fade_to(&mut self, next: u16) {
        if self.song_file.is_some() {
            self.call(SET_REL_VOL);
            let Driver { xmidi, synth, opl, song, .. } = self;
            xmidi.set_rel_volume(synth, opl, *song, 0, 800);
        }
        self.next = next;
    }

    /// The song that is to begin now, the one before it silent or at its end and let go; once.
    pub fn faded(&mut self) -> Option<u16> {
        let sounds = self.song_file.is_some() && self.xmidi.status(self.song) == 1 && !self.xmidi.is_silent(self.song);
        if self.next == 0 || sounds {
            return None;
        }
        if self.song_file.is_some() {
            self.let_go();
        }
        Some(std::mem::take(&mut self.next))
    }

    /// The end of +2FE28: the song stopped (ABh), released (98h) and its file freed.
    fn let_go(&mut self) {
        self.call(STOP_SEQ);
        let Driver { xmidi, synth, opl, song, live, .. } = self;
        // At full speed the wait can be shorter than the fade (a black screen isn't waited on): what is left of the fade at
        // once, for a note let go before it is silent sounds on for seconds, into the next song.
        if *live && !xmidi.is_silent(*song) {
            xmidi.set_rel_volume(synth, opl, *song, 0, 0);
        }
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

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use rrc_runtime::{Simulation, Tick};

    use crate::Arena;

    /// The voices with a note on after `writes`, and those let go in them past the first `from` before they were silent.
    fn voices(writes: &[(u16, u8)], from: usize) -> (Vec<u16>, Vec<u16>) {
        const CARRIERS: [u16; 9] = [3, 4, 5, 11, 12, 13, 19, 20, 21];
        let mut registers = [0u8; 0x200];
        let mut loud = Vec::new();
        for (n, &(at, value)) in writes.iter().enumerate() {
            let (bank, voice) = (at & 0x100, (at & 0xFF).wrapping_sub(0xB0));
            if n >= from && voice < 9 && registers[usize::from(at)] & !value & 0x20 != 0 {
                let level = registers[usize::from(bank | (0x40 + CARRIERS[usize::from(voice)]))] & 0x3F;
                loud.extend((level != 0x3F).then_some(bank | voice));
            }
            registers[usize::from(at)] = value;
        }
        let on = (0..0x200).filter(|at| (0xB0..0xB9).contains(&(at & 0xFF)) && registers[usize::from(*at)] & 0x20 != 0);
        (on.collect(), loud)
    }

    /// Played live, a song is stopped in a pass that waits and is run again after it: its notes are let go, silent, however
    /// short the wait was, and what was heard while it waited is what the pass makes again.
    /// A game loaded in a pass: what was sent to the card before it stays the pass's, its writes and its notes.
    #[test]
    fn a_load_keeps_the_pass_s_notes() {
        let mut song = super::Driver::default();
        song.synth.notes = vec![[0xB0, 7, 100], [0xC0, 48, 0]];
        song.opl = vec![(0x105, 1)];
        let runs = song.take_runs();
        let read = rrc_runtime::serde_json::to_value(&song).unwrap();
        song = rrc_runtime::serde_json::from_value(read).unwrap();
        song.give_runs(runs);
        assert_eq!((song.synth.notes, song.opl), (vec![[0xB0, 7, 100], [0xC0, 48, 0]], vec![(0x105, 1)]));
    }

    #[test]
    fn the_next_song_begins_as_the_one_playing_has_faded() {
        if std::env::var_os("RRC_GAME").is_none() {
            eprintln!("skipped: no game (RRC_GAME)");
            return;
        }
        let mut song = Arena::start().music_driver;
        song.init();
        song.start_song(&super::name_at(crate::INTRO_SONG), 100);
        song.serve_live(240);
        assert_eq!(song.faded(), None, "none asked for");
        song.fade_to(crate::INTRO_SONG);
        let services = (1..200).find(|_| {
            song.serve_live(1);
            song.faded() == Some(crate::INTRO_SONG)
        });
        assert!(services.is_some_and(|n| (90..100).contains(&n)), "800 ms of the 120 Hz service: {services:?}");
        assert_eq!((song.song_file, song.faded()), (None, None), "let go, and told once");
        // At its end already, or none playing: at once.
        song.fade_to(crate::INTRO_SONG);
        assert_eq!(song.faded(), Some(crate::INTRO_SONG));
        // A place left meanwhile lets go of both.
        song.fade_to(crate::INTRO_SONG);
        let inputs = rrc_platform::inputs(&[]);
        song.stop_song(&Tick { number: 1, sync: "play", inputs: &inputs, spun: None, next: None });
        assert_eq!(song.faded(), None);
    }

    #[test]
    fn a_song_stopped_in_a_live_pass_leaves_no_note_on() {
        if std::env::var_os("RRC_GAME").is_none() {
            eprintln!("skipped: no game (RRC_GAME)");
            return;
        }
        let stops = |song: &super::Driver, inputs: &rrc_runtime::Inputs| {
            let (mut song, tick) = (song.clone(), Tick { number: 1, sync: "play", inputs, spun: None, next: None });
            song.begin(inputs);
            let stopped = catch_unwind(AssertUnwindSafe(|| song.stop_song(&tick))).is_ok();
            song.finish();
            (song, stopped)
        };
        for waited in [0, 20, 120] {
            let mut song = Arena::start().music_driver;
            song.init();
            song.start_song(&super::name_at(crate::INTRO_SONG), 100);
            let mut all = std::mem::take(&mut song.opl);
            while voices(&all, 0).0.len() < 4 {
                all.extend(song.serve_live(1).0);
            }
            let mut inputs = rrc_platform::inputs(&[]).live();
            let (mut waits, stopped) = stops(&song, &inputs);
            assert!(!stopped, "a second's wait");
            let mut heard = std::mem::take(&mut waits.opl);
            heard.extend(waits.serve_live(waited).0);
            inputs.poll(&rrc_platform::inputs(&[]));
            inputs.again(waits.runs());
            let (again, stopped) = stops(&song, &inputs);
            assert!(stopped && again.opl.starts_with(&heard), "waited {waited}");
            let wait_ended = all.len() + heard.len();
            all.extend(again.opl);
            assert_eq!(voices(&all, wait_ended), (vec![], vec![]), "waited {waited}");
        }
    }
}
