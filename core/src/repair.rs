//! The equipment store's Repair (`store_repair`, +1DFEC; roadmap phase 5; notes/systems.md, "Repair"). The jobs are
//! DS:76E3's five entries of 18h bytes (+0 in use, +1 the minute the job is ready, +5 the item's 19 bytes), read from
//! the store's `re` file as it opens (`+1E200`) and written back and cleared as it closes (`+1E1E0`): the port's
//! `Store::repairs`. With a job, "Which job do you wish to inspect?" and `newold.img`'s row: a new one, an old one
//! (the jobs' list: one not ready says how long; one ready is taken back), or none. A new one: the inventory's list,
//! the item's terms (`+1E3F8`: a tenth of its price in gold and 10 days, or 1 gold and its price in days) and the
//! row; NO, three questions that counter them (the gold typed, the days typed, or not interested).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::status::{Arg, sprintf};
use crate::store::{Polled, SELL_LIST, Wait};
use crate::{Arena, Item, unported};

/// A job's bytes, and DS:76E3's five.
const JOB: usize = 0x18;
const JOBS: usize = 5;
pub(crate) const JOBS_SIZE: usize = JOB * JOBS;
/// The rows' pictures: DS:1346 `newold.img`, DS:132F `yesno.img`.
const NEWOLD: u16 = 0x1346;
const YESNO: u16 = 0x132F;
/// The data segment's texts: "Which job do you wish to inspect?", "Your %s is ready.", "Your %s does not need any
/// repairing.", "Sorry, I already have my hands full. Try another smith.", the gold's and the inventory's messages,
/// none to list, and the three questions (DS:7761, one after another).
const WHICH_JOB: u16 = 0x780A;
const READY: u16 = 0x782C;
const NOT_DAMAGED: u16 = 0x77AD;
const HANDS_FULL: u16 = 0x77D2;
const NO_GOLD: u16 = 0x198C;
const INVENTORY_FULL: u16 = 0x19DE;
const NOTHING: u16 = 0x19C5;
const COUNTERS: u32 = 0x3BA00 + 0x7761;
/// The templates (`+1E5A1`: DS:137A the key, `+1BCB4` with AX 2 and DS:101C FFh): the terms 590h and on by
/// `+1E3E7`'s CX (0 offered, 1 after the days typed, 2 after the gold, 3 the deal, 4 not interested); the questions
/// for the days (589h) and the gold (58Ah); how long a job has left (58Bh any minute, 58Ch days, 58Dh hours).
const TERMS: u16 = 0x590;
const ASK_DAYS: u16 = 0x589;
const ASK_GOLD: u16 = 0x58A;
const ANY_MINUTE: u16 = 0x58B;
const DAYS_LEFT: u16 = 0x58C;
const HOURS_LEFT: u16 = 0x58D;
/// A day's and an hour's minutes.
const DAY: u32 = 0x5A0;
const HOUR: u32 = 0x3C;

/// Repair's own state while its screens run: the item's price (DS:7861), the terms' gold (DS:785F) and days
/// (DS:785D), the job's free entry (`+1E393`'s DI), what is typed (0 the gold, 1 the days) and its editor (DS:76DE's
/// four bytes).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Repair {
    pub price: u32,
    pub gold: u16,
    pub days: u16,
    pub slot: usize,
    pub typed: u8,
    pub editor: Option<crate::editor::Running>,
}

/// The counter list's rows' height: DS:102C's font's (`+1E5D4` makes it current).
fn counter_row() -> u8 {
    crate::interface::Font::named(crate::interface::MENU_FONT).byte(0)
}

/// `+1E3F8`: the terms of an item of `price`: from 10, a tenth of it in gold (its low word, quirk
/// `repair_terms_low_words`; fixed, at most FFFFh) and 10 days; below, 1 gold and the price in days.
fn terms(price: u32) -> (u16, u16) {
    if price >= 10 { (low_word(price / 10), 10) } else { (1, price as u16) }
}

