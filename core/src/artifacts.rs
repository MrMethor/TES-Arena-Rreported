//! The main quest's artifacts (roadmap phase 10; notes/systems.md, "The artifacts"): a citizen's General rumor under
//! twice the level and one (at most 20) percent sets one up (`+1E6DA`) and tells where its contact is (`+1FDE3`).
//! Its state is the player's block's DS:0FDD to 0FEF, carried (`saved.engine`) but for DS:0FE2 to 0FE5
//! (`made.quest_places`).

use rrc_runtime::Tick;

use crate::Arena;

/// The data segment, in the image.
const DS: u32 = 0x3BA00;
/// DS:7883: each artifact's province; DS:78C3: its item's kind.
const PROVINCES: u32 = DS + 0x7883;
const KINDS: u32 = DS + 0x78C3;
/// The errand's bytes (DS offsets): the artifact (DS:0FDD), its contact's tavern (DS:0FDE, the taverns' list's
/// entry: its cell, then its name's two draws), the flags (DS:0FE6: 2 under way, 4 and 8 later steps; bit 0 the
/// haggle's), the artifacts found (DS:0FE7, a word, a bit each), the minute it was told (DS:0FE9), a draw of 2 to 7
/// (DS:0FED) and the contact's price (DS:0FEE).
const ARTIFACT: usize = 0x0FDD;
const CONTACT: usize = 0x0FDE;
const FLAGS: usize = 0x0FE6;
const FOUND: usize = 0x0FE7;
const TOLD_AT: usize = 0x0FE9;
const DRAW: usize = 0x0FED;
const PRICE: usize = 0x0FEE;
/// "The chest opens..." (DS:7C4B), a chest's lock opened (`+29A8B`).
const CHEST_OPENS: u16 = 0x7C4B;
/// DS:0AB2: what the codes' `%nt` names (0: the errand's tavern, DS:0FE0's).
const NAMES: usize = 0x0AB2;
/// The errand's bytes `+1EAD8` clears once the artifact is found (DS:0FDD, 13h of them, but DS:0FE7's word).
const ERRAND: usize = 0x13;
/// `+1EB31`'s tables, by the artifact's kind & 7Fh: the type its maker is asked for (DS:36DD), a plain one's
/// material (DS:36ED), its +11h (DS:78B3); a ring's (10 to 12) +4 (DS:7870, from 10).
const TYPES: u32 = DS + 0x36DD;
const ELEVENTHS: u32 = DS + 0x78B3;
const MATERIALS: u32 = DS + 0x36ED;
const RINGS: u32 = DS + 0x7870;
/// "Your inventory is full." (DS:19DE).
const FULL: u32 = DS + 0x19DE;

impl Arena {
    /// `+1FDE3`: an artifact set up (`+1E6DA`; none, false); DS:8A52 and 8A54 its contact's tavern's cell
    /// (DS:0FDE, 0FDF: `%di` measures from them), CCh + the artifact's text (`+1BCB4` with AX 0, DS:9288 60h) with
    /// DS:0AB2 0 meanwhile (`%nt` the contact's tavern), then FFh. True when it was told.
    pub(crate) fn artifact_rumor(&mut self, tick: &Tick, record: u16) -> bool {
        if !self.artifact_set_up() {
            return false;
        }
        let byte = |a: &Self, at: usize| a.saved.engine_byte(at);
        self.codes_kept.seeds = (u16::from(byte(self, CONTACT)), u16::from(byte(self, CONTACT + 1)));
        let key = 0xCC + u16::from(byte(self, ARTIFACT));
        self.saved.set_engine_byte(NAMES, 0);
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message_over_view(tick, text, look);
        self.saved.set_engine_byte(NAMES, 0xFF);
        true
    }

    /// `+1E6DA`: none while an item of a kind from 80h is held (`+1E72A`, the first as many slots as items are
    /// present) or, with DS:0FE6 & 4, ever; else DS:0FE6 0, an artifact drawn (`+1E7BF`), none where its province is
    /// the location's (`+1E741`); its contact a tavern of the town's drawn (`+1E7A1`), the provinces (`+1E75B`), the
    /// errand under way (`+1E780`) and its minute and draw (`+1E881`).
    fn artifact_set_up(&mut self) -> bool {
        let items = &self.player.record.items;
        let held = items.iter().filter(|i| i.flags & 0x40 != 0).count();
        if items.iter().take(held).any(|i| i.kind & 0x80 != 0) {
            return false;
        }
        if self.saved.engine_byte(FLAGS) & 4 != 0 {
            return false;
        }
        self.saved.set_engine_byte(FLAGS, 0);
        let Some(artifact) = self.artifact_drawn() else { return false };
        let program = rrc_runtime::original::program();
        let province = program.bytes(PROVINCES + u32::from(artifact), 1)[0];
        if province == self.location.province {
            return false;
        }
        // +1E7A1: a tavern of the town's (DS:1AB5's list, DS:1387 of them).
        let count = self.town.lists.tavern_count;
        let at = usize::from(self.random.range(0, count));
        let entry = self.town.lists.taverns.get(at).copied().unwrap_or([0; 4]);
        for (i, b) in entry.iter().enumerate() {
            self.saved.set_engine_byte(CONTACT + i, *b);
        }
        // +1E75B: DS:0FE3 its province, DS:0FE5 another drawn below 8, DS:0FE4 FFh.
        self.made.quest_places.resize(4, 0);
        self.made.quest_places[1] = province;
        let other = loop {
            let p = self.random.range(0, 8) as u8;
            if p != province {
                break p;
            }
        };
        self.made.quest_places[3] = other;
        self.made.quest_places[2] = 0xFF;
        // +1E780: under way; its price 30 × the artifact + 500.
        let flags = self.saved.engine_byte(FLAGS) | 2;
        self.saved.set_engine_byte(FLAGS, flags);
        let price = 0x1Eu16.wrapping_mul(u16::from(artifact)).wrapping_add(0x1F4);
        self.saved.set_engine_byte(PRICE, price as u8);
        self.saved.set_engine_byte(PRICE + 1, (price >> 8) as u8);
        // +1E881: the minute (DS:05CC's dword) and a draw of 2 to 7.
        for (i, b) in self.clock.minutes.to_le_bytes().iter().enumerate() {
            self.saved.set_engine_byte(TOLD_AT + i, *b);
        }
        let draw = self.random.range(2, 8) as u8;
        self.saved.set_engine_byte(DRAW, draw);
        true
    }

