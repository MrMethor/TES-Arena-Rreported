//! The temple (roadmap phase 5; notes/systems.md, "The temple"): its keeper clicked runs `temple_menu` (+1DB98).
//! Its set-up (`+1DF9F`): DS:137F 5, the keeper's picture and name (the presentation's), the main quest's piece
//! check (`+1F2A1`), the jobs (`+1A85E`: none offered at a temple), DS:13C9 by the holiday. Its menu (MENU OPTIONS,
//! DS:7554, "BCHE"): a Blessing (`+1DECB`: a donation typed, a bonus to `week_bonus`), Cure (`+1DCAE`: the afflictions'
//! list, one cured or all),
//! Heal (`+1DC07`: the health its most for 15 times the level + 1), Exit.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::status::{Arg, sprintf};
use crate::{Arena, unported};

/// DS:137F while the temple's screen runs.
const TEMPLE_SERVICE: u8 = 5;
/// MENU OPTIONS (DS:7554), its letters (DS:7565, "BCHE") and its options (DS:756A).
const MENU_TITLE: u16 = 0x7554;
const MENU_LETTERS: u16 = 0x7565;
const MENU_OPTIONS: u16 = 0x756A;
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The building's kind (DS:869B) a temple is.
pub const TEMPLE: u8 = 5;
/// Cure's list (`+17074` kind 0Ah, DS:505B's spec, `newpop.img` DS:4FB1), its title (DS:7626, "Curing %s..."), a row
/// (DS:7633), the row to cure all (DS:7640), the afflictions' names (DS:7653: Diseased, Poisoned, Cursed) and prices
/// (DS:76A3), and the text with none (DS:766C).
const CURE_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x505B };
const NEWPOP: u32 = 0x3BA00 + 0x4FB1;
const CURE_TITLE: u32 = 0x3BA00 + 0x7626;
const CURE_ROW: u32 = 0x3BA00 + 0x7633;
const CURE_ALL_ROW: u32 = 0x3BA00 + 0x7640;
const AFFLICTIONS: u32 = 0x3BA00 + 0x7653;
const CURE_PRICES: u32 = 0x3BA00 + 0x76A3;
const NOT_CURED: u32 = 0x3BA00 + 0x766C;

/// Where the temple's screens wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// MENU OPTIONS (`choice_wait`).
    #[default]
    Menu,
    /// Heal's price asked, its row (`row_wait`).
    HealRow,
    /// The blessing's donation typed (the editor's waits).
    Donation,
    /// Cure's list of afflictions (`list_wait`).
    CureList,
}

/// The temple while its screens run: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Temple {
    pub wait: Wait,
    /// DS:1391: Heal's price; DS:12C3: the least donation.
    pub price: u32,
    pub least: u16,
    #[serde(default)]
    pub editor: Option<crate::editor::Running>,
    /// Cure: the afflictions listed (their flags' places, DS:76DA), the total of their prices (DS:12BF), the list's own
    /// state and `button_flags` as `+17074` found it.
    #[serde(default)]
    pub afflictions: Vec<u8>,
    #[serde(default)]
    pub total: u16,
    #[serde(default)]
    pub list: crate::listbox::ListBox,
    #[serde(default)]
    pub button_flags: u8,
}

/// The day's blessing (DS:13CD, the minute of its first; DS:13D1, the last donation): the port's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Blessing {
    pub since: u32,
    pub amount: u16,
}

/// Cure's list's rows' height: DS:102C's font's.
fn cure_row() -> u8 {
    crate::interface::Font::named(crate::sheet_page::FONT).byte(0)
}

fn menu_box() -> ChoiceBox {
    ChoiceBox::in_program(MENU_TITLE, MENU_LETTERS, MENU_OPTIONS, CLIP, crate::interface::MARBLE)
}

impl Wait {
    fn sync(self, editor: Option<&crate::editor::Running>) -> &'static str {
        match self {
            Wait::Menu => "choice_wait",
            Wait::HealRow => "row_wait",
            Wait::CureList => "list_wait",
            Wait::Donation => editor.map_or("key", |r| r.wait.sync()),
        }
    }
}

