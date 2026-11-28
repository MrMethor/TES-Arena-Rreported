//! The mages' guild's Spellmaker (`guild_spellmaker` +1C14D, roadmap phase 5; notes/systems.md, "The mages' guild"):
//! the level written away (`+0A611`), the screen (`spellmaker` +179A4: the spell made in DS:57E6, its page drawn by
//! `spell_page_draw` with `spellmkr.img`), its buttons (DS:5711) polled in `wait_for_click`, and the level back
//! (`+0A6B5`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::{Arena, unported};

/// The data segment's place in the image.
const DS: u32 = 0x3BA00;
/// The page's picture, `spellmkr.img` (DS:5778).
const PICTURE: u32 = 0x5778;
/// A spell's record's bytes (DS:57E6, 85).
const RECORD: usize = 0x55;
/// The buttons (DS:5711): x, y, the right and the bottom, a near handler (FFFFh the exit), 7 of them.
const BUTTONS: u32 = DS + 0x5711;
/// The name's button's handler (DS:5711's first: `+17F3D`), and the name's place in the record.
const NAME: u16 = 0x65FD;
const NAME_AT: usize = 0x34;
/// The class's cost tables (`+17CFB`: a byte an effect, the cost times it over 2): by the player's class byte.
const COST_TABLES: [(u8, u16); 3] = [(0x24, 0x53DB), (0xE5, 0x540D), (0x22, 0x53F4)];

/// The Spellmaker while it runs: the port's own, unmapped (its memory is filled as it opens, `+183BA`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spellmaker {
    /// DS:57E6: the spell made, an 85-byte record (its effects +29h, FFh none).
    pub record: Vec<u8>,
    /// DS:58A9: each effect's cost; DS:5A84: each effect's least target (FFFFh none).
    pub costs: [u16; 3],
    pub targets: [u16; 3],
    /// DS:528F: the effects offered (25 bytes: 1, but 0 for 7, 8 and 14: `+18B51`).
    pub offered: Vec<u8>,
    /// The level's map, floor and second map while the screen runs (`+0A611` lets their memory go).
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    pub map2: Option<Vec<u16>>,
}

/// `+0A1B9`: the cursor for a click `offset` pixels into the text: each character's width taken from it (a space
/// the font's +1 and 1, else the font's byte at the character less 20h) while it stays above 0. Quirk
/// editor_cursor_first_width: the first character's width every time (SI never advanced), past the text's end too
/// (a space first: AH 3Bh left in the width, 0); fixed, each character's own, at most the text's length.
fn cursor_at(font: &crate::interface::Font, text: &[u8], offset: i16) -> u16 {
    let width = |c: u8| if c == b' ' { i16::from(font.byte(1)) + 1 } else { i16::from(font.byte(usize::from(c.wrapping_sub(0x20)))) };
    let (mut left, mut n) = (offset, 0u16);
    if rrc_runtime::keeps("editor_cursor_first_width") {
        let Some(&first) = text.first() else { return 0 };
        let step = if first == b' ' { 0x3B00 | width(first) } else { width(first) };
        while left > 0 {
            left = left.wrapping_sub(step);
            if left <= 0 || step <= 0 {
                break;
            }
            n += 1;
        }
    } else {
        for &c in text {
            if left <= 0 {
                break;
            }
            left = left.wrapping_sub(width(c));
            if left <= 0 {
                break;
            }
            n += 1;
        }
    }
    n
}

/// The page's price: the cost doubled (`+1830C`, a word; quirk spellmaker_cost_word: fixed, at most FFFFh).
fn price(cost: u16) -> u16 {
    if rrc_runtime::keeps("spellmaker_cost_word") { cost.wrapping_shl(1) } else { cost.saturating_mul(2) }
}

/// `+183BA`: the record cleared, its effects none, their costs 0, and the effects offered (`+18B51`).
fn cleared(sm: &mut Spellmaker) {
    sm.record = vec![0; RECORD];
    sm.record[0x29..0x2C].fill(0xFF);
    sm.costs = [0; 3];
    sm.offered = vec![1; 0x19];
    for i in [7, 8, 14] {
        sm.offered[i] = 0;
    }
}

