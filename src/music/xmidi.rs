//! The sequencer: `XMIDI.ASM`, from AIL V2.14's source. It keeps the sequences the game registers, plays their events
//! from the driver's 120 Hz service, and keeps the channels' controllers, programs and pitch wheels for all of them
//! (the global shadow), each sent to the synthesizer as a MIDI message.

use serde::{Deserialize, Serialize};

use super::yamaha::{DEF_PITCH_H, DEF_PITCH_L, NUM_CHANS, Synth};

/// Sequence handles.
pub const NSEQS: usize = 8;
/// The channels the synthesizer plays (MIN_TRUE_CHAN to MAX_REC_CHAN, 1-based: 2 to 10).
const FIRST_CHAN: usize = 1;
const LAST_CHAN: usize = 9;

/// In the driver's file: the controllers kept per channel (`logged_ctrls`: part volume, modulation, panpot,
/// expression, sustain, patch bank select, channel lock, channel protect, voice protect), their defaults
/// (`ctrl_default`, FFh none) and the channels' default programs (`prg_default`, channels 2 to 10, FFh none).
const LOGGED_CTRLS: usize = 0x2820;
const NUM_CONTROLS: usize = 9;
const CTRL_DEFAULT: usize = LOGGED_CTRLS + NUM_CONTROLS;
const PRG_DEFAULT: usize = CTRL_DEFAULT + NUM_CONTROLS;

/// The sequencer's state (the source's names).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequencer {
    /// The registered sequences' state tables (none: 0), how many, whether the service runs.
    pub sequence_count: u16,
    pub service_active: u16,
    /// The global shadow: each logged controller's value by channel (`global_controls`, by `ctrl_hash`'s offsets:
    /// controller's index times 16 plus the channel), the programs and pitch wheels; FFh unknown.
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
            sequence_count: 0,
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
        self.lock_status = [0; NUM_CHANS];
        self.active_notes = [0; NUM_CHANS];
        synth.reset(opl);
        synth.init();
        let logged = super::driver_bytes(LOGGED_CTRLS, NUM_CONTROLS);
        let defaults = super::driver_bytes(CTRL_DEFAULT, NUM_CONTROLS);
        for (index, (&control, &default)) in logged.iter().zip(&defaults).enumerate() {
            if default == 0xFF {
                continue;
            }
            for chan in FIRST_CHAN..=LAST_CHAN {
                self.global_controls[index * NUM_CHANS + chan] = default;
                synth.send_midi_message(opl, 0xB0 | chan as u8, control, default);
            }
        }
        let programs = super::driver_bytes(PRG_DEFAULT, LAST_CHAN - FIRST_CHAN + 1);
        for chan in FIRST_CHAN..=LAST_CHAN {
            self.global_pitch_l[chan] = DEF_PITCH_L;
            self.global_pitch_h[chan] = DEF_PITCH_H;
            synth.send_midi_message(opl, 0xE0 | chan as u8, DEF_PITCH_L, DEF_PITCH_H);
            let program = programs.get(chan - FIRST_CHAN).copied().unwrap_or(0xFF);
            if program != 0xFF {
                self.global_program[chan] = program;
                synth.send_midi_message(opl, 0xC0 | chan as u8, program, 0);
            }
        }
        self.init_ok = 1;
    }
}
