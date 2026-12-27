//! The status (`key_s_action`, ACD.EXE+258D1: S, or the bar's fourth button): "You are in %s. It is %s. The date
//! is %s" and "You are currently carrying %d kg out of %d kg." (DS:5B7B) formatted into DS:941E (the location's name,
//! DS:0A22; the time, `+01486`, and the date, `+01508`, from `game_minutes`; the weight carried, `+16757`, and the
//! most, `+173E5` of `player_record`+3Bh), the player's conditions after it (`+268BE`), and drawn in a text box
//! (`status_boxed`, which the presentation draws). The pass then waits in it, with no sync point: update_mouse and
//! the joystick's mouse while a button is down (+25950); then the joystick's buttons, Esc (`key_down[1]`, read at
//! +2596F) or a click (`move_buttons` & 3) ends it, the click once let go (+2597D).

use rrc_runtime::Tick;

use crate::commands::Commands;
use crate::{Arena, unported};

/// The mouse's read in update_mouse, where the late reads say when the original's waits ended.
const MOUSE_READ: &str = "ACD.EXE+09017";
const KEY_ESC: usize = 1;

/// The status as a pass showed it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StatusBox {
    pub text: Vec<u8>,
    pub clip: [u16; 4],
    /// Opened by the bar's button, in input_frame, before the pass draws the weapon.
    pub from_bar: bool,
}

impl Arena {
    /// `key_s_action` (+258D1): the status shown, and its waits.
    pub(crate) fn status(&mut self, tick: &Tick) {
        // +258D1 to +2594B: the text, in its box (`text_box`, flags 6: centred; padding 5) in DS:102C's font,
        // DS:1036's tiles and colour FCh, and the buffer copied; past 10 lines of conditions, DS:0D39 | 80h.
        let (text, long) = self.status_text();
        // +258EE: the date made in DS:1044, the text itself in DS:941E.
        self.texts_made(&date_text(self.clock.minutes));
        // Centred on the clip then: in the command keys (S) the screen's, in input_frame (the bar's button) the view's.
        self.status_boxed = Some(StatusBox { text, clip: self.clip_now(), from_bar: false });
        // +25922: the tiles made current; the box is the scene's (`status_boxed`), drawn in them.
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::MARBLE));
        if long {
            self.interface.stale = true;
        }
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        let buttons = |c: &mut Commands| {
            c.mouse.update(&mut c.movement.buttons, tick);
            c.movement.buttons & 3
        };
        let ran_out = || {
            let out = tick.inputs.read_out(MOUSE_READ);
            if out {
                unported("the status's wait, which the original left otherwise");
            }
            out
        };
        // A poll that didn't end its wait: the box showed while waited on (`status_held`), once answered.
        let mut waited = false;
        while buttons(&mut commands) != 0 {
            waited = true;
            if ran_out() {
                return;
            }
        }
        loop {
            if commands.joystick_button(0xFF) {
                self.status_held = waited;
                return;
            }
            let down = buttons(&mut commands);
            if tick
                .inputs
                .at_site("ACD.EXE+2596F")
                .u8_at("key_down", KEY_ESC)
                != 0
            {
                self.status_held = waited;
                return;
            }
            if down != 0 {
                break;
            }
            waited = true;
            if ran_out() {
                return;
            }
        }
        while buttons(&mut commands) != 0 {
            waited = true;
            if ran_out() {
                return;
            }
        }
        self.status_held = waited;
    }
}

