//! The tavern (roadmap phase 5; notes/systems.md, "The tavern"): its keeper clicked runs `tavern_menu` (+1D27C).
//! Its set-up (`+1D952`) clears the room's state, checks the jobs (`+1A85E`: the taverns' jobs offered at this door,
//! `+1A890`, each offered in turn by `+1A9F9`, which runs twice: an offer's text (`+1BCB4` with AX 1) asks Yes or No in
//! a choice box), draws the keeper's level and margins (`+163E7`, `+16438`), and the menu opens (MENU OPTIONS, DS:723C:
//! Buy drinks, Get a room, Sneak, Rumors, Exit).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::jobs::{TAVERN_JOB, state};
use crate::{Arena, unported};

/// DS:137F while the tavern's screen runs (`+1D280`, and its set-up's `+1D95E`).
const TAVERN_SERVICE: u8 = 4;
/// MENU OPTIONS (DS:723C), its letters (DS:724D, "BGSRE") and its options (DS:7253); with a room had (DS:72B8,
/// "BRE"; DS:72BC).
const MENU_TITLE: u16 = 0x723C;
const MENU_LETTERS: u16 = 0x724D;
const MENU_OPTIONS: u16 = 0x7253;
const ROOM_LETTERS: u16 = 0x72B8;
const ROOM_OPTIONS: u16 = 0x72BC;
/// The template engine's Yes and No (DS:6E8F, "YN"; DS:6E92).
const YES_NO_LETTERS: u16 = 0x6E8F;
const YES_NO_OPTIONS: u16 = 0x6E92;
/// The clip the boxes are laid out in (the store's).
const CLIP: [u16; 4] = [0, 0, 319, 0x92];
/// The building's kind (DS:869B) a tavern is.
pub const TAVERN: u8 = 4;
/// The templates: the keeper's word before an offer (56h), the offer (57h + the kind), its refusal (5Bh), the
/// logbook's entry (27h + the kind, + 4D6h with 100h); the acceptance's is `job_offer_taken`'s.
const BEFORE_OFFER: u16 = 0x56;
const OFFER: u16 = 0x57;
const REFUSED: u16 = 0x5B;
const LOGGED: u16 = 0x27;

/// The rooms' list (`+17074` kind 0Ah: DS:505B's spec, DS:2892's five names), their prices (DS:28C3, a word each:
/// its low byte times the days), and the days' question (DS:739E).
const ROOM_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x505B };
/// The rooms' names (DS:2892's five), the list's title (DS:7351) and picture (DS:4FB1, `newpop.img`).
const ROOM_NAMES: u32 = 0x3BA00 + 0x2892;
const ROOMS_TITLE: u32 = 0x3BA00 + 0x7351;
const NEWPOP: u32 = 0x3BA00 + 0x4FB1;
/// Sneak into a Room: its question (DS:7379) and its success's message (DS:73C6).
const SNEAK_QUESTION: u16 = 0x7379;
const SNEAKED: u16 = 0x73C6;
const ROOM_PRICES: u32 = 0x3BA00 + 0x28C3;
/// Buy drinks' list (`+17074` kind 0Bh, DS:5006's spec, `newpop.img`), the drinks' names (DS:2112's 16) and prices in
/// gold (DS:21E8), a row's format (DS:7411), the text of the drink finished (DS:74AF), the drunk effect's factors on
/// the eight attributes (DS:7349), and the tavern's ten drinks as `+1D82D` lists them (DS:732F) and what follows.
const DRINK_LIST: crate::listbox::Spec = crate::listbox::Spec { at: 0x5006 };
const DRINK_NAMES: u32 = 0x3BA00 + 0x2112;
const DRINK_PRICES: u32 = 0x3BA00 + 0x21E8;
const DRINK_ROW: u32 = 0x3BA00 + 0x7411;
const DRINK_TEXT: u32 = 0x3BA00 + 0x74AF;
const DRINK_FACTORS: u32 = 0x3BA00 + 0x7349;
const DRINKS: u32 = 0x3BA00 + 0x732F;
/// `+15C2E`'s look for a message box: DS:102C's font, DS:1036's tiles (marble), colour 60h.
const MESSAGE_LOOK: (u32, crate::interface::Tiles, u8) = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);

/// Where the tavern's screens wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// A job's offer, Yes or No (`choice_wait`).
    #[default]
    Offer,
    /// MENU OPTIONS (`choice_wait`).
    Menu,
    /// The rooms' list (`list_wait`).
    RoomList,
    /// The drinks' list (`list_wait`).
    DrinkList,
    /// Rumors' Rumor Type (`choice_wait`).
    Rumor,
    /// The days typed (the editor's waits).
    RoomDays,
    /// The keeper's offer and the deal (`row_wait`).
    RoomOffer,
    RoomDeal,
    /// Sneak into a Room's question (`row_wait`).
    Sneak,
    /// The haggle's counter offer typed (the editor's waits).
    Counter,
    /// The keeper's counter, its row (`row_wait`).
    CounterRow,
    /// A text's page in the bar, "More" (`page_wait`).
    Page,
    /// The artifact's contact's offer, its row (`row_wait`).
    ContactOffer,
    /// The contact's farewell's last page: a click there (not a sync point), then the tavern's jobs.
    ContactLeft,
    /// The contact's deal's last page: a click there, then the map's dungeon (`+1E8EF`) and the tavern's jobs.
    ContactDeal,
    /// The contact met again (`+1E959`): his offer's row, `yesno.img` (`row_wait`).
    ContactAgain,
    /// The contact met again: his farewell's last page, a click there, then the tavern's jobs.
    ContactAgainLeft,
    /// The contact met again: his deal's last page, a click there, then the map's dungeon and the tavern's jobs.
    ContactAgainDeal,
    /// The contact's haggle: the player's counter offer typed (the editor's wait).
    ContactTyping,
    /// The contact's haggle: his counter's row (`row_wait`).
    ContactCounterRow,
    /// The contact's haggle: insulted, the last page's click, then asked again.
    ContactInsulted,
    /// The contact's haggle: he gives up, the last page's click, then his farewell again (quirk
    /// `contact_gives_up_twice`).
    ContactGaveUp,
    /// The contact's haggle: his farewell the second time, the last page's click, then the tavern's jobs.
    ContactGaveUpAgain,
}

impl Wait {
    fn sync(self, editor: Option<&crate::editor::Running>) -> &'static str {
        match self {
            Wait::Offer | Wait::Menu | Wait::Rumor => "choice_wait",
            Wait::RoomList | Wait::DrinkList => "list_wait",
            Wait::RoomDays | Wait::Counter | Wait::ContactTyping => editor.map_or("key", |r| r.wait.sync()),
            Wait::RoomOffer
            | Wait::RoomDeal
            | Wait::Sneak
            | Wait::CounterRow
            | Wait::ContactOffer
            | Wait::ContactAgain
            | Wait::ContactCounterRow => "row_wait",
            Wait::Page => "page_wait",
            Wait::ContactLeft
            | Wait::ContactDeal
            | Wait::ContactAgainLeft
            | Wait::ContactAgainDeal
            | Wait::ContactInsulted
            | Wait::ContactGaveUp
            | Wait::ContactGaveUpAgain => "page_wait",
        }
    }
}

