//! The mages' guild (roadmap phase 5; notes/systems.md, "The mages' guild"): its keeper clicked runs `guild_menu`
//! (+1C07E). Its set-up (`+1C679`): the guild's picture and name (the presentation's), the main quest's piece check
//! (`+1F2A1`), the jobs (`+1A85E`), DS:13C9 by the holiday, the stock's memory cleared (`+1C926`) and its file read
//! when made less than a day before (`+1C6E4`), else drawn (`+1C7CF`, from DS:0A4C + 1000 as the seed). Its menu
//! (MENU OPTIONS, DS:6EAE): a caster's "BDSLE" (Buy, Detect Magic, Spellmaker, SteaL, Exit: DS:713B's handlers),
//! the others' "BDSE" (Buy, Detect Magic, Steal, Exit: DS:7143's).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;

/// `+15C2E`'s look for a message box: DS:102C's font, DS:1036's tiles (marble), colour 60h.
const MESSAGE_LOOK: (u32, crate::interface::Tiles, u8) = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
use crate::{Arena, unported};

/// MENU OPTIONS (DS:6EAE); a caster's letters (DS:6EBF, "BDSLE") and options (DS:6EC5), the others' (DS:6F27,
/// "BDSE"; DS:6F1D).
const MENU_TITLE: u16 = 0x6EAE;
const CASTER_LETTERS: u16 = 0x6EBF;
const CASTER_OPTIONS: u16 = 0x6EC5;
const LETTERS: u16 = 0x6F27;
const OPTIONS: u16 = 0x6F1D;
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The building's kind (DS:869B) a mages' guild is.
pub const GUILD: u8 = 7;
/// PICK ITEM (DS:6FCD): with magic items, a caster's "PMS" (DS:6FDB, DS:6FDF) and the others' "PM" (DS:7113,
/// DS:7116); without, a caster's "PS" (DS:7011, DS:7014). Its choice indexes DS:7149's handlers: the potions
/// (+1C939), the magic items (+1CC67), the spells (+1CB2A).
const PICK_TITLE: u16 = 0x6FCD;
const PICK: [(u16, u16); 3] = [(0x6FDB, 0x6FDF), (0x7113, 0x7116), (0x7011, 0x7014)];
/// The potions: their prices (DS:2A20, a word each) and their list's spec (`+17074` kind 0Bh, DS:5006).
const POTION_PRICES: u32 = 0x3BA00 + 0x2A20;
const POTION_AMOUNTS: u32 = 0x3BA00 + 0x2A11;
const POTIONS: u16 = 0x0F;
/// The potions' names (DS:28CD's texts) and prices (DS:2A20, a word each), their rows' format (DS:706E: the price at
/// x 200, then the name), and the list's picture (`+17074` kind 0Bh: DS:4FB1, `newpop.img`).
const POTION_NAMES: u32 = 0x3BA00 + 0x28CD;
const POTION_ROW: u32 = 0x3BA00 + 0x706E;
const NEWPOP: u32 = 0x3BA00 + 0x4FB1;
/// `+17074` kind 7's picture (the magic items'): `popup7.img`.
const POPUP7: u32 = 0x3BA00 + 0x4F8F;
const LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
/// The magic items' list's spec (`+17074` kind 7, DS:50B0).
const ITEM_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x50B0 };

/// Where the guild's screens wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// MENU OPTIONS (`choice_wait`).
    #[default]
    Menu,
    /// PICK ITEM (`choice_wait`).
    Pick,
    /// Steal's PICK ITEM (`choice_wait`).
    StealPick,
    /// The potions' list (`list_wait`).
    Potions,
    /// The magic items' list (`list_wait`).
    Items,
    /// The spells' list (`list_wait`) and a spell's page (`spell_page_wait`).
    Spells,
    SpellPage,
    /// The Spellmaker's screen (`click`: `wait_for_click`), and its name's editor (the editor's waits).
    Spellmaker,
    SpellmakerName,
    /// The Spellmaker's effects' lists (`list_wait`): the effects, their kinds, the attributes; and an effect's panel
    /// (`click`).
    EffectList,
    EffectKind,
    EffectAttribute,
    EffectPanel,
    /// Its other lists (`list_wait`): the target, the element, the effects to modify or delete; its boxes
    /// (`choice_wait`): Edit Effects, New's question.
    TargetList,
    ElementList,
    EffectsChosen,
    EditEffects,
    SpellmakerNew,
    /// Detect Magic: the inventory's list (`list_wait`) and its price's row (`row_wait`).
    Identify,
    IdentifyRow,
    /// How many (the editor's waits).
    Count,
    /// The keeper's offer, its row (`row_wait`).
    Offer,
    /// The deal, its row (`row_wait`).
    Deal,
    /// The haggle's counter offer typed (the editor's waits).
    Counter,
    /// The keeper's counter, its row (`row_wait`).
    CounterRow,
}

/// The guild while its screens run: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Guild {
    pub wait: Wait,
    /// The player's class has 20h (a caster): the menu's longer list.
    pub caster: bool,
    /// DS:13C9: on the guild's holiday (`+1638A`).
    pub holiday: bool,
    /// The stock's file (DS:6FBE), its level (DS:13CC) and the haggle's margins (DS:13CA, DS:13CB), and its magic
    /// items (DS:9030's segment, 11 bytes a record; DS:12BE their count).
    pub file: String,
    pub level: u8,
    pub margins: [u8; 2],
    pub items: Vec<[u8; 11]>,
    /// PICK ITEM's options (DS:7011's, DS:7113's or DS:6FDB's).
    #[serde(default)]
    pub pick: usize,
    /// The list box's own rows and thumb, and `button_flags` as `+17074` found it (as the store's).
    #[serde(default)]
    pub list: crate::listbox::ListBox,
    #[serde(default)]
    pub button_flags: u8,
    /// The count typed (DS:7138) and the price asked (DS:1391).
    #[serde(default)]
    pub count: u16,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub editor: Option<crate::editor::Running>,
    /// The haggle is a magic item's (else the potions').
    #[serde(default)]
    pub item: bool,
    /// The haggle under way (`crate::haggle`).
    #[serde(default)]
    pub haggle: Option<crate::haggle::Haggle>,
    /// The spells' list (DS:7088: their numbers, by price), the one chosen (DS:7108) and on the holiday its own cost
    /// (DS:717D), which its record holds again as the page closes.
    #[serde(default)]
    pub spells: Vec<u8>,
    #[serde(default)]
    pub spell: u8,
    #[serde(default)]
    pub spell_cost: u16,
    /// The page's copy of the spell's record (DS:57E6), its name (DS:581A) the haggle's; the haggle is the spell's.
    #[serde(default)]
    pub page: Vec<u8>,
    #[serde(default)]
    pub spell_bought: bool,
    /// The Spellmaker while it runs.
    #[serde(default)]
    pub spellmaker: Option<crate::spellmaker::Spellmaker>,
}

/// The potions' list's rows' height: the interface's font's (DS:102E).
fn list_row() -> u8 {
    crate::interface::Font::named(crate::interface::TEENY_FONT).byte(0)
}

/// The stock's file's name (`+1C779`, `+1C6E4`): `number`'s digits with ".NN" (the game's), the first two made "gl"
/// (as the equipment store's are "eq").
fn stock_file(number: u32, game: u8) -> String {
    let digits = number.to_string();
    let rest = &format!("{digits}.{game:02}")[2.min(digits.len() + 3)..];
    format!("gl{rest}")
}

impl Guild {
    fn menu_box(&self) -> ChoiceBox {
        let (letters, options) = if self.caster { (CASTER_LETTERS, CASTER_OPTIONS) } else { (LETTERS, OPTIONS) };
        ChoiceBox::in_program(MENU_TITLE, letters, options, CLIP, crate::interface::MARBLE)
    }
}

/// `+1C7FC`: up to `level` magic items, each of a kind drawn of three (`+06EEA`) by its maker (`+1CEA6`, `+1CF57`:
/// none under level 7, `+1CFF0`; `making::magic_record`), refused when its key is already drawn (`+1C87B`, quirk
/// guild_stock_keys_summed: the key a sum of its codes); a refused one tried again, at most 200 refusals (DS:717F);
/// then sorted by price, the cheapest first (`+1D1D3`).
fn magic_stock(random: &mut crate::random::Random, level: u8) -> Vec<[u8; 11]> {
    let summed = rrc_runtime::keeps("guild_stock_keys_summed");
    let (mut items, mut keys): (Vec<[u8; 11]>, Vec<u16>) = (Vec::new(), Vec::new());
    let (mut left, mut refused) = (u16::from(level), 0u8);
    while left > 0 {
        let made = crate::making::magic_record(random, level, 0xFF).filter(|m| {
            let b = m.bytes();
            if summed {
                // DS:12C9 starts each item at 0 (+1C845; the first after the last stock's, 0 too).
                let key = m.key();
                let known = keys.contains(&key);
                if !known && keys.len() < 100 {
                    keys.push(key);
                }
                !known
            } else {
                !items.iter().any(|i| i[..5] == b[..5])
            }
        });
        match made {
            Some(m) => {
                items.push(m.bytes());
                left -= 1;
            }
            None => {
                refused += 1;
                if refused >= 200 {
                    break;
                }
            }
        }
    }
    // +1D1D3: each place taking the cheapest after it in turn (its +5 dword).
    let n = items.len();
    let price = |r: &[u8; 11]| u32::from_le_bytes([r[5], r[6], r[7], r[8]]);
    for i in 0..n.saturating_sub(1) {
        for j in i + 1..n {
            if price(&items[j]) < price(&items[i]) {
                items.swap(i, j);
            }
        }
    }
    items
}

impl Wait {
    fn sync(self, editor: Option<&crate::editor::Running>) -> &'static str {
        match self {
            Wait::Menu | Wait::Pick | Wait::StealPick => "choice_wait",
            Wait::Potions | Wait::Items | Wait::Identify | Wait::Spells => "list_wait",
            Wait::SpellPage => "spell_page_wait",
            Wait::Spellmaker | Wait::EffectPanel => "click",
            Wait::EffectList
            | Wait::EffectKind
            | Wait::EffectAttribute
            | Wait::TargetList
            | Wait::ElementList
            | Wait::EffectsChosen => "list_wait",
            Wait::EditEffects | Wait::SpellmakerNew => "choice_wait",
            Wait::Count | Wait::Counter | Wait::SpellmakerName => editor.map_or("key", |r| r.wait.sync()),
            Wait::Offer | Wait::Deal | Wait::IdentifyRow | Wait::CounterRow => "row_wait",
        }
    }
}

