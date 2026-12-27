//! The level's texts (M5, Rrecreate D101): its INF file's `@TEXT` section, read from the person's copy of
//! the game as the level loader reads it, and a cell's text looked up as ACD.EXE+006BE looks it up.
//!
//! The INF is a member of GLOBAL.BSA, encrypted (ACD.EXE+0683A); the level's MIF names it (its `INFO`
//! chunk, which read_level_chunks reads). The loader (ACD.EXE+0EC03) keeps the texts in EMS one after
//! another, each ended by a 0, in their order in the file: a lookup skips as many as the cell's entry says.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

use rrc_runtime::original::{file, program};

use serde::{Deserialize, Serialize};

use crate::Level;

/// The extensions of GLOBAL.BSA's encrypted members, two of 4 bytes (DS:9188, DS:918C: `INF`, `TXT`).
const ENCRYPTED: u32 = 0x44B88;
/// The key they are encrypted with, 8 bytes (DS:91A4).
const KEY: u32 = 0x44BA4;
const ARCHIVE: &str = "GLOBAL.BSA";

/// A cell's text as ACD.EXE+006BE answers: what it is (AX: 1 taken, 2 none, 3 an item, 4 a riddle, 5 a
/// one-time message, 6 a message), an item's number (BX), and its entry in `level_texts` (SI, from
/// `level_texts` in 4 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub kind: u16,
    pub number: u16,
    pub entry: usize,
}

/// ACD.EXE+29BF2: the text of the cell at (x, y) in the world (128 a cell).
pub fn at(level: &mut Level, x: u16, y: u16) -> Option<Found> {
    found_at(level, ((y >> 7) & 0xFF) << 8 | ((x >> 7) & 0xFF))
}

/// ACD.EXE+29C06's key for the player's cell, `player_cell` an offset in the map ((y << 8) + x * 2): what AX
/// holds into `+006BE`, and out of it when no entry is the cell's.
pub fn cell_key(player_cell: u16) -> u16 {
    player_cell & 0xFF00 | (player_cell & 0xFF) >> 1
}

/// ACD.EXE+29C06: the text of the player's cell.
pub fn at_cell(level: &mut Level, player_cell: u16) -> Option<Found> {
    found_at(level, cell_key(player_cell))
}

/// `+006BE` as its callers run it: the entry of cell `key`, and `level_text_place` (DS:7C60) where it leaves it; a
/// riddle's parsed (`+0073A`).
fn found_at(level: &mut Level, key: u16) -> Option<Found> {
    let found = lookup(level, key)?;
    if found.kind == 4 {
        riddle_parsed(level, &found);
    } else if let Some(at) = placed(level, &found) {
        level.text_place = level.texts_offset.wrapping_add(at);
    }
    Some(found)
}

/// The riddle `+0073A` parsed last (DS:7C5E to DS:7C6A), its places offsets in the texts' page as `level_text_place`'s:
/// its question (from its second line; cleared once `+00550` asked it), its answers (its first `:` after the
/// question), WRONG's and CORRECT's replies (the line after each's `` ` `` line), and the locks a right and a wrong
/// answer open (the two numbers after its `^`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Riddle {
    pub text: u16,
    pub answers: u16,
    pub wrong: u16,
    pub right: u16,
    pub right_lock: u16,
    pub wrong_lock: u16,
}

