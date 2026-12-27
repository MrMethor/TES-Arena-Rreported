//! List boxes (`+17074`: by its kind a picture and a title drawn, the presentation's; then its spec's loop,
//! `+31C30`). The spec: four regions (the up arrow, the down arrow, the scroll bar, the list: x, y, width, height),
//! its flags (+20h: 4000h, the right button or Esc cancels), its texts, their count (+26h) and more (+29h), and as
//! it runs its rows (+37h: shown, selected, top, total) and the bar's thumb (+4Dh: x, y, width, height). The loop
//! (+31C4A, the sync point `list_wait`): a left button in a region runs its handler (DS:B7F6's: up, down, the bar,
//! the list), `button_flags` & 1 ending it; else the keys (down, up, Page Down, Page Up, Home, End, Enter ends it),
//! the right button or Esc (cancelled, once both are let go: none selected, FFFFh); then update_mouse, the pointer,
//! the screen, two retraces, again. Its end: the key queue emptied (+0710E).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::{Arena, unported};

/// The image's data segment.
const DS: u32 = 0x3BA00;
/// None selected.
pub const NONE: u16 = 0xFFFF;

/// The low byte `+17074` returns for `row` of `count` (`+172C9`): one at or past the count the last, and so for none
/// too, whose high byte alone still says it is none.
pub fn row_low(row: u16, count: usize) -> u8 {
    let (low, count) = (row as u8, count as u8);
    if count > low { low } else { count.wrapping_sub(1) }
}
/// The rows' places in `ListBox::rows`.
const SHOWN: usize = 0;
const SELECTED: usize = 1;
const TOP: usize = 2;
const TOTAL: usize = 3;
/// The thumb's places in `ListBox::thumb`.
const Y: usize = 1;
const H: usize = 3;
/// The spec's flags: the right button or Esc cancels.
const CANCELS: u16 = 0x4000;
/// A round's two retraces (`+31C8F`) and its drawing: 17 rounds at a place hold its picture 35 refreshes or more.
const HELD_ROUNDS: u16 = 17;
/// The keys the loop reads (`key_down`'s scan codes) and where it reads them.
const KEYS: [(usize, &str); 7] = [
    (0x50, "ACD.EXE+31E19"),
    (0x48, "ACD.EXE+31E26"),
    (0x51, "ACD.EXE+31E33"),
    (0x49, "ACD.EXE+31E77"),
    (0x47, "ACD.EXE+31E9D"),
    (0x4F, "ACD.EXE+31EA4"),
    (0x1C, "ACD.EXE+31EBB"),
];
const KEY_ESC: usize = 0x01;

/// The list box's rows (shown, selected, top, total) and its bar's thumb (x, y, width, height), as its spec holds
/// them (`class_list_rows`, `class_list_thumb`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListBox {
    pub rows: Vec<u16>,
    pub thumb: Vec<u16>,
    /// Its texts (the spec's +22h: DS:1044's, one after another) and their font (its name's place): the
    /// presentation's, unmapped.
    #[serde(default)]
    pub texts: Vec<Vec<u8>>,
    #[serde(default)]
    pub font: u32,
    /// The colours `+17074` sets in the spec by the list's kind: the texts' (+28h), past the count's (+2Bh), the
    /// thumb's edges (+2Ch, +2Dh) and its inside (+2Eh).
    #[serde(default)]
    pub colours: [u8; 5],
    /// Where the left button now held went down, for `list_drag_picks` fixed (the port's own): a region and one,
    /// `ELSEWHERE`, or 0, not held.
    #[serde(default)]
    pub pressed: u8,
    /// Which of the loop's first six keys (`KEYS`) are held since a round before, a bit each, for
    /// `list_keys_run_while_held` fixed (the port's own).
    #[serde(default)]
    pub keys: u8,
}

/// The keys the loop moves by that are `down`, a bit each in its order.
fn keys_down(down: impl Fn(usize) -> bool) -> u8 {
    (0..6).filter(|&i| down(KEYS[i].0)).fold(0, |keys, i| keys | 1 << i)
}

/// The button went down outside the list box, or before it opened.
const ELSEWHERE: u8 = 0xFF;

