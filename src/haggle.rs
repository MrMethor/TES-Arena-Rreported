//! The haggle's counter offers (`+19960` from +19A29; roadmap phase 5; notes/systems.md, "The haggle"): NO to the
//! keeper's offer asks the player's (DS:65CA in the bar, the editor: 6 characters at DS:6599). The keeper takes it,
//! counters it (the template of situation 4 and its row: YES takes his price, NO asks again, CANCEL leaves), is
//! insulted (situation 2, a click, asked again) or gives up (situation 3, a click, none) as `+19A95` on works it out
//! from the haggle's terms set as it began (`Haggle::new`). A price taken opens the deal (`+19F1E`) at it. A price past
//! 65000 is haggled at half (DS:65A5 1): the offers typed halved, the texts' `%mm` doubled, the deal's price doubled but
//! where the keeper takes one weighed (`+19C22`, quirk `haggle_halved_price_paid_half`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::{Arena, unported};

/// "Enter counter offer :" (DS:65CA).
const ASK: u16 = 0x65CA;
/// The rows' pictures: DS:1322 `negotbut.img`, DS:132F `yesno.img`.
const NEGOTIATE: u16 = 0x1322;
const YESNO: u16 = 0x132F;
/// The player's block's byte DS:0FE6: bit 0 set as the keeper counters (`+19EB5`, `+19D24`).
const HAGGLED: usize = 0x0FE6;
/// The haggle's kinds (DS:65A1, the caller's DH): selling's.
const SELLING: u8 = 4;
/// The artifact's contact's price (DS:0FEE, a word of the player's block).
const PRICE: usize = 0x0FEE;

/// A haggle's terms and state: the kind (DS:65A1), the keeper's price now (DS:65A3), the rounds of counter offers
/// (DS:65A2), the least he takes (DS:65AD; selling, the most he gives), his patience (DS:65B1) and how he meets an
/// offer (DS:65B2), the offer (DS:65AF) and the last one he weighed (DS:65A6), the first offer (DS:65B4 and DS:65B6),
/// the margin (DS:13CA) and the player's mood (DS:65AA: the personality's percent), the editor typing an offer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Haggle {
    pub kind: u8,
    pub price: u16,
    pub round: u8,
    pub least: u16,
    pub patience: u8,
    pub insist: i16,
    pub offer: u16,
    pub offered: u16,
    pub first: u16,
    pub margin: u8,
    pub mood: u8,
    pub editor: Option<crate::editor::Running>,
    /// DS:65A5: the price was past 65000 and the haggle runs at half of it (`+1998E`).
    #[serde(default)]
    pub halved: bool,
}

/// Where a counter offer leaves the haggle.
pub enum Step {
    /// The editor runs (the caller's editor wait).
    Typing,
    /// The keeper's counter's row (the caller's row wait).
    Row,
    /// A price taken: the deal's text at `shown` (its `%mm`), the caller's deal paying `paid`.
    Taken { shown: u32, paid: u32 },
    /// None: back to the service's menu.
    Left,
    /// The artifact's contact's (kinds 5 and 6, whose texts run in pages): insulted (`+19F0F`), then asked again.
    Insulted,
    /// The artifact's contact's: he gives up (`+19BF8`).
    GaveUp,
    /// The artifact's contact's: his counter (`+19EB5`, DS:0FEE his price, DS:0FE6 | 1), its text and row.
    Countered,
}

/// The artifact's contact's haggle (its texts in pages, `src/artifacts.rs`).
fn contact(h: &Haggle) -> bool {
    matches!(h.kind, 5 | 6)
}