/// `+0073A`: a riddle's text found (`^`): its two numbers (`+052BA`, blanks between), its question from past its first
/// line's CR (`riddle_text` and `level_text_place`), its answers from the first `:` after it (`repne scasb`, 10000
/// bytes at most); then to the text's 0, each `` ` ``: the byte before it made 0 in the texts (`text_zeros`, which
/// ends the reply before it and stops a later parse there), its line skipped, and the place after it CORRECT's reply
/// (a `` `C ``) or WRONG's.
fn riddle_parsed(level: &mut Level, found: &Found) {
    let mut memory = level_memory(level);
    let mut zeros = level_zeros(level, &memory);
    let value = level.texts.get(2 * found.entry + 1).copied().unwrap_or(0);
    let byte = |memory: &[u8], at: usize| memory.get(at).copied().unwrap_or(0);
    let offset = level.texts_offset;
    let mut si = place(&memory, usize::from(value & 0xFF)) + 1;
    let (right_lock, end) = number_at(&memory, si);
    si = end;
    while byte(&memory, si) <= b' ' && si < memory.len() {
        si += 1;
    }
    let (wrong_lock, end) = number_at(&memory, si);
    si = end;
    while byte(&memory, si.wrapping_sub(1)) != b'\r' && si < memory.len() {
        si += 1;
    }
    let mut riddle = Riddle { text: offset.wrapping_add(si as u16), right_lock, wrong_lock, ..level.riddle };
    level.text_place = riddle.text;
    let mut di = si;
    for _ in 0..10000 {
        let b = byte(&memory, di);
        di += 1;
        if b == b':' {
            break;
        }
    }
    di -= 1;
    riddle.answers = offset.wrapping_add(di as u16);
    while di < memory.len() && byte(&memory, di) != 0 {
        if byte(&memory, di) != b'`' {
            di += 1;
            continue;
        }
        if let Some(b) = memory.get_mut(di - 1) {
            *b = 0;
        }
        if !zeros.contains(&((di - 1) as u16)) {
            zeros.push((di - 1) as u16);
        }
        let right = byte(&memory, di + 1) == b'C';
        while di < memory.len() && byte(&memory, di) != b'\r' {
            di += 1;
        }
        di += 1;
        let at = offset.wrapping_add(di as u16);
        if right {
            riddle.right = at;
        } else {
            riddle.wrong = at;
        }
    }
    level.riddle = riddle;
    level.text_zeros = Some(zeros);
}

/// `+052BA` at `at`: a number (`number`) and where its digits end.
fn number_at(memory: &[u8], at: usize) -> (u16, usize) {
    let rest = memory.get(at..).unwrap_or(&[]);
    let sign = usize::from(matches!(rest.first(), Some(b'-' | b'+')));
    let digits = rest.iter().skip(sign).take_while(|b| b.is_ascii_digit()).count();
    (number(rest), at + sign + digits)
}

/// The level's texts as their page holds them (`memory`), with the bytes `+0073A` made 0.
pub fn level_memory(level: &Level) -> Vec<u8> {
    let mut memory = memory(level.inf_key());
    for at in level_zeros(level, &memory) {
        if let Some(b) = memory.get_mut(usize::from(at)) {
            *b = 0;
        }
    }
    memory
}

/// The texts' bytes `+0073A` made 0: the port's own since the texts were read; after a transplant (none known), the
/// ones the last riddle parsed (`riddle_answers`) made, each before a `` ` `` from its answers to its text's 0. The
/// texts are read again at each level's load (+0EE13), and the riddle's fields stay as another level's parse left
/// them: answers not at a `:` of these texts (where `+0073A` always leaves them) were another level's, and made no 0
/// in these.
fn level_zeros(level: &Level, memory: &[u8]) -> Vec<u16> {
    if let Some(zeros) = &level.text_zeros {
        return zeros.clone();
    }
    let mut at = usize::from(level.riddle.answers.wrapping_sub(level.texts_offset));
    if level.riddle.answers == 0 || memory.get(at) != Some(&b':') {
        return Vec::new();
    }
    let mut zeros = Vec::new();
    while at < memory.len() && memory[at] != 0 {
        if memory[at] == b'`' && at > 0 {
            zeros.push((at - 1) as u16);
        }
        at += 1;
    }
    zeros
}

