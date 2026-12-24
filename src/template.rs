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
        let key = self
            .clock
            .minute_timers
            .get(2..4)
            .map_or(0, |t| u16::from_le_bytes([t[0], t[1]]));
        let (full, set) = self.lettered_key(key);
        let variant = self.template_variant_nth(full, set);
        let codes = crate::codes::Codes { job: None, record: 0xFFFF, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1BCB4`'s entry of `key`: for a key to 4, or 0Eh, its letter (`+1C02A`: a palace's or by day, 6:00 to 18:00,
    /// by the season and the weather, else the night's by the season), and for a key to 4 the climate's set.
    pub(crate) fn lettered_key(&self, key: u16) -> (u16, u8) {
        let p = rrc_runtime::original::program();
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
        (full, set)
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
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record: 0, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
    }

    /// `+1BF3E`'s pick: a roll of `+06EEE` from 0 below the count of the text's `&`s (so its last part is never
    /// picked, quirk `template_last_part_unpicked`; none, a division by zero: not ported), and that part.
    pub(crate) fn template_variant(&mut self, key: u16) -> Vec<u8> {
        self.template_variant_nth(key, 0)
    }

    /// `template_variant` of the `nth` entry with `key`.
    pub(crate) fn template_variant_nth(&mut self, key: u16, nth: u8) -> Vec<u8> {
        // `+1BF3E` is called by `+1BCB4` alone, which then (+1BDD9, +1BDEB) makes DS:1036's tiles current.
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::MARBLE));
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

impl Arena {
    /// DS:137A (`minute_timers`' third and fourth bytes): the template's key.
    pub(crate) fn set_template_key(&mut self, key: u16) {
        if self.clock.minute_timers.len() < 4 {
            self.clock.minute_timers.resize(5, 0);
        }
        self.clock.minute_timers[2..4].copy_from_slice(&key.to_le_bytes());
    }

    /// `+1BCB4`'s text of a variant: filtered (`+1BF83`), its codes filled (`+2DA2A`, DS:101C not FFh), squeezed
    /// (`+1BE99`) and broken into lines of `width` (`+1633F`: DS:137E, 0 made 3Ch).
    pub(crate) fn template_filled(
        &mut self,
        tick: &rrc_runtime::Tick,
        variant: &[u8],
        codes: &crate::codes::Codes,
        width: usize,
    ) -> Vec<u8> {
        let filtered = crate::cinematic::filtered(variant);
        let filled = self.codes_filled(tick, &filtered, codes);
        let mut text = crate::cinematic::squeezed(&filled);
        crate::cinematic::break_lines(&mut text, width);
        text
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