    /// `+1E937`: the errand's days left: DS:0FED less the days (1440 minutes) since DS:0FE9, a word, signed.
    pub(crate) fn artifact_days_left(&self) -> i16 {
        let at = |i: usize| self.saved.engine_byte(TOLD_AT + i);
        let told = u32::from_le_bytes([at(0), at(1), at(2), at(3)]);
        let days = self.clock.minutes.wrapping_sub(told) / 0x5A0;
        (u16::from(self.saved.engine_byte(DRAW))).wrapping_sub(days as u16) as i16
    }

    /// `+1E7BF`: up to 50 draws below 16 for an artifact not found yet (DS:0FE7's bit clear), after 50 found ones the
    /// bits cleared and one more; each not found one's item made (`+195C3`: of a kind from 89h, or one the class can
    /// use), else drawn again within the 50. DS:0FDD it, its bit set; none after the 50.
    fn artifact_drawn(&mut self) -> Option<u8> {
        let found = |a: &Self| u16::from_le_bytes([a.saved.engine_byte(FOUND), a.saved.engine_byte(FOUND + 1)]);
        let mut tries = 0x32u16;
        loop {
            let n = self.random.range(0, 0x10) as u8;
            if found(self) >> n & 1 != 0 {
                tries -= 1;
                if tries == 0 {
                    self.saved.set_engine_byte(FOUND, 0);
                    self.saved.set_engine_byte(FOUND + 1, 0);
                    tries = 1;
                }
                continue;
            }
            if self.artifact_usable(n) {
                self.saved.set_engine_byte(ARTIFACT, n);
                let bits = found(self) | 1 << n;
                self.saved.set_engine_byte(FOUND, bits as u8);
                self.saved.set_engine_byte(FOUND + 1, (bits >> 8) as u8);
                return Some(n);
            }
            tries -= 1;
            if tries == 0 {
                return None;
            }
        }
    }

    /// `+195C3` for artifact `n`'s kind (DS:78C3): from 89h, yes; else its item made at DS:13DA (the kind, category by
    /// it: 0 to 83h, 1 to 88h, 2 after; condition 1) and whether the class can use it (`+190B2`).
    fn artifact_usable(&self, n: u8) -> bool {
        let kind = rrc_runtime::original::program().bytes(KINDS + u32::from(n), 1)[0];
        if kind >= 0x89 {
            return true;
        }
        let mut item = [0u8; crate::wake::ITEM];
        item[0] = kind;
        let category = if kind <= 0x83 { 0 } else { 1 };
        item[0x0E] = category << 2;
        item[6] = 1;
        let class = self.player.record.class & 0x1F;
        crate::wake::usable(&item, class, (&self.spells.general, &self.spells.own))
    }
}

/// "...More" (DS:4B1B), between a text's pages in the bar.
const MORE: u32 = DS + 0x4B1B;
/// The word the contact met again's draw takes first (quirk `contact_again_draw_astray`): 480A:2E65, the far pointer
/// `artfact2.dat`'s bytes at 91EEh make, is DS:E385 with the program loaded as in Clockwork's runs (at 1118h; a DOS that
/// loads it elsewhere gives other words); a table's 0201h, never written.
const POOL_WORD: u32 = DS + 0xE385;

impl Arena {
    /// `+1E817` at a tavern's set-up (`+1D958`): unless `player_state` & 4000h, DS:0FE6 & 4, DS:0FE6 without 2, or the
    /// door (DS:0FD2, its low byte halved) not the contact's tavern's (DS:0FDE): DS:0AB2 FFh, nothing. Else DS:0AB2 0;
    /// no days left (`+1E937`), the errand over (DS:0FE6 & F1h), DS:0AB2 FFh; else (`+1E898`) with DS:0FE6 & 1
    /// `contact_again` (`+1E959`), else the contact's haggle (`+19960` with DH 5, or 6 with DS:0FE6 & 8: its price DS:0FEE,
    /// margins 1Eh and 28h, the player's mood). True while it waits.
    pub(crate) fn contact_met(&mut self, tick: &Tick) -> bool {
        let flags = self.saved.engine_byte(FLAGS);
        let door = (self.town.door & 0xFF00) | ((self.town.door & 0xFF) >> 1);
        let contact = u16::from_le_bytes([self.saved.engine_byte(CONTACT), self.saved.engine_byte(CONTACT + 1)]);
        if self.player.state & 0x4000 != 0 || flags & 4 != 0 || flags & 2 == 0 || door != contact {
            self.saved.set_engine_byte(NAMES, 0xFF);
            return false;
        }
        self.saved.set_engine_byte(NAMES, 0);
        if self.artifact_days_left() <= 0 {
            // +1E860: the errand over.
            self.saved.set_engine_byte(FLAGS, flags & 0xF1);
            self.saved.set_engine_byte(NAMES, 0xFF);
            return false;
        }
        if flags & 1 != 0 {
            return self.contact_again(tick);
        }
        let kind = if flags & 8 != 0 { 6 } else { 5 };
        let price = u16::from_le_bytes([self.saved.engine_byte(PRICE), self.saved.engine_byte(PRICE + 1)]);
        let mood = self.mood();
        if let Some(t) = &mut self.tavern {
            t.haggle = Some(crate::haggle::Haggle::new(kind, u32::from(price), [0x1E, 0x28], mood));
        }
        // +1996B: DS:1034's tiles made current (and DS:102C's font).
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
        // +19999: the haggle's margins kept.
        self.haggle_margins = [0x1E, 0x28];
        // +199B5: `negotbut.img`; +19EC1: with a price of 1 `yesno.img` over it; the text of situation 0 (`+19D3D`).
        self.row_picture(0x1322);
        if price == 1 {
            self.row_picture(0x132F);
        }
        let text = self.contact_text(tick, kind, 0);
        self.bar_paged(tick, &text, crate::tavern::Wait::ContactOffer)
    }