/// Where `+006BE` puts `level_text_place` for what it found, as an offset in the texts: an item 123's text
/// after its first line (+00727), a one-time message's past its `~` (+007C9), a message's (+007DA) (a riddle's
/// after its first line, +00766: `riddle_parsed`). The rest leave it as it was.
fn placed(level: &Level, found: &Found) -> Option<u16> {
    match found.kind {
        3 if found.number == 0x7B => message(level, found).map(|(at, _)| at),
        5 | 6 => message(level, found).map(|(at, _)| at),
        _ => None,
    }
}

/// ACD.EXE+006BE: the entry of `level_texts` that is cell `key` (y << 8 | x), the first of
/// `level_text_count`; none (CF) without one. Its value FFFFh is a text taken, a low byte FFh no text,
/// else the index of the level's text, whose first character says what it is: `+` an item and its number
/// (ACD.EXE+052BA), `^` a riddle, `~` a one-time message, anything else a message.
pub fn lookup(level: &Level, key: u16) -> Option<Found> {
    let count = usize::from(level.text_count);
    let entry = (0..count).find(|&i| level.texts.get(2 * i) == Some(&key))?;
    let value = level.texts.get(2 * entry + 1).copied().unwrap_or(0);
    let found = |kind, number| {
        Some(Found {
            kind,
            number,
            entry,
        })
    };
    if value == 0xFFFF {
        return found(1, 0);
    }
    if value & 0xFF == 0xFF {
        return found(2, 0);
    }
    let texts = level_texts(level.inf_key());
    let text = texts
        .get(usize::from(value & 0xFF))
        .map_or(&[][..], Vec::as_slice);
    match text.first() {
        Some(b'+') => found(3, number(&text[1..])),
        Some(b'^') => found(4, 0),
        Some(b'~') => found(5, 0),
        _ => found(6, 0),
    }
}

/// ACD.EXE+052BA: a number, `-` or `+` before its digits, to the first byte that isn't one.
fn number(text: &[u8]) -> u16 {
    let (negative, digits) = match text.first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let n = digits
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .fold(0u16, |n, b| {
            n.wrapping_mul(10).wrapping_add(u16::from(b - b'0'))
        });
    if negative { n.wrapping_neg() } else { n }
}

/// The texts of the level whose MIF is `mif_name` (`level_file_name`, NUL-ended): its INF's, in order.
fn level_texts(mif_name: &[u8]) -> Vec<Vec<u8>> {
    static KEPT: OnceLock<Mutex<BTreeMap<Vec<u8>, Vec<Vec<u8>>>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let mut kept = kept.lock().expect("the level texts' lock");
    kept.entry(mif_name.to_vec())
        .or_insert_with(|| texts(&level_inf(mif_name)))
        .clone()
}

/// The level's texts as the INF loader keeps them in EMS from `texts_offset` (+0EE13), cached by the MIF.
pub fn memory(mif_name: &[u8]) -> Vec<u8> {
    static KEPT: OnceLock<Mutex<BTreeMap<Vec<u8>, Vec<u8>>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let mut kept = kept.lock().expect("the level texts' lock");
    kept.entry(mif_name.to_vec())
        .or_insert_with(|| memory_of(&level_inf(mif_name)))
        .clone()
}

/// `+0F1DE`: past blanks and `#` comments (to their CR), to the next byte that is neither.
fn skip_blank(inf: &[u8], mut at: usize) -> usize {
    while let Some(&b) = inf.get(at) {
        if b == b'#' {
            while inf.get(at).is_some_and(|&b| b != b'\r') {
                at += 1;
            }
        } else if b > b' ' {
            break;
        } else {
            at += 1;
        }
    }
    at
}

