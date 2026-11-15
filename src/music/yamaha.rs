//! The synthesizer: `YAMAHA.INC` built for the Sound Blaster Pro 2 (`SBPRO2`, `YMF262`: the OPL3's 18 voices, 6 of them
//! 4-operator, 20 virtual slots), from AIL V2.14's source. It emulates a MIDI synthesizer on the OPL3: channels'
//! controllers, the timbre cache, notes on slots and slots on voices, and the registers' writes.

use serde::{Deserialize, Serialize};

/// MIDI channels; the slots (virtual voices) and the OPL3's voices; the timbre cache's most entries.
pub const NUM_CHANS: usize = 16;
pub const NUM_SLOTS: usize = 20;
pub const NUM_VOICES: usize = 18;
pub const MAX_TIMBS: usize = 192;

/// `S_status`: a slot free, its key on, its key off.
pub const FREE: u8 = 0;
pub const KEYON: u8 = 1;
pub const KEYOFF: u8 = 2;

/// `S_update`'s bits: which of a slot's registers to write again.
pub const U_AVEKM: u8 = 0x80;
pub const U_KSLTL: u8 = 0x40;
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

/// The default pitch wheel's (`DEF_PITCH_L`, `DEF_PITCH_H`: 4000h, the middle).
pub const DEF_PITCH_L: u8 = 0x00;
pub const DEF_PITCH_H: u8 = 0x40;

/// The reset's register values for bank 0's registers 1 to F5h (`array0_init`) and bank 1's (`array1_init`), in the
/// driver's file.
const ARRAY0_INIT: usize = 0x34D;
const ARRAY1_INIT: usize = 0x442;
const INIT_LEN: usize = 0xF5;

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
    /// The timbre cache's attributes (bit 7 in use, 6 protected).
    pub timb_attribs: Vec<u8>,
    /// The slots' status and the voices' channels (FFh none).
    pub s_status: [u8; NUM_SLOTS],
    pub v_channel: [u8; NUM_VOICES],
    /// The rhythm key timbres (`RBS_timbres`), all FFh at start.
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
            timb_attribs: vec![0; MAX_TIMBS],
            s_status: [FREE; NUM_SLOTS],
            v_channel: [0xFF; NUM_VOICES],
            rbs_timbres: Vec::new(),
            note_event: 0,
            tv_accum: 0,
            pri_accum: 0,
            vol_update: 0,
            rover_2op: 0xFFFF,
            rover_4op: 0xFFFF,
            conn_shadow: 0,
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

    /// `send_MIDI_message`: a channel voice message. Note on and off for channels 2 to 10 (MIN_TRUE_CHAN to
    /// MAX_REC_CHAN); a pitch wheel, a controller, a program change, each flagging the slots of its channel for an
    /// update (`update_voice`).
    pub fn send_midi_message(&mut self, opl: &mut Vec<(u16, u8)>, status: u8, d1: u8, d2: u8) {
        let chan = usize::from(status & 0x0F);
        match status & 0xF0 {
            0x90 | 0x80 => {
                crate::unported("a note on the OPL3 (YAMAHA.INC note_on, note_off)");
            }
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
                        self.release_sustain(opl, chan);
                    }
                }
                RESET_ALL_CTRLS => {
                    self.midi_sus[chan] = 0;
                    self.release_sustain(opl, chan);
                    self.midi_mod[chan] = 0;
                    self.midi_express[chan] = 127;
                    self.midi_pitch_l[chan] = DEF_PITCH_L;
                    self.midi_pitch_h[chan] = DEF_PITCH_H;
                    self.flag_updates(opl, chan, U_AVEKM | U_KSLTL | U_FREQ);
                }
                ALL_NOTES_OFF => {
                    if self.s_status.contains(&KEYON) {
                        crate::unported("all notes off on the OPL3 (YAMAHA.INC note_off)");
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// `__flag_updates`: each slot of `chan` not free flagged and updated (`update_voice`).
    fn flag_updates(&mut self, _opl: &mut Vec<(u16, u8)>, chan: usize, _flags: u8) {
        let _ = chan;
        if self.s_status.iter().any(|&s| s != FREE) {
            crate::unported("a channel's change on a sounding slot (YAMAHA.INC update_voice)");
        }
    }

    /// `release_sustain`: the sustained notes of `chan` off.
    fn release_sustain(&mut self, _opl: &mut Vec<(u16, u8)>, _chan: usize) {
        if self.s_status.iter().any(|&s| s != FREE) {
            crate::unported("a sustain released on the OPL3 (YAMAHA.INC release_sustain)");
        }
    }

    /// `index_timbre`: the cache's index of the timbre `bank`:`program`, FFh where it isn't cached.
    pub fn index_timbre(&self, bank: u8, program: u8) -> u8 {
        let _ = (bank, program);
        if self.timb_attribs.iter().any(|&a| a & 0x80 != 0) {
            crate::unported("a timbre looked up in the cache (YAMAHA.INC index_timbre)");
        }
        0xFF
    }
}

/// `RBS_timbres`' size (the rhythm key map's): 128 keys.
pub(super) const RBS_LEN: usize = 128;