impl Haggle {
    /// `+19960` to `+19A18`: the price (its low word; past 65000 halved, DS:65A5 1, `+1998E`), the margins, the
    /// patience (8 less the margin over 52), the least the keeper takes (the price less its share, a 256th of the
    /// price times ((100h less the margin) / 2 + 19h + the mood / 2) / 2, a word; selling, or a share past 7FFFh,
    /// more by it), how he meets an offer ((the second margin less 80h) / 2).
    pub fn new(kind: u8, price: u32, margins: [u8; 2], mood: u8) -> Haggle {
        let (price, halved) = word(price);
        let patience = 8u8.wrapping_sub(margins[0] / 0x34);
        let mut share = (0x100 - u16::from(margins[0])) >> 1;
        share = share.wrapping_add(0x19).wrapping_add(u16::from(mood) >> 1) >> 1;
        let share = ((u32::from(share) * u32::from(price)) >> 8) as u16;
        let share = if (share as i16) < 0 || kind == SELLING { share } else { share.wrapping_neg() };
        Haggle {
            kind,
            price,
            least: share.wrapping_add(price),
            patience,
            insist: (i16::from(margins[1]) - 0x80) >> 1,
            margin: margins[0],
            mood,
            halved,
            ..Haggle::default()
        }
    }

    /// A price of the haggle's as its texts show it (`%mm`, `+19E89`, kept in DS:65B8): halved, doubled.
    pub fn shown(&self, price: u16) -> u32 {
        if self.halved { u32::from(price) << 1 } else { u32::from(price) }
    }

    /// `+19C81`, `+19C86`: the price `p` taken (DS:65A3) and the deal at it (`+19F1E`), which returns what its text's
    /// `%mm` showed (DS:65B8).
    fn taken(&mut self, p: u16) -> Step {
        self.price = p;
        let shown = self.shown(p);
        Step::Taken { shown, paid: shown }
    }

    /// `+19C22`: the price `p` weighed and taken (DS:65A3, DS:1391, DS:65B8) and the deal at it (`+19F1E`, its `%mm`
    /// doubled when halved), which returns it as weighed: a halved haggle's deal paid at half what it shows (quirk
    /// `haggle_halved_price_paid_half`; fixed, as shown).
    fn weighed(&mut self, p: u16) -> Step {
        self.price = p;
        let shown = self.shown(p);
        let paid =
            if self.halved && rrc_runtime::keeps("haggle_halved_price_paid_half") { u32::from(p) } else { shown };
        Step::Taken { shown, paid }
    }
}

/// `+19986` to `+19996`: a haggle's price as its word (DS:65A3) and whether it is halved (DS:65A5): past 65000 its
/// half (`+1998E`, `shr eax,1`), past 131071 that half's low word (quirk `haggle_price_past_word`; fixed, held at
/// FFFFh).
fn word(price: u32) -> (u16, bool) {
    if price <= 0xFDE8 {
        return (price as u16, false);
    }
    let half = price >> 1;
    if half > 0xFFFF && !rrc_runtime::keeps("haggle_price_past_word") {
        return (0xFFFF, true);
    }
    (half as u16, true)
}

/// What a haggle begun at `price` shows of it first (`+19EC1`'s `%mm`) and its first YES takes (`+19C89`, the deal's
/// `%mm`): its word, doubled when halved (the odd unit of a price past 65000 gone, as the halving's design has it).
pub fn opening(price: u32) -> u32 {
    let (word, halved) = word(price);
    if halved { u32::from(word) << 1 } else { u32::from(word) }
}

impl Arena {
    /// `+19A29`: another round (DS:65A2; not when asked again after a text refused, `+19A2D`), DS:6599's six bytes
    /// emptied, "Enter counter offer :" in the bar (`+16794`) and the editor (`+167C8` with DS:13D3 2: 6 characters).
    pub(crate) fn counter_asked(&mut self, tick: &Tick, h: &mut Haggle, again: bool) -> Step {
        if !again {
            h.round = h.round.wrapping_add(1);
        }
        self.bar_lines(tick, &Arena::ds_text(ASK));
        crate::editor::empty_key_queue(tick);
        let editor = self.bar_editor(vec![0; 7], 6, 1);
        h.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
        Step::Typing
    }

    /// One poll of the offer's editor; ended, the offer weighed.
    pub(crate) fn counter_poll(
        &mut self,
        tick: &Tick,
        h: &mut Haggle,
        file: &str,
        names: (&[u8], &[u8]),
    ) -> Option<Step> {
        let mut running = h.editor.take()?;
        let edited = self.edit_poll(tick, &mut running);
        let text = running.editor.text().to_vec();
        if !matches!(edited, crate::editor::Polled::Ended(_)) {
            h.editor = Some(running);
            return None;
        }
        Some(self.counter_typed(tick, h, &text, file, names))
    }

