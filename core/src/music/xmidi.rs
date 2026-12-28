//! The sequencer: `XMIDI.ASM`, from AIL V2.14's source. It keeps the sequences the game registers, plays their events
//! from the driver's 120 Hz service, and keeps the channels' controllers, programs and pitch wheels for all of them
//! (the global shadow), each sent to the synthesizer as a MIDI message. Its arithmetic is the source's: some 32-bit
//! compares test the low words signed (`jge` after the high words compared equal), and those are kept.

use serde::{Deserialize, Serialize};

use super::yamaha::{ALL_NOTES_OFF, DEF_PITCH_H, DEF_PITCH_L, NUM_CHANS, PART_VOLUME, SUSTAIN, Synth, VOICE_PROTECT};

/// Sequence handles; FOR loops' nesting; notes a sequence may have on.
pub const NSEQS: usize = 8;
const FOR_NEST: usize = 4;
const MAX_NOTES: usize = 32;
/// The channels the synthesizer plays (MIN_TRUE_CHAN to MAX_REC_CHAN, 1-based: 2 to 10), and MAX_TRUE_CHAN (9).
const FIRST_CHAN: usize = 1;
const LAST_CHAN: usize = 9;
const MAX_TRUE_CHAN: usize = 9;
/// QUANT_TIME (8333 us an interval), and 16,000,000 over QUANT_RATE (`QUANT_TIME_16`).
const QUANT_TIME: u32 = 8333;
const QUANT_TIME_16: u32 = 0x208D5;
/// The default volume (DEF_SYNTH_VOL).
const DEF_SYNTH_VOL: u16 = 100;

/// A sequence's status.
pub const SEQ_STOPPED: u16 = 0;
pub const SEQ_PLAYING: u16 = 1;
pub const SEQ_DONE: u16 = 2;

/// The XMIDI controllers the sequencer interprets (AIL.INC).
const CHAN_LOCK: u8 = 110;
const CHAN_PROTECT: u8 = 111;
const INDIRECT_C_PFX: u8 = 115;
const FOR_LOOP: u8 = 116;
const NEXT_LOOP: u8 = 117;
const CLEAR_BEAT_BAR: u8 = 118;
const CALLBACK_TRIG: u8 = 119;

/// In the driver's file: the controllers kept per channel (`logged_ctrls`: part volume, modulation, panpot,
/// expression, sustain, patch bank select, channel lock, channel protect, voice protect), their defaults
/// (`ctrl_default`, FFh none) and the channels' default programs (`prg_default`, channels 2 to 10, FFh none).
const LOGGED_CTRLS: usize = 0x2820;
const NUM_CONTROLS: usize = 9;
const CTRL_DEFAULT: usize = LOGGED_CTRLS + NUM_CONTROLS;
const PRG_DEFAULT: usize = CTRL_DEFAULT + NUM_CONTROLS;
/// `logged_ctrls`' order: the indexes of part volume (PV), sustain (SUS), channel lock, channel protect and voice
/// protect in `chan_controls` and `global_controls` (each 16 channels).
const PV: usize = 0;
const SUS: usize = 4;
const C_LOCK: usize = 6;
const C_PROT: usize = 7;
const V_PROT: usize = 8;

/// `state_table`'s size (AIL_STATE_TAB_SIZE's answer).
pub const STATE_SIZE: u16 = 0x208;

/// A sequence's state table (`state_table`, the game's memory it was given): its XMIDI data, and where in it its
/// chunks and next event are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    /// The XMIDI file the game registered it from (the CAT or FORM, whole: the game's buffer, carried at a
    /// transplant with the heap past it), and how far into it its TIMB, RBRN and EVNT chunks and next event are
    /// (the source's far pointers; TIMB and RBRN none if missing).
    #[serde(default, deserialize_with = "bytes_or_none")]
    pub data: Vec<u8>,
    pub timb: Option<u16>,
    pub rbrn: Option<u16>,
    pub evnt: Option<u16>,
    pub evnt_ptr: Option<u16>,
    pub cur_callback: u16,
    pub seq_handle: u16,
    pub seq_started: u16,
    pub status: u16,
    pub post_release: u16,
    pub interval_cnt: i16,
    pub note_count: u16,
    pub vol_percent: u16,
    pub vol_target: u16,
    pub vol_accum: u32,
    pub vol_period: u32,
    pub tempo_error: i16,
    pub tempo_percent: u16,
    pub tempo_target: u16,
    pub tempo_accum: u32,
    pub tempo_period: u32,
    pub beat_count: u16,
    pub measure_count: u16,
    pub time_numerator: u16,
    pub time_fraction: u32,
    pub beat_fraction: u32,
    pub time_per_beat: u32,
    pub for_ptrs: [Option<u16>; FOR_NEST],
    pub for_loop_cnt: [u16; FOR_NEST],
    pub chan_map: [u8; NUM_CHANS],
    pub chan_program: [u8; NUM_CHANS],
    pub chan_pitch_l: [u8; NUM_CHANS],
    pub chan_pitch_h: [u8; NUM_CHANS],
    pub chan_indirect: [u8; NUM_CHANS],
    /// `chan_controls`: the logged controllers by channel, as `global_controls`.
    pub chan_controls: Vec<u8>,
    pub note_chan: [u8; MAX_NOTES],
    pub note_num: [u8; MAX_NOTES],
    /// Each queued note's intervals left (`note_time_l`, `note_time_h`).
    pub note_time_l: [u16; MAX_NOTES],
    pub note_time_h: [u16; MAX_NOTES],
}