/// The image's data segment, and segment 3276's base.
const DS: u32 = 0x3BA00;
const SEGMENT_3276: u32 = 0x32760;
/// "You are in %s.\rIt is %s.\rThe date is %sYou are currently carrying %d kg out of %d kg.\r" (DS:5B7B).
const FORMAT: u32 = DS + 0x5B7B;
/// The location's name (DS:0A22, the current location's record: 20 bytes; carried in the engine block).
const PLACE: usize = 0x0A22;
const PLACE_LENGTH: usize = 20;
/// The time's formats (DS:4E5A "%d:%d %s", DS:4E63 "%d:0%d %s") and its parts of the day (`+01486`).
const TIME: u32 = DS + 0x4E5A;
const TIME_ZERO: u32 = DS + 0x4E63;
const NOON: u16 = 0x4E8A;
const AFTERNOON: u16 = 0x4E8F;
const EVENING: u16 = 0x4EA0;
const NIGHT: u16 = 0x4EAF;
const MIDNIGHT: u16 = 0x4EB8;
const EARLY: u16 = 0x4E6D;
const MORNING: u16 = 0x4E7B;
/// The date's format (DS:4E38 "%s, %u%s of %s in the year 3E %d\r"), the months' lengths in minutes (DS:4ECE,
/// doublewords), the months' and the days' names (near pointers: DS:3180, DS:3220), the ordinals' (DS:4FE6 by the
/// last digit; DS:5003 "th").
const DATE: u32 = DS + 0x4E38;
const MONTH_LENGTHS: u32 = DS + 0x4ECE;
const MONTH_NAMES: u32 = DS + 0x3180;
const DAY_NAMES: u32 = DS + 0x3220;
const ORDINALS: u32 = DS + 0x4FE6;
const TH: u16 = 0x5003;
/// `+268BE`'s lines: "You are %s.\r" (DS:6855) with the n-th of DS:6862's names, "You have %s.\r" (DS:6847) with
/// a disease's (3276:4878, the record's kind less 10), "Your %s is fortified.\r" (DS:6830) with an attribute's
/// (DS:2B00).
const YOU_ARE: u32 = DS + 0x6855;
const CONDITIONS: u32 = DS + 0x6862;
const YOU_HAVE: u32 = DS + 0x6847;
const DISEASES: u32 = SEGMENT_3276 + 0x4878;
const FORTIFIED: u32 = DS + 0x6830;
const ATTRIBUTES: u32 = DS + 0x2B00;
/// The status records (DS:0660, 3Ch each): whose they are (+28h, the player's record's offset 01A4h), their kind
/// (+3Ah), free (+3Bh FFh).
const RECORD: usize = 0x3C;
const PLAYER_RECORD: u16 = 0x01A4;

/// An argument of `+08D14` (sprintf): `%s`, `%d` (a signed word), `%u`, `%lu` (a dword).
pub(crate) enum Arg {
    S(Vec<u8>),
    D(i16),
    U(u16),
    Lu(u32),
}

/// `+08D14` with `%s`, `%d`, `%u`, `%lu` and `%%`.
pub(crate) fn sprintf(format: &[u8], args: &[Arg]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut args = args.iter();
    let mut i = 0;
    while i < format.len() {
        let long = format.get(i + 1..i + 3) == Some(b"lu");
        if format[i] == b'%' && format.get(i + 1) == Some(&b'%') {
            out.push(b'%');
            i += 2;
        } else if format[i] == b'%' && (long || matches!(format.get(i + 1), Some(b's' | b'd' | b'u'))) {
            match args.next() {
                Some(Arg::S(s)) => out.extend_from_slice(s),
                Some(Arg::D(d)) => out.extend(d.to_string().bytes()),
                Some(Arg::U(u)) => out.extend(u.to_string().bytes()),
                Some(Arg::Lu(u)) => out.extend(u.to_string().bytes()),
                None => {}
            }
            i += if long { 3 } else { 2 };
        } else {
            out.push(format[i]);
            i += 1;
        }
    }
    out
}

/// A NUL-ended text in the data segment at `offset`.
fn ds_text(offset: u16) -> Vec<u8> {
    crate::choice::text(DS + u32::from(offset))
}

/// The text a near pointer in a table points to.
fn pointed(table: u32, n: usize) -> Vec<u8> {
    let at = rrc_runtime::original::program().u16s(table + 2 * n as u32, 1)[0];
    ds_text(at)
}

/// `+01486`: the time of day from the game's minutes: its hour (12 for 0), its minute, its part of the day.
pub fn time_text(minutes: u32) -> Vec<u8> {
    let of_day = minutes % 0x5A0;
    let (mut hour, minute) = ((of_day / 0x3C) as u16, (of_day % 0x3C) as u16);
    let part = if hour >= 0x0C {
        hour -= 0x0C;
        if hour == 0 && minute == 0 {
            NOON
        } else if hour < 6 {
            AFTERNOON
        } else if hour < 9 {
            EVENING
        } else {
            NIGHT
        }
    } else if hour == 0 && minute == 0 {
        MIDNIGHT
    } else if hour < 3 {
        NIGHT
    } else if hour < 6 {
        EARLY
    } else {
        MORNING
    };
    if hour == 0 {
        hour = 0x0C;
    }
    let format = crate::choice::text(if minute > 9 { TIME } else { TIME_ZERO });
    sprintf(
        &format,
        &[Arg::D(hour as i16), Arg::D(minute as i16), Arg::S(ds_text(part))],
    )
}