impl Guild {
    fn pick_box(&self) -> ChoiceBox {
        let (letters, options) = PICK[self.pick];
        ChoiceBox::in_program(PICK_TITLE, letters, options, CLIP, crate::interface::MARBLE)
    }
}

impl Arena {
    /// `guild_menu` (+1C07E): with enemies active (DS:0FFB) or DS:680F, nothing; else DS:137F 7, the screen kept
    /// (`+16DD6`), the set-up (`+1C679`), then MENU OPTIONS. True when it waits.
    pub(crate) fn guild_menu(&mut self, tick: &Tick) -> bool {
        if self.counts.enemies != 0 || self.crime.timer != 0 {
            // +1C129: +1C131 with no stock read this time: the stock in memory written to its file (`+1C16D`), the
            // screen kept last put back and `+05C86` with DS:12CC as an earlier menu left it.
            unported("the mages' guild closed at once with enemies about: its stock's file (ACD.EXE+1C131)");
            self.town.service = crate::places::NO_SERVICE;
            self.screen_back();
            return false;
        }
        self.town.service = GUILD;
        self.guild = Some(Guild { caster: self.player.record.class & 0x20 != 0, ..Guild::default() });
        self.screen_kept();
        // +1C679: the screen (menuscrn.img) and the guild's name (DS:6F11, "Mages Guild") over it.
        let name = crate::to_nul(rrc_runtime::original::program().bytes(0x3BA00 + 0x6F11, 0x20)).to_vec();
        self.service_screen(name);
        // +1C689: the main quest's piece (`+1F2A1`), whose favour's box may wait.
        if self.quest_at_set_up(tick, crate::quest::After::GuildSetUp) {
            return true;
        }
        self.guild_set_up_rest(tick)
    }

    /// The guild's set-up from `+1C68C` on, then MENU OPTIONS. True when it waits.
    pub(crate) fn guild_set_up_rest(&mut self, tick: &Tick) -> bool {
        self.guild_set_up(tick);
        self.guild_menu_again(tick)
    }

