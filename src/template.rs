//! The text engine's templates (`TEMPLATE.DAT`, `+1BCB4`): entries one after another, each a line `#` and its key
//! (a decimal number, and for keys from 8000h a letter: its place from A in the high byte), then its text to the
//! next `#`. `+1BCB4` finds the entry by its key in its index (built from the file), reads its text, picks one of its
//! variants (`+1BF3E`: the text's parts between `&`s), and fills its codes (`+2DA2A`: `%` and a code; it keeps the
//! random generator's seed and puts it back, so its own rolls leave the generator as it was).

use crate::Arena;
use crate::unported;

/// The templates' file.
const FILE: &str = "TEMPLATE.DAT";

/// The text of the entry with `key` (to the next `#`), if the file has it.
pub fn entry(key: u16) -> Option<Vec<u8>> {
    entry_nth(key, 0)
}

/// The text of the `nth` entry (from 0) with `key`: a key the file has once for each climate (`+1BD38`).
pub fn entry_nth(key: u16, mut nth: u8) -> Option<Vec<u8>> {
    let file = crate::texts::game_file(FILE).ok()?;
    let mut at = 0;
    while let Some(i) = file[at..].iter().position(|&b| b == b'#') {
        let start = at + i + 1;
        let line_end = file[start..]
            .iter()
            .position(|&b| b == b'\r' || b == b'\n')
            .map_or(file.len(), |e| start + e);
        let name = &file[start..line_end];
        let digits = name.iter().take_while(|b| b.is_ascii_digit()).count();
        let number = std::str::from_utf8(&name[..digits])
            .ok()
            .and_then(|d| d.parse::<u16>().ok());
        let letter = name.get(digits).filter(|b| b.is_ascii_alphabetic());
        let this = number.map(|n| match letter {
            Some(&l) => n | (u16::from(l.to_ascii_uppercase() - b'A') << 8) | 0x8000,
            None => n,
        });
        let text_end = file[line_end..]
            .iter()
            .position(|&b| b == b'#')
            .map_or(file.len(), |e| line_end + e);
        if this == Some(key) {
            if nth == 0 {
                return Some(file[line_end..text_end].to_vec());
            }
            nth -= 1;
        }
        at = text_end;
    }
    None
}

/// DS:1C5E: by day, a greeting's letter by the season (8 a season) and the weather (its low bits, 81h and 82h as 5
/// and 6); DS:6E8B: by night, by the season; DS:6EAA: which of a key's sets is the climate's (by DS:0DA8 / 4).
const DAY_LETTERS: u32 = 0x3BA00 + 0x1C5E;
const NIGHT_LETTERS: u32 = 0x3BA00 + 0x6E8B;
const CLIMATE_SETS: u32 = 0x3BA00 + 0x6EAA;

impl Arena {
    /// `+16F32`: the season, by the month (`game_date`'s second word: its place in DS:5204's twelve, a third of it, then
    /// its place in DS:5210's four).
    fn season(&self) -> u8 {
        let p = rrc_runtime::original::program();
        let month = self.clock.date.get(1).copied().unwrap_or(0) as u8;
        let months = p.bytes(0x3BA00 + 0x5204, 12);
        let index = months.iter().position(|&m| m == month).unwrap_or(0) as u8 / 3;
        let seasons = p.bytes(0x3BA00 + 0x5210, 4);
        seasons.iter().position(|&s| s == index).unwrap_or(0) as u8
    }

    /// `+04903`'s greeting: `+1BCAC` with AX 0: the template DS:137A's text (`+1BCB4`: for a key to 4, or 0Eh, its
    /// letter, `+1C02A`: a palace's or by day, 6:00 to 18:00, by the season and the weather, else the night's by the
    /// season; for a key to 4 the climate's set), a variant of it (`+1BF3E`), its codes (`+2DA2A`, its own seed: the
    /// presentation's), in a message box that waits for a click.
    pub(crate) fn greeting(&mut self, tick: &rrc_runtime::Tick) {
        let p = rrc_runtime::original::program();
        let key = self
            .clock
            .minute_timers
            .get(2..4)
            .map_or(0, |t| u16::from_le_bytes([t[0], t[1]]));
        let mut full = key;
        if key == 0x0E || key <= 4 {
            let season = u32::from(self.season());
            let day = (self.clock.minutes % 0x5A0) as u16;
            let letter = if self.town.building == 1 || (0x168..=0x438).contains(&day) {
                let w = self.town.weather;
                let weather = (w & 0x7F) | ((w & 0x80) >> 5);
                p.bytes(DAY_LETTERS + season * 8 + u32::from(weather), 1)[0]
            } else {
                p.bytes(NIGHT_LETTERS + season, 1)[0]
            };
            let letter = u16::from(letter.to_ascii_uppercase().wrapping_sub(b'A'));
            full = key | letter << 8 | 0x8000;
        }
        let set = if key <= 4 {
            p.bytes(CLIMATE_SETS + u32::from(self.town.climate_row >> 2), 1)[0]
        } else {
            0
        };
        let text = self.template_variant_nth(full, set);
        unported("a greeting's codes filled (ACD.EXE+2DA2A: %en and the others)");
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message(tick, text, look);
    }