/// A list box's spec as the program holds it, at a DS offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub at: u16,
}

impl Spec {
    fn words(self) -> Vec<u16> {
        rrc_runtime::original::program().u16s(DS + u32::from(self.at), 0x11)
    }

    /// Region `i` (0 the up arrow, 1 the down arrow, 2 the bar, 3 the list): x, y, width, height.
    pub fn region(self, i: usize) -> [u16; 4] {
        let w = self.words();
        [w[4 * i], w[4 * i + 1], w[4 * i + 2], w[4 * i + 3]]
    }

    pub fn flags(self) -> u16 {
        self.words()[0x10]
    }

    /// +29h: rows past the texts' count.
    fn more(self) -> u16 {
        let b = rrc_runtime::original::program().bytes(DS + u32::from(self.at) + 0x29, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    /// +2Fh, +33h: the far calls on a new selection and each round (none in the specs ported).
    fn calls(self) -> bool {
        let b = rrc_runtime::original::program().bytes(DS + u32::from(self.at) + 0x2F, 8);
        b.iter().any(|&b| b != 0)
    }
}

impl Arena {
    /// `+31CA8` and `+32205`: none selected, the first row on top, as many rows shown as the list's height holds of
    /// the font's (`row`: its first byte; a byte's division), all of them the texts' `count` and the spec's more;
    /// with a bar, the thumb its rectangle, as high as the rows shown are of all (at least 3) when not all show.
    /// Then (+31D56) the first row selected and the input once, whose end is dropped (CF cleared).
    pub(crate) fn open_list(&mut self, tick: &Tick, spec: Spec, count: u16, row: u8) {
        self.set_up_list(spec, count, row);
        if spec.region(3)[2] == 0 {
            return;
        }
        // +31D44, +32205: the list's and the bar's regions kept from the buffer.
        self.drawn.push(Drawn::ListOpen(spec));
        self.select(0);
        self.list.pressed = if self.movement.buttons & 1 != 0 { ELSEWHERE } else { 0 };
        self.list.keys = keys_down(|key| tick.inputs.u8_at("key_down", key) != 0);
        let _ = self.list_input(tick, spec, row);
        self.list_drawn(spec);
    }

    /// `+31FE8` at each input's end: the rows, the selection and the arrows, and the bar's thumb (`+3228F`).
    fn list_drawn(&mut self, spec: Spec) {
        let r = &self.list.rows;
        // +32044: the rows' count, the total less the top, or the rows shown when fewer; with 0 the loop at +3206A
        // runs 65536 times (quirk list_rows_none).
        if r[TOTAL].wrapping_sub(r[TOP]).min(r[SHOWN]) == 0 && rrc_runtime::keeps("list_rows_none") {
            unported(
                "a list box with no row to show (quirk list_rows_none): 65536 rows drawn from the texts on through \
                 memory, which sent the original astray (guildsoldout)",
            );
        }
        let l = &self.list;
        self.drawn.push(Drawn::ListRows {
            spec,
            texts: l.texts.clone(),
            font: l.font,
            colours: l.colours,
            rows: l.rows.clone(),
            thumb: l.thumb.clone(),
        });
    }

    fn set_up_list(&mut self, spec: Spec, count: u16, row: u8) {
        if spec.calls() {
            unported("a list box's own calls on a selection or a round (+31C50, +3216F)");
        }
        let list = spec.region(3);
        let shown = if row == 0 {
            0
        } else {
            (list[3] / u16::from(row)) & 0xFF
        };
        let total = count.wrapping_add(spec.more());
        self.list.rows = vec![shown, NONE, 0, total];
        let bar = spec.region(2);
        if bar[2] == 0 {
            return;
        }
        self.list.thumb = bar.to_vec();
        if total > shown {
            let h = u32::from(bar[3]);
            let (total, shown) = (u32::from(total), u32::from(shown));
            let part = (h / total * shown) as u16;
            let more = ((h % total * shown) / total) as u16;
            self.list.thumb[H] = part.wrapping_add(more).max(3);
        }
    }

    /// One round of the list box's loop (+31C4A, `list_wait`): its input (+31DC4); not ended, the joystick's
    /// (+2F65D) and update_mouse, the pointer, the screen (the presentation's). The row chosen (FFFFh, none) when
    /// it ends, the key queue emptied.
    pub(crate) fn list_poll(&mut self, tick: &Tick, spec: Spec, row: u8) -> Option<u16> {
        let input = self.list_input(tick, spec, row);
        self.list_drawn(spec);
        if let Some(chosen) = input {
            // +31D63: the list's region put back (flags & 1) and the bar's.
            self.drawn.push(Drawn::ListEnd(spec));
            crate::editor::empty_key_queue(tick);
            return Some(chosen);
        }
        if self.keys.joystick != 0 {
            unported("the joystick in a list box (ACD.EXE+2F65D)");
        }
        let at = (self.mouse.x, self.mouse.y);
        self.mouse.update(&mut self.movement.buttons, tick);
        self.round_pointer(at, HELD_ROUNDS);
        // +31C8F: two retraces a round.
        self.retraces(2);
        None
    }

    /// `+31DC4`: a left button in a region (signed against its edges, its far edges in) runs the region's handler,
    /// and ends the list if it set `button_flags` & 1 (cleared); else the keys; else the right button or Esc, when
    /// the spec cancels: the buttons and Esc let go, none selected, the end.
    fn list_input(&mut self, tick: &Tick, spec: Spec, row: u8) -> Option<u16> {
        if self.movement.buttons & 1 == 0 {
            self.list.pressed = 0;
        } else {
            let (x, y) = (self.mouse.x as i16, self.mouse.y as i16);
            for i in 0..4 {
                let r = spec.region(i).map(|v| v as i16);
                let inside = x >= r[0]
                    && x <= r[0].wrapping_add(r[2])
                    && y >= r[1]
                    && y <= r[1].wrapping_add(r[3]);
                if !inside {
                    continue;
                }
                // The handler of the region the mouse is in now, wherever the button went down: held on an arrow and
                // moved over a row, it picks the row (quirk `list_drag_picks`; fixed, only the region it went down in).
                let begun = self.list.pressed == 0;
                if begun {
                    self.list.pressed = i as u8 + 1;
                }
                if self.list.pressed != i as u8 + 1 && !rrc_runtime::keeps("list_drag_picks") {
                    return None;
                }
                // An arrow, a row each round while it is held (quirk `list_arrows_run_while_held`; fixed, one a click).
                if i < 2 && !begun && !rrc_runtime::keeps("list_arrows_run_while_held") {
                    return None;
                }
                match i {
                    0 => self.list_up(spec),
                    1 => self.list_down(spec),
                    2 => self.list_bar(spec),
                    _ => self.list_click(tick, spec, row),
                }
                if self.buttons.flags & 1 != 0 {
                    self.buttons.flags &= !1;
                    return Some(self.list.rows[SELECTED]);
                }
                return None;
            }
            if self.list.pressed == 0 {
                self.list.pressed = ELSEWHERE;
            }
        }
        let down = |key: usize, site: &str| tick.inputs.at_site(site).u8_at("key_down", key) != 0;
        let r = self.list.rows.clone();
        let (shown, top, total) = (r[SHOWN], r[TOP], r[TOTAL]);
        // A key moves each round while it is held (quirk `list_keys_run_while_held`; fixed, once a press, as a click on
        // the arrows does).
        let held = std::mem::replace(&mut self.list.keys, keys_down(|key| tick.inputs.u8_at("key_down", key) != 0));
        let once = !rrc_runtime::keeps("list_keys_run_while_held");
        let runs = |i: usize| down(KEYS[i].0, KEYS[i].1) && !(once && held & 1 << i != 0);
        if runs(0) {
            self.list_down(spec);
            return None;
        }
        if runs(1) {
            self.list_up(spec);
            return None;
        }
        if runs(2) {
            // +31E3A: ten retraces, then a page down: the top to the last row shown, the last page's at most.
            self.retraces(10);
            self.page_to(spec, top.wrapping_add(shown).wrapping_sub(1));
            return None;
        }
        if runs(3) {
            // +31E7E: ten retraces, then a page up, the selection with it.
            self.retraces(10);
            let at = top.wrapping_sub(shown).wrapping_add(1);
            let at = if (at as i16) < 0 { 0 } else { at };
            self.list.rows[SELECTED] = at;
            self.scroll_to(spec, at);
            return None;
        }
        if runs(4) {
            self.list.rows[SELECTED] = 0;
            self.scroll_to(spec, 0);
            return None;
        }
        if runs(5) {
            // +31EAB: the last selected, and the last page.
            self.list.rows[SELECTED] = total.wrapping_sub(1);
            self.page_to(spec, total.wrapping_sub(shown));
            return None;
        }
        if down(KEYS[6].0, KEYS[6].1) {
            // +31EC2: Enter let go, the end.
            while tick
                .inputs
                .at_site("ACD.EXE+31EC2")
                .u8_at("key_down", KEYS[6].0)
                != 0
            {
                if tick.inputs.read_out("ACD.EXE+31EC2") {
                    unported("a list box's wait for Enter, which the original left otherwise");
                    break;
                }
            }
            return Some(self.list.rows[SELECTED]);
        }
        if self.keys.joystick != 0 {
            unported("the joystick's buttons in a list box (ACD.EXE+31ECD)");
        }
        let cancel = self.movement.buttons & 2 != 0
            || tick
                .inputs
                .at_site("ACD.EXE+31EF6")
                .u8_at("key_down", KEY_ESC)
                != 0;
        if !cancel || spec.flags() & CANCELS == 0 {
            return None;
        }
        // +31F05: update_mouse until Esc (read at +31F0A) and the right button are let go, and the joystick's
        // button 20h (none without one); then none selected. No sync point: the late reads say when.
        loop {
            self.update_mouse(tick);
            let esc = tick.inputs.at_site("ACD.EXE+31F0A").u8_at("key_down", KEY_ESC) != 0;
            if !esc && self.movement.buttons & 2 == 0 {
                break;
            }
            if tick.inputs.read_out("ACD.EXE+31F0A") && tick.inputs.read_out("ACD.EXE+09017") {
                unported(
                    "a list box's wait for Esc and the right button let go read out (ACD.EXE+31F05; live: taken as let go)",
                );
                self.mouse.let_go(&mut self.movement.buttons, 2);
                break;
            }
        }
        self.list.rows[SELECTED] = NONE;
        Some(NONE)
    }

    /// `+31E4B` (Page Down, End): with fewer rows than shown, the last selected and the top 0; else the top `at`,
    /// the last page's at most (the last then selected).
    fn page_to(&mut self, spec: Spec, at: u16) {
        let r = &self.list.rows;
        let last_top = r[TOTAL].wrapping_sub(r[SHOWN]);
        if (last_top as i16) < 0 {
            self.list.rows[SELECTED] = r[TOTAL].wrapping_sub(1);
            self.scroll_to(spec, 0);
        } else if at <= last_top {
            self.scroll_to(spec, at);
        } else {
            self.list.rows[SELECTED] = r[TOTAL].wrapping_sub(1);
            self.scroll_to(spec, last_top);
        }
    }

    /// `+31F52`, the up arrow: the row above selected (none above none's: FFFEh), the list scrolled up a row when
    /// it was the top.
    fn list_up(&mut self, spec: Spec) {
        let at = self.list.rows[SELECTED].wrapping_sub(1);
        if at == NONE {
            return;
        }
        let top = self.list.rows[TOP];
        self.select(at);
        if at < top {
            self.scroll_to(spec, top.wrapping_sub(1));
        }
    }

    /// `+31F78`, the down arrow: the row below selected (the last at most), the list scrolled down a row when it
    /// is past the rows shown (unless the last page shows).
    fn list_down(&mut self, spec: Spec) {
        let r = self.list.rows.clone();
        let mut at = r[SELECTED].wrapping_add(1);
        if at >= r[TOTAL] {
            at = at.wrapping_sub(1);
        }
        let below = r[TOP].wrapping_add(r[SHOWN]);
        if at < below {
            self.select(at);
        } else if below.wrapping_add(1) <= r[TOTAL] {
            self.select(at);
            self.scroll_to(spec, r[TOP].wrapping_add(1));
        }
    }

    /// `+32325`, the bar: the thumb's middle to the mouse (within the bar), and the top row by the thumb's place
    /// (`+3235E`: its share of the bar, of all the rows and one more, the last page's at most).
    fn list_bar(&mut self, spec: Spec) {
        let bar = spec.region(2);
        if bar[2] == 0 {
            return;
        }
        let t = &self.list.thumb;
        let mut y = self.mouse.y.wrapping_sub(t[H] >> 1);
        if (y as i16) <= (bar[1] as i16) {
            y = bar[1];
        }
        let bottom = bar[1].wrapping_add(bar[3]).wrapping_sub(t[H]);
        if y > bottom {
            y = bottom;
        }
        self.list.thumb[Y] = y;
        let r = &self.list.rows;
        if bar[3] == 0 {
            crate::unported(
                "a list's bar of no height: the original divides by zero and stops (ACD.EXE+3237D)",
            );
        }
        let share = (u32::from(y.wrapping_sub(bar[1])) << 10) / u32::from(bar[3].max(1));
        let mut top = (share.wrapping_mul(u32::from(r[TOTAL]) + 1) >> 10) as u16;
        let last_top = r[TOTAL].wrapping_sub(r[SHOWN]);
        if top > last_top {
            top = last_top;
        }
        self.scroll_to(spec, top);
    }

    /// `+31FAD`, the list: the row under the mouse (each row's bottom from the list's top, `row` apart: the rows
    /// above the mouse past the top); clicked again (or the only row), the end (`button_flags` | 1); selected, and
    /// the button let go.
    fn list_click(&mut self, tick: &Tick, spec: Spec, row: u8) {
        let r = self.list.rows.clone();
        let mouse_y = self.mouse.y;
        let mut edge = spec.region(3)[1];
        let mut at = r[TOP];
        let rows = r[TOTAL].wrapping_sub(1);
        if rows == 0 {
            self.buttons.flags |= 1;
        } else {
            for _ in 0..rows {
                edge = edge.wrapping_add(u16::from(row));
                if mouse_y > edge {
                    at = at.wrapping_add(1);
                }
            }
            if at == r[SELECTED] {
                self.buttons.flags |= 1;
            }
        }
        self.select(at);
        // Selected, it is drawn so only once the button is let go, by the next round (quirk `list_click_drawn_late`;
        // fixed, as it is pressed).
        if !rrc_runtime::keeps("list_click_drawn_late") {
            self.list_drawn(spec);
            self.pointer_polled();
            self.drawn.push(Drawn::Held);
        }
        // +31FDB: update_mouse until the left button is let go, nothing drawn: the screen as the last round drew it,
        // the pointer where the button went down, a picture between ticks once the wait went through two refreshes'
        // reads (Rrecreate D269: `repairdear`'s counter list at tick 11, 149 refreshes with the pointer on NO).
        if self.buttons_released(tick, 1) >= crate::buttons::HELD_READS {
            self.drawn.push(Drawn::Held);
        }
        // Let go off the row, it is chosen all the same (quirk `press_acts_let_go_elsewhere`; fixed, it isn't).
        if self.row_under(spec, row) != Some(at) && !rrc_runtime::keeps("press_acts_let_go_elsewhere") {
            self.buttons.flags &= !1;
        }
    }

    /// The row the mouse is on, by `list_click`'s measure; none out of the list.
    fn row_under(&self, spec: Spec, row: u8) -> Option<u16> {
        let [x, y, width, height] = spec.region(3).map(|v| v as i16);
        let at = (self.mouse.x as i16, self.mouse.y as i16);
        let inside = at.0 >= x && at.0 <= x.wrapping_add(width) && at.1 >= y && at.1 <= y.wrapping_add(height);
        let rows = self.list.rows[TOTAL].wrapping_sub(1);
        let past =
            (1..=rows).filter(|&k| self.mouse.y > spec.region(3)[1].wrapping_add(k.wrapping_mul(u16::from(row))));
        inside.then(|| self.list.rows[TOP].wrapping_add(past.count() as u16))
    }

    /// `+3215A`: the row selected (the spec's call on a new one: none in the specs ported).
    fn select(&mut self, at: u16) {
        self.list.rows[SELECTED] = at;
    }

    /// `+323F8`: the top row `at`, the selection kept among the rows shown, and the thumb by the top (`+323A1`: its
    /// share of all the rows down the bar; at the last page the bar's bottom, as the thumb moves).
    fn scroll_to(&mut self, spec: Spec, at: u16) {
        self.list.rows[TOP] = at;
        let r = self.list.rows.clone();
        if r[SELECTED] < at {
            self.select(at);
        } else if r[SELECTED] > at.wrapping_add(r[SHOWN]).wrapping_sub(1) {
            self.select(at.wrapping_add(r[SHOWN]).wrapping_sub(1));
        }
        let bar = spec.region(2);
        if bar[2] == 0 {
            return;
        }
        if r[TOTAL] == 0 {
            crate::unported(
                "a list of no rows: the original divides by zero and stops (ACD.EXE+323C5)",
            );
        }
        let y = (((u32::from(at) << 10).wrapping_mul(u32::from(bar[3]))
            / u32::from(r[TOTAL].max(1)))
            >> 10) as u16;
        let mut y = y.wrapping_add(bar[1]);
        if self.list.thumb[Y] == y {
            return;
        }
        if at == r[TOTAL].wrapping_sub(r[SHOWN]) {
            y = bar[1].wrapping_add(bar[3]).wrapping_sub(self.list.thumb[H]);
        }
        self.list.thumb[Y] = y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rrc_runtime::Simulation;

    /// The class's list, its second row pressed: kept, nothing is drawn while the button is down; fixed, the row selected is.
    #[test]
    fn a_row_pressed_is_drawn_both_ways() {
        if std::env::var_os("RRC_GAME").is_none() {
            eprintln!("skipped: no game (RRC_GAME)");
            return;
        }
        let spec = Spec { at: 0x515A };
        let pressed = || {
            let mut a = Arena::start();
            a.set_up_list(spec, 18, 12);
            a.select(0);
            let list = spec.region(3);
            (a.mouse.x, a.mouse.y) = (list[0] + 9, list[1] + 18);
            a.movement.buttons = 1;
            a.mouse.bounds = vec![0, 319, 0, 199];
            let inputs = rrc_platform::inputs(&[("mouse", &[0u8; 64])]);
            let tick = Tick { number: 1, sync: "list_wait", inputs: &inputs, spun: None, next: None };
            a.list_click(&tick, spec, 12);
            assert_eq!(a.list.rows[SELECTED], 1);
            a.drawn.iter().any(|d| matches!(d, Drawn::ListRows { rows, .. } if rows[SELECTED] == 1))
        };
        assert!(!pressed(), "drawn by the next round");
        rrc_runtime::fix("list_click_drawn_late");
        assert!(pressed(), "drawn as it is pressed");
    }

    /// The rows selected as the Down arrow is held for four rounds, let go, pressed again with Up held after it.
    #[test]
    fn a_key_held_moves_once_when_fixed() {
        if std::env::var_os("RRC_GAME").is_none() {
            eprintln!("skipped: no game (RRC_GAME)");
            return;
        }
        let spec = Spec { at: 0x515A };
        let rows = || {
            let mut a = Arena::start();
            a.mouse.bounds = vec![0, 319, 0, 199];
            a.set_up_list(spec, 18, 12);
            a.select(0);
            let mut round = |keys: &[usize]| {
                let mut down = [0u8; 128];
                keys.iter().for_each(|&key| down[key] = 0xFF);
                let inputs = rrc_platform::inputs(&[("mouse", &[0u8; 64]), ("key_down", &down)]);
                let tick = Tick { number: 1, sync: "list_wait", inputs: &inputs, spun: None, next: None };
                a.list_input(&tick, spec, 12);
                a.list.rows[SELECTED]
            };
            let (down, up) = (KEYS[0].0, KEYS[1].0);
            [&[down][..], &[down], &[down], &[down], &[], &[down], &[down, up], &[up]].map(&mut round)
        };
        assert_eq!(rows(), [1, 2, 3, 4, 4, 5, 6, 5], "a row a round, the first key's first");
        rrc_runtime::fix("list_keys_run_while_held");
        assert_eq!(rows(), [1, 1, 1, 1, 1, 2, 1, 1], "a row a press, whatever else is held");
    }
}
