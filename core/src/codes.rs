//! The codes of a template's text (`+2DA2A`, `+2DA2E`): each `%` and the code after it (the trie, `+2DB0C`:
//! `template::code_handler`) is replaced by its handler's text, and the text is looked at again from where the code
//! was, so a handler's text with codes of its own (a nested template's, a list's `of %cn2`) has them filled too. The
//! engine keeps the random generator's seed and puts it back (its handlers' draws leave the game's as it was); it
//! runs while its depth (3276:7307) is at most 1. A handler reads its job's record (`+2EAA3`: DS:0F3E's while its
//! state and DS:8A56 say so, else DS:0F72's, the job offered), the player's, the place's, or a list of the image's
//! texts; `+1214B` makes a name from NAMECHNK.DAT's chunks.

use rrc_runtime::Tick;
use rrc_runtime::original::program;
use serde::{Deserialize, Serialize};

use crate::template::code_handler;
use crate::{Arena, unported};

/// The data segment, and the codes' segment (3276h).
const DS: u32 = 0x3BA00;
const SEG: u32 = 0x32760;

/// The lists the handlers read (`+16EC5`'s n-th of NUL-ended texts).
/// DS:2F06 the provinces' people, DS:2B94 the races, DS:8A1B the location's kinds ("city-state", ...).
const PEOPLES: u32 = DS + 0x2F06;
const RACES: u32 = DS + 0x2B94;
const PLACE_KINDS: u32 = DS + 0x8A1B;
/// 3276:4A58: the jobs' items, ten a destination's kind.
const ITEMS: u32 = SEG + 0x4A58;
/// 3276:4931: a person's relation ("eldest son", ...).
const RELATIONS: u32 = SEG + 0x4931;
/// 3276:7545, 754F, 755A: he, him, his (each "he", "she", "it").
const PRONOUNS: [u32; 3] = [SEG + 0x7545, SEG + 0x754F, SEG + 0x755A];
/// 3276:7615: the factions ("The UnderKing", ..., "The Mages Guild", "The Blades").
const FACTIONS: u32 = SEG + 0x7615;
/// The titles of a place's ruler (DS:33CB a man's: Lord, Duke, ..., Emperor; DS:33F5 a woman's), the emperor's
/// name (DS:8A0E "Uriel Septim"), war or peace (3276:73AC), a job's kind's word (3276:75A4).
const TITLES: [u32; 2] = [DS + 0x33CB, DS + 0x33F5];
const EMPEROR: u32 = DS + 0x8A0E;
const STATES: u32 = SEG + 0x73AC;
const JOB_KINDS: u32 = SEG + 0x75A4;
/// The Imperial province.
const IMPERIAL: u8 = 8;
/// Where `+1BCB4`'s text is in its segment (DS:6E55, 1770h in every run), and where the province's record read last
/// is in the data segment (DS:1429).
const TEXT_AT: u16 = 0x1770;
const PROVINCE_RECORD_AT: u16 = 0x1429;
/// 3276:72FB "%qf".
const QF: u32 = SEG + 0x72FB;
/// `%tl`'s parts: a tavern's (3276:3CB6 colours, 3D5D on the water's nouns, 3DF7 inland's), a store's (3F71, 403E),
/// a temple's (3E81 its order, then 3EAC, 3EE9, 3F28 by it).
const TAVERN_FIRST: u32 = SEG + 0x3CB6;
const TAVERN_WATER: u32 = SEG + 0x3D5D;
const TAVERN_INLAND: u32 = SEG + 0x3DF7;
const STORE_FIRST: u32 = SEG + 0x3F71;
const STORE_SECOND: u32 = SEG + 0x403E;
const TEMPLE_ORDER: u32 = SEG + 0x3E81;
const TEMPLE_NAMES: [u32; 3] = [SEG + 0x3EAC, SEG + 0x3EE9, SEG + 0x3F28];
/// The locations on the water (DS:47E2, 3Ah ids).
const ON_WATER: u32 = DS + 0x47E2;
/// `%ds`'s text (3276:7388), and the code it blanks a part with (3276:7308 "%non").
const DESCRIBED: u32 = SEG + 0x7388;
const NONE: &[u8] = b"%non";
/// `+2EAC5`'s lists: a count of texts for both, a count for each gender, then the texts (3276:73B6 `%adv`, 73FF
/// `%adj`, 7453 `%des`, 7499 `%pre`, 74E9 `%suf`).
const ADV: u32 = SEG + 0x73B6;
const ADJ: u32 = SEG + 0x73FF;
const DES: u32 = SEG + 0x7453;
const PRE: u32 = SEG + 0x7499;
const SUF: u32 = SEG + 0x74E9;
/// `%oth`'s templates by the province (DS:8A60, words).
const OTHERS: u32 = DS + 0x8A60;
/// The player's record: its race (DS:01A8) and gender (DS:01AB); its name DS:01AD (`player_name`).
const RACE: usize = 0x01A8;
const GENDER: usize = 0x01AB;
/// The engine's runs and their rounds at most (a handler's text that brought its own code back would not end).
const ROUNDS: usize = 2000;

/// What a text's codes read beyond the game's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct Codes {
    /// `+2EAA3`'s record: DS:0F72's, the job offered or the one a rumor found; with DS:8A56 1 and the kept job's state
    /// with its bit 0, DS:0F3E's (`Jobs::done`) instead.
    pub job: Option<Vec<u8>>,
    /// DS:CB5E: the citizen's record (`%oc`, `%do`).
    pub record: u16,
    /// Within `+1A9F9` (a job's offer, its answer, a job done's text): DS:8A56 0 while it runs.
    pub offers: bool,
}

/// The engine's own globals, which its handlers set and read across texts: 3276:7387 the gender the pronouns are
/// of (`%g`), DS:8A52 and 8A54 a name's seeds (`%tl` sets them, `%n` reads them).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub gender: u8,
    pub seeds: (u16, u16),
    /// DS:8A57: the seed `%ds` left, which the next `%tem` without its temple takes (FFFFFFFFh none).
    #[serde(default)]
    pub described: Option<u32>,
    /// DS:6D49: the name a job's dungeon was given at its offer (`+27B7A` with 1), which `%ta` and `%tan` give.
    #[serde(default)]
    pub dungeon_name: Vec<u8>,
    /// DS:1248 as `%o` and `%tg` are meant to write it, for `%qf`: none writes it but with quirk
    /// `faction_codes_write_segment_3276` fixed (0, the program's).
    #[serde(default)]
    pub faction_seed: u32,
}

/// The actors' records in the data segment (`actors`, DS:0AB3), 28 bytes each, as a citizen's record names them.
const ACTOR_RECORDS: u16 = 0x0AB3;
const ACTOR_RECORD: u16 = 28;

/// `+2EBB3`: faction `n`'s name (3276:7615's n-th; 7 3276:72FB's text, "%qf") and where it is, as SI is left.
fn faction(n: u16) -> (Vec<u8>, u32) {
    let at = if n == 7 { QF } else { crate::texts::nth_place(FACTIONS, usize::from(n)) };
    (text_at(at), at)
}

/// `+16EC5`'s n-th text from `at`, to its NUL.
fn nth(at: u32, n: usize) -> Vec<u8> {
    let at = crate::texts::nth_place(at, n);
    text_at(at)
}

/// `+2DE41`: a date (`+01508`'s) to before its " in the year": from its second byte, the first `i` followed by
/// "n th", cut at the byte before it.
fn without_year(mut date: Vec<u8>) -> Vec<u8> {
    let mut i = 1;
    while i < date.len() && !(date[i] == b'i' && date[i + 1..].starts_with(b"n th")) {
        i += 1;
    }
    date.truncate(i.saturating_sub(1));
    date
}

/// The text at an image place, to its NUL.
fn text_at(mut at: u32) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let b = program().bytes(at, 1)[0];
        if b == 0 {
            return out;
        }
        out.push(b);
        at += 1;
    }
}