    /// `+1C68C`, after the guild's picture and name (`+164A0`, `+1653F`: the presentation's) and the main quest's
    /// piece (`+1F2A1`): the jobs (`+1A85E`) as at a temple; DS:13C9 the holiday's (`+1638A`); the stock (`+1C926`,
    /// `+1C6E4`, `+1C7CF`), its draws from a seed of its own, the game's kept.
    fn guild_set_up(&mut self, tick: &Tick) {
        self.jobs_at_set_up(tick);
        let holiday = crate::places::holiday(self.clock.minutes).is_some_and(|h| {
            rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h), 1)[0] == GUILD
        });
        // +1C6E4: the file named by +1C779 (quirk guild_stock_file_x_plus_z: moved_position's x plus its z, not
        // the door's place) read back if made less than a day (5A0h minutes) before: its count and records
        // (`+1C742`); else drawn.
        let number = if rrc_runtime::keeps("guild_stock_file_x_plus_z") {
            u32::from(self.moved.x.wrapping_add(self.moved.z as u16))
        } else {
            u32::from(self.town.door)
        };
        let file = stock_file(number, self.games.number);
        let saved = rrc_runtime::original::saved(&file).ok().filter(|f| f.len() >= 4);
        let fresh = saved.filter(|f| {
            let stamp = u32::from_le_bytes([f[0], f[1], f[2], f[3]]);
            self.clock.minutes.wrapping_sub(stamp) < 0x5A0
        });
        // +1C894's +1C7C1, its items' names made: DS:1044 cleared.
        self.texts_first = 0;
        let mut guild = self.guild.take().unwrap_or_default();
        guild.holiday = holiday;
        guild.file = file;
        // +1C6AE: the seed DS:0A4C's dword (the location's id, visibility and latitude) + 1000, 0 as 1; the game's
        // kept (+1C6C3).
        let l = &self.location;
        let seed = (u32::from(l.id) | u32::from(l.visibility) << 8 | u32::from(l.latitude) << 16).wrapping_add(1000);
        let seed = if seed == 0 { 1 } else { seed };
        match fresh {
            Some(f) => {
                let count = usize::from(f.get(4).copied().unwrap_or(0));
                guild.items = f[5.min(f.len())..]
                    .chunks_exact(11)
                    .take(count)
                    .map(|r| r.try_into().expect("an 11-byte record"))
                    .collect();
                // +1C6AC: the level and the margins not drawn (quirk guild_stock_terms_left: DS:13CC as its last
                // writer left it, `scratch_level`; DS:13CA and DS:13CB, the haggle's margins, as the last set-up or
                // haggle left them); fixed, drawn from the seed as a stock made anew draws them.
                if rrc_runtime::keeps("guild_stock_terms_left") {
                    guild.level = self.scratch_level;
                    guild.margins = self.haggle_margins;
                } else {
                    let kept = self.random.seed;
                    self.random.seed = seed;
                    guild.level = crate::store::stock_level(&mut self.random, self.location.kind);
                    self.scratch_level = guild.level;
                    guild.margins = crate::store::stock_margins(&mut self.random, GUILD, guild.level);
                    self.haggle_margins = guild.margins;
                    self.random.seed = kept;
                }
            }
            None => {
                let kept = self.random.seed;
                self.random.seed = seed;
                guild.level = crate::store::stock_level(&mut self.random, self.location.kind);
                // +16434: DS:13CC the level (each magic item `+1D196` writes it again, the same).
                self.scratch_level = guild.level;
                guild.margins = crate::store::stock_margins(&mut self.random, GUILD, guild.level);
                self.haggle_margins = guild.margins;
                // +1C7CF: DS:102E's font and DS:1034's tiles made current (+1C7DC); DS:13C8 FFh; from a level of 3 the
                // magic items (up to the level, by DS:704A's makers).
                self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
                self.resting.room = 0xFF;
                if guild.level >= 3 {
                    guild.items = magic_stock(&mut self.random, guild.level);
                    if guild.items.len() >= 2 {
                        // +1D1DA on: DS:12BC the sort's counter, 0 at each pass's end (`loot_kind`).
                        self.loot_kind = 0;
                    }
                }
                self.random.seed = kept;
            }
        }
        self.guild = Some(guild);
    }

    /// `+1C0AD`: the mouse updated (`+08FC4`), the pointer and the screen (`+077EC`, `+09466`, `+0541E`), MENU
    /// OPTIONS (`+11B4E`). True when it waits.
    pub(crate) fn guild_menu_again(&mut self, tick: &Tick) -> bool {
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        let Some(b) = self.guild.as_ref().map(Guild::menu_box) else { return false };
        if !self.open_choice(tick, &b) {
            self.guild_closed();
            return false;
        }
        if let Some(g) = &mut self.guild {
            g.wait = Wait::Menu;
        }
        !self.guild_poll(tick, true)
    }

    /// The sync point of the guild's wait.
    pub(crate) fn guild_waits_at(&self) -> &'static str {
        self.paged_or(self.guild.as_ref().map_or("choice_wait", |g| {
            let haggle = g.haggle.as_ref().and_then(|h| h.editor.as_ref());
            g.wait.sync(if g.wait == Wait::Counter { haggle } else { g.editor.as_ref() })
        }))
    }

    /// A tick at the guild's wait. True when it closed.
    pub(crate) fn guild_tick(&mut self, tick: &Tick) -> bool {
        if self.guild.is_none() {
            unported("a wait in a mages' guild's screen the port didn't open (a transplant into it)");
            return false;
        }
        self.guild_poll(tick, false)
    }

    /// The guild's waits from their wait on (as the temple's). True when the guild closed.
    pub(crate) fn guild_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut sync = self.guild_waits_at();
        loop {
            let Some(g) = self.guild.as_ref() else { return true };
            let wait = g.wait;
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
                    // The pages done: the guild's own wait, its polls counted anew.
                    return self.guild_poll(tick, true);
                }
                continue;
            }
            match wait {
                Wait::Menu => {
                    let b = g.menu_box();
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !self.guild_chosen(tick, choice);
                    }
                }
                Wait::Pick => {
                    let b = g.pick_box();
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !self.guild_picked(tick, choice);
                    }
                }
                Wait::StealPick => {
                    let b = g.pick_box();
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !self.guild_steal_picked(tick, choice);
                    }
                }
                Wait::Potions => {
                    if let Some(row) = self.guild_list_poll(tick, LIST) {
                        return !self.potion_chosen(tick, row);
                    }
                }
                Wait::Items => {
                    if let Some(row) = self.guild_list_poll(tick, ITEM_LIST) {
                        return !self.magic_item_chosen(tick, row);
                    }
                }
                Wait::Spells => {
                    if let Some(row) = self.guild_list_poll(tick, LIST) {
                        return !self.spell_chosen(tick, row);
                    }
                }
                Wait::SpellPage => {
                    if let Some(button) = self.spell_page_poll(tick) {
                        return !self.spell_page_answered(tick, button);
                    }
                }
                Wait::Spellmaker => {
                    // wait_for_click's poll: the pointer drawn at the mouse (+077EC), the buffer copied.
                    let clicked = self.poll_click(tick);
                    let (x, y) = (self.mouse.x, self.mouse.y);
                    match self.drawn.last_mut() {
                        Some(crate::drawn::Drawn::Poll(px, py)) => (*px, *py) = (x, y),
                        _ => self.drawn.push(crate::drawn::Drawn::Poll(x, y)),
                    }
                    if let Some(at) = clicked
                        && let Some(running) = self.spellmaker_clicked(tick, at)
                    {
                        return !running;
                    }
                }
                Wait::Identify => {
                    if let Some(row) = self.guild_list_poll(tick, LIST) {
                        return !self.identify_chosen(tick, row);
                    }
                }
                Wait::IdentifyRow => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.identify_answered(tick, button);
                    }
                }
                Wait::Count => {
                    let Some(mut running) = self.guild.as_mut().and_then(|g| g.editor.take()) else { return true };
                    let edited = self.edit_poll(tick, &mut running);
                    let new_sync = running.wait.sync();
                    let text = running.editor.text().to_vec();
                    if let Some(g) = &mut self.guild {
                        g.editor = Some(running);
                    }
                    if let crate::editor::Polled::Ended(_) = edited {
                        if let Some(g) = &mut self.guild {
                            g.editor = None;
                        }
                        return !self.potions_counted(tick, &text);
                    }
                    if new_sync != sync {
                        sync = new_sync;
                        polled = 0;
                        passed = 0;
                    }
                }
                Wait::EditEffects | Wait::SpellmakerNew => {
                    let Some(b) = self.spellmaker_choice() else { return true };
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !if wait == Wait::EditEffects {
                            self.edit_effects_answered(tick, choice)
                        } else {
                            self.spellmaker_new_answered(tick, choice)
                        };
                    }
                }
                Wait::EffectList
                | Wait::EffectKind
                | Wait::EffectAttribute
                | Wait::TargetList
                | Wait::ElementList
                | Wait::EffectsChosen => {
                    if let Some(row) = self.spellmaker_list_poll(tick) {
                        return !self.effect_listed(tick, wait, row);
                    }
                }
                Wait::EffectPanel => {
                    if let Some(at) = self.panel_round(tick)
                        && let Some(running) = self.panel_clicked(tick, at)
                    {
                        return !running;
                    }
                }
                Wait::SpellmakerName => {
                    let Some(mut running) = self.guild.as_mut().and_then(|g| g.editor.take()) else { return true };
                    let edited = self.edit_poll(tick, &mut running);
                    let new_sync = running.wait.sync();
                    if let crate::editor::Polled::Ended(_) = edited {
                        return !self.spellmaker_named(tick, &running.editor.buffer);
                    }
                    if let Some(g) = &mut self.guild {
                        g.editor = Some(running);
                    }
                    if new_sync != sync {
                        sync = new_sync;
                        polled = 0;
                        passed = 0;
                    }
                }
                Wait::Offer => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.guild_offer_answered(tick, button);
                    }
                }
                Wait::Counter => {
                    let Some(mut h) = self.guild.as_mut().and_then(|g| g.haggle.take()) else { return true };
                    let (keeper, item) = self.guild_haggle_names();
                    let step = self.counter_poll(tick, &mut h, "MUGUILD.DAT", (&keeper, &item));
                    let new_sync = h.editor.as_ref().map_or(sync, |r| r.wait.sync());
                    match step {
                        None => {
                            if let Some(g) = &mut self.guild {
                                g.haggle = Some(h);
                            }
                            if new_sync != sync {
                                sync = new_sync;
                                polled = 0;
                                passed = 0;
                            }
                        }
                        Some(step) => return !self.guild_haggled(tick, h, step),
                    }
                }
                Wait::CounterRow => {
                    if let Some(button) = self.row_poll(tick) {
                        let Some(mut h) = self.guild.as_mut().and_then(|g| g.haggle.take()) else { return true };
                        let step = self.counter_answered(tick, &mut h, button);
                        return !self.guild_haggled(tick, h, step);
                    }
                }
                Wait::Deal => {
                    if let Some(button) = self.row_poll(tick) {
                        let (item, spell) = self.guild.as_ref().map_or((false, false), |g| (g.item, g.spell_bought));
                        return !if item {
                            self.magic_item_deal_answered(tick, button)
                        } else if spell {
                            self.spell_deal_answered(tick, button)
                        } else {
                            self.potion_deal_answered(tick, button)
                        };
                    }
                }
            }
        }
    }

    /// The guild's wait set and polled from there in this pass. True while it runs.
    pub(crate) fn guild_waits(&mut self, tick: &Tick, wait: Wait) -> bool {
        if let Some(g) = &mut self.guild {
            g.wait = wait;
        }
        !self.guild_poll(tick, true)
    }

    /// Buy (`+1C3CC`): the bar kept (`+178CC`) and the gold shown in it (`+16D9C`, `gold_shown`); PICK ITEM
    /// (`+11B4E`) by the stock and the class, but for one not a caster in a guild with no magic items, the potions
    /// at once (`+1C400`: DS:7149's first). True while it runs.
    fn guild_buy(&mut self, tick: &Tick) -> bool {
        self.gold_shown();
        let Some(g) = &mut self.guild else { return false };
        g.pick = match (g.items.is_empty(), g.caster) {
            (false, true) => 0,
            (false, false) => 1,
            (true, true) => 2,
            (true, false) => return self.guild_potions(tick),
        };
        let b = g.pick_box();
        if !self.open_choice(tick, &b) {
            return self.guild_menu_again(tick);
        }
        self.guild_waits(tick, Wait::Pick)
    }

    /// PICK ITEM answered (`+1C40F`): none, the bar back (`+17900`); else DS:7149's handler by the index: the potions,
    /// the magic items (quirk guild_spells_open_magic_items: a caster's Spells where there are none), the spells.
    /// Then the menu again (`+1C420`). True while it runs.
    fn guild_picked(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let Some(i) = choice else {
            self.bar_back_let_go(tick);
            return self.guild_menu_again(tick);
        };
        let pick = self.guild.as_ref().map_or(0, |g| g.pick);
        match picked_handler(pick, i) {
            0 => self.guild_potions(tick),
            1 => self.guild_magic_items(tick),
            _ => self.guild_spells(tick),
        }
    }

    /// The spells (`+1CB2A`): the bar back (`+17900`), then their list. True while it runs.
    fn guild_spells(&mut self, tick: &Tick) -> bool {
        self.bar_back_let_go(tick);
        self.guild_spells_listed(tick)
    }

    /// `+1CB2D` on (again after a page's Choose Another): the bar kept and the gold shown (`+178CC`, `+16D9C`); then
    /// `+1C1BE`: of the general spells the first 47 (the number's low byte to 2Eh) with a name (+34h) whose price,
    /// their cost doubled (a word), is at most the guild's level x 250 (DS:7138), into DS:7088 (DS:713A of them; quirk
    /// guild_spell_bought_again: the player's own too); ordered by that price (`+1C347`); their rows (`+1C292`: each
    /// DS:706E with its price, on the holiday its factor, `+163AB` with 2, and its name) in `+17074`'s list (kind
    /// 0Bh). None: no list, the bar back and the menu (`+1CC5A`). True while it runs.
    fn guild_spells_listed(&mut self, tick: &Tick) -> bool {
        self.gold_shown();
        let level = self.guild.as_ref().map_or(0, |g| g.level);
        let most = u16::from(level).wrapping_mul(0xFA);
        let count = usize::from(self.player.record.spells).min(self.spells.known.len());
        let known = self.spells.known[..count].to_vec();
        let price = |spells: &crate::spells::Spells, n: u8| spells.cost(n).wrapping_shl(1);
        let mut list: Vec<u8> = (0..=0x2Eu8)
            .filter(|&n| {
                self.spells.record(n).get(SPELL_NAME).is_some_and(|&b| b != 0)
                    && price(&self.spells, n) <= most
                    && (rrc_runtime::keeps("guild_spell_bought_again") || !known.contains(&n))
            })
            .collect();
        spells_sorted(&mut list, |n| price(&self.spells, n));
        if list.len() >= 2 {
            // +1C355 on: DS:12BC the sort's counter, 0 at each pass's end (`loot_kind`).
            self.loot_kind = 0;
        }
        let format = crate::choice::text(POTION_ROW);
        let texts: Vec<Vec<u8>> = list
            .iter()
            .map(|&n| {
                let shown = self.guild_price(u32::from(price(&self.spells, n)), 2);
                let args = [crate::status::Arg::U(shown as u16), crate::status::Arg::S(self.spells.name(n))];
                crate::status::sprintf(&format, &args)
            })
            .collect();
        let rows = list.len() as u16;
        let Some(g) = &mut self.guild else { return false };
        g.spells = list;
        if rows == 0 {
            self.bar_back_let_go(tick);
            return self.guild_menu_again(tick);
        }
        g.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut g.list);
        self.list.texts = texts;
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        self.list_popup(NEWPOP);
        self.open_list(tick, LIST, rows, list_row());
        self.guild_list_swapped();
        self.guild_waits(tick, Wait::Spells)
    }

    /// The spells' row chosen (`+17074`'s end, `+1C33C`): DS:13C8 its low byte (`row_low`); none, the bar back and the
    /// menu (`+1CC5A`); else the bar back (`+17900`) and the spell's page. True while it runs.
    fn spell_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        if let Some(g) = &self.guild {
            self.buttons.flags = g.button_flags;
        }
        self.resting.room = crate::listbox::row_low(row, self.guild.as_ref().map_or(0, |g| g.spells.len()));
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE {
            return self.guild_menu_again(tick);
        }
        self.spell_page(tick)
    }

    /// `+1C273`: DS:7108 the spell (DS:7088's at DS:13C8); on the holiday its record's cost (+32h) kept (DS:717D) and
    /// made the holiday's (`+163AB` with 2); the screen kept (`+177A3`, MENU.$$$); the page (`+181E3`, DS:101D FFh
    /// while it draws), then its loop (`spell_page_wait`). True while it runs.
    fn spell_page(&mut self, tick: &Tick) -> bool {
        let row = usize::from(self.resting.room);
        let Some(spell) = self.guild.as_ref().and_then(|g| g.spells.get(row).copied()) else {
            unported("a row past the guild's spells (DS:7088 read on, ACD.EXE+1C27A)");
            return self.guild_menu_again(tick);
        };
        let cost = self.spells.cost(spell);
        let holiday = self.guild.as_ref().is_some_and(|g| g.holiday);
        if holiday {
            let made = self.guild_price(u32::from(cost), 2) as u16;
            self.spells.set_cost(spell, made);
        }
        // +181E3: the record copied to DS:57E6; its block (DS:A890, +051E2: 528h bytes, 54h paragraphs with its
        // header), which +1CB2A never frees (quirk guild_spell_page_leaks; fixed, freed as the page closes).
        let mut page = self.spells.record(spell).to_vec();
        if page_block_left(&mut self.heap_leaked) {
            unported(
                "the guild's spell pages left more of the heap allocated than the village's guild had free (the port \
                 has no heap: where the original's allocations fail is not known)",
            );
        }
        elemental(&mut page);
        if let Some(g) = &mut self.guild {
            g.spell = spell;
            if holiday {
                g.spell_cost = cost;
            }
            g.page = page;
        }
        self.drawn.push(crate::drawn::Drawn::MenuKept);
        self.spell_page_drawn();
        self.guild_waits(tick, Wait::SpellPage)
    }

    /// One round of the page's loop (`+1CB9F`): the pointer drawn, update_mouse, the pointer drawn at the mouse, the
    /// buffer copied, the pointer taken off; a button down (`move_buttons`) at y B8h on: Choose Another (x 5 to 69h),
    /// Buy (78h to BEh), Exit (11Dh to 136h), else round again.
    fn spell_page_poll(&mut self, tick: &Tick) -> Option<u8> {
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        self.mouse.pointer_drawn(tick);
        if self.movement.buttons == 0 {
            return None;
        }
        let (x, y) = (self.mouse.x, self.mouse.y);
        if !(5..=0x136).contains(&x) || y < 0xB8 {
            return None;
        }
        match x {
            ..=0x69 => Some(0),
            0x78..=0xBE => Some(1),
            0x11D.. => Some(2),
            _ => None,
        }
    }

    /// The page's button: the screen read back (`+177B7`), the record's own cost back on the holiday (DS:717D); then
    /// Choose Another, the list again (`+1CB2D`); Buy, `+1C224`; Exit, the menu. True while it runs.
    fn spell_page_answered(&mut self, tick: &Tick, button: u8) -> bool {
        self.drawn.push(crate::drawn::Drawn::MenuBack);
        if let Some(g) = &self.guild
            && g.holiday
        {
            let (spell, cost) = (g.spell, g.spell_cost);
            self.spells.set_cost(spell, cost);
        }
        match button {
            0 => self.guild_spells_listed(tick),
            1 => self.spell_bought(tick),
            _ => self.guild_menu_again(tick),
        }
    }

    /// Buy (`+1C224`): the price the page's cost doubled, but on the holiday the record's own cost (DS:717D; quirk
    /// guild_spell_holiday_price_base: fixed, the holiday's doubled), into DS:1391; the name DS:581A's (DS:1376); the
    /// potions' haggle (`+1CE5A`: the margins 44h, quirk guild_potion_margins_fixed). True while it runs.
    fn spell_bought(&mut self, tick: &Tick) -> bool {
        let Some(g) = &mut self.guild else { return false };
        let shown = g.page.get(SPELL_COST..SPELL_COST + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        let price = if g.holiday && rrc_runtime::keeps("guild_spell_holiday_price_base") {
            g.spell_cost
        } else {
            shown.wrapping_shl(1)
        };
        let price = u32::from(price);
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        g.price = crate::haggle::opening(price);
        let shown = g.price;
        g.item = false;
        g.spell_bought = true;
        let margin = self.guild_haggle_margins(false)[0];
        let (keeper, name) = self.guild_haggle_names();
        self.guild_haggle_begun(false, price);
        self.offer_opened(tick, "MUGUILD.DAT", margin, (&keeper, &name), shown);
        self.guild_waits(tick, Wait::Offer)
    }

    /// The spell's deal answered (`+19960`'s end, `+1C24A`): NO, none; YES with too little gold, DS:198C in the bar
    /// (`+1C26C`); else the gold less the price and the spell (DS:7108) put at DS:050B plus DS:050A, which goes one
    /// up (quirk guild_spells_past_book: no bound; fixed, a full book refused with the gold kept). Then the menu.
    /// True while it runs.
    fn spell_deal_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900); +19F51: `negotbut.img` (DS:1322) again.
        self.bar_back();
        self.row_picture(0x1322);
        if button != 0 {
            return self.guild_menu_again(tick);
        }
        let (price, spell) = self.guild.as_ref().map_or((0, 0), |g| (g.price, g.spell));
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.guild_menu_again(tick);
        }
        let count = usize::from(self.player.record.spells);
        if count >= BOOK && !rrc_runtime::keeps("guild_spells_past_book") {
            return self.guild_menu_again(tick);
        }
        self.player.gold -= price;
        // Past the book the record's +407h, a body's gold (`known_spells`' last two bytes), then the rest.
        match count {
            ..BOOK => self.player.record.spell_list.0[count] = spell,
            BOOK | 0xA1 => {
                let mut gold = self.player.record.gold.to_le_bytes();
                gold[count - BOOK] = spell;
                self.player.record.gold = u16::from_le_bytes(gold);
            }
            _ => unported("a spell bought past the book and the record's +407h: its next fields (+409h on, DS:05AD)"),
        }
        if let Some(at) = self.spells.known.get_mut(count) {
            *at = spell;
        }
        self.saved.set_engine_byte(crate::creation::RECORD_SPELLS + 1 + count, spell);
        self.player.record.spells = self.player.record.spells.wrapping_add(1);
        self.saved.set_engine_byte(crate::creation::RECORD_SPELLS, self.player.record.spells);
        self.guild_menu_again(tick)
    }

    /// `+18217`: the page's picture (`buyspell.img`, DS:5785, with DS:101D FFh; flags 4, its palette), the buffer
    /// copied; the effects' texts (`+185D7`); then in DS:102C's font in A0h (DS:9288): the name (DS:581A) at (45h,
    /// 2Fh: DS:1001 isn't FFh, the sheet's spellbook's), the element's (DS:566F's by +26h) at (F4h, 30h), the gold
    /// at (F0h, 17h), the player's name (DS:01AD) at (2Dh, 17h), the level and 1 at (2Eh, 21h), the price (the cost
    /// doubled) at (FAh, 21h), the cost over the level and 1 at (104h, 3Bh), the target's (DS:5691's by +24h) at
    /// (32h, 3Bh); the buffer copied. The name's place kept in the page's block (`+08F26`) is the Spellmaker's.
    fn spell_page_drawn(&mut self) {
        let Some(page) = self.guild.as_ref().map(|g| g.page.clone()) else { return };
        let word = |at: usize| page.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        let level = u16::from(self.player.record.level) + 1;
        let cost = word(SPELL_COST);
        self.spell_page_draw(&page, 0x5785, (cost.wrapping_shl(1), cost / level));
    }

    /// `+18217`'s drawing of `page` (DS:57E6) with its picture (`buyspell.img`, DS:5785, the guild's; `spellmkr.img`,
    /// DS:5778, the Spellmaker's; `charspel.img`, DS:5792, the sheet's spellbook's, with DS:1001 FFh, which also puts
    /// the name a row down, at y 30h), the price (the cost doubled, `+1830C`) and the spell points shown.
    pub(crate) fn spell_page_draw(&mut self, page: &[u8], picture: u32, (price, points): (u16, u16)) {
        let byte = |at: usize| page.get(at).copied().unwrap_or(0);
        let name_y = if picture == CHARSPEL { 0x30 } else { 0x2F };
        let program = rrc_runtime::original::program();
        let picture = crate::texts::name(program.bytes(DS + picture, 13));
        let level = u16::from(self.player.record.level) + 1;
        let name: Vec<u8> = page.get(SPELL_NAME..).unwrap_or(&[]).iter().copied().take_while(|&b| b != 0).collect();
        let player: Vec<u8> =
            (0x01AD..).map(|at| self.saved.engine_byte(at)).take_while(|&b| b != 0).take(0x40).collect();
        let (mut texts, made) = spell_effects(page);
        self.texts_first = made.unwrap_or(self.texts_first);
        texts.extend([
            (0x45, name_y, name),
            (0xF4, 0x30, crate::texts::nth_text(DS + 0x566F, usize::from(byte(0x26))).into_bytes()),
            (0xF0, 0x17, self.player.gold.to_string().into_bytes()),
            (0x2D, 0x17, player),
            (0x2E, 0x21, level.to_string().into_bytes()),
            (0xFA, 0x21, price.to_string().into_bytes()),
            (0x104, 0x3B, points.to_string().into_bytes()),
            (0x32, 0x3B, crate::texts::nth_text(DS + 0x5691, usize::from(byte(0x24))).into_bytes()),
        ]);
        self.drawn.extend([
            crate::drawn::Drawn::PointerOff,
            crate::drawn::Drawn::Picture(picture, 4),
            crate::drawn::Drawn::Copied,
            crate::drawn::Drawn::NameKept,
            crate::drawn::Drawn::Texts { font: crate::sheet_page::FONT, colour: 0xA0, texts },
            crate::drawn::Drawn::Copied,
        ]);
    }

    /// The holiday's price (`+163AB` with DS:13C9 1): the factor of the holiday's entry at `which` (4 the magic
    /// items, 5 the potions), over 4, at least 1 where the factor isn't 0.
    fn guild_price(&self, price: u32, which: u32) -> u32 {
        if !self.guild.as_ref().is_some_and(|g| g.holiday) {
            return price;
        }
        let Some(h) = crate::places::holiday(self.clock.minutes) else { return price };
        let factor = u32::from(rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h) + which, 1)[0]);
        let v = price.wrapping_mul(factor) >> 2;
        if v == 0 && factor != 0 { 1 } else { v }
    }

    /// The potions (`+1C939`): their 15 names and prices (on the holiday its factor) in `+17074`'s list (kind 0Bh;
    /// the texts the presentation's); the row chosen into DS:13C8 (FFh none). True while it runs.
    fn guild_potions(&mut self, tick: &Tick) -> bool {
        let Some(g) = &mut self.guild else { return false };
        g.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut g.list);
        // +1C945: each potion's row, DS:706E with its price (on the holiday its factor, `+163AB` with 5) and its name.
        let format = crate::choice::text(POTION_ROW);
        let program = rrc_runtime::original::program();
        self.list.texts = (0..POTIONS)
            .map(|n| {
                let price = self.guild_price(u32::from(program.u16s(POTION_PRICES + 2 * u32::from(n), 1)[0]), 5);
                let name = crate::texts::nth_text(POTION_NAMES, usize::from(n)).into_bytes();
                crate::status::sprintf(&format, &[crate::status::Arg::U(price as u16), crate::status::Arg::S(name)])
            })
            .collect();
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        self.list_popup(NEWPOP);
        self.open_list(tick, LIST, POTIONS, list_row());
        self.guild_list_swapped();
        self.guild_waits(tick, Wait::Potions)
    }

    /// `+17074`'s picture for the list: the buffer kept whole, then the picture at `name` (a DS offset's name) into it,
    /// no palette (+056C8 with 14h); and, as the list closes, the buffer put back (+172E0).
    pub(crate) fn list_popup(&mut self, name: u32) {
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(name, 13));
        self.drawn.extend([crate::drawn::Drawn::KeepBuffer, crate::drawn::Drawn::Picture(picture, 0x14)]);
    }

    /// The potions' haggle's names (+1CE6B, +1C9F7): the keeper's (`+1214B`) by the province on DS:0A56's seed + 0Ch,
    /// and the potion's (DS:28CD's, by DS:13C8).
    fn potion_haggle_names(&self) -> (Vec<u8>, Vec<u8>) {
        let keeper = self.guild_keeper();
        let potion = crate::texts::nth_text(POTION_NAMES, usize::from(self.resting.room)).into_bytes();
        (keeper, potion)
    }

    /// The keeper's name in the haggle (DS:1A4C, `+1214B`): by the province on DS:0A56's seed + 0Ch.
    fn guild_keeper(&self) -> Vec<u8> {
        crate::codes::generated_name(self.location.province, false, self.place_seed(1).wrapping_add(0x0C))
    }

    /// The guild's list's own state and the class list's (mapped) swapped.
    pub(crate) fn guild_list_swapped(&mut self) {
        if let Some(g) = &mut self.guild {
            std::mem::swap(&mut self.list, &mut g.list);
        }
    }

    /// One round of the guild's list (its own state swapped in for it).
    fn guild_list_poll(&mut self, tick: &Tick, spec: crate::listbox::Spec) -> Option<u16> {
        self.guild_list_swapped();
        let row = self.list_poll(tick, spec, list_row());
        self.guild_list_swapped();
        row
    }

    /// The potions' row chosen (`+1C9AE`): DS:13C8 its low byte (`row_low`), `button_flags` back and the bar back
    /// (`+17900`); none, the menu; else how many (`+1CA38`). True while it runs.
    fn potion_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        if let Some(g) = &self.guild {
            self.buttons.flags = g.button_flags;
        }
        self.resting.room = crate::listbox::row_low(row, usize::from(POTIONS));
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE {
            return self.guild_menu_again(tick);
        }
        self.potions_asked(tick)
    }

    /// `+1CA38`: "How many of that %s would you like?" (DS:71BF) in the bar and the editor (`+167C8`: two
    /// characters into DS:1044). True while it runs.
    fn potions_asked(&mut self, tick: &Tick) -> bool {
        // +1CA43: DS:71BF with the potion's name (DS:28CD's, by DS:13C8) in the bar (+16794, +167C8's drawing).
        let name = crate::texts::nth_text(POTION_NAMES, usize::from(self.resting.room)).into_bytes();
        let text = crate::status::sprintf(&Arena::ds_text(0x71BF), &[crate::status::Arg::S(name)]);
        self.bar_lines(tick, &text);
        crate::editor::empty_key_queue(tick);
        self.texts_made(b"");
        let mut editor = self.bar_editor(vec![0; 4], 2, 1);
        editor.in_texts = true;
        if let Some(g) = &mut self.guild {
            g.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
        }
        self.guild_waits(tick, Wait::Count)
    }

    /// The count typed: not all digits or none, asked again (`+1619C`); 0, none (`+052B6`); else DS:7138 its low
    /// byte, the price the potion's (on the holiday its factor) times it (the product's low word), and the haggle
    /// (`+1CE5A`: on the holiday the factor again into EAX, which `+1CE9E` loads from DS:1391 over before `+19960`: the
    /// price stays halved once, an error that changes nothing; the margins 44h, quirk guild_potion_margins_fixed;
    /// `+19960` with DH 2: the offer's text, a draw of 3, the row). True while it runs.
    fn potions_counted(&mut self, tick: &Tick, text: &[u8]) -> bool {
        // +168C4: the editor's end, the bar back (+17900).
        self.bar_back_let_go(tick);
        if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
            return self.potions_asked(tick);
        }
        let count = text.iter().fold(0u16, |n, &d| n.wrapping_mul(10).wrapping_add(u16::from(d - b'0')));
        if count == 0 {
            return self.guild_menu_again(tick);
        }
        let count = count & 0xFF;
        let row = u32::from(self.resting.room);
        let p = rrc_runtime::original::program();
        let each = u32::from(u16::from_le_bytes(p.bytes(POTION_PRICES + 2 * row, 2).try_into().expect("a word")));
        let each = self.guild_price(each, 5) & 0xFFFF;
        let price = (each as u16).wrapping_mul(count) as u32;
        let _margins = self.guild_haggle_margins(false);
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        let shown = crate::haggle::opening(price);
        if let Some(g) = &mut self.guild {
            g.count = count;
            g.price = shown;
            g.item = false;
            g.spell_bought = false;
        }
        // +1CE6B: the keeper's name (DS:1A4C, `+1214B`) by the province on DS:0A56's seed + 0Ch; the potion's (DS:28CD's,
        // +1C9F7 keeps it at DS:1376); the haggle with DH 2 (MUGUILD.DAT).
        let (keeper, potion) = self.potion_haggle_names();
        self.guild_haggle_begun(false, price);
        self.offer_opened(tick, "MUGUILD.DAT", _margins[0], (&keeper, &potion), shown);
        self.guild_waits(tick, Wait::Offer)
    }

    /// Detect Magic (`+1C479`): the inventory's list (`+2174E`: the items present, up to the first that isn't; none,
    /// DS:19C5 in the bar and back; else their names in `+17074` kind 0Bh, the presentation's). True while it runs.
    fn guild_detect(&mut self, tick: &Tick) -> bool {
        let count = self.player.record.items.iter().take(0x28).take_while(|i| i.flags & 0x40 != 0).count() as u16;
        if count == 0 {
            self.bar_message(tick, Arena::ds_text(0x19C5));
            return self.guild_menu_again(tick);
        }
        // +2175D: the present items' names (`item_name`), each a row.
        let texts: Vec<Vec<u8>> =
            self.player.record.items.iter().take(usize::from(count)).map(crate::using::item_name).collect();
        let Some(g) = &mut self.guild else { return false };
        g.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut g.list);
        self.list.texts = texts;
        self.list.font = crate::interface::TEENY_FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        self.list_popup(NEWPOP);
        self.open_list(tick, LIST, count, list_row());
        self.guild_list_swapped();
        self.guild_waits(tick, Wait::Identify)
    }

    /// The inventory's row chosen (`+2174E`'s end: DS:13C8, `+17900`): none, back (+21793, DS:13C8 not written); an
    /// item without flags 2 (known),
    /// DS:6F5C in the bar; else its price a tenth of its value (1 at most 10), on the holiday its factor (`+163AB`
    /// with 3): 0, free (DS:7210's message box) and identified; else asked in the bar (DS:6F7B, `+167C8` with DS:13D3
    /// 1: its row). True while it runs.
    fn identify_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        if let Some(g) = &self.guild {
            self.buttons.flags = g.button_flags;
        }
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE {
            return self.guild_menu_again(tick);
        }
        let row = usize::from(row).min(0x27);
        self.resting.room = row as u8;
        let item = &self.player.record.items[row];
        if item.flags & 2 == 0 {
            self.bar_message(tick, Arena::ds_text(0x6F5C));
            return self.guild_menu_again(tick);
        }
        let price = if item.price > 0x0A { item.price / 0x0A } else { 1 };
        let holiday = self.guild.as_ref().is_some_and(|g| g.holiday);
        let price = if holiday { self.guild_price(price, 3) } else { price };
        if holiday && price == 0 {
            // +1C4BC: "That object can be identified for free." (DS:7210) in a message box (+15C2E's look, +1730C).
            self.boxed_message(tick, Arena::ds_text(0x7210), MESSAGE_LOOK);
            return self.identified(tick, row);
        }
        if let Some(g) = &mut self.guild {
            g.price = price;
        }
        // +1C4D4: DS:6F7B with the price (a dword, %lu) into DS:1044 (+08D14); yesno.img (+164CE with DS:132F) and the
        // text in the bar (+16794, three lines a page), then its row (+167C8 with DS:13D3 1).
        let text = crate::status::sprintf(&Arena::ds_text(0x6F7B), &[crate::status::Arg::Lu(price.into())]);
        self.texts_made(&text);
        self.row_picture(0x132F);
        self.bar_lines(tick, &text);
        self.row_opened(tick);
        self.guild_waits(tick, Wait::IdentifyRow)
    }

    /// Detect Magic's row answered (`+1C4FC`, `+167C8`'s end: the bar back, the buttons let go): NO, back; too little
    /// gold, DS:198C in the bar; else paid and identified. True while it runs.
    fn identify_answered(&mut self, tick: &Tick, button: u16) -> bool {
        self.bar_back_let_go(tick);
        if button != 0 {
            return self.guild_menu_again(tick);
        }
        let price = self.guild.as_ref().map_or(0, |g| g.price);
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.guild_menu_again(tick);
        }
        self.player.gold -= price;
        self.identified(tick, usize::from(self.resting.room))
    }

    /// `+1C510`: "The item is now identified..." (DS:714F's message box), its flags 2 off; a potion (category 3)
    /// merges into an identified one of its kind if one is carried (`+18EF8`, itself skipped by its flags 2 set for
    /// the search): one more there (quirk guild_identify_potion_adds_one) and its own slot removed. Then the menu.
    fn identified(&mut self, tick: &Tick, row: usize) -> bool {
        self.boxed_message(tick, Arena::ds_text(0x714F), MESSAGE_LOOK);
        let items = &mut self.player.record.items;
        items[row].flags &= !2;
        if crate::items::category(&items[row]) == 3 {
            let (kind, count) = (items[row].kind, items[row].count);
            items[row].flags |= 2;
            let other = items.iter().take(40).position(|i| {
                i.flags & 0x40 != 0
                    && crate::items::class_word(i.kind) == u16::from(kind)
                    && crate::items::category(i) == 3
                    && i.flags & 2 == 0
            });
            match other {
                Some(o) => {
                    let more = if rrc_runtime::keeps("guild_identify_potion_adds_one") { 1 } else { count.wrapping_add(1) };
                    items[o].count = items[o].count.wrapping_add(more);
                    self.item_remove(row);
                }
                None => items[row].flags &= !2,
            }
        }
        self.guild_menu_again(tick)
    }

    /// The magic items (`+1CC67`): no room in the inventory (`+177F5`), its message box (DS:19DE, `+1730C`) and back;
    /// else the stock's list (`+17074` kind 7, its texts the presentation's). True while it runs.
    fn guild_magic_items(&mut self, tick: &Tick) -> bool {
        if self.player.record.items.iter().take(40).all(|i| i.flags & 0x40 != 0) {
            // +1CD5A: "Your inventory is full." (DS:19DE) in +15C2E's look.
            self.boxed_message(tick, Arena::ds_text(0x19DE), MESSAGE_LOOK);
            return self.guild_menu_again(tick);
        }
        let Some(g) = &mut self.guild else { return false };
        let count = g.items.len() as u16;
        g.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut g.list);
        // +1CC7A: DS:102C's font made current (`+09AE6`), the list's and its rows' height.
        self.list.texts = self.magic_item_rows();
        self.list.font = crate::sheet_page::FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        self.list_popup(POPUP7);
        let row = crate::interface::Font::named(crate::sheet_page::FONT).byte(0);
        self.open_list(tick, ITEM_LIST, count, row);
        self.guild_list_swapped();
        self.guild_waits(tick, Wait::Items)
    }

    /// `+1C894`, the magic items' rows: each record copied to DS:7033, its price (+5, a dword; on the holiday its
    /// factor, `+163AB` with 4) into DS:1391, its name by hand (`+1C919`) and DS:705C's row with both (`+1C8EA`: the
    /// name at x 31, the price at x 235). DS:1391 is left the last's.
    fn magic_item_rows(&mut self) -> Vec<Vec<u8>> {
        let items = self.guild.as_ref().map(|g| g.items.clone()).unwrap_or_default();
        let format = Arena::ds_text(0x705C);
        let mut last = None;
        let mut rows = Vec::new();
        for r in &items {
            let price = self.guild_price(u32::from_le_bytes([r[5], r[6], r[7], r[8]]), 4);
            last = Some(price);
            let name = crate::using::magic_item_name(r);
            rows.push(crate::status::sprintf(&format, &[crate::status::Arg::S(name), crate::status::Arg::Lu(price)]));
        }
        if let (Some(price), Some(g)) = (last, &mut self.guild) {
            g.price = price;
        }
        rows
    }

    /// The magic items' row chosen (`+1CC94`): DS:13C8 its low byte (`row_low`), `button_flags` back and the bar back
    /// (`+17900`); none, the menu; else its record (`+1CE1B`: DS:1391 its price), on the holiday its factor, and the
    /// haggle by the guild's margins (`+19960` with DH 2: the offer's text, a draw of 3, the row). True while it runs.
    fn magic_item_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        // +17074's return: the buffer put back (+172E0).
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        if let Some(g) = &self.guild {
            self.buttons.flags = g.button_flags;
        }
        let count = self.guild.as_ref().map_or(0, |g| g.items.len());
        self.resting.room = crate::listbox::row_low(row, count);
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE || count == 0 {
            return self.guild_menu_again(tick);
        }
        let row = row.min(count as u16 - 1);
        let record = self.guild.as_ref().map_or([0; 11], |g| g.items[usize::from(row)]);
        let price = self.guild_price(u32::from_le_bytes([record[5], record[6], record[7], record[8]]), 4);
        let margin = self.guild_haggle_margins(true)[0];
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        let shown = crate::haggle::opening(price);
        if let Some(g) = &mut self.guild {
            g.price = shown;
            g.item = true;
            g.spell_bought = false;
        }
        // +1CCA5: the keeper's name (DS:1A4C, `+1214B`) by the province on DS:0A56's seed + 0Ch, the item's (DS:1395,
        // `+1CE1B`'s `+1C919`); the haggle with DH 2 (MUGUILD.DAT) by the guild's margins (+1CCCA).
        let keeper = self.guild_keeper();
        let name = crate::using::magic_item_name(&record);
        self.guild_haggle_begun(true, price);
        self.offer_opened(tick, "MUGUILD.DAT", margin, (&keeper, &name), shown);
        self.guild_waits(tick, Wait::Offer)
    }

    /// The magic item's deal answered (`+1CCE8`): NO, none; YES, too little gold: the bar back (`+17900`) and DS:198C
    /// in it; else the item built from its record into the first free slot (`+1CD67`, `+1CD76`; no room: none) and
    /// the inventory sorted, the gold less the price, the record taken from the stock (`+17811`, DS:12BE one less).
    /// True while it runs.
    fn magic_item_deal_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900); +19F51: `negotbut.img` (DS:1322) again.
        self.bar_back();
        self.row_picture(0x1322);
        if button != 0 {
            return self.guild_menu_again(tick);
        }
        let price = self.guild.as_ref().map_or(0, |g| g.price);
        if self.player.gold < price {
            self.bar_back_let_go(tick);
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.guild_menu_again(tick);
        }
        let row = usize::from(self.resting.room);
        let Some(record) = self.guild.as_ref().and_then(|g| g.items.get(row).copied()) else {
            return self.guild_menu_again(tick);
        };
        let Some(slot) = self.player.record.items.iter_mut().take(40).find(|i| i.flags & 0x40 == 0) else {
            return self.guild_menu_again(tick);
        };
        *slot = crate::Item::from_record(&crate::making::Magic::from_bytes(&record).built());
        self.items_sort();
        self.player.gold -= price;
        if let Some(g) = &mut self.guild {
            g.items.remove(row);
            // +1CD34: with stock left, its names made again (`+1C894`): DS:1044 cleared.
            if !g.items.is_empty() {
                self.texts_first = 0;
            }
        }
        self.guild_menu_again(tick)
    }

    /// The keeper's offer answered: YES, the deal (its text's draw, the row); NO at a price not 1, a counter offer
    /// (`crate::haggle`); else none. True while it runs.
    fn guild_offer_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900).
        self.bar_back();
        match button {
            0 => {
                let shown = self.guild.as_ref().map_or(0, |g| g.price);
                self.guild_deal_offered(tick, shown)
            }
            1 if self.guild.as_ref().is_some_and(|g| g.price != 1) => {
                // +17900's wait for the buttons to be let go, before the counter offer's editor.
                self.buttons_let_go(tick);
                let Some(mut h) = self.guild.as_mut().and_then(|g| g.haggle.take()) else { return false };
                let step = self.counter_asked(tick, &mut h, false);
                self.guild_haggled(tick, h, step)
            }
            _ => self.guild_menu_again(tick),
        }
    }

    /// The haggle's margins: a magic item's DS:13CA and DS:13CB as they are (`+1CCCA`: the guild's set-up's, or the last
    /// haggle's: a potion's 44h); the potions' 44h each (`+1CE84`, quirk `guild_potion_margins_fixed`; fixed, DS:13CA
    /// and DS:13CB as a magic item's).
    fn guild_haggle_margins(&self, item: bool) -> [u8; 2] {
        if item || !rrc_runtime::keeps("guild_potion_margins_fixed") {
            self.haggle_margins
        } else {
            [0x44, 0x44]
        }
    }

    /// The haggle's names: the keeper's and the magic item's, the spell's (DS:1376: DS:581A, the page's copy's) or
    /// the potion's.
    fn guild_haggle_names(&self) -> (Vec<u8>, Vec<u8>) {
        if let Some(g) = self.guild.as_ref().filter(|g| g.spell_bought && !g.item) {
            let name = g.page.get(SPELL_NAME..).unwrap_or(&[]).iter().copied().take_while(|&b| b != 0).collect();
            return (self.guild_keeper(), name);
        }
        if self.guild.as_ref().is_some_and(|g| g.item) {
            let row = usize::from(self.resting.room);
            let record = self.guild.as_ref().and_then(|g| g.items.get(row).copied()).unwrap_or([0; 11]);
            (self.guild_keeper(), crate::using::magic_item_name(&record))
        } else {
            self.potion_haggle_names()
        }
    }

    /// The guild's deal, its text at `shown` (`+19F1E`, `deal_offered`; the deal pays the guild's price). True while
    /// it runs.
    fn guild_deal_offered(&mut self, tick: &Tick, shown: u32) -> bool {
        let item = self.guild.as_ref().is_some_and(|g| g.item);
        let margin = self.guild_haggle_margins(item)[0];
        let (keeper, name) = self.guild_haggle_names();
        self.deal_offered(tick, "MUGUILD.DAT", margin, (&keeper, &name), shown);
        self.guild_waits(tick, Wait::Deal)
    }

    /// `+19960`'s terms for the guild's haggle (DH 2) at its price.
    fn guild_haggle_begun(&mut self, item: bool, price: u32) {
        let (margins, mood) = (self.guild_haggle_margins(item), self.mood());
        // +19999: the haggle's margins kept.
        self.haggle_margins = margins;
        if let Some(g) = &mut self.guild {
            g.haggle = Some(crate::haggle::Haggle::new(2, price, margins, mood));
        }
        // +1996B: DS:1034's tiles made current (and DS:102C's font).
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
    }

    /// Where the guild's haggle went: the editor's or the counter's wait, the deal at the price taken, or the menu.
    /// True while it runs.
    fn guild_haggled(&mut self, tick: &Tick, h: crate::haggle::Haggle, step: crate::haggle::Step) -> bool {
        use crate::haggle::Step;
        let Some(g) = &mut self.guild else { return false };
        g.haggle = Some(h);
        match step {
            Step::Typing => self.guild_waits(tick, Wait::Counter),
            Step::Row => self.guild_waits(tick, Wait::CounterRow),
            Step::Taken { shown, paid } => {
                g.price = paid;
                self.guild_deal_offered(tick, shown)
            }
            // The contact's steps come from kinds 5 and 6 alone.
            Step::Left | Step::Insulted | Step::GaveUp | Step::Countered => self.guild_menu_again(tick),
        }
    }

    /// The deal answered (`+1C9FE`): NO, none; YES, too little gold (DS:198C in the bar) none; else the gold less
    /// the price, DS:7109 0, the potions given (`+1CA98`: no room, DS:19DE in the bar and the gold back) and the
    /// inventory sorted. Then the menu. True while it runs.
    fn potion_deal_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900); +19F51: `negotbut.img` (DS:1322) again.
        self.bar_back();
        self.row_picture(0x1322);
        if button != 0 {
            return self.guild_menu_again(tick);
        }
        let price = self.guild.as_ref().map_or(0, |g| g.price);
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.guild_menu_again(tick);
        }
        self.player.gold -= price;
        if self.potions_given(false).is_some() {
            self.items_sort();
        } else {
            self.bar_message(tick, Arena::ds_text(0x19DE));
            self.player.gold = self.player.gold.wrapping_add(price);
        }
        self.guild_menu_again(tick)
    }

    /// `+1CA98`: the potions (DS:13C8's kind, DS:7138 of them) added to one carried of the kind (present, category
    /// 3, without flags 2: `+18EF8`), or put in the first free slot (`+177F5`): the count less one, flags 4Dh, a
    /// price of 0, or stolen (DS:7109 1) the kind's (DS:2A20), three quarters of it the value, its amount (DS:2A11),
    /// no attribute, its condition (`+20C52` with 80h). The slot, none with no room.
    fn potions_given(&mut self, stolen: bool) -> Option<usize> {
        let kind = self.resting.room;
        let count = self.guild.as_ref().map_or(0, |g| g.count);
        let carried = self.player.record.items.iter_mut().take(40).find(|i| {
            i.flags & 0x40 != 0
                && crate::items::class_word(i.kind) == u16::from(kind)
                && crate::items::category(i) == 3
                && i.flags & 2 == 0
        });
        if let Some(item) = carried {
            item.count = item.count.wrapping_add(count);
            return self.player.record.items.iter().take(40).position(|i| {
                i.flags & 0x40 != 0
                    && crate::items::class_word(i.kind) == u16::from(kind)
                    && crate::items::category(i) == 3
                    && i.flags & 2 == 0
            });
        }
        let at = self.player.record.items.iter().take(40).position(|i| i.flags & 0x40 == 0)?;
        let slot = &mut self.player.record.items[at];
        let mut b = [0u8; crate::making::ITEM];
        b[0] = kind;
        b[1..3].copy_from_slice(&count.wrapping_sub(1).to_le_bytes());
        b[0x0E] = 0x40 | 1 | 0x0C;
        if stolen {
            let price = u32::from(rrc_runtime::original::program().u16s(POTION_PRICES + 2 * u32::from(kind), 1)[0]);
            b[0x0A..0x0E].copy_from_slice(&((price * 3) >> 2).to_le_bytes());
        }
        b[0x11] = rrc_runtime::original::program().bytes(POTION_AMOUNTS + u32::from(kind), 1)[0];
        b[0x12] = 0xFF;
        crate::making::condition(&mut b, 0x80, true, 0);
        *slot = crate::Item::from_record(&b);
        Some(at)
    }

    /// Steal (`+1C56A`): with magic items (DS:12BE), PICK ITEM (`+11B4E`: DS:6FCD with DS:7113's "PM"), its answer
    /// DS:13C8 (none: the menu again); without, the potions. True while it runs.
    fn guild_steal(&mut self, tick: &Tick) -> bool {
        let Some(g) = &mut self.guild else { return false };
        if g.items.is_empty() {
            return self.guild_steal_picked(tick, Some(0));
        }
        g.pick = 1;
        let b = g.pick_box();
        if !self.open_choice(tick, &b) {
            return self.guild_menu_again(tick);
        }
        self.guild_waits(tick, Wait::StealPick)
    }

    /// The chance against the guild's level (DS:13CC, `+16D39`): a roll of 100 at most it steals (`+1C5B9`); else the
    /// thief failed (`theft_failed`), caught: the guild closed. Then the menu. True while it runs.
    fn guild_steal_picked(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        // +1C581: the answer in DS:13C8 (FFh none).
        self.resting.room = choice.map_or(0xFF, |c| c as u8);
        let Some(magic) = choice else { return self.guild_menu_again(tick) };
        let level = self.guild.as_ref().map_or(0, |g| g.level);
        let chance = crate::clicks::skill_chance(&self.player.record, level, &mut self.drawn);
        if self.random.percent() <= chance as u16 {
            self.guild_stolen(tick, magic != 0);
            return self.guild_menu_again(tick);
        }
        if self.theft_failed(tick, chance) {
            self.guild_closed();
            return false;
        }
        self.guild_menu_again(tick)
    }

    /// `+1C5B9`: a potion (`+1C63E`: one, DS:7138, of a draw of 15 kinds, given stolen, `+1CA98`; no room, "Your
    /// inventory is full.", `+1C66C`), named in "You successfully stole a %s." (`+216F6`) and the inventory sorted; or
    /// a magic item (a draw among the stock's), built (`+1CD76`) and named so, then given into the first free slot
    /// (`+1CD67`: no room, the inventory full) and its record taken from the stock (`+17811`, DS:12BE one less).
    fn guild_stolen(&mut self, tick: &Tick, magic: bool) {
        if !magic {
            if let Some(g) = &mut self.guild {
                g.count = 1;
            }
            self.resting.room = self.random.below(POTIONS) as u8;
            let Some(at) = self.potions_given(true) else {
                self.inventory_full_told(tick);
                return;
            };
            let item = self.player.record.items[at].clone();
            self.stolen_told(tick, &item);
            self.items_sort();
            return;
        }
        let count = self.guild.as_ref().map_or(0, |g| g.items.len()) as u16;
        let index = self.random.range(0, count);
        self.resting.room = index as u8;
        let Some(record) = self.guild.as_ref().and_then(|g| g.items.get(usize::from(index)).copied()) else { return };
        let item = crate::Item::from_record(&crate::making::Magic::from_bytes(&record).built());
        self.stolen_told(tick, &item);
        let Some(slot) = self.player.record.items.iter_mut().take(40).find(|i| i.flags & 0x40 == 0) else {
            self.inventory_full_told(tick);
            return;
        };
        *slot = item;
        self.items_sort();
        if let Some(g) = &mut self.guild {
            g.items.remove(usize::from(index));
            if !g.items.is_empty() {
                self.texts_first = 0;
            }
        }
    }

    /// MENU OPTIONS answered (`+1C104`): Esc or Exit closes; else the option's handler (a caster's DS:713B: Buy
    /// +1C3CC, Detect Magic +1C479, Spellmaker +1C14D, Steal +1C56A; the others' DS:7143: Buy, Detect Magic, Steal),
    /// and the menu again unless it closed the guild. True while it runs.
    fn guild_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let caster = self.guild.as_ref().is_some_and(|g| g.caster);
        let exit = if caster { 4 } else { 3 };
        let Some(i) = choice.filter(|&i| i != exit) else {
            self.guild_closed();
            return false;
        };
        let handlers: &[&str] = if caster {
            &["guild_buy +1C3CC", "guild_detect +1C479", "guild_spellmaker +1C14D", "guild_steal +1C56A"]
        } else {
            &["guild_buy +1C3CC", "guild_detect +1C479", "guild_steal +1C56A"]
        };
        if i == 0 {
            return self.guild_buy(tick);
        }
        if i == 1 {
            return self.guild_detect(tick);
        }
        if i == exit - 1 {
            return self.guild_steal(tick);
        }
        if caster && i == 2 {
            return self.spellmaker_open(tick);
        }
        let what = handlers.get(i).copied().unwrap_or("an option past the list");
        unported(&format!("the mages' guild's {what} (ACD.EXE)"));
        self.guild_menu_again(tick)
    }

    /// `+1C131`: DS:137F FFh, the stock written back (`+1C16D`), DS:13C9 FFh, the screen as it was
    /// (`+16DF3`, the presentation's) and the interface drawn again.
    fn guild_closed(&mut self) {
        self.town.service = crate::places::NO_SERVICE;
        // +1C16D: the stock's file: the minute (DS:05CC), the count, the records.
        if let Some(g) = self.guild.take() {
            let mut file = self.clock.minutes.to_le_bytes().to_vec();
            file.push(g.items.len() as u8);
            file.extend(g.items.iter().flatten());
            if let Err(e) = rrc_runtime::original::save(&g.file, &file) {
                unported(&format!("the mages' guild's stock written back: {e}"));
            }
        }
        self.screen_back();
    }
}