/// `+183E9`: the made spell's cost and spell points. The element made by its effects (`+184DD`); the target at
/// least the most its effects' least targets give (`+18454`: its low byte, and none where the last effect present
/// has FFFFh); the effects' costs (`+18418`: by the class's table, else summed) times the target's steps past each
/// effect's least (`+18484`) and 2, halved (quirk spellmaker_cost_word: the product's low word; fixed, whole, at
/// most FFFFh); the points the cost over the level and 1.
pub(crate) fn cost(sm: &mut Spellmaker, class: u8, level: u16) -> (u16, u16) {
    crate::guild::elemental(&mut sm.record);
    let present: Vec<usize> = (0..3).filter(|&i| sm.record[0x29 + i] != 0xFF).collect();
    let (mut least, mut none) = (0u16, false);
    for &i in &present {
        none = sm.targets[i] == 0xFFFF;
        least = least.max(sm.targets[i]);
    }
    if none {
        least = 0;
    }
    if least as u8 > sm.record[0x24] {
        sm.record[0x24] = least as u8;
    }
    let target = u16::from(sm.record[0x24]);
    let steps = present.iter().fold(0u16, |n, &i| {
        let t = if sm.targets[i] == 0xFFFF { 0 } else { sm.targets[i] };
        n.wrapping_add(target.wrapping_sub(t))
    });
    let program = rrc_runtime::original::program();
    let total = match COST_TABLES.iter().find(|(c, _)| *c == class) {
        Some(&(_, table)) => present.iter().fold(0u16, |n, &i| {
            let m = program.bytes(DS + u32::from(table) + u32::from(sm.record[0x29 + i]), 1)[0];
            n.wrapping_add((u32::from(sm.costs[i]) * u32::from(m) >> 1) as u16)
        }),
        None => sm.costs.iter().fold(0u16, |n, &c| n.wrapping_add(c)),
    };
    let product = u32::from(total) * u32::from(steps.wrapping_add(2));
    let made = if rrc_runtime::keeps("spellmaker_cost_word") {
        (product as u16) >> 1
    } else {
        (product >> 1).min(0xFFFF) as u16
    };
    (made, made / level)
}

impl Arena {
    /// `+1C14D`: the level written away (`+0A611`: the screen and the palette kept, the map and the floor let go),
    /// `pointer_drawn` & FFFEh, the screen (`+179A4`). True while it runs.
    pub(crate) fn spellmaker_open(&mut self, tick: &Tick) -> bool {
        self.drawn.extend([Drawn::KeepScreen, Drawn::PointerForgotten]);
        let mut sm = Spellmaker { map: self.map.take(), floor: self.floor.take(), map2: self.map2.take(), ..Default::default() };
        // +179A4: DS:A89A the record (the player's), DS:A898 the level and 1; the spell cleared (+183BA), the least
        // targets 0 (DS:5A84); the page's block (DS:A890, freed as it closes); `spparts.rci` (DS:5AE8, the effects'
        // parts: the presentation's); DS:102C's font; the page (+18217, DS:101D 0).
        cleared(&mut sm);
        sm.targets = [0; 3];
        if let Some(g) = &mut self.guild {
            g.spellmaker = Some(sm);
        }
        self.spellmaker_drawn();
        if let Some(g) = &mut self.guild {
            g.wait = crate::guild::Wait::Spellmaker;
        }
        !self.guild_poll(tick, true)
    }

