//! The creation after the race: its story (`+14242`) and the attributes (`+143A9`). The story: the welcome (3276:36EC
//! with the name, the class's, the people's and the province's names; "his" made "her" for a woman), the race's
//! text (`+1431E`: `minute_timers`' word at +2 the race's template, 581h and the race, `+1BCB4` with it), the class's
//! (3276:3742) and one more (3276:3780), each in a message box (`+1730C`). The attributes are rolled (`+14407`):
//! the gold (DS:05C2, 50 to 199), each attribute four dice and 1 made 0-255 (`+17474`) and the race's base added
//! (3276:3A63, 8 a gender), then shown as 0-100 (`+17447`) and kept as the base too; the spell points, the record's
//! numbers (`+12D48`, `record_derive`), the health (the class's die and its bonus, 25 more), the bonus points (DS:129C,
//! five dice: the port's own); the first time a message box. Then their screen of buttons (`+12B6F`).

use rrc_runtime::Tick;

use crate::drawn::Drawn;
use crate::editor;
use crate::sheet_page::{BONUS, PAGE};
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The race's template's key (`+1431E`: 581h and the race), in `minute_timers` from its +2.
const RACE_TEMPLATE: u16 = 0x581;
/// The gold rolled (DS:05C2, a dword, in the carried player's block) and its range (`+144C7`).
const GOLD_RANGE: (u16, u16) = (0x32, 0xC8);
/// The races' bases for the attributes (3276:3A63: 16 bytes a race, a woman's 8 after a man's).
const RACE_BASES: u32 = 0x32760 + 0x3A63;
/// The classes' health dice (DS:2BD5, by the class & 1Fh).
const HEALTH_DICE: u32 = DS + 0x2BD5;
/// The record's gender (+7).
const GENDER: usize = 0x01AB;
/// The health added to the roll (`+1446D`).
const HEALTH_MORE: u16 = 0x19;
/// The attributes' screen's arrows (its button 9), their first place (the table's), and where the roll puts their
/// middle (DS:1297 34h); the bonus points a point can go back to at most (DS:9686's 19h, `+14407`).
pub const ARROWS: usize = 9;
/// Its button 10, the name (`+12E68`): its place filled in FBh (`+09A6E`), and the editor's place, size and most
/// characters (`+09EE5`: AX, BX; DI, BP; DX), 14h where the creation's editor takes 12h.
const NAME_BUTTON: usize = 10;
const NAME_FILL: (u16, u16, u16, u16, u8) = (0x0B, 7, 0x96, 9, 0xFB);
const NAME_AT: (u16, u16) = (0x0B, 7);
const NAME_SIZE: (u16, u16) = (0xA0, 0x0C);
const NAME_MOST: u16 = 0x14;
const ARROWS_Y: u16 = 0x30;
const ARROWS_MIDDLE: u8 = 0x34;
const BONUS_MOST: u8 = 0x19;
/// The attribute's top value.
const TOP: u8 = 100;
/// The message box of the first roll (3276:37C5); the story's texts (3276:36EC, 3276:3742, 3276:3780) and the race's
/// text's head (DS:3EAA, 13h bytes); the record's name (DS:01AD).
const ROLLED_TEXT: u32 = 0x32760 + 0x37C5;
const WELCOME: u32 = 0x32760 + 0x36EC;
const CLASS_TEXT: u32 = 0x32760 + 0x3742;
const FAREWELL: u32 = 0x32760 + 0x3780;
const RACE_HEAD: u32 = DS + 0x3EAA;
const NAME: usize = 0x01AD;
/// The race's text's lines (DS:137E 28h, `+1633F`).
const RACE_LINE: usize = 0x28;

/// `+1431E`'s text: the template's (`+1BCB4` with AX 2 and DS:137E 28h: filtered, its spaces squeezed, in lines of 28h,
/// `cinematic::template_text`), its line feeds spaces (`+1631F`), broken into lines of 28h again (`+1633F`), after
/// DS:3EAA's 13h bytes ("Know ye this also:" and a CR), the line feeds CRs, and a CR at its end.
fn race_text(template: &[u8]) -> Vec<u8> {
    let mut text = crate::cinematic::template_text(template, b"", RACE_LINE);
    for b in &mut text {
        if *b == b'\n' {
            *b = b' ';
        }
    }
    crate::cinematic::break_lines(&mut text, RACE_LINE);
    let mut out = rrc_runtime::original::program()
        .bytes(RACE_HEAD, 0x13)
        .to_vec();
    out.extend(text.iter().map(|&b| if b == b'\n' { b'\r' } else { b }));
    out.push(b'\r');
    out
}