/// The data segment's place in the image.
const DS: u32 = 0x3BA00;
/// A spell's record's name (+34h) and cost (+32h); the book's bytes (the player's record's +367h, A0h: +407h on its
/// next field, a body's gold).
pub(crate) const SPELL_NAME: usize = 0x34;
pub(crate) const SPELL_COST: usize = 0x32;
/// The sheet's spellbook's page's picture (DS:5792, `charspel.img`).
pub(crate) const CHARSPEL: u32 = 0x5792;
const BOOK: usize = 0xA0;
/// The spell page's block (`+181E3`: 528h bytes, `+051E2`) in paragraphs with its header.
const PAGE_BLOCK: u32 = 0x54;
/// The heap's free paragraphs at the village's guild (guildspell's tick 29, DS:0157's chain): past what the spell
/// pages leave allocated (quirk guild_spell_page_leaks) the original's next allocation fails wherever it is.
const HEAP_FREE: u32 = 0x1992;

/// `+181E3`'s block (DS:A890), which +1CB2A never frees (quirk guild_spell_page_leaks): kept, its paragraphs counted
/// as the heap's for good; fixed, freed as the page closes. True past what the heap had free.
fn page_block_left(leaked: &mut u32) -> bool {
    if rrc_runtime::keeps("guild_spell_page_leaks") {
        *leaked = leaked.saturating_add(PAGE_BLOCK);
    }
    *leaked > HEAP_FREE
}