fn byte(r: &[u8], at: usize) -> u8 {
    r.get(at).copied().unwrap_or(0)
}

fn word(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([byte(r, at), byte(r, at + 1)])
}

fn dword(r: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([byte(r, at), byte(r, at + 1), byte(r, at + 2), byte(r, at + 3)])
}

/// A temple's name (`%tl`'s and `%tem`'s): its order (3276:3E81's `dl`-th) and its name of the order's list
/// (3EAC, 3EE9, 3F28; past them, the texts after the order's own) by `dh`.
fn temple_name(dl: u8, dh: u8) -> Vec<u8> {
    let dl = usize::from(dl);
    let mut out = nth(TEMPLE_ORDER, dl);
    let list = match TEMPLE_NAMES.get(dl) {
        Some(&l) => l,
        None => crate::texts::nth_place(TEMPLE_ORDER, dl + 1),
    };
    out.extend(nth(list, usize::from(dh)));
    out
}

/// `%en` read outside an equipment store: `+2DFFC` pushes DS and pops it in one alone, so its return takes DX's push below
/// as its address and never comes back (quirk `store_name_stack_kept`; the port says so and goes on); fixed, it does.
fn store_named_outside() {
    if rrc_runtime::keeps("store_name_stack_kept") {
        unported("a store's name outside a store: the original's return goes astray (store_name_stack_kept)");
    }
}

/// A store's name (`%en`'s, `+1FF66`'s): its first part (3276:3F71's `dl`-th), a space, its second (403E's `dh`-th).
pub(crate) fn store_name(dl: u8, dh: u8) -> Vec<u8> {
    let mut out = nth(STORE_FIRST, usize::from(dl));
    out.push(b' ');
    out.extend(nth(STORE_SECOND, usize::from(dh)));
    out
}

/// `+157F1`: the entry of a town's list whose cell is the door's (DS:0FD2, its low byte halved), among the
/// first `count`.
fn find_door(list: &[[u8; 4]], count: u16, door: u16) -> Option<[u8; 4]> {
    let cell = (door & 0xFF00) | ((door & 0xFF) >> 1);
    list.iter().take(usize::from(count)).find(|e| u16::from_le_bytes([e[0], e[1]]) == cell).copied()
}

/// The town's lists' segment (`store_list`, DS:1008: @6B25h:0180, the taverns' at its start; allocated at the
/// start-up, the same in every run).
const LISTS_SEGMENT: u32 = 0x6B25;

impl Arena {
    /// Words written at `offset` in the town's lists' segment by code that left DS there (quirk
    /// `store_name_cell_written_far`): where they fall in the level's map (DOS's block, `level.map_segment`: 6D5Eh after
    /// the character sheet, so 6B25h:8A52 is its words 13153 and 13154), its words; elsewhere nothing (the map at
    /// 73DFh, as the village's store is first entered: the memory before it, where the map read back after the sheet
    /// goes, which nothing reads until that read writes it: sessions buy and sell).
    fn lists_segment_written(&mut self, offset: u32, words: &[u16]) {
        let at = (LISTS_SEGMENT * 16 + offset).checked_sub(u32::from(self.level.map_segment) * 16);
        let index = at.filter(|b| b % 2 == 0).map(|b| (b / 2) as usize);
        if let Some(place) = index.and_then(|i| self.map.as_mut().and_then(|map| map.get_mut(i..i + words.len()))) {
            place.copy_from_slice(words);
        }
    }
}

/// `find_door`'s entry as the original reads it, its list reached through its far pointer (`lds si,[1AB5h]`, 1008h,
/// 1004h: one block, the taverns' list at its start, the temples' at +100h, the stores' at +180h): with no entries
/// the list's first (`jcxz`); not found SI 0, so the block's first four bytes, the taverns' first entry (buy's block:
/// 6B25h:0000, the stores' at 6B25h:0180). Only the first `count` entries are searched, though the list holds every
/// door found (quirk `door_past_its_list_count`; fixed, all of them).
pub(crate) fn door_entry(lists: &crate::places::TownLists, list: &[[u8; 4]], count: u16, door: u16) -> [u8; 4] {
    let count = match rrc_runtime::keeps("door_past_its_list_count") {
        true => count,
        false => list.len() as u16,
    };
    if count == 0 {
        return list.first().copied().unwrap_or_default();
    }
    find_door(list, count, door).unwrap_or_else(|| match lists.taverns.first() {
        Some(&first) => first,
        None => {
            unported("a door not in its town's list, the block's start without a tavern (ACD.EXE+157FC)");
            [0; 4]
        }
    })
}

/// `+1214B`: a name made from NAMECHNK.DAT's lists of chunks (each its size, a word with itself, then a count and
/// its NUL-ended chunks), on its own seed (the game's kept): a race below 8 skips the races before (DS:3985's
/// counts) and takes its first name's chunks (a man's two lists, a woman's the next two), a space and its last
/// name's (`+12280`; a Nord's with "sen" after, DS:398D; a Redguard's `+122AD`: three, then a fourth by a draw of 75
/// in 100 and a woman's one more); races 8 to 10h, 11h to 15h and above (monsters' and lords') their own lists.
pub fn generated_name(race: u8, female: bool, seed: u32) -> Vec<u8> {
    let Ok(file) = crate::texts::game_file("NAMECHNK.DAT") else {
        unported("a name made without NAMECHNK.DAT (ACD.EXE+1214B)");
        return Vec::new();
    };
    let mut random = crate::random::Random { seed, ..Default::default() };
    let mut name = Names { file: &file, at: 0, out: Vec::new() };
    let counts = program().bytes(DS + 0x3985, 8);
    let r = u16::from(race);
    if r <= 7 {
        let skipped: u16 = counts[..usize::from(r)].iter().map(|&c| u16::from(c)).sum();
        name.skip(skipped);
        match race {
            1 => {
                for _ in 0..3 {
                    name.pick(&mut random);
                }
                let mut more = 0;
                if random.range(0, 100) <= 0x4B {
                    more += 1;
                } else {
                    name.skip(1);
                }
                if female {
                    more += 1;
                }
                for _ in 0..more {
                    name.pick(&mut random);
                }
            }
            _ => {
                if female {
                    name.skip(2);
                    name.pick(&mut random);
                    name.pick(&mut random);
                } else {
                    name.pick(&mut random);
                    name.pick(&mut random);
                    name.skip(2);
                }
                name.out.push(b' ');
                name.pick(&mut random);
                name.pick(&mut random);
                if race == 2 {
                    name.out.extend(text_at(DS + 0x398D));
                }
            }
        }
    } else if r <= 0x10 {
        name.skip(0x2F);
        name.pick(&mut random);
        let mut more = 1;
        if random.range(0, 100) <= 0x4B {
            more += 1;
        } else {
            name.skip(1);
        }
        for _ in 0..more {
            name.pick(&mut random);
        }
    } else if r <= 0x15 {
        name.skip(0x32);
        name.pick(&mut random);
        let mut more = 1;
        if r == 0x15 {
            more += 1;
            name.skip(1);
        } else if random.range(0, 100) <= 0x4B {
            more += 1;
        } else {
            name.skip(1);
        }
        for _ in 0..more {
            name.pick(&mut random);
        }
    } else {
        name.skip(0x36);
        if r == 0x16 && random.range(0, 100) <= 0x19 {
            name.pick(&mut random);
            name.out.push(b' ');
        } else {
            name.skip(1);
        }
        for _ in 0..3 {
            name.pick(&mut random);
        }
    }
    name.out
}

/// NAMECHNK.DAT read from its start, list by list.
struct Names<'a> {
    file: &'a [u8],
    at: usize,
    out: Vec<u8>,
}