    /// `+19D3D` for the haggle's kinds 5 and 6 (`artfact1.dat`, `artfact2.dat`): the artifact (DS:0FDD) × 15 + 3 ×
    /// `situation` + a draw below 3 (but for situation 1), its codes filled (`+2DA2A`), its line feeds and returns
    /// spaces, broken into lines of 60 (`+1633F`).
    pub(crate) fn contact_text(&mut self, tick: &Tick, kind: u8, situation: u8) -> Vec<u8> {
        let artifact = u16::from(self.saved.engine_byte(ARTIFACT));
        let draw = if situation == 1 { 0 } else { self.random.range(0, 3) };
        let n = artifact * 15 + 3 * u16::from(situation) + draw;
        let file = if kind == 6 { "ARTFACT2.DAT" } else { "ARTFACT1.DAT" };
        let raw = match crate::texts::game_file(file) {
            Ok(bytes) => bytes.split(|&b| b == 0).nth(usize::from(n)).map(<[u8]>::to_vec).unwrap_or_default(),
            Err(e) => {
                crate::unported(&format!("the artifact's contact's texts: {e}"));
                Vec::new()
            }
        };
        self.contact_filled(tick, &raw)
    }

    /// A contact's text filled (`+2DA2A`), its line feeds and returns spaces (`+1EC33`), lines of 60 (`+1633F`).
    fn contact_filled(&mut self, tick: &Tick, raw: &[u8]) -> Vec<u8> {
        let mut text = self.codes_filled(tick, raw, &crate::codes::Codes::default());
        for b in &mut text {
            if matches!(*b, 0x0A | 0x0D) {
                *b = b' ';
            }
        }
        crate::cinematic::break_lines(&mut text, 60);
        text
    }

    /// `+167C8` with DS:13D3 1: `text`'s lines (`+16794`, 3 a page) into the bar a page at a time (`+178CC` keeps it;
    /// the lines at x 20h, y 91h + 9n in C0h, DS:102E's font): but on the last, "...More" (DS:4B1B, at 11Dh, A9h in
    /// 4Bh), the copy and a click (`page_wait`), the bar back (`+17900`); on the last its row (`+17941`) and `after`.
    /// True while it waits.
    pub(crate) fn bar_paged(&mut self, tick: &Tick, text: &[u8], after: crate::tavern::Wait) -> bool {
        let lines: Vec<Vec<u8>> = text.split(|&b| b == 0x0A).map(<[u8]>::to_vec).collect();
        let pages: Vec<Vec<Vec<u8>>> = lines.chunks(3).map(<[Vec<u8>]>::to_vec).collect();
        if let Some(t) = &mut self.tavern {
            t.pages = pages;
            t.after_pages = after;
        }
        self.page_shown(tick)
    }

    /// The next of the bar's pages shown, and its wait. True while it waits.
    fn page_shown(&mut self, tick: &Tick) -> bool {
        let Some(t) = &mut self.tavern else { return false };
        if t.pages.is_empty() {
            return false;
        }
        let page = t.pages.remove(0);
        let last = t.pages.is_empty();
        let after = t.after_pages;
        let texts = page.into_iter().enumerate().map(|(i, l)| (0x20, 0x91 + 9 * i as u16, l)).collect();
        self.drawn.extend([
            crate::drawn::Drawn::BarKept,
            crate::drawn::Drawn::Texts { font: crate::interface::TEENY_FONT, colour: 0xC0, texts },
        ]);
        if last {
            use crate::tavern::Wait;
            if matches!(
                after,
                Wait::ContactLeft
                    | Wait::ContactDeal
                    | Wait::ContactAgainLeft
                    | Wait::ContactAgainDeal
                    | Wait::ContactInsulted
                    | Wait::ContactGaveUp
                    | Wait::ContactGaveUpAgain
            ) {
                // +16879 (DS:13D3 0): the buttons let go (+17761), a click (+1687F: update_mouse, the pointer, the
                // copy, until a button), the bar back (+17900).
                self.drawn.push(crate::drawn::Drawn::Copied);
                self.buttons_let_go(tick);
                let mut held = false;
                loop {
                    self.mouse.update(&mut self.movement.buttons, tick);
                    self.pointer_kept();
                    if self.movement.buttons != 0 {
                        break;
                    }
                    // The page as its first poll showed it while waited on, a picture between ticks (Rrecreate D269:
                    // artifactgiveup's tick 30, the contact's answer held 153 refreshes, the pointer where it was).
                    if !held {
                        self.drawn.push(crate::drawn::Drawn::Held);
                        held = true;
                    }
                    if tick.inputs.read_out("ACD.EXE+09017") {
                        crate::unported("a text's last page's click read out (ACD.EXE+1687F; live: taken as clicked)");
                        break;
                    }
                }
                self.bar_back_let_go(tick);
                return match after {
                    Wait::ContactDeal => {
                        // +19F51: `negotbut.img` again.
                        self.row_picture(0x1322);
                        self.contact_dealt(tick)
                    }
                    Wait::ContactAgainDeal => self.contact_dealt(tick),
                    Wait::ContactAgainLeft => self.contact_ended(tick),
                    Wait::ContactInsulted => {
                        // +19F86: `negotbut.img` again; +19A29: asked again.
                        self.row_picture(0x1322);
                        self.contact_counter_asked(tick)
                    }
                    Wait::ContactGaveUp => {
                        self.row_picture(0x1322);
                        self.contact_countered_kept();
                        if rrc_runtime::keeps("contact_gives_up_twice") {
                            let kind = self.tavern.as_ref().and_then(|t| t.haggle.as_ref()).map_or(5, |h| h.kind);
                            let text = self.contact_text(tick, kind, 3);
                            return self.bar_paged(tick, &text, Wait::ContactGaveUpAgain);
                        }
                        self.contact_ended(tick)
                    }
                    _ => self.contact_left(tick),
                };
            }
            self.row_opened(tick);
            if let Some(t) = &mut self.tavern {
                t.wait = after;
            }
            return !self.tavern_poll(tick, after, true);
        }
        let more = crate::to_nul(rrc_runtime::original::program().bytes(MORE, 0x10)).to_vec();
        self.drawn.extend([
            crate::drawn::Drawn::Texts { font: crate::interface::TEENY_FONT, colour: 0x4B, texts: vec![(0x11D, 0xA9, more)] },
            crate::drawn::Drawn::Copied,
        ]);
        if let Some(t) = &mut self.tavern {
            t.wait = crate::tavern::Wait::Page;
        }
        !self.tavern_poll(tick, crate::tavern::Wait::Page, true)
    }