/// A carried buffer: null (its pointer null) is none.
fn bytes_or_none<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
    Ok(Option::<Vec<u8>>::deserialize(d)?.unwrap_or_default())
}

/// The sequencer's state (the source's names).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequencer {
    /// The state table the game gives a sequence (Arena's one, `song_state`), and whether each handle points to it
    /// (`sequence_state`, handle 4n is entry n: set, or null where the handle is free).
    pub table: Sequence,
    pub sequence_state: [bool; NSEQS],
    pub sequence_count: u16,
    pub current_handle: u16,
    pub service_active: u16,
    /// The global shadow: each logged controller's value by channel (`global_controls`: the controller's index in
    /// `logged_ctrls` times 16 plus the channel), the programs and pitch wheels; FFh unknown.
    pub global_controls: Vec<u8>,
    pub global_program: [u8; NUM_CHANS],
    pub global_pitch_l: [u8; NUM_CHANS],
    pub global_pitch_h: [u8; NUM_CHANS],
    /// The notes on by channel, the channels' locks (bit 7 locked, 6 lock-protected).
    pub active_notes: [u8; NUM_CHANS],
    pub lock_status: [u8; NUM_CHANS],
    /// The driver initialized.
    pub init_ok: u16,
}

impl Default for Sequencer {
    fn default() -> Sequencer {
        Sequencer {
            table: Sequence { chan_controls: vec![0; NUM_CONTROLS * NUM_CHANS], ..Sequence::default() },
            sequence_state: [false; NSEQS],
            sequence_count: 0,
            current_handle: 0,
            service_active: 0,
            global_controls: vec![0; NUM_CONTROLS * NUM_CHANS],
            global_program: [0; NUM_CHANS],
            global_pitch_l: [0; NUM_CHANS],
            global_pitch_h: [0; NUM_CHANS],
            active_notes: [0; NUM_CHANS],
            lock_status: [0; NUM_CHANS],
            init_ok: 0,
        }
    }
}

/// The driver file's `logged_ctrls`.
fn logged_ctrls() -> Vec<u8> {
    super::driver_bytes(LOGGED_CTRLS, NUM_CONTROLS)
}

/// `ctrl_hash`: a logged controller's index in `logged_ctrls`, none for another.
fn ctrl_index(control: u8) -> Option<usize> {
    logged_ctrls().iter().position(|&c| c == control)
}

/// A variable-length number at `at`: its value and where it ends.
fn vln(data: &[u8], mut at: usize) -> (u32, usize) {
    let mut value: u32 = 0;
    loop {
        let byte = data.get(at).copied().unwrap_or(0);
        at += 1;
        value |= u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return (value, at);
        }
        value <<= 7;
    }
}

/// A big-endian doubleword at `at`.
fn be32(data: &[u8], at: usize) -> u32 {
    let b = |i: usize| u32::from(data.get(at + i).copied().unwrap_or(0));
    b(0) << 24 | b(1) << 16 | b(2) << 8 | b(3)
}

/// The chunk tag at `at` is `tag`.
fn tag(data: &[u8], at: usize, tag: &[u8; 4]) -> bool {
    data.get(at..at + 4) == Some(&tag[..])
}

/// `find_seq`: where sequence `num` (0 on) of an XMIDI file starts: its FORM XMID chunk, whole file a FORM (only 0)
/// or a CAT of them. None where it isn't there.
fn find_seq(data: &[u8], num: u16) -> Option<usize> {
    let mut count = u32::from(num) + 1;
    let mut at = 0usize;
    // The first IFF chunk whose type is XMID.
    loop {
        if !(tag(data, at, b"CAT ") || tag(data, at, b"FORM")) {
            return None;
        }
        if tag(data, at + 8, b"XMID") {
            break;
        }
        at = at.checked_add(be32(data, at + 4) as usize + 8)?;
    }
    let mut end = (be32(data, at + 4) as i64) - 5;
    if tag(data, at, b"FORM") {
        return (count == 1).then_some(at);
    }
    at += 12;
    loop {
        if tag(data, at + 8, b"XMID") {
            count -= 1;
            if count == 0 {
                return Some(at);
            }
        }
        let len = be32(data, at + 4) as i64 + 8;
        end -= len;
        if end < 0 {
            return None;
        }
        at += len as usize;
    }
}

/// The state table of handle entry `index`, where one is registered there.
fn registered<'a>(state: &[bool; NSEQS], table: &'a mut Sequence, index: usize) -> Option<&'a mut Sequence> {
    state.get(index).copied().unwrap_or(false).then_some(table)
}

fn registered_ref<'a>(state: &[bool; NSEQS], table: &'a Sequence, index: usize) -> Option<&'a Sequence> {
    state.get(index).copied().unwrap_or(false).then_some(table)
}

impl Sequence {
    /// A queued note's intervals left.
    fn note_time(&self, slot: usize) -> u32 {
        u32::from(self.note_time_h[slot]) << 16 | u32::from(self.note_time_l[slot])
    }