impl Names<'_> {
    /// `+1221E`: a list passed over (its size read, the rest skipped).
    fn skip(&mut self, n: u16) {
        for _ in 0..n {
            self.at += usize::from(word(self.file, self.at));
        }
    }

    /// `+12241`: a list read, a draw below its count, and that chunk added (its chunks counted past as the original
    /// does: the first one's first byte is passed over before its NUL is looked for, which only an empty first chunk
    /// would notice).
    fn pick(&mut self, random: &mut crate::random::Random) {
        let size = usize::from(word(self.file, self.at));
        let list = self.file.get(self.at + 2..self.at + size).unwrap_or(&[]);
        self.at += size;
        let count = byte(list, 0);
        let mut si = 1;
        let draw = random.range(0, u16::from(count));
        if draw != 0 {
            for _ in 0..draw {
                si += 1;
                while byte(list, si) != 0 {
                    si += 1;
                }
            }
            si += 1;
        }
        self.out.extend(list.get(si..).unwrap_or(&[]).iter().take_while(|&&b| b != 0));
    }
}

impl Arena {
    /// `+2DA2E`: `text`'s codes filled, the game's seed kept around them.
    pub(crate) fn codes_filled(&mut self, tick: &Tick, text: &[u8], codes: &Codes) -> Vec<u8> {
        let kept = self.random.seed;
        let mut text = text.to_vec();
        let mut at = 0;
        let mut rounds = 0;
        while let Some(i) = text[at..].iter().position(|&b| b == b'%') {
            rounds += 1;
            if rounds > ROUNDS {
                unported("a text whose codes don't end (ACD.EXE+2DA2E)");
                break;
            }
            let start = at + i;
            let Some((handler, used)) = code_handler(&text[start + 1..]) else {
                unported("a code that isn't a letter (ACD.EXE+2DB0C: past the trie)");
                at = start + 1;
                continue;
            };
            let end = start + 1 + used;
            match self.code(tick, handler, &text, end, codes) {
                Some((filled, end)) => {
                    let end = end.min(text.len());
                    text.splice(start..end, filled);
                    at = start;
                }
                None => {
                    unported(&format!("a template's code's text (ACD.EXE+{handler:05X})"));
                    at = start + 1;
                }
            }
        }
        self.random.seed = kept;
        text
    }

    /// `+2EB3C`'s DX past day 158h with SI the trie's (quirk `holiday_date_read_astray`): the word at DS:SI, SI
    /// DS:6E55's 1770h (where `+1BCB4` keeps its text, in [9030h]'s segment) plus the code's end in the text, which
    /// is the province's record read last (DS:1429, `province_loaded`) from 347h on.
    fn holiday_day_astray(&self, end: usize) -> Option<u16> {
        let at = usize::from(TEXT_AT - PROVINCE_RECORD_AT) + end;
        if at + 2 > crate::location::PROVINCE {
            unported("%nhd past day 344 in a text so long that DS:SI is past the province's record (ACD.EXE+2EB70)");
            return None;
        }
        let record = crate::location::province_record(self.games.slot, self.province_loaded)?;
        Some(u16::from_le_bytes([record[at], record[at + 1]]))
    }