/// `+01508`: the date from the game's minutes: the day's name (by the day of the month, 1 on, modulo 7), the
/// day, its ordinal (`+16FDC`), the month's name, the year (389 on, 518400 minutes each).
pub fn date_text(minutes: u32) -> Vec<u8> {
    let year = (minutes / 0x7E900) as u16 + 0x185;
    let mut rest = minutes % 0x7E900;
    let program = rrc_runtime::original::program();
    let mut month = 0usize;
    loop {
        let b = program.bytes(MONTH_LENGTHS + 4 * month as u32, 4);
        let length = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if rest < length {
            break;
        }
        rest -= length;
        month += 1;
    }
    let day = (rest / 0x5A0) as u16 + 1;
    let ordinal = match day as u8 {
        0x0B..=0x0D => TH,
        d => program.u16s(ORDINALS + 2 * u32::from(d % 10), 1)[0],
    };
    let format = crate::choice::text(DATE);
    sprintf(
        &format,
        &[
            Arg::S(pointed(DAY_NAMES, usize::from(day % 7))),
            Arg::U(day),
            Arg::S(ds_text(ordinal)),
            Arg::S(pointed(MONTH_NAMES, month)),
            Arg::D(year as i16),
        ],
    )
}

impl Arena {
    /// `+1675B`: the weight carried: the items from the first, to one not present, of categories 0 and 1, each
    /// its +1 word with its bytes swapped (none below 100h).
    pub(crate) fn carried(&self) -> u16 {
        let mut sum = 0u16;
        for item in &self.player.record.items {
            if item.flags & 0x40 == 0 {
                break;
            }
            if crate::items::category(item) >= 2 {
                continue;
            }
            let weight = if item.count < 0x100 { 0 } else { item.count.swap_bytes() };
            sum = sum.wrapping_add(weight);
        }
        sum
    }

    /// `+166D9` (`+166D5` from the loot): an item of `weight` (its +1 word; 80h or 40h weigh nothing) taken on, with
    /// what is carried (`+1675B`, both their bytes swapped), against the strength (0-100, `+17447`): within one and a
    /// half times it the load takes nothing of the walk (`encumbrance` 0); up to half of it more, the part past it × 256
    /// over half the limit, × 256 / 100 (`+17474`; its low byte: quirk `encumbrance_byte_wraps`); past that, not taken
    /// (its message box is the caller's: DS:4B33).
    pub(crate) fn weight_taken(&mut self, weight: u16) -> bool {
        let weight = if weight == 0x80 || weight == 0x40 { 0 } else { weight.swap_bytes() };
        let total = self.carried().wrapping_add(weight);
        let most = crate::items::percent(i16::from(self.player.record.attributes[0])) as u16;
        let limit = most.wrapping_add(most >> 1);
        if total <= limit {
            self.player.record.encumbrance = 0;
            return true;
        }
        if total > limit.wrapping_add(most >> 1) {
            return false;
        }
        // Never a division by 0: a total past the limit and within half the strength more needs a strength of 2.
        let share = (total.wrapping_sub(limit) << 8) / (limit >> 1);
        let scaled = crate::attributes::scale_up(share as i16);
        // +16733 keeps the low byte: past a share of 99 it wraps (the fix holds it at 255).
        self.player.record.encumbrance =
            if rrc_runtime::keeps("encumbrance_byte_wraps") { scaled as u8 } else { scaled.clamp(0, 0xFF) as u8 };
        true
    }

    /// `+16739`: the message that an item is too heavy (DS:4B33), in DS:1026's font, DS:1036's tiles and colour 60h
    /// (`+1730C`, centred in the clip then: the screen's in a service, the view's in the world's pass).
    pub(crate) fn too_heavy(&mut self, tick: &Tick, over_view: bool) {
        let text = crate::choice::text(0x3BA00 + 0x4B33);
        let look = (crate::choice::FONT, crate::interface::MARBLE, 0x60);
        if over_view {
            self.boxed_message_over_view(tick, text, look);
        } else {
            self.boxed_message(tick, text, look);
        }
    }

