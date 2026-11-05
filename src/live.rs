//! Arena played live (Rrecreate D119, D120): what a comparison gives the port from the original's memory at each
//! sync point, made from the host's devices as the original's handlers made it. The timer is the BIOS's
//! (`timer_interrupt` ACD.EXE+0018B counts INT 08h at its 18.2 Hz, chained to the BIOS); `world_loop`'s wait
//! (ACD.EXE+0A428) ends when the count passes the pass's start; `keyboard_interrupt` (ACD.EXE+0718A) keeps the key
//! states and queues the keys' characters; the mouse is the driver's.

use rrc_platform::{Host, Live, MouseDriver, Next};
use rrc_runtime::Inputs;
use rrc_runtime::original::program;

use crate::Arena;

/// The PIT's input clock and the BIOS's divisor: INT 08h comes 1193182 / 65536 times a second.
const PIT_HZ: u64 = 1_193_182;
const BIOS_DIVISOR: u64 = 65_536;
/// The key tables (DS:A944, unshifted; DS:A9C4, shifted), 100h apart a layout (DS:AC44's: 0 here).
const PLAIN: u32 = 0x46344;
const SHIFTED: u32 = 0x463C4;
/// key_queue (DS:AC46): the ring's place in it (DS:AC4C to DS:ACAF), and its fields: the overflow flag, the
/// write and read pointers (DS offsets), the count, the F0h flag, the last scan code.
const QUEUE_DS: u16 = 0xAC46;
const RING: u16 = 0xAC4C;
const RING_END: u16 = 0xACB0;
const OVERFLOW: usize = 0x00;
const WRITE: usize = 0x02;
const READ: usize = 0x04;
const COUNT: usize = 0x6A;
const AFTER_F0: usize = 0x6C;
const LAST: usize = 0x6E;
const LEFT_SHIFT: usize = 0x2A;
const RIGHT_SHIFT: usize = 0x36;

/// The original's input handling, live.
pub struct Devices {
    keyboard: Keyboard,
    mouse: MouseDriver,
    /// When play began and the count then: the pass's start the port was given; or since the pass last wrote the
    /// count (a level's start sets it 0).
    started: Option<(u64, u16)>,
    rebase: Option<u16>,
    /// The key states and the mouse at the last click tick: a screen's poll is a tick when they changed.
    polled: Option<([u8; 128], [u8; 46])>,
}

impl Default for Devices {
    fn default() -> Devices {
        Devices {
            keyboard: Keyboard::new(),
            mouse: MouseDriver::default(),
            started: None,
            rebase: None,
            polled: None,
        }
    }
}

impl Live for Arena {
    type Devices = Devices;

    /// world_loop's wait (ACD.EXE+0A428): until the timer count has passed `pass_start` (its second wait, a
    /// count later, is in `pass_start` already); then a pass with the key states, the key queue, the mouse
    /// driver's state and the count. At a screen's wait (the main menu's, the creation's, a screen over the
    /// world's: `Arena::waits_at`) instead: a poll whenever the mouse or a key changed, as their gates have it
    /// (D48).
    fn next(&self, devices: &mut Devices, host: &Host) -> Next {
        for &byte in &host.scancodes {
            devices.keyboard.interrupt(byte);
        }
        // The mouse in the driver's 640 × 200 (mode 13h).
        devices.mouse.take(host, (2, 1));
        if let Some(count) = devices.rebase.take() {
            devices.started = Some((host.ms, count));
        }
        let (ms, base) = *devices
            .started
            .get_or_insert((host.ms, self.clock.pass_start));
        let count =
            base.wrapping_add((host.ms.saturating_sub(ms) * PIT_HZ / BIOS_DIVISOR / 1000) as u16);
        let sync = self.waits_at();
        if sync == "play" {
            if count.wrapping_sub(self.clock.pass_start) as i16 <= 0 {
                return Next::Wait;
            }
        } else {
            let now = (devices.keyboard.keys, devices.mouse.state());
            if devices.polled == Some(now) {
                return Next::Wait;
            }
            devices.polled = Some(now);
        }
        let k = &devices.keyboard;
        let mouse = devices.mouse.state();
        // The digital driver's status where play_sound asks it (hook `sample_status`): 2 while the
        // platform still plays the last sound.
        let status = rrc_runtime::Call {
            registers: [("ax".to_owned(), if host.pcm_playing { 2 } else { 0 })].into(),
        };
        let inputs = rrc_platform::inputs(&[
            ("timer_count", &count.to_le_bytes()),
            ("key_down", &k.keys),
            ("key_queue", &k.queue),
            ("mouse", &mouse),
        ])
        .with_calls("sample_status", vec![status]);
        devices.mouse.read();
        Next::Tick(sync.into(), inputs)
    }

    /// The pass emptied the key queue (`take_keys`, ACD.EXE+16E76): the handler finds it so. Its calls to the mouse
    /// driver (a choice box's ranges and position, Rrecreate D133) go to the driver. A count it set (a level's
    /// start: 0) counts on from there.
    fn wrote(&self, devices: &mut Devices, inputs: &Inputs) {
        for (at, byte) in inputs.written("key_queue") {
            if let Some(b) = devices.keyboard.queue.get_mut(at) {
                *b = byte;
            }
        }
        let count = inputs.written("timer_count");
        if !count.is_empty() {
            let mut bytes = [0u8; 2];
            for (at, byte) in count {
                if let Some(b) = bytes.get_mut(at) {
                    *b = byte;
                }
            }
            devices.rebase = Some(u16::from_le_bytes(bytes));
        }
        devices.mouse.wrote(&self.mouse.driver, inputs);
    }