    /// The handler at `handler` for the code ending at `end` in `text`: its text and where the text goes on.
    fn code(&mut self, tick: &Tick, handler: u32, text: &[u8], end: usize, codes: &Codes) -> Option<(Vec<u8>, usize)> {
        let next = text.get(end).copied().unwrap_or(0);
        // +2EAA3: DS:0F3E's kept job while DS:8A56 is 1 (but 0 within `+1A9F9`) and its state has bit 0, else the job.
        let done_kept = if codes.offers { 0 } else { self.jobs.done_kept };
        let kept_state = (u16::from_le_bytes([self.jobs.done[4], self.jobs.done[5]]) & 0xC0) >> 6;
        let done = self.jobs.done.clone();
        // With no job given, DS:0F72's record as it stands: the last job looked at, taken or blank (a bodyguard's `%nt`
        // outside a tavern: its names are the text's alone, which changes nothing the game does).
        let current = if codes.job.is_some() { Vec::new() } else { self.jobs.current() };
        let job = if done_kept <= 1 && kept_state & u16::from(done_kept) != 0 {
            Some(done.as_slice())
        } else {
            codes.job.as_deref().or(Some(current.as_slice()))
        };
        let filled = match handler {
            // %a: the job's reward (+18h) in decimal (+075B0).
            0x2DB99 => dword(job?, 0x18).to_string().into_bytes(),
            // %du and %ti: the job's days, its last minute less its time (+0Ch less +8) over 1440 (`+2DFAA`, `+2EA95`).
            0x2DFAA => {
                let job = job?;
                (dword(job, 0x0C).wrapping_sub(dword(job, 8)) / 0x5A0).to_string().into_bytes()
            }
            // %cn: (`%cn2`, the city nearest: `city_near`) the province's people's name outdoors in the
            // wilderness (world_flags2 & 200h), else the place's name inside (location_kind 4) or in a town
            // (world_flags & 4), else the province's people's.
            0x2DD11 => {
                if next == b'2' {
                    return self.city_near().map(|name| (name, end + 1));
                }
                let province = usize::from(self.location.province);
                if self.flags.world2 & 0x200 == 0 && (self.level.location_kind == 4 || self.flags.world & 4 != 0) {
                    self.location.name.iter().copied().take_while(|&b| b != 0).collect()
                } else {
                    nth(PEOPLES, province)
                }
            }
            // %ct: the place's kind.
            0x2DDE3 => nth(PLACE_KINDS, usize::from(self.location.kind)),
            // %da: the job's day (+0Ch, `+01508`) to before its " in the year" (`+2DE41`).
            0x2DE20 => without_year(crate::status::date_text(dword(job?, 0x0C))),
            // The next holiday's name (DS:3261's), today's skipped (`+2EB3C`: on one, the one after, past the
            // fifteenth the first).
            0x2E2F1 => {
                let i = match crate::places::next_holiday(self.clock.minutes) {
                    Ok(today) if today + 1 > 0x0E => 0,
                    Ok(today) => today + 1,
                    Err((next, _)) => next,
                };
                nth(DS + 0x3261, usize::from(i))
            }
            // The next holiday's date from tomorrow on (`+2EB3C` a day on: the day it is, else the next holiday's),
            // as the day's minutes in the first year (`+01508`) to before its " in the year" (`+2DE41`). Past day
            // 158h `+2EB3C` reads DX at an SI it never set (quirk `holiday_date_read_astray`): the trie's, the text's
            // place past the code.
            0x2E30E => {
                let tomorrow = self.clock.minutes.wrapping_add(0x5A0);
                let past_last = tomorrow % 0x7E900 / 0x5A0 > 0x158;
                let day = match crate::places::next_holiday(tomorrow) {
                    Ok(_) => (tomorrow % 0x7E900 / 0x5A0) as u16,
                    Err(_) if past_last && rrc_runtime::keeps("holiday_date_read_astray") => {
                        self.holiday_day_astray(end)?
                    }
                    Err((_, day)) => day,
                };
                without_year(crate::status::date_text(u32::from(day) * 0x5A0))
            }
            // %ds: who speaks, by the job's seed (+1Eh, the game's seed meanwhile).
            0x2DF33 => self.described(job?),
            0x2DC07 => self.listed(job?, ADV),
            0x2DC10 => self.listed(job?, ADJ),
            0x2DE86 => self.listed(job?, DES),
            0x2E5C6 => self.listed(job?, PRE),
            0x2E741 => self.listed(job?, SUF),
            // %nc: a name of the job's race (+25h >> 5), a man's, its seed the job's +1Eh and +8, +6 on its low word
            // and +2Fh on its low byte (past a tavern's record: the next one's +6). %dnl: its first word, one
            // without a space its last letter lost too (changes nothing: only the text drawn).
            0x2E286 | 0x2DEE5 => {
                let job = job?;
                self.codes_kept.gender = 0;
                let seed = dword(job, 0x1E).wrapping_add(dword(job, 0x08));
                let mut low = (seed as u16).wrapping_add(word(job, 0x06));
                low = (low & 0xFF00) | u16::from((low as u8).wrapping_add(byte(job, 0x2F)));
                let mut name = generated_name(byte(job, 0x25) >> 5, false, (seed & 0xFFFF_0000) | u32::from(low));
                if handler == 0x2DEE5 {
                    let cut = name.iter().position(|&b| b == b' ').unwrap_or(name.len().saturating_sub(1));
                    name.truncate(cut);
                }
                name
            }
            // %ef: a first name (to its space; none, the whole name), a man's of the province's names, the seed
            // DS:8A54 << 16 | 8A52 (as `%tl` set them).
            0x2DFC7 => {
                self.codes_kept.gender = 0;
                let (x, y) = self.codes_kept.seeds;
                let name = generated_name(self.location.province, false, u32::from(y) << 16 | u32::from(x));
                name.into_iter().take_while(|&b| b != b' ').collect()
            }
            // %di: a direction, the angle (`+01226`: `+0E06A`) from the cell DS:8A52, 8A54 (the place's, as `%en` or
            // `%nt` set them) to the player's (`moved_position` >> 7), 20h on, by 40h, the remainder of 8 its index
            // in 3276:7566's names (north, northeast, ... northwest: `+16EDF`).
            0x2DE8F => {
                let (x, y) = self.codes_kept.seeds;
                let angle = crate::combat::angle(x, y, self.moved.x >> 7, self.moved.y >> 7);
                nth(SEG + 0x7566, usize::from((angle.wrapping_add(0x20) >> 6) % 8))
            }
            // %n: a name of the province's names (DS:0A46): with no citizen (DS:CB5E FFFFh) a man's, the seed DS:8A52
            // << 16 | 8A54; a citizen's (DS:CB5E its record, an actor's: `actors` DS:0AB3, 28 bytes each, or the
            // flat the view picked) a woman's with its flags (+0Fh) & 1000h, the seed its +12h (`data`) & 7FFFh.
            0x2E211 => {
                let (female, seed) = if codes.record == 0xFFFF {
                    let (x, y) = self.codes_kept.seeds;
                    (false, u32::from(x) << 16 | u32::from(y))
                } else if codes.record == crate::clicks::PICKED {
                    // A town's person standing (`+1F790`): the view's picked record.
                    (self.picked.flags & 0x1000 != 0, u32::from(self.picked.data & 0x7FFF))
                } else {
                    let index = usize::from(codes.record.wrapping_sub(ACTOR_RECORDS) / ACTOR_RECORD);
                    let Some(actor) = self.actors.get(index).filter(|_| codes.record >= ACTOR_RECORDS) else {
                        unported("%n with a record that isn't an actor's (ACD.EXE+2E235)");
                        return None;
                    };
                    (actor.flags & 0x1000 != 0, u32::from(actor.data & 0x7FFF))
                };
                self.codes_kept.gender = u8::from(female);
                generated_name(self.location.province, female, seed)
            }
            // %fq: a first name (to its space) by the job's seed: a woman's when its low two bits are 0, the race
            // the job's +25h >> 5 (`+2EB76`, `+1214B`).
            0x2E0C1 => {
                let job = job?;
                let seed = dword(job, 0x1E);
                let female = seed & 3 == 0;
                self.codes_kept.gender = u8::from(female);
                let mut name = generated_name(byte(job, 0x25) >> 5, female, seed);
                // Cut at its space; a name without one (a Redguard's) loses its last letter, where the scan ends
                // (`dec di`): changes nothing: only the text drawn.
                let cut = name.iter().position(|&b| b == b' ').unwrap_or(name.len().saturating_sub(1));
                name.truncate(cut);
                name
            }
            // %g, %g2, %g3: he, him, his by the gender (2 at most).
            0x2E0FA => {
                let (list, end) = match next {
                    b'3' => (PRONOUNS[2], end + 1),
                    b'2' => (PRONOUNS[1], end + 1),
                    _ => (PRONOUNS[0], end),
                };
                let g = usize::from(self.codes_kept.gender.min(2));
                return Some((nth(list, g), end));
            }
            // %ne: the job's person's name: its race (+25h >> 5) and gender (+28h), a seed of the job's (+1Eh and
            // +8, then +6 and +26h on its low word).
            0x2E2C4 => {
                let job = job?;
                let gender = byte(job, 0x28);
                self.codes_kept.gender = gender;
                let seed = dword(job, 0x1E).wrapping_add(dword(job, 0x08));
                let low = (seed as u16).wrapping_add(word(job, 0x06)).wrapping_add(word(job, 0x26));
                let seed = (seed & 0xFFFF_0000) | u32::from(low);
                generated_name(byte(job, 0x25) >> 5, gender != 0, seed)
            }
            // %o: the job's faction (+22h; 7 "%qf").
            0x2E492 => {
                let job = job?;
                let n = word(job, 0x22);
                let (text, at) = faction(n);
                // +2E49C: the dwords at SI's +0, +8 and +2Ah summed into [1248h], with SI and DS as `+2EBB3` left
                // them (quirk `faction_codes_write_segment_3276`: the name's, in segment 3276h).
                let job = job.to_vec();
                self.faction_write(|kept| {
                    let p = program();
                    let at_name = |o: u32| u32::from_le_bytes(p.bytes(at + o, 4).try_into().unwrap_or([0; 4]));
                    if kept {
                        at_name(0).wrapping_add(at_name(8)).wrapping_add(at_name(0x2A))
                    } else {
                        dword(&job, 0).wrapping_add(dword(&job, 8)).wrapping_add(dword(&job, 0x2A))
                    }
                });
                text
            }
            // %omq: the job's item: ten a destination's kind (its flags >> 12), +6 among them.
            0x2E4E8 => {
                let job = job?;
                let kind = (word(job, 4) >> 12) as u8;
                let n = u16::from(kind.wrapping_mul(10)) + u16::from(byte(job, 6));
                nth(ITEMS, usize::from(n))
            }
            // %oth: a nested template's text, the province's (DS:8A60; the Imperial province's drawn of the eight),
            // its codes left to this engine (DS:101C FFh meanwhile).
            0x2E54B => {
                let mut province = u16::from(self.location.province);
                if province == 8 {
                    province = self.random.range(0, 8);
                }
                let key = program().u16s(OTHERS + 2 * u32::from(province), 1)[0];
                self.nested_template(key)
            }
            // %pcf, %pcn: the player's first name (to a space) and name; the gender the player's.
            0x2E59D | 0x2E5B9 => {
                self.codes_kept.gender = self.saved.engine_byte(GENDER);
                let name = self.player_name();
                if handler == 0x2E59D { name.into_iter().take_while(|&b| b != b' ').collect() } else { name }
            }
            // %r: the job's person's relation (+27h); the gender its (+28h).
            0x2E670 => {
                let job = job?;
                self.codes_kept.gender = byte(job, 0x28);
                nth(RELATIONS, usize::from(byte(job, 0x27)))
            }
            // %t: the place's ruler's title, by the place's seed (DS:0A52, its record's +30h): a woman's when its low
            // two bits are 0 (`+2EB76`); the Emperor in the Imperial province, a city-state's King, a village's Lord,
            // a town's drawn of Duke to Prince (`+2EB87`, the seed kept).
            0x2E767 => {
                let kept = self.random.seed;
                let seed = self.place_seed(0);
                self.random.seed = seed;
                let female = seed & 3 == 0;
                self.codes_kept.gender = u8::from(female);
                let title = self.ruler_title(female, self.location.kind);
                self.random.seed = kept;
                title
            }
            // %tq: a job's ruler's title (`+2EA17`): the random seed the job's +1Eh, left so for the text's later
            // codes; a woman's when its low two bits are 0 (`+2EB76`); the place's kind by the place of +25h (a city's
            // below 8, a town's below 16, else a village's) for `+2EB87`.
            0x2EA17 => {
                let job = job?;
                let seed = dword(job, 0x1E);
                self.random.seed = seed;
                let female = seed & 3 == 0;
                self.codes_kept.gender = u8::from(female);
                let kind = ((byte(job, 0x25) & 0x1F) >> 3).min(2);
                self.ruler_title(female, kind)
            }
            // %mn: a job's monster's name (`+12147`), made from the job's seed (+0) as a race of 9 + its monster
            // (+30h), a man's; the pronouns' gender 2 (it).
            0x2E1BF => {
                let job = job?;
                self.codes_kept.gender = 2;
                generated_name(9u8.wrapping_add(byte(job, 0x30)), false, dword(job, 0))
            }
            // %mt: a job's monster's kind, its +30h-th of 3276:465D's names (`+25FC3`: Rat, Goblin, ...).
            0x2E202 => nth(SEG + 0x465D, usize::from(byte(job?, 0x30))),
            // %opp: the first creature's name (`+2E513`, the record at the creatures' segment's start): a monster's its
            // race's, a person's their class's.
            0x2E513 => {
                let first = self.creatures.as_deref()?.first()?;
                if first.flags & 0x1000 != 0 {
                    nth(SEG + 0x465D, usize::from(first.race))
                } else {
                    nth(DS + 0x2A62, usize::from(first.class & 0x1F))
                }
            }
            // %qmn: the name of the creature whose flat the view drew last (DS:5E38 among DS:C954's 64 creature flats,
            // its place + 1 the creature's: 3276:465D's names).
            0x2E640 => {
                let flat = self.drawn_flat_byte;
                match self.level.creature_flats.iter().take(0x40).position(|&f| f == flat) {
                    Some(i) => nth(SEG + 0x465D, i + 1),
                    None => {
                        unported("%qmn of a flat no creature's: its text SI as it was (ACD.EXE+2E655)");
                        Vec::new()
                    }
                }
            }
            // %at: 3276:730F's text by (where the job goes less 7) × 2 and its +31h, a byte added (`+2DCB0`).
            0x2DCB0 => {
                let job = job?;
                let cx = ((word(job, 4) >> 12).wrapping_sub(7) << 1) & 0xFF00
                    | u16::from((((word(job, 4) >> 12).wrapping_sub(7) << 1) as u8).wrapping_add(byte(job, 0x31)));
                nth(SEG + 0x730F, usize::from(cx))
            }
            // %ta and %tan: the name the job's dungeon was given at its offer (DS:6D49, `+2E788`).
            0x2E788 => crate::to_nul(&self.codes_kept.dungeon_name).to_vec(),
            // %tt: the class of the one to capture, DS:2A62's text by the job's +2Fh less 18h (`+2EA49`).
            0x2EA49 => nth(DS + 0x2A62, usize::from(byte(job?, 0x2F).wrapping_sub(0x18))),
            // %qc: the name of the place the job's +25h names (`+12130`).
            0x2E62C => self.location_name(byte(job?, 0x25)),
            // %tc: the name of the place the job's +24h names (`+2E79A`, `+12130`).
            0x2E79A => self.location_name(byte(job?, 0x24)),
            // %mi: what is delivered, the job's +6th of 3276:4A3B's list (`+2E1A6`, the byte of its word).
            0x2E1A6 => nth(SEG + 0x4A3B, usize::from(byte(job?, 6))),
            // %tg: the faction it goes to, +2Eh (`+2EBB3`: 3276:7615's, 7 3276:72FB's text); then 3276:1248's dword 0.
            0x2E8BE => {
                let n = u16::from(byte(job?, 0x2E));
                let (text, _) = faction(n);
                self.faction_write(|_| 0);
                text
            }
            // %rf: the ruler's first name: the Emperor's in the Imperial province, else a name of the province's
            // made from the place's seed (a woman's as `%t` says), to its space.
            0x2E6A0 => {
                if self.location.province == IMPERIAL {
                    text_at(EMPEROR)
                } else {
                    let seed = self.place_seed(0);
                    let female = seed & 3 == 0;
                    self.codes_kept.gender = u8::from(female);
                    let name = generated_name(self.location.province, female, seed);
                    name.into_iter().take_while(|&b| b != b' ').collect()
                }
            }
            // %st: war or peace, by a draw on the place's second seed (DS:0A56, its low byte plus the place's weather,
            // to 8; the seed kept).
            0x2E70D => {
                let kept = self.random.seed;
                self.random.seed = self.weather_seed();
                let n = self.random.word() & 1;
                self.random.seed = kept;
                nth(STATES, usize::from(n))
            }
            // %lp: the province's people.
            0x2E198 => nth(PEOPLES, usize::from(self.location.province)),
            // %qt: the job's kind's word.
            0x2E1E7 => nth(JOB_KINDS, usize::from((word(job?, 4) & 0xE00) >> 9)),
            // %en: a store's name: in an equipment store (DS:0D48 6) its door's entry in the town's list (DS:8A52
            // and 8A54 the entry's cell's bytes), else with DS:8A56 1 (a talk's) one of them drawn, else the job's (+12h);
            // its two parts (3276:3F71, 403E). Outside a store the original doesn't come back from it (quirk
            // `store_name_stack_kept`).
            // The entry's cell is written with DS the lists' segment (`lds si,[1008h]`, +2E00E): two words 8A52h past
            // it (quirk `store_name_cell_written_far`; fixed, DS:8A52 and 8A54).
            0x2DFFC => {
                let (dl, dh) = if self.town.building == 6 {
                    let lists = &self.town.lists;
                    let e = door_entry(lists, &lists.stores, lists.store_count, self.town.door);
                    let cell = (u16::from(e[0]), u16::from(e[1]));
                    if rrc_runtime::keeps("store_name_cell_written_far") {
                        self.lists_segment_written(0x8A52, &[cell.0, cell.1]);
                    } else {
                        self.codes_kept.seeds = cell;
                    }
                    (e[2], e[3])
                } else if done_kept == 1 {
                    store_named_outside();
                    // +2E037: one of the town's drawn.
                    let n = usize::from(self.random.range(0, self.town.lists.store_count));
                    let e = self.town.lists.stores.get(n).copied().unwrap_or_default();
                    (e[2], e[3])
                } else {
                    store_named_outside();
                    let job = job?;
                    (byte(job, 0x12), byte(job, 0x13))
                };
                store_name(dl, dh)
            }
            // %nt: a tavern's name (+2E36F): with DS:0AB2 0 DS:0FE0's (the artifact's contact's); in the wilderness or inside with
            // `player_state` & 4000h drawn on the place's seed (`wild_name_seed`); inside (location_kind 4) the door's
            // entry in the town's taverns (`+157F1`); outside, with DS:8A56 1 (a talk's) one of them drawn, with it 0
            // (as `+1A9F9` sets it) and DS:0AB2 FFh the job's (+12h, +13h; +24h the location), else DS:0FE0's. Its colour and
            // its noun, on the water's by the location (DS:47E2's 3Bh ids; the Imperial province's inland).
            0x2E36F => {
                let state = self.saved.engine_byte(0x0AB2);
                let inside = self.level.location_kind == 4;
                let ((dl, dh), id) = if state == 0 {
                    // +2E429: the artifact's contact's tavern (DS:0FE0, 0FE1: its entry's draws), the location's.
                    ((self.saved.engine_byte(0x0FE0), self.saved.engine_byte(0x0FE1)), self.location.id)
                } else if self.flags.world2 & 0x200 != 0 || (inside && self.player.state & 0x4000 != 0) {
                    // +2E3A1: the game's seed the place's, its draws below 17h; the location FFh.
                    self.random.seed = self.wild_name_seed();
                    let dl = self.random.range(0, 0x17) as u8;
                    let dh = self.random.range(0, 0x17) as u8;
                    ((dl, dh), 0xFF)
                } else if inside {
                    let lists = &self.town.lists;
                    let e = door_entry(lists, &lists.taverns, lists.tavern_count, self.town.door);
                    ((e[2], e[3]), self.location.id)
                } else if done_kept == 1 {
                    // +2E402: one of the town's drawn.
                    let n = usize::from(self.random.range(0, self.town.lists.tavern_count));
                    let e = self.town.lists.taverns.get(n).copied().unwrap_or_default();
                    ((e[2], e[3]), self.location.id)
                } else if state != 0xFF {
                    ((self.saved.engine_byte(0x0FE0), self.saved.engine_byte(0x0FE1)), self.location.id)
                } else {
                    let job = job?;
                    ((byte(job, 0x12), byte(job, 0x13)), byte(job, 0x24))
                };
                // 3Bh ids where the list has 3Ah (`%tl`'s +2E958 scans 3Ah): the 3Bh-th byte is the next text's 74h, so
                // location 74h's taverns take the water's nouns here and the inland's in a job's text. Changes nothing:
                // only the names drawn differ, nothing the game does reads them.
                let water = self.location.province != IMPERIAL && program().bytes(ON_WATER, 0x3B).contains(&id);
                let mut out = nth(TAVERN_FIRST, usize::from(dl));
                out.push(b' ');
                out.extend(nth(if water { TAVERN_WATER } else { TAVERN_INLAND }, usize::from(dh)));
                out
            }
            // %tem: a temple's name: in the wilderness or inside with `player_state` & 4000h drawn on the place's seed
            // (`wild_name_seed`); else the door's entry in the town's temples, or without it one drawn (`+06EEA` below their
            // count) on a seed: the citizen's (DS:CB5E & 7FFFh), none the minutes >> 4, or what `%ds` left
            // (DS:8A57, once).
            0x2E7AC => {
                let inside = self.level.location_kind == 4;
                if self.flags.world2 & 0x200 != 0 || (inside && self.player.state & 0x4000 != 0) {
                    // +2E7D6: the game's seed the place's, its draws below 3 and 5.
                    self.random.seed = self.wild_name_seed();
                    let dl = self.random.range(0, 3) as u8;
                    let dh = self.random.range(0, 5) as u8;
                    return Some((temple_name(dl, dh), end));
                }
                let lists = self.town.lists.clone();
                let (dl, dh) = match find_door(&lists.temples, lists.temple_count, self.town.door) {
                    Some(e) => (e[2], e[3]),
                    None => {
                        let mut seed = u32::from(codes.record & 0x7FFF);
                        if seed == 0 {
                            seed = self.clock.minutes >> 4;
                        }
                        if let Some(d) = self.codes_kept.described.take() {
                            seed = d;
                        }
                        self.random.seed = seed;
                        let n = usize::from(self.random.range(0, lists.temple_count));
                        let e = lists.temples.get(n).copied().unwrap_or_default();
                        (e[2], e[3])
                    }
                };
                temple_name(dl, dh)
            }
            // The main quest's: %cp the piece's province's people (DS:80EC by DS:0F77), %cll DS:81B9's by the pieces,
            // %ccs the piece's city (DS:80F4), %rcn one of the province's eight cities drawn (a word & 7) from the
            // record `+14758` read last (DS:191E's province).
            0x2DDFF => {
                let pieces = self.quest_byte(0x0F77);
                let province = program().bytes(DS + 0x80EC + u32::from(pieces), 1)[0];
                nth(PEOPLES, usize::from(province))
            }
            0x2DDF1 => nth(DS + 0x81B9, usize::from(self.quest_byte(0x0F77))),
            0x2DE12 => nth(DS + 0x80F4, usize::from(self.quest_byte(0x0F77))),
            0x2E6E7 => {
                let n = usize::from(self.random.word() & 7);
                let record = crate::location::province_record(self.games.slot, self.province_loaded)?;
                let at = crate::location::LOCATIONS + crate::location::LOCATION * n;
                record.get(at..at + 0x14)?.iter().copied().take_while(|&b| b != 0).collect()
            }
            // %ra: the player's race.
            0x2E692 => nth(RACES, usize::from(self.saved.engine_byte(RACE))),
            // %an: the artifact's contact's name (`+2DCD3`: `+12147` on DS:0FDE's dword turned left 3, a man of the
            // location's province's race).
            0x2DCD3 => {
                let at = |i: usize| self.saved.engine_byte(0x0FDE + i);
                let seed = u32::from_le_bytes([at(0), at(1), at(2), at(3)]).rotate_left(3);
                generated_name(self.location.province, false, seed)
            }
            // %adn: the artifact's dungeon (`+2DBA4`): on DS:0FDE's dword turned left 4 a word & 7, 3276:730F's that
            // many-th, " of " (DS:8A5B) and a name of race 9 (`+12147`) on the dword turned right 4; the game's seed kept.
            0x2DBA4 => {
                let at = |i: usize| self.saved.engine_byte(0x0FDE + i);
                let dword = u32::from_le_bytes([at(0), at(1), at(2), at(3)]);
                let mut random = crate::random::Random { seed: dword.rotate_left(4), ..Default::default() };
                let kind = random.word() & 7;
                let mut out = nth(SEG + 0x730F, usize::from(kind));
                out.extend(text_at(DS + 0x8A5B));
                out.extend(generated_name(9, false, dword.rotate_right(4)));
                out
            }
            // %apr (`+2DCF7`): the artifact's province, DS:2F06's DS:0FE5-th.
            0x2DCF7 => nth(PEOPLES, usize::from(self.made.quest_places.get(3).copied().unwrap_or(0))),
            // %art: the artifact's name (`+2DC7E`), DS:1CE4's DS:0FDD-th.
            0x2DC7E => nth(DS + 0x1CE4, usize::from(self.saved.engine_byte(0x0FDD))),
            // %arc: the artifact that broke (`+2DC97`), DS:35F0's (the names by kind & 7Fh) DS:1AA4-th.
            0x2DC97 => nth(DS + 0x35F0, usize::from(self.artifact_broken)),
            // %mpr: the artifact's map's province (`+2E1D9`), DS:2F06's DS:0FE3-th.
            0x2E1D9 => nth(PEOPLES, usize::from(self.made.quest_places.get(1).copied().unwrap_or(0))),
            // %amn: the dungeon the artifact's map is in (`+2DC19`): on DS:0FDE's dword plus the minutes (DS:05CC) a word
            // & 7, 3276:730F's that many-th ("Mines", "Dungeon", ...), " of " (DS:8A5B) and a name of race 9 (`+12147`) on
            // the same seed; the game's seed kept.
            0x2DC19 => {
                let at = |i: usize| self.saved.engine_byte(0x0FDE + i);
                let seed = u32::from_le_bytes([at(0), at(1), at(2), at(3)]).wrapping_add(self.clock.minutes);
                let mut random = crate::random::Random { seed, ..Default::default() };
                let kind = random.word() & 7;
                let mut out = nth(SEG + 0x730F, usize::from(kind));
                out.extend(text_at(DS + 0x8A5B));
                out.extend(generated_name(9, false, seed));
                out
            }
            // %oap and %nap: the artifact's contact's price (DS:0FEE) in decimal (`+2E4AE`, `+2E260`).
            0x2E4AE | 0x2E260 => {
                let price = u16::from_le_bytes([self.saved.engine_byte(0x0FEE), self.saved.engine_byte(0x0FEF)]);
                price.to_string().into_bytes()
            }
            // %dit: the artifact's errand's days left (`+2DEC9`: `+1E937`), a word in decimal (`+07052`, unsigned).
            0x2DEC9 => (self.artifact_days_left() as u16).to_string().into_bytes(),
            // %tl: where the job goes (another kind: nothing, the code's last letter left, `+2EA5C`).
            0x2E8D4 => match self.job_place(job?) {
                Some(place) => place,
                None => return Some((Vec::new(), end - 1)),
            },
            // The handlers that run a template of their own (`+2EA61`: its key into DS:137A, DS:137E 0, DS:101C
            // FFh, `+1BCAC` with AX 2: a variant drawn from the seed the handler set; its codes this engine's):
            // %oc (the seed DS:CB5E & 7FFFh, 106h), %do and %doc (the seed DS:CB5E, a draw below 100, the seed the
            // timer's count, 107h + the draw), %ho and %hod (A9h + the holiday's place + 1, 0 past 0Eh, or the next
            // holiday's place), %jo and %jok (the seed the timer's count, 16Bh).
            0x2E4D2 => {
                self.random.seed = u32::from(codes.record & 0x7FFF);
                self.nested_template(0x106)
            }
            0x2DF04 => {
                self.random.seed = u32::from(codes.record);
                let d = self.random.range(0, 100);
                self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+2DF19").u16("timer_count"));
                self.nested_template(0x107 + d)
            }
            0x2E13E => {
                let (on, place) = crate::template::holiday_place(self.clock.minutes);
                let place = if on {
                    let p = place + 1;
                    if p > 0x0E { 0 } else { p }
                } else {
                    place
                };
                self.nested_template(0xA9 + place)
            }
            0x2E17F => {
                self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+2E182").u16("timer_count"));
                self.nested_template(0x16B)
            }
            // The codes the trie doesn't know (`+2EA5C`): nothing, and the code's letters taken.
            0x2EA5C => return Some((Vec::new(), end - 1)),
            _ => return None,
        };
        Some((filled, end))
    }

