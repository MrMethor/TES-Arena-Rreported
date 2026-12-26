//! The program's command line (`command_line`: DOS's command tail, PSP:80h, a start-up input) as the start-up
//! takes it. The C start-up (`+00118`) splits it at spaces into the arguments; `+15391` searches the 64K from the
//! PSP for `STA=` (a game's number) before the game's files are set up; `+11FAA` (with arguments) takes the sound
//! options from them: `-sFILE` the digital driver, `-mFILE` the music driver, `-iosXXX`, `-irqsXX`, `-dmasX` and
//! `-iomXXX`, `-irqmXX`, `-dmamX` their port, IRQ and DMA channel, `-delay:X` the game's speed; then the drivers
//! named are loaded (`+2FD54`, `+2FBAF`).

use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// The sound options (DS:37EB on): the drivers' file names (60 bytes each, NUL-ended), then the music's and
/// the digital sound's port, IRQ and DMA channel (FFFFh unless given).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SoundOptions {
    pub music_driver: Vec<u8>,
    pub digital_driver: Vec<u8>,
    pub music_port: u16,
    pub music_irq: u16,
    pub music_dma: u16,
    pub digital_port: u16,
    pub digital_irq: u16,
    pub digital_dma: u16,
}

/// The game's number when the PSP's 64K hold no `STA=` (`+153B2`), and its two digits (`+153BC`).
const RUNNING_GAME: u8 = 0x40;
const RUNNING_GAME_TEXT: [u8; 2] = *b"64";
/// What `+15391` searches for (DS:472C), and how far from the PSP (CX FFFFh tries of 4 bytes).
const STA: &[u8] = b"STA=";
const SEARCHED: usize = 0xFFFF + 3;
/// The command tail's place in the PSP, and the PSP's length before the program's image.
const TAIL: usize = 0x80;
const PSP: usize = 0x100;

/// `+00118`: the command tail's arguments: its length (+00126), then the runs of bytes between spaces among that
/// many and the CR after them (+00135, +00147); the byte each run's scan stopped on becomes its NUL (+00149): the
/// space after it, or at the end the run's last byte (the CR).
pub fn arguments(tail: &[u8]) -> Vec<Vec<u8>> {
    let length = usize::from(tail.first().copied().unwrap_or(0));
    if length == 0 {
        return Vec::new();
    }
    let scanned = tail.get(1..(length + 2).min(tail.len())).unwrap_or(&[]);
    let mut arguments = Vec::new();
    let mut i = 0;
    while i < scanned.len() {
        if scanned[i] == b' ' {
            i += 1;
            continue;
        }
        let start = i;
        while i < scanned.len() && scanned[i] != b' ' {
            i += 1;
        }
        let end = if i < scanned.len() { i } else { i - 1 };
        arguments.push(scanned[start..end].to_vec());
        i += 1;
    }
    arguments
}

/// `+120F1`: a hexadecimal number to the first byte that isn't a digit: a byte less 30h, and from 10 on 7 less
/// again, a digit while at most Fh (so `:` to `@` count as 3 to 9).
fn hex(text: &[u8]) -> u16 {
    let mut n = 0u16;
    for &b in text {
        let Some(mut d) = b.checked_sub(0x30) else {
            break;
        };
        if d > 9 {
            d = d.wrapping_sub(7);
        }
        if d > 0x0F {
            break;
        }
        n = (n << 4).wrapping_add(u16::from(d));
    }
    n
}

/// `+052BA`: a decimal number, with a sign, to the first byte that isn't a digit.
fn decimal(text: &[u8]) -> u16 {
    let (negative, digits) = match text.first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut n = 0u16;
    for &b in digits.iter().take_while(|b| b.is_ascii_digit()) {
        n = n.wrapping_mul(10).wrapping_add(u16::from(b - b'0'));
    }
    if negative { n.wrapping_neg() } else { n }
}

/// `+1210E`'s copy of a name into a 60-byte field, NUL-ended.
fn name_into(field: &mut Vec<u8>, name: &[u8]) {
    field.resize(60, 0);
    if name.len() >= field.len() {
        unported("a driver's name longer than its field (ACD.EXE+1210E)");
    }
    let n = name.len().min(field.len() - 1);
    field[..n].copy_from_slice(&name[..n]);
    field[n] = 0;
}

impl Arena {
    /// `+15391`: the 64K from the PSP searched for `STA=` (the PSP's 128 bytes before the tail aren't the port's:
    /// DOS's fields and its FCBs, which hold no `=`); none, the game is the running game's (40h), its save slot
    /// too, and its digits `64`.
    pub(crate) fn game_number(&mut self, tail: &[u8]) {
        let image = rrc_runtime::original::program().bytes(0, SEARCHED - PSP);
        let mut searched = tail.to_vec();
        searched.resize(PSP - TAIL, 0);
        searched.extend_from_slice(&image);
        if searched.windows(STA.len()).any(|w| w == STA) {
            unported("a game's number on the command line (STA=, ACD.EXE+153C4)");
            return;
        }
        self.games.number = RUNNING_GAME;
        self.games.slot = RUNNING_GAME;
        self.games.number_text = RUNNING_GAME_TEXT.to_vec();
    }