    fn set_note_time(&mut self, slot: usize, time: u32) {
        (self.note_time_l[slot], self.note_time_h[slot]) = (time as u16, (time >> 16) as u16);
    }

    /// The song's file let go by the game (+2FE28): where the pointers point no file is (they read as none).
    pub fn file_freed(&mut self) {
        self.data.clear();
        (self.timb, self.rbrn, self.evnt, self.evnt_ptr) = (None, None, None, None);
        self.for_ptrs = [None; FOR_NEST];
    }

    /// `rewind_seq`: the loops none, the channels mapped to themselves, the sequence's programs, pitch wheels,
    /// indirections, controllers and notes none; no callback, interval or note; the volume and tempo 100%, no beat,
    /// no measure (FFFFh: before the first time signature), 4/4 and 120 beats a minute.
    fn rewind(&mut self) {
        self.for_loop_cnt = [0xFFFF; FOR_NEST];
        for chan in 0..NUM_CHANS {
            self.chan_map[chan] = chan as u8;
        }
        self.chan_program = [0xFF; NUM_CHANS];
        self.chan_pitch_l = [0xFF; NUM_CHANS];
        self.chan_pitch_h = [0xFF; NUM_CHANS];
        self.chan_indirect = [0xFF; NUM_CHANS];
        self.chan_controls = vec![0xFF; NUM_CONTROLS * NUM_CHANS];
        self.note_chan = [0xFF; MAX_NOTES];
        self.cur_callback = 0xFFFF;
        self.interval_cnt = 0;
        self.note_count = 0;
        self.vol_percent = DEF_SYNTH_VOL;
        self.vol_target = DEF_SYNTH_VOL;
        self.tempo_percent = 100;
        self.tempo_target = 100;
        self.tempo_error = 0;
        self.beat_count = 0;
        self.measure_count = 0xFFFF;
        self.beat_fraction = 0;
        self.time_fraction = 0;
        self.time_numerator = 4;
        self.time_per_beat = 0x7A1200;
    }
}

/// A Note On or Off, a controller, a program change or a pitch wheel, through the synthesizer.
fn send(synth: &mut Synth, opl: &mut Vec<(u16, u8)>, status: u8, d1: u8, d2: u8) {
    synth.send_midi_message(opl, status, d1, d2);
}

impl Sequencer {
    /// `init_driver`: the service not active, no sequence, the global shadow unknown (FFh), the locks and the notes
    /// none; the synthesizer reset (`reset_synth`, `init_synth`); then for channels 2 to 10 each logged controller's
    /// default (those that have one) and the default pitch wheel and program, kept in the shadow and sent.
    pub fn init(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>) {
        self.service_active = 0;
        self.sequence_count = 0;
        self.global_controls = vec![0xFF; NUM_CONTROLS * NUM_CHANS];
        self.global_program = [0xFF; NUM_CHANS];
        self.global_pitch_l = [0xFF; NUM_CHANS];
        self.global_pitch_h = [0xFF; NUM_CHANS];
        self.sequence_state = [false; NSEQS];
        self.lock_status = [0; NUM_CHANS];
        self.active_notes = [0; NUM_CHANS];
        synth.reset(opl);
        synth.init();
        let logged = logged_ctrls();
        let defaults = super::driver_bytes(CTRL_DEFAULT, NUM_CONTROLS);
        for (index, (&control, &default)) in logged.iter().zip(&defaults).enumerate() {
            if default == 0xFF {
                continue;
            }
            for chan in FIRST_CHAN..=LAST_CHAN {
                self.global_controls[index * NUM_CHANS + chan] = default;
                send(synth, opl, 0xB0 | chan as u8, control, default);
            }
        }
        let programs = super::driver_bytes(PRG_DEFAULT, LAST_CHAN - FIRST_CHAN + 1);
        for chan in FIRST_CHAN..=LAST_CHAN {
            self.global_pitch_l[chan] = DEF_PITCH_L;
            self.global_pitch_h[chan] = DEF_PITCH_H;
            send(synth, opl, 0xE0 | chan as u8, DEF_PITCH_L, DEF_PITCH_H);
            let program = programs.get(chan - FIRST_CHAN).copied().unwrap_or(0xFF);
            if program != 0xFF {
                self.global_program[chan] = program;
                send(synth, opl, 0xC0 | chan as u8, program, 0);
            }
        }
        self.init_ok = 1;
    }

    /// The sequence of `handle` (4n), if registered.
    fn seq(&mut self, handle: u16) -> Option<&mut Sequence> {
        if handle == 0xFFFF {
            return None;
        }
        registered(&self.sequence_state, &mut self.table, usize::from(handle / 4))
    }