    /// `+2EB87`: a ruler's title among `female`'s titles: the Emperor in the Imperial province (DS:0A46), a
    /// city-state's (`kind` 0) King, a village's (2) Lord, else drawn of Duke to Prince (1 to 4).
    fn ruler_title(&mut self, female: bool, kind: u8) -> Vec<u8> {
        let n = if self.location.province == IMPERIAL {
            6
        } else {
            match kind {
                0 => 5,
                2 => 0,
                _ => self.random.range(1, 5),
            }
        };
        nth(TITLES[usize::from(female)], usize::from(n))
    }

    /// `+2E3A1`, `+2E7D6`: a tavern's or a temple's name's seed in the wilderness: the grid's chunk the place is in,
    /// the window's (DS:0608, 060A) plus one where the view (`moved_position`; in a wilderness's dungeon the view as
    /// the wilderness was left, DS:0610/0612) is past 2000h, the y in the high word.
    pub(crate) fn wild_name_seed(&self) -> u32 {
        let (x, y) = if self.flags.world2 & 0x200 != 0 {
            (self.moved.x, self.moved.y)
        } else {
            let k = |i: usize| self.wild.kept.get(i).copied().unwrap_or(0);
            (k(2), k(3))
        };
        let w = |i: usize| self.wild.window.get(i).copied().unwrap_or(0);
        let cx = w(0).wrapping_add(u16::from(x >= 0x2000));
        let cy = w(1).wrapping_add(u16::from(y >= 0x2000));
        u32::from(cy) << 16 | u32::from(cx)
    }