/// The `@TEXT` section as `+0EE13` stores it: each line of a text with its CR (its LF and blank lines left
/// out), the text's last CR made 0 by the next `*` line, an empty text a 0, and a 0 at the section's end.
/// The first line after a `*` line starts past its blanks (`+0F204`).
fn memory_of(inf: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let Some(start) = inf
        .windows(5)
        .position(|w| w.eq_ignore_ascii_case(b"@TEXT"))
    else {
        return out;
    };
    let to_line_end = |at: usize| {
        inf[at..]
            .iter()
            .position(|&b| b == b'\r')
            .map_or(inf.len(), |p| at + p)
    };
    let mut at = skip_blank(inf, to_line_end(start));
    loop {
        let Some(&b) = inf.get(at) else {
            out.push(0);
            break;
        };
        match b {
            b'@' => {
                out.push(0);
                break;
            }
            b'*' => {
                if let Some(last) = out.last_mut() {
                    *last = 0;
                }
                at = skip_blank(inf, to_line_end(at));
                if inf.get(at) == Some(&b'*') {
                    out.push(0);
                }
            }
            b'\r' => at += 2,
            b'\n' => at += 1,
            _ => {
                let end = to_line_end(at);
                out.extend_from_slice(&inf[at..end]);
                out.push(b'\r');
                at = end + 2;
            }
        }
    }
    out
}

/// `+006F9`: where text `index` starts in the texts: past `index` of them, each to its 0, a text starting
/// with ` continuing the one before.
pub fn place(memory: &[u8], index: usize) -> usize {
    let mut at = 0;
    for _ in 0..index {
        loop {
            while memory.get(at).is_some_and(|&b| b != 0) {
                at += 1;
            }
            at += 1;
            if memory.get(at) != Some(&b'`') {
                break;
            }
        }
    }
    at
}

/// The cell's message as `+00628` takes it from a found text: where it starts in the texts (past a
/// one-time message's `~`; an item 123's after its first line) and its height (`+0065C`: 10, and 10 a CR to
/// one before a line starting with `:`, or the text's 0).
pub fn message(level: &Level, found: &Found) -> Option<(u16, u16)> {
    let memory = level_memory(level);
    let value = level.texts.get(2 * found.entry + 1).copied().unwrap_or(0);
    let mut at = place(&memory, usize::from(value & 0xFF));
    match found.kind {
        // A riddle's question, where `+0073A` left `level_text_place`.
        4 => at = usize::from(level.text_place.wrapping_sub(level.texts_offset)),
        5 if memory.get(at) == Some(&b'~') => at += 1,
        3 => {
            while memory.get(at).is_some_and(|&b| b != b'\r') {
                at += 1;
            }
            at += 1;
        }
        6 | 5 => {}
        _ => return None,
    }
    Some((at as u16, height_in(&memory, at)))
}

/// `+005B5`'s rows: the row of the last line a message drawn from `at` (an offset in the level's texts) at row `top`
/// draws, its lines 10 apart to its 0 or a line starting with `:` (`text_row`, DS:ADB8, as `+05368` leaves it);
/// none if it draws no line.
pub fn message_last_row(level: &Level, at: u16, top: u16) -> Option<u16> {
    let memory = level_memory(level);
    let mut at = usize::from(at);
    let mut y = top;
    let mut last = None;
    loop {
        loop {
            let b = memory.get(at).copied().unwrap_or(0);
            at += 1;
            match b {
                b':' if at >= 2 && matches!(memory.get(at - 2), Some(0) | Some(b'\r')) => return last,
                b'%' => at += 3,
                0 => return Some(y),
                b'\r' => break,
                _ => {}
            }
        }
        last = Some(y);
        y = y.wrapping_add(10);
    }
}

/// `+0065C`: a message's height from where it starts in the level's texts (an offset in them).
pub fn height(level: &Level, at: u16) -> u16 {
    height_in(&level_memory(level), usize::from(at))
}

fn height_in(memory: &[u8], at: usize) -> u16 {
    let mut height = 10u16;
    let mut p = at;
    while let Some(&b) = memory.get(p) {
        p += 1;
        if b == 0 {
            break;
        }
        if b == b'\r' {
            height += 10;
            if memory.get(p) == Some(&b':') {
                break;
            }
        }
    }
    height
}

