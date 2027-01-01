//! The synthesizer: `YAMAHA.INC` built for the Sound Blaster Pro 2 (`SBPRO2`, `YMF262`: the OPL3's 18 voices, 6 of them
//! 4-operator, 20 virtual slots), from AIL V2.14's source. It emulates a MIDI synthesizer on the OPL3: channels'
//! controllers, the timbre cache, notes on slots and slots on voices, and the registers' writes. Its arithmetic and
//! its slips are the source's; where a slip only changes the sound (the game going on the same), it is kept as the
//! sound is, and says so (Rrecreate D163).

use serde::{Deserialize, Serialize};

/// MIDI channels; the slots (virtual voices), the OPL3's voices and its 4-operator ones; the timbre cache's most entries.
pub const NUM_CHANS: usize = 16;
pub const NUM_SLOTS: usize = 20;
pub const NUM_VOICES: usize = 18;
const NUM_4OP_VOICES: usize = 6;
pub const MAX_TIMBS: usize = 192;
/// The timbre cache's size the driver asks for (DEF_TC_SIZE).
pub const DEF_TC_SIZE: u16 = 3584;

/// `S_status`: a slot free, its key on, its key off.
pub const FREE: u8 = 0;
pub const KEYON: u8 = 1;
/// `S_type`: a .BNK timbre's, a TVFX effect's, an OPL3 4-operator timbre's.
const BNK_INST: u8 = 0;
const TV_EFFECT: u8 = 2;
const OPL3_INST: u8 = 3;

/// `S_update`'s bits: which of a slot's registers to write again.
const U_ALL_REGS: u8 = 0xF9;
pub const U_AVEKM: u8 = 0x80;
pub const U_KSLTL: u8 = 0x40;
const U_ADSR: u8 = 0x20;
const U_WS: u8 = 0x10;
pub const U_FBC: u8 = 0x08;
pub const U_FREQ: u8 = 0x01;

/// The MIDI controllers the synthesizer knows (AIL.INC).
pub const MODULATION: u8 = 1;
pub const PART_VOLUME: u8 = 7;
pub const PANPOT: u8 = 10;
pub const EXPRESSION: u8 = 11;
pub const SUSTAIN: u8 = 64;
pub const VOICE_PROTECT: u8 = 112;
pub const TIMBRE_PROTECT: u8 = 113;
pub const PATCH_BANK_SEL: u8 = 114;
pub const RESET_ALL_CTRLS: u8 = 121;
pub const ALL_NOTES_OFF: u8 = 123;

/// The default pitch wheel's (`DEF_PITCH_L`, `DEF_PITCH_H`: 4000h, the middle), the wheel's range (12 semitones).
pub const DEF_PITCH_L: u8 = 0x00;
pub const DEF_PITCH_H: u8 = 0x40;
const DEF_PITCH_RANGE: i32 = 12;
/// The panpot's thresholds on the OPL3 (right only at or below, left only from).
const R_PAN_THRESH: u8 = 27;
const L_PAN_THRESH: u8 = 100;
/// The Sound Blaster Pro 2's channel masks for the C0h registers.
const LEFT_MASK: u8 = 0xDF;
const RIGHT_MASK: u8 = 0xEF;

/// The driver file's tables (SBP2FM.ADV, offsets as its build lays them out).
const FREQ_TABLE: usize = 0x10D;
const NOTE_OCTAVE: usize = 0x28D;
const NOTE_HALFTONE: usize = 0x2ED;
const ARRAY0_INIT: usize = 0x34D;
const ARRAY1_INIT: usize = 0x442;
const INIT_LEN: usize = 0xF5;
const VEL_GRAPH: usize = 0x537;
const OP_0: usize = 0x547;
const OP_1: usize = 0x559;
const OP_INDEX: usize = 0x56B;
const OP_ARRAY: usize = 0x58F;
const VOICE_NUM: usize = 0x5B3;
const VOICE_ARRAY: usize = 0x5C5;
const OP4_BASE: usize = 0x5D7;
const ALT_VOICE: usize = 0x5E9;
const ALT_OP_0: usize = 0x5FB;
const ALT_OP_1: usize = 0x60D;
const CONN_SEL: usize = 0x61F;
const OP4_VOICE: usize = 0x631;
const CARRIER_01: usize = 0x637;
const CARRIER_23: usize = 0x63B;
/// The driver file's tables after them (the controllers': `xmidi`'s).
const TABLES_END: usize = 0x63F;

/// A timbre's sizes: a .BNK one's and an OPL3 4-operator one's.
const BNK_SIZE: u16 = 14;
const OPL3BNK_SIZE: u16 = 25;

/// The rhythm key timbres' entries (`RBS_timbres`).
pub(super) const RBS_LEN: usize = 128;

/// The driver file's bytes from `FREQ_TABLE` to `TABLES_END`, read once.
fn tables() -> &'static [u8] {
    static TABLES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| super::driver_bytes(FREQ_TABLE, TABLES_END - FREQ_TABLE))
}

/// A byte of the driver's tables at `offset` (an offset in its file).
fn table(offset: usize, index: usize) -> u8 {
    tables().get(offset - FREQ_TABLE + index).copied().unwrap_or(0)
}

/// A word of `freq_table`.
fn freq(byte_index: usize) -> u16 {
    u16::from_le_bytes([table(FREQ_TABLE, byte_index), table(FREQ_TABLE, byte_index + 1)])
}