    /// The place's seeds: its record's +30h (DS:0A52, `half` 0) or +34h (DS:0A56, `half` 1), a dword each.
    pub(crate) fn place_seed(&self, half: usize) -> u32 {
        let g = |i: usize| u32::from(self.location.global.get(i).copied().unwrap_or(0));
        g(2 * half) | g(2 * half + 1) << 16
    }

    /// `+2DD4C`'s and `%st`'s seed: the place's second, its low byte plus its weather (DS:0A5A's at the record's
    /// +2Fh), to 8.
    fn weather_seed(&self) -> u32 {
        let seed = self.place_seed(1);
        let w = self.weather.get(usize::from(self.location.weather_at)).copied().unwrap_or(0);
        (seed & 0xFFFF_FF00) | u32::from((seed as u8).wrapping_add(w) & 7)
    }

    /// `+12130`: the name of place `id` (its province's record read, `+14758`: DS:191E; its place & 1Fh).
    fn location_name(&mut self, id: u8) -> Vec<u8> {
        let at = crate::location::LOCATIONS + crate::location::LOCATION * usize::from(id & 0x1F);
        self.province_loaded = id >> 5;
        crate::location::province_record(self.games.slot, id >> 5)
            .and_then(|r| r.get(at..at + 0x14).map(|n| n.iter().copied().take_while(|&b| b != 0).collect()))
            .unwrap_or_default()
    }