/// The INF the `level`th `LEVL`'s INFO names (the MIF by its NUL-ended name): `read_level_chunks` reads the INFO of
/// the level it reads into DS:E2BE (`+0EA7B`), a MIF entered at a level past its first (MHDR's +18, the Crystal
/// Tower's 3) naming that level's. None where the MIF has none (a town's base map, read before a level is: the INF
/// is the place's own).
pub fn info_name(mif_name: &[u8], level: u8) -> String {
    match game_file(&name(mif_name)) {
        Ok(mif) => info_of_level(&mif, usize::from(level)).unwrap_or_default(),
        Err(e) => {
            crate::unported(&format!("the level's MIF: {e}"));
            String::new()
        }
    }
}

/// The INF of the level whose MIF is `mif_name` (NUL-ended): the one its `INFO` chunk names, decrypted; or an INF by
/// its own name (a town's, DS:CB84's). None where there is none to read.
pub fn level_inf(mif_name: &[u8]) -> Vec<u8> {
    let own = name(mif_name);
    let inf = if own.to_ascii_lowercase().ends_with(".inf") { own } else { info_name(mif_name, 0) };
    if inf.is_empty() {
        crate::unported("a level's INF where there is none (no level read yet, or a MIF without INFO)");
        return Vec::new();
    }
    game_file(&inf).unwrap_or_else(|e| panic!("the level's INF: {e}"))
}

/// The `n`th of NUL-ended names one after another at an image place (`+16EDF`).
pub fn nth_text(at: u32, n: usize) -> String {
    let mut at = nth_place(at, n);
    let mut name = Vec::new();
    while program().bytes(at, 1)[0] != 0 {
        name.push(program().bytes(at, 1)[0]);
        at += 1;
    }
    String::from_utf8_lossy(&name).into_owned()
}

/// `+16EC5`: where the n-th of the NUL-ended texts from `at` starts.
pub fn nth_place(mut at: u32, n: usize) -> u32 {
    for _ in 0..n {
        while program().bytes(at, 1)[0] != 0 {
            at += 1;
        }
        at += 1;
    }
    at
}

/// A NUL-ended name.
pub fn name(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect()
}

/// The INF a MIF's `level`th `LEVL` chunk's `INFO` names (chunks of a 4-byte tag and a u16 length).
fn info_of_level(mif: &[u8], level: usize) -> Option<String> {
    let chunks = |bytes: &[u8]| {
        let mut out = Vec::new();
        let mut at = 0;
        while at + 6 <= bytes.len() {
            let len = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
            let body = bytes
                .get(at + 6..at + 6 + len)
                .unwrap_or(&bytes[at + 6..])
                .to_vec();
            out.push((bytes[at..at + 4].to_vec(), body));
            at += 6 + len;
        }
        out
    };
    let levl = chunks(mif).into_iter().filter(|(tag, _)| tag == b"LEVL").nth(level)?.1;
    chunks(&levl)
        .into_iter()
        .find(|(tag, _)| tag == b"INFO")
        .map(|(_, body)| name(&body))
}

/// The numbers of an INF's texts (`*TEXT n`), in their order in its `@TEXT` section (`+0EE4B`).
pub fn numbers(inf: &[u8]) -> Vec<u8> {
    let mut numbers = Vec::new();
    let mut section = false;
    for line in inf.split(|&b| b == b'\n').map(<[u8]>::trim_ascii_end) {
        match line.first() {
            Some(b'@') => section = line.eq_ignore_ascii_case(b"@TEXT"),
            Some(b'*') if section => {
                let word = line.iter().position(|&b| b <= b' ').unwrap_or(line.len());
                let digits = line[word..].trim_ascii_start().iter().take_while(|b| b.is_ascii_digit());
                numbers.push(digits.fold(0u8, |n, b| n.wrapping_mul(10).wrapping_add(b - b'0')));
            }
            _ => {}
        }
    }
    numbers
}