    /// `+049D9` (command_keys, after the view's pick): past the level's third pass, on a holiday (`+2EB3C`) not told
    /// yet today (`input_flags` & 100h, which the day's event clears), outdoors in a town: told (`input_flags` |
    /// 100h), DS:137A the holiday's template (2Fh + its place), DS:101C and DS:137E 0, `+1BCAC` (a variant, its
    /// codes by their own seed) in a message box.
    pub(crate) fn holiday_told(&mut self, tick: &rrc_runtime::Tick) {
        if self.clock.frames <= 3 {
            return;
        }
        let Some(place) = crate::places::holiday(self.clock.minutes) else { return };
        if self.movement.input_flags & 0x100 != 0 || self.flags.world2 & 0x200 != 0 || self.flags.world & 4 == 0 {
            return;
        }
        self.movement.input_flags |= 0x100;
        let key = 0x2F + place;
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(4, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
        let text = self.template_variant(key);
        unported("a holiday's template's codes filled (ACD.EXE+2DA2A)");
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message(tick, text, look);
    }

    /// `+1BF3E`'s pick: a roll of `+06EEE` from 0 below the count of the text's `&`s (so its last part is never
    /// picked, quirk `template_last_part_unpicked`; none, a division by zero: not ported), and that part.
    pub(crate) fn template_variant(&mut self, key: u16) -> Vec<u8> {
        self.template_variant_nth(key, 0)
    }

    /// `template_variant` of the `nth` entry with `key`.
    pub(crate) fn template_variant_nth(&mut self, key: u16, nth: u8) -> Vec<u8> {
        let Some(text) = entry_nth(key, nth) else {
            unported("a template the file hasn't (ACD.EXE+1BD2E)");
            return Vec::new();
        };
        let marks = text.iter().filter(|&&b| b == b'&').count() as u16;
        if marks == 0 {
            unported(
                "a template without a variant's mark: the original divides by zero (ACD.EXE+1BF63)",
            );
            return text;
        }
        let parts = if rrc_runtime::keeps("template_last_part_unpicked") {
            marks
        } else {
            marks + 1
        };
        let pick = self.random.range(0, parts);
        text.split(|&b| b == b'&')
            .nth(usize::from(pick))
            .unwrap_or(&[])
            .to_vec()
    }
}

/// The codes' trie (`+2DB0C`): in the program's second data segment (3276h), by a code's first letter (a to y)
/// DS:7686's list of nodes; a node's handler is a word in the codes' segment (2DA2h).
const CODES: u32 = 0x32760;
const CODE_FIRST: u32 = 0x7686;
const HANDLERS: u32 = 0x2DA20;

/// `+2DB0C`'s walk of the trie from a code's letters (after its `%`; a to y are letters, z not): the handler's
/// place in the image, and how many of the letters the code is.
pub fn code_handler(code: &[u8]) -> Option<(u32, usize)> {
    let p = rrc_runtime::original::program();
    let fb = |o: u32| p.bytes(CODES + (o & 0xFFFF), 1)[0];
    let fw = |o: u32| u16::from_le_bytes([fb(o), fb(o + 1)]) as u32;
    let s = |i: usize| code.get(i).copied().unwrap_or(0);
    let letter = |c: u8| (0x61..0x7A).contains(&c);
    let first = s(0);
    if !letter(first) {
        return None;
    }
    let mut si = fw(CODE_FIRST + 2 * u32::from(first - 0x61));
    let mut di = 1usize;
    // The original's labels, as a small machine: its jumps between them.
    let mut at = 0x25;
    for _ in 0..10000 {
        match at {
            0x25 => at = if letter(s(di)) { 0x39 } else { 0x35 },
            0x35 => {
                si += 1;
                di -= 1;
                at = 0x87;
            }
            0x39 => at = if fb(si) != 0xFF { 0x57 } else { 0x41 },
            0x41 => {
                if letter(s(di)) || s(di) == 0x7A {
                    di += 1;
                } else {
                    si += 1;
                    at = 0x87;
                }
            }
            0x57 => {
                if fb(si) == s(di) {
                    si += 1;
                    di += 1;
                    at = if letter(s(di)) { 0x79 } else { 0x76 };
                } else {
                    si += 4;
                    at = 0x39;
                }
            }
            0x76 => {
                di -= 1;
                at = 0x87;
            }
            0x79 => {
                if fb(si) == s(di) {
                    at = 0x87;
                } else {
                    di -= 1;
                    si += 3;
                    at = 0x25;
                }
            }
            _ => {
                si += 1;
                di += 1;
                return Some((HANDLERS + fw(si), di));
            }
        }
    }
    None
}

/// `+2EB3C`: whether the day of `minutes` is a holiday, and the holidays' place DS:33AD's search stopped at (the
/// holiday's, or the next's; 0 past day 158h).
pub fn holiday_place(minutes: u32) -> (bool, u16) {
    let day = (minutes % 0x7E900 / 0x5A0) as i16;
    if day > 0x158 {
        return (false, 0);
    }
    let days = rrc_runtime::original::program().i16s(0x3BA00 + 0x33AD, 64);
    for (i, &d) in days.iter().enumerate() {
        if d == day {
            return (true, i as u16);
        }
        if d > day {
            return (false, i as u16);
        }
    }
    (false, 64)
}

impl Arena {
    /// `+2DA2A`'s codes, for what they do to the game's state: each `%` and its code (`code_handler`); those whose
    /// handler runs a template of its own (`+2EA61`: its key into `minute_timers`' word at +2, then `+1BCAC` with
    /// AX 2: a variant drawn from the seed the handler set, and its own codes) are run, the rest only write text.
    /// `%oc` (+2E4D2: the seed DS:CB5E & 7FFFh, 106h), `%do`/`%doc` (+2DF04: the seed DS:CB5E, a draw below 100, the
    /// seed the timer's count, 107h + the draw), `%ho`/`%hod` (+2E13E: A9h + the holiday's place + 1, 0 past 0Eh, or
    /// the next holiday's place), `%jo`/`%jok` (+2E17F: the seed the timer's count, 16Bh). A template's codes run to
    /// a depth of two (DS:7307); the engine keeps the game's seed and puts it back (`+2DA2E`). `record` is DS:CB5E.
    pub(crate) fn template_codes(&mut self, tick: &rrc_runtime::Tick, text: &[u8], record: u16) {
        let kept = self.random.seed;
        self.codes_at_depth(tick, text, record, 1);
        self.random.seed = kept;
    }