    /// The offer typed (`+19A50`; the editor's end, the bar back): none, the haggle left (`+19D02`); not all digits,
    /// asked again (`+1619C`); its number (`+052F2`, a dword) kept as its low word (DS:65AF; quirk
    /// `haggle_offer_low_word`; fixed, at most FFFFh), the first round's also DS:65B4 and DS:65B6. Then the keeper's
    /// answer: buying, the offer at or past his price taken (`+19C81`), below his least an insult; else its share of
    /// the way from the least to his price, by 256, less the margin's and more the mood's lead over 80h: none or less,
    /// his counter; 100h and on, taken; else a roll of 256 (`+16EE7`) at most it takes it. Selling, an ask at or below
    /// his price taken, past the first ask or his most an insult; else always his counter (`+19B30` tests the chance
    /// it weighs with `and ax,ax; jae`, which always jumps: changes nothing, as that chance, the margin's and the
    /// mood's leads over 80h less a share, is never above 0: the margins stay below 80h and the mood is 100 at most).
    fn counter_typed(&mut self, tick: &Tick, h: &mut Haggle, text: &[u8], file: &str, names: (&[u8], &[u8])) -> Step {
        self.bar_back_let_go(tick);
        if text.is_empty() {
            return Step::Left;
        }
        if !text.iter().all(u8::is_ascii_digit) {
            return self.counter_asked(tick, h, true);
        }
        let number = text.iter().fold(0u32, |n, &d| n.wrapping_mul(10).wrapping_add(u32::from(d - b'0')));
        // +19A6A: the number put at DS:1044.
        self.texts_first = number as u8;
        // +19A75: halved, the number too (`shr eax,1`).
        let number = if h.halved { number >> 1 } else { number };
        let offer = if rrc_runtime::keeps("haggle_offer_low_word") { number as u16 } else { number.min(0xFFFF) as u16 };
        h.offer = offer;
        if h.round <= 1 {
            h.first = offer;
        }
        if h.kind == SELLING {
            if offer <= h.price {
                return h.weighed(offer);
            }
            if offer > h.first || offer > h.least {
                return self.counter_refused(tick, h, file, names);
            }
            h.offered = offer;
            return self.keeper_counters(tick, h, file, names);
        }
        h.offered = offer;
        if offer >= h.price {
            return h.taken(offer);
        }
        if offer < h.least {
            return self.counter_refused(tick, h, file, names);
        }
        // +19B00: (the offer less the least) × 256, sign-extended, over the price less the least; less the margin's
        // lead over 80h, more the mood's.
        let above = i32::from(offer.wrapping_sub(h.least) as i16) << 8;
        let span = u32::from(h.price.wrapping_sub(h.least));
        let quotient = (above as u32) / span.max(1);
        if quotient > 0xFFFF {
            unported("a haggle's share past a word: the original's division overflows (ACD.EXE+19B14)");
        }
        let lead = |v: u8| u16::from(v).wrapping_sub(0x80);
        let chance = (quotient as u16).wrapping_sub(lead(h.margin)).wrapping_add(lead(h.mood));
        if (chance as i16) <= 0 {
            return self.keeper_counters(tick, h, file, names);
        }
        if chance >= 0x100 || self.random.below(0x100) <= chance {
            return h.weighed(h.offered);
        }
        self.keeper_counters(tick, h, file, names)
    }

    /// `+19BEC`: the patience less one; gone, he gives up (`+19F16`: situation 3, a click; none); else insulted
    /// (`+19F0F`: situation 2, a click) and asked again.
    fn counter_refused(&mut self, tick: &Tick, h: &mut Haggle, file: &str, names: (&[u8], &[u8])) -> Step {
        h.patience = h.patience.wrapping_sub(1);
        if contact(h) {
            return if h.patience == 0 { Step::GaveUp } else { Step::Insulted };
        }
        if h.patience == 0 {
            self.haggle_message(tick, h, 3, file, names);
            return Step::Left;
        }
        self.haggle_message(tick, h, 2, file, names);
        self.counter_asked(tick, h, false)
    }