impl Arena {
    /// `temple_menu` (+1DB98): the screen kept (`+16DD6`), the set-up (`+1DF9F`), then MENU OPTIONS. True when it
    /// waits.
    pub(crate) fn temple_menu(&mut self, tick: &Tick) -> bool {
        // +1DB9C, and its set-up's +1DF9F: DS:137F 5.
        self.town.service = TEMPLE_SERVICE;
        self.temple = Some(Temple::default());
        self.screen_kept();
        // +1DFA4: the screen (menuscrn.img) and the temple's name ("%tem", `+2DA2A`) over it.
        let name = self.codes_filled(tick, b"%tem", &crate::codes::Codes::default());
        self.service_screen(name);
        // +1DFC8: the main quest's piece (`+1F2A1`), whose favour's box may wait.
        if self.quest_at_set_up(tick, crate::quest::After::TempleSetUp) {
            return true;
        }
        self.temple_set_up_rest(tick)
    }

    /// The temple's set-up from `+1DFCB` on, then MENU OPTIONS. True when it waits.
    pub(crate) fn temple_set_up_rest(&mut self, tick: &Tick) -> bool {
        self.jobs_at_set_up(tick);
        self.temple_menu_again(tick)
    }

    /// `+1DBA9`: the mouse updated (`+08FC4`), the pointer and the screen (`+077EC`, `+09466`, `+0541E`), MENU
    /// OPTIONS. True when it waits.
    fn temple_menu_again(&mut self, tick: &Tick) -> bool {
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        if !self.open_choice(tick, &menu_box()) {
            self.temple_closed();
            return false;
        }
        if let Some(t) = &mut self.temple {
            t.wait = Wait::Menu;
        }
        !self.temple_poll(tick, Wait::Menu, true)
    }