/// The name of a picture the program names at `at`.
fn picture(at: u32) -> String {
    crate::texts::name(rrc_runtime::original::program().bytes(at, 13))
}

/// `+161D2`: a roll from 0 to `n`: below 9 a word % `n`; else (`+161ED`) dice of 6, 5 or 4 sides less one that
/// make it (n first by 6 and 5; neither, n and 1 again), summed (`+16209`), rolled again past `n`.
pub fn roll(random: &mut crate::random::Random, n: u16) -> u16 {
    loop {
        let total = if n <= 8 {
            random.below(n)
        } else {
            let (count, sides) = dice(n);
            (0..count).fold(0u16, |t, _| t.wrapping_add(random.below(sides)))
        };
        if total <= n {
            return total;
        }
    }
}

/// `+161ED`: the dice for `n`: 6, then 5, as the die that divides it (its count n / die, its sides die + 1); neither,
/// n + 1, and again.
fn dice(n: u16) -> (u16, u16) {
    let mut n = n;
    loop {
        for die in [6u16, 5] {
            if n % die == 0 {
                return (n / die, die + 1);
            }
        }
        n += 1;
    }
}

/// `+17474`: `v` × 256 / 100, rounded away from zero from half.
pub fn scale_up(v: i16) -> i16 {
    let p = i32::from(v) * 256;
    let (q, r) = (p / 100, (p % 100).abs());
    let q = q as i16;
    if r >= 0x32 {
        if v >= 0 {
            q.wrapping_add(1)
        } else {
            q.wrapping_sub(1)
        }
    } else {
        q
    }
}

/// `+173E9`: `v` × 100 / 256, rounded up from half (unsigned).
fn percent_up(v: u16) -> u16 {
    let p = u32::from(v) * 100;
    let q = (p / 256) as u16;
    if p % 256 >= 0x80 {
        q.wrapping_add(1)
    } else {
        q
    }
}

impl Arena {
    /// `+14242`'s message boxes (DS:102C's font, the creation's tiles and DS:9288 EEh) and `+1431E`'s: the welcome
    /// (3276:36EC with the class's name, the name, DS:2F06's and DS:2B49's: a woman's first `his home` made `her`),
    /// the race's text, the class's (3276:3742 with 3276:38D4's n-th and the class's name), the farewell (3276:3780).
    pub(crate) fn race_story(&mut self, tick: &Tick) {
        use crate::creation::{format_texts, nth_text};
        let look = (crate::sheet_page::FONT, crate::interface::PARCHMENT, 0xEE);
        let r = &self.player.record;
        let race = usize::from(r.race);
        let class = nth_text(DS + 0x2A62, usize::from(r.class & 0x1F));
        let name: Vec<u8> = (NAME..)
            .map(|at| self.saved.engine_byte(at))
            .take_while(|&b| b != 0)
            .take(0x12)
            .collect();
        let mut welcome = format_texts(
            &crate::choice::text(WELCOME),
            &[
                class.clone(),
                name,
                nth_text(DS + 0x2F06, race),
                nth_text(DS + 0x2B49, race),
            ],
        );
        if self.saved.engine_byte(GENDER) != 0
            && let Some(at) = welcome.windows(8).position(|w| w == b"his home")
        {
            welcome[at..at + 3].copy_from_slice(b"her");
        }
        self.boxed_message(tick, welcome, look);
        // +1431E: the template's key, DS:137E 28h and DS:101C 1 (unmapped), the text (+1BCB4 with AX 2), its message
        // box.
        let key = RACE_TEMPLATE.wrapping_add(u16::from(self.player.record.race));
        let t = &mut self.clock.minute_timers;
        if t.len() >= 4 {
            t[2..4].copy_from_slice(&key.to_le_bytes());
        }
        let text = self.template_variant(key);
        let text = race_text(&text);
        self.texts_made(&text);
        self.boxed_message(tick, text, look);
        let r = &self.player.record;
        let quality = nth_text(0x32760 + 0x38D4, usize::from(r.class & 0x1F));
        let class_text = format_texts(&crate::choice::text(CLASS_TEXT), &[quality, class]);
        self.boxed_message(tick, class_text, look);
        self.boxed_message(tick, crate::choice::text(FAREWELL), look);
    }