    /// A round of a page's wait (`+16837`): update_mouse, the pointer into the buffer and the copy; whether a button
    /// is down (DS:AFF9).
    pub(crate) fn page_poll(&mut self, tick: &Tick) -> bool {
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_kept();
        self.movement.buttons != 0
    }

    /// A page clicked on: the bar back (`+17900`), the next page. True while it waits.
    pub(crate) fn page_next(&mut self, tick: &Tick) -> bool {
        self.bar_back_let_go(tick);
        self.page_shown(tick)
    }

    /// The contact's offer answered (`+19EC1`'s row, the bar back, `+17900`): ACCEPT (`contact_accepted`), COUNTER
    /// (`+19A29`: `contact_counter_asked`), or REJECT (`+19BFB`): whether he countered kept (`+19D24`), his farewell
    /// (`+19F16`: situation 3's text, DS:9288 3Ch, its last page a click, `negotbut.img` again), then `+1E875`. True
    /// while it waits.
    pub(crate) fn contact_offer_answered(&mut self, tick: &Tick, button: u16) -> bool {
        self.bar_back_let_go(tick);
        let kind = self.tavern.as_ref().and_then(|t| t.haggle.as_ref()).map_or(5, |h| h.kind);
        match button {
            0 => self.contact_accepted(tick, kind),
            1 => self.contact_counter_asked(tick),
            _ => self.contact_rejected(tick, kind),
        }
    }

    /// `+19BFB` for kinds 5 and 6: whether he countered kept (`+19D24`), his farewell (`+19F16`), then `+1E875`. True
    /// while it waits.
    fn contact_rejected(&mut self, tick: &Tick, kind: u8) -> bool {
        self.contact_countered_kept();
        let text = self.contact_text(tick, kind, 3);
        self.bar_paged(tick, &text, crate::tavern::Wait::ContactLeft)
    }

    /// `+19A29`: another round, the counter offer asked (the editor in the bar). True while it waits.
    fn contact_counter_asked(&mut self, tick: &Tick) -> bool {
        let Some(mut h) = self.tavern.as_mut().and_then(|t| t.haggle.take()) else { return false };
        let step = self.counter_asked(tick, &mut h, false);
        self.contact_haggled(tick, h, step)
    }

    /// Where a counter offer leaves the contact's haggle (`+19A50` on, kinds 5 and 6): typing, the editor's wait;
    /// none typed, `+19D02` (nothing kept) and `+1E875`; a price taken (`+19C22`), DS:0FEE it and as ACCEPT's (the gold,
    /// the deal); insulted (`+19F0F`: situation 2's text in pages, a click, `negotbut.img`) and asked again; given up
    /// (`+19BF8`); his counter (`+19ECC`: `yesno.img` at a price of 1, situation 4's text in pages, the row). True
    /// while it waits.
    pub(crate) fn contact_haggled(&mut self, tick: &Tick, mut h: crate::haggle::Haggle, step: crate::haggle::Step) -> bool {
        use crate::haggle::Step;
        use crate::tavern::Wait;
        let kind = h.kind;
        let price = h.price;
        let Some(t) = &mut self.tavern else { return false };
        t.haggle = Some(h.clone());
        match step {
            Step::Typing => {
                t.wait = Wait::ContactTyping;
                !self.tavern_poll(tick, Wait::ContactTyping, true)
            }
            Step::Left => self.contact_ended(tick),
            // The contact's price (30 × the artifact + 500) is never halved: what is shown is paid.
            Step::Taken { paid, .. } => {
                let taken = paid as u16;
                h.price = taken;
                if let Some(t) = &mut self.tavern {
                    t.haggle = Some(h);
                }
                self.saved.set_engine_byte(PRICE, taken as u8);
                self.saved.set_engine_byte(PRICE + 1, (taken >> 8) as u8);
                self.contact_accepted(tick, kind)
            }
            Step::Insulted => {
                let text = self.contact_text(tick, kind, 2);
                self.bar_paged(tick, &text, Wait::ContactInsulted)
            }
            Step::GaveUp => {
                let text = self.contact_text(tick, kind, 3);
                self.bar_paged(tick, &text, Wait::ContactGaveUp)
            }
            Step::Countered => {
                if price == 1 {
                    self.row_picture(0x132F);
                }
                let text = self.contact_text(tick, kind, 4);
                self.bar_paged(tick, &text, Wait::ContactCounterRow)
            }
            Step::Row => {
                crate::unported("a store's counter row in the artifact's contact's haggle");
                self.contact_ended(tick)
            }
        }
    }