    /// The sync point of the temple's wait.
    pub(crate) fn temple_waits_at(&self) -> &'static str {
        self.paged_or(self.temple.as_ref().map_or("choice_wait", |t| t.wait.sync(t.editor.as_ref())))
    }

    /// A tick at the temple's wait. True when it closed.
    pub(crate) fn temple_tick(&mut self, tick: &Tick) -> bool {
        let Some(t) = &self.temple else {
            unported("a wait in a temple's screen the port didn't open (a transplant into it)");
            return false;
        };
        self.temple_poll(tick, t.wait, false)
    }

    /// The temple's waits from their wait on (as the tavern's). True when the temple closed.
    fn temple_poll(&mut self, tick: &Tick, wait: Wait, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut sync = self.temple_waits_at();
        loop {
            if arrived {
                if self.arrives(sync, tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            if self.bar_pages.is_some() {
                if !self.bar_page_poll(tick) {
                    // The pages done: the temple's own wait, its polls counted anew.
                    let Some(t) = &self.temple else { return true };
                    return self.temple_poll(tick, t.wait, true);
                }
                continue;
            }
            match wait {
                Wait::Menu => {
                    if let Some(choice) = self.choice_poll(tick, &menu_box()) {
                        return !self.temple_chosen(tick, choice);
                    }
                }
                Wait::CureList => {
                    let Some(t) = &mut self.temple else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    let row = self.list_poll(tick, CURE_LIST, cure_row());
                    let Some(t) = &mut self.temple else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    if let Some(row) = row {
                        return !self.cure_chosen(tick, row);
                    }
                }
                Wait::HealRow => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.heal_answered(tick, button);
                    }
                }
                Wait::Donation => {
                    let Some(mut running) = self.temple.as_mut().and_then(|t| t.editor.take()) else { return true };
                    let edited = self.edit_poll(tick, &mut running);
                    let new_sync = running.wait.sync();
                    let text = running.editor.text().to_vec();
                    if let Some(t) = &mut self.temple {
                        t.editor = Some(running);
                    }
                    if let crate::editor::Polled::Ended(_) = edited {
                        if let Some(t) = &mut self.temple {
                            t.editor = None;
                        }
                        return !self.donation_typed(tick, &text);
                    }
                    if new_sync != sync {
                        sync = new_sync;
                        polled = 0;
                        passed = 0;
                    }
                }
            }
        }
    }

    /// MENU OPTIONS answered: B the blessing, C the cure, H heal, E or Esc closes. True while it runs.
    fn temple_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        match choice {
            Some(0) => self.blessing(tick),
            Some(1) => self.cure(tick),
            Some(2) => self.heal(tick),
            _ => {
                self.temple_closed();
                false
            }
        }
    }

    /// The holiday's price for the temple (`+163AB` with DS:13C9 1): the factor of the holiday's entry by `which`
    /// (2 heal, 5 the blessing), over 4, at least 1 where the factor isn't 0.
    fn temple_price(&self, price: u32, which: u32) -> u32 {
        let Some(h) = crate::places::holiday(self.clock.minutes) else { return price };
        let p = rrc_runtime::original::program();
        let entry = 0x3BA00 + 0x3353 + 6 * u32::from(h);
        if p.bytes(entry, 1)[0] != TEMPLE {
            return price;
        }
        let factor = u32::from(p.bytes(entry + which, 1)[0]);
        let v = price.wrapping_mul(factor) >> 2;
        if v == 0 && factor != 0 { 1 } else { v }
    }

    /// Cure (`+1DCAE`): the afflictions the record's flags hold (`+1DE8D`: 1 Diseased, 2 Poisoned, 4 Cursed); none, DS:766C
    /// with the player's name in the bar (`+16671`); else a row each, "\t190%u gp\n%s" (DS:7633: its price, `+1DE3F`; its
    /// name), with two or more one to cure all (DS:7640, their total), in `+17074`'s list (kind 0Ah: `newpop.img`, the
    /// title "Curing %s..." with the player's name centred on (A0h, 1Fh) in 60h, DS:102C's font). True while it runs.
    fn cure(&mut self, tick: &Tick) -> bool {
        let name = self.player_name();
        let flags = self.player.record.flags;
        let afflictions: Vec<u8> = (0..3u8).filter(|&i| flags & (1 << i) != 0).collect();
        if afflictions.is_empty() {
            let text = sprintf(&crate::choice::text(NOT_CURED), &[Arg::S(name)]);
            self.bar_message(tick, text);
            return self.temple_menu_again(tick);
        }
        let mut total = 0u16;
        let mut rows = Vec::new();
        for &i in &afflictions {
            let (price, base) = self.cure_price(i);
            total = total.wrapping_add(base);
            let what = crate::texts::nth_text(AFFLICTIONS, usize::from(i)).into_bytes();
            rows.push(sprintf(&crate::choice::text(CURE_ROW), &[Arg::U(price as u16), Arg::S(what)]));
        }
        if afflictions.len() >= 2 {
            rows.push(sprintf(&crate::choice::text(CURE_ALL_ROW), &[Arg::U(total)]));
        }
        let count = rows.len() as u16;
        let title = sprintf(&crate::choice::text(CURE_TITLE), &[Arg::S(name)]);
        self.texts_made(&title);
        let Some(t) = &mut self.temple else { return false };
        (t.afflictions, t.total) = (afflictions, total);
        t.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut t.list);
        self.list.texts = rows;
        self.list.font = crate::sheet_page::FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        let program = rrc_runtime::original::program();
        self.drawn.extend([
            crate::drawn::Drawn::KeepBuffer,
            crate::drawn::Drawn::Picture(crate::texts::name(program.bytes(NEWPOP, 13)), 0x14),
            crate::drawn::Drawn::Centred { font: crate::sheet_page::FONT, text: title, x: 0xA0, y: 0x1F, colour: 0x60 },
            crate::drawn::Drawn::Copied,
        ]);
        self.open_list(tick, CURE_LIST, count, cure_row());
        let Some(t) = &mut self.temple else { return false };
        std::mem::swap(&mut self.list, &mut t.list);
        t.wait = Wait::CureList;
        !self.temple_poll(tick, Wait::CureList, true)
    }

    /// `+1DE3F`: an affliction's price, DS:76A3's by its place times the level + 1 (at most 20), plus the most health
    /// (the record's +5Bh), on the holiday its factor (`+163AB` with 3); and that before the factor, which DS:12BF adds up.
    fn cure_price(&self, affliction: u8) -> (u32, u16) {
        let base = u16::from(rrc_runtime::original::program().bytes(CURE_PRICES + u32::from(affliction), 1)[0]);
        let level = (u16::from(self.player.record.level) + 1).min(0x14);
        let price = (base * level).wrapping_add(self.player.record.max_hp);
        (self.temple_price(u32::from(price), 3), price)
    }

    /// The affliction chosen (DS:13C8 its row, `row_low`), the buffer put back as `+17074` kept it; none, the menu.
    /// One (`+1DDCD`): its price paid (`+1DEB2`: too little gold, DS:198C in the bar) and cured (its handler's flag,
    /// `+2EBD4`). All: paid the EAX the list left (quirk `cure_all_priced_by_row`: hook `cure_all_price`; fixed, the
    /// total), then its handlers with AX their counter (quirk `cure_all_counter_clobbered`: the first's cure, then a
    /// call through a word past DS:7620's three; fixed, the three). Then the menu. True while it runs.
    fn cure_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        let Some(t) = &mut self.temple else { return false };
        self.buttons.flags = t.button_flags;
        let (afflictions, total) = (t.afflictions.clone(), t.total);
        let all_row = usize::from(afflictions.len() >= 2);
        self.resting.room = crate::listbox::row_low(row, afflictions.len() + all_row);
        if row == crate::listbox::NONE {
            return self.temple_menu_again(tick);
        }
        let all = afflictions.len() >= 2 && usize::from(row) == afflictions.len();
        let call = tick.inputs.next_call("cure_all_price");
        if !all {
            let Some(&i) = afflictions.get(usize::from(row)) else { return self.temple_menu_again(tick) };
            let (price, _) = self.cure_price(i);
            if self.cure_paid(tick, price) {
                self.status_cure(crate::spell_effects::Target::Player, 1 << i);
            }
            return self.temple_menu_again(tick);
        }
        let price = if rrc_runtime::keeps("cure_all_priced_by_row") {
            match call {
                Some(c) => c.get("eax"),
                None => {
                    unported("cure all's price, the EAX the list left (ACD.EXE+1DD99): its row taken");
                    u32::from(row)
                }
            }
        } else {
            u32::from(total)
        };
        if !self.cure_paid(tick, price) {
            return self.temple_menu_again(tick);
        }
        if rrc_runtime::keeps("cure_all_counter_clobbered") {
            self.status_cure(crate::spell_effects::Target::Player, 1);
            unported(
                "cure all's next handler, through a word past DS:7620's three (quirk cure_all_counter_clobbered, \
                 ACD.EXE+1DDA4)",
            );
        } else {
            for mask in [1, 2, 4] {
                self.status_cure(crate::spell_effects::Target::Player, mask);
            }
        }
        self.temple_menu_again(tick)
    }

    /// `+1DEB2`: the gold paid, or with too little DS:198C in the bar (`+16671`). Whether it was paid.
    fn cure_paid(&mut self, tick: &Tick, price: u32) -> bool {
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return false;
        }
        self.player.gold -= price;
        true
    }

    /// Heal (`+1DC07`): at the health's most, "...you are healthy" (DS:75D3 in the bar); else the price, 15 times the
    /// level + 1 (the holiday's factor), nothing healing at once, else asked in the bar (DS:76A7, `+167C8` with
    /// DS:13D3 1: its row). True while it runs.
    fn heal(&mut self, tick: &Tick) -> bool {
        let r = &self.player.record;
        if r.hp == r.max_hp {
            // +1DC92: DS:75D3 with the player's name (+08D14 into DS:10A8).
            let text = sprintf(&Arena::ds_text(0x75D3), &[Arg::S(self.player_name())]);
            self.bar_message(tick, text);
            return self.temple_menu_again(tick);
        }
        let mut price = 0x0F * (u32::from(self.player.record.level) + 1) & 0xFFFF;
        price = self.temple_price(price, 2);
        if price == 0 {
            return self.healed(tick);
        }
        // +1DC39: DS:76A7 with the price (a word, %d) into DS:93CA; yesno.img (+1DC4A) and the text in the bar.
        let text = sprintf(&Arena::ds_text(0x76A7), &[Arg::D(price as u16 as i16)]);
        self.row_picture(0x132F);
        self.bar_lines(tick, &text);
        if let Some(t) = &mut self.temple {
            t.price = price;
            t.wait = Wait::HealRow;
        }
        self.row_opened(tick);
        !self.temple_poll(tick, Wait::HealRow, true)
    }

    /// Heal's row answered: YES, paid (`+1DEB2`: too little, DS:198C in the bar) and healed; else the menu.
    fn heal_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +167C8's end: the bar back, the buttons let go (`+17900`).
        self.bar_back();
        self.buttons_let_go(tick);
        if button != 0 {
            return self.temple_menu_again(tick);
        }
        let price = self.temple.as_ref().map_or(0, |t| t.price);
        if !self.temple_paid(tick, price) {
            return self.temple_menu_again(tick);
        }
        self.healed(tick)
    }

    /// `+1DC70`: "...healed" (DS:75BC in the bar) and the health its most.
    fn healed(&mut self, tick: &Tick) -> bool {
        let text = sprintf(&Arena::ds_text(0x75BC), &[Arg::S(self.player_name())]);
        self.bar_message(tick, text);
        self.player.record.hp = self.player.record.max_hp;
        self.temple_menu_again(tick)
    }

    /// `+1DEB2`: the gold less the price, or too little (DS:198C in the bar). True when paid.
    fn temple_paid(&mut self, tick: &Tick, price: u32) -> bool {
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return false;
        }
        self.player.gold -= price;
        true
    }

    /// The blessing (`+1DECB`): the least donation 5 times the level + 1 (a byte; the holiday's factor, DS:12C3),
    /// DS:75F1 empty, the question in the bar (DS:75F7) and the editor (`+167C8` with DS:13D3 2: 4 characters). True
    /// while it runs.
    fn blessing(&mut self, tick: &Tick) -> bool {
        let least = u16::from(self.player.record.level.wrapping_add(1)) * 5;
        let least = self.temple_price(u32::from(least), 5) as u16;
        // +1DEF1: the bar kept, then DS:75F7 in it (`+167C8` keeps it again), and its editor.
        self.drawn.push(crate::drawn::Drawn::BarKept);
        self.bar_lines(tick, &Arena::ds_text(0x75F7));
        crate::editor::empty_key_queue(tick);
        let editor = self.bar_editor(vec![0; 5], 4, 1);
        if let Some(t) = &mut self.temple {
            t.least = least;
            t.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
            t.wait = Wait::Donation;
        }
        !self.temple_poll(tick, Wait::Donation, true)
    }

    /// The donation typed (`+1DF0D`): the bar back; none, the menu; not all digits, asked again; 0, the menu; less
    /// than the least, "thank you" (DS:75A3) only; paid (too little: none), DS:13D1 it; the day's first (DS:13CD 0:
    /// its minute) or a day past it (DS:13CD 0 again) blesses: `week_bonus` more by the donation over the least made
    /// 0-255 (`+1746C`); within a day, against the day's last (quirk `temple_blessing_same_day_lost`). Then "thank
    /// you" in the bar and the menu.
    fn donation_typed(&mut self, tick: &Tick, text: &[u8]) -> bool {
        // +168C4 and +1DF0D: the bar back twice.
        self.bar_back();
        self.bar_back();
        self.buttons_let_go(tick);
        if text.is_empty() {
            return self.temple_menu_again(tick);
        }
        if !text.iter().all(u8::is_ascii_digit) {
            return self.blessing(tick);
        }
        let amount = text.iter().fold(0u16, |n, &d| n.wrapping_mul(10).wrapping_add(u16::from(d - b'0')));
        if amount == 0 {
            return self.temple_menu_again(tick);
        }
        let least = self.temple.as_ref().map_or(1, |t| t.least.max(1));
        if amount < least {
            self.bar_message(tick, Arena::ds_text(0x75A3));
            return self.temple_menu_again(tick);
        }
        if !self.temple_paid(tick, u32::from(amount)) {
            return self.temple_menu_again(tick);
        }
        let earlier = self.blessing.amount;
        self.blessing.amount = amount;
        let blessed = if self.blessing.since == 0 {
            self.blessing.since = self.clock.minutes;
            Some(amount)
        } else if self.clock.minutes.wrapping_sub(self.blessing.since) > 0x5A0 {
            self.blessing.since = 0;
            Some(amount)
        } else {
            let before = if rrc_runtime::keeps("temple_blessing_same_day_lost") { amount } else { earlier };
            if amount <= before {
                None
            } else {
                let excess = amount - before;
                (excess >= least).then_some(excess)
            }
        };
        if let Some(gift) = blessed {
            let bonus = crate::attributes::scale_up((gift / least) as i16) as u16;
            self.player.week_bonus = self.player.week_bonus.wrapping_add(bonus);
        }
        self.bar_message(tick, Arena::ds_text(0x75A3));
        self.temple_menu_again(tick)
    }

    /// `+1DBEE`: DS:137F FFh, the screen as it was (`+16DF3`, the presentation's), the interface drawn again, DS:13C9
    /// FFh.
    fn temple_closed(&mut self) {
        self.town.service = crate::places::NO_SERVICE;
        self.temple = None;
        self.screen_back();
    }
}