/// A block of `paragraphs` (its header's included) the original allocates and never frees, counted as the heap's for
/// good with the spell pages' (`heap_leaked`). True past what the heap had free.
pub(crate) fn heap_block_left(leaked: &mut u32, paragraphs: u32) -> bool {
    *leaked = leaked.saturating_add(paragraphs);
    *leaked > HEAP_FREE
}

/// `+1C347`: DS:7088's numbers ordered by `key`, as its exchange sort does (each place swapped with every later one
/// whose key is less than its own's then: not stable).
fn spells_sorted(spells: &mut [u8], key: impl Fn(u8) -> u16) {
    let n = spells.len();
    for i in 0..n.saturating_sub(1) {
        for j in i + 1..n {
            if key(spells[j]) < key(spells[i]) {
                spells.swap(i, j);
            }
        }
    }
}

/// `+184DD`: the page's element (+26h) 5, none, unless one of its effects (+29h, three, FFh none) is one DS:5458
/// marks, where a 5 is made 4.
pub(crate) fn elemental(page: &mut [u8]) {
    if page.len() < 0x2C {
        return;
    }
    let program = rrc_runtime::original::program();
    let marked = page[0x29..0x2C].iter().any(|&e| e != 0xFF && program.bytes(DS + 0x5458 + u32::from(e), 1)[0] != 0);
    if !marked {
        page[0x26] = 5;
    } else if page[0x26] == 5 {
        page[0x26] = 4;
    }
}