    /// `+143A9` to its screen: (its pictures drawn), `weapon_type` 9; then the roll.
    pub(crate) fn begin_attributes(&mut self, tick: &Tick) {
        // +12ECF: the figure and the face drawn and written to CHARSHET.$$$ and SAVEFACE.$$$ (pictures the sheet
        // reads back: the presentation draws them from their files), then `input_flags` | 200h. +143A9: the buffer
        // cleared, the body (+12F5A with 50h: drawn, copied), cleared again, the palette black.
        self.movement.input_flags |= 0x200;
        let body = self.figure().body;
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::Cleared,
            Drawn::Cleared,
            Drawn::Picture(body, 0x54),
            Drawn::KeepHead,
            Drawn::Cleared,
            Drawn::Darkened,
        ]);
        self.weapon.r#type = 9;
        self.roll_attributes(tick);
    }

    /// `+14407`: the buttons let go, the gold, `button_flags` | 4, the level 0, the attributes rolled, made 0-100
    /// and kept as the base, the record's numbers, the health and 25 more, the bonus points; the first time
    /// (`first`) a message box (`+144AF`).
    pub(crate) fn roll_attributes(&mut self, tick: &Tick) {
        self.buttons_let_go(tick);
        // +14410: the pointer off; +14423: the page (`charstat.img`, +17619 with 10h: no palette).
        self.drawn
            .extend([Drawn::PointerOff, Drawn::Picture(picture(PAGE), 0x14)]);
        // +144C7: the gold (DS:05C2) 50 to 199.
        self.player.gold = u32::from(self.random.range(GOLD_RANGE.0, GOLD_RANGE.1));
        self.buttons.flags |= 4;
        self.player.record.level = 0;
        self.creating.arrows_middle = ARROWS_MIDDLE;
        if self.creating.arrows_y == 0 {
            self.creating.arrows_y = ARROWS_Y;
        }
        // +1504C: four dice of 0 to 5 and 1, made 0-255, the race's base added (a byte).
        let gender = self.saved.engine_byte(GENDER);
        let base =
            RACE_BASES + 16 * u32::from(self.player.record.race) + if gender != 0 { 8 } else { 0 };
        let bases = rrc_runtime::original::program().bytes(base, 8);
        for i in 0..8 {
            let v = scale_up(roll(&mut self.random, 0x14) as i16 + 1) as u8;
            self.player.record.attributes[i] = v.wrapping_add(bases[i]);
        }
        // +12947: shown as 0-100, and kept as the base.
        for a in &mut self.player.record.attributes {
            *a = crate::items::percent(i16::from(*a)) as u8;
        }
        self.player.record.base_attributes = self.player.record.attributes;
        // +1445A: DS:1296 1 (the spell points), then 0.
        self.record_numbers(true);
        self.creating.picked = 0;
        // +1508E: the class's die, its bonus, at least 1; 25 more.
        let die = rrc_runtime::original::program()
            .bytes(HEALTH_DICE + u32::from(self.player.record.class & 0x1F), 1)[0];
        let rolled = roll(&mut self.random, u16::from(die))
            .wrapping_add(self.player.record.health_bonus as u16);
        let health = rolled.max(1);
        self.player.record.max_hp = health.wrapping_add(HEALTH_MORE);
        self.player.record.hp = health.wrapping_add(HEALTH_MORE);
        // +144DB: the bonus points' box (`bonus.img`), the points.
        self.drawn.push(Drawn::Picture(picture(BONUS), 0x14));
        self.creating.bonus = roll(&mut self.random, 0x19) as u8;
        // +12BFE: the page kept; +12EBE: the bonus points, the arrows (+12C35: at 30h, their middle DS:1297 38h),
        // the texts; +12707: the pointer off, the figure; the buffer copied.
        self.creating.arrows_y = ARROWS_Y;
        self.creating.arrows_middle = ARROWS_Y as u8 + 8;
        self.page_texts_made();
        self.drawn.extend([
            Drawn::KeepPage,
            self.bonus_text(),
            Drawn::KeepArrows,
            Drawn::Arrows(ARROWS_Y),
            self.page_texts(),
            Drawn::PointerOff,
            Drawn::Figure(self.figure()),
        ]);
        let pieces = self.pieces_worn();
        self.drawn.extend(pieces);
        self.drawn.push(Drawn::Copied);
        if self.creating.page_there == 0 {
            self.creating.page_there = 1;
            // +12FD5: the sheet's palette; +144BD: a message box (DS:37C5) in the screen's tiles (DS:103A's).
            self.drawn
                .push(Drawn::Palette(picture(crate::sheet_page::PALETTE)));
            let look = (
                crate::sheet_page::FONT,
                crate::interface::MARBLE2,
                crate::sheet_page::COLOUR,
            );
            self.boxed_message(tick, crate::choice::text(ROLLED_TEXT), look);
        }
    }

    /// `+12D48` (DS:1296 1): the spell points (`+15113` with the 0-100 intelligence: the most, and the points
    /// themselves in the creation); the attributes made 0-255 (`+12952`: 100 is FFh) for `record_derive` and the
    /// numbers after it (+64h, +5Fh, +6Ah; the stamina; the resistance, `+173E9` of the endurance / 4),
    /// then back as they were.
    fn record_numbers(&mut self, spell_points: bool) {
        let r = &mut self.player.record;
        if spell_points {
            let points = crate::items::spell_points(r.class, i16::from(r.attributes[1]));
            r.max_magic = points.0;
            if self.player.state & 0x10 != 0 {
                r.magic = points.1;
            }
        }
        let shown = r.attributes;
        for a in &mut r.attributes {
            *a = if *a == 100 {
                0xFF
            } else {
                scale_up(i16::from(*a as i8)) as u8
            };
        }
        crate::items::derive(r);
        let a = r.attributes;
        // +12D86: over `record_derive`'s, +64h the percent of the magic defence (+43h); +5Fh and +6Ah two attributes
        // added in a byte (its carry lost) over C8h and 190h (0 always).
        r.magic_defence_low = crate::items::percent(r.magic_defence) as u8;
        r.willpower_endurance = (u16::from(a[2].wrapping_add(a[5])) / 0xC8) as u8;
        r.strength_intelligence = (u16::from(a[0].wrapping_add(a[1])) / 0x190) as u8;
        r.stamina = (u16::from(a[0]) + u16::from(a[5])) << 6;
        r.resistance = percent_up(u16::from(a[5] >> 2)) as u8;
        r.attributes = shown;
    }
}