    /// From power-on (Rrecreate D134, D141): the session's command line, and the BIOS's count of the day (0:046C,
    /// at its 18.2 Hz) from the host's time of day, which `+21EE0` seeds the generator from.
    fn power_on(&self, _: &mut Devices, host: &Host, recorded: &Inputs) -> Inputs {
        let count = (host.day_ms * PIT_HZ / BIOS_DIVISOR / 1000) as u32;
        rrc_platform::inputs(&[
            ("bios_clock", &count.to_le_bytes()),
            ("command_line", recorded.bytes("command_line")),
        ])
    }
}

/// What `keyboard_interrupt` keeps: `key_down` (FFh while a key is down) and `key_queue`.
struct Keyboard {
    keys: [u8; 128],
    queue: [u8; 111],
}

impl Keyboard {
    /// Empty: the ring's pointers at its start.
    fn new() -> Keyboard {
        let mut k = Keyboard {
            keys: [0; 128],
            queue: [0; 111],
        };
        k.set(WRITE, RING);
        k.set(READ, RING);
        k
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.queue[at], self.queue[at + 1]])
    }

    fn set(&mut self, at: usize, value: u16) {
        self.queue[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// `keyboard_interrupt` (ACD.EXE+0718A), for a byte from port 60h. After an F0h byte the next is a release
    /// (+071BC); a release clears its key (+07280). A press keeps its scan code (+071F2) and queues its
    /// character from the shifted table while either Shift is down (the left one sets the right one's state
    /// too, +07228), else the plain one (DS:A902 & 20h, which skips the shifted, is clear in play); while the
    /// queue has overflowed a press marks the last code kept instead of its own (+071E9). Left Shift's state
    /// is Right Shift's too (+0728D). F12's flag (DS:ADB4), the BIOS buffer and Ctrl+Alt+Del's restart are
    /// left out: no input.
    fn interrupt(&mut self, byte: u8) {
        let mut code = byte;
        if self.word(AFTER_F0) != 0 {
            code |= 0x80;
        } else if code == 0xF0 {
            self.set(AFTER_F0, 0xFFFF);
            return;
        }
        self.set(AFTER_F0, 0);
        let (key, state) = if code & 0x80 != 0 {
            (code & 0x7F, 0)
        } else if self.word(OVERFLOW) != 0 {
            (self.queue[LAST], 0xFF)
        } else {
            self.queue[LAST] = code;
            let shifted = if self.keys[LEFT_SHIFT] != 0 {
                self.keys[RIGHT_SHIFT] = 0xFF;
                true
            } else {
                self.keys[RIGHT_SHIFT] != 0
            };
            let table = if shifted { SHIFTED } else { PLAIN };
            let character = program().bytes(table + u32::from(code), 1)[0];
            if character != 0 {
                self.push(character);
            }
            (code, 0xFF)
        };
        self.keys[usize::from(key)] = state;
        if usize::from(key) == LEFT_SHIFT {
            self.keys[RIGHT_SHIFT] = state;
        }
    }

    /// A character into the ring (+07253): at the write pointer (from the ring's start again past its end); a
    /// pointer that would meet the read one sets the overflow flag and stays.
    fn push(&mut self, character: u8) {
        let mut at = self.word(WRITE);
        if at == RING_END {
            at = RING;
        }
        self.queue[usize::from(at - QUEUE_DS)] = character;
        let next = at + 1;
        if next == self.word(READ) {
            self.set(OVERFLOW, 0xFFFF);
        } else {
            self.set(WRITE, next);
            let count = self.word(COUNT).wrapping_add(1);
            self.set(COUNT, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_set_their_states_and_queue_their_characters() {
        let mut k = Keyboard {
            keys: [0; 128],
            queue: [0; 111],
        };
        k.set(WRITE, RING);
        k.set(READ, RING);
        // The tables, as the program's data has them: 'e' at 12h, 'E' shifted.
        let (plain, shifted) = (
            |c: u8| program().bytes(PLAIN + u32::from(c), 1)[0],
            |c: u8| program().bytes(SHIFTED + u32::from(c), 1)[0],
        );
        if plain(0x12) != b'e' || shifted(0x12) != b'E' {
            return; // Without the person's copy of the game there are no tables to test with.
        }
        k.interrupt(0x12);
        assert_eq!(
            (
                k.keys[0x12],
                k.word(COUNT),
                k.queue[usize::from(RING - QUEUE_DS)]
            ),
            (0xFF, 1, b'e')
        );
        k.interrupt(0x92);
        assert_eq!(k.keys[0x12], 0, "let go");
        // Left Shift down is Right Shift's too, and shifts.
        k.interrupt(0x2A);
        assert_eq!((k.keys[LEFT_SHIFT], k.keys[RIGHT_SHIFT]), (0xFF, 0xFF));
        k.interrupt(0x12);
        assert_eq!(k.queue[usize::from(RING - QUEUE_DS) + 1], b'E');
        k.interrupt(0xAA);
        assert_eq!((k.keys[LEFT_SHIFT], k.keys[RIGHT_SHIFT]), (0, 0));
        // After F0h, a release.
        k.interrupt(0x12);
        k.interrupt(0xF0);
        k.interrupt(0x12);
        assert_eq!(k.keys[0x12], 0);
    }
}
