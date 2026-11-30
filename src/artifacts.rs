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
/// DS:0AB2: what the codes' `%nt` names (0: the errand's tavern, DS:0FE0's).
const NAMES: usize = 0x0AB2;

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