    fn codes_at_depth(&mut self, tick: &rrc_runtime::Tick, text: &[u8], record: u16, depth: u8) {
        let mut at = 0;
        while let Some(i) = text[at..].iter().position(|&b| b == b'%') {
            let code = &text[at + i + 1..];
            let Some((handler, used)) = code_handler(code) else {
                at += i + 1;
                continue;
            };
            at += i + 1 + used;
            let key = match handler {
                0x2E4D2 => {
                    self.random.seed = u32::from(record & 0x7FFF);
                    0x106
                }
                0x2DF04 => {
                    self.random.seed = u32::from(record);
                    let d = self.random.range(0, 100);
                    self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+2DF19").u16("timer_count"));
                    0x107 + d
                }
                0x2E13E => {
                    let (on, place) = holiday_place(self.clock.minutes);
                    let place = if on {
                        let p = place + 1;
                        if p > 0x0E { 0 } else { p }
                    } else {
                        place
                    };
                    0xA9 + place
                }
                0x2E17F => {
                    self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+2E182").u16("timer_count"));
                    0x16B
                }
                _ => continue,
            };
            // +2EA61: the key, DS:137E 0, DS:101C FFh, +1BCAC with AX 2 (a nested engine: its codes while the depth
            // allows, the seed kept around them).
            if self.clock.minute_timers.len() < 4 {
                self.clock.minute_timers.resize(4, 0);
            }
            self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
            let nested = self.template_variant(key);
            if depth < 2 {
                let kept = self.random.seed;
                self.codes_at_depth(tick, &nested, record, depth + 1);
                self.random.seed = kept;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_is_found_by_its_key() {
        // The Nords' (race 2), 581h + 2: one `&`, at its end.
        let text = entry(0x583).expect("#1411");
        assert!(text.windows(5).any(|w| w == b"winds"));
        assert_eq!(text.iter().filter(|&&b| b == b'&').count(), 1);
        assert!(entry(0x8000).is_some(), "#0000a");
    }

    #[test]
    fn the_codes_trie_names_their_handlers() {
        assert_eq!(code_handler(b"oc."), Some((0x2E4D2, 2)));
        assert_eq!(code_handler(b"doc."), Some((0x2DF04, 3)));
        assert_eq!(code_handler(b"n, a"), Some((0x2E211, 1)));
        assert_eq!(code_handler(b"ra."), Some((0x2E692, 2)));
        assert_eq!(code_handler(b"pcf "), Some((0x2E59D, 3)));
    }
}