impl Arena {
    /// The attributes' screen's handlers: Done (`+31596`, the screen closed); an attribute (`+12E05`: picked,
    /// DS:1296 its place, the arrows moved beside it: y 30h and 8 a row, their middle 8 lower); the arrows
    /// (`+12CCE`: above their middle a point from the bonus to the attribute, while it is under 100; below it, one
    /// back while the attribute is over its base and the bonus under 25; then the record's numbers, the spell
    /// points only while the intelligence is picked: `+12D48` reads DS:1296 as 1); the name (`+12E68`).
    pub(crate) fn attributes_button(&mut self, i: usize, tick: &Tick) {
        match i {
            0 => self.buttons.flags |= 1,
            1..=8 => {
                let picked = (i - 1) as u8;
                self.creating.picked = picked;
                self.creating.arrows_y = 8 * u16::from(picked) + ARROWS_Y;
                self.creating.arrows_middle = (self.creating.arrows_y + 8) as u8;
                // +12E05: the pointer off, the arrows' column put back, the arrows beside the attribute.
                self.drawn.extend([
                    Drawn::PointerOff,
                    Drawn::ArrowsPutBack,
                    Drawn::Arrows(self.creating.arrows_y),
                ]);
            }
            ARROWS => self.attribute_arrows(),
            NAME_BUTTON => self.attribute_name(tick),
            _ => unported("an attributes' button past the eleven (ACD.EXE+37A72)"),
        }
    }