    /// `%o`'s and `%tg`'s dword at [1248h] (`value` given whether the quirk is kept): with DS as `+2EBB3` left it,
    /// 3276:1248, in the general spells' records (quirk `faction_codes_write_segment_3276`); fixed, DS:1248.
    fn faction_write(&mut self, value: impl Fn(bool) -> u32) {
        let kept = rrc_runtime::keeps("faction_codes_write_segment_3276");
        let v = value(kept);
        if !kept {
            self.codes_kept.faction_seed = v;
            return;
        }
        if let Some(s) = self.spells.general.get_mut(0x1248..0x124C) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }

    /// `+2DD43`, `%cn2`: the place's nearest of its kind in its province (`+12388`: among the record `+14758` read
    /// last, DS:191E's province's, its cities, towns or villages, the distance the larger difference plus a quarter
    /// of the smaller, the place itself left out; the id the location's province × 32 and that place), its name from
    /// the id's province's record, read (`+14754`); DS:8A52 and 8A54 its x and y (the seed `+2DD4C` makes is not
    /// used).
    fn city_near(&mut self) -> Option<Vec<u8>> {
        let l = &self.location;
        let near = crate::location::province_record(self.games.slot, self.province_loaded)?;
        let (first, count) = match l.kind {
            0 => (0, 8),
            1 => (8, 8),
            _ => (16, 16),
        };
        let at = |i: usize| crate::location::LOCATIONS + crate::location::LOCATION * i;
        let mut best = 0x2710u16;
        let mut chosen = 0;
        for i in first..first + count {
            let dx = l.x.wrapping_sub(word(&near, at(i) + 0x14)) as i16;
            let dy = l.y.wrapping_sub(word(&near, at(i) + 0x16)) as i16;
            let (a, b) = (dx.unsigned_abs(), dy.unsigned_abs());
            let (small, large) = if a <= b { (a, b) } else { (b, a) };
            let d = (small >> 2).wrapping_add(large);
            if d != 0 && best > d {
                best = d;
                chosen = i;
            }
        }
        // +2DD64: the id's high byte cleared, its province the low byte over 32 (quirk
        // `nearest_place_imperial_as_province_0`: the Imperial Province's id is 100h and over, read as province 0's).
        let province = if rrc_runtime::keeps("nearest_place_imperial_as_province_0") {
            ((u16::from(l.province) << 5).wrapping_add(chosen as u16) as u8) >> 5
        } else {
            l.province
        };
        self.province_loaded = province;
        let record = crate::location::province_record(self.games.slot, province)?;
        let r = record.get(at(chosen)..at(chosen) + crate::location::LOCATION)?;
        self.codes_kept.seeds = (word(r, 0x14), word(r, 0x16));
        Some(r.iter().copied().take(0x14).take_while(|&b| b != 0).collect())
    }