/// A text and where it is drawn: x, y.
type PlacedText = (u16, u16, Vec<u8>);

/// `+185D7`: each effect (+29h, three, FFh none) at x 12h from y 52h, 0Ah a line: its name (`+1865F`), then its
/// description's lines (`+186C7`), the text's number DS:5471's word by the effect, or past 31h the byte there at the
/// effect's kind (+2Ch). And the first byte of the last text made, which DS:1044 keeps.
fn spell_effects(page: &[u8]) -> (Vec<PlacedText>, Option<u8>) {
    let program = rrc_runtime::original::program();
    let byte = |at: usize| page.get(at).copied().unwrap_or(0);
    let (mut y, mut out, mut made) = (0x52u16, Vec::new(), None);
    for i in 0..3 {
        let e = byte(0x29 + i);
        if e == 0xFF {
            continue;
        }
        out.push((0x12, y, effect_name(page, i)));
        y = y.wrapping_add(0x0A);
        let mut index = program.u16s(DS + 0x5471 + 2 * u32::from(e), 1)[0];
        if index >= 0x32 {
            index = u16::from(program.bytes(DS + u32::from(index) + u32::from(byte(0x2C + i)), 1)[0]);
        }
        let lines = effect_text(page, i, index);
        if lines.is_empty() {
            unported("an effect's text of no lines: its drawing loop runs 65536 times (ACD.EXE+1864F)");
        }
        made = Some(lines.first().and_then(|line| line.first()).copied().unwrap_or(0));
        for line in lines {
            out.push((0x12, y, line));
            y = y.wrapping_add(0x0A);
        }
    }
    (out, made)
}