/// An INF's texts: each `*TEXT`'s lines in its `@TEXT` section, to the next `*` or `@` line, in their
/// order there.
fn texts(inf: &[u8]) -> Vec<Vec<u8>> {
    let mut texts: Vec<Vec<u8>> = Vec::new();
    let mut section = false;
    let mut current: Option<Vec<u8>> = None;
    for line in inf
        .split(|&b| b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
    {
        if line.starts_with(b"@") || line.starts_with(b"*") {
            texts.extend(current.take());
            if line.starts_with(b"@") {
                section = line.eq_ignore_ascii_case(b"@TEXT");
            } else if section && line.len() >= 5 && line[1..5].eq_ignore_ascii_case(b"TEXT") {
                current = Some(Vec::new());
            }
            continue;
        }
        if let Some(text) = current.as_mut().filter(|_| !line.is_empty()) {
            text.extend_from_slice(line);
            text.extend_from_slice(b"\r\n");
        }
    }
    texts.extend(current);
    texts
}

/// A file of the game as its opener finds it: in the game's folder, else a member of GLOBAL.BSA
/// (ACD.EXE+06A61), decrypted when its extension is one of two (ACD.EXE+069F1, ACD.EXE+0683A).
pub fn game_file(name: &str) -> Result<Vec<u8>, String> {
    if let Ok(bytes) = file(name) {
        return Ok(bytes);
    }
    let (bsa, members) = archive().as_ref().map_err(String::clone)?;
    let Some(member) = members.get(&name.to_ascii_uppercase()) else {
        return Err(format!(
            "{name}: neither in the game's folder nor in GLOBAL.BSA"
        ));
    };
    let mut bytes = bsa
        .get(member.clone())
        .ok_or("a member past GLOBAL.BSA's end")?
        .to_vec();
    if encrypted(name) {
        let key = program().bytes(KEY, 8);
        for (i, b) in bytes.iter_mut().enumerate() {
            *b ^= (i as u8).wrapping_add(key[i & 7]);
        }
    }
    Ok(bytes)
}

/// GLOBAL.BSA and where each of its members is, by its name in capitals: the first of a name, as the original's search
/// finds it.
type Archive = (Vec<u8>, HashMap<String, std::ops::Range<usize>>);

/// The archive, read once: the original keeps it open, and reading its 16 MB for each member, or going through its 2,500
/// names, would be time the port needn't take.
fn archive() -> &'static Result<Archive, String> {
    static BSA: OnceLock<Result<Archive, String>> = OnceLock::new();
    BSA.get_or_init(|| {
        let bsa = file(ARCHIVE)?;
        let count = usize::from(u16::from_le_bytes([bsa[0], bsa[1]]));
        let directory = bsa
            .len()
            .checked_sub(count * 18)
            .ok_or("GLOBAL.BSA is shorter than its directory")?;
        let mut members = HashMap::new();
        let mut offset = 2;
        for entry in bsa[directory..].chunks_exact(18) {
            let size = u32::from_le_bytes([entry[14], entry[15], entry[16], entry[17]]) as usize;
            let name = self::name(&entry[..12]).to_ascii_uppercase();
            members.entry(name).or_insert(offset..offset + size);
            offset += size;
        }
        Ok((bsa, members))
    })
}