    /// `+2DF33`, `%ds`: the game's seed the job's (+1Eh; DS:8A57 too), "%adv %adj %des called %pre %fq %suf", and
    /// by draws of 100 (`+2EB29`): under 30 its first or first two parts blanked (`%non`, a draw's low bit), 40 and
    /// over its title's, 20 and over its suffix's.
    fn described(&mut self, job: &[u8]) -> Vec<u8> {
        self.random.seed = dword(job, 0x1E);
        self.codes_kept.described = Some(self.random.seed);
        let mut text = text_at(DESCRIBED);
        let blank = |text: &mut Vec<u8>, at: usize| {
            if let Some(part) = text.get_mut(at..at + 4) {
                part.copy_from_slice(NONE);
            }
        };
        let mut at = if self.random.percent() >= 0x1E {
            0x16
        } else {
            let adj_kept = self.random.percent() & 1 != 0 && self.random.percent() & 1 != 0;
            blank(&mut text, 0);
            if adj_kept {
                0
            } else {
                blank(&mut text, 5);
                5
            }
        };
        let found = |text: &[u8], from: usize, b: u8| text[from..].iter().position(|&c| c == b).map_or(text.len(), |i| from + i);
        at = found(&text, at, b'p').saturating_sub(1);
        if self.random.percent() >= 0x28 {
            blank(&mut text, at);
        }
        at = found(&text, at, b's').saturating_sub(1);
        if self.random.percent() >= 0x14 {
            blank(&mut text, at);
        }
        text
    }

    /// `+2EAC5`: one of a list's texts, by the job's seed (+1Eh, the game's meanwhile): a draw below the count of
    /// both and of a gender; the gender the seed's low bit, and for a gender's text the seed's after the draw, a
    /// woman's the second gender's.
    fn listed(&mut self, job: &[u8], list: u32) -> Vec<u8> {
        let seed = dword(job, 0x1E);
        self.random.seed = seed;
        self.codes_kept.gender = (seed & 1) as u8;
        let counts = program().bytes(list, 2);
        let (both, each) = (counts[0], counts[1]);
        let mut n = self.random.range(0, u16::from(both.wrapping_add(each)));
        if (n as u8 as i8) >= both as i8 {
            let female = (self.random.seed & 1) as u8;
            self.codes_kept.gender = female;
            if female != 0 {
                n = n.wrapping_add(u16::from(each)) & 0xFF;
            }
        }
        nth(list + 2, usize::from(n))
    }

    /// `+2E8D4`, `%tl`: where the job goes, by its flags >> 12 (DS:8A52 and 8A54 its +14h and +15h, the seeds of
    /// the name a store's `%n` makes): a tavern's colour and noun (on the water's by its +24h, DS:47E2's), a
    /// store's two parts, the mages' guild, a temple's order and name (+16h and +17h), a palace, a dungeon's name's
    /// code; none for another kind.
    fn job_place(&mut self, job: &[u8]) -> Option<Vec<u8>> {
        let kind = word(job, 4) >> 12;
        self.codes_kept.seeds = (u16::from(byte(job, 0x14)), u16::from(byte(job, 0x15)));
        let (dl, dh) = (usize::from(byte(job, 0x16)), usize::from(byte(job, 0x17)));
        let mut out;
        match kind {
            0 => {
                out = nth(TAVERN_FIRST, dl);
                out.push(b' ');
                let id = byte(job, 0x24);
                let water = program().bytes(ON_WATER, 0x3A).contains(&id);
                out.extend(nth(if water { TAVERN_WATER } else { TAVERN_INLAND }, dh));
            }
            1 => {
                out = nth(STORE_FIRST, dl);
                out.push(b' ');
                out.extend(nth(STORE_SECOND, dh));
            }
            2 => out = nth(FACTIONS, 2),
            3 => out = temple_name(dl as u8, dh as u8),
            // +2E9EE, a palace: its kind 0 "the Palace" (3276:72F0), else 3276:730F's sixth text; the kind read from
            // DS:0F76's word, SI 0F72h (quirk `job_place_palace_kind_misread`: the main quest's pieces' bits 1 to 3).
            6 => {
                let kind = if rrc_runtime::keeps("job_place_palace_kind_misread") {
                    u16::from(self.quest_byte(0x0F77) >> 1 & 7)
                } else {
                    (word(job, 4) & 0xE00) >> 9
                };
                out = if kind == 0 { text_at(SEG + 0x72F0) } else { nth(SEG + 0x730F, 6) };
            }
            // +2EA11, a dungeon: "%dnl " (3276:7301), its codes filled in turn.
            7 => out = text_at(SEG + 0x7301),
            _ => return None,
        }
        Some(out)
    }

    /// `+2EA61` and `%oth`'s call: DS:137A the key, `+1BCB4` with AX 2 and DS:101C FFh (its codes not filled: the
    /// engine looks at them in the text it puts this in). Its variant is filtered and squeezed, not broken into
    /// lines: `+1BCB4` breaks them (`+1633F`) only at its first depth (`+1BE0B`: DS:6E54 1), so the outer text does.
    pub(crate) fn nested_template(&mut self, key: u16) -> Vec<u8> {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        crate::cinematic::squeezed(&crate::cinematic::filtered(&variant))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_made_of_its_race_s_chunks() {
        // A Nord's: two chunks, a space, two more and "sen" (NAMECHNK.DAT's lists 11 to 16).
        let nord = generated_name(2, false, 0x1234_5678);
        assert!(nord.ends_with(b"sen"), "{}", String::from_utf8_lossy(&nord));
        assert_eq!(nord.iter().filter(|&&b| b == b' ').count(), 1);
        // A Redguard's: one word of three to five chunks (lists 6 to 10).
        let redguard = generated_name(1, true, 0x1234_5678);
        assert!(!redguard.is_empty() && !redguard.contains(&b' '));
        // The same seed, the same name.
        assert_eq!(generated_name(2, false, 0x1234_5678), nord);
    }

    #[test]
    fn an_escort_s_offer_reads_as_the_original_s() {
        // Session `offer`'s job at tick 16 (DS:0E1C: `rrc peek offer --tick 16 ACD.EXE+3C81C --len 41`), and the
        // texts the original showed (its frames match to tick 15, its Yes or No box's title DS:9A9E).
        let job = vec![
            0xE2, 0x2C, 0x08, 0x00, 0x80, 0x37, 0x02, 0x00, 0xD0, 0x48, 0x05, 0x00, 0x70, 0x4E, 0x05, 0x00, 0x32, 0x33,
            0x0A, 0x0C, 0x26, 0x2E, 0x01, 0x06, 0x13, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x69, 0xD7, 0x87, 0xAD, 0x00, 0x00,
            0x55, 0x55, 0x00, 0x02, 0x00,
        ];
        let mut arena = Arena::default();
        let inputs = rrc_runtime::Inputs::default();
        let tick = Tick { number: 0, sync: "test", inputs: &inputs, spun: None, next: None };
        let codes = Codes { job: Some(job), record: 0, offers: true };
        let text = arena.codes_filled(&tick, b"my %r %ne to %tl by %da, %a gold, get %g2 there", &codes);
        let expected = b"my eldest son Torben Ulreldsen to Brotherhood of the One by Middas, 2nd of Hearthfire, 19 gold, get him there";
        assert_eq!(String::from_utf8_lossy(&text), String::from_utf8_lossy(expected));
        let text = crate::cinematic::squeezed(&arena.codes_filled(&tick, b"A %ds nervously", &codes));
        assert_eq!(String::from_utf8_lossy(&text), "A remarkably enigmatic individual called Fenrens the Warrior nervously");
    }

    #[test]
    fn the_lists_are_the_image_s() {
        assert_eq!(program().bytes(ADV, 2), &[8, 0]);
        assert_eq!(program().bytes(DES, 2), &[5, 2]);
        assert_eq!(nth(DES + 2, 7), b"woman");
        assert_eq!(text_at(DESCRIBED), b"%adv %adj %des called %pre %fq %suf");
        assert_eq!(nth(TEMPLE_NAMES[1], 6), b"the One");
        assert_eq!(nth(PRONOUNS[1], 1), b"her");
    }
}