    /// His counter's row answered (`+167C8`'s end, the bar back; at a price of 1 NO is CANCEL): YES (`+19C86`) as
    /// ACCEPT, CANCEL as REJECT (`+19BFB`), NO asked again (`+19A29`). True while it waits.
    pub(crate) fn contact_counter_answered(&mut self, tick: &Tick, button: u16) -> bool {
        self.bar_back_let_go(tick);
        let Some(h) = self.tavern.as_ref().and_then(|t| t.haggle.clone()) else { return false };
        let button = if h.price == 1 && button == 1 { 2 } else { button };
        match button {
            0 => self.contact_accepted(tick, h.kind),
            2 => self.contact_rejected(tick, h.kind),
            _ => self.contact_counter_asked(tick),
        }
    }

    /// ACCEPT (`+19C97`): too little gold, DS:198C in the bar (`+16671`), a counter counted (DS:65A2 1) and kept
    /// (`+19D24`), then `+1E875`; else the price paid and the deal (`+19F1E`: the bar back, situation 1's text in pages,
    /// its last a click, `negotbut.img` again), then `contact_dealt`. True while it waits.
    fn contact_accepted(&mut self, tick: &Tick, kind: u8) -> bool {
        let price = self.tavern.as_ref().and_then(|t| t.haggle.as_ref()).map_or(0, |h| h.price);
        if self.player.gold < u32::from(price) {
            self.bar_message(tick, Arena::ds_text(0x198C));
            if let Some(h) = self.tavern.as_mut().and_then(|t| t.haggle.as_mut()) {
                h.round = 1;
            }
            self.contact_countered_kept();
            return self.contact_ended(tick);
        }
        self.player.gold -= u32::from(price);
        self.bar_back_let_go(tick);
        let text = self.contact_text(tick, kind, 1);
        self.bar_paged(tick, &text, crate::tavern::Wait::ContactDeal)
    }

    /// The deal's end: DS:0FE6 | 8 | 4 and `+1E8EF`: 1F6h's text (`+1BCB4` with AX 2)
    /// into the logbook (`+27E3A`); "%amn" filled (`+2DA2A`), a dungeon of the artifact's province (DS:0FE3) named so
    /// (`+27B7A` with 1: DS:0FE2 its number), DS:0FE6 | 4, and marked on its map (`+27B7A` with 4); then `+1E875`.
    fn contact_dealt(&mut self, tick: &Tick) -> bool {
        let flags = self.saved.engine_byte(FLAGS);
        self.saved.set_engine_byte(FLAGS, flags | 8 | 4);
        self.set_template_key(0x1F6);
        let variant = self.template_variant(0x1F6);
        let entry = self.template_filled(tick, &variant, &crate::codes::Codes::default(), 0x3C);
        self.texts_made(&entry);
        self.logbook_add(&entry);
        let name = self.codes_filled(tick, b"%amn", &crate::codes::Codes::default());
        self.made.quest_places.resize(4, 0);
        let province = self.made.quest_places[1];
        let (number, _, _, _) = self.dungeon_named(province, &name);
        self.made.quest_places[0] = number as u8;
        let flags = self.saved.engine_byte(FLAGS);
        self.saved.set_engine_byte(FLAGS, flags | 4);
        self.dungeon_marked(province, number);
        self.contact_ended(tick)
    }

    /// The contact met again after a keeper countered (`+1E959`, DS:0FE6 & 1): the days left into DS:7880 (which
    /// nothing reads), `artfact2.dat` read (DS:7873, `+07428`), `yesno.img` (`+164CE`), situation 0's text (`+1EA45`: as
    /// `+19D3D`'s, from that file) in the bar's pages, its last the row (DS:13D3 1). True while it waits.
    fn contact_again(&mut self, tick: &Tick) -> bool {
        if let Some(t) = &mut self.tavern {
            t.again_draws = 0;
        }
        self.row_picture(0x132F);
        let text = self.contact_again_text(tick, 0);
        self.bar_paged(tick, &text, crate::tavern::Wait::ContactAgain)
    }

    /// `+1EA45`: `artfact2.dat`'s text of the artifact × 15 + 3 × `situation` + a draw below 3 (but for situation 1),
    /// filled as `contact_text`'s. Its draw runs with DS the file's segment (quirk `contact_again_draw_astray`):
    /// random_word's pool, by the file's bytes at 91EEh (480A:2E65 and its count "e "), gives the word at 480A:2E65 +
    /// 2 × the draws before (in Clockwork's runs ACD.EXE+49D85 on), and moves the file's 91EEh on by 2 and its 91F2h
    /// back by 1, the text read from the file as so changed; the game's seed untouched.
    fn contact_again_text(&mut self, tick: &Tick, situation: u8) -> Vec<u8> {
        let artifact = u16::from(self.saved.engine_byte(ARTIFACT));
        let astray = rrc_runtime::keeps("contact_again_draw_astray");
        let draws = self.tavern.as_ref().map_or(0, |t| t.again_draws);
        let draw = if situation == 1 {
            0
        } else if astray {
            if let Some(t) = &mut self.tavern {
                t.again_draws += 1;
            }
            let at = POOL_WORD + 2 * u32::from(draws);
            let word = rrc_runtime::original::program().bytes(at, 2);
            u16::from_le_bytes([word[0], word[1]]) % 3
        } else {
            self.random.range(0, 3)
        };
        let n = artifact * 15 + 3 * u16::from(situation) + draw;
        let mut bytes = match crate::texts::game_file("ARTFACT2.DAT") {
            Ok(bytes) => bytes,
            Err(e) => {
                crate::unported(&format!("the artifact's contact's texts: {e}"));
                Vec::new()
            }
        };
        let moved = self.tavern.as_ref().map_or(0, |t| t.again_draws);
        if astray && moved > 0 && bytes.len() >= 0x91F4 {
            let word = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
            let offset = word(&bytes, 0x91EE).wrapping_add(2 * moved);
            let left = word(&bytes, 0x91F2).wrapping_sub(moved);
            bytes[0x91EE..0x91F0].copy_from_slice(&offset.to_le_bytes());
            bytes[0x91F2..0x91F4].copy_from_slice(&left.to_le_bytes());
        }
        let raw = bytes.split(|&b| b == 0).nth(usize::from(n)).map(<[u8]>::to_vec).unwrap_or_default();
        self.contact_filled(tick, &raw)
    }