/// `+1865F`: an effect's name (DS:52C1's by its number); with a list of kinds (DS:5426's word by the number), a
/// space and its kind's (+2Ch); then for DS:563A's list, where the effect's +2Fh has a low nibble of 2, a space and
/// DS:55CD's by it; for DS:5652's, a space and DS:55CD's (kind 0) or DS:5561's by that nibble.
pub(crate) fn effect_name(page: &[u8], i: usize) -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let byte = |at: usize| page.get(at).copied().unwrap_or(0);
    let (e, kind, nibble) = (byte(0x29 + i), byte(0x2C + i), byte(0x2F + i) & 0x0F);
    let mut name = crate::texts::nth_text(DS + 0x52C1, usize::from(e)).into_bytes();
    let table = program.u16s(DS + 0x5426 + 2 * u32::from(e), 1)[0];
    if table == 0 {
        return name;
    }
    name.push(b' ');
    name.extend(crate::texts::nth_text(DS + u32::from(table), usize::from(kind)).bytes());
    let last = match table {
        0x563A if nibble == 2 => Some(0x55CD),
        0x5652 => Some(if kind == 0 { 0x55CD } else { 0x5561 }),
        _ => None,
    };
    if let Some(list) = last {
        name.push(b' ');
        name.extend(crate::texts::nth_text(DS + list, usize::from(nibble)).bytes());
    }
    name
}