/// The synthesizer's state (the source's names).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Synth {
    /// The channels' MIDI state: volume, panpot, pitch wheel (LSB, MSB), expression, modulation, sustain, voice
    /// protection, timbre cache index (FFh none), bank, program (FFh none), voices assigned.
    pub midi_vol: [u8; NUM_CHANS],
    pub midi_pan: [u8; NUM_CHANS],
    pub midi_pitch_l: [u8; NUM_CHANS],
    pub midi_pitch_h: [u8; NUM_CHANS],
    pub midi_express: [u8; NUM_CHANS],
    pub midi_mod: [u8; NUM_CHANS],
    pub midi_sus: [u8; NUM_CHANS],
    pub midi_vprot: [u8; NUM_CHANS],
    pub midi_timbre: [u8; NUM_CHANS],
    pub midi_bank: [u8; NUM_CHANS],
    pub midi_program: [u8; NUM_CHANS],
    pub midi_voices: [u8; NUM_CHANS],
    /// The timbre cache: its bytes (the game's memory it was given), its end; each entry's last note event, offset,
    /// bank, number and attributes (bit 7 in use, 6 protected).
    pub cache: Vec<u8>,
    pub cache_size: u16,
    pub cache_end: u16,
    pub timb_hist_l: Vec<u16>,
    pub timb_hist_h: Vec<u16>,
    pub timb_offsets: Vec<u16>,
    pub timb_bank: Vec<u8>,
    pub timb_num: Vec<u8>,
    pub timb_attribs: Vec<u8>,
    /// The slots: their timbre's offset in the cache, duration, status, type, voice (FFh none), channel, note, key,
    /// transposition, velocity, sustain, update flags, KON-BLOCK-FNUM(H) shadow, KON/BLOCK, the FBC and operators'
    /// register values and scaling flags, priority and adjusted priority.
    pub s_timbre_off: [u16; NUM_SLOTS],
    pub s_duration: [u16; NUM_SLOTS],
    pub s_status: [u8; NUM_SLOTS],
    pub s_type: [u8; NUM_SLOTS],
    pub s_voice: [u8; NUM_SLOTS],
    pub s_channel: [u8; NUM_SLOTS],
    pub s_note: [u8; NUM_SLOTS],
    pub s_keynum: [u8; NUM_SLOTS],
    pub s_transpose: [u8; NUM_SLOTS],
    pub s_velocity: [u8; NUM_SLOTS],
    pub s_sustain: [u8; NUM_SLOTS],
    pub s_update: [u8; NUM_SLOTS],
    pub s_kbf_shadow: [u8; NUM_SLOTS],
    pub s_block: [u8; NUM_SLOTS],
    pub s_fbc: [u8; NUM_SLOTS],
    pub s_ksltl_0: [u8; NUM_SLOTS],
    pub s_ksltl_1: [u8; NUM_SLOTS],
    pub s_ksltl_2: [u8; NUM_SLOTS],
    pub s_ksltl_3: [u8; NUM_SLOTS],
    pub s_avekm_0: [u8; NUM_SLOTS],
    pub s_avekm_1: [u8; NUM_SLOTS],
    pub s_avekm_2: [u8; NUM_SLOTS],
    pub s_avekm_3: [u8; NUM_SLOTS],
    pub s_ad_0: [u8; NUM_SLOTS],
    pub s_ad_1: [u8; NUM_SLOTS],
    pub s_ad_2: [u8; NUM_SLOTS],
    pub s_ad_3: [u8; NUM_SLOTS],
    pub s_sr_0: [u8; NUM_SLOTS],
    pub s_sr_1: [u8; NUM_SLOTS],
    pub s_sr_2: [u8; NUM_SLOTS],
    pub s_sr_3: [u8; NUM_SLOTS],
    pub s_scale_01: [u8; NUM_SLOTS],
    pub s_scale_23: [u8; NUM_SLOTS],
    pub s_ws_val: [u16; NUM_SLOTS],
    pub s_ws_val_2: [u16; NUM_SLOTS],
    pub s_m0_val: [u16; NUM_SLOTS],
    pub s_m1_val: [u16; NUM_SLOTS],
    pub s_m2_val: [u16; NUM_SLOTS],
    pub s_m3_val: [u16; NUM_SLOTS],
    pub s_v0_val: [u16; NUM_SLOTS],
    pub s_v1_val: [u16; NUM_SLOTS],
    pub s_v2_val: [u16; NUM_SLOTS],
    pub s_v3_val: [u16; NUM_SLOTS],
    pub s_fb_val: [u16; NUM_SLOTS],
    pub s_p_val: [u16; NUM_SLOTS],
    pub s_f_val: [u16; NUM_SLOTS],
    pub s_v_priority: [u16; NUM_SLOTS],
    /// The voices' channels (FFh none).
    pub v_channel: [u8; NUM_VOICES],
    /// The rhythm key timbres (`RBS_timbres`: the cache index of bank 127's timbre for each key; FFh not looked up).
    pub rbs_timbres: Vec<u8>,
    /// The LRU's note events, the DDAs' accumulators, the volume update flag, the voices' rovers, the OPL3's
    /// connection select copy.
    pub note_event: u32,
    pub tv_accum: u16,
    pub pri_accum: u16,
    pub vol_update: u8,
    pub rover_2op: u16,
    pub rover_4op: u16,
    pub conn_shadow: u8,
    /// `update_priority`'s locals, kept from a call to the next as the stack kept them (high and low priority slots).
    #[serde(default)]
    pub high_p: u16,
    #[serde(default)]
    pub low_p: u16,
    #[serde(default)]
    pub low_4_p: Option<u16>,
    /// The messages the writes of the pass were made of, in order, for a synthesizer in its place (Rrecreate D321).
    #[serde(skip)] // not fed: what was sent in the pass, as the driver's `opl`
    pub notes: Vec<[u8; 3]>,
}