    /// `register_seq` (97h): sequence `num` of the XMIDI `data` in the first free handle, its state table the game's:
    /// TIMB and RBRN none (their segments cleared), then its chunks found to EVNT (the last): its handle, EVNT, no
    /// release waiting, not started, stopped, counted, rewound; what else the table holds stays. FFFFh where no
    /// handle is free or the sequence isn't there. (The game gives no controller table: `ctrl_ptr` stays null.)
    pub fn register(&mut self, data: Vec<u8>, num: u16) -> u16 {
        let Some(free) = self.sequence_state.iter().position(|&set| !set) else { return 0xFFFF };
        let Some(start) = find_seq(&data, num) else { return 0xFFFF };
        let handle = (free * 4) as u16;
        self.sequence_state[free] = true;
        let seq = &mut self.table;
        (seq.timb, seq.rbrn) = (None, None);
        let mut at = start + 12;
        let evnt = loop {
            if at + 8 > data.len() {
                crate::unported("an XMIDI sequence without its EVNT chunk (XMIDI.ASM register_seq)");
                return 0xFFFF;
            }
            let next = at + be32(&data, at + 4) as usize + 8;
            if tag(&data, at, b"TIMB") {
                seq.timb = Some(at as u16);
            } else if tag(&data, at, b"RBRN") {
                seq.rbrn = Some(at as u16);
            } else if tag(&data, at, b"EVNT") {
                break at;
            }
            at = next;
        };
        seq.data = data;
        seq.seq_handle = handle;
        seq.evnt = Some(evnt as u16);
        seq.post_release = 0;
        seq.seq_started = 0;
        seq.status = SEQ_STOPPED;
        self.sequence_count += 1;
        self.table.rewind();
        handle
    }

    /// `get_request` (9Bh): the first timbre the sequence's TIMB chunk lists that the cache lacks (YAMAHA.INC's), its
    /// number low and its bank high; FFFFh for none or no handle.
    pub fn request(&mut self, synth: &Synth, handle: u16) -> u16 {
        match self.seq(handle) {
            Some(seq) => synth.get_request(&seq.data, seq.timb.map(usize::from)),
            None => 0xFFFF,
        }
    }

    /// `release_seq` (98h): the handle freed; a playing sequence's when it ends.
    pub fn release(&mut self, handle: u16) {
        let Some(seq) = self.seq(handle) else { return };
        if seq.status == SEQ_PLAYING {
            seq.post_release = 1;
            return;
        }
        self.sequence_state[usize::from(handle / 4)] = false;
        self.sequence_count = self.sequence_count.wrapping_sub(1);
    }

    /// `start_seq` (AAh): a playing sequence stopped first; rewound, its next event the EVNT chunk's first, playing.
    pub fn start(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, handle: u16) {
        if self.seq(handle).is_none() {
            return;
        }
        if self.seq(handle).is_some_and(|s| s.status == SEQ_PLAYING) {
            self.stop(synth, opl, handle);
        }
        let seq = self.seq(handle).expect("checked");
        seq.rewind();
        seq.evnt_ptr = seq.evnt.map(|at| at.wrapping_add(8));
        seq.status = SEQ_PLAYING;
        seq.seq_started = 1;
    }