/// The tavern while its screens run: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tavern {
    pub wait: Wait,
    /// DS:6CA2's queue (`+1B66C`, DS:0AB0 its count): the jobs offered here and the jobs done here.
    #[serde(default)]
    pub queue: Vec<crate::jobs::Queued>,
    /// The job offered (DS:0F72), and the `+1A9F9`s still to run after it (2 in all).
    pub offered: usize,
    pub runs_left: u8,
    /// Where the job offered goes (DS:1254) and its dungeon's number (DS:126C), while its offer waits.
    #[serde(default)]
    pub to: u16,
    #[serde(default)]
    pub dungeon: u16,
    /// DS:13CC, DS:13CA and DS:13CB: the keeper's level and margins.
    pub level: u8,
    pub margins: [u8; 2],
    /// The offer's box (its title the offer's text, which lays out its options).
    #[serde(default)]
    pub offer_box: Option<ChoiceBox>,
    /// `moved_position` as `+1B691` found it (the place's own while the offer's text runs).
    #[serde(default)]
    pub kept_moved: (u16, u16),
    /// DS:8A56 as the running `+1A9F9` found it: 0 while it runs, put back at its end (`+1AC95`).
    #[serde(default)]
    pub kept_done: u8,
    /// The draws the artifact's contact met again made from the file's bytes (`+1E959`, quirk
    /// `contact_again_draw_astray`): the pool's offset and count in the file moved by each.
    #[serde(default)]
    pub again_draws: u16,
    /// A text's pages in the bar not shown yet (`+167C8`), and the wait after its last (its row's).
    #[serde(default)]
    pub pages: Vec<Vec<Vec<u8>>>,
    #[serde(default)]
    pub after_pages: Wait,
    /// Renting: the room chosen (DS:13C8), the days (DS:12BD), the price (DS:1391), the days' editor running, the
    /// list's own state and `button_flags` as `+17074` found it.
    #[serde(default)]
    pub room: u8,
    #[serde(default)]
    pub days: u8,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub editor: Option<crate::editor::Running>,
    #[serde(default)]
    pub list: crate::listbox::ListBox,
    #[serde(default)]
    pub button_flags: u8,
    /// Buy drinks: the tavern's ten drinks (DS:732F, `+1D82D`), by their numbers.
    #[serde(default)]
    pub drinks: Vec<u8>,
    /// The haggle under way (`crate::haggle`).
    #[serde(default)]
    pub haggle: Option<crate::haggle::Haggle>,
}

/// A tavern's room as the player has it: DS:12BE (rented now), DS:12BD the days, DS:1019 its hours left (mapped),
/// DS:12CA its end; `+1DA55` clears them as a tavern's menu opens. Its file read is DS:12BC (`Arena::loot_kind`,
/// which other routines write too).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub rented: bool,
    pub days: u8,
    pub hours: u16,
    pub end: u32,
    /// The port's own, for quirk room_rest_bonus_last_list fixed: the last room taken (DS:2892's), by its end. A
    /// room's file doesn't say which it is.
    #[serde(default)]
    pub bed: Option<(u32, u8)>,
}

/// The DOS handle `namechnk.dat` opens as (`+06B22`), which `+1214B` leaves in BX: the runs' (2).
const NAMES_HANDLE: u32 = 2;

/// The rooms' list's rows' height: DS:1026's font's (`+17135` makes it current in a tavern).
/// The drinks' list's rows' height: DS:102C's font's (`+1D4C9` makes it current).
fn drink_row() -> u8 {
    crate::interface::Font::named(crate::sheet_page::FONT).byte(0)
}

fn room_row() -> u8 {
    crate::interface::Font::named(crate::choice::FONT).byte(0)
}

/// MENU OPTIONS' box: with a room had, its own letters and options.
fn menu_box(room: bool) -> ChoiceBox {
    let (letters, options) = if room { (ROOM_LETTERS, ROOM_OPTIONS) } else { (MENU_LETTERS, MENU_OPTIONS) };
    ChoiceBox::in_program(MENU_TITLE, letters, options, CLIP, crate::interface::MARBLE)
}

/// A template's text as the title of a Yes or No box (`+1BE3A`), in the font `+1BCB4` made current (DS:102C's,
/// `+1BDDE`: `choice_box` keeps the current one) and DS:9288 60h (`+1BE40`).
fn yes_no(title: Vec<u8>) -> ChoiceBox {
    let mut b = ChoiceBox::in_program(MENU_TITLE, YES_NO_LETTERS, YES_NO_OPTIONS, CLIP, crate::interface::MARBLE);
    b.title = title;
    b.font = crate::sheet_page::FONT;
    b.colour = 0x60;
    b
}

impl Arena {
    /// A service's screen (`+164A0` with DS:12EB's menuscrn.img: drawn at its place, no palette) and its name's banner
    /// (`+1653F`): the presentation's.
    ///
    /// `+1653F` measures the name in font_c.dat (`+066F2`) into DS:12BC's word: its low byte is `loot_kind`'s (the
    /// high, DS:12BD, the room's days', isn't kept).
    pub(crate) fn service_screen(&mut self, name: Vec<u8>) {
        self.loot_kind = crate::interface::Font::named(0x3BA00 + 0x4B03).width(&name) as u8;
        let file = crate::texts::name(rrc_runtime::original::program().bytes(0x3BA00 + 0x12EB, 13));
        self.drawn.extend([crate::drawn::Drawn::Picture(file, 0x10), crate::drawn::Drawn::Banner(name)]);
    }

    /// `+16DD6`: the buffer kept (`+0A69E`, the presentation's), the clip the screen's (`+09A98`), left so: the next
    /// pass's view_clip keeps it, and a box the world's pass centres on the clip before the interface is drawn
    /// again (a job's end at the day's turn) is centred on the screen.
    pub(crate) fn screen_kept(&mut self) {
        self.drawn.push(crate::drawn::Drawn::KeepScreen);
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
    }

    /// `+16DF3`: the buffer kept put back (`+0A7A0`) and copied to the screen (`+09466`), the clip the screen's, the
    /// interface drawn again (DS:0D39 | 80h).
    pub(crate) fn screen_back(&mut self) {
        self.drawn.extend([crate::drawn::Drawn::ScreenBack, crate::drawn::Drawn::Copied]);
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.interface.stale = true;
    }

    /// `tavern_menu` (+1D27C): DS:137F 4; with enemies active (DS:0FFB) or DS:680F, closed at once; else the rooms' files of the town
    /// (`+1D9F1`), the screen kept (`+16DD6`), the set-up (`+1D952`) with its jobs, to the offer's or the menu's wait.
    /// True when it waits.
    pub(crate) fn tavern_menu(&mut self, tick: &Tick) -> bool {
        self.town.service = TAVERN_SERVICE;
        if self.counts.enemies != 0 || self.crime.timer != 0 {
            // +1D312: the room's file by the hours left as they are, DS:137F FFh, the screen kept last put back.
            self.tavern_closed();
            return false;
        }
        self.rooms_cleared();
        self.screen_kept();
        // +1DA55: the room's state none; wait_buttons_up; the keeper's picture and name (+164A0, +1DA6A: the
        // presentation's, `%nt`'s own seed).
        self.tavern = Some(crate::tavern::Tavern::default());
        self.room.end = 0;
        self.room.hours = 0;
        self.room.rented = false;
        self.buttons_let_go(tick);
        // +1D958: the screen (menuscrn.img, DS:12EB, `+164A0`) and the tavern's name ("%nt ", `+1DA6A`) over it.
        let name = self.codes_filled(tick, b"%nt ", &crate::codes::Codes::default());
        self.service_screen(name);
        // +1E817: the artifact's contact, here.
        if self.contact_met(tick) {
            return true;
        }
        self.tavern_jobs(tick)
    }