impl Default for Synth {
    fn default() -> Synth {
        Synth {
            midi_vol: [0; NUM_CHANS],
            midi_pan: [0; NUM_CHANS],
            midi_pitch_l: [0; NUM_CHANS],
            midi_pitch_h: [0; NUM_CHANS],
            midi_express: [0; NUM_CHANS],
            midi_mod: [0; NUM_CHANS],
            midi_sus: [0; NUM_CHANS],
            midi_vprot: [0; NUM_CHANS],
            midi_timbre: [0xFF; NUM_CHANS],
            midi_bank: [0; NUM_CHANS],
            midi_program: [0xFF; NUM_CHANS],
            midi_voices: [0; NUM_CHANS],
            cache: Vec::new(),
            cache_size: 0,
            cache_end: 0,
            timb_hist_l: vec![0; MAX_TIMBS],
            timb_hist_h: vec![0; MAX_TIMBS],
            timb_offsets: vec![0; MAX_TIMBS],
            timb_bank: vec![0; MAX_TIMBS],
            timb_num: vec![0; MAX_TIMBS],
            timb_attribs: vec![0; MAX_TIMBS],
            s_timbre_off: [0; NUM_SLOTS],
            s_duration: [0; NUM_SLOTS],
            s_status: [FREE; NUM_SLOTS],
            s_type: [0; NUM_SLOTS],
            s_voice: [0; NUM_SLOTS],
            s_channel: [0; NUM_SLOTS],
            s_note: [0; NUM_SLOTS],
            s_keynum: [0; NUM_SLOTS],
            s_transpose: [0; NUM_SLOTS],
            s_velocity: [0; NUM_SLOTS],
            s_sustain: [0; NUM_SLOTS],
            s_update: [0; NUM_SLOTS],
            s_kbf_shadow: [0; NUM_SLOTS],
            s_block: [0; NUM_SLOTS],
            s_fbc: [0; NUM_SLOTS],
            s_ksltl_0: [0; NUM_SLOTS],
            s_ksltl_1: [0; NUM_SLOTS],
            s_ksltl_2: [0; NUM_SLOTS],
            s_ksltl_3: [0; NUM_SLOTS],
            s_avekm_0: [0; NUM_SLOTS],
            s_avekm_1: [0; NUM_SLOTS],
            s_avekm_2: [0; NUM_SLOTS],
            s_avekm_3: [0; NUM_SLOTS],
            s_ad_0: [0; NUM_SLOTS],
            s_ad_1: [0; NUM_SLOTS],
            s_ad_2: [0; NUM_SLOTS],
            s_ad_3: [0; NUM_SLOTS],
            s_sr_0: [0; NUM_SLOTS],
            s_sr_1: [0; NUM_SLOTS],
            s_sr_2: [0; NUM_SLOTS],
            s_sr_3: [0; NUM_SLOTS],
            s_scale_01: [0; NUM_SLOTS],
            s_scale_23: [0; NUM_SLOTS],
            s_ws_val: [0; NUM_SLOTS],
            s_ws_val_2: [0; NUM_SLOTS],
            s_m0_val: [0; NUM_SLOTS],
            s_m1_val: [0; NUM_SLOTS],
            s_m2_val: [0; NUM_SLOTS],
            s_m3_val: [0; NUM_SLOTS],
            s_v0_val: [0; NUM_SLOTS],
            s_v1_val: [0; NUM_SLOTS],
            s_v2_val: [0; NUM_SLOTS],
            s_v3_val: [0; NUM_SLOTS],
            s_fb_val: [0; NUM_SLOTS],
            s_p_val: [0; NUM_SLOTS],
            s_f_val: [0; NUM_SLOTS],
            s_v_priority: [0; NUM_SLOTS],
            v_channel: [0xFF; NUM_VOICES],
            rbs_timbres: vec![0; RBS_LEN],
            note_event: 0,
            tv_accum: 0,
            pri_accum: 0,
            vol_update: 0,
            rover_2op: 0xFFFF,
            rover_4op: 0xFFFF,
            conn_shadow: 0,
            high_p: 0,
            low_p: 0,
            low_4_p: None,
            notes: Vec::new(),
        }
    }
}

/// `update_reg`: register `register` written with `value`, as the OPL3 logs it: the timers' (bank 0's 2 to 4) are
/// the chip's own, not its sound.
pub(super) fn update_reg(opl: &mut Vec<(u16, u8)>, register: u16, value: u8) {
    if !(2..=4).contains(&register) {
        opl.push((register, value));
    }
}

/// `write_register`: an operator cell's register (its bank by `op_array`, its offset by `op_index`) plus `base`.
fn write_register(opl: &mut Vec<(u16, u8)>, operator: u8, base: u8, value: u8) {
    let op = usize::from(operator);
    let register = u16::from(table(OP_ARRAY, op)) << 8 | u16::from(table(OP_INDEX, op).wrapping_add(base));
    update_reg(opl, register, value);
}

/// `send_byte`: a voice's register (its bank by `voice_array`, its number by `voice_num`) plus `base`.
fn send_byte(opl: &mut Vec<(u16, u8)>, voice: u8, base: u8, value: u8) {
    let v = usize::from(voice);
    let register = u16::from(table(VOICE_ARRAY, v)) << 8 | u16::from(table(VOICE_NUM, v).wrapping_add(base));
    update_reg(opl, register, value);
}

/// A composite volume's step (`mul`, `shl ax,1`, `mov al,ah`, then `cmp al,1; sbb al,-1`): `a` times `b` over 128,
/// up one where it isn't 0.
fn scale(a: u8, b: u8) -> u8 {
    let al = ((u16::from(a) * u16::from(b)) << 1 >> 8) as u8;
    if al == 0 { 0 } else { al.wrapping_add(1) }
}

impl Synth {
    /// `reset_synth`: the OPL3's NEW bit set (105h), 18 2-operator voices (104h; `conn_shadow` 0), then bank 0's
    /// registers 1 to F5h and bank 1's from the driver's tables.
    pub fn reset(&mut self, opl: &mut Vec<(u16, u8)>) {
        update_reg(opl, 0x105, 1);
        update_reg(opl, 0x104, 0);
        self.conn_shadow = 0;
        let array0 = super::driver_bytes(ARRAY0_INIT, INIT_LEN);
        let array1 = super::driver_bytes(ARRAY1_INIT, INIT_LEN);
        for (bank, array) in [(0u16, array0), (0x100, array1)] {
            for (i, &value) in array.iter().enumerate() {
                update_reg(opl, bank + 1 + i as u16, value);
            }
        }
    }

    /// `init_synth`: no note events, no timbre in use, the channels without timbre, voices or program, the slots free,
    /// the voices without channel, the rhythm key timbres none, the accumulators 0, the rovers none.
    pub fn init(&mut self) {
        self.note_event = 0;
        self.timb_attribs = vec![0; MAX_TIMBS];
        self.midi_timbre = [0xFF; NUM_CHANS];
        self.midi_voices = [0; NUM_CHANS];
        self.midi_program = [0xFF; NUM_CHANS];
        self.midi_bank = [0; NUM_CHANS];
        self.s_status = [FREE; NUM_SLOTS];
        self.v_channel = [0xFF; NUM_VOICES];
        self.rbs_timbres = vec![0xFF; RBS_LEN];
        (self.tv_accum, self.pri_accum, self.vol_update) = (0, 0, 0);
        (self.rover_2op, self.rover_4op) = (0xFFFF, 0xFFFF);
    }

    /// `define_cache` (9Ah): the cache the game gives, `size` bytes, empty.
    pub fn define_cache(&mut self, size: u16) {
        self.cache = vec![0; usize::from(size)];
        self.cache_size = size;
        self.cache_end = 0;
    }

    /// A timbre's last note event (`timb_hist_l`, `timb_hist_h`).
    fn hist(&self, entry: usize) -> u32 {
        u32::from(self.timb_hist_h[entry]) << 16 | u32::from(self.timb_hist_l[entry])
    }

    fn set_hist(&mut self, entry: usize, event: u32) {
        (self.timb_hist_l[entry], self.timb_hist_h[entry]) = (event as u16, (event >> 16) as u16);
    }