    /// `stop_seq` (ABh): a playing sequence's notes off (`flush_note_queue`), what it owns let go (`reset_sequence`),
    /// stopped.
    pub fn stop(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, handle: u16) {
        if !self.seq(handle).is_some_and(|s| s.status == SEQ_PLAYING) {
            return;
        }
        let index = usize::from(handle / 4);
        self.flush_note_queue(synth, opl, index);
        self.reset_sequence(synth, opl, index);
        if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
            seq.status = SEQ_STOPPED;
        }
    }

    /// `get_seq_status` (AEh): FFFFh for no handle.
    pub fn status(&mut self, handle: u16) -> u16 {
        self.seq(handle).map_or(0xFFFF, |s| s.status)
    }

    /// Whether the sequence's volume is 0 now, or it has none.
    pub fn is_silent(&mut self, handle: u16) -> bool {
        self.seq(handle).is_none_or(|s| s.vol_percent == 0)
    }

    /// `set_rel_volume` (B1h): the volume's target; at once (`XMIDI_volume`) without a gradient, else in steps of
    /// `grad` ms over the difference.
    pub fn set_rel_volume(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, handle: u16, volume: u16, grad: u16) {
        let Some(seq) = self.seq(handle) else { return };
        seq.vol_target = volume;
        if grad == 0 {
            seq.vol_percent = volume;
            let index = usize::from(handle / 4);
            self.xmidi_volume(synth, opl, index);
            return;
        }
        let delta = (seq.vol_target as i16).wrapping_sub(seq.vol_percent as i16);
        if delta == 0 {
            return;
        }
        let delta = u32::from(delta.unsigned_abs());
        let period = (10 * u32::from(grad)) / delta;
        seq.vol_period = if period == 0 { 1 } else { period };
        seq.vol_accum = 0;
    }

    /// `set_control_val` (B7h): controller `control` of 1-based channel `chan` set to `val` (`XMIDI_control`).
    pub fn set_control_val(
        &mut self,
        synth: &mut Synth,
        opl: &mut Vec<(u16, u8)>,
        handle: u16,
        chan: u16,
        control: u8,
        val: u8,
    ) {
        if self.seq(handle).is_none() {
            return;
        }
        self.control(synth, opl, usize::from(handle / 4), chan.wrapping_sub(1) as u8, control, val);
    }

    /// `XMIDI_volume`: each channel's part volume scaled by the sequence's volume (at most 127), in the shadow, sent
    /// where the channel isn't locked.
    fn xmidi_volume(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) {
        let Some(seq) = registered_ref(&self.sequence_state, &self.table, index) else { return };
        let (percent, controls, map) = (seq.vol_percent, seq.chan_controls.clone(), seq.chan_map);
        for chan in 0..NUM_CHANS {
            let pv = controls[PV * NUM_CHANS + chan];
            if pv == 0xFF {
                continue;
            }
            let volume = ((u32::from(pv) * u32::from(percent)) / 100).min(127) as u8;
            self.global_controls[PV * NUM_CHANS + chan] = volume;
            if self.lock_status[chan] & 0x80 == 0 {
                send(synth, opl, 0xB0 | map[chan], PART_VOLUME, volume);
            }
        }
    }

    /// `flush_note_queue`: the sequence's queued notes off.
    fn flush_note_queue(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) {
        for slot in 0..MAX_NOTES {
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
            let chan = seq.note_chan[slot];
            if chan == 0xFF {
                continue;
            }
            seq.note_chan[slot] = 0xFF;
            let (num, physical) = (seq.note_num[slot], seq.chan_map[usize::from(chan)]);
            self.active_notes[usize::from(physical)] = self.active_notes[usize::from(physical)].wrapping_sub(1);
            send(synth, opl, 0x80 | physical, num, 0);
        }
        if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
            seq.note_count = 0;
        }
    }

    /// `flush_channel_notes`: every sequence's queued notes on channel `chan` off.
    fn flush_channel_notes(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, chan: u8) {
        for index in 0..NSEQS {
            if registered_ref(&self.sequence_state, &self.table, index).is_none_or(|s| s.note_count == 0) {
                continue;
            }
            for slot in 0..MAX_NOTES {
                let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { break };
                if seq.note_chan[slot] != chan {
                    continue;
                }
                seq.note_chan[slot] = 0xFF;
                let (num, physical) = (seq.note_num[slot], seq.chan_map[usize::from(chan)]);
                self.active_notes[usize::from(physical)] = self.active_notes[usize::from(physical)].wrapping_sub(1);
                send(synth, opl, 0x80 | physical, num, 0);
                if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
                    seq.note_count = seq.note_count.wrapping_sub(1);
                }
            }
        }
    }

    /// `reset_sequence`: what the sequence owns let go: a sustain it holds off, a channel it locked flushed and
    /// released, its channel protection and voice protection off.
    fn reset_sequence(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) {
        for chan in 0..NUM_CHANS {
            let Some(seq) = registered_ref(&self.sequence_state, &self.table, index) else { return };
            let controls = seq.chan_controls.clone();
            if (controls[SUS * NUM_CHANS + chan] as i8) >= 64 {
                self.global_controls[SUS * NUM_CHANS + chan] = 0;
                send(synth, opl, 0xB0 | chan as u8, SUSTAIN, 0);
            }
            if (controls[C_LOCK * NUM_CHANS + chan] as i8) >= 64 {
                self.flush_channel_notes(synth, opl, chan as u8);
                let physical = registered_ref(&self.sequence_state, &self.table, index).map_or(chan as u8, |s| s.chan_map[chan]);
                self.release_channel(synth, opl, u16::from(physical) + 1);
                if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
                    seq.chan_map[chan] = chan as u8;
                }
            }
            if (controls[C_PROT * NUM_CHANS + chan] as i8) >= 64 {
                self.lock_status[chan] &= 0xBF;
            }
            if (controls[V_PROT * NUM_CHANS + chan] as i8) >= 64 {
                send(synth, opl, 0xB0 | chan as u8, VOICE_PROTECT, 0);
            }
        }
    }

    /// `lock_channel` (BFh): the highest channel of 2 to 9 with the fewest notes, not locked nor protected (or not
    /// locked, where none is): its sustain off, its notes flushed, locked. Its 1-based number, 0 where none.
    fn lock_channel(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>) -> u16 {
        let mut mask = 0xC0u8;
        loop {
            let mut fewest = 0xFFu8;
            let mut found: Option<usize> = None;
            for chan in (FIRST_CHAN..MAX_TRUE_CHAN).rev() {
                if self.lock_status[chan] & mask != 0 || self.active_notes[chan] >= fewest {
                    continue;
                }
                fewest = self.active_notes[chan];
                found = Some(chan);
            }
            if let Some(chan) = found {
                send(synth, opl, 0xB0 | chan as u8, SUSTAIN, 0);
                self.flush_channel_notes(synth, opl, chan as u8);
                self.active_notes[chan] = 0;
                self.lock_status[chan] |= 0x80;
                return chan as u16 + 1;
            }
            if mask == 0x80 {
                return 0;
            }
            mask = 0x80;
        }
    }

    /// `release_channel` (C1h): a locked channel unlocked and silenced, then its shadowed controllers, program and
    /// pitch wheel sent again.
    fn release_channel(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, chan: u16) {
        let chan = usize::from(chan.wrapping_sub(1) & 0x0F);
        if self.lock_status[chan] & 0x80 == 0 {
            return;
        }
        self.lock_status[chan] &= 0x7F;
        self.active_notes[chan] = 0;
        send(synth, opl, 0xB0 | chan as u8, SUSTAIN, 0);
        send(synth, opl, 0xB0 | chan as u8, ALL_NOTES_OFF, 0);
        for (index, &control) in logged_ctrls().iter().enumerate() {
            let value = self.global_controls[index * NUM_CHANS + chan];
            if value != 0xFF {
                send(synth, opl, 0xB0 | chan as u8, control, value);
            }
        }
        if self.global_program[chan] != 0xFF {
            send(synth, opl, 0xC0 | chan as u8, self.global_program[chan], 0);
        }
        let (l, h) = (self.global_pitch_l[chan], self.global_pitch_h[chan]);
        if l != 0xFF && h != 0xFF {
            send(synth, opl, 0xE0 | chan as u8, l, h);
        }
    }

    /// `XMIDI_control`: a Control Change of the sequence's logical channel `chan`: an indirection's value from the
    /// controller table; a logged controller kept in the shadow and the sequence's table; then the sequencer's own
    /// (part volume scaled, beat and bar cleared, callback, FOR and NEXT, protection, lock, indirection) or sent.
    fn control(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize, chan: u8, control: u8, val: u8) {
        let chan_i = usize::from(chan & 0x0F);
        let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
        let mut value = val;
        if seq.chan_indirect[chan_i] != 0xFF {
            seq.chan_indirect[chan_i] = 0xFF;
            crate::unported("an XMIDI indirect controller's value from the controller table (XMIDI_control)");
            value = 0;
        }
        if let Some(i) = ctrl_index(control) {
            self.global_controls[i * NUM_CHANS + chan_i] = value;
            seq.chan_controls[i * NUM_CHANS + chan_i] = value;
        }
        match control {
            PART_VOLUME => {
                let percent = seq.vol_percent;
                let mut out = value;
                if percent != 100 {
                    out = ((u32::from(value) * u32::from(percent)) / 100).min(127) as u8;
                    self.global_controls[PV * NUM_CHANS + chan_i] = out;
                }
                self.send_control(synth, opl, index, chan_i, PART_VOLUME, out);
            }
            CLEAR_BEAT_BAR => {
                seq.beat_count = 0;
                seq.measure_count = 0;
                seq.beat_fraction = 0u32.wrapping_sub(seq.time_fraction);
            }
            CALLBACK_TRIG => seq.cur_callback = u16::from(value),
            FOR_LOOP => {
                if let Some(i) = seq.for_loop_cnt.iter().position(|&c| c == 0xFFFF) {
                    seq.for_loop_cnt[i] = u16::from(value);
                    seq.for_ptrs[i] = seq.evnt_ptr;
                }
            }
            NEXT_LOOP => {
                if (value as i8) < 64 {
                    return;
                }
                if let Some(i) = seq.for_loop_cnt.iter().rposition(|&c| c != 0xFFFF) {
                    if seq.for_loop_cnt[i] != 0 {
                        seq.for_loop_cnt[i] -= 1;
                        if seq.for_loop_cnt[i] == 0 {
                            seq.for_loop_cnt[i] = 0xFFFF;
                            return;
                        }
                    }
                    seq.evnt_ptr = seq.for_ptrs[i];
                }
            }
            CHAN_PROTECT => {
                self.lock_status[chan_i] |= 0x40;
                if (value as i8) < 64 {
                    self.lock_status[chan_i] &= 0xBF;
                }
            }
            CHAN_LOCK => {
                if (value as i8) >= 64 {
                    let got = self.lock_channel(synth, opl).wrapping_sub(1);
                    let physical = if got == 0xFFFF { chan_i as u8 } else { got as u8 };
                    if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
                        seq.chan_map[chan_i] = physical;
                    }
                } else {
                    self.flush_channel_notes(synth, opl, chan_i as u8);
                    let physical = registered_ref(&self.sequence_state, &self.table, index).map_or(chan_i as u8, |s| s.chan_map[chan_i]);
                    self.release_channel(synth, opl, u16::from(physical) + 1);
                    if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
                        seq.chan_map[chan_i] = chan_i as u8;
                    }
                }
            }
            INDIRECT_C_PFX => seq.chan_indirect[chan_i] = value,
            _ => self.send_control(synth, opl, index, chan_i, control, value),
        }
    }

    /// `__send`: a controller sent on the channel the sequence maps `chan` to, where `chan` isn't locked.
    fn send_control(
        &mut self,
        synth: &mut Synth,
        opl: &mut Vec<(u16, u8)>,
        index: usize,
        chan: usize,
        control: u8,
        value: u8,
    ) {
        if self.lock_status[chan] & 0x80 != 0 {
            return;
        }
        let physical = registered_ref(&self.sequence_state, &self.table, index).map_or(chan as u8, |s| s.chan_map[chan]);
        send(synth, opl, 0xB0 | physical, control, value);
    }

    /// `serve_driver` (the 120 Hz service): unless a service runs, each playing sequence by its tempo (each 100 of
    /// the tempo's error an interval): its expired notes off, its events at the interval's count, its beat; then its
    /// tempo's and volume's gradients.
    pub fn serve(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>) {
        if self.service_active != 0 {
            return;
        }
        self.service_active += 1;
        // For all sequences: the handle from -4 on, each registered one served.
        self.current_handle = 0xFFFC;
        let mut seqcnt = self.sequence_count;
        while seqcnt != 0 {
            let Some(index) = (usize::from(self.current_handle.wrapping_add(4)) / 4..NSEQS).find(|&i| self.sequence_state[i])
            else {
                break;
            };
            self.current_handle = (index * 4) as u16;
            self.serve_sequence(synth, opl, index);
            seqcnt -= 1;
        }
        self.service_active -= 1;
    }

    /// One sequence's service.
    fn serve_sequence(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) {
        let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
        if seq.status != SEQ_PLAYING {
            return;
        }
        let mut error = seq.tempo_error.wrapping_add(seq.tempo_percent as i16);
        seq.tempo_error = error;
        error = error.wrapping_sub(100);
        while error >= 0 {
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
            seq.tempo_error = error;
            if seq.note_count != 0 {
                self.expire_notes(synth, opl, index);
            }
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
            seq.interval_cnt = seq.interval_cnt.wrapping_sub(1);
            if seq.interval_cnt <= 0 && !self.events(synth, opl, index) {
                return;
            }
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
            // The beat: the fraction past a beat's time a beat on, past the numerator a measure (the low words
            // compared signed).
            let mut fraction = seq.beat_fraction.wrapping_add(seq.time_fraction);
            if beyond(fraction, seq.time_per_beat) {
                fraction = fraction.wrapping_sub(seq.time_per_beat);
                seq.beat_count = seq.beat_count.wrapping_add(1);
                if seq.beat_count >= seq.time_numerator {
                    seq.beat_count = 0;
                    seq.measure_count = seq.measure_count.wrapping_add(1);
                }
            }
            seq.beat_fraction = fraction;
            error = seq.tempo_error.wrapping_sub(100);
        }
        let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
        if seq.tempo_percent != seq.tempo_target {
            let rising = (seq.tempo_percent as i16) < (seq.tempo_target as i16);
            let (accum, change) = gradient(seq.tempo_accum, seq.tempo_period);
            seq.tempo_accum = accum;
            if change != 0 {
                seq.tempo_percent = step_toward(seq.tempo_percent, seq.tempo_target, change, rising);
            }
        }
        if seq.vol_percent != seq.vol_target {
            let rising = (seq.vol_percent as i16) < (seq.vol_target as i16);
            let (accum, change) = gradient(seq.vol_accum, seq.vol_period);
            seq.vol_accum = accum;
            if change != 0 {
                seq.vol_percent = step_toward(seq.vol_percent, seq.vol_target, change, rising);
                self.xmidi_volume(synth, opl, index);
            }
        }
    }

    /// `__do_queue`: each queued note's time down by an interval; those past it off.
    fn expire_notes(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) {
        for slot in 0..MAX_NOTES {
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return };
            if seq.note_count == 0 {
                return;
            }
            if seq.note_chan[slot] == 0xFF {
                continue;
            }
            let time = seq.note_time(slot).wrapping_sub(1);
            seq.set_note_time(slot, time);
            if (time as i32) >= 0 {
                continue;
            }
            let chan = std::mem::replace(&mut seq.note_chan[slot], 0xFF);
            let (num, physical) = (seq.note_num[slot], seq.chan_map[usize::from(chan)]);
            seq.note_count -= 1;
            self.active_notes[usize::from(physical)] = self.active_notes[usize::from(physical)].wrapping_sub(1);
            send(synth, opl, 0x80 | physical, num, 0);
        }
    }

    /// `__get_event` on: the sequence's events up to the next interval count (which it keeps), each by its status.
    /// False where the sequence stopped playing (its end).
    fn events(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) -> bool {
        loop {
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return false };
            let at = usize::from(seq.evnt_ptr.unwrap_or(0));
            let byte = |i: usize| seq.data.get(at + i).copied().unwrap_or(0);
            let status = byte(0);
            if status < 0x80 {
                seq.evnt_ptr = Some((at + 1) as u16);
                seq.interval_cnt = i16::from(status);
                return true;
            }
            let (d1, d2) = (byte(1), byte(2));
            let chan = usize::from(status & 0x0F);
            let size = match status & 0xF0 {
                0xF0 if chan == 0x0F => self.meta(synth, opl, index),
                0xF0 => self.sysex(index),
                0xE0 => {
                    seq.chan_pitch_l[chan] = d1;
                    seq.chan_pitch_h[chan] = d2;
                    self.global_pitch_l[chan] = d1;
                    self.global_pitch_h[chan] = d2;
                    self.send_event(synth, opl, index, status, d1, d2);
                    3
                }
                0xD0 => {
                    self.send_event(synth, opl, index, status, d1, d2);
                    2
                }
                0xC0 => {
                    seq.chan_program[chan] = d1;
                    self.global_program[chan] = d1;
                    self.send_event(synth, opl, index, status, d1, d2);
                    2
                }
                0xB0 => {
                    self.control(synth, opl, index, chan as u8, d1, d2);
                    3
                }
                0xA0 => {
                    self.send_event(synth, opl, index, status, d1, d2);
                    3
                }
                _ => self.note_on(synth, opl, index),
            };
            let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return false };
            seq.evnt_ptr = seq.evnt_ptr.map(|at| at.wrapping_add(size as u16));
            if seq.status != SEQ_PLAYING {
                return false;
            }
        }
    }

    /// `__send_event`: a channel's message sent on the channel the sequence maps it to, unless locked.
    fn send_event(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize, status: u8, d1: u8, d2: u8) {
        let chan = usize::from(status & 0x0F);
        if self.lock_status[chan] & 0x80 != 0 {
            return;
        }
        let physical = registered_ref(&self.sequence_state, &self.table, index).map_or(chan as u8, |s| s.chan_map[chan]);
        send(synth, opl, (status & 0xF0) | physical, d1, d2);
    }

    /// `XMIDI_note_on`: a note with its duration (a variable-length number of intervals) into the note queue (entry
    /// 0 overwritten where it is full), counted on its channel and sent; nothing on a locked channel. The event's size.
    fn note_on(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) -> usize {
        let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return 3 };
        let at = usize::from(seq.evnt_ptr.unwrap_or(0));
        let byte = |i: usize| seq.data.get(at + i).copied().unwrap_or(0);
        let (chan, note, velocity) = (byte(0) & 0x0F, byte(1), byte(2));
        let (duration, end) = vln(&seq.data, at + 3);
        let size = end - at;
        if self.lock_status[usize::from(chan)] & 0x80 != 0 {
            return size;
        }
        let slot = match seq.note_chan.iter().position(|&c| c == 0xFF) {
            Some(slot) => {
                seq.note_count += 1;
                slot
            }
            None => 0,
        };
        seq.note_chan[slot] = chan;
        seq.note_num[slot] = note;
        seq.set_note_time(slot, duration.wrapping_sub(1));
        let physical = seq.chan_map[usize::from(chan)];
        self.active_notes[usize::from(physical)] = self.active_notes[usize::from(physical)].wrapping_add(1);
        send(synth, opl, 0x90 | physical, note, velocity);
        size
    }

    /// `XMIDI_meta`: a meta-event: the end of the sequence (what it owns let go, done, released where that waits),
    /// a time signature, a tempo; others skipped. The event's size.
    fn meta(&mut self, synth: &mut Synth, opl: &mut Vec<(u16, u8)>, index: usize) -> usize {
        let Some(seq) = registered(&self.sequence_state, &mut self.table, index) else { return 2 };
        let at = usize::from(seq.evnt_ptr.unwrap_or(0));
        let kind = seq.data.get(at + 1).copied().unwrap_or(0);
        let (len, data_at) = vln(&seq.data, at + 2);
        let size = (data_at - at) + len as usize;
        let byte = |i: usize| seq.data.get(data_at + i).copied().unwrap_or(0);
        match kind {
            0x2F => {
                self.reset_sequence(synth, opl, index);
                if let Some(seq) = registered(&self.sequence_state, &mut self.table, index) {
                    seq.status = SEQ_DONE;
                    if seq.post_release != 0 {
                        let handle = self.current_handle;
                        self.release(handle);
                    }
                }
            }
            0x58 => {
                let (numerator, denominator) = (byte(0), byte(1));
                seq.time_numerator = u16::from(numerator);
                let fraction = if denominator < 2 {
                    QUANT_TIME_16 >> (2 - u32::from(denominator))
                } else {
                    QUANT_TIME_16.wrapping_mul(1 << (u32::from(denominator) - 2))
                };
                seq.time_fraction = fraction;
                seq.beat_fraction = 0u32.wrapping_sub(fraction);
                seq.beat_count = 0;
                seq.measure_count = seq.measure_count.wrapping_add(1);
            }
            0x51 => {
                let tempo = u32::from(byte(0)) << 16 | u32::from(byte(1)) << 8 | u32::from(byte(2));
                seq.time_per_beat = tempo << 4;
            }
            _ => {}
        }
        size
    }

    /// `XMIDI_sysex`: a System Exclusive message, skipped (the OPL3 takes none). The event's size.
    fn sysex(&mut self, index: usize) -> usize {
        let Some(seq) = registered_ref(&self.sequence_state, &self.table, index) else { return 1 };
        let at = usize::from(seq.evnt_ptr.unwrap_or(0));
        let (len, data_at) = vln(&seq.data, at + 1);
        (data_at - at) + len as usize
    }
}