    /// `+1D958`'s `+1A85E` on: the jobs here, offered and done, then the menu. True when it waits.
    pub(crate) fn tavern_jobs(&mut self, tick: &Tick) -> bool {
        // +1A85E: DS:0AB0 0; unless player_state & 4000h, the jobs offered at this door (+1A890), the taken ones done
        // here (+1A8D9), then +1A9F9; +1D952 runs +1A9F9 once more.
        let door = (self.town.door & 0xFF00) | ((self.town.door & 0xFF) >> 1);
        self.jobs_queued(0);
        let mut queue = Vec::new();
        let mut runs = 1;
        if self.player.state & 0x4000 == 0 {
            for i in 0..4 {
                let r = &self.jobs.tavern[i * TAVERN_JOB..(i + 1) * TAVERN_JOB];
                if state(r) == 2 && u16::from_le_bytes([r[0x10], r[0x11]]) == door {
                    let kind = (u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9;
                    // +1A8A8: DS:0F72 it.
                    self.jobs.record = crate::jobs::record_of(false, i);
                    queue.push(crate::jobs::Queued { key: (OFFER + kind) as u8, palace: false, job: i });
                }
            }
            self.jobs_done_here(&mut queue);
            self.jobs_queued(queue.len());
            runs = 2;
        }
        if let Some(t) = &mut self.tavern {
            t.queue = queue;
            t.runs_left = runs;
        }
        self.tavern_offers(tick)
    }

    /// The `+1A9F9`s left: each the last job offered (DS:0AB0 one less) offered: the keeper's word first (`+1B5D6`
    /// with 56h), then its offer (57h + its kind, `+1BCB4` with AX 1: a Yes or No); with none, nothing. When all have
    /// run, `+1D96F` on. True when a box waits.
    fn tavern_offers(&mut self, tick: &Tick) -> bool {
        loop {
            let Some(t) = &mut self.tavern else { return false };
            if t.runs_left == 0 {
                break;
            }
            t.runs_left -= 1;
            self.jobs_unqueued();
            let Some(t) = &mut self.tavern else { return false };
            // +1A9F9: DS:8A56 kept and 0 while it runs.
            t.kept_done = std::mem::replace(&mut self.jobs.done_kept, 0);
            let Some(q) = t.queue.pop() else {
                self.jobs.done_kept = t.kept_done;
                continue;
            };
            let job = q.job;
            // +1AA66: DS:0F72 the record taken off the queue.
            self.jobs.record = crate::jobs::record_of(q.palace, job);
            t.offered = job;
            if q.key & 0x80 != 0 {
                // +1AC82: a job done's text (its key negated back, `+1B5D6`), this run's end.
                self.job_message(tick, u16::from(q.key.wrapping_neg()), q.palace, job);
                self.run_ended();
                continue;
            }
            self.job_text_boxed(tick, BEFORE_OFFER);
            // +1AAA2 to +1AB52 (`job_offer_set_up`, as a palace's): a tavern's job is made with the flags' 100h and
            // going to a tavern, a store, a temple or a guild (`+1B6A4`, `+1B728`), so its other paths take a record
            // a save left otherwise.
            let (to, dungeon) = self.job_offer_set_up(tick, false, job);
            if let Some(t) = &mut self.tavern {
                t.to = to;
                t.dungeon = dungeon;
            }
            let r = &self.jobs.tavern[job * TAVERN_JOB..(job + 1) * TAVERN_JOB];
            let kind = (u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9;
            // +1AB56: DS:137A the offer's key; +1B691: moved_position the place's (its record's +26h and +28h << 7)
            // while the text runs, then back.
            self.set_template_key(OFFER + kind);
            let kept = (self.moved.x, self.moved.y);
            (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
            if let Some(t) = &mut self.tavern {
                t.kept_moved = kept;
            }
            let variant = self.template_variant(OFFER + kind);
            let codes = self.offered_codes();
            let text = self.template_filled(tick, &variant, &codes, 0x3C);
            let b = yes_no(text);
            if !self.open_choice(tick, &b) {
                self.run_ended();
                continue;
            }
            if let Some(t) = &mut self.tavern {
                t.wait = Wait::Offer;
                t.offer_box = Some(b);
            }
            return !self.tavern_poll(tick, Wait::Offer, true);
        }
        self.tavern_set_up(tick)
    }

    /// The codes' context of the job offered (DS:0F72's record).
    fn offered_codes(&self) -> crate::codes::Codes {
        self.job_codes(false, self.tavern.as_ref().map_or(0, |t| t.offered))
    }

    /// `+1B5D6`: DS:137E 0, DS:137A the key, its template's text (`+1BCB4` with AX 2, DS:101C 0: a variant drawn,
    /// its codes filled, lines of 60) in a message box.
    fn job_text_boxed(&mut self, tick: &Tick, key: u16) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = self.offered_codes();
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        self.texts_made(&text);
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        self.boxed_message(tick, text, look);
    }

    /// An offer answered: Yes (`+1AB8D`): `job_offer_taken` (an escort's companion joins, a dungeon's marked, the
    /// acceptance's key), the keeper's word (`+1BCAC`), the logbook's entry (27h + the kind + 4D6h with 100h,
    /// `+27E3A`), the job taken (its state 1); else (`+1AC63`) its state 0 and the keeper's word (5Bh). Then the
    /// `+1A9F9`s left.
    fn job_offer_answered(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let Some(job) = self.tavern.as_ref().map(|t| t.offered) else { return false };
        // +1AB7F: moved_position back.
        if let Some(t) = &self.tavern {
            (self.moved.x, self.moved.y) = t.kept_moved;
        }
        let at = job * TAVERN_JOB;
        let flags = u16::from_le_bytes([self.jobs.tavern[at + 4], self.jobs.tavern[at + 5]]);
        if choice == Some(0) {
            let kind = (flags & 0xE00) >> 9;
            // +1AB8D to +1ABF1 (`job_offer_taken`, as a palace's).
            let (to, dungeon) = self.tavern.as_ref().map_or((0, 0), |t| (t.to, t.dungeon));
            let accepted = self.job_offer_taken(false, job, to, dungeon);
            // +1AC11: `+1BCAC` with AX 0: the text made in DS:9A9E, not DS:1044.
            let first = self.texts_first;
            self.job_text_boxed(tick, accepted);
            self.texts_first = first;
            let logged = LOGGED + kind + if flags & 0x100 != 0 { 0x4D6 } else { 0 };
            self.set_template_key(logged);
            // +1AC2B: `moved_position` the location's place on its province's map (+1B691: x and y << 7) while the
            // entry's text is made (`+1BCB4` with AX 2, DS:101C 0: `%di` measures from it), then put back.
            let kept = (self.moved.x, self.moved.y);
            (self.moved.x, self.moved.y) = (self.location.x << 7, self.location.y << 7);
            let variant = self.template_variant(logged);
            let codes = self.offered_codes();
            let text = self.template_filled(tick, &variant, &codes, 0x3C);
            (self.moved.x, self.moved.y) = kept;
            // +1AC47: the entry added to the log (`+27E3A`).
            self.logbook_add(&text);
            let v = (flags & 0xFF3F) | 0x40;
            self.jobs.tavern[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
        } else {
            let v = flags & 0xFF3F;
            self.jobs.tavern[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
            self.job_text_boxed(tick, REFUSED);
        }
        self.run_ended();
        self.tavern_offers(tick)
    }

    /// `+1A9F9`'s end (`+1AC95`): DS:8A56 put back as the run found it.
    fn run_ended(&mut self) {
        if let Some(t) = &self.tavern {
            self.jobs.done_kept = t.kept_done;
        }
    }

    /// `+1D96F` on: the keeper's level and margins (`+163E7`, `+16438`), DS:13C9 by the holiday (`+1638A`), the room's
    /// file (`+1D98C`: not ported, none), then MENU OPTIONS (`+1D2A1`: the buttons let go, the pointer, the box).
    /// True when it waits.
    fn tavern_set_up(&mut self, tick: &Tick) -> bool {
        let level = crate::store::stock_level(&mut self.random, self.location.kind);
        self.scratch_level = level;
        let margins = crate::store::stock_margins(&mut self.random, TAVERN, level);
        self.room_file_read();
        if let Some(t) = &mut self.tavern {
            t.level = level;
            t.margins = margins;
        }
        self.haggle_margins = margins;
        self.tavern_menu_again(tick)
    }

    /// `+1D2A1`: the mouse updated (`+08FC4`), the pointer drawn into the buffer, the buffer copied and the pointer
    /// taken off (`+077EC`, `+09466`, `+0541E`), MENU OPTIONS. True when it waits.
    fn tavern_menu_again(&mut self, tick: &Tick) -> bool {
        self.mouse.update(&mut self.movement.buttons, tick);
        self.pointer_polled();
        let room = self.room.rented || self.loot_kind != 0;
        if !self.open_choice(tick, &menu_box(room)) {
            self.tavern_closed();
            return false;
        }
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::Menu;
        }
        !self.tavern_poll(tick, Wait::Menu, true)
    }

    /// The sync point of the tavern's wait.
    pub(crate) fn tavern_waits_at(&self) -> &'static str {
        self.paged_or(self.tavern.as_ref().map_or("choice_wait", |t| {
            let haggle = t.haggle.as_ref().and_then(|h| h.editor.as_ref());
            t.wait.sync(if matches!(t.wait, Wait::Counter | Wait::ContactTyping) { haggle } else { t.editor.as_ref() })
        }))
    }

    /// A tick at the tavern's wait. True when it closed.
    pub(crate) fn tavern_tick(&mut self, tick: &Tick) -> bool {
        let Some(t) = &self.tavern else {
            unported("a wait in a tavern's screen the port didn't open (a transplant into it)");
            return false;
        };
        self.tavern_poll(tick, t.wait, false)
    }

    /// The tavern's waits from their wait on: reached in the pass (`arrived`), a wait is the next tick if the hit
    /// counts; else polled, and on. True when the tavern closed.
    pub(crate) fn tavern_poll(&mut self, tick: &Tick, wait: Wait, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut sync = self.tavern_waits_at();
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
                    // The pages done: the tavern's own wait, its polls counted anew.
                    let Some(t) = &self.tavern else { return true };
                    return self.tavern_poll(tick, t.wait, true);
                }
                continue;
            }
            match wait {
                Wait::RoomList => {
                    let Some(t) = &mut self.tavern else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    let row = self.list_poll(tick, ROOM_LIST, room_row());
                    let Some(t) = &mut self.tavern else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    if let Some(row) = row {
                        return !self.room_chosen(tick, row);
                    }
                }
                Wait::Rumor => {
                    if let Some(choice) = self.choice_poll(tick, &crate::talk::rumor_box()) {
                        return !self.tavern_rumor_chosen(tick, choice);
                    }
                }
                Wait::DrinkList => {
                    let Some(t) = &mut self.tavern else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    let row = self.list_poll(tick, DRINK_LIST, drink_row());
                    let Some(t) = &mut self.tavern else { return true };
                    std::mem::swap(&mut self.list, &mut t.list);
                    if let Some(row) = row {
                        return !self.drink_chosen(tick, row);
                    }
                }
                Wait::RoomDays => {
                    let Some(mut running) = self.tavern.as_mut().and_then(|t| t.editor.take()) else { return true };
                    let polled_editor = self.edit_poll(tick, &mut running);
                    let new_sync = running.wait.sync();
                    let text = running.editor.text().to_vec();
                    if let Some(t) = &mut self.tavern {
                        t.editor = Some(running);
                    }
                    if let crate::editor::Polled::Ended(_) = polled_editor {
                        if let Some(t) = &mut self.tavern {
                            t.editor = None;
                        }
                        return !self.days_typed(tick, &text);
                    }
                    if new_sync != sync {
                        sync = new_sync;
                        polled = 0;
                        passed = 0;
                    }
                }
                Wait::RoomOffer => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.room_offer_answered(tick, button);
                    }
                }
                Wait::RoomDeal => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.room_deal_answered(tick, button);
                    }
                }
                Wait::Sneak => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.sneak_answered(tick, button);
                    }
                }
                Wait::Counter => {
                    let Some(mut h) = self.tavern.as_mut().and_then(|t| t.haggle.take()) else { return true };
                    let (keeper, room) = self.room_haggle_names();
                    let step = self.counter_poll(tick, &mut h, "TAVERN.DAT", (&keeper, &room));
                    let new_sync = h.editor.as_ref().map_or(sync, |r| r.wait.sync());
                    match step {
                        None => {
                            if let Some(t) = &mut self.tavern {
                                t.haggle = Some(h);
                            }
                            if new_sync != sync {
                                sync = new_sync;
                                polled = 0;
                                passed = 0;
                            }
                        }
                        Some(step) => return !self.tavern_haggled(tick, h, step),
                    }
                }
                Wait::Page => {
                    if self.page_poll(tick) {
                        return !self.page_next(tick);
                    }
                }
                // Never waited at: its last page's click is the pass's own.
                Wait::ContactLeft
                | Wait::ContactDeal
                | Wait::ContactAgainLeft
                | Wait::ContactAgainDeal
                | Wait::ContactInsulted
                | Wait::ContactGaveUp
                | Wait::ContactGaveUpAgain => return true,
                Wait::ContactTyping => {
                    let Some(mut h) = self.tavern.as_mut().and_then(|t| t.haggle.take()) else { return true };
                    let step = self.counter_poll(tick, &mut h, "ARTFACT1.DAT", (&[], &[]));
                    let new_sync = h.editor.as_ref().map_or(sync, |r| r.wait.sync());
                    match step {
                        None => {
                            if let Some(t) = &mut self.tavern {
                                t.haggle = Some(h);
                            }
                            if new_sync != sync {
                                sync = new_sync;
                                polled = 0;
                                passed = 0;
                            }
                        }
                        Some(step) => return !self.contact_haggled(tick, h, step),
                    }
                }
                Wait::ContactCounterRow => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.contact_counter_answered(tick, button);
                    }
                }
                Wait::ContactOffer => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.contact_offer_answered(tick, button);
                    }
                }
                Wait::ContactAgain => {
                    if let Some(button) = self.row_poll(tick) {
                        return !self.contact_again_answered(tick, button);
                    }
                }
                Wait::CounterRow => {
                    if let Some(button) = self.row_poll(tick) {
                        let Some(mut h) = self.tavern.as_mut().and_then(|t| t.haggle.take()) else { return true };
                        let step = self.counter_answered(tick, &mut h, button);
                        return !self.tavern_haggled(tick, h, step);
                    }
                }
                Wait::Offer => {
                    let Some(b) = self.tavern.as_ref().and_then(|t| t.offer_box.clone()) else { return true };
                    if let Some(choice) = self.choice_poll(tick, &b) {
                        return !self.job_offer_answered(tick, choice);
                    }
                }
                Wait::Menu => {
                    let room = self.room.rented || self.loot_kind != 0;
                    if let Some(choice) = self.choice_poll(tick, &menu_box(room)) {
                        return !self.tavern_menu_chosen(tick, choice, room);
                    }
                }
            }
        }
    }

    /// MENU OPTIONS answered: Esc or Exit closes the tavern; Buy drinks, Get a room, Sneak into a Room, Rumors. True
    /// while it runs.
    fn tavern_menu_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice, room: bool) -> bool {
        let exit = if room { 2 } else { 4 };
        match choice {
            None => !self.tavern_closed(),
            Some(i) if i == exit => !self.tavern_closed(),
            Some(1) if !room => self.room_get(tick),
            Some(0) => self.drinks_offered(tick),
            Some(3) if !room => self.tavern_rumors(tick),
            Some(1) if room => self.tavern_rumors(tick),
            Some(2) if !room => self.sneak(tick),
            Some(_) => {
                unported("a tavern's menu choice past its options (ACD.EXE+1D2D8)");
                !self.tavern_closed()
            }
        }
    }

    /// Sneak into a Room (`+1D5D9`): `yesno.img` (`+164CE`), "Are you trying to sneak into a room?" (DS:7379) in the
    /// bar and its row (`+167C8` with DS:13D3 1). True while it runs.
    fn sneak(&mut self, tick: &Tick) -> bool {
        self.row_picture(0x132F);
        self.bar_lines(tick, &Arena::ds_text(SNEAK_QUESTION));
        self.row_opened(tick);
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::Sneak;
        }
        !self.tavern_poll(tick, Wait::Sneak, true)
    }

    /// The question answered (`+167C8`'s end, the bar back): but YES, the menu; YES, the chance against the keeper's
    /// level (DS:13CC, `+16D39`): a roll of 100 at most gets in (`+1D62A`); else the thief failed
    /// (`theft::theft_failed`), caught: the tavern closed (`+1D623`'s carry). True while it runs.
    fn sneak_answered(&mut self, tick: &Tick, button: u16) -> bool {
        self.bar_back_let_go(tick);
        if button != 0 {
            return self.tavern_menu_again(tick);
        }
        let level = self.tavern.as_ref().map_or(0, |t| t.level);
        let chance = crate::clicks::skill_chance(&self.player.record, level, &mut self.drawn);
        if self.random.percent() <= chance as u16 {
            self.sneaked(tick);
            return self.tavern_menu_again(tick);
        }
        if self.theft_failed(tick, chance) {
            return !self.tavern_closed();
        }
        self.tavern_menu_again(tick)
    }

    /// `+1D62A`: a room drawn among the five (DS:13C8), rented (DS:12BE 1) for a day (DS:12BD 1), its end a day's
    /// minutes (in a word) past now (DS:12CA); its hours (DS:1019) the end's low word, not 24 (quirk
    /// `sneak_room_hours_from_end`; fixed, 24); its file written (`+1D3D1`); "You successfully got into a room...
    /// The %s is yours for the next 24 hours." (DS:73C6, the room's name from DS:2892) in a message box (DS:102C's
    /// font, `+1730C`).
    fn sneaked(&mut self, tick: &Tick) {
        let room = self.random.range(0, 5) as u8;
        self.resting.room = room;
        self.room.rented = true;
        self.room.days = 1;
        let end = (u32::from(self.room.days) * 0x5A0 & 0xFFFF).wrapping_add(self.clock.minutes);
        self.room.end = end;
        self.room.bed = Some((end, room));
        self.room.hours = if rrc_runtime::keeps("sneak_room_hours_from_end") { end as u16 } else { 24 };
        self.room_file_written();
        let name = crate::texts::nth_text(ROOM_NAMES, usize::from(room)).into_bytes();
        let text = crate::status::sprintf(&Arena::ds_text(SNEAKED), &[crate::status::Arg::S(name)]);
        self.boxed_message(tick, text, (crate::interface::MENU_FONT, crate::interface::MARBLE, 0x60));
    }

    /// Get a room (`+1D5CB`): the bar kept and the gold shown in it (`+178CC`, `+16D9C`, `gold_shown`), then
    /// `+1D691`: DS:12C6 0, the rooms' list (`+17074` kind 0Ah, DS:2892's five, DS:505B's spec). True while it runs.
    fn room_get(&mut self, tick: &Tick) -> bool {
        self.gold_shown();
        let Some(t) = &mut self.tavern else { return false };
        t.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut t.list);
        self.list.texts = (0..5).map(|n| crate::texts::nth_text(ROOM_NAMES, n).into_bytes()).collect();
        self.list.font = crate::choice::FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        // +17135, kind 0Ah (DS:137F 4: DS:1026's font throughout): the buffer kept whole, `newpop.img` (DS:4FB1) into
        // it with no palette, the title (DS:7351) centred on (A0h, 1Fh) in colour 60h, the buffer copied.
        let program = rrc_runtime::original::program();
        self.drawn.extend([
            crate::drawn::Drawn::KeepBuffer,
            crate::drawn::Drawn::Picture(crate::texts::name(program.bytes(NEWPOP, 13)), 0x14),
            crate::drawn::Drawn::Centred {
                font: crate::choice::FONT,
                text: crate::choice::text(ROOMS_TITLE),
                x: 0xA0,
                y: 0x1F,
                colour: 0x60,
            },
            crate::drawn::Drawn::Copied,
        ]);
        self.open_list(tick, ROOM_LIST, 5, room_row());
        let Some(t) = &mut self.tavern else { return false };
        std::mem::swap(&mut self.list, &mut t.list);
        t.wait = Wait::RoomList;
        !self.tavern_poll(tick, Wait::RoomList, true)
    }

    /// The room chosen (DS:13C8), the bar back (`+17900`); none, the menu again. On the holiday with a free price
    /// (`+163AB`), 24 hours for nothing (DS:74FB's box); else the days' question (DS:739E in the bar, `+167C8` with
    /// DS:13D3 2: the text editor at 22h, 2 characters at most, DS:12C6 empty). True while it runs.
    fn room_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        // +172E0: the buffer put back as +17074 kept it.
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        let Some(t) = &mut self.tavern else { return false };
        self.buttons.flags = t.button_flags;
        // +1D6A9: DS:13C8 the row's low byte, none's the last's.
        self.resting.room = crate::listbox::row_low(row, 5);
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE {
            return self.tavern_menu_again(tick);
        }
        let row = self.resting.room;
        if let Some(t) = &mut self.tavern {
            t.room = row;
        }
        // +1D6B7: on the tavern's holiday (DS:13C9 1), 100 at its factor (`+163AB` with 3); nothing, a day of 24
        // hours for nothing (+1D6CF).
        if self.tavern_holiday() && self.holiday_room_price(0x64) == 0 {
            self.room.days = 1;
            self.room.hours = 0x18;
            return self.room_free(tick, 0);
        }
        self.days_asked(tick)
    }

    /// `+163AB` with 3 on the tavern's holiday: the price times the room's factor (DS:3353's entry, +3), / 4, at least
    /// 1 where the factor isn't 0. Of the taverns' holidays (0, 2 and 9) the second's factor is 0, the others' 4.
    fn holiday_room_price(&self, price: u32) -> u32 {
        let Some(h) = crate::places::holiday(self.clock.minutes) else { return price };
        let factor = u32::from(rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h) + 3, 1)[0]);
        let v = price.wrapping_mul(factor) >> 2;
        if v == 0 && factor != 0 { 1 } else { v }
    }

    /// `+1D756`: a room for nothing: "Today you can have the room of your choice free of charge for the next 24
    /// hours." (DS:74FB) in a message box (+15C2E's look, `+1730C`), the price (0) paid, DS:12BE 1, the room's end
    /// (the days times 1440 from now) and its file written (`+1D3D1`, twice: `+1D5D4` again); the menu again. True
    /// while it runs.
    fn room_free(&mut self, tick: &Tick, price: u32) -> bool {
        self.boxed_message(tick, Arena::ds_text(0x74FB), MESSAGE_LOOK);
        self.player.gold = self.player.gold.wrapping_sub(price);
        self.room.end = u32::from(self.room.days) * 0x5A0 + self.clock.minutes;
        self.room.bed = self.tavern.as_ref().map(|t| (self.room.end, t.room));
        self.room.rented = true;
        self.room_file_written();
        self.room_file_written();
        self.tavern_menu_again(tick)
    }

    /// Buy drinks (`+1D4C3`): the bar kept and the gold shown (`+178CC`, `+16D9C`), DS:102C's font made current (the
    /// presentation's), the tavern's drinks (`+1D82D`) in `+17074`'s list (kind 0Bh: the buffer kept, `newpop.img`
    /// into it, no palette), ten rows. True while it runs.
    fn drinks_offered(&mut self, tick: &Tick) -> bool {
        self.gold_shown();
        let (drinks, rows) = self.drinks_made();
        let Some(t) = &mut self.tavern else { return false };
        t.drinks = drinks;
        t.button_flags = self.buttons.flags;
        self.buttons.flags = 0;
        std::mem::swap(&mut self.list, &mut t.list);
        self.list.texts = rows;
        self.list.font = crate::sheet_page::FONT;
        self.list.colours = [0xFD, 0, 0xF9, 0xF2, 0xF5];
        let picture = crate::texts::name(rrc_runtime::original::program().bytes(NEWPOP, 13));
        self.drawn.extend([crate::drawn::Drawn::KeepBuffer, crate::drawn::Drawn::Picture(picture, 0x14)]);
        self.open_list(tick, DRINK_LIST, 10, drink_row());
        let Some(t) = &mut self.tavern else { return false };
        std::mem::swap(&mut self.list, &mut t.list);
        t.wait = Wait::DrinkList;
        !self.tavern_poll(tick, Wait::DrinkList, true)
    }

    /// `+1D82D`: the tavern's ten drinks, the same at each visit: `random_seed` the place on the door's entry in the
    /// town's taverns (`+157F1`), put back after; each drawn below 16 (`+06EEA`) and again while `+1D93F` finds it
    /// drawn already among DS:9302's ten (scanned to the first zero byte, so never Beer, drink 0: quirk
    /// `drinks_beer_listed_again`). A row each from DS:1045 on (DS:7411's "\t200%u gp\n%s": its price, on the holiday
    /// its factor, `+163AB` with 2; its name, DS:2112's); DS:1391 is left the last's price.
    fn drinks_made(&mut self) -> (Vec<u8>, Vec<Vec<u8>>) {
        use crate::status::{Arg, sprintf};
        let lists = &self.town.lists;
        let entry = crate::codes::door_entry(lists, &lists.taverns, lists.tavern_count, self.town.door);
        let kept = self.random.seed;
        self.random.seed = u32::from_le_bytes(entry);
        let beer_again = rrc_runtime::keeps("drinks_beer_listed_again");
        let format = crate::choice::text(DRINK_ROW);
        let (mut drinks, mut drawn, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..10 {
            let drink = loop {
                let d = self.random.range(0, 16) as u8;
                if drawn.contains(&d) {
                    continue;
                }
                if d != 0 || !beer_again {
                    drawn.push(d);
                }
                break d;
            };
            drinks.push(drink);
            let price = self.drink_price(drink);
            let name = crate::texts::nth_text(DRINK_NAMES, usize::from(drink)).into_bytes();
            rows.push(sprintf(&format, &[Arg::U(price as u16), Arg::S(name)]));
            if let Some(t) = &mut self.tavern {
                t.price = price;
            }
        }
        self.random.seed = kept;
        // +1D83F: DS:1044's 64h words cleared, the rows from DS:1045 on.
        self.texts_first = 0;
        (drinks, rows)
    }

    /// A drink's price (DS:21E8), on the taverns' holiday its factor (`+163AB` with 2: the holiday's entry's +2 over
    /// 4, at least 1 where the factor isn't 0).
    fn drink_price(&self, drink: u8) -> u32 {
        let price = u32::from(rrc_runtime::original::program().bytes(DRINK_PRICES + u32::from(drink), 1)[0]);
        if !self.tavern_holiday() {
            return price;
        }
        let Some(h) = crate::places::holiday(self.clock.minutes) else { return price };
        let factor = u32::from(rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h) + 2, 1)[0]);
        let v = price.wrapping_mul(factor) >> 2;
        if v == 0 && factor != 0 { 1 } else { v }
    }

    /// The drink chosen (`+1D4E1`, DS:13C8 its row, `row_low`), the buffer put back as `+17074` kept it and the bar back
    /// (`+17900`); none, the menu again. Its price (DS:1391) more than the gold, DS:198C in the bar (`+16671`). Else
    /// paid, "You finish the %s..." (DS:74AF) in a message box (`+1730C`); `minute_timers` 3Ch and one more drink; past
    /// the drinker's tolerance (endurance / 12 for race 0, else / 25), drunk (`+1D8F1`) and the record's numbers again
    /// (`record_derive`). Then the menu. True while it runs.
    fn drink_chosen(&mut self, tick: &Tick, row: u16) -> bool {
        self.drawn.push(crate::drawn::Drawn::PutBackBuffer);
        let Some(t) = &mut self.tavern else { return false };
        self.buttons.flags = t.button_flags;
        let drinks = t.drinks.clone();
        self.resting.room = crate::listbox::row_low(row, drinks.len());
        self.bar_back_let_go(tick);
        if row == crate::listbox::NONE {
            return self.tavern_menu_again(tick);
        }
        let Some(&drink) = drinks.get(usize::from(row)) else {
            unported("a drink's row past the tavern's ten (ACD.EXE+1D4EF)");
            return self.tavern_menu_again(tick);
        };
        let price = self.drink_price(drink);
        if let Some(t) = &mut self.tavern {
            t.price = price;
        }
        if self.player.gold < price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.tavern_menu_again(tick);
        }
        self.player.gold -= price;
        let name = crate::texts::nth_text(DRINK_NAMES, usize::from(drink)).into_bytes();
        let text = crate::status::sprintf(&crate::choice::text(DRINK_TEXT), &[crate::status::Arg::S(name)]);
        self.texts_made(&text);
        self.boxed_message(tick, text, MESSAGE_LOOK);
        let t = &mut self.clock.minute_timers;
        t[0] = 0x3C;
        t[1] = t[1].wrapping_add(1);
        let divisor = if self.player.record.race != 0 { 0x19 } else { 0x0C };
        let tolerance = u16::from(self.player.record.attributes[5]) / divisor;
        if tolerance as u8 >= self.clock.minute_timers[1] {
            return self.tavern_menu_again(tick);
        }
        // +1D590: the effect's drink at the tolerance's place in the list (AX after the div), not the one bought
        // (quirk `drink_effect_by_tolerance`); past the ten, what follows DS:732F.
        let at =
            if rrc_runtime::keeps("drink_effect_by_tolerance") { usize::from(tolerance) } else { usize::from(row) };
        let strong = match drinks.get(at) {
            Some(&d) => d,
            None => {
                unported("a tolerance past the tavern's ten drinks: what follows DS:732F (ACD.EXE+1D590)");
                rrc_runtime::original::program().bytes(DRINKS + at as u32, 1)[0]
            }
        };
        let price = rrc_runtime::original::program().bytes(DRINK_PRICES + u32::from(strong), 1)[0];
        self.drunk(price);
        crate::items::derive(&mut self.player.record);
        self.tavern_menu_again(tick)
    }

    /// `+1D8F1`: drunk, flag 20h for 60 minutes in both parts (120 for race 0), `status_add`'s record's two parts of the
    /// eight attributes' changes: the price times DS:7349's factor, then its negation, a byte each.
    fn drunk(&mut self, price: u8) {
        let minutes = if self.player.record.race == 0 { 0x78 } else { 0x3C };
        let new = crate::status_effects::NewStatus {
            mask: 0x20,
            period: minutes,
            lasting: minutes,
            second: minutes,
            mode: 0xFFFF,
        };
        let Some(at) = self.status_add(crate::spell_effects::Target::Player, new) else {
            unported("a drunk effect with no record (ACD.EXE+1D907)");
            return;
        };
        let factors = rrc_runtime::original::program().bytes(DRINK_FACTORS, 8).to_vec();
        for (part, value) in [(0x06, u16::from(price)), (0x1A, u16::from(price).wrapping_neg())] {
            for (i, &f) in factors.iter().enumerate() {
                let byte = value.wrapping_mul(u16::from(f)) as u8;
                self.status_byte_set(at + part + i, byte);
            }
        }
    }

    /// Rumors (`+1D68C`: `+1FD37`): the game's seed the timer's count (not put back), Rumor Type (`+11B4E`, as a
    /// citizen's). True while it runs.
    fn tavern_rumors(&mut self, tick: &Tick) -> bool {
        self.random.seed = u32::from(tick.inputs.at_site("ACD.EXE+1FD37").u16("timer_count"));
        if !self.open_choice(tick, &crate::talk::rumor_box()) {
            return self.tavern_menu_again(tick);
        }
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::Rumor;
        }
        !self.tavern_poll(tick, Wait::Rumor, true)
    }

    /// Rumor Type answered (`+1FD50`): Esc, nothing; Work, the first of the palaces' jobs offered (state 2) C5h + its
    /// kind, none C4h; General, by `game_minutes` with `moved_position`'s x added to its low word, over 8: its low
    /// byte's parity odd 9Fh, even the job done elsewhere kept at DS:0F3E by its state: none B9h, else A1h + its kind,
    /// told and then the kept job cleared (`+1FDA3`, 34h bytes). Each told (`+1FE23`), then the menu. True while it
    /// runs.
    fn tavern_rumor_chosen(&mut self, tick: &Tick, choice: crate::choice::Choice) -> bool {
        let Some(choice) = choice else { return self.tavern_menu_again(tick) };
        let key = if choice != 0 {
            let offered = self.jobs.palace.chunks_exact(0x34).find(|r| state(r) == 2);
            match offered {
                Some(r) => 0xC5 + ((u16::from_le_bytes([r[4], r[5]]) & 0xE00) >> 9),
                None => 0xC4,
            }
        } else {
            let minutes = self.clock.minutes;
            let low = (minutes as u16).wrapping_add(self.moved.x);
            let sum = (minutes & 0xFFFF_0000) | u32::from(low);
            // `and bx,bx` then `jp`: the parity of the low byte's bits.
            let kept = u16::from_le_bytes([self.jobs.done[4], self.jobs.done[5]]);
            if ((sum >> 3) as u8).count_ones() % 2 == 1 {
                0x9F
            } else if kept & 0xC0 == 0 {
                0xB9
            } else {
                let key = 0xA1 + ((kept & 0xE00) >> 9);
                self.tavern_told(tick, key);
                self.jobs.done.fill(0);
                return self.tavern_menu_again(tick);
            }
        };
        self.tavern_told(tick, key);
        self.tavern_menu_again(tick)
    }

    /// `+1FE23`: the template's key (DS:137A), DS:137E and DS:101C 0, its text (`+1BCB4`, lines of 60) in a message box
    /// in DS:1036's tiles and colour 60h (`+1730C`; the C0h `+1FD6C` sets before it for 9Fh is set over).
    fn tavern_told(&mut self, tick: &Tick, key: u16) {
        self.set_template_key(key);
        let variant = self.template_variant(key);
        let codes = crate::codes::Codes { job: None, record: self.view.pick, offers: false };
        let text = self.template_filled(tick, &variant, &codes, 0x3C);
        self.texts_made(&text);
        self.boxed_message(tick, text, MESSAGE_LOOK);
    }

    /// Whether today is the taverns' holiday (`+1638A` with DS:3353's entries).
    fn tavern_holiday(&self) -> bool {
        crate::places::holiday(self.clock.minutes).is_some_and(|h| {
            rrc_runtime::original::program().bytes(0x3BA00 + 0x3353 + 6 * u32::from(h), 1)[0] == TAVERN
        })
    }

    /// `+1D6DC`: DS:12C6 empty, the question in the bar and the editor (`+09EE5`: at 22h, its box 30 by 10, two
    /// characters). True while it runs.
    fn days_asked(&mut self, tick: &Tick) -> bool {
        // +1D6E0: DS:1034's tiles made current. +1D6E5: DS:739E's question in the bar (+16794, +167C8's drawing).
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
        self.bar_lines(tick, &Arena::ds_text(0x739E));
        crate::editor::empty_key_queue(tick);
        let editor = self.bar_editor(vec![0; 4], 2, 1);
        if let Some(t) = &mut self.tavern {
            t.editor = Some(crate::editor::Running { editor, ..crate::editor::Running::default() });
            t.wait = Wait::RoomDays;
        }
        !self.tavern_poll(tick, Wait::RoomDays, true)
    }

    /// The days typed (`+1D707`): the bar back (`+17900`); not all digits or none, asked again (`+1619C`); 0, the
    /// menu again (`+052B6`); else DS:12BD the days, DS:1019 24 hours a day, the price the room's (its low byte)
    /// times the days, and the haggle (`+1DA8E`: `+19960` with DH 3: the offer's text, a draw of 3, the row).
    fn days_typed(&mut self, tick: &Tick, text: &[u8]) -> bool {
        self.bar_back_let_go(tick);
        if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
            return self.days_asked(tick);
        }
        let days = text.iter().fold(0u16, |n, &d| n.wrapping_mul(10).wrapping_add(u16::from(d - b'0')));
        if days == 0 {
            return self.tavern_menu_again(tick);
        }
        let days = days as u8;
        let row = self.tavern.as_ref().map_or(0, |t| t.room);
        let low = rrc_runtime::original::program().bytes(ROOM_PRICES + 2 * u32::from(row), 1)[0];
        let price = u32::from(u16::from(low) * u16::from(days));
        self.room.days = days;
        self.room.hours = u16::from(days) * 0x18;
        // +1D744: on the tavern's holiday the price at its factor (`+163AB` with 3); nothing, the room for nothing
        // (+1D756; its factor 0 took the free day before the days were asked).
        let price = if self.tavern_holiday() { self.holiday_room_price(price) } else { price };
        if price == 0 && self.tavern_holiday() {
            return self.room_free(tick, price);
        }
        // The price as the haggle shows it and its first YES takes it (past 65000 halved, `crate::haggle::opening`).
        let shown = crate::haggle::opening(price);
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::RoomOffer;
            t.price = shown;
        }
        // +1DA8E: the haggle with DH 3 (TAVERN.DAT) by the tavern's margins (DS:13CA), its names.
        let margin = self.tavern.as_ref().map_or(0x44, |t| t.margins[0]);
        let (keeper, room) = self.room_haggle_names();
        let mood = self.mood();
        if let Some(t) = &mut self.tavern {
            t.haggle = Some(crate::haggle::Haggle::new(3, price, t.margins, mood));
            // +19999: the haggle's margins kept.
            self.haggle_margins = t.margins;
        }
        // +1996B: DS:1034's tiles made current (and DS:102C's font).
        self.drawn.push(crate::drawn::Drawn::Tiles(crate::interface::BRASS));
        self.offer_opened(tick, "TAVERN.DAT", margin, (&keeper, &room), shown);
        !self.tavern_poll(tick, Wait::RoomOffer, true)
    }

    /// The keeper's offer answered: YES, the deal (its text's draw, the row); NO at a price not 1, a counter offer
    /// (`crate::haggle`); else none. True while it runs.
    fn room_offer_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900).
        self.bar_back();
        match button {
            0 => {
                let shown = self.tavern.as_ref().map_or(0, |t| t.price);
                self.room_deal_offered(tick, shown)
            }
            1 if self.tavern.as_ref().is_some_and(|t| t.price != 1) => {
                // +17900's wait for the buttons to be let go, before the counter offer's editor.
                self.buttons_let_go(tick);
                let Some(mut h) = self.tavern.as_mut().and_then(|t| t.haggle.take()) else { return false };
                let step = self.counter_asked(tick, &mut h, false);
                self.tavern_haggled(tick, h, step)
            }
            _ => self.tavern_menu_again(tick),
        }
    }

    /// The room's deal, its text at `shown` (`+19F1E`, `deal_offered`; the deal pays the tavern's price). True while it
    /// runs.
    fn room_deal_offered(&mut self, tick: &Tick, shown: u32) -> bool {
        let margin = self.tavern.as_ref().map_or(0x44, |t| t.margins[0]);
        let (keeper, room) = self.room_haggle_names();
        self.deal_offered(tick, "TAVERN.DAT", margin, (&keeper, &room), shown);
        if let Some(t) = &mut self.tavern {
            t.wait = Wait::RoomDeal;
        }
        !self.tavern_poll(tick, Wait::RoomDeal, true)
    }

    /// Where the room's haggle went: the editor's or the counter's wait, the deal at the price taken, or the menu.
    /// True while it runs.
    fn tavern_haggled(&mut self, tick: &Tick, h: crate::haggle::Haggle, step: crate::haggle::Step) -> bool {
        use crate::haggle::Step;
        let Some(t) = &mut self.tavern else { return false };
        t.haggle = Some(h);
        let wait = match step {
            Step::Typing => Wait::Counter,
            Step::Row => Wait::CounterRow,
            Step::Taken { shown, paid } => {
                t.price = paid;
                return self.room_deal_offered(tick, shown);
            }
            // The contact's steps come from kinds 5 and 6 alone (`contact_haggled`).
            Step::Left | Step::Insulted | Step::GaveUp | Step::Countered => return self.tavern_menu_again(tick),
        };
        t.wait = wait;
        !self.tavern_poll(tick, wait, true)
    }

    /// The deal answered: YES, the gold (too little, DS:198C in the bar, none); paid, DS:12BE 1, the room's end (the
    /// days times 1440 from now, DS:12CA) and its file written (`+1D3D1`, twice: `+1D5D4` again); else none. The menu
    /// again. True while it runs.
    fn room_deal_answered(&mut self, tick: &Tick, button: u16) -> bool {
        // +16874: +167C8's end, the bar back (+17900); +19F51: `negotbut.img` (DS:1322) again.
        self.bar_back();
        self.row_picture(0x1322);
        if button != 0 {
            return self.tavern_menu_again(tick);
        }
        let Some(t) = self.tavern.clone() else { return false };
        if self.player.gold < t.price {
            self.bar_message(tick, Arena::ds_text(0x198C));
            return self.tavern_menu_again(tick);
        }
        self.player.gold -= t.price;
        self.room.end = u32::from(self.room.days) * 0x5A0 + self.clock.minutes;
        self.room.bed = self.tavern.as_ref().map(|t| (self.room.end, t.room));
        self.room.rented = true;
        self.room_file_written();
        self.room_file_written();
        self.tavern_menu_again(tick)
    }

    /// `+1D9F1`: the rooms' files (`in*.N`, N the files' number DS:1A6C in decimal: `+08D14` with DS:754C), each
    /// read whole (`+07428`, into DS:929E) and deleted (`+09DC2`) where its end, the dword at 2, isn't past the game's
    /// minutes (a signed compare, `jg`).
    fn rooms_cleared(&mut self) {
        for name in rrc_runtime::original::saved_names(&format!("in*.{}", self.games.slot)) {
            let Ok(file) = rrc_runtime::original::saved(&name) else { continue };
            let Some(&[a, b, c, d]) = file.get(2..6) else {
                unported("a room's file shorter than its end (+1DA35 reads DS:92A0 as the last read left it)");
                continue;
            };
            if i32::from_le_bytes([a, b, c, d]) <= self.clock.minutes as i32 {
                let _ = rrc_runtime::original::delete(&name);
            }
        }
    }

    /// `+1D3D1`: with hours left (DS:1019), the room's file (`+1D384`: `in` and the door's place in decimal past its
    /// first two figures, the running game's extension) written: the hours (2 bytes) and the end (4); else deleted.
    pub(crate) fn room_file_written(&mut self) {
        let (_, re) = crate::store::stock_names(self.room_seed(), self.games.number);
        let name = format!("in{}", &re[2..]);
        if self.room.hours != 0 {
            let mut file = self.room.hours.to_le_bytes().to_vec();
            file.extend(self.room.end.to_le_bytes());
            if let Err(e) = rrc_runtime::original::save(&name, &file) {
                unported(&format!("a tavern's room's file written: {e}"));
            }
        } else {
            let _ = rrc_runtime::original::delete(&name);
        }
    }

    /// `+1D98C`: the room's file (`+1D384`'s name) read: there, DS:12BC 1, its hours and end, which past its end or
    /// within an hour of it are none (DS:1019 0, DS:12BC 0); not there, DS:12BC 0.
    pub(crate) fn room_file_read(&mut self) {
        self.room_file_read_as(self.room_seed());
    }

    /// `room_file_read` under the name `seed` gives.
    pub(crate) fn room_file_read_as(&mut self, seed: u32) {
        let (_, re) = crate::store::stock_names(seed, self.games.number);
        let name = format!("in{}", &re[2..]);
        match rrc_runtime::original::saved(&name).ok().filter(|f| f.len() >= 6) {
            Some(f) => {
                self.loot_kind = 1;
                self.room.hours = u16::from_le_bytes([f[0], f[1]]);
                self.room.end = u32::from_le_bytes([f[2], f[3], f[4], f[5]]);
                let left = self.room.end.wrapping_sub(self.clock.minutes) as i32;
                if left < 0 || left <= 0x3C {
                    self.room.hours = 0;
                    self.loot_kind = 0;
                }
            }
            None => self.loot_kind = 0,
        }
    }

    /// `+1DA8E`'s names, `+1214B` twice: first DS:7311's, the keeper's by the province on the door's entry in the
    /// town's taverns (`+157F1`); then the room's (DS:2892's by DS:13C8, `+16EC5`, kept at DS:1376); then DS:1A4C's,
    /// the one the haggle's texts take, made with AH cleared and AL and EBX as the first call left them: AL the
    /// file's close's (`+06766`, INT 21h 3Eh: 0, the province's place), EBX the seed's high word over the DOS handle
    /// of `namechnk.dat` (`+12213`'s BX: 2 in the runs). An error of the original that changes nothing the game does
    /// (the haggle names another keeper than the tavern's).
    fn room_haggle_names(&self) -> (Vec<u8>, Vec<u8>) {
        let lists = &self.town.lists;
        let entry = crate::codes::door_entry(lists, &lists.taverns, lists.tavern_count, self.town.door);
        let seed = (u32::from_le_bytes(entry) & 0xFFFF_0000) | NAMES_HANDLE;
        let keeper = crate::codes::generated_name(0, false, seed);
        let row = self.tavern.as_ref().map_or(0, |t| t.room);
        let room = crate::texts::nth_text(0x3BA00 + 0x2892, usize::from(row)).into_bytes();
        (keeper, room)
    }

    /// `+1D384`'s seed: with `player_state` & 4000h (inside a building of the wilderness) `+2E34B`, the chunk the
    /// view was in as the wilderness was left (`wild_name_seed`); else `+214E2` with the taverns' list (`+157F1`):
    /// the door's entry's place (y << 8 | x), the door's own when the list has it among its count, else the
    /// list's first (quirk `door_past_its_list_count`; a wilderness inn's door, the last town's first tavern's).
    fn room_seed(&self) -> u32 {
        if self.player.state & 0x4000 != 0 {
            return self.wild_name_seed();
        }
        let lists = &self.town.lists;
        let e = crate::codes::door_entry(lists, &lists.taverns, lists.tavern_count, self.town.door);
        u32::from(u16::from_le_bytes([e[0], e[1]]))
    }

    /// `+1D312`: the room's file written or deleted (`+1D3D1`: the hours left as they are now), DS:137F FFh, the
    /// screen as it was (`+16DF3`, the presentation's) and the interface drawn again. True (closed).
    fn tavern_closed(&mut self) -> bool {
        self.room_file_written();
        self.town.service = crate::places::NO_SERVICE;
        self.tavern = None;
        self.screen_back();
        true
    }
}