    /// The row met again answered (after `+17900`): Yes (0) with gold enough (DS:0FEE) the price paid and situation 1's
    /// text in pages, its last a click, then the deal's end; with too little DS:198C in the bar (`+16671`); No (1) his
    /// farewell (`+1EA1D`: situation 3's, its last a click); else nothing. Without the deal, `+1E875`. True while it
    /// waits.
    pub(crate) fn contact_again_answered(&mut self, tick: &Tick, button: u16) -> bool {
        self.bar_back_let_go(tick);
        match button {
            0 => {
                let price = u16::from_le_bytes([self.saved.engine_byte(PRICE), self.saved.engine_byte(PRICE + 1)]);
                if self.player.gold < u32::from(price) {
                    self.bar_message(tick, Arena::ds_text(0x198C));
                    return self.contact_ended(tick);
                }
                self.player.gold -= u32::from(price);
                let text = self.contact_again_text(tick, 1);
                self.bar_paged(tick, &text, crate::tavern::Wait::ContactAgainDeal)
            }
            1 => {
                let text = self.contact_again_text(tick, 3);
                self.bar_paged(tick, &text, crate::tavern::Wait::ContactAgainLeft)
            }
            _ => self.contact_ended(tick),
        }
    }

    /// `+23851`: the targets' last taken (DS:C765 less one, DS:C6E5's word: x and y bytes), the INF's eighth flat kind
    /// (DS:C93B, a chest's) put on its cell as 80xxh (the word at y × 256 + x × 2, `shl bl,1`), and DS:0FEE that
    /// offset: the chest `+23873` finds.
    pub(crate) fn artifact_chest_put(&mut self) {
        self.level.target_count = self.level.target_count.wrapping_sub(1);
        let target = self.level.targets.get(usize::from(self.level.target_count)).copied().unwrap_or(0);
        let offset = (target & 0xFF00) | ((target << 1) & 0xFF);
        let kind = self.level.flat_kinds.get(7).copied().unwrap_or(0);
        if let Some(word) = self.map.as_mut().and_then(|map| map.get_mut(usize::from(offset >> 1))) {
            *word = 0x8000 | u16::from(kind);
        }
        self.saved.set_engine_byte(PRICE, offset as u8);
        self.saved.set_engine_byte(PRICE + 1, (offset >> 8) as u8);
    }

    /// `+299D5`: a chest's flat picked at `cell` (its byte place in the map, `+29977`): `+23873` first; a chest of no
    /// errand's, its lock (`clicks::Lock::chest`). Opened (`+29A67`): `+29719`'s text, the chest's byte in the map the
    /// INF's ninth kind (DS:C93C, the chest open), "The chest opens..." (DS:7C4B) for 0Fh passes and sound 15h at
    /// `player_cell` (`+23BCA`).
    /// True when a screen it opened waits (the level-up's, `Modal::LevelUp`: the pass goes on as it closes).
    pub(crate) fn chest_clicked(&mut self, tick: &Tick, cell: u16) -> bool {
        if let Some(waits) = self.artifact_chest_opened(tick, cell) {
            return waits;
        }
        let mut lock = crate::clicks::Lock {
            player: &mut self.player,
            view: &mut self.view,
            random: &mut self.random,
            status: &mut self.status,
            status_own: &mut self.status_own,
            pilfered: &mut self.pilfered,
            drawn: &mut self.drawn,
            scratch_level: &mut self.scratch_level,
        };
        if lock.chest(cell) {
            let open = self.level.flat_kinds.get(8).copied().unwrap_or(0);
            if let Some(word) = self.map.as_mut().and_then(|map| map.get_mut(usize::from(cell >> 1))) {
                *word = *word & 0xFF00 | u16::from(open);
            }
            self.status = crate::Status::shown(CHEST_OPENS, crate::spell_effects::TEXT_TIMER);
            self.play_sound(0x15, self.player.cell, tick);
        }
        false
    }

    /// `+23873`: in a dungeon (`location_kind` 3), the chest at DS:0FEE: DS:102C's font made current (`+09AE6`); in
    /// the map's dungeon (DS:0FE3's province, DS:0FE2 its number) the chest taken off (`+239E5`: its map word 0), the map
    /// found (`+1EA80`), DS:0FE3 FFh; in the artifact's (DS:0FE5, DS:0FE4), the artifact (`+238CB`). None where it
    /// wasn't the errand's; else whether a screen it opened waits.
    pub(crate) fn artifact_chest_opened(&mut self, tick: &Tick, cell: u16) -> Option<bool> {
        let place = u16::from_le_bytes([self.saved.engine_byte(PRICE), self.saved.engine_byte(PRICE + 1)]);
        if self.level.location_kind != 3 || cell != place {
            return None;
        }
        self.made.quest_places.resize(4, 0);
        let q = self.made.quest_places.clone();
        let (id, province) = (self.location.id & 0x1F, self.location.province);
        if province == q[1] && id == q[0] {
            if let Some(word) = self.map.as_mut().and_then(|map| map.get_mut(usize::from(cell >> 1))) {
                *word = 0;
            }
            self.artifact_map_found(tick);
            self.made.quest_places[1] = 0xFF;
            return Some(false);
        }
        if province == q[3] && id == q[2] {
            return Some(self.artifact_chest_found(tick, cell));
        }
        None
    }