/// The beat's test: `fraction` past `per_beat`, the high words compared signed, then the low words signed.
fn beyond(fraction: u32, per_beat: u32) -> bool {
    let (fh, fl) = ((fraction >> 16) as i16, fraction as u16 as i16);
    let (ph, pl) = ((per_beat >> 16) as i16, per_beat as u16 as i16);
    fh > ph || (fh == ph && fl >= pl)
}

/// A gradient's accumulator 83 (QUANT_TIME / 100) on, then the period off for each step while the rest stays
/// non-negative: the accumulator and the steps.
fn gradient(accum: u32, period: u32) -> (u32, u16) {
    let mut accum = accum.wrapping_add(QUANT_TIME / 100);
    let mut steps = 0u16;
    let mut rest = accum;
    loop {
        rest = rest.wrapping_sub(period);
        if (rest as i32) < 0 {
            break;
        }
        steps = steps.wrapping_add(1);
        accum = rest;
    }
    (accum, steps)
}

/// A percentage `change` toward `target`, not past it.
fn step_toward(value: u16, target: u16, change: u16, rising: bool) -> u16 {
    if rising {
        let v = value.wrapping_add(change);
        if (v as i16) <= (target as i16) { v } else { target }
    } else {
        let v = value.wrapping_sub(change);
        if (v as i16) >= (target as i16) { v } else { target }
    }
}
