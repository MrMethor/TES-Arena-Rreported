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
    /// DS:585B: the slot of the effect chosen or edited.
    #[serde(default)]
    pub slot: usize,
    /// DS:9654: the effects the first list offers, by row; the kinds' list's table (DS:5426's by the effect) and the
    /// attributes' list's (DS:55CD or DS:5561) with its count.
    #[serde(default)]
    pub listed: Vec<u8>,
    #[serde(default)]
    pub kinds: u16,
    #[serde(default)]
    pub third: (u16, u8),
    /// DS:58AF: the effect's cost's factors; the cost's kind (DS:57C4's index, its function at DS:58B5).
    #[serde(default)]
    pub factors: [u16; 3],
    #[serde(default)]
    pub kind: usize,
    /// The effect's panel while it runs.
    #[serde(default)]
    pub panel: Option<Panel>,
    /// DS:9288 as the Spellmaker last set it (its boxes' texts' colour).
    #[serde(default)]
    pub colour: u8,
    /// A choice box while it waits (Edit Effects', New's).
    #[serde(default)]
    pub choice: Option<crate::choice::ChoiceBox>,
    /// The target's list's first (the least target, DS:5691's from it); the effects' list's slots (DS:1238) and what
    /// Edit Effects chose (1 Modify, 2 Delete).
    #[serde(default)]
    pub target_base: u8,
    #[serde(default)]
    pub slots: Vec<u8>,
    #[serde(default)]
    pub edit: u16,
}

/// An effect's panel (`+17A45`): its descriptor's place in segment 3276 (DS:57A2's by the cost's kind), and the
/// panel's place and size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub descriptor: u16,
    pub at: (u16, u16),
    pub size: (u16, u16),
}

/// Segment 3276's place in the image.
const SEG_3276: u32 = 0x32760;
/// The effects' button's handler (DS:5711's second: `+17F7D`), Buy's (`+18517`).
const EFFECTS: u16 = 0x663D;
const BUY: u16 = 0x6BD7;
/// The target's (`+1835C`), the element's (`+18385`) and New's (`+183AC`).
const TARGET: u16 = 0x6A1C;
const ELEMENT: u16 = 0x6A45;
const NEW: u16 = 0x6A6C;
/// The tiles the Spellmaker makes current (`+0756C` with 3 by 3, `+09AF8`): `spparts.rci` (DS:5AE8).
pub(crate) const SPPARTS: crate::interface::Tiles = crate::interface::SPPARTS;
/// The player's book: the record's +367h, A0h bytes (+407h on its next field, a body's gold).
const BOOK: usize = 0xA0;
/// The effects' lists' picture (`popup.img`, DS:4F4C: `+17074` kind 3) and the lists' spec (DS:5006).
const POPUP: u32 = DS + 0x4F4C;
const LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
/// A descriptor's figure: 12h bytes from its +12h (x, y of its arrows, x, y of its number, its least and most, its
/// place in the record's figures, a linked figure's distance, its step).
const FIGURE: u16 = 0x12;