    /// The page of the spell made (`+18217` with DS:101D 0: `spellmkr.img`, its cost by `+183E9`).
    fn spellmaker_drawn(&mut self) {
        let class = self.player.record.class;
        let level = u16::from(self.player.record.level) + 1;
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return };
        let (made, points) = cost(sm, class, level);
        let record = sm.record.clone();
        self.spell_page_draw(&record, PICTURE, (price(made), points));
    }

    /// A click on the screen (`+179FC`): the first of DS:5711's buttons it is in (x from its left to its right, y
    /// from its top to before its bottom) runs its handler, the pointer off before (`+0541E`); none, round again.
    /// True while it runs.
    pub(crate) fn spellmaker_clicked(&mut self, tick: &Tick, (x, y): (u16, u16)) -> Option<bool> {
        let program = rrc_runtime::original::program();
        let button = (0..7u32).map(|i| program.u16s(BUTTONS + 10 * i, 5)).find(|b| {
            x >= b[0] && y >= b[1] && x <= b[2] && y < b[3]
        })?;
        let handler = button[4];
        if handler == 0xFFFF {
            self.spellmaker_closed();
            return Some(self.guild_menu_again(tick));
        }
        // +17A22: the pointer taken off before the handler.
        self.drawn.push(Drawn::PointerOff);
        if handler == NAME {
            return Some(self.spellmaker_name(tick, x));
        }
        unported(&format!("the Spellmaker's button at ({:X}h, {:X}h) (its handler {handler:04X}h)", button[0], button[1]));
        None
    }

    /// The name (`+17F3D`): its place put back from the page's block (`+0599C`); the text editor (`+09EE5`) on the
    /// record's name (+34h) at (45h, 30h), 83h by 9, 20h characters at most, in A0h (DS:9288) and DS:102C's font, the
    /// cursor by the click's place (`+0A1B9`). True while it runs.
    fn spellmaker_name(&mut self, tick: &Tick, x: u16) -> bool {
        let Some(sm) = self.guild.as_ref().and_then(|g| g.spellmaker.as_ref()) else { return false };
        let (at, size) = ((0x45, 0x30), (0x83, 9));
        let mut editor = crate::editor::Editor::new(sm.record[NAME_AT..RECORD].to_vec(), at, size, 0x20, false);
        let font = crate::interface::Font::named(crate::sheet_page::FONT);
        editor.cursor = cursor_at(&font, editor.text(), x.wrapping_sub(0x45) as i16);
        self.drawn.extend([
            Drawn::NameBack,
            Drawn::EditorBox { at, size, font: crate::sheet_page::FONT, colour: 0xA0 },
            Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true },
        ]);
        if let Some(g) = &mut self.guild {
            g.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
        }
        self.guild_waits(tick, crate::guild::Wait::SpellmakerName)
    }

    /// The name's editor ended: its buffer the record's name; the click's wait again. True while it runs.
    pub(crate) fn spellmaker_named(&mut self, tick: &Tick, name: &[u8]) -> bool {
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            let n = name.len().min(RECORD - NAME_AT);
            sm.record[NAME_AT..NAME_AT + n].copy_from_slice(&name[..n]);
        }
        self.guild_waits(tick, crate::guild::Wait::Spellmaker)
    }

    /// The exit: the page's block freed (`+06C32`), the palette faded to black and the screen cleared (`+16EF6`),
    /// `spparts.rci` let go (`+09326`); `pointer_drawn` & FFFEh; the level back (`+0A6B5`: the palette black, the
    /// screen back and copied, the palette faded back to the one kept).
    fn spellmaker_closed(&mut self) {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.take()) else { return };
        self.map = sm.map;
        self.floor = sm.floor;
        self.map2 = sm.map2;
        self.drawn.extend([
            Drawn::Darkened,
            Drawn::PointerForgotten,
            Drawn::Black,
            Drawn::ScreenBack,
            Drawn::Copied,
            Drawn::PaletteBack,
        ]);
    }
}

#[cfg(test)]
mod tests {
    /// Quirk `editor_cursor_first_width`: kept, a click 30 pixels into "Wit" counts the W's width (10) each time,
    /// past the text's three characters too; fixed, each character's own (W 10, i 3, t 5), at most the text.
    #[test]
    fn the_name_s_cursor_both_ways() {
        let mut bytes = vec![4u8; 0x80];
        bytes[usize::from(b'W' - 0x20)] = 10;
        bytes[usize::from(b'i' - 0x20)] = 3;
        bytes[usize::from(b't' - 0x20)] = 5;
        let font = crate::interface::Font::from_bytes(bytes);
        assert_eq!(super::cursor_at(&font, b"Wit", 35), 3);
        assert_eq!(super::cursor_at(&font, b"Wit", 55), 5);
        assert_eq!(super::cursor_at(&font, b"", 55), 0);
        rrc_runtime::fix("editor_cursor_first_width");
        assert_eq!(super::cursor_at(&font, b"Wit", 12), 1);
        assert_eq!(super::cursor_at(&font, b"Wit", 55), 3);
    }
}