/// Whether a member's extension (its last three characters) is one of the two encrypted.
fn encrypted(name: &str) -> bool {
    let tail = name
        .as_bytes()
        .get(name.len().saturating_sub(3)..)
        .unwrap_or(&[]);
    program()
        .bytes(ENCRYPTED, 8)
        .chunks(4)
        .any(|ext| self::name(ext).as_bytes().eq_ignore_ascii_case(tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inf_s_texts_are_its_text_section_s() {
        let inf = b"@FLOORS\r\n*BOXCAP 0\r\nfloora.set\r\n\r\n@TEXT\r\n*TEXT 0\r\n+10\r\n*TEXT 1\r\n~You wake.\r\nIt is dark.\r\n\r\n";
        assert_eq!(
            texts(inf),
            [
                b"+10\r\n".to_vec(),
                b"~You wake.\r\nIt is dark.\r\n".to_vec()
            ]
        );
        assert_eq!(
            (number(b"10\r\n"), number(b"-3"), number(b"+7x")),
            (10, 0xFFFD, 7)
        );
    }

    #[test]
    fn the_texts_are_kept_as_the_loader_keeps_them() {
        let inf = b"@TEXT\r\n*TEXT 0\r\n+10\r\n*TEXT 1\r\n~One\r\nTwo\r\n\r\n*TEXT 2\r\n*TEXT 3\r\n`more\r\n@SOUND";
        assert_eq!(numbers(inf), [0, 1, 2, 3]);
        let m = memory_of(inf);
        assert_eq!(m, b"+10\0~One\rTwo\0\0`more\r\0".to_vec());
        assert_eq!((place(&m, 1), place(&m, 2)), (4, 13));
        assert_eq!(place(&m, 3), 21, "past text 2 and the one continuing it");
    }

    #[test]
    fn a_mif_names_its_inf() {
        let levl = |inf: &[u8]| {
            let body = [&b"NAME"[..], &[2, 0], b"ab", b"INFO", &[6, 0], inf].concat();
            [&b"LEVL"[..], &(body.len() as u16).to_le_bytes(), &body].concat()
        };
        let mif = [&b"MHDR"[..], &[1, 0], &[0], &levl(b"x.inf\0"), &levl(b"y.inf\0")].concat();
        assert_eq!(info_of_level(&mif, 0).as_deref(), Some("x.inf"));
        // A level past the first names its own (the Crystal Tower, entered at its 3).
        assert_eq!(info_of_level(&mif, 1).as_deref(), Some("y.inf"));
    }
}

/// The level's sounds by number (its INF's `@SOUND`: a VOC and its number a line, which the loader at
/// ACD.EXE+23DB7 loads in order and DS:C867 maps the numbers to), read once.
pub fn level_sounds(mif_name: &[u8]) -> &'static std::collections::BTreeMap<u8, String> {
    static SOUNDS: std::sync::Mutex<
        std::collections::BTreeMap<Vec<u8>, &'static std::collections::BTreeMap<u8, String>>,
    > = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let mut levels = SOUNDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    levels
        .entry(mif_name.to_vec())
        .or_insert_with(|| Box::leak(Box::new(sounds(&level_inf(mif_name)))))
}

/// An INF's `@SOUND` section: each line a VOC and its number.
fn sounds(inf: &[u8]) -> std::collections::BTreeMap<u8, String> {
    let text = String::from_utf8_lossy(inf);
    let mut in_section = false;
    let mut out = std::collections::BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('@') {
            in_section = line.eq_ignore_ascii_case("@SOUND");
            continue;
        }
        let mut words = line.split_whitespace();
        if let (true, Some(name), Some(number)) = (in_section, words.next(), words.next())
            && let Ok(number) = number.parse::<u8>()
        {
            out.insert(number, name.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod sound_tests {
    #[test]
    fn an_inf_s_sounds_are_named_by_number() {
        let inf = b"@FLATS\r\nx.img\r\n@SOUND\r\narrowfr.voc 2\r\ndirtl.voc 0\r\n\r\n@TEXT\r\n*TEXT 0\r\n";
        let sounds = super::sounds(inf);
        assert_eq!(
            (
                sounds.get(&0).map(String::as_str),
                sounds.get(&2).map(String::as_str)
            ),
            (Some("dirtl.voc"), Some("arrowfr.voc"))
        );
        assert_eq!(sounds.len(), 2);
    }
}