    /// `index_timbre`: the cache's index of the timbre `bank`:`num` in use, FFh where it isn't cached.
    pub fn index_timbre(&self, bank: u8, num: u8) -> u8 {
        (0..MAX_TIMBS)
            .find(|&i| self.timb_attribs[i] & 0x80 != 0 && self.timb_bank[i] == bank && self.timb_num[i] == num)
            .map_or(0xFF, |i| i as u8)
    }

    /// `get_request` (9Bh): the first timbre a sequence's TIMB chunk lists that isn't cached (its number low, its bank
    /// high), FFFFh where all are or it has none.
    pub fn get_request(&self, data: &[u8], timb: Option<usize>) -> u16 {
        let Some(at) = timb else { return 0xFFFF };
        if data.get(at..at + 4) != Some(b"TIMB") {
            return 0xFFFF;
        }
        let word = |i: usize| u16::from_le_bytes([data.get(i).copied().unwrap_or(0), data.get(i + 1).copied().unwrap_or(0)]);
        let count = word(at + 8);
        let mut entry = at + 8;
        let mut left = count;
        loop {
            entry += 2;
            let request = word(entry);
            if self.index_timbre((request >> 8) as u8, request as u8) == 0xFF {
                return request;
            }
            left = left.wrapping_sub(1);
            if left == 0 {
                return 0xFFFF;
            }
        }
    }

    /// `install_timbre` (9Ch): timbre `bank`:`num` (its bytes, its size first) copied into the cache in the first
    /// free entry, the least recently used deleted until there is room and an entry; its time this note event; then
    /// the channels that asked for it given its index. A cached one is only given to the channels.
    pub fn install_timbre(&mut self, opl: &mut Vec<(u16, u8)>, bank: u8, num: u8, timbre: Option<&[u8]>) {
        let mut index = self.index_timbre(bank, num);
        if index == 0xFF {
            let Some(timbre) = timbre else { return };
            let size = u16::from_le_bytes([timbre.first().copied().unwrap_or(0), timbre.get(1).copied().unwrap_or(0)]);
            let (entry, offset) = loop {
                match (0..MAX_TIMBS).find(|&i| self.timb_attribs[i] & 0x80 == 0) {
                    Some(entry) if self.cache_end.wrapping_add(size) <= self.cache_size => {
                        break (entry, self.cache_end);
                    }
                    _ => {
                        if !self.delete_lru(opl) {
                            crate::unported("a timbre that no deletion makes room for (YAMAHA.INC install_timbre)");
                            return;
                        }
                    }
                }
            };
            self.cache_end = offset.wrapping_add(size);
            self.timb_num[entry] = num;
            self.timb_bank[entry] = bank;
            self.timb_attribs[entry] = 0x80;
            self.set_hist(entry, self.note_event);
            self.note_event = self.note_event.wrapping_add(1);
            self.timb_offsets[entry] = offset;
            let start = usize::from(offset);
            let n = usize::from(size).min(timbre.len()).min(self.cache.len().saturating_sub(start));
            self.cache[start..start + n].copy_from_slice(&timbre[..n]);
            index = entry as u8;
        }
        for chan in 0..NUM_CHANS {
            if self.midi_program[chan] == num && self.midi_bank[chan] == bank {
                self.midi_timbre[chan] = index;
            }
        }
    }

    /// `delete_LRU`: the least recently used unprotected timbre taken out of the cache (the timbres after it moved
    /// down), its references none, the slots on it released. False where none could be.
    fn delete_lru(&mut self, opl: &mut Vec<(u16, u8)>) -> bool {
        let mut found: Option<usize> = None;
        let mut oldest = 0xFFFF_FFFFu32;
        for i in 0..MAX_TIMBS {
            if self.timb_attribs[i] & 0x80 == 0 || self.timb_attribs[i] & 0x40 != 0 {
                continue;
            }
            if self.hist(i) <= oldest {
                oldest = self.hist(i);
                found = Some(i);
            }
        }
        let Some(index) = found else { return false };
        let toff = self.timb_offsets[index];
        let start = usize::from(toff);
        let tsize = u16::from_le_bytes([self.cache[start], self.cache[start + 1]]);
        let next = start + usize::from(tsize);
        let end = usize::from(self.cache_end);
        if next <= end {
            self.cache.copy_within(next..end, start);
        }
        self.timb_attribs[index] = 0;
        self.cache_end = self.cache_end.wrapping_sub(tsize);
        for timbre in self.midi_timbre.iter_mut() {
            if *timbre != 0xFF && usize::from(*timbre) == index {
                *timbre = 0xFF;
            }
        }
        for timbre in self.rbs_timbres.iter_mut() {
            if usize::from(*timbre) == index {
                *timbre = 0xFF;
            }
        }
        for i in 0..MAX_TIMBS {
            if self.timb_attribs[i] & 0x80 != 0 && self.timb_offsets[i] > toff {
                self.timb_offsets[i] -= tsize;
            }
        }
        for slot in 0..NUM_SLOTS {
            if self.s_status[slot] == FREE || self.s_timbre_off[slot] < toff {
                continue;
            }
            if self.s_timbre_off[slot] == toff {
                self.release_voice(opl, slot);
                self.s_status[slot] = FREE;
            } else {
                self.s_timbre_off[slot] -= tsize;
            }
        }
        true
    }