/// A word of the record.
fn word(record: &[u8], at: usize) -> u16 {
    record.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn set_word(record: &mut [u8], at: usize, v: u16) {
    if let Some(b) = record.get_mut(at..at + 2) {
        b.copy_from_slice(&v.to_le_bytes());
    }
}

/// A figure's word in the record: at its place (+0Ch) and twice the slot. The spell's flags (+27h) so too (quirk
/// spellmaker_flags_by_slot; fixed, at +27h itself).
fn figure_place(sm: &Spellmaker, f: u16) -> usize {
    let at = usize::from(seg_word(f + 0x0C));
    if at == 0x27 && !rrc_runtime::keeps("spellmaker_flags_by_slot") { at } else { 2 * sm.slot + at }
}

/// A word of segment 3276 (the effects' panels' descriptors).
fn seg_word(at: u16) -> u16 {
    rrc_runtime::original::program().u16s(SEG_3276 + u32::from(at), 1)[0]
}

/// The figures' rows' height in the lists: DS:102C's font's.
fn list_row() -> u8 {
    crate::interface::Font::named(crate::sheet_page::FONT).byte(0)
}

/// `+18B39`: the effects offered (`+18B51`), each effect of the spell's row (3276:6430, 25 bytes an effect) taken
/// from them.
fn offered(sm: &mut Spellmaker) {
    let program = rrc_runtime::original::program();
    sm.offered = vec![1; 0x19];
    for i in [7, 8, 14] {
        sm.offered[i] = 0;
    }
    for i in 0..3 {
        let e = sm.record[0x29 + i];
        if e != 0xFF {
            let row = program.bytes(SEG_3276 + 0x6430 + u32::from(e) * 0x19, 0x19);
            for (o, &r) in sm.offered.iter_mut().zip(row) {
                *o &= r;
            }
        }
    }
}

/// The slot's effect cleared (`+17F1F`: it, its kind and its attribute FFh).
fn slot_cleared(sm: &mut Spellmaker) {
    let s = sm.slot;
    for at in [0x29, 0x2C, 0x2F] {
        sm.record[at + s] = 0xFF;
    }
}

/// The cost's kinds (DS:57C4's functions, called through DS:58B5): the slot's cost (DS:58A9) from its figures (the
/// record's words at twice the slot and 6 a figure) and the factors (DS:58AF), in words; a division by 0 or past a
/// word is the original's divide error, noted. Quirk spellmaker_flags_by_slot (kinds 7 and 9).
fn effect_cost(sm: &mut Spellmaker) {
    let s = sm.slot;
    let r = &sm.record;
    let p = |i: usize| word(r, 2 * s + 6 * i);
    let f = sm.factors;
    let mul = |a: u16, b: u16| {
        let v = u32::from(a) * u32::from(b);
        (v as u16, (v >> 16) as u16)
    };
    let div = |hi: u16, lo: u16, d: u16| {
        let n = u32::from(hi) << 16 | u32::from(lo);
        (d != 0 && n / u32::from(d) <= 0xFFFF).then(|| (n / u32::from(d)) as u16)
    };
    let flags = if rrc_runtime::keeps("spellmaker_flags_by_slot") { word(r, 2 * s + 0x27) } else { word(r, 0x27) };
    let mut cost = sm.costs[s];
    // +18A1C: the first figure by the first factor, the second over the fifth by the second; the cost set.
    let a1c = |cost: &mut u16| -> Option<u16> {
        let q = div(0, p(1), p(4))?;
        let ax = mul(q, f[1]).0.wrapping_add(mul(p(0), f[0]).0);
        *cost = ax;
        Some(ax)
    };
    // +18A36: the first two figures' mean by the first factor, the next two's over the fifth by the second.
    let a36 = || -> Option<u16> {
        let d = p(0).wrapping_add(p(1)) >> 1;
        let a = p(2).wrapping_add(p(3)) >> 1;
        let q = div(0, a, p(4))?;
        Some(mul(f[0], d).0.wrapping_add(mul(q, f[1]).0))
    };
    let done: Option<()> = (|| {
        match sm.kind {
            0 => cost = a36()?,
            1 => {
                cost = a36()?;
                cost = cost.wrapping_add(mul(p(5), f[2]).0);
            }
            2 | 10 => {
                a1c(&mut cost)?;
            }
            3 | 15 => {
                a1c(&mut cost)?;
                let q = div(0, p(5), 6)?;
                let ax = mul(q, f[2]).0.wrapping_add(cost);
                let (lo, hi) = mul(ax, p(2));
                cost = div(hi, lo, p(3))?;
            }
            4 => {
                let ax = a1c(&mut cost)?;
                let (lo, hi) = mul(ax, p(5));
                cost = div(hi, lo, p(2))?;
            }
            5 | 16 => {
                // +18A07: the first figure by the first factor, set; the sixth over 5 by the second (DIV CL: the
                // remainder left in AH, which the multiplication takes as the high byte; changes nothing: the panels
                // of kinds 5 and 16, Fortify's and Drain's, step that figure by 5 from 5 and 15, so the remainder is
                // always 0); +189FA: and the cost, by the fifth figure, over the second.
                cost = mul(p(0), f[0]).0;
                let q = p(5) / 5;
                if q > 0xFF {
                    return None;
                }
                let ax = (p(5) % 5) << 8 | q;
                let ax = mul(ax, f[1]).0.wrapping_add(cost);
                let (lo, hi) = mul(ax, p(4));
                cost = div(hi, lo, p(1))?;
            }
            6 | 12 => cost = mul(p(0), f[0]).0,
            7 => {
                cost = mul(p(0), f[0]).0;
                let mut ax = mul(p(5), f[1]).0.wrapping_add(cost);
                if flags & 0x80 != 0 {
                    ax = ax.wrapping_add(ax);
                }
                cost = ax;
            }
            8 => {
                let ax = a1c(&mut cost)?;
                cost = cost.wrapping_add(ax);
            }
            9 => {
                let mut ax = a1c(&mut cost)?;
                if flags & 0x100 == 0 {
                    ax = ax.wrapping_shl(2);
                }
                let (lo, hi) = mul(ax, p(5));
                cost = div(hi, lo, p(2))?;
            }
            11 => {
                a1c(&mut cost)?;
                cost = cost.wrapping_add(mul(p(5), f[2]).0);
            }
            13 => {
                a1c(&mut cost)?;
                let q = div(0, p(5), p(2))?;
                cost = cost.wrapping_add(mul(q, f[2]).0);
            }
            14 => {
                cost = mul(p(0), f[0]).0;
                let q = div(0, 0x3C_u16.wrapping_sub(p(1)), 5)?;
                cost = cost.wrapping_add(mul(q, f[1]).0);
                let q = div(0, p(4), 0x1E)?;
                cost = cost.wrapping_add(mul(q, f[2]).0);
            }
            _ => return None,
        }
        Some(())
    })();
    if done.is_none() {
        unported("an effect's cost dividing by 0 or past a word: the original's divide error (DS:57C4's functions)");
    }
    sm.costs[s] = cost;
}

/// `+0A1B9`: the cursor for a click `offset` pixels into the text: each character's width taken from it (a space
/// the font's +1 and 1, else the font's byte at the character less 20h) while it stays above 0. Quirk
/// editor_cursor_first_width: the first character's width every time (SI never advanced), past the text's end too
/// (a space first: AH 3Bh left in the width, 0); fixed, each character's own, at most the text's length.
pub(crate) fn cursor_at(font: &crate::interface::Font, text: &[u8], offset: i16) -> u16 {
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

/// `+18454`: the least target the spell's effects allow (the most of theirs, DS:5A84), and whether the last effect
/// present has none (FFFFh: CF, the least 0). Quirk spellmaker_least_target_none: an earlier effect's FFFFh counts in
/// the most; fixed, those with none are left out.
fn least_target(sm: &Spellmaker) -> (u16, bool) {
    let (mut least, mut none) = (0u16, false);
    for i in (0..3).filter(|&i| sm.record[0x29 + i] != 0xFF) {
        none = sm.targets[i] == 0xFFFF;
        if !none || rrc_runtime::keeps("spellmaker_least_target_none") {
            least = least.max(sm.targets[i]);
        }
    }
    if none { (0, true) } else { (least, false) }
}

/// `+183E9`: the made spell's cost and spell points. The element made by its effects (`+184DD`); the target at
/// least the most its effects' least targets give (`+18454`: its low byte, and none where the last effect present
/// has FFFFh); the effects' costs (`+18418`: by the class's table, else summed) times the target's steps past each
/// effect's least (`+18484`) and 2, halved (quirk spellmaker_cost_word: the product's low word; fixed, whole, at
/// most FFFFh); the points the cost over the level and 1.
pub(crate) fn cost(sm: &mut Spellmaker, class: u8, level: u16) -> (u16, u16) {
    crate::guild::elemental(&mut sm.record);
    let present: Vec<usize> = (0..3).filter(|&i| sm.record[0x29 + i] != 0xFF).collect();
    let (least, _) = least_target(sm);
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
        self.map_let_go();
        // +179A4: DS:A89A the record (the player's), DS:A898 the level and 1; the spell cleared (+183BA), the least
        // targets 0 (DS:5A84); the page's block (DS:A890, freed as it closes); `spparts.rci` (DS:5AE8, the effects'
        // parts: the presentation's); DS:102C's font; the page (+18217, DS:101D 0).
        cleared(&mut sm);
        sm.targets = [0; 3];
        if let Some(g) = &mut self.guild {
            g.spellmaker = Some(sm);
        }
        // +179E9: its tiles made current.
        self.drawn.push(Drawn::Tiles(SPPARTS));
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
        sm.colour = 0xA0;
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
        if handler == EFFECTS {
            return Some(self.spellmaker_effects(tick));
        }
        if handler == BUY {
            return Some(self.spellmaker_buy(tick));
        }
        if handler == TARGET {
            return Some(self.spellmaker_target(tick));
        }
        if handler == ELEMENT {
            return Some(self.spellmaker_element(tick));
        }
        if handler == NEW {
            return Some(self.spellmaker_new(tick));
        }
        unported(&format!("the Spellmaker's button at ({:X}h, {:X}h) (its handler {handler:04X}h)", button[0], button[1]));
        None
    }

    /// The name (`+17F3D`): its place put back from the page's block (`+0599C`); the text editor (`+09EE5`) on the
    /// record's name (+34h) at (45h, 30h), 83h by 9, 20h characters at most, in A0h (DS:9288) and DS:102C's font, the
    /// cursor by the click's place (`+0A1B9`). True while it runs.
    fn spellmaker_name(&mut self, tick: &Tick, x: u16) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        sm.colour = 0xA0;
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

    /// The effects (`+17F7D`): with none, the first slot's effect chosen at once (`+17E9E`); else Edit Effects (not
    /// ported yet). True while it runs.
    fn spellmaker_effects(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        if sm.record[0x29..0x2C].iter().all(|&e| e == 0xFF) {
            sm.slot = 0;
            return self.effect_category(tick);
        }
        self.edit_effects(tick)
    }

    /// Edit Effects (`+17FBF`: DS:59A1, "AMD"; Add's texts' colour codes, DS:59BE and DS:59C1, D6h and D8h while a
    /// slot is free, else 0: the codes take it as a colour, so Add is drawn in colour 0). True while it runs.
    fn edit_effects(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let mut b = crate::choice::ChoiceBox::in_program(0x59A1, 0x59B1, 0x59B5, crate::interface::SCREEN_CLIP, SPPARTS);
        b.font = crate::sheet_page::FONT;
        b.colour = sm.colour;
        if !sm.record[0x29..0x2C].contains(&0xFF) {
            // The text at DS:59BD up to its line's end, the two colours 0 (a colour code takes the byte after it, so
            // the NUL there doesn't end it).
            let mut add = rrc_runtime::original::program().bytes(DS + 0x59BD, 8).to_vec();
            add[1] = 0;
            add[4] = 0;
            b.options[0] = add;
        }
        sm.choice = Some(b.clone());
        if !self.open_choice(tick, &b) {
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        self.guild_waits(tick, crate::guild::Wait::EditEffects)
    }

    /// Edit Effects answered: none, back; Add, the first free slot's figures cleared and its effect chosen (none
    /// free: the box again); Modify or Delete, the effect by their list (`+17074` kind 3, their names by `+1865F`), or
    /// the only one at once. True while it runs.
    pub(crate) fn edit_effects_answered(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        use crate::guild::Wait;
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        sm.choice = None;
        let Some(i) = choice else { return self.guild_waits(tick, Wait::Spellmaker) };
        if i == 0 {
            let Some(slot) = sm.record[0x29..0x2C].iter().position(|&e| e == 0xFF) else {
                return self.edit_effects(tick);
            };
            sm.slot = slot;
            for f in 0..6 {
                set_word(&mut sm.record, 2 * slot + 6 * f, 0);
            }
            return self.effect_category(tick);
        }
        sm.edit = i as u16;
        sm.slots = (0..3u8).filter(|&s| sm.record[0x29 + usize::from(s)] != 0xFF).collect();
        // +17FE5: the names one after another in DS:1044 (`+1865F`), a 0 after them.
        let first = sm.slots.first().map(|&s| crate::guild::effect_name(&sm.record, usize::from(s)));
        self.texts_first = first.and_then(|name| name.first().copied()).unwrap_or(0);
        if sm.slots.len() == 1 {
            let slot = sm.slots[0];
            if i != 1 {
                sm.record[0x24] = 0;
            }
            return self.effect_edited(tick, slot);
        }
        let texts = sm.slots.iter().map(|&s| crate::guild::effect_name(&sm.record, usize::from(s))).collect();
        self.spellmaker_list(tick, texts, Wait::EffectsChosen)
    }

    /// The effect Edit Effects chose: Modify, its panel (`+180DE`); Delete (`+18055`), its cost 0, it, its kind and
    /// attribute FFh, its figures 0, the page again (with more than one, the target kept: quirk
    /// spellmaker_delete_keeps_target). True while it runs.
    pub(crate) fn effect_edited(&mut self, tick: &Tick, slot: u8) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let s = usize::from(slot);
        sm.slot = s;
        if sm.edit == 1 {
            return self.effect_set_up(tick);
        }
        if !rrc_runtime::keeps("spellmaker_delete_keeps_target") {
            sm.record[0x24] = 0;
        }
        sm.costs[s] = 0;
        slot_cleared(sm);
        for f in 0..6 {
            set_word(&mut sm.record, 2 * s + 6 * f, 0);
        }
        self.spellmaker_drawn();
        self.guild_waits(tick, crate::guild::Wait::Spellmaker)
    }

    /// The target (`+1835C`): none where the last effect has no least target; else DS:5691's from the least, 5 less it
    /// of them, in `+17074`'s list (kind 3); chosen, the record's +24h the least and the row, the page again. True
    /// while it runs.
    fn spellmaker_target(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let (least, none) = least_target(sm);
        if none {
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        if least > 5 {
            unported("the target's list from past its five (DS:5691's)");
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        sm.target_base = least as u8;
        let texts = (least..5).map(|i| crate::texts::nth_text(DS + 0x5691, usize::from(i)).into_bytes()).collect();
        self.spellmaker_list(tick, texts, crate::guild::Wait::TargetList)
    }

    /// The element (`+18385`): the record's made by its effects (`+184DD`); none marked, no list; else DS:566F's five
    /// (the sixth, DS:568C, emptied while it shows) in `+17074`'s list (kind 3); chosen, the record's +26h, the page
    /// again. True while it runs.
    fn spellmaker_element(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        crate::guild::elemental(&mut sm.record);
        let program = rrc_runtime::original::program();
        let marked = sm.record[0x29..0x2C]
            .iter()
            .any(|&e| e != 0xFF && program.bytes(DS + 0x5458 + u32::from(e), 1)[0] != 0);
        if !marked {
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        let texts = (0..5).map(|i| crate::texts::nth_text(DS + 0x566F, i).into_bytes()).collect();
        self.spellmaker_list(tick, texts, crate::guild::Wait::ElementList)
    }

    /// New (`+183AC`): "Are you sure ?" (`+16226`: DS:4B50, "YN"); Yes, the spell cleared (`+183BA`) and the page
    /// again. True while it runs.
    fn spellmaker_new(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let mut b = crate::choice::ChoiceBox::in_program(0x4B50, 0x4B60, 0x4B63, crate::interface::SCREEN_CLIP, SPPARTS);
        b.font = crate::sheet_page::FONT;
        b.colour = sm.colour;
        sm.choice = Some(b.clone());
        if !self.open_choice(tick, &b) {
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        self.guild_waits(tick, crate::guild::Wait::SpellmakerNew)
    }

    /// New answered: Yes, the spell cleared and the page again. True while it runs.
    pub(crate) fn spellmaker_new_answered(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        sm.choice = None;
        if choice == Some(0) {
            cleared(sm);
            self.spellmaker_drawn();
        }
        self.guild_waits(tick, crate::guild::Wait::Spellmaker)
    }

    /// The Spellmaker's choice box while it waits.
    pub(crate) fn spellmaker_choice(&self) -> Option<crate::choice::ChoiceBox> {
        self.guild.as_ref().and_then(|g| g.spellmaker.as_ref()).and_then(|sm| sm.choice.clone())
    }

    /// `+17E9E`: the effects offered (`+18B39`) by name (DS:52C1's) in `+17074`'s list (kind 3). True while it runs.
    fn effect_category(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        offered(sm);
        sm.listed = (0..0x19u8).filter(|&i| sm.offered[usize::from(i)] != 0).collect();
        let texts = sm.listed.iter().map(|&e| crate::texts::nth_text(DS + 0x52C1, usize::from(e)).into_bytes()).collect();
        self.spellmaker_list(tick, texts, crate::guild::Wait::EffectList)
    }

    /// `+17074` with kind 3: `button_flags` kept and cleared, `popup.img` over the buffer kept whole, the texts in
    /// DS:102C's font (the current one) in D5h, DS:5006's list. True while it runs.
    fn spellmaker_list(&mut self, tick: &Tick, texts: Vec<Vec<u8>>, wait: crate::guild::Wait) -> bool {
        let Some(g) = &mut self.guild else { return false };
        g.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut g.list);
        let count = texts.len() as u16;
        self.list.texts = texts;
        self.list.font = crate::sheet_page::FONT;
        self.list.colours = [0xD5, 0, 0xF9, 0xF2, 0xF5];
        self.list_popup(POPUP);
        self.open_list(tick, LIST, count, list_row());
        self.guild_list_swapped();
        self.guild_waits(tick, wait)
    }

    /// One round of the Spellmaker's lists (their own state swapped in).
    pub(crate) fn spellmaker_list_poll(&mut self, tick: &Tick) -> Option<u16> {
        self.guild_list_swapped();
        let row = self.list_poll(tick, LIST, list_row());
        self.guild_list_swapped();
        row
    }

    /// A list's row chosen (`+17074`'s end: the buffer put back, `button_flags` back): the effect (`+17EAE`, none
    /// clearing the slot, `+17F1F`); its kind (`+17ED7`: DS:5426's by the effect, DS:56F5 of them; none clearing it),
    /// and for DS:563A's third or DS:5652's, its attribute (`+17F03`: DS:55CD's 8, or DS:5561's 3 for DS:5652's not
    /// first; +2Fh its count's nibble over its row's; quirk spellmaker_attribute_cancel: none unchecked, the last); then
    /// its panel (`+180DE`). True while it runs.
    pub(crate) fn effect_listed(&mut self, tick: &Tick, wait: crate::guild::Wait, row: u16) -> bool {
        use crate::guild::Wait;
        self.drawn.push(Drawn::PutBackBuffer);
        if let Some(g) = &self.guild {
            self.buttons.flags = g.button_flags;
        }
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let program = rrc_runtime::original::program();
        let s = sm.slot;
        if matches!(wait, Wait::TargetList | Wait::ElementList | Wait::EffectsChosen) {
            if row == crate::listbox::NONE {
                return self.guild_waits(tick, Wait::Spellmaker);
            }
            match wait {
                Wait::TargetList => sm.record[0x24] = (row as u8).wrapping_add(sm.target_base),
                Wait::ElementList => sm.record[0x26] = row as u8,
                _ => {
                    let slot = sm.slots.get(usize::from(row)).copied().unwrap_or(0);
                    return self.effect_edited(tick, slot);
                }
            }
            self.spellmaker_drawn();
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        if row == crate::listbox::NONE && !(wait == Wait::EffectAttribute && rrc_runtime::keeps("spellmaker_attribute_cancel")) {
            slot_cleared(sm);
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        match wait {
            Wait::EffectList => {
                let Some(&e) = sm.listed.get(usize::from(row)) else {
                    unported("a row past the effects listed (DS:9654 read on)");
                    return self.guild_waits(tick, Wait::Spellmaker);
                };
                sm.record[0x29 + s] = e;
                let table = program.u16s(DS + 0x5426 + 2 * u32::from(e), 1)[0];
                if table != 0 {
                    let count = program.u16s(DS + 0x56F5 + 2 * u32::from(e), 1)[0];
                    sm.kinds = table;
                    let texts = (0..usize::from(count))
                        .map(|i| crate::texts::nth_text(DS + u32::from(table), i).into_bytes())
                        .collect();
                    return self.spellmaker_list(tick, texts, Wait::EffectKind);
                }
            }
            Wait::EffectKind => {
                sm.record[0x2C + s] = row as u8;
                let table = sm.kinds;
                if (table == 0x563A && row == 2) || table == 0x5652 {
                    let (list, count) = if table == 0x5652 && row != 0 { (0x5561u16, 3u8) } else { (0x55CD, 8) };
                    sm.third = (list, count);
                    let texts = (0..usize::from(count))
                        .map(|i| crate::texts::nth_text(DS + u32::from(list), i).into_bytes())
                        .collect();
                    return self.spellmaker_list(tick, texts, Wait::EffectAttribute);
                }
            }
            // +17074's end made a row at or past the count the last (+172C9, the low byte only), so a cancel (quirk
            // spellmaker_attribute_cancel, kept) is the last attribute (Luck, or DS:5561's third), its panel set up as
            // for a chosen one (AH, FFh then, is the set-up's own again by +1865F before +18192 takes AX: the cost's
            // kind and descriptor are the effect's).
            _ => {
                let (count, low) = (sm.third.1, row as u8);
                sm.record[0x2F + s] = count << 4 | if count > low { low } else { count.wrapping_sub(1) };
            }
        }
        self.effect_set_up(tick)
    }

    /// `+180DE`: the slot's effect's panel set up: the effects offered again (`+18B39`); its cost's factors (DS:58AF:
    /// three words at DS:58B7 plus DS:54D5's by the effect, or from DS:5543 on the word there at its kind); its least
    /// target (DS:5A84: DS:54A3's, but past 5 and not FFFFh a byte there at an index, quirk
    /// spellmaker_least_target_index); its title (`+1865F`); its picture (`form%d.img`, or `form%da.img` from 80h, by
    /// DS:5507's, or from 0, FEh and FFh by the kind in DS:55BE's, DS:55A3's or, for the first effect, DS:5543's) and
    /// its cost's kind (the number less 1; from 80h its low bits, 4 and 6 made 10h and 11h); the panel (`+17A45`).
    fn effect_set_up(&mut self, tick: &Tick) -> bool {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        let program = rrc_runtime::original::program();
        let s = sm.slot;
        let e = sm.record[0x29 + s];
        let kind = sm.record[0x2C + s];
        offered(sm);
        let word_at = |at: u32| program.u16s(DS + at, 1)[0];
        let mut at = word_at(0x54D5 + 2 * u32::from(e));
        if at >= 0x5543 {
            at = word_at(u32::from(at) + 2 * u32::from(kind));
        }
        for i in 0..3 {
            sm.factors[i] = word_at(0x58B7 + u32::from(at) + 2 * i as u32);
        }
        let least = word_at(0x54A3 + 2 * u32::from(e));
        sm.targets[s] = if least <= 5 || least == 0xFFFF {
            least
        } else {
            let index = if rrc_runtime::keeps("spellmaker_least_target_index") { sm.record[3 + s] } else { kind };
            program.bytes(DS + u32::from(least) + u32::from(index), 1)[0] as i8 as i16 as u16
        };
        let title = crate::guild::effect_name(&sm.record, s);
        let mut n = program.bytes(DS + 0x5507 + u32::from(e), 1)[0];
        if matches!(n, 0 | 0xFE | 0xFF) {
            let table = if n == 0 { 0x55BE } else if e != 0 { 0x55A3 } else { 0x5543 };
            n = program.bytes(DS + table + u32::from(kind), 1)[0];
        }
        let format = crate::choice::text(DS + if n & 0x80 != 0 { 0x5846 } else { 0x583B });
        let picture = crate::status::sprintf(&format, &[crate::status::Arg::U(u16::from(n & 0x7F))]);
        let mut k = u16::from(n);
        if n & 0x80 != 0 {
            k = match k & 0x7F {
                4 => 0x10,
                6 => 0x11,
                k => k,
            };
        }
        let index = k.wrapping_sub(1);
        if index > 0x10 {
            unported("an effect's cost's kind past DS:57C4's (its descriptor past DS:57A2's)");
            return self.guild_waits(tick, crate::guild::Wait::Spellmaker);
        }
        sm.kind = usize::from(index);
        let descriptor = word_at(0x57A2 + 2 * u32::from(index));
        self.panel_open(tick, title, String::from_utf8_lossy(&picture).into_owned(), descriptor)
    }

    /// `+17A45`: DS:9288 FFh, DS:102C's font; the buffer kept whole (`+184AA`); the picture read and centred (at A0h
    /// less half its width, 64h less half its height) and drawn (`+05828`), the title centred on its middle 0Ah below
    /// its top (`+05364`), the panel kept (`+08F26`, a block); each figure kept in its range (but those with a negative
    /// least), drawn (`+17D50`); the cost (DS:58B5) and drawn (`+17CAB`); `pointer_drawn` & FFFEh; its loop
    /// (`click`). True while it runs.
    fn panel_open(&mut self, tick: &Tick, title: Vec<u8>, picture: String, descriptor: u16) -> bool {
        let img = crate::textures::picture(&picture);
        let size = (word(img, 4), word(img, 6));
        let at = (0xA0u16.wrapping_sub(size.0 >> 1), 0x64u16.wrapping_sub(size.1 >> 1));
        self.drawn.extend([
            Drawn::KeepBuffer,
            Drawn::PicturePlaced(picture, at.0, at.1),
            Drawn::Centred {
                font: crate::sheet_page::FONT,
                text: title,
                x: at.0.wrapping_add(size.0 >> 1),
                y: at.1.wrapping_add(0x0A),
                colour: 0xFF,
            },
            Drawn::PanelKept { at, size },
        ]);
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        sm.colour = 0xFF;
        let panel = Panel { descriptor, at, size };
        sm.panel = Some(panel);
        let count = seg_word(descriptor + 4);
        for i in 0..count {
            let f = descriptor + FIGURE + FIGURE * i;
            let (least, most) = (seg_word(f + 8) as i16, seg_word(f + 0x0A) as i16);
            if least < 0 {
                continue;
            }
            let place = 2 * sm.slot + usize::from(seg_word(f + 0x0C));
            let v = word(&sm.record, place) as i16;
            if v < least {
                set_word(&mut sm.record, place, least as u16);
            } else if v > most {
                set_word(&mut sm.record, place, most as u16);
            }
        }
        for i in 0..count {
            self.figure_drawn(descriptor + FIGURE + FIGURE * i);
        }
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            effect_cost(sm);
        }
        self.panel_cost_drawn();
        self.drawn.push(Drawn::PointerForgotten);
        self.guild_waits(tick, crate::guild::Wait::EffectPanel)
    }

    /// `+17D50`: a figure's number's place put back from the panel kept (`+17E53`: 1Ah by 0Ch from 2 left of it), its
    /// number (`+07052`) ending at 0Ch past it (1Dh with a most past 100), a row down, in FFh (`+09370`); a figure with
    /// a negative least (a switch) not ported.
    fn figure_drawn(&mut self, f: u16) {
        let Some(sm) = self.guild.as_ref().and_then(|g| g.spellmaker.as_ref()) else { return };
        let Some(panel) = sm.panel else { return };
        let (x, y) = (seg_word(f + 4), seg_word(f + 6));
        let place = figure_place(sm, f);
        let v = word(&sm.record, place);
        let (least, most) = (seg_word(f + 8) as i16, seg_word(f + 0x0A) as i16);
        let cell = |x: u16, y: u16| Drawn::PanelCell(panel.at.0.wrapping_add(x).wrapping_sub(2), panel.at.1.wrapping_add(y));
        self.drawn.push(cell(x, y));
        if least < 0 {
            // +17D9D: a switch, shown where its bit is set and its link is negative, or clear and not: its place and its
            // linked one's put back, then a mark (-1: DS:585D's 3 by 3, a pixel in) or its rectangle's FFh made D5h
            // (-2, `+09D84`).
            let link = seg_word(f + 0x0E) as i16;
            if (v & most as u16 != 0) != (link < 0) {
                return;
            }
            let (px, py) = (seg_word(f), seg_word(f + 2));
            let l = (f as i16).wrapping_add(link.wrapping_mul(FIGURE as i16)) as u16;
            self.drawn.extend([cell(px, py), cell(seg_word(l), seg_word(l + 2))]);
            let (ax, ay) = (panel.at.0.wrapping_add(px), panel.at.1.wrapping_add(py));
            self.drawn.push(if least == -1 {
                let pixels = rrc_runtime::original::program().bytes(DS + 0x585D, 9).to_vec();
                Drawn::Block { x: ax.wrapping_add(1), y: ay.wrapping_add(1), size: (3, 3), pixels }
            } else {
                Drawn::Remapped { x: ax, y: ay, size: (x.wrapping_sub(px), y.wrapping_sub(py)), from: 0xFF, to: 0xD5 }
            });
            return;
        }
        let right = x.wrapping_add(if most > 100 { 0x1D } else { 0x0C });
        self.drawn.push(Drawn::RightText {
            font: crate::sheet_page::FONT,
            colour: 0xFF,
            text: v.to_string().into_bytes(),
            x: panel.at.0.wrapping_add(right),
            y: panel.at.1.wrapping_add(y).wrapping_add(1),
        });
    }

    /// `+17CAB`: the slot's cost doubled (by the class's table, `+17CFB`, times it and halved) at the descriptor's
    /// +6, +8, its place put back first, in FFh.
    fn panel_cost_drawn(&mut self) {
        let class = self.player.record.class;
        let Some(sm) = self.guild.as_ref().and_then(|g| g.spellmaker.as_ref()) else { return };
        let Some(panel) = sm.panel else { return };
        let mut v = sm.costs[sm.slot].wrapping_add(sm.costs[sm.slot]);
        if let Some(&(_, table)) = COST_TABLES.iter().find(|(c, _)| *c == class) {
            let e = sm.record[0x29 + sm.slot];
            let m = rrc_runtime::original::program().bytes(DS + u32::from(table) + u32::from(e), 1)[0];
            v = (u32::from(v) * u32::from(m) >> 1) as u16;
        }
        let (x, y) = (seg_word(panel.descriptor + 6), seg_word(panel.descriptor + 8));
        let (x, y) = (panel.at.0.wrapping_add(x), panel.at.1.wrapping_add(y));
        self.drawn.extend([
            Drawn::PanelCell(x.wrapping_sub(2), y),
            Drawn::Texts { font: crate::sheet_page::FONT, colour: 0xFF, texts: vec![(x, y, v.to_string().into_bytes())] },
        ]);
    }

    /// A round of the panel's loop (`+17B7C`): 8 retraces (`+06BDE`), the pointer drawn, `wait_for_click`'s poll.
    pub(crate) fn panel_round(&mut self, tick: &Tick) -> Option<(u16, u16)> {
        self.retraces(8);
        let clicked = self.poll_click(tick);
        let (x, y) = (self.mouse.x, self.mouse.y);
        match self.drawn.last_mut() {
            Some(Drawn::Poll(px, py)) => (*px, *py) = (x, y),
            _ => self.drawn.push(Drawn::Poll(x, y)),
        }
        clicked
    }

    /// A click on the panel (`+17B8C`: the pointer taken off): in Done (the descriptor's +0Ah to +10h), its end; on a
    /// figure's arrows (9 by 0Dh from its place: the upper 6 rows up a step, the rest down), its number moved within
    /// its range (else nothing), a linked figure kept at or past it (its distance positive) or at or before it
    /// (negative); drawn again, the cost and its drawing, and the linked one drawn. None: round again.
    pub(crate) fn panel_clicked(&mut self, tick: &Tick, (x, y): (u16, u16)) -> Option<bool> {
        self.drawn.push(Drawn::PointerOff);
        let sm = self.guild.as_ref().and_then(|g| g.spellmaker.as_ref())?;
        let panel = sm.panel?;
        let d = panel.descriptor;
        let (rx, ry) = (x.wrapping_sub(panel.at.0), y.wrapping_sub(panel.at.1));
        if ry >= seg_word(d + 0x0C) {
            if ry > seg_word(d + 0x10) || rx < seg_word(d + 0x0A) || rx > seg_word(d + 0x0E) {
                return None;
            }
            return Some(self.panel_closed(tick));
        }
        let count = seg_word(d + 4);
        let f = (0..count).map(|i| d + FIGURE + FIGURE * i).find(|&f| {
            let (fx, fy) = (seg_word(f), seg_word(f + 2));
            rx >= fx && ry >= fy && rx <= fx.wrapping_add(9) && ry <= fy.wrapping_add(0x0D)
        })?;
        let up = ry.wrapping_sub(seg_word(f + 2)) <= 5;
        let step = if up { seg_word(f + 0x10) } else { seg_word(f + 0x10).wrapping_neg() };
        let (least, most, link) = (seg_word(f + 8) as i16, seg_word(f + 0x0A) as i16, seg_word(f + 0x0E) as i16);
        let sm = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut())?;
        let place = figure_place(sm, f);
        let v = if least < 0 {
            // +17C0D: a switch: its bit set where its link is negative, else cleared.
            let w = word(&sm.record, place);
            (if link < 0 { w | most as u16 } else { w & !(most as u16) }) as i16
        } else {
            let v = word(&sm.record, place).wrapping_add(step) as i16;
            if v < least || v > most {
                return None;
            }
            v
        };
        let linked = (link != 0).then(|| (f as i16).wrapping_add(link.wrapping_mul(FIGURE as i16)) as u16);
        if let Some(l) = linked.filter(|_| least >= 0) {
            let lp = figure_place(sm, l);
            let lv = word(&sm.record, lp) as i16;
            if (link > 0 && v >= lv) || (link < 0 && v < lv) {
                set_word(&mut sm.record, lp, v as u16);
            }
        }
        set_word(&mut sm.record, place, v as u16);
        self.figure_drawn(f);
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            effect_cost(sm);
        }
        self.panel_cost_drawn();
        if let Some(l) = linked {
            self.figure_drawn(l);
        }
        None
    }

    /// Done (`+17C9A`): the panel's block freed, the buffer put back whole (`+184C8`), `pointer_drawn` & FFFEh; the
    /// page drawn again (`+18217`). True while it runs.
    fn panel_closed(&mut self, tick: &Tick) -> bool {
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            sm.panel = None;
        }
        self.drawn.extend([Drawn::PutBackBuffer, Drawn::PointerForgotten]);
        self.spellmaker_drawn();
        self.guild_waits(tick, crate::guild::Wait::Spellmaker)
    }

    /// A message box of the Spellmaker's (`+1730C`: DS:102C's font, `spparts.rci`'s tiles, in D6h) centred on the clip.
    fn spellmaker_message(&mut self, tick: &Tick, text: u16) {
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            sm.colour = 0xD6;
        }
        // The clip then the screen's: the guild's opening set it (`+16DD6`'s `+09A98`), the port's carried clip not.
        let clip = crate::interface::SCREEN_CLIP;
        self.boxed_message_in(tick, crate::choice::text(DS + u32::from(text)), (crate::sheet_page::FONT, SPPARTS, 0xD6), clip);
    }

    /// Buy (`+18517`): with no name, DS:5AAB; with no effect, DS:5AC6; else the cost into the record (+32h) and the
    /// price (`+183E9` again, doubled in a word: quirk spellmaker_cost_word); short of gold, DS:5A4F; the first of
    /// the player's own 32 records with no name (3276:2A80 on): none, DS:5A8A and the spell cleared; else the record
    /// copied there, its number with 80h put in the book (quirk spellmaker_spells_past_book), the gold less the price,
    /// DS:5A1E, the own records written to SPELLS (`+2A3BB`), the spell cleared (`+183BA`); the page again. True
    /// while it runs.
    fn spellmaker_buy(&mut self, tick: &Tick) -> bool {
        use crate::guild::Wait;
        let class = self.player.record.class;
        let level = u16::from(self.player.record.level) + 1;
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) else { return false };
        if sm.record[NAME_AT] == 0 {
            self.spellmaker_message(tick, 0x5AAB);
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        if sm.record[0x29..0x2C].iter().all(|&e| e == 0xFF) {
            self.spellmaker_message(tick, 0x5AC6);
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        let (made, _) = cost(sm, class, level);
        set_word(&mut sm.record, 0x32, made);
        let (made, _) = cost(sm, class, level);
        let price = u32::from(price(made));
        if self.player.gold < price {
            self.spellmaker_message(tick, 0x5A4F);
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        let free = (0..0x20).find(|&i| self.spells.own.get(i * RECORD + NAME_AT).is_some_and(|&b| b == 0));
        let Some(slot) = free else {
            self.spellmaker_message(tick, 0x5A8A);
            if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
                cleared(sm);
            }
            self.spellmaker_drawn();
            return self.guild_waits(tick, Wait::Spellmaker);
        };
        let count = usize::from(self.player.record.spells);
        if count >= BOOK && !rrc_runtime::keeps("spellmaker_spells_past_book") {
            // As where no own record is left, the spell kept: said, for a wait at once would take the same click again.
            self.spellmaker_message(tick, 0x5A8A);
            return self.guild_waits(tick, Wait::Spellmaker);
        }
        let record = sm.record.clone();
        self.spells.own[slot * RECORD..slot * RECORD + RECORD].copy_from_slice(&record);
        let number = slot as u8 | 0x80;
        match count {
            ..BOOK => self.player.record.spell_list.0[count] = number,
            BOOK | 0xA1 => {
                let mut gold = self.player.record.gold.to_le_bytes();
                gold[count - BOOK] = number;
                self.player.record.gold = u16::from_le_bytes(gold);
            }
            _ => unported("a spell inscribed past the book and the record's +407h: its next fields (+409h on)"),
        }
        if let Some(at) = self.spells.known.get_mut(count) {
            *at = number;
        }
        self.saved.set_engine_byte(crate::creation::RECORD_SPELLS + 1 + count, number);
        self.player.record.spells = self.player.record.spells.wrapping_add(1);
        self.saved.set_engine_byte(crate::creation::RECORD_SPELLS, self.player.record.spells);
        self.player.gold -= price;
        self.spellmaker_message(tick, 0x5A1E);
        // +2A3BB: the own records (AA0h bytes) written to SPELLS.<save_slot> in the running files.
        let name = format!("SPELLS.{:02}", self.games.slot);
        if let Err(e) = rrc_runtime::original::save(&name, &self.spells.own) {
            unported(&format!("the own spells written back: {e}"));
        }
        if let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.as_mut()) {
            cleared(sm);
        }
        self.spellmaker_drawn();
        self.guild_waits(tick, Wait::Spellmaker)
    }

    /// The exit: the page's block freed (`+06C32`), the palette faded to black and the screen cleared (`+16EF6`),
    /// `spparts.rci` let go (`+09326`); `pointer_drawn` & FFFEh; the level back (`+0A6B5`: the palette black, the
    /// screen back and copied, the palette faded back to the one kept).
    fn spellmaker_closed(&mut self) {
        let Some(sm) = self.guild.as_mut().and_then(|g| g.spellmaker.take()) else { return };
        self.map = sm.map;
        self.map_block(true);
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
