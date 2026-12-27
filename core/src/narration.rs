//! A cinematic's narration (`+2F75A`, `+2F82C`, `+2F98F`, `+2F89E`, and the speech in the FLC's callback `+230AC`):
//! the template's speech, `SPEECH\KKKK_PPx.VOC` (KKKK the key, PP the page, x `a` then `b`), a pair of chunks to each
//! page of three lines of the text. The chunks are loaded two at a time into four EMS pages in turn (`+2F98F`: the
//! loads' count DS:8F5C), and played in turn through the digital driver (`+2F82C`: the plays' count DS:8F5A; a page
//! whose first word is 0, no chunk loaded, plays nothing). The callback asks the driver at each frame whether the
//! chunk still plays (7Ch): when it doesn't, an odd count plays the pair's second chunk; an even one turns the text's
//! page (3 lines) and plays the next pair's first, while 3 lines are left. When the driver answers is the sound
//! card's timing: the run's calls through the dispatcher (hook `music_call`) say where each chunk was started (7Bh),
//! and the port plays one where the original did.

use crate::sound::Started;

/// The speech file's name (DS:8F3A, as `+2F969` and `+2F98F` make it).
fn chunk_name(key: u16, page: u8, part: u8) -> String {
    format!("SPEECH\\{key:04}_{page:02}{}.VOC", part as char)
}

/// The narration's state while its cinematic plays.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Narration {
    pub key: u16,
    /// The next pair's page number (the name's digits), the plays' and the loads' counts.
    pub page: u8,
    pub plays: u16,
    pub loads: u16,
    /// What each EMS page holds: a chunk's name, or none (its first word 0).
    pub pages: [Option<String>; 4],
}

impl Narration {
    /// `+2F75A`: the speech there where its first chunk opens (`SPEECH\KKKK_00a.VOC`); the first pair loaded.
    pub fn start(key: u16) -> Option<Narration> {
        rrc_runtime::original::file(&chunk_name(key, 0, b'a')).ok()?;
        let mut n = Narration { key, page: 0, plays: 0, loads: 0, pages: [None, None, None, None] };
        n.load_pair();
        Some(n)
    }

    /// `+2F98F`: the pair's chunks `a` and `b` read into the next two EMS pages (none where the file isn't there), the
    /// page number on.
    fn load_pair(&mut self) {
        for part in [b'a', b'b'] {
            let name = chunk_name(self.key, self.page, part);
            let loaded = rrc_runtime::original::file(&name).is_ok();
            self.pages[usize::from(self.loads & 3)] = loaded.then_some(name);
            self.loads = self.loads.wrapping_add(1);
        }
        self.loads &= 3;
        self.page = self.page.wrapping_add(1);
    }

    /// `+2F82C`: the chunk in the plays' page started, if one is there (7Bh, 7Dh), the count on; at an even count the
    /// next pair loaded. Whether a chunk was there (AX).
    pub fn next(&mut self, started: &mut Vec<Started>) -> bool {
        let chunk = self.pages[usize::from(self.plays & 3)].clone();
        let played = chunk.is_some();
        if let Some(name) = chunk {
            started.push(Started { sound: 0xFF, name, cell: 0, volume: None, joined: false, cut: false });
            self.plays = self.plays.wrapping_add(1);
        }
        if self.plays & 1 == 0 {
            self.load_pair();
            self.plays &= 3;
        }
        played
    }

    /// The next chunk is there to play.
    pub fn goes_on(&self) -> bool {
        self.pages[usize::from(self.plays & 3)].is_some()
    }

    /// The plays' count is odd (DS:8F5A & 1): the pair's second chunk is next.
    pub fn odd(&self) -> bool {
        self.plays & 1 != 0
    }

    /// The speech's key.
    pub fn key(&self) -> u16 {
        self.key
    }

    /// The chunks read so far, each with the EMS page it was read into (the loads' count & 3, 0 as the narration
    /// began: `+2F89E` set it back), in the order read; a file that isn't there read nothing.
    pub fn read(&self) -> Vec<(usize, String)> {
        (0..usize::from(self.page) * 2)
            .filter_map(|i| {
                let name = chunk_name(self.key, (i / 2) as u8, b'a' + (i % 2) as u8);
                rrc_runtime::original::file(&name).is_ok().then_some((i & 3, name))
            })
            .collect()
    }
}

/// A chunk's place among its narration's loads, from its name (`chunk_name`): the key, and the load's count (its EMS
/// page is this & 3).
pub fn chunk_index(name: &str) -> Option<(u16, usize)> {
    let stem = name.strip_prefix("SPEECH\\")?.strip_suffix(".VOC")?;
    let (key, rest) = stem.split_once('_')?;
    let page: usize = rest.get(..2)?.parse().ok()?;
    let part = rest.as_bytes().get(2)?.to_ascii_lowercase().checked_sub(b'a')?;
    Some((key.parse().ok()?, page * 2 + usize::from(part)))
}

/// The chunks a narration read into a chunk's EMS page before it (the 4th, 8th... load before), the oldest first,
/// where their files are.
pub fn read_before(name: &str) -> Vec<String> {
    let Some((key, index)) = chunk_index(name) else { return Vec::new() };
    (index % 4..index)
        .step_by(4)
        .map(|i| chunk_name(key, (i / 2) as u8, b'a' + (i % 2) as u8))
        .filter(|name| rrc_runtime::original::file(name).is_ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_is_named_by_its_key_page_and_part() {
        assert_eq!(chunk_name(1400, 3, b'b'), "SPEECH\\1400_03b.VOC");
    }

    #[test]
    fn a_chunk_s_place_is_read_from_its_name() {
        assert_eq!(chunk_index("SPEECH\\1407_01b.VOC"), Some((1407, 3)));
        assert_eq!(chunk_index("SPEECH\\1405_00a.VOC"), Some((1405, 0)));
        assert_eq!(chunk_index("1405_00a.VOC"), None);
    }
}