    /// `+238CB`, the artifact's chest in its dungeon: the artifact whose kind is 8Eh (`+1EC56`: the Oghma Infinium) is
    /// read: the chest taken off (`+239E5`), 1FAh's text in a message box (`+1BCAC` with AX 0, DS:137E 0), DS:0FDD
    /// 8Eh and a level's screen (`+12974`: 50 points), then (`artifact_read`) DS:0FE5 FFh, DS:0FE6 & FBh and DS:0FDD
    /// 0; else with no free place among the 40 (`+177F1`) "Your inventory is full." (DS:19DE, `message_box` in
    /// DS:1026's font, `+15C2A`, and DS:9288's colour), the chest left; else the chest taken off (`+239E5`), the artifact found (`+1EAD8`)
    /// and DS:0FE5 FFh. True when the level's screen waits.
    fn artifact_chest_found(&mut self, tick: &Tick, cell: u16) -> bool {
        if self.saved.engine_byte(ARTIFACT) == artifact_of_kind(0x8E) {
            if let Some(word) = self.map.as_mut().and_then(|map| map.get_mut(usize::from(cell >> 1))) {
                *word = 0;
            }
            let text = self.quest_text(tick, 0x1FA);
            self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60));
            self.saved.set_engine_byte(ARTIFACT, 0x8E);
            // +238F4: CX not set, the bonus loop's count as the box's last update_mouse left it (quirk
            // `artifact_level_draws_by_pointer`; fixed, one level's).
            let draws = if rrc_runtime::keeps("artifact_level_draws_by_pointer") {
                match self.mouse.driver_cx {
                    0 => 0x1_0000,
                    cx => u32::from(cx),
                }
            } else {
                1
            };
            return self.level_up_screen(tick, draws, true);
        }
        if !self.player.record.items.iter().take(0x28).any(|i| i.flags & 0x40 == 0) {
            // +23926: DS:1026's font (`+15C2A`), the colour the pass left (DS:9288).
            let look = (crate::choice::FONT, crate::interface::MARBLE, crate::CURRENT_COLOUR);
            self.boxed_message_over_view(tick, crate::choice::text(FULL), look);
            return false;
        }
        if let Some(word) = self.map.as_mut().and_then(|map| map.get_mut(usize::from(cell >> 1))) {
            *word = 0;
        }
        self.artifact_found(tick);
        self.made.quest_places.resize(4, 0);
        self.made.quest_places[3] = 0xFF;
        false
    }

    /// `+238F9`, after the level's screen the Oghma Infinium gave: DS:0FE5 FFh, DS:0FE6 & FBh, DS:0FDD 0.
    pub(crate) fn artifact_read(&mut self) {
        self.made.quest_places.resize(4, 0);
        self.made.quest_places[3] = 0xFF;
        let flags = self.saved.engine_byte(FLAGS);
        self.saved.set_engine_byte(FLAGS, flags & 0xFB);
        self.saved.set_engine_byte(ARTIFACT, 0);
    }

    /// `+1EAD8`: but for the artifact whose kind is 8Eh, 1F5h's text in a message box (`+1BCB4` with AX 0, DS:101C and
    /// DS:137E 0), the artifact's item made (`+1EB31`) and put in the first free place (`+177F5`, `items_sort`), then
    /// the errand's bytes cleared (DS:0FDD, 13h of them) but the artifacts found (DS:0FE7's word).
    fn artifact_found(&mut self, tick: &Tick) {
        let artifact = self.saved.engine_byte(ARTIFACT);
        if artifact == artifact_of_kind(0x8E) {
            return;
        }
        let text = self.quest_text(tick, 0x1F5);
        self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60));
        let (item, index) = artifact_item(&mut self.random, artifact);
        if index <= 0x0C {
            // DS:13CC 20: the makers' with a piece or kind asked (+20304, +2021B), or `+1D196`'s level 14h.
            self.scratch_level = 0x14;
        }
        // DS:13C8 (`rest_room`, shared) the kind's index, as `+1EB31` leaves it (`+1D188` set it meanwhile).
        self.resting.room = index;
        if let Some(slot) = self.player.record.items.iter().take(0x28).position(|i| i.flags & 0x40 == 0) {
            self.player.record.items[slot] = crate::Item::from_record(&item);
            self.items_sort();
        }
        for at in ARTIFACT..ARTIFACT + ERRAND {
            if !(FOUND..FOUND + 2).contains(&at) {
                self.saved.set_engine_byte(at, 0);
            }
        }
        self.made.quest_places = vec![0; 4];
    }

    /// `+1EA80`: 1F4h's text in a message box (`+1BCB4` with AX 0, DS:137E 0); "%adn" filled (`+2DA2A`), a dungeon
    /// of the artifact's province (DS:0FE5) named so (`+27B7A` with 1: DS:0FE4 its number) and marked on its map (with
    /// 4); 1F7h's text into the logbook (`+1E8D3`: `+1BCB4` with AX 2, `+27E3A`).
    fn artifact_map_found(&mut self, tick: &Tick) {
        let text = self.quest_text(tick, 0x1F4);
        self.boxed_message_over_view(tick, text, (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60));
        let name = self.codes_filled(tick, b"%adn", &crate::codes::Codes::default());
        let province = self.made.quest_places[3];
        let (number, _, _, _) = self.dungeon_named(province, &name);
        self.made.quest_places[2] = number as u8;
        self.dungeon_marked(province, number);
        let entry = self.quest_text(tick, 0x1F7);
        self.texts_made(&entry);
        self.logbook_add(&entry);
    }

    /// `+1E875`: DS:0FE6 | 8, DS:0AB2 FFh; the haggle over, the tavern's jobs. True while it waits.
    fn contact_ended(&mut self, tick: &Tick) -> bool {
        let flags = self.saved.engine_byte(FLAGS);
        self.saved.set_engine_byte(FLAGS, flags | 8);
        self.saved.set_engine_byte(NAMES, 0xFF);
        if let Some(t) = &mut self.tavern {
            t.haggle = None;
        }
        self.tavern_jobs(tick)
    }

    /// `+19D24`: with counters made (DS:65A2), DS:0FE6 | 1 and the price now (DS:65A3) his (DS:0FEE); else DS:0FE6 & FEh.
    fn contact_countered_kept(&mut self) {
        let Some(h) = self.tavern.as_ref().and_then(|t| t.haggle.clone()) else { return };
        let flags = self.saved.engine_byte(FLAGS);
        if h.round != 0 {
            self.saved.set_engine_byte(FLAGS, flags | 1);
            self.saved.set_engine_byte(PRICE, h.price as u8);
            self.saved.set_engine_byte(PRICE + 1, (h.price >> 8) as u8);
        } else {
            self.saved.set_engine_byte(FLAGS, flags & 0xFE);
        }
    }

    /// The contact's haggle left (`+19F86`: `negotbut.img` again; `+1E875`: DS:0FE6 | 8, DS:0AB2 FFh), then the
    /// tavern's jobs. True while it waits.
    fn contact_left(&mut self, tick: &Tick) -> bool {
        self.row_picture(0x1322);
        self.contact_ended(tick)
    }
}