    /// `+11FAA` with the arguments after the program's name: each begins with `-` (else the program says "Bad command
    /// line arguments" and ends: not ported), made capitals, and by its letters: `S`, `M` a driver's name (from
    /// its third byte); a third `E` (`-DELAY:X`), the game's speed from its eighth; `D`, `R` (third) the DMA
    /// channel and the IRQ from its sixth, the digital sound's with a fifth `S`, else the music's; `O` (third)
    /// the port in hexadecimal from its fifth, the digital sound's with a fourth `S`. True when a digital driver
    /// is named (`+2FD54` loads it).
    pub(crate) fn command_line(&mut self, arguments: &[Vec<u8>]) -> bool {
        let o = &mut self.sound_options;
        for argument in arguments {
            let a: Vec<u8> = argument.iter().map(u8::to_ascii_uppercase).collect();
            let at = |i: usize| a.get(i).copied().unwrap_or(0);
            let from = |i: usize| a.get(i..).unwrap_or(&[]);
            if at(0) != b'-' {
                unported(
                    "a command line the program refuses (ACD.EXE+11FAA: +06F8C says so, and it ends)",
                );
                return false;
            }
            if at(1) == b'S' {
                name_into(&mut o.digital_driver, from(2));
            } else if at(1) == b'M' {
                name_into(&mut o.music_driver, from(2));
            } else if at(2) == b'E' {
                self.keys.speed = at(7).wrapping_sub(b'0');
            } else if at(1) == b'D' {
                let v = decimal(from(5));
                if at(4) == b'S' {
                    o.digital_dma = v
                } else {
                    o.music_dma = v
                }
            } else if at(2) == b'R' {
                let v = decimal(from(5));
                if at(4) == b'S' {
                    o.digital_irq = v
                } else {
                    o.music_irq = v
                }
            } else if at(2) == b'O' {
                let v = hex(from(4));
                if at(3) == b'S' {
                    o.digital_port = v
                } else {
                    o.music_port = v
                }
            } else {
                unported(
                    "a command line the program refuses (ACD.EXE+11FAA: +06F8C says so, and it ends)",
                );
                return false;
            }
        }
        let named = |field: &[u8]| field.first().is_some_and(|&b| b != 0);
        let digital = named(&o.digital_driver);
        // +2FD54: the digital driver loaded (DS:8F62, `digital_driver_memory`), registered (DS:EB91), detected and set
        // up. What the game reads of it is whether it is there (+23CEA tests its memory's segment before a sample) and
        // each sample's status (+10D22, hook `sample_status`); its memory and AIL's own state are the platform's
        // sound, which the presentation is (no sample without it: session `nodigital`). The music driver loads after
        // it, where it would have been without it (`music_driver_memory`: the mapping finds its variables there).
        if named(&o.music_driver) {
            // +2FBAF: the music driver loaded, detected (65h), initialized (66h) and given its timbre cache: the
            // port's is SBP2FM.ADV's.
            if o.music_driver.starts_with(b"SBP2FM.ADV\0") {
                self.music_driver.init();
            } else {
                unported("a music driver other than SBP2FM.ADV (ACD.EXE+2FBAF)");
            }
        }
        digital
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail(text: &[u8]) -> Vec<u8> {
        let mut t = vec![text.len() as u8];
        t.extend_from_slice(text);
        t.push(0x0D);
        t
    }

    #[test]
    fn the_start_up_splits_the_tail_at_spaces() {
        let args = arguments(&tail(b" -Ssbpdig.adv  -IOS220 -DMAS1"));
        assert_eq!(
            args,
            [
                b"-Ssbpdig.adv".to_vec(),
                b"-IOS220".to_vec(),
                b"-DMAS1".to_vec()
            ]
        );
        assert!(arguments(&tail(b"")).is_empty());
        // Only spaces: the scan reaches the CR, an argument of its own, which its NUL ends at once (an empty one).
        assert_eq!(arguments(&tail(b"   ")), [Vec::<u8>::new()]);
    }

    #[test]
    fn numbers_are_read_as_the_program_reads_them() {
        assert_eq!((hex(b"220"), hex(b"3E8"), hex(b"2:")), (0x220, 0x3E8, 0x23));
        assert_eq!(
            (decimal(b"7"), decimal(b"-1"), decimal(b"12x")),
            (7, 0xFFFF, 12)
        );
    }

    #[test]
    fn the_sound_options_go_to_their_fields() {
        let mut arena = Arena::default();
        let args = arguments(&tail(
            b" -Ssbpdig.adv -IOS220 -IRQS7 -DMAS1 -Msbp2fm.adv -IOM388 -IRQM5 -DMAM3 -delay:4",
        ));
        assert!(arena.command_line(&args));
        let o = &arena.sound_options;
        assert_eq!(&o.digital_driver[..11], b"SBPDIG.ADV\0");
        assert_eq!(&o.music_driver[..11], b"SBP2FM.ADV\0");
        assert_eq!(
            (o.digital_port, o.digital_irq, o.digital_dma),
            (0x220, 7, 1)
        );
        assert_eq!((o.music_port, o.music_irq, o.music_dma), (0x388, 5, 3));
        assert_eq!(arena.keys.speed, 4);
    }
}