    /// `send_MIDI_message`: a channel voice message. Note on (a velocity of 0 a note off) for channels 2 to 10 (MIN_TRUE_CHAN
    /// to MAX_REC_CHAN), note off on any; a pitch wheel, a controller, a program change, each flagging the slots of its
    /// channel for an update (`update_voice`).
    pub fn send_midi_message(&mut self, opl: &mut Vec<(u16, u8)>, status: u8, d1: u8, d2: u8) {
        self.notes.push([status, d1, d2]);
        let chan = usize::from(status & 0x0F);
        match status & 0xF0 {
            0x90 if (1..=9).contains(&chan) => {
                if d2 == 0 {
                    self.note_off(opl, chan as u8, d1);
                } else {
                    self.note_on(opl, chan as u8, d1, d2);
                }
            }
            0x80 => self.note_off(opl, chan as u8, d1),
            0xE0 => {
                self.midi_pitch_l[chan] = d1;
                self.midi_pitch_h[chan] = d2;
                self.flag_updates(opl, chan, U_FREQ);
            }
            0xC0 => {
                self.midi_program[chan] = d1;
                self.midi_timbre[chan] = self.index_timbre(self.midi_bank[chan], d1);
            }
            0xB0 => match d1 {
                PATCH_BANK_SEL => self.midi_bank[chan] = d2,
                VOICE_PROTECT => self.midi_vprot[chan] = d2,
                TIMBRE_PROTECT => {
                    let timbre = self.midi_timbre[chan];
                    if timbre != 0xFF {
                        let attribs = &mut self.timb_attribs[usize::from(timbre)];
                        *attribs = (*attribs & 0xBF) | if (d2 as i8) >= 64 { 0x40 } else { 0 };
                    }
                }
                MODULATION => {
                    self.midi_mod[chan] = d2;
                    self.flag_updates(opl, chan, U_AVEKM);
                }
                PART_VOLUME => {
                    self.midi_vol[chan] = d2;
                    self.flag_updates(opl, chan, U_KSLTL);
                }
                EXPRESSION => {
                    self.midi_express[chan] = d2;
                    self.flag_updates(opl, chan, U_KSLTL);
                }
                PANPOT => {
                    self.midi_pan[chan] = d2;
                    self.flag_updates(opl, chan, U_FBC);
                }
                SUSTAIN => {
                    self.midi_sus[chan] = d2;
                    if (d2 as i8) < 64 {
                        self.release_sustain(opl, chan as u8);
                    }
                }
                RESET_ALL_CTRLS => {
                    self.midi_sus[chan] = 0;
                    self.release_sustain(opl, chan as u8);
                    self.midi_mod[chan] = 0;
                    self.midi_express[chan] = 127;
                    self.midi_pitch_l[chan] = DEF_PITCH_L;
                    self.midi_pitch_h[chan] = DEF_PITCH_H;
                    self.flag_updates(opl, chan, U_AVEKM | U_KSLTL | U_FREQ);
                }
                ALL_NOTES_OFF => {
                    // changes nothing: each slot's note off by its transposed note (S_note), as the source passes
                    // it, not the key it was turned on by; a transposed note stays on, which only the sound shows.
                    for slot in 0..NUM_SLOTS {
                        if self.s_status[slot] == KEYON && usize::from(self.s_channel[slot]) == chan {
                            self.note_off(opl, chan as u8, self.s_note[slot]);
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// `__flag_updates`: each slot of `chan` not free flagged and updated (`update_voice`).
    fn flag_updates(&mut self, opl: &mut Vec<(u16, u8)>, chan: usize, flags: u8) {
        for slot in 0..NUM_SLOTS {
            if self.s_status[slot] == FREE || usize::from(self.s_channel[slot]) != chan {
                continue;
            }
            self.s_update[slot] |= flags;
            self.update_voice(opl, slot);
        }
    }

    /// `release_sustain`: the sustained slots of `chan` off.
    fn release_sustain(&mut self, opl: &mut Vec<(u16, u8)>, chan: u8) {
        for slot in 0..NUM_SLOTS {
            if self.s_status[slot] == FREE || self.s_channel[slot] != chan || self.s_sustain[slot] == 0 {
                continue;
            }
            // changes nothing: off by the slot's transposed note (S_note), as the source passes it, so a
            // transposed sustained note stays on: only the sound shows it.
            self.note_off(opl, chan, self.s_note[slot]);
        }
    }

    /// `note_off`: each slot on with key `note` on `chan`: sustained where the channel's sustain is down, else its
    /// voice released and the slot freed (a TVFX slot's duration its last interval).
    fn note_off(&mut self, opl: &mut Vec<(u16, u8)>, chan: u8, note: u8) {
        for slot in 0..NUM_SLOTS {
            if self.s_status[slot] != KEYON || self.s_keynum[slot] != note || self.s_channel[slot] != chan {
                continue;
            }
            if (self.midi_sus[usize::from(chan)] as i8) >= 64 {
                self.s_sustain[slot] = 1;
            } else if self.s_type[slot] == OPL3_INST || self.s_type[slot] == BNK_INST {
                self.release_voice(opl, slot);
                self.s_status[slot] = FREE;
            } else {
                self.s_duration[slot] = 1;
            }
        }
    }

    /// `note_on`: the channel's timbre (channel 10's by its key, bank 127's, cached per key), its time this note
    /// event; the first free slot set up for the note (channel 10's note its timbre's transposition), its velocity by
    /// `vel_graph`, its timbre's phase by its size (BNK, OPL3; another, TVFX, none here), then a voice for it.
    fn note_on(&mut self, opl: &mut Vec<(u16, u8)>, chan: u8, note: u8, velocity: u8) {
        let mut timbre = self.midi_timbre[usize::from(chan)];
        if chan == 9 {
            timbre = self.rbs_timbres[usize::from(note & 0x7F)];
            if timbre == 0xFF {
                timbre = self.index_timbre(127, note);
                self.rbs_timbres[usize::from(note & 0x7F)] = timbre;
            }
        }
        if timbre == 0xFF {
            return;
        }
        let entry = usize::from(timbre);
        let offset = self.timb_offsets[entry];
        self.note_event = self.note_event.wrapping_add(1);
        self.set_hist(entry, self.note_event);
        let Some(slot) = (0..NUM_SLOTS).find(|&s| self.s_status[s] == FREE) else { return };
        let at = usize::from(offset);
        let byte = |i: usize| self.cache.get(at + i).copied().unwrap_or(0);
        let transpose = byte(2);
        self.s_channel[slot] = chan;
        self.s_keynum[slot] = note;
        (self.s_note[slot], self.s_transpose[slot]) = if chan == 9 { (transpose, 0) } else { (note, transpose) };
        self.s_velocity[slot] = table(VEL_GRAPH, usize::from(velocity >> 3));
        self.s_timbre_off[slot] = offset;
        self.s_status[slot] = KEYON;
        self.s_sustain[slot] = 0;
        let size = u16::from_le_bytes([byte(0), byte(1)]);
        match size {
            OPL3BNK_SIZE => self.opl_phase(slot),
            BNK_SIZE => self.bnk_phase(slot),
            _ => {
                crate::unported("a TVFX timbre's note (YAMAHA.INC note_on: TV_phase isn't built in SBP2FM)");
                return;
            }
        }
        self.s_voice[slot] = 0xFF;
        self.assign_voice(opl, slot);
    }

    /// The slot's timbre's byte `i`.
    fn timbre_byte(&self, slot: usize, i: usize) -> u8 {
        self.cache.get(usize::from(self.s_timbre_off[slot]) + i).copied().unwrap_or(0)
    }

    /// `BNK_phase`: a .BNK timbre's parameters into the slot: KON, no block; its feedback and connection, levels,
    /// multipliers and flags, envelopes and wave selects; priority 32767; every register to write.
    fn bnk_phase(&mut self, slot: usize) {
        let b = |i: usize| self.timbre_byte(slot, i);
        let (mod_avekm, mod_ksltl, mod_ad, mod_sr, mod_ws, fb_c) = (b(3), b(4), b(5), b(6), b(7), b(8));
        let (car_avekm, car_ksltl, car_ad, car_sr, car_ws) = (b(9), b(10), b(11), b(12), b(13));
        self.s_block[slot] = 0x20;
        self.s_type[slot] = BNK_INST;
        self.s_duration[slot] = 0xFFFF;
        self.s_p_val[slot] = 32767;
        self.s_fbc[slot] = fb_c & 1;
        self.s_fb_val[slot] = u16::from(fb_c) << 12;
        self.s_ksltl_0[slot] = mod_ksltl & 0xC0;
        self.s_v0_val[slot] = u16::from(!mod_ksltl & 0x3F) << 10;
        self.s_ksltl_1[slot] = car_ksltl & 0xC0;
        self.s_v1_val[slot] = u16::from(!car_ksltl & 0x3F) << 10;
        self.s_avekm_0[slot] = mod_avekm & 0xF0;
        self.s_m0_val[slot] = u16::from(mod_avekm) << 12;
        self.s_avekm_1[slot] = car_avekm & 0xF0;
        self.s_m1_val[slot] = u16::from(car_avekm) << 12;
        self.s_ad_0[slot] = mod_ad;
        self.s_sr_0[slot] = mod_sr;
        self.s_ad_1[slot] = car_ad;
        self.s_sr_1[slot] = car_sr;
        self.s_ws_val[slot] = u16::from(car_ws) | u16::from(mod_ws) << 8;
        self.s_scale_01[slot] = self.s_fbc[slot] | 2;
        self.s_update[slot] = U_ALL_REGS;
    }

    /// `OPL_phase`: an OPL3 4-operator timbre: its first pair as a .BNK's, then its second connection bit into the
    /// FBC, the additive operators' scaling by the algorithm, and the second pair's levels, multipliers, envelopes and
    /// wave selects.
    fn opl_phase(&mut self, slot: usize) {
        self.bnk_phase(slot);
        let b = |i: usize| self.timbre_byte(slot, i);
        let fb_c = b(8);
        let (o_mod_avekm, o_mod_ksltl, o_mod_ad, o_mod_sr, o_mod_ws) = (b(14), b(15), b(16), b(17), b(18));
        let (o_car_avekm, o_car_ksltl, o_car_ad, o_car_sr, o_car_ws) = (b(20), b(21), b(22), b(23), b(24));
        self.s_type[slot] = OPL3_INST;
        self.s_fbc[slot] |= (fb_c & 0x80) >> 6;
        let algorithm = usize::from(self.s_fbc[slot] & 3);
        self.s_scale_01[slot] = table(CARRIER_01, algorithm);
        self.s_scale_23[slot] = table(CARRIER_23, algorithm);
        self.s_ksltl_2[slot] = o_mod_ksltl & 0xC0;
        self.s_v2_val[slot] = u16::from(!o_mod_ksltl & 0x3F) << 10;
        self.s_ksltl_3[slot] = o_car_ksltl & 0xC0;
        self.s_v3_val[slot] = u16::from(!o_car_ksltl & 0x3F) << 10;
        self.s_avekm_2[slot] = o_mod_avekm & 0xF0;
        self.s_m2_val[slot] = u16::from(o_mod_avekm) << 12;
        self.s_avekm_3[slot] = o_car_avekm & 0xF0;
        self.s_m3_val[slot] = u16::from(o_car_avekm) << 12;
        self.s_ad_2[slot] = o_mod_ad;
        self.s_sr_2[slot] = o_mod_sr;
        self.s_ad_3[slot] = o_car_ad;
        self.s_sr_3[slot] = o_car_sr;
        self.s_ws_val_2[slot] = u16::from(o_car_ws) | u16::from(o_mod_ws) << 8;
    }

    /// `assign_voice`: the next free voice after the rover's (a 2-operator voice; an eligible pair for a 4-operator
    /// timbre), the rover kept there; every register written. None free: by priority (`update_priority`).
    fn assign_voice(&mut self, opl: &mut Vec<(u16, u8)>, slot: usize) {
        let chan = self.s_channel[slot];
        if self.s_type[slot] == OPL3_INST {
            for _ in 0..NUM_4OP_VOICES {
                let mut rover = self.rover_4op.wrapping_add(1);
                if rover == NUM_4OP_VOICES as u16 {
                    rover = 0;
                }
                self.rover_4op = rover;
                let voice = table(OP4_VOICE, usize::from(rover));
                let v = usize::from(voice);
                if self.v_channel[v] != 0xFF || self.v_channel[v + 3] != 0xFF {
                    continue;
                }
                self.s_voice[slot] = voice;
                self.midi_voices[usize::from(chan)] = self.midi_voices[usize::from(chan)].wrapping_add(1);
                self.v_channel[v] = chan;
                self.v_channel[v + 3] = chan;
                self.s_update[slot] = U_ALL_REGS;
                self.update_voice(opl, slot);
                return;
            }
        } else {
            for _ in 0..NUM_VOICES {
                let mut rover = self.rover_2op.wrapping_add(1);
                if rover == NUM_VOICES as u16 {
                    rover = 0;
                }
                self.rover_2op = rover;
                let v = usize::from(rover);
                if self.v_channel[v] != 0xFF {
                    continue;
                }
                self.s_voice[slot] = rover as u8;
                self.midi_voices[usize::from(chan)] = self.midi_voices[usize::from(chan)].wrapping_add(1);
                self.v_channel[v] = chan;
                self.s_update[slot] = U_ALL_REGS;
                self.update_voice(opl, slot);
                return;
            }
        }
        self.update_priority(opl);
    }

    /// `release_voice`: the slot's voice keyed off (KON 0, its frequency written), the channel's count down, the voice
    /// (both halves of a 4-operator one) free; a BNK's or OPL3's slot freed.
    fn release_voice(&mut self, opl: &mut Vec<(u16, u8)>, slot: usize) {
        if self.s_voice[slot] == 0xFF {
            return;
        }
        self.s_block[slot] &= 0xDF;
        self.s_update[slot] |= U_FREQ;
        self.update_voice(opl, slot);
        let chan = usize::from(self.s_channel[slot]);
        self.midi_voices[chan] = self.midi_voices[chan].wrapping_sub(1);
        let voice = usize::from(self.s_voice[slot]);
        if self.s_type[slot] == OPL3_INST {
            self.v_channel[voice + 3] = 0xFF;
        }
        self.v_channel[voice] = 0xFF;
        self.s_voice[slot] = 0xFF;
        if self.s_type[slot] == OPL3_INST || self.s_type[slot] == BNK_INST {
            self.s_status[slot] = FREE;
        }
    }

    /// `update_priority`: each sounding slot's priority (its own, or the most under voice protection) less its
    /// channel's voices; while the highest without a voice outranks the lowest with one, that one's voice given to it
    /// (a 4-operator slot's from the lowest on a 4-operator voice, freeing the 2-operator voice that shares it).
    fn update_priority(&mut self, opl: &mut Vec<(u16, u8)>) {
        let mut slot_cnt = 0u16;
        for slot in 0..NUM_SLOTS {
            if self.s_status[slot] == FREE {
                continue;
            }
            slot_cnt += 1;
            let chan = usize::from(self.s_channel[slot] & 0x0F);
            let base = if (self.midi_vprot[chan] as i8) >= 64 { 0xFFFF } else { self.s_p_val[slot] };
            self.s_v_priority[slot] = base.saturating_sub(u16::from(self.midi_voices[chan]));
        }
        loop {
            let (mut high, mut low, mut low_4) = (0u16, 0xFFFFu16, 0xFFFFu16);
            for slot in 0..NUM_SLOTS {
                if self.s_status[slot] == FREE {
                    continue;
                }
                let priority = self.s_v_priority[slot];
                let voice = self.s_voice[slot];
                if voice == 0xFF {
                    if priority >= high {
                        high = priority;
                        self.high_p = slot as u16;
                    }
                    continue;
                }
                if table(OP4_BASE, usize::from(voice)) != 0 && priority <= low_4 {
                    low_4 = priority;
                    self.low_4_p = Some(slot as u16);
                }
                if priority <= low {
                    low = priority;
                    self.low_p = slot as u16;
                }
            }
            if high < low || high == 0 {
                return;
            }
            let high_slot = usize::from(self.high_p);
            let mut rob = usize::from(self.low_p);
            if self.s_type[high_slot] == OPL3_INST {
                let Some(low_4_p) = self.low_4_p else {
                    crate::unported("a 4-operator note with no 4-operator voice to take (YAMAHA.INC update_priority)");
                    return;
                };
                rob = usize::from(low_4_p);
                if self.s_type[rob] != OPL3_INST {
                    // changes nothing: the voice sharing the 4-operator pair is looked up by the slot's number
                    // (alt_voice[si]), as the source does, not its voice's; another 2-operator voice may go, which
                    // only the sound shows.
                    let alt = table(ALT_VOICE, rob);
                    if let Some(other) = (0..NUM_SLOTS).find(|&s| self.s_status[s] != FREE && self.s_voice[s] == alt) {
                        self.release_voice(opl, other);
                    }
                }
            }
            let voice = self.s_voice[rob];
            self.release_voice(opl, rob);
            let chan = self.s_channel[high_slot];
            self.s_voice[high_slot] = voice;
            self.midi_voices[usize::from(chan)] = self.midi_voices[usize::from(chan)].wrapping_add(1);
            self.v_channel[usize::from(voice)] = chan;
            if self.s_type[high_slot] == OPL3_INST {
                self.v_channel[usize::from(voice) + 3] = chan;
            }
            self.s_update[high_slot] = U_ALL_REGS;
            self.update_voice(opl, high_slot);
            slot_cnt = slot_cnt.wrapping_sub(1);
            if slot_cnt == 0 {
                return;
            }
        }
    }

    /// `update_voice`: the slot's registers its update flags name, on its voice: the composite volume (channel volume
    /// times expression, then velocity), the OPL3's connection select (a 4-operator timbre's pair, or a 2-operator
    /// voice taking back half of one: that half muted), then for a 4-operator timbre its second pair and then its
    /// first, each: AM/vibrato/multipliers, levels, envelopes, wave selects, feedback and stereo, and (the first pair)
    /// the frequency with the key on bit last.
    fn update_voice(&mut self, opl: &mut Vec<(u16, u8)>, slot: usize) {
        if self.s_voice[slot] == 0xFF {
            return;
        }
        let chan = usize::from(self.s_channel[slot] & 0x0F);
        let mut vol = 0u8;
        if self.s_update[slot] & U_KSLTL != 0 {
            let composite = scale(self.midi_vol[chan], self.midi_express[chan]);
            vol = scale(composite, self.s_velocity[slot]);
        }
        let four_op = self.s_type[slot] == OPL3_INST;
        let voice = self.s_voice[slot];
        let conn = table(CONN_SEL, usize::from(voice));
        if four_op {
            let cl = self.conn_shadow | conn;
            if cl != self.conn_shadow {
                self.conn_shadow = cl;
                update_reg(opl, 0x104, cl);
            }
        } else {
            let cl = self.conn_shadow & !conn;
            if cl != self.conn_shadow {
                self.conn_shadow = cl;
                update_reg(opl, 0x104, cl);
                let v = usize::from(voice);
                write_register(opl, table(ALT_OP_0, v), 0x80, 0x0F);
                write_register(opl, table(ALT_OP_1, v), 0x80, 0x0F);
                send_byte(opl, table(ALT_VOICE, v), 0xB0, 0);
            }
        }
        if four_op {
            let update_save = self.s_update[slot];
            let pair = Pair {
                voice: voice + 3,
                m0: self.s_m2_val[slot],
                m1: self.s_m3_val[slot],
                avekm_0: self.s_avekm_2[slot],
                avekm_1: self.s_avekm_3[slot],
                v0: self.s_v2_val[slot],
                v1: self.s_v3_val[slot],
                ksltl_0: self.s_ksltl_2[slot],
                ksltl_1: self.s_ksltl_3[slot],
                ad_0: self.s_ad_2[slot],
                ad_1: self.s_ad_3[slot],
                sr_0: self.s_sr_2[slot],
                sr_1: self.s_sr_3[slot],
                fb_val: 0,
                ws_val: self.s_ws_val_2[slot],
                fbc: self.s_fbc[slot] >> 1,
                scale_flags: self.s_scale_23[slot],
            };
            self.do_array(opl, slot, &pair, vol, true);
            self.s_update[slot] = update_save;
        }
        let pair = Pair {
            voice,
            m0: self.s_m0_val[slot],
            m1: self.s_m1_val[slot],
            avekm_0: self.s_avekm_0[slot],
            avekm_1: self.s_avekm_1[slot],
            v0: self.s_v0_val[slot],
            v1: self.s_v1_val[slot],
            ksltl_0: self.s_ksltl_0[slot],
            ksltl_1: self.s_ksltl_1[slot],
            ad_0: self.s_ad_0[slot],
            ad_1: self.s_ad_1[slot],
            sr_0: self.s_sr_0[slot],
            sr_1: self.s_sr_1[slot],
            fb_val: self.s_fb_val[slot],
            ws_val: self.s_ws_val[slot],
            fbc: self.s_fbc[slot],
            scale_flags: self.s_scale_01[slot],
        };
        self.do_array(opl, slot, &pair, vol, false);
    }

    /// `__do_array`: one operator pair's registers, as the slot's update flags name them (each flag cleared as written;
    /// the frequency only for the first pair, not `second`).
    fn do_array(&mut self, opl: &mut Vec<(u16, u8)>, slot: usize, p: &Pair, vol: u8, second: bool) {
        let chan = usize::from(self.s_channel[slot] & 0x0F);
        let (voice0, voice1) = (table(OP_0, usize::from(p.voice)), table(OP_1, usize::from(p.voice)));
        if self.s_update[slot] & U_AVEKM != 0 {
            let vib = if (self.midi_mod[chan] as i8) >= 64 { 0x40 } else { 0 };
            write_register(opl, voice0, 0x20, (p.m0 >> 12) as u8 | vib | p.avekm_0);
            write_register(opl, voice1, 0x20, (p.m1 >> 12) as u8 | vib | p.avekm_1);
            self.s_update[slot] &= !U_AVEKM;
        }
        if self.s_update[slot] & U_KSLTL != 0 {
            for (level, flag, ksltl, op) in [(p.v0, 1u8, p.ksltl_0, voice0), (p.v1, 2, p.ksltl_1, voice1)] {
                let mut bl = (level >> 10) as u8;
                if p.scale_flags & flag != 0 {
                    bl = ((u16::from(bl) * u16::from(vol)) / 127) as u8;
                }
                write_register(opl, op, 0x40, (!bl & 0x3F) | ksltl);
            }
            self.s_update[slot] &= !U_KSLTL;
        }
        if self.s_update[slot] & U_ADSR != 0 {
            write_register(opl, voice0, 0x60, p.ad_0);
            write_register(opl, voice1, 0x60, p.ad_1);
            write_register(opl, voice0, 0x80, p.sr_0);
            write_register(opl, voice1, 0x80, p.sr_1);
            self.s_update[slot] &= !U_ADSR;
        }
        if self.s_update[slot] & U_WS != 0 {
            write_register(opl, voice1, 0xE0, p.ws_val as u8);
            write_register(opl, voice0, 0xE0, (p.ws_val >> 8) as u8);
            self.s_update[slot] &= !U_WS;
        }
        if self.s_update[slot] & U_FBC != 0 {
            let mut al = (((p.fb_val >> 4) >> 8) as u8 & 0x0E) | (p.fbc & 1) | 0x30;
            let pan = self.midi_pan[chan];
            if pan <= R_PAN_THRESH {
                al &= RIGHT_MASK;
            } else if pan >= L_PAN_THRESH {
                al &= LEFT_MASK;
            }
            send_byte(opl, p.voice, 0xC0, al);
            self.s_update[slot] &= !U_FBC;
        }
        if self.s_update[slot] & U_FREQ != 0 {
            if !second {
                self.frequency(opl, slot, p.voice);
            }
            self.s_update[slot] &= !U_FREQ;
        }
    }

    /// `__FREQ`: the key off (the last KBF value with KON clear), or the note's F-number and block from the pitch
    /// wheel (12 semitones' range), the note and its transposition, in 1/16 halftones by `freq_table`.
    fn frequency(&mut self, opl: &mut Vec<(u16, u8)>, slot: usize, voice: u8) {
        if self.s_type[slot] == TV_EFFECT {
            crate::unported("a TVFX effect's frequency (YAMAHA.INC __TV_effect)");
            return;
        }
        if self.s_block[slot] & 0x20 == 0 {
            send_byte(opl, voice, 0xB0, self.s_kbf_shadow[slot] & 0xDF);
            return;
        }
        let chan = usize::from(self.s_channel[slot]);
        let wheel = (i32::from(self.midi_pitch_h[chan]) << 7 | i32::from(self.midi_pitch_l[chan])) - 0x2000;
        let mut ax = (((wheel as i16) >> 5) as i32 * DEF_PITCH_RANGE) as u16;
        let mut bx = i32::from(self.s_note[slot]) + i32::from(self.s_transpose[slot] as i8) - 24;
        loop {
            bx += 12;
            if bx >= 0 {
                break;
            }
        }
        bx += 12;
        loop {
            bx -= 12;
            if bx <= 95 {
                break;
            }
        }
        let ah = ((ax >> 8) as u8).wrapping_add(bx as u8);
        ax = u16::from(ah) << 8 | (ax & 0xFF);
        let mut n = i32::from((ax.wrapping_add(8) as i16) >> 4) - 192;
        loop {
            n += 192;
            if n >= 0 {
                break;
            }
        }
        n += 192;
        loop {
            n -= 192;
            if n <= 96 * 16 - 1 {
                break;
            }
        }
        let n = n as u16;
        let index = usize::from(n >> 4);
        let row = usize::from(table(NOTE_HALFTONE, index)) << 5;
        let mut f = freq(row + usize::from((n << 1) & 0x1F));
        let mut block = table(NOTE_OCTAVE, index).wrapping_sub(1);
        if (f as i16) < 0 {
            block = block.wrapping_add(1);
        }
        if (block as i8) < 0 {
            block = block.wrapping_add(1);
            f = ((f as i16) >> 1) as u16;
        }
        let f_num = (f & 0x03FF & 0xFF) | ((u16::from(((f >> 8) as u8 & 3) | (block << 2))) << 8);
        send_byte(opl, voice, 0xA0, f_num as u8);
        let kbf = (f_num >> 8) as u8 | self.s_block[slot];
        self.s_kbf_shadow[slot] = kbf;
        send_byte(opl, voice, 0xB0, kbf);
    }
}

/// One operator pair's values for `do_array`: its voice and the two operators' parameters.
struct Pair {
    voice: u8,
    m0: u16,
    m1: u16,
    avekm_0: u8,
    avekm_1: u8,
    v0: u16,
    v1: u16,
    ksltl_0: u8,
    ksltl_1: u8,
    ad_0: u8,
    ad_1: u8,
    sr_0: u8,
    sr_1: u8,
    fb_val: u16,
    ws_val: u16,
    fbc: u8,
    scale_flags: u8,
}