/// A quotient kept in a word (`mov [..],ax`): its low word (quirk `repair_terms_low_words`); fixed, at most FFFFh.
fn low_word(quotient: u32) -> u16 {
    if rrc_runtime::keeps("repair_terms_low_words") { quotient as u16 } else { quotient.min(0xFFFF) as u16 }
}

/// `+1BCB4`'s text with AX 2 and DS:101C FFh: the variant filtered (`+1BF83`), its codes left, squeezed (`+1BE99`)
/// and broken into lines of 60 (DS:137E 0, `+1633F`).
fn template_text(variant: &[u8]) -> Vec<u8> {
    let mut text = crate::cinematic::squeezed(&crate::cinematic::filtered(variant));
    crate::cinematic::break_lines(&mut text, 0x3C);
    text
}

/// A text's line feeds and returns spaces, then broken into lines of 60 (`+1E6A2`, `+1E2E5`; `+1633F`).
fn rebroken(mut text: Vec<u8>) -> Vec<u8> {
    for b in &mut text {
        if matches!(*b, 0x0A | 0x0D) {
            *b = b' ';
        }
    }
    crate::cinematic::break_lines(&mut text, 0x3C);
    text
}

/// A job's item, from its entry.
fn job_item(job: &[u8]) -> Item {
    Item::from_record(&job[5..5 + 19])
}

/// Whether an item needs repairing (`+1E102`): of category 2 in hand 0 (flags & 30h), its charges (+3) short of
/// its most's low byte (+8); else its condition (+6) short of its most.
fn damaged(item: &Item) -> bool {
    if crate::items::category(item) == 2 && (item.flags & 0x30) >> 4 == 0 {
        item.hands != item.max_condition as u8
    } else {
        item.condition != item.max_condition
    }
}

impl Arena {
    /// The jobs' entries (DS:76E3).
    fn jobs(&self) -> &[u8] {
        self.store.as_ref().map_or(&[], |s| s.repairs.as_slice())
    }

    /// `+1E225`: whether an entry is in use.
    fn any_job(&self) -> bool {
        self.jobs().chunks(JOB).take(JOBS).any(|j| j[0] != 0)
    }

    /// `+1E393`: the first entry not in use.
    fn free_job(&self) -> Option<usize> {
        self.jobs().chunks(JOB).take(JOBS).position(|j| j[0] == 0)
    }

    /// `store_repair` (+1DFEC): the bar kept (`+178CC`); with a job (`+1E225`), the question (DS:780A in the bar,
    /// `+16794`) over `newold.img` (`+164CE`) and its row (`+167C8` with DS:13D3 1); else a new job.
    pub(crate) fn store_repair(&mut self, tick: &Tick) -> Polled {
        self.drawn.push(Drawn::BarKept);
        if !self.any_job() {
            return self.repair_new(tick);
        }
        self.row_picture(NEWOLD);
        self.bar_lines(tick, &Arena::ds_text(WHICH_JOB));
        self.row_opened(tick);
        Polled::To(Wait::RepairWhich)
    }

    /// `newold.img`'s row answered (`+167C8`'s end: the bar back, `+17900`): a new job, the jobs' list (`+1E342`),
    /// or none (`+1E176`: the bar back again).
    pub(crate) fn repair_which(&mut self, tick: &Tick, button: u16) -> Polled {
        self.bar_back_let_go(tick);
        match button {
            0 => self.repair_new(tick),
            1 => self.repair_jobs(tick),
            _ => {
                self.bar_back_let_go(tick);
                self.menu_again(tick)
            }
        }
    }

    /// `+1E342`: the jobs' items' names (`item_name`, DS:1044 on), those in use up to the first that isn't, in a list
    /// (`+17074` kind 0Bh, in the font current: DS:102E's, the bar's).
    fn repair_jobs(&mut self, tick: &Tick) -> Polled {
        let texts: Vec<Vec<u8>> = self
            .jobs()
            .chunks(JOB)
            .take(JOBS)
            .take_while(|j| j[0] != 0)
            .map(|j| crate::using::item_name(&job_item(j)))
            .collect();
        if texts.is_empty() {
            // +1E35D: none, and the new job's path (never met: +1E225 found one, and the jobs are kept in order).
            return self.repair_new(tick);
        }
        self.texts_made(&texts[0]);
        self.repair_list_opened(tick, texts, crate::interface::TEENY_FONT, crate::store::list_row(), Wait::RepairJobs)
    }