/// `+186C7`: the effect's text `index` of `spellmkr.txt` (DS:5866): after a `#` whose two digits are it and the
/// line's end, up to the next `#`, each line's end a line (`\r` left out); `%` and a digit the word of the record at
/// 6 a digit and 2 the effect (DS:585B), `%a` DS:5873's, `%b` with the flags' (+27h) 100h "not" (DS:58A5), `%c`
/// the effect's kind's or attribute's name, `%e` DS:5898's or with 40h DS:589F's, past that DS:5875's or with 80h
/// DS:5888's; `%%` kept; then made (`+08D14`) into DS:1044 and cut at its lines' ends.
fn effect_text(page: &[u8], i: usize, index: u16) -> Vec<Vec<u8>> {
    use crate::status::Arg;
    let program = rrc_runtime::original::program();
    let name = crate::texts::name(program.bytes(DS + 0x5866, 13));
    let file = match rrc_runtime::original::file(&name) {
        Ok(f) => f,
        Err(e) => {
            unported(&format!("the spell maker's texts ({e})"));
            return Vec::new();
        }
    };
    let byte = |at: usize| page.get(at).copied().unwrap_or(0);
    let flags = u16::from_le_bytes([byte(0x27), byte(0x28)]);
    let mut at = 0;
    loop {
        let Some(p) = file.get(at..).and_then(|f| f.iter().position(|&b| b == b'#')) else {
            unported("an effect's text spellmkr.txt hasn't: +186DF reads past its end");
            return Vec::new();
        };
        let digits = file.get(at + p + 1..at + p + 3).unwrap_or(&[]);
        at += p + 3;
        let number = digits.iter().take_while(|d| d.is_ascii_digit()).fold(0u16, |n, &d| n * 10 + u16::from(d - b'0'));
        if number == index {
            break;
        }
    }
    at += 2;
    let (mut format, mut args) = (Vec::new(), Vec::new());
    let pointed = |offset: u16| crate::choice::text(DS + u32::from(offset));
    loop {
        let Some(&c) = file.get(at) else {
            unported("an effect's text without its closing # (spellmkr.txt)");
            break;
        };
        at += 1;
        match c {
            b'\n' => format.push(b'$'),
            b'\r' => {}
            b'#' => break,
            b'%' => {
                format.push(b'%');
                let Some(&c) = file.get(at) else { continue };
                at += 1;
                match c {
                    b'%' => format.push(b'%'),
                    _ if c < b'a' => {
                        let place = usize::from(c.wrapping_sub(b'0')) * 6 + 2 * i;
                        let word = page.get(place..place + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
                        let word = word.unwrap_or_else(|| {
                            unported("an effect's text's argument past the record's copy (DS:57E6 read on)");
                            0
                        });
                        format.push(b'd');
                        args.push(Arg::D(word as i16));
                    }
                    b'a' => {
                        format.push(b'd');
                        args.push(Arg::D(program.i16s(DS + 0x5873, 1)[0]));
                    }
                    b'b' if flags & 0x100 == 0 => {
                        // The `b` written over by the next character: the `%` before it stays, a format of its own.
                        unported("an effect's %b without the flags' 100h: the original's sprintf takes `%` and the next");
                    }
                    b'b' => {
                        format.push(b's');
                        args.push(Arg::S(pointed(0x58A5)));
                    }
                    b'c' => {
                        format.push(b's');
                        args.push(Arg::S(effect_kind(page, i)));
                    }
                    b'e' => {
                        format.push(b's');
                        args.push(Arg::S(pointed(if flags & 0x40 != 0 { 0x589F } else { 0x5898 })));
                    }
                    _ => {
                        format.push(b's');
                        args.push(Arg::S(pointed(if flags & 0x80 != 0 { 0x5888 } else { 0x5875 })));
                    }
                }
            }
            _ => format.push(c),
        }
    }
    let made = crate::status::sprintf(&format, &args);
    let mut lines: Vec<Vec<u8>> = made.split(|&b| b == b'$').map(<[u8]>::to_vec).collect();
    lines.pop();
    lines
}

/// `%c`'s name (`+187EC`): for DS:563A's list with the kind (+2Ch) 2, or DS:5652's, the effect's +2Fh's low nibble's
/// in DS:563A's (its high nibble 2), DS:5561's (3) or DS:55CD's; else the kind's in the effect's list (DS:5426's).
fn effect_kind(page: &[u8], i: usize) -> Vec<u8> {
    let program = rrc_runtime::original::program();
    let byte = |at: usize| page.get(at).copied().unwrap_or(0);
    let (e, kind, both) = (byte(0x29 + i), byte(0x2C + i), byte(0x2F + i));
    let table = program.u16s(DS + 0x5426 + 2 * u32::from(e), 1)[0];
    let (list, n) = if (table == 0x563A && kind == 2) || table == 0x5652 {
        let list = match (both >> 4) & 0x0F {
            2 => 0x563A,
            3 => 0x5561,
            _ => 0x55CD,
        };
        (list, both & 0x0F)
    } else {
        (table, kind)
    };
    crate::texts::nth_text(DS + u32::from(list), usize::from(n)).into_bytes()
}

/// DS:7149's handler a PICK ITEM's choice runs (`+1C417`): its index, 0 the potions, 1 the magic items, 2 the spells;
/// PICK ITEM "PS" (pick 2) takes Spells' 1 to the magic items' (quirk guild_spells_open_magic_items).
fn picked_handler(pick: usize, choice: usize) -> usize {
    if pick == 2 && choice == 1 && !rrc_runtime::keeps("guild_spells_open_magic_items") {
        2
    } else {
        choice
    }
}

#[cfg(test)]
mod tests {
    /// Quirk `guild_spell_page_leaks`: kept, each page's block stays the heap's (54h paragraphs a page, past the
    /// guild's free heap after 78); fixed, none is.
    #[test]
    fn a_spell_page_s_block_both_ways() {
        let mut leaked = 0;
        for _ in 0..77 {
            assert!(!super::page_block_left(&mut leaked));
        }
        assert!(super::page_block_left(&mut leaked));
        assert_eq!(leaked, 78 * 0x54);
        rrc_runtime::fix("guild_spell_page_leaks");
        let mut leaked = 0;
        assert!(!super::page_block_left(&mut leaked));
        assert_eq!(leaked, 0);
    }

    /// guildsoldout's S on PICK ITEM "PS" sends the original astray (quirk list_rows_none), so no tick shows it.
    #[test]
    fn spells_where_no_magic_items_are_both_ways() {
        assert_eq!(super::picked_handler(0, 1), 1, "PMS's M");
        assert_eq!(super::picked_handler(2, 0), 0, "PS's P");
        assert_eq!(super::picked_handler(2, 1), 1, "kept: PS's S, the magic items' handler");
        rrc_runtime::fix("guild_spells_open_magic_items");
        assert_eq!(super::picked_handler(2, 1), 2, "fixed: the spells'");
        assert_eq!(super::picked_handler(0, 2), 2, "PMS's S");
    }

    /// `+1C347`'s exchange sort: by key, the places swapped as it goes (not stable).
    #[test]
    fn the_spells_ordered_as_the_guild_orders_them() {
        let mut spells = [5, 3, 9, 1, 7];
        let keys = [0u16, 30, 0, 20, 0, 50, 0, 20, 0, 10];
        super::spells_sorted(&mut spells, |n| keys[usize::from(n)]);
        assert_eq!(spells, [9, 3, 7, 1, 5]);
    }
}