/// `+1EC56`: the artifact whose item's kind (DS:78C3) is `kind`; 16 where none is.
pub(crate) fn artifact_of_kind(kind: u8) -> u8 {
    let kinds = rrc_runtime::original::program().bytes(KINDS, 16);
    kinds.iter().position(|&k| k == kind).unwrap_or(16) as u8
}

/// `+1EB31`: artifact `n`'s item (DS:13DA), by its kind (DS:78C3) & 7Fh (DS:13C8): to 83h a plain piece of armour of
/// DS:36DD's type (`+201C9` with the piece asked: `+202C6`'s roll of 3 for the material dropped for DS:101E's, 0 after
/// the start-up, so plate, quirk `carried_armour_plate`; the piece at level 20, `+20304`; built, `+20822`) and to 88h a
/// weapon of its type (`+201F2`, at level 20; `+20971`), each with DS:36ED's material at +10h; to 8Bh a magic item at
/// level 14h of DS:36DD's type, and
/// 8Ch of type 3 (`+1D188`), its material none and its flags' material bits cleared, a ring (10 to 12) with 20h and +4
/// DS:7870's; else a record of its own (flags 48h, +1 40h; the coffer, 0Dh: +1 FFFFh, +6 2710h). Then flags | 1, +12h
/// FFh, +11h DS:78B3's, its kind | 80h, a price of 100000 and, but the coffer's, a condition and its most of 25000.
/// With the kind's index (DS:13C8 as it leaves it).
fn artifact_item(random: &mut crate::random::Random, n: u8) -> (crate::making::Item, u8) {
    let program = rrc_runtime::original::program();
    let index = program.bytes(KINDS + u32::from(n), 1)[0] & 0x7F;
    let of = program.bytes(TYPES + u32::from(index), 1)[0];
    let kind = index | 0x80;
    let mut item = [0u8; crate::making::ITEM];
    if kind <= 0x88 {
        item = if kind <= 0x83 {
            let rolled = random.range(0, 3);
            let material = if rrc_runtime::keeps("carried_armour_plate") { 0 } else { rolled as u8 };
            crate::wake::armour_piece(material, of)
        } else {
            crate::creation::new_weapon(of)
        };
        item[0x10] = program.bytes(MATERIALS + u32::from(index), 1)[0];
    } else if kind <= 0x8C {
        let of = if kind == 0x8C { 3 } else { of };
        match crate::making::magic_item(random, 0x14, of) {
            Some(made) => item = made,
            None => crate::unported("an artifact's magic item none of its type made (ACD.EXE+1EBB0: +1D188)"),
        }
        item[0x0E] &= 0xCF;
        item[0x10] = 0xFF;
        if (0x0A..=0x0C).contains(&index) {
            item[0x0E] |= 0x20;
            item[4] = program.bytes(RINGS + u32::from(index - 0x0A), 1)[0];
        }
    } else {
        item[0x0E] |= 0x48;
        item[1..3].copy_from_slice(&0x40u16.to_le_bytes());
        if index == 0x0D {
            item[1..3].copy_from_slice(&0xFFFFu16.to_le_bytes());
            item[6..8].copy_from_slice(&0x2710u16.to_le_bytes());
        } else if index == 0x0F && !rrc_runtime::keeps("key_artifact_used_on_day_64") {
            // +23991 takes +1 for the day it was last used: 40h is day 64 (quirk `key_artifact_used_on_day_64`).
            item[1..3].copy_from_slice(&0xFFFFu16.to_le_bytes());
        }
    }
    item[0x0E] |= 1;
    item[0x12] = 0xFF;
    item[0x11] = program.bytes(ELEVENTHS + u32::from(index), 1)[0];
    item[0] = kind;
    item[0x0A..0x0E].copy_from_slice(&100_000u32.to_le_bytes());
    if index != 0x0D {
        item[6..8].copy_from_slice(&25_000u16.to_le_bytes());
        item[8..10].copy_from_slice(&25_000u16.to_le_bytes());
    }
    (item, index)
}
