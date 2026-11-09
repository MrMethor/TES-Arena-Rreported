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
            return Some(file[line_end..text_end].to_vec());
        }
        at = text_end;
    }
    None
}

impl Arena {
    /// `+1BF3E`'s pick: a roll of `+06EEE` from 0 below the count of the text's `&`s (so its last part is never
    /// picked, quirk `template_last_part_unpicked`; none, a division by zero: not ported), and that part.
    pub(crate) fn template_variant(&mut self, key: u16) -> Vec<u8> {
        let Some(text) = entry(key) else {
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
}