    /// `+17074` with kind 0Bh: `button_flags` kept and 0, the store's own list state in, the rows, and `newpop.img`
    /// (DS:4FB1) into the buffer kept whole (+17129).
    fn repair_list_opened(&mut self, tick: &Tick, texts: Vec<Vec<u8>>, font: u32, row: u8, wait: Wait) -> Polled {
        let count = texts.len() as u16;
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut s.list);
        self.list.texts = texts;
        self.list.font = font;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(crate::store::SELL_POPUP, 13));
        self.drawn.extend([Drawn::KeepBuffer, Drawn::Picture(picture, 0x14)]);
        self.open_list(tick, SELL_LIST, count, row);
        self.store_list_swapped();
        Polled::To(wait)
    }

    /// One round of a repair's list (the store's own list state swapped in for it).
    pub(crate) fn repair_list_poll(&mut self, tick: &Tick, wait: Wait) -> Option<u16> {
        let row = if wait == Wait::RepairCounter { counter_row() } else { crate::store::list_row() };
        self.store_list_swapped();
        let chosen = self.list_poll(tick, SELL_LIST, row);
        self.store_list_swapped();
        chosen
    }

    /// `+17074`'s end: the buffer put back as it kept it (`+172E0`), `button_flags` as it found it. The row chosen
    /// (one at or past the count the last, `+172C9`), none FFFFh.
    fn repair_list_ended(&mut self, row: u16, count: usize) -> Option<usize> {
        self.drawn.push(Drawn::PutBackBuffer);
        if let Some(s) = &self.store {
            self.buttons.flags = s.button_flags;
        }
        (row != crate::listbox::NONE && count != 0).then(|| usize::from(row).min(count - 1))
    }

    /// A job chosen (DS:13C8 its row): none, the bar back (`+1E176`); one not ready yet, how long it has left
    /// (`+1E23B`); else taken back.
    pub(crate) fn repair_job_chosen(&mut self, tick: &Tick, row: u16) -> Polled {
        let count = self.jobs().chunks(JOB).take(JOBS).take_while(|j| j[0] != 0).count();
        let Some(row) = self.repair_list_ended(row, count) else {
            self.bar_back_let_go(tick);
            return self.menu_again(tick);
        };
        self.resting.room = row as u8;
        let job = self.jobs()[row * JOB..(row + 1) * JOB].to_vec();
        let ready = u32::from_le_bytes([job[1], job[2], job[3], job[4]]);
        if ready > self.clock.minutes {
            self.repair_not_ready(tick, &job, ready);
            return self.menu_again(tick);
        }
        self.repair_taken_back(tick, row);
        self.menu_again(tick)
    }

    /// `+1E23B`: the minutes left: a day or more, their days (58Ch); more than six hours, their hours (58Dh); else any
    /// minute (58Bh); the template (`+1E5A1`) with the item's name (`+1E2B1`, DS:1395) and the number (`+1E2D2`:
    /// `+08D14` into DS:93CA, line feeds and returns spaces, lines of 60) in the bar (`+16794`), and a click
    /// (`+167C8` with DS:13D3 0).
    fn repair_not_ready(&mut self, tick: &Tick, job: &[u8], ready: u32) {
        let left = ready.wrapping_sub(self.clock.minutes);
        let (key, number) = if left >= DAY {
            (DAYS_LEFT, left / DAY)
        } else if left > 6 * HOUR {
            (HOURS_LEFT, left / HOUR)
        } else {
            (ANY_MINUTE, left)
        };
        let template = self.repair_template(key);
        let name = crate::using::item_name(&job_item(job));
        let text = rebroken(sprintf(&template, &[Arg::S(name), Arg::U(number as u16)]));
        self.bar_lines(tick, &text);
        self.bar_clicked(tick);
    }

    /// A job ready taken back (`+1E045`): its item mended in its entry (of category 2 in hand 0, its charges (+3) the
    /// condition's low byte (+6: the charges' items keep it at its most, +8's, so the same); else its condition its
    /// most), "Your %s is ready." in the bar (`+16671`); then, but for a kind from 8Dh, its weight taken on
    /// (`+166D9`: too heavy, its message and the job kept); a free slot (`+177F5`: none, DS:19DE in the bar and the
    /// job kept, its weight counted all the same: quirk `repair_pickup_weighed_when_full`); the item, not worn, into
    /// it (`+26F59`), the job taken out (`+1E30C`), the inventory sorted, and `yesno.img` drawn (`+164CE`).
    fn repair_taken_back(&mut self, tick: &Tick, row: usize) {
        let at = row * JOB + 5;
        let Some(s) = &mut self.store else { return };
        let mut item = Item::from_record(&s.repairs[at..at + 19]);
        if item.kind & 0x80 != 0 {
            unported("a job's item of a kind from 80h taken back (ACD.EXE+26F41: its record made at DS:13DA)");
            return;
        }
        if crate::items::category(&item) == 2 && (item.flags & 0x30) >> 4 == 0 {
            item.hands = item.condition as u8;
        } else {
            item.condition = item.max_condition;
        }
        s.repairs[at..at + 19].copy_from_slice(&item.to_record());
        let name = crate::using::item_name(&item);
        let text = sprintf(&Arena::ds_text(READY), &[Arg::S(name)]);
        self.bar_message(tick, text);
        let before = self.player.record.encumbrance;
        if item.kind < 0x8D && !self.weight_taken(item.count) {
            self.too_heavy(tick, false);
            self.bar_back_let_go(tick);
            return;
        }
        let items = &mut self.player.record.items;
        let Some(slot) = items.iter().take(0x28).position(|i| i.flags & 0x40 == 0) else {
            if !rrc_runtime::keeps("repair_pickup_weighed_when_full") {
                self.player.record.encumbrance = before;
            }
            self.bar_message(tick, Arena::ds_text(INVENTORY_FULL));
            return;
        };
        item.flags &= 0x7F;
        items[slot] = item;
        if let Some(s) = &mut self.store {
            // +1E30C: the later entries a place up, the last emptied.
            let start = row * JOB;
            s.repairs.copy_within(start + JOB..JOBS_SIZE, start);
            s.repairs[JOBS_SIZE - JOB..JOBS_SIZE].fill(0);
        }
        self.items_sort();
        self.row_picture(YESNO);
    }

    /// A new job (`+1E0F2`): the gold shown (`+16D9C`); no free entry (`+1E393`), the bar back and DS:77D2 in it; else
    /// the inventory's list (`+2174E`: the items present, in order up to the first that isn't; none, DS:19C5 in the
    /// bar and the bar back).
    fn repair_new(&mut self, tick: &Tick) -> Polled {
        self.gold_shown();
        if self.free_job().is_none() {
            return self.repair_hands_full(tick);
        }
        let texts: Vec<Vec<u8>> = self
            .player
            .record
            .items
            .iter()
            .take(0x28)
            .take_while(|i| i.flags & 0x40 != 0)
            .map(crate::using::item_name)
            .collect();
        if texts.is_empty() {
            self.bar_message(tick, Arena::ds_text(NOTHING));
            self.bar_back_let_go(tick);
            return self.menu_again(tick);
        }
        self.repair_list_opened(tick, texts, crate::interface::TEENY_FONT, crate::store::list_row(), Wait::RepairItems)
    }

    /// `+1E16B`: the bar back, "Sorry, I already have my hands full..." in it.
    fn repair_hands_full(&mut self, tick: &Tick) -> Polled {
        self.bar_back_let_go(tick);
        self.bar_message(tick, Arena::ds_text(HANDS_FULL));
        self.menu_again(tick)
    }

    /// The item chosen (`+2174E`'s end, DS:13C8 its row): none, the bar back; else the bar back (`+17900`); not
    /// damaged, DS:77AD with its name in the bar (`+1E3BF`); no free entry, `+1E16B`; else its terms (`+1E17B`: its
    /// price into DS:1391 and DS:7861, its name into DS:1395 and DS:1376, `+1E3F8`) offered: the template 590h
    /// (`+1E63D`) and `yesno.img`'s row (`+1E5E9`).
    pub(crate) fn repair_item_chosen(&mut self, tick: &Tick, row: u16) -> Polled {
        let count = self.player.record.items.iter().take(0x28).take_while(|i| i.flags & 0x40 != 0).count();
        let Some(row) = self.repair_list_ended(row, count) else {
            self.bar_back_let_go(tick);
            return self.menu_again(tick);
        };
        self.resting.room = row as u8;
        self.bar_back_let_go(tick);
        let item = self.player.record.items[row].clone();
        if !damaged(&item) {
            let name = crate::using::item_name(&item);
            self.bar_message(tick, sprintf(&Arena::ds_text(NOT_DAMAGED), &[Arg::S(name)]));
            return self.menu_again(tick);
        }
        let Some(slot) = self.free_job() else { return self.repair_hands_full(tick) };
        let (gold, days) = terms(item.price);
        let Some(s) = &mut self.store else { return Polled::Closed };
        s.repair = Repair { price: item.price, gold, days, slot, ..Repair::default() };
        self.repair_terms_offered(tick, 0)
    }

    /// `+1E3E7` with `cx` and `+1E63D`: the template 590h + `cx`'s text with its codes made `+08D14`'s (`%a` the
    /// gold, DS:785F; `%t` the days, DS:785D; `%i` the item's name, DS:1376; each a word or a text), line feeds and
    /// returns spaces, lines of 60; then `+1E5E9`: `yesno.img` (`+164CE`), the text in the bar (`+16794`) and the
    /// row (`+167C8` with DS:13D3 1).
    fn repair_terms_offered(&mut self, tick: &Tick, cx: u16) -> Polled {
        let template = self.repair_template(TERMS + cx);
        let Some(s) = &self.store else { return Polled::Closed };
        let (gold, days) = (s.repair.gold, s.repair.days);
        let name = crate::using::item_name(&self.player.record.items[usize::from(self.resting.room)]);
        let mut format = Vec::new();
        let mut args = Vec::new();
        let mut i = 0;
        while i < template.len() {
            let code = (template[i] == b'%').then(|| template.get(i + 1).copied()).flatten();
            match code {
                Some(b'a') => {
                    format.extend_from_slice(b"%u");
                    args.push(Arg::U(gold));
                }
                Some(b't') => {
                    format.extend_from_slice(b"%u");
                    args.push(Arg::U(days));
                }
                Some(b'i') => {
                    format.extend_from_slice(b"%s");
                    args.push(Arg::S(name.clone()));
                }
                Some(c) => {
                    unported("a repair's template's code other than %a, %t and %i (ACD.EXE+1E63D: +08D14's own)");
                    format.extend_from_slice(&[b'%', c]);
                }
                None => {
                    format.push(template[i]);
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        let text = rebroken(sprintf(&format, &args));
        self.row_picture(YESNO);
        self.bar_lines(tick, &text);
        self.row_opened(tick);
        Polled::To(Wait::RepairTerms)
    }

    /// `+1E5A1`: DS:137A the key, DS:137E 0, DS:101C FFh, the template's text (`+1BCB4` with AX 2) into DS:1044.
    fn repair_template(&mut self, key: u16) -> Vec<u8> {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let text = template_text(&variant);
        self.texts_made(&text);
        text
    }

    /// The terms' row answered (`+167C8`'s end, the bar back): YES the deal (`+1E436`); NO the counter's questions
    /// (`+1E1AF`); CANCEL none (`+1E1DE`, then `+1E176`: the bar back). The same after the gold or the days typed
    /// (`+1E4F5`, `+1E588`).
    pub(crate) fn repair_terms_answered(&mut self, tick: &Tick, button: u16) -> Polled {
        self.bar_back_let_go(tick);
        match button {
            0 => self.repair_deal(tick),
            1 => self.repair_counter(tick),
            _ => self.repair_cancelled(tick),
        }
    }

    /// No job made (`+1E1DE`'s carry, `+1E13D`): the bar back (`+1E176`).
    fn repair_cancelled(&mut self, tick: &Tick) -> Polled {
        self.bar_back_let_go(tick);
        self.menu_again(tick)
    }

    /// `+1E1AF`: DS:7867 0, the gold shown (`+16D9C`), and DS:7761's three questions in a list (`+1E5D4`: DS:102C's
    /// font, `+17074` kind 0Bh).
    fn repair_counter(&mut self, tick: &Tick) -> Polled {
        self.gold_shown();
        let mut texts = Vec::new();
        let mut at = COUNTERS;
        for _ in 0..3 {
            let text = crate::choice::text(at);
            at += text.len() as u32 + 1;
            texts.push(text);
        }
        self.repair_list_opened(tick, texts, crate::interface::MENU_FONT, counter_row(), Wait::RepairCounter)
    }

    /// A question chosen (`+1E1BD`): the bar back (`+17900`); none, no job; else its handler (DS:775B): the gold typed
    /// (`+1E480`), the days typed (`+1E513`), or not interested (`+1E5B7`: the template 594h in the bar, a click, no
    /// job).
    pub(crate) fn repair_countered(&mut self, tick: &Tick, row: u16) -> Polled {
        let chosen = self.repair_list_ended(row, 3);
        self.bar_back_let_go(tick);
        match chosen {
            None => self.repair_cancelled(tick),
            Some(typed @ (0 | 1)) => {
                if let Some(s) = &mut self.store {
                    s.repair.typed = typed as u8;
                    s.repair.editor = None;
                }
                self.repair_asked(tick, true)
            }
            Some(_) => {
                let text = self.repair_template(TERMS + 4);
                self.bar_lines(tick, &text);
                self.bar_clicked(tick);
                self.repair_cancelled(tick)
            }
        }
    }

    /// `+1E480` or `+1E513`: DS:76DE's four bytes emptied (`fresh`), the question (58Ah the gold, 589h the days) in
    /// the bar (`+16794`) and the editor (`+167C8` with DS:13D3 2: 4 characters). Asked again after a text not all
    /// digits, the editor starts with that text (`+1E4B7` jumps past the emptying: quirk
    /// `repair_typed_kept_on_asking`; fixed, emptied).
    fn repair_asked(&mut self, tick: &Tick, fresh: bool) -> Polled {
        let Some(s) = &self.store else { return Polled::Closed };
        let typed = s.repair.typed;
        let kept = s.repair.editor.as_ref().map(|r| r.editor.buffer.clone());
        let buffer = match kept {
            Some(b) if !fresh && rrc_runtime::keeps("repair_typed_kept_on_asking") => b,
            _ => vec![0; 5],
        };
        let text = self.repair_template(if typed == 0 { ASK_GOLD } else { ASK_DAYS });
        self.bar_lines(tick, &text);
        crate::editor::empty_key_queue(tick);
        let lines = text.split(|&b| b == 0x0A).count() as u16;
        let editor = self.bar_editor(buffer, 4, lines);
        if let Some(s) = &mut self.store {
            s.repair.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
        }
        Polled::To(Wait::RepairTyped)
    }

    /// One poll of the editor's wait; ended, what was typed.
    pub(crate) fn repair_typed_poll(&mut self, tick: &Tick) -> Polled {
        let Some(mut running) = self.store.as_mut().and_then(|s| s.repair.editor.take()) else { return Polled::Closed };
        let edited = self.edit_poll(tick, &mut running);
        let ended = matches!(edited, crate::editor::Polled::Ended(_));
        let text = running.editor.text().to_vec();
        if let Some(s) = &mut self.store {
            s.repair.editor = Some(running);
        }
        if !ended {
            return Polled::Again;
        }
        self.repair_typed(tick, &text)
    }

    /// What was typed (`+1E4AC`, `+1E53F`; the editor's end, the bar back): nothing, no job; not all digits, asked
    /// again (`+1619C`); its number (`+052B6`) 0, no job; else the gold (DS:785F) and the days the price over it, or
    /// the days (DS:785D) and the gold the price over them (each its low word, quirk `repair_terms_low_words`; 0
    /// made 1), and the terms again (591h after the days, 592h after the gold).
    fn repair_typed(&mut self, tick: &Tick, text: &[u8]) -> Polled {
        self.bar_back_let_go(tick);
        if text.is_empty() {
            return self.repair_cancelled(tick);
        }
        if !text.iter().all(u8::is_ascii_digit) {
            return self.repair_asked(tick, false);
        }
        let number = text.iter().fold(0u16, |n, &d| n.wrapping_mul(10).wrapping_add(u16::from(d - b'0')));
        if number == 0 {
            return self.repair_cancelled(tick);
        }
        let Some(s) = &mut self.store else { return Polled::Closed };
        let r = &mut s.repair;
        let other = low_word(r.price / u32::from(number)).max(1);
        let cx = if r.typed == 0 {
            (r.gold, r.days) = (number, other);
            2
        } else {
            (r.days, r.gold) = (number, other);
            1
        };
        self.repair_terms_offered(tick, cx)
    }

    /// `+1E436`, the deal: the template 593h in the bar (`+16671`); the gold (DS:05C2) checked (too little, DS:198C in
    /// the bar: no job) and taken; ready at the days' minutes (`mul bx` in a word: quirk `repair_ready_minutes_wrap`;
    /// fixed, all of them) past now. Then the job (`+1E3A8`: in use, the minute, the item) and the item taken out of
    /// the inventory (`item_remove`; a worn one, its weapon type again, `weapon_type_set`), the inventory sorted.
    fn repair_deal(&mut self, tick: &Tick) -> Polled {
        let text = self.repair_template(TERMS + 3);
        self.bar_message(tick, text);
        let Some(s) = &self.store else { return Polled::Closed };
        let (gold, days, slot) = (u32::from(s.repair.gold), u32::from(s.repair.days), s.repair.slot);
        if self.player.gold < gold {
            self.bar_message(tick, Arena::ds_text(NO_GOLD));
            return self.repair_cancelled(tick);
        }
        self.player.gold -= gold;
        let minutes = days * DAY;
        let minutes = if rrc_runtime::keeps("repair_ready_minutes_wrap") { minutes & 0xFFFF } else { minutes };
        let ready = minutes.wrapping_add(self.clock.minutes);
        let index = usize::from(self.resting.room);
        let item = self.player.record.items[index].clone();
        let Some(s) = &mut self.store else { return Polled::Closed };
        let job = &mut s.repairs[slot * JOB..(slot + 1) * JOB];
        job[0] = 1;
        job[1..5].copy_from_slice(&ready.to_le_bytes());
        job[5..24].copy_from_slice(&item.to_record());
        self.item_remove(index);
        if item.flags & 0x80 != 0 {
            self.weapon_type();
        }
        self.items_sort();
        self.menu_again(tick)
    }

    /// `+167C8` with DS:13D3 0: the buttons let go (`wait_buttons_up`), then polls (update_mouse, the pointer drawn
    /// into the buffer, the buffer copied) until a button is down, and the bar back (`+17900`).
    pub(crate) fn bar_clicked(&mut self, tick: &Tick) {
        if self.bar_pages.take().is_some() {
            unported("a click in the services' bar after a text of more than three lines (ACD.EXE+16879)");
        }
        self.buttons_let_go(tick);
        let mut held = false;
        loop {
            self.mouse.update(&mut self.movement.buttons, tick);
            self.pointer_kept();
            if self.movement.buttons != 0 {
                break;
            }
            // The text as its first poll showed it while waited on, a picture between ticks (Rrecreate D269: repair's
            // tick 10, the keeper's answer held 157 refreshes).
            if !held {
                self.drawn.push(Drawn::Held);
                held = true;
            }
            if tick.inputs.read_out("ACD.EXE+09017") {
                unported("a click's wait in the services' bar read out (ACD.EXE+1687F; live: taken as clicked)");
                break;
            }
        }
        self.bar_back_let_go(tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terms_are_a_tenth_of_the_price_or_its_days() {
        assert_eq!(terms(3), (1, 3));
        assert_eq!(terms(300), (30, 10));
        assert_eq!(terms(10), (1, 10));
    }
}