    /// `+12E68`: the name edited again: the pointer off; its place filled in FBh (DS:9288 put back after); the text
    /// editor (`+09EE5`) on the record's name (DS:01AD) with the cursor at its start (CX 0), in the page's font and
    /// colour (DS:102C's, FEh); it begins by emptying the key queue (`+09F20`), its box kept, its text drawn and the
    /// buffer copied. Its run then (`attribute_name_run`).
    fn attribute_name(&mut self, tick: &Tick) {
        let (x, y, width, height, colour) = NAME_FILL;
        self.drawn.extend([Drawn::PointerOff, Drawn::Fill(x, y, width, height, colour)]);
        let editor = editor::Editor::new(self.name_buffer(NAME_MOST), NAME_AT, NAME_SIZE, NAME_MOST, false);
        editor::empty_key_queue(tick);
        let (font, colour) = (crate::sheet_page::FONT, crate::sheet_page::COLOUR);
        self.drawn.extend([
            Drawn::EditorBox { at: NAME_AT, size: NAME_SIZE, font, colour },
            Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true },
        ]);
        self.creating.renaming = Some(editor::Running { editor, ..editor::Running::default() });
        self.attribute_name_run(tick, true);
    }

    /// The name's editor from its wait on: its waits' polls (`edit_poll`), each writing the record's name as it
    /// edits it in place; ended, `+12EA4`: the pointer off, the page put back (`+12DDD`), its texts (`+12721`), the
    /// bonus points (`+12C26`), the arrows (`+12C94`), the buffer copied. True when it ended.
    pub(crate) fn attribute_name_run(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let Some(mut sync) = self.creating.renaming.as_ref().map(|r| r.wait.sync()) else {
            return true;
        };
        let (mut polled, mut passed) = (0, 0);
        loop {
            if arrived {
                if self.arrives(sync, tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let Some(mut running) = self.creating.renaming.take() else {
                return true;
            };
            let edited = self.edit_poll(tick, &mut running);
            self.write_name(&running.editor);
            if let editor::Polled::Ended(_) = edited {
                self.page_texts_made();
                self.drawn.extend([
                    Drawn::PointerOff,
                    Drawn::PagePutBack,
                    self.page_texts(),
                    self.bonus_text(),
                    Drawn::Arrows(self.creating.arrows_y),
                    Drawn::Copied,
                ]);
                return true;
            }
            let next = running.wait.sync();
            self.creating.renaming = Some(running);
            if next != sync {
                (sync, polled, passed) = (next, 0, 0);
            }
        }
    }

    /// `+12CCE` (after 20 retraces, `+12CD9`).
    fn attribute_arrows(&mut self) {
        // A point a round while the button is held, 20 retraces before each, and a click sooner than that after the last is
        // lost (quirk `points_run_while_held`; fixed, a point a click, at once: `button_held`).
        if rrc_runtime::keeps("points_run_while_held") {
            self.retraces(20);
        }
        let i = usize::from(self.creating.picked);
        let r = &mut self.player.record;
        let (Some(&value), Some(&base)) = (r.attributes.get(i), r.base_attributes.get(i)) else {
            unported("the attributes' arrows past the eight (DS:1296)");
            return;
        };
        let up = self.mouse.y <= u16::from(self.creating.arrows_middle);
        let changed = if up {
            if value >= TOP || self.creating.bonus == 0 {
                return;
            }
            // +12D0A: one more, unless past 100 (then as it was, and the record's numbers anyway).
            if value + 1 <= TOP {
                r.attributes[i] = value + 1;
                self.creating.bonus -= 1;
            }
            true
        } else {
            if value <= base || self.creating.bonus >= BONUS_MOST {
                return;
            }
            r.attributes[i] = value - 1;
            self.creating.bonus += 1;
            true
        };
        if changed {
            self.record_numbers(self.creating.picked == 1);
            // +12D32: the page put back, its texts, the bonus points, the arrows; the buffer copied.
            self.page_texts_made();
            self.drawn.extend([
                Drawn::PagePutBack,
                self.page_texts(),
                self.bonus_text(),
                Drawn::Arrows(self.creating.arrows_y),
                Drawn::Copied,
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_is_four_dice_of_six_sides_less_one() {
        assert_eq!(dice(20), (4, 6));
        assert_eq!(dice(25), (5, 6));
        assert_eq!(dice(13), (3, 6), "13 and 1, and 1 again: 15 by 5");
        assert_eq!((scale_up(1), scale_up(21), scale_up(67)), (3, 54, 172));
        assert_eq!(percent_up(53), 21);
    }
}