    /// `+19B6F`: the keeper's counter: the price and the offer's mean (17 bits: `rcr`), half of it times his way
    /// (signed) over 128. Selling, the mean less one past the ask takes it (never: the ask is past his price); the mean
    /// (the mean less one when that is the ask), at most the first ask. Buying, the mean past his least, else the
    /// mean and the product, at or below the offer takes the mean; else the mean, at least the first offer. That is
    /// his price (DS:65A3), his patience less one (gone, he gives up), DS:0FE6 | 1 and his counter (`+19EB5`:
    /// situation 4 and its row).
    fn keeper_counters(&mut self, tick: &Tick, h: &mut Haggle, file: &str, names: (&[u8], &[u8])) -> Step {
        let mean = ((u32::from(h.price) + u32::from(h.offer)) >> 1) as u16;
        let product = i32::from((mean >> 1) as i16) * i32::from(h.insist);
        let product = ((product as u32) >> 7) as u16;
        let price = if h.kind == SELLING {
            let less = mean.wrapping_sub(1);
            if less > h.offer {
                return h.weighed(less);
            }
            let p = if less == h.offer { less } else { mean };
            p.min(h.first)
        } else {
            let weighed = if mean > h.least { mean } else { product.wrapping_add(mean) };
            if weighed <= h.offer {
                return h.weighed(mean);
            }
            mean.max(h.first)
        };
        h.price = price;
        h.patience = h.patience.wrapping_sub(1);
        if contact(h) {
            if h.patience == 0 {
                return Step::GaveUp;
            }
            // +19BDA: DS:0FEE his price; +19EB5: DS:0FE6 | 1.
            self.saved.set_engine_byte(PRICE, price as u8);
            self.saved.set_engine_byte(PRICE + 1, (price >> 8) as u8);
            let flags = self.saved.engine_byte(HAGGLED) | 1;
            self.saved.set_engine_byte(HAGGLED, flags);
            return Step::Countered;
        }
        if h.patience == 0 {
            self.haggle_message(tick, h, 3, file, names);
            return Step::Left;
        }
        // +19EB5: DS:0FE6 | 1 at every counter, the artifact contact's bit (quirk `store_counter_marks_contact`; fixed,
        // the contact's haggle's alone).
        if rrc_runtime::keeps("store_counter_marks_contact") {
            let flags = self.saved.engine_byte(HAGGLED) | 1;
            self.saved.set_engine_byte(HAGGLED, flags);
        }
        // +19ECC with situation 4: `yesno.img` over the row at a price of 1, the text, the row.
        if h.price == 1 {
            self.row_picture(YESNO);
        }
        let draw = self.random.range(0, 3);
        let text = crate::store::offer_text(file, 4, h.margin, draw, names, h.shown(h.price));
        self.bar_lines(tick, &text);
        self.row_opened(tick);
        Step::Row
    }

    /// The counter's row answered (`+167C8`'s end, the bar back; at a price of 1, NO is CANCEL): YES takes his price
    /// (`+19C86`), CANCEL leaves (`+19BFB`), NO asks again (`+19A29`).
    pub(crate) fn counter_answered(&mut self, tick: &Tick, h: &mut Haggle, button: u16) -> Step {
        self.bar_back_let_go(tick);
        let button = if h.price == 1 && button == 1 { 2 } else { button };
        match button {
            0 => {
                let price = h.price;
                h.taken(price)
            }
            2 => Step::Left,
            _ => self.counter_asked(tick, h, false),
        }
    }

    /// `+19F6E`: the text of `situation` (`offer_text`, a draw of 3) in the bar (`+16794`), a click (`+167C8` with
    /// DS:13D3 0), `negotbut.img` again (`+164CE`).
    fn haggle_message(&mut self, tick: &Tick, h: &Haggle, situation: u8, file: &str, names: (&[u8], &[u8])) {
        let draw = self.random.range(0, 3);
        let text = crate::store::offer_text(file, situation, h.margin, draw, names, h.shown(h.price));
        self.bar_lines(tick, &text);
        self.bar_clicked(tick);
        self.row_picture(NEGOTIATE);
    }
}