    /// The player's status records (`+26AD0`'s and `+269B8`'s: the player's, not free), their bytes.
    fn player_statuses(&self, most: usize) -> impl Iterator<Item = &[u8]> {
        self.spells.status.chunks_exact(RECORD).take(most).filter(|s| {
            u16::from_le_bytes([s[0x28], s[0x29]]) == PLAYER_RECORD && s[0x3B] != 0xFF
        })
    }

    /// `key_s_action`'s text (+258D1): the place, the time, the date, the weight carried and the most (+173E5), then
    /// the player's conditions (`+268BE`); and whether they ran past 10 lines (DS:0D39 | 80h).
    pub(crate) fn status_text(&self) -> (Vec<u8>, bool) {
        let place: Vec<u8> = (PLACE..PLACE + PLACE_LENGTH)
            .map(|at| self.saved.engine_byte(at))
            .take_while(|&b| b != 0)
            .collect();
        let most = crate::sheet_page::percent_up(self.player.record.carry_most);
        let mut text = sprintf(
            &crate::choice::text(FORMAT),
            &[
                Arg::S(place),
                Arg::S(time_text(self.clock.minutes)),
                Arg::S(date_text(self.clock.minutes)),
                Arg::D(self.carried() as i16),
                Arg::D(most as i16),
            ],
        );
        let lines = self.conditions(&mut text);
        (text, lines > 10)
    }

    /// `+268BE`: the player's conditions after the text, and how many of `+26A95`'s lines.
    fn conditions(&self, text: &mut Vec<u8>) -> u16 {
        let r = &self.player.record;
        let mut lines = 0u16;
        let said = |text: &mut Vec<u8>, n: usize, lines: &mut u16| {
            let name = crate::texts::nth_text(CONDITIONS, n).into_bytes();
            text.extend(sprintf(&crate::choice::text(YOU_ARE), &[Arg::S(name)]));
            *lines += 1;
        };
        let mut last = 0usize;
        if r.flags & 1 != 0 {
            // +269B8: the first of the player's records of a disease (kind from 10).
            if let Some(s) = self.player_statuses(0x11).find(|s| s[0x3A] >= 0x0A) {
                let name = crate::texts::nth_text(DISEASES, usize::from(s[0x3A] - 0x0A)).into_bytes();
                text.extend(sprintf(&crate::choice::text(YOU_HAVE), &[Arg::S(name)]));
                last = 1;
            }
        }
        for (bit, n) in [(2u16, 2usize), (0x20, 4), (0x40, 0x14), (4, 0x15), (0x200, 0x16)] {
            if r.flags & bit != 0 {
                last = n;
                said(text, n, &mut lines);
            }
        }
        if r.hp <= r.max_hp / 10 {
            last = 3;
            said(text, 3, &mut lines);
        }
        // +26AD0: a record of the player's while none of flags 1, 20h, 2; or flags2 or the shield.
        let held = self.player_statuses(0x10).next().is_some() && r.flags & 0x23 == 0;
        if held || r.flags2 != 0 || r.shield != 0 {
            // +2696F: the effects of flags2's 13 bits (names 5 on, but 13), the shield's, flags & 80h's.
            for i in 0..13usize {
                if r.flags2 & (1 << i) != 0 && i + 5 != 0x0D {
                    said(text, i + 5, &mut lines);
                }
            }
            if r.shield != 0 {
                said(text, 0x12, &mut lines);
            }
            if r.flags & 0x80 != 0 {
                said(text, 0x13, &mut lines);
            }
        }
        if last == 0 {
            said(text, 0, &mut lines);
        }
        if r.flags & 0x10 != 0 {
            // +26A23: each attribute fortified by the player's records of kind 4 (+6 on, 8 bytes).
            for s in self.player_statuses(0x10).filter(|s| s[0x3A] == 4) {
                for (i, &b) in s[6..14].iter().enumerate() {
                    if b != 0 {
                        let name = crate::texts::nth_text(ATTRIBUTES, i).into_bytes();
                        text.extend(sprintf(&crate::choice::text(FORTIFIED), &[Arg::S(name)]));
                    }
                }
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_s_formats_take_words() {
        assert_eq!(
            sprintf(b"%s is %d, %u%s", &[Arg::S(b"it".to_vec()), Arg::D(-2), Arg::U(65534), Arg::S(b"th".to_vec())]),
            b"it is -2, 65534th"
        );
    }
}
