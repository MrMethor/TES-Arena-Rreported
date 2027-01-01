//! Arena played live (Rrecreate D119, D120): what a comparison gives the port from the original's memory at each
//! sync point, made from the host's devices as the original's handlers made it. The timer is the BIOS's
//! (`timer_interrupt` ACD.EXE+0018B counts INT 08h at its 18.2 Hz, chained to the BIOS); `world_loop`'s wait
//! (ACD.EXE+0A428) ends when the count passes the pass's start; `keyboard_interrupt` (ACD.EXE+0718A) keeps the key
//! states and queues the keys' characters; the mouse is the driver's.

use rrc_platform::options::GameOption;
use rrc_platform::{Ahead, Host, Live, MouseDriver, Next};
use rrc_runtime::Inputs;
use rrc_runtime::actions::{Action, Pc};
use rrc_runtime::original::program;

use crate::buttons::Screen;
use crate::{Arena, Modal};

/// The PIT's input clock and the BIOS's divisor: INT 08h comes 1193182 / 65536 times a second.
const PIT_HZ: u64 = 1_193_182;
/// Mode 13h's refreshes: one each 17045 of the PIT's ticks from power-on (70 a second), as the machine the original
/// runs on has them.
const REFRESH_PIT: u64 = PIT_HZ / 70;
const BIOS_DIVISOR: u64 = 65_536;
/// The key tables (DS:A944, unshifted; DS:A9C4, shifted), 100h apart a layout (DS:AC44's: 0 here).
const PLAIN: u32 = 0x46344;
const SHIFTED: u32 = 0x463C4;
/// key_queue (DS:AC46): the ring's place in it (DS:AC4C to DS:ACAF), and its fields: the overflow flag, the
/// write and read pointers (DS offsets), the count, the F0h flag, the last scan code.
const QUEUE_DS: u16 = 0xAC46;
const RING: u16 = 0xAC4C;
const RING_END: u16 = 0xACB0;
const OVERFLOW: usize = 0x00;
const WRITE: usize = 0x02;
const READ: usize = 0x04;
const COUNT: usize = 0x6A;
const AFTER_F0: usize = 0x6C;
const LAST: usize = 0x6E;
const LEFT_SHIFT: usize = 0x2A;
const RIGHT_SHIFT: usize = 0x36;

/// The input a live play gives where the world's passes are faster than the PC's its texts are read on (Rrecreate D279):
/// 1, a pass that doesn't count for them. The original has none, so a comparison counts every pass.
pub const TEXTS_STAY: &str = "texts_stay";

/// The original's input handling, live.
#[derive(Clone)]
pub struct Devices {
    pub keyboard: Keyboard,
    pub mouse: MouseDriver,
    /// When (the host's µs) play began and the count then: the pass's start the port was given; or since the pass
    /// last wrote the count (a level's start sets it 0).
    pub started: Option<(u64, u16)>,
    pub rebase: Option<u16>,
    /// The key states and the mouse at each gated wait's last tick, by its sync point (Rrecreate D48: each gate keeps
    /// its own): a screen's poll is a tick when they changed since that wait's, the first at a wait always.
    pub polled: std::collections::BTreeMap<String, ([u8; 128], [u8; 46])>,
    /// The key queue as the last poll of a gated wait found it, and the sync point the last tick was at.
    pub queued: [u8; 111],
    pub at: String,
    /// The retraces the last pass waited (`Arena::waited`), the host's time (µs) the pass came at, and the time the
    /// next tick waits for: the retraces counted from the pass, where the original's waited them.
    pub retraces: u16,
    pub passed: u64,
    pub until: u64,
    /// Of the retraces the pass waited, those before the last poll of a wait in its middle (Rrecreate D273), waited out
    /// already; and what that poll found: the keys, their queue, the mouse.
    pub retraced: u16,
    pub asked: Option<([u8; 128], [u8; 111], [u8; 46])>,
    /// A message box's wait: its buttons let go since it began, so a press answers it.
    pub armed: bool,
    /// The music driver's services: when (µs) the host's clock for them began, and how many it has run.
    pub music: Option<u64>,
    pub services: u64,
    /// A cinematic's last frame: the timer's count then; the story's last step's.
    pub cinematic_at: Option<u16>,
    pub story_at: Option<u16>,
    /// The world's texts count its passes to be read (40 a cell's message, 10 to 15 a status line's): when (µs) the last
    /// counted pass was, and whether this one isn't, coming sooner than one of the PC the port plays as (Rrecreate D279).
    pub texts_at: u64,
    pub texts_stay: Option<bool>,
}

impl Default for Devices {
    fn default() -> Devices {
        Devices {
            keyboard: Keyboard::new(),
            mouse: MouseDriver::default(),
            started: None,
            rebase: None,
            polled: Default::default(),
            queued: [0; 111],
            at: String::new(),
            retraces: 0,
            passed: 0,
            until: 0,
            retraced: 0,
            asked: None,
            armed: false,
            music: None,
            services: 0,
            cinematic_at: None,
            story_at: None,
            texts_at: 0,
            texts_stay: None,
        }
    }
}

impl Live for Arena {
    type Devices = Devices;

    /// The program draws its pointer into its screen (`+05458`, `+077EC`): the host's is hidden (Rrecreate D142).
    const OWN_POINTER: bool = true;
    const QUIRKS: &'static str = include_str!("../../quirks.toml");
    // Played on its own (Rrecreate D226): started with nothing, from power-on by its book.
    const STANDALONE: Option<&'static str> = Some(include_str!("../../standalone.json"));
    // The passes' times, measured from the recordings (`rrc pace`, Rrecreate D274): on the PC `ips` names there, else
    // `arena play --ips N`'s.
    const PACE: &'static str = include_str!("../../pace.toml");
    /// The game's actions in the world (`actions.rs`, Rrecreate D162), which the player's own keys stand for (D312).
    const ACTIONS: &'static [Action] = crate::actions::ACTIONS;

    /// What the original has on a key alone and keeps in a saved game or nowhere, so that its opening and a new game have them as
    /// they begin (Rrecreate D313, D314): the pixelation (F4: `player_flags` & 2, off with it set), the hit's shake (F3: `options`
    /// bits 1 and 2), the compass (F8: `player_state` 2000h, which a new game sets), the player's place (F2, for 15 passes there),
    /// the game speed (`-` and `=`: 0 to 9, each a count of the timer's a pass waits longer).
    const OPTIONS: &'static [GameOption] = &[
        GameOption::switch(
            "pixelation",
            "Pixelation",
            "One screen dissolves into the next in dots, the opening's pictures too. F4 in the original.",
            true,
        ),
        GameOption {
            name: "hit",
            what: "Hit effect",
            explains: "What the view does when you are hit: it rolls, rolls further, or is hatched over. F3 in the original.",
            values: &["Normal roll", "Severe roll", "Cross hatch"],
            begins: 0,
            scale: false,
        },
        GameOption::switch(
            "compass",
            "Compass",
            "The compass at the top of the view, where the place has one. F8 in the original.",
            true,
        ),
        GameOption::switch(
            "position",
            "Position",
            "Your cell on the level's map, always in the line over the view. The original shows it for 15 passes on F2.",
            false,
        ),
        GameOption {
            name: "speed",
            what: "Game speed",
            explains: "Each step down holds every pass of the world 1/18 of a second longer. The first does nothing unless its bug is fixed. - and = in the original.",
            values: &["-9", "-8", "-7", "-6", "-5", "-4", "-3", "-2", "-1", "Normal"],
            begins: 9,
            scale: true,
        },
    ];

    /// The player set it where its key is down as `key_pressed` saw it go down (`+0481E`, `+25520`, `+0495A`).
    fn option(&self, name: &str) -> (usize, bool) {
        use crate::actions::{COMPASS, F3, FASTER, PIXELATION, SLOWER};
        let seen = |action: &Action| {
            let seen = action.key().and_then(|key| self.keys.seen.get(key));
            seen.is_some_and(|seen| *seen != 0)
        };
        match name {
            "pixelation" => (usize::from(self.player.flags & 2 == 0), seen(PIXELATION)),
            "hit" => (usize::from(self.shake.options >> 1 & 3).min(2), seen(F3)),
            "compass" => (usize::from(self.player.state & 0x2000 != 0), seen(COMPASS)),
            "speed" => (9 - usize::from(self.keys.speed).min(9), seen(FASTER) || seen(SLOWER)),
            // The line goes by itself: said again after each pass.
            _ => (0, false),
        }
    }

    fn set_option(&mut self, name: &str, to: usize) {
        match name {
            "pixelation" => self.player.flags = self.player.flags & !2 | if to == 0 { 2 } else { 0 },
            "hit" => self.shake.options = self.shake.options & !6 | (to as u8 & 3) << 1,
            "compass" => self.player.state = self.player.state & !0x2000 | if to == 0 { 0 } else { 0x2000 },
            "speed" => self.keys.speed = 9 - to.min(9) as u8,
            _ => self.position_kept(),
        }
    }

    fn waits_at(&self) -> &'static str {
        Arena::waits_at(self)
    }

    /// The world's pass, no screen or message over it: elsewhere a key is a list's, or a letter written.
    fn commands(&self) -> bool {
        Arena::waits_at(self) == "play"
    }

    /// The editor's waits (`+0A172`, `+0A17E`, `+0A096`), a name, a number, a word written; and the class's questions, whose
    /// answers are the keys A, B and C and no place on the screen (DS:4172's regions).
    fn letters(&self) -> bool {
        let asked = self.stage == crate::Stage::Creation && self.creation == crate::creation::Creation::Questions;
        asked || matches!(Arena::waits_at(self), "key" | "key_release" | "enter_release")
    }

    /// A list's own arrows: a list box's keys (`+31E19`), and the equipment's list's buttons' (`+133D4`, `+1338A`: the
    /// keypad's - and +).
    fn wheel(&self) -> Option<[Pc; 2]> {
        match (Arena::waits_at(self), self.innermost()) {
            ("list_wait", _) => Some([Pc::GreyKey(0x48), Pc::GreyKey(0x50)]),
            ("button_wait", Some(Screen::Equipment | Screen::DropWhat)) if self.modal == Modal::Sheet => {
                Some([Pc::Key(0x4A), Pc::Key(0x4E)])
            }
            _ => None,
        }
    }

    /// A show's or a cinematic's frames, waits of a live play's own, lead where the original's pass does (Rrecreate D274).
    fn leads_to(&self) -> &'static str {
        match (&self.live_cinematic, &self.live_story) {
            (Some(c), _) if matches!(c.after, crate::cinematic::After::Death { .. }) => "button_wait",
            (Some(_), _) => "play",
            (_, Some(s)) if s.show == crate::story::Show::Story => "choice_wait",
            (_, Some(_)) => "button_wait",
            _ => Arena::waits_at(self),
        }
    }

    /// The driver's pointer, its x halved (mode 13h's 640 across): the host's cursor is kept there (Rrecreate D145).
    fn pointer(&self, devices: &Devices) -> Option<(i32, i32)> {
        Some((devices.mouse.x / 2, devices.mouse.y))
    }

    /// world_loop's wait (ACD.EXE+0A428): until the timer count has passed `pass_start` (its second wait, a
    /// count later, is in `pass_start` already); then a pass with the key states, the key queue, the mouse
    /// driver's state and the count. At a screen's wait (the main menu's, the creation's, a screen over the
    /// world's: `Arena::waits_at`) instead: a poll whenever the mouse or a key changed, as their gates have it
    /// (D48).
    fn next(&self, devices: &mut Devices, host: &Host) -> Next {
        if self.ended {
            return Next::End;
        }
        let Some(count) = self.taken(devices, host) else { return Next::Wait };
        let sync = self.waits_at();
        if sync == "message" {
            // A message box's wait (+16E76): a key in the queue, or a button pressed once all were let go.
            if devices.mouse.buttons == 0 {
                devices.armed = true;
            }
            let key = devices.keyboard.word(COUNT) != 0;
            if !key && !(devices.armed && devices.mouse.buttons != 0) {
                return Next::Wait;
            }
            devices.armed = false;
        } else if sync == "cinematic" {
            // +0660A: each frame but a round's first waits for the timer to count its delay since the last.
            let c = self.live_cinematic.as_ref().map(|l| &l.cinematic);
            if let (Some(c), Some(at)) = (c, devices.cinematic_at)
                && !c.round_first
                && count.wrapping_sub(at) < c.delay
            {
                return Next::Wait;
            }
            devices.cinematic_at = Some(count);
        } else if sync == "show" {
            // The story's steps at the timer's ticks (its FLC's delay, 55 ms, is one), or sooner where a key or a
            // button changed.
            let now = (devices.keyboard.keys, devices.mouse.state());
            if devices.story_at == Some(count) && devices.polled.get(sync) == Some(&now) {
                return Next::Wait;
            }
            devices.story_at = Some(count);
            devices.polled.insert(sync.to_owned(), now);
        } else if sync == "play" {
            if count.wrapping_sub(self.clock.pass_start) as i16 <= 0 {
                return Next::Wait;
            }
            devices.texts(host);
        } else {
            // A poll as the loop comes to the wait from another (a menu back after a message, drawn by it), when the keys or
            // the mouse changed, a key came into the queue (one pressed and let go since the last), or while a button is held:
            // the original's loop polls on, and a held button's handler acts each time (the attributes' arrows); and after a
            // poll that changed something (`Host::again`, Rrecreate D274).
            let came = devices.at != sync;
            let now = (devices.keyboard.keys, devices.mouse.state());
            let queued = devices.keyboard.word(COUNT) != 0 && devices.queued != devices.keyboard.queue;
            let same = devices.polled.get(sync) == Some(&now) && devices.mouse.buttons == 0 && !queued;
            if same && !came && !host.again {
                return Next::Wait;
            }
            devices.queued = devices.keyboard.queue;
            devices.polled.insert(sync.to_owned(), now);
        }
        if devices.at != sync {
            devices.at = sync.to_owned();
        }
        let inputs = devices.found(count, host);
        (devices.retraced, devices.asked) = (0, None);
        Next::Tick(sync.into(), inputs)
    }

    /// The timer's next interrupt, which the world's loop, a cinematic's frames and the story's steps go by; or the end of
    /// the retraces waited (Rrecreate D306).
    fn due(&self, devices: &Devices, us: u64) -> Option<u64> {
        if us < devices.until {
            return Some(devices.until);
        }
        if !matches!(self.waits_at(), "play" | "cinematic" | "show") {
            return None;
        }
        // The world's loop waits for as many as the game's speed says (`pass_start`), the others look at each.
        let more = devices.started.filter(|_| self.waits_at() == "play").map_or(0, |(from, base)| {
            let count = base.wrapping_add(interrupts(us).saturating_sub(interrupts(from)) as u16);
            (self.clock.pass_start.wrapping_sub(count) as i16).max(0) as u64
        });
        Some(((interrupts(us) + 1 + more) * BIOS_DIVISOR * 1_000_000).div_ceil(PIT_HZ))
    }

    /// A wait in the pass's middle (a message box's, a key or a click; Rrecreate D273): polled again when a key, the
    /// queue or the mouse is otherwise than its last poll found it, or once it waited the retraces between its polls (a
    /// held button's handler acts each time), or past the pass's work (a level loaded, Rrecreate D274). None of them waits
    /// for the timer.
    fn polled(&self, devices: &mut Devices, host: &Host, worked: bool) -> Option<Inputs> {
        let count = self.taken(devices, host)?;
        let now = (devices.keyboard.keys, devices.keyboard.queue, devices.mouse.state());
        if devices.asked == Some(now) && !worked {
            return None;
        }
        devices.asked = Some(now);
        Some(devices.found(count, host))
    }

    /// The music driver's services after the game's last call into it, as at a pass's end; and the pass's drawing ends
    /// there.
    fn stopped(&mut self) {
        self.music_driver.finish();
        self.cells_seen();
        self.boxed_before_view();
        self.drawn.push(crate::drawn::Drawn::Stops);
    }

    /// The music driver's services and the game's calls into it, as their hooks have them.
    fn runs(&self) -> Vec<(String, rrc_runtime::Call)> {
        self.music_driver.runs()
    }

    /// `between` runs the music driver alone: the song plays on under the settings' page (Rrecreate D310).
    const MUSIC_ALONE: bool = true;

    /// The song's next services on a copy of the driver, each when its timer comes (`between`).
    fn ahead(&self, devices: &Devices, host: &Host, us: u64) -> Option<Ahead> {
        let mut driver = self.music_driver.clone();
        let begun = devices.music.unwrap_or(host.us);
        let mut ahead = Ahead::default();
        for service in devices.services + 1.. {
            let at = begun + service * crate::music::SERVICE_US;
            if at > host.us + us {
                break;
            }
            let (opl, notes) = driver.serve_live(1);
            ahead.opl.extend(opl.into_iter().map(|write| (at, write)));
            ahead.notes.extend(notes.into_iter().map(|note| (at, note)));
        }
        Some(ahead)
    }

    /// While the game waits: the music driver's services due by the host's clock (AIL's timer: one each 8333 us,
    /// Rrecreate D176), their OPL writes sounded.
    fn between(&mut self, devices: &mut Devices, host: &Host, sounds: &mut rrc_runtime::present::Sounds) {
        let begun = *devices.music.get_or_insert(host.us);
        let due = host.us.saturating_sub(begun) / crate::music::SERVICE_US;
        let count = due.saturating_sub(devices.services);
        devices.services = due;
        let (opl, notes) = self.music_driver.serve_live(count);
        sounds.opl.extend(opl);
        sounds.notes.extend(notes);
    }

    /// The original's handlers at a sync point (Rrecreate D194: a check of the port's own starts each pass from them):
    /// what `keyboard_interrupt` kept there, the driver's state (its ranges the port's, Rrecreate D133) and the count,
    /// which the timer counts on from that moment. The wait there took its tick then (Rrecreate D197): a screen's next
    /// poll is a tick when they changed since the original's, a cinematic's frame and the story's step count from the
    /// original's, not the port's own pass before.
    fn given(&self, devices: &mut Devices, taken: Option<&str>, inputs: &Inputs, host: &Host) -> bool {
        let (keys, queue) = (inputs.bytes("key_down"), inputs.bytes("key_queue"));
        if keys.len() == devices.keyboard.keys.len() {
            devices.keyboard.keys.copy_from_slice(keys);
        }
        if queue.len() == devices.keyboard.queue.len() {
            devices.keyboard.queue.copy_from_slice(queue);
        }
        devices.mouse.given(inputs.bytes("mouse"), host, (2, 1));
        devices.mouse.ranges = self.mouse.driver.clone();
        let count = match inputs.bytes("timer_count") {
            [low, high] => Some(u16::from_le_bytes([*low, *high])),
            _ => None,
        };
        devices.passed = host.us;
        devices.texts_stay = None;
        if let Some(count) = count {
            devices.started = Some((host.us, count));
            devices.rebase = None;
        }
        match taken {
            None | Some("play" | "message") => {}
            Some("cinematic") => devices.cinematic_at = count,
            Some(sync) => {
                if sync == "show" {
                    devices.story_at = count;
                }
                let polled = (devices.keyboard.keys, devices.mouse.state());
                devices.polled.insert(sync.to_owned(), polled);
            }
        }
        true
    }

    /// The pass emptied the key queue (`take_keys`, ACD.EXE+16E76): the handler finds it so. Its calls to the mouse
    /// driver (a choice box's ranges and position, Rrecreate D133) go to the driver. A count it set (a level's
    /// start: 0) counts on from there.
    fn wrote(&self, devices: &mut Devices, inputs: &Inputs) {
        for (at, byte) in inputs.written("key_queue") {
            if let Some(b) = devices.keyboard.queue.get_mut(at) {
                *b = byte;
            }
        }
        devices.retraces = self.waited.saturating_sub(devices.retraced);
        devices.retraced = self.waited;
        let count = inputs.written("timer_count");
        if !count.is_empty() {
            let mut bytes = [0u8; 2];
            for (at, byte) in count {
                if let Some(b) = bytes.get_mut(at) {
                    *b = byte;
                }
            }
            devices.rebase = Some(u16::from_le_bytes(bytes));
        }
        devices.mouse.wrote(&self.mouse.driver, inputs);
    }

    /// From power-on (Rrecreate D134, D141): the session's start-up's inputs (its command line, the mouse driver's
    /// state), with the BIOS's count of the day (0:046C, at its 18.2 Hz) from the host's time of day, which
    /// `+21EE0` seeds the generator from. Played on its own (D226) the start-up has those in the program's image
    /// (the timer's count, the keyboard's), and the rest from the host: the mouse driver as a reset leaves it, the
    /// command line the port's runs give the program (its book's arguments: Steam's sound options).
    fn power_on(&self, devices: &mut Devices, host: &Host, recorded: &Inputs) -> Inputs {
        let names = [
            "timer_count",
            "key_down",
            "key_queue",
            "mouse",
            "command_line",
        ];
        let mouse = devices.mouse.state();
        let tail = Self::STANDALONE
            .and_then(|text| rrc_runtime::standalone::Book::read(text).ok())
            .map(|book| book.command_tail())
            .unwrap_or_default();
        let given = |name: &str| -> &[u8] {
            match (recorded.bytes(name), name) {
                (b, _) if !b.is_empty() => b,
                (_, "mouse") => &mouse,
                (_, "command_line") => &tail,
                (b, _) => b,
            }
        };
        let mut inputs: Vec<(&str, &[u8])> = names.iter().map(|&n| (n, given(n))).collect();
        let clock = bios_clock(host).to_le_bytes();
        inputs.push(("bios_clock", &clock));
        rrc_platform::inputs(&inputs)
    }
}

impl Arena {
    /// The host's devices taken as the original's handlers take them, and the timer's count by now; none while the
    /// retraces the last pass (or its last poll) waited aren't over.
    fn taken(&self, devices: &mut Devices, host: &Host) -> Option<u16> {
        for &byte in &host.scancodes {
            devices.keyboard.interrupt(byte);
        }
        // The mouse in the driver's 640 × 200 (mode 13h).
        devices.mouse.take(host, (2, 1));
        if let Some(count) = devices.rebase.take() {
            devices.started = Some((host.us, count));
        }
        // The retraces the last pass waited (+06BDE): time the original took there. A wait for the retrace ends where
        // the screen's next refresh begins, so the pass's end at its retraces' last refresh after it, on the screen's
        // own grid (Rrecreate D197's check found the next pass a frame late counted from the frame after the pass, and
        // a moment late counted as whole frames from the pass).
        let mut retraces = std::mem::take(&mut devices.retraces);
        // A list box's two retraces a round (+31C8F) are its pace while an arrow or a key is held. With nothing held a round
        // only moves the pointer, and goes with every refresh, as the other screens' do; and a press the last round read,
        // which the next one's handlers answer, is answered at once.
        if self.waits_at() == "list_wait" {
            let held = devices.mouse.buttons != 0 || devices.keyboard.keys.iter().any(|&down| down != 0);
            if self.movement.buttons & 1 != 0 && self.list.pressed == 0 {
                retraces = 0;
            } else if !held {
                retraces = retraces.min(1);
            }
        }
        if retraces != 0 {
            let refresh = devices.passed * PIT_HZ / 1_000_000 / REFRESH_PIT + u64::from(retraces);
            devices.until = (refresh * REFRESH_PIT * 1_000_000).div_ceil(PIT_HZ);
            devices.asked = None;
        }
        // Nothing is waited on a black screen at full speed (Rrecreate D285).
        if host.us < devices.until && !host.blank {
            return None;
        }
        let (us, base) = *devices
            .started
            .get_or_insert((host.us, self.clock.pass_start));
        // The INT 08h's that came since: the PIT's boundaries crossed (every 65536 of its 1193182 Hz from power-on), not
        // the time elapsed, so the count moves where the original's did (Rrecreate D194's check found it a count
        // behind where an interrupt came between the pass and the platform's frame), in µs, as a boundary may come
        // within the sync point's millisecond (Rrecreate D197).
        Some(base.wrapping_add(interrupts(host.us).saturating_sub(interrupts(us)) as u16))
    }
}

/// How many times the timer interrupted by `us` µs from power-on.
fn interrupts(us: u64) -> u64 {
    us * PIT_HZ / BIOS_DIVISOR / 1_000_000
}

/// The BIOS's count of the day (0:046C, at its 18.2 Hz, 0 again after 1800AFh), from the host's time of day.
fn bios_clock(host: &Host) -> u32 {
    let us = host.day_ms * 1000 + host.us;
    ((us * PIT_HZ / BIOS_DIVISOR / 1_000_000) % 0x1800B0) as u32
}

impl Devices {
    /// Whether the pass that begins counts for the texts: one in each of a pass's time on the PC the port plays as.
    fn texts(&mut self, host: &Host) {
        self.texts_stay = host.pass_us.map(|pass| host.us < self.texts_at + pass);
        if let (Some(false), Some(pass)) = (self.texts_stay, host.pass_us) {
            self.texts_at = (self.texts_at + pass).max(host.us.saturating_sub(pass));
        }
    }

    /// What a poll reads now: the timer's count, the keys and their queue, the mouse driver.
    fn found(&mut self, count: u16, host: &Host) -> Inputs {
        let k = &self.keyboard;
        let mouse = self.mouse.state();
        // The digital driver's status where play_sound asks it (hook `sample_status`): 2 while the
        // platform still plays the last sound.
        let status = rrc_runtime::Call {
            registers: [
                ("ax".to_owned(), if host.pcm_playing { 2 } else { 0 }),
                ("left_ms".to_owned(), (host.pcm_left / 1000) as u32),
            ]
            .into(),
            ..rrc_runtime::Call::default()
        };
        let (timer, clock) = (count.to_le_bytes(), bios_clock(host).to_le_bytes());
        let stay = self.texts_stay.map(|stay| [u8::from(stay)]);
        let mut given: Vec<(&str, &[u8])> = vec![
            ("timer_count", &timer),
            ("key_down", &k.keys),
            ("key_queue", &k.queue),
            ("mouse", &mouse),
            ("bios_clock", &clock),
        ];
        given.extend(stay.iter().map(|stay| (TEXTS_STAY, &stay[..])));
        let inputs = rrc_platform::inputs(&given).with_calls("sample_status", vec![status]);
        // The driver's counts and motion are cleared where the program asks for them (05h, 06h, 0Bh), which the pass's
        // writes give back (`wrote`), not at every pass: Rrecreate D194's check found them cleared where the original's
        // weren't.
        self.passed = host.us;
        inputs
    }
}

/// What `keyboard_interrupt` keeps: `key_down` (FFh while a key is down) and `key_queue`.
#[derive(Clone)]
pub struct Keyboard {
    pub keys: [u8; 128],
    pub queue: [u8; 111],
}

impl Keyboard {
    /// Empty: the ring's pointers at its start.
    fn new() -> Keyboard {
        let mut k = Keyboard {
            keys: [0; 128],
            queue: [0; 111],
        };
        k.set(WRITE, RING);
        k.set(READ, RING);
        k
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.queue[at], self.queue[at + 1]])
    }

    fn set(&mut self, at: usize, value: u16) {
        self.queue[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// `keyboard_interrupt` (ACD.EXE+0718A), for a byte from port 60h. After an F0h byte the next is a release
    /// (+071BC; F0h taken as a prefix at +071C8 is the original's bug, kept: quirk key_f0_prefix); a release clears its key (+07280). A press keeps its scan code (+071F2) and queues its
    /// character from the shifted table while either Shift is down (the left one sets the right one's state
    /// too, +07228), else the plain one (DS:A902 & 20h, which skips the shifted, is clear in play); while the
    /// queue has overflowed a press marks the last code kept instead of its own (+071E9). Left Shift's state
    /// is Right Shift's too (+0728D). F12's flag (DS:ADB4), the BIOS buffer and Ctrl+Alt+Del's restart are
    /// left out: no input.
    fn interrupt(&mut self, byte: u8) {
        self.interrupt_as(byte, rrc_runtime::keeps("key_f0_prefix"));
    }

    /// The same, F0h taken as a release's prefix (+071C8), the original's way, or (quirk key_f0_prefix fixed) as
    /// what it is in the PC's scan codes (set 1), the release of key 70h. A parameter, so a test runs both ways.
    fn interrupt_as(&mut self, byte: u8, f0_prefix: bool) {
        let mut code = byte;
        if self.word(AFTER_F0) != 0 {
            code |= 0x80;
        } else if code == 0xF0 && f0_prefix {
            self.set(AFTER_F0, 0xFFFF);
            return;
        }
        self.set(AFTER_F0, 0);
        let (key, state) = if code & 0x80 != 0 {
            (code & 0x7F, 0)
        } else if self.word(OVERFLOW) != 0 && rrc_runtime::keeps("key_overflow_marks_last") {
            (self.queue[LAST], 0xFF)
        } else {
            self.queue[LAST] = code;
            let shifted = if self.keys[LEFT_SHIFT] != 0 {
                self.keys[RIGHT_SHIFT] = 0xFF;
                true
            } else {
                self.keys[RIGHT_SHIFT] != 0
            };
            let table = if shifted { SHIFTED } else { PLAIN };
            let character = program().bytes(table + u32::from(code), 1)[0];
            if character != 0 {
                self.push(character);
            }
            (code, 0xFF)
        };
        self.keys[usize::from(key)] = state;
        if usize::from(key) == LEFT_SHIFT {
            self.keys[RIGHT_SHIFT] = state;
        }
    }

    /// A character into the ring (+07253): at the write pointer (from the ring's start again past its end); a
    /// pointer that would meet the read one sets the overflow flag and stays. The pointer is compared before it is
    /// wrapped (+07263), so with the read pointer at the ring's start the ring wraps over unread keys (quirk
    /// `key_ring_full_unwrapped`; fixed, it is wrapped first).
    fn push(&mut self, character: u8) {
        let mut at = self.word(WRITE);
        if at == RING_END {
            at = RING;
        }
        self.queue[usize::from(at - QUEUE_DS)] = character;
        let next = at + 1;
        let wrapped = next == RING_END && !rrc_runtime::keeps("key_ring_full_unwrapped");
        let met = if wrapped { RING } else { next };
        if met == self.word(READ) {
            self.set(OVERFLOW, 0xFFFF);
        } else {
            self.set(WRITE, next);
            let count = self.word(COUNT).wrapping_add(1);
            self.set(COUNT, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rrc_runtime::{Simulation, Tick};

    /// The host as the platform would run it: `frames` frames of 14 ms, the scan codes and the mouse given in the
    /// first; each tick the loop takes stepped, and what it wrote taken back.
    fn run(
        state: &mut Arena,
        devices: &mut Devices,
        host: &mut Host,
        frames: usize,
        number: &mut u64,
    ) {
        use rrc_runtime::present::{Presentation, Shows};
        for f in 0..frames {
            host.us += 14_000;
            if f > 0 {
                host.scancodes.clear();
            }
            if let Next::Tick(sync, inputs) = state.next(devices, host) {
                let tick = Tick {
                    number: *number,
                    sync: &sync,
                    inputs: &inputs,
                    spun: None,
                    next: None,
                };
                state.step(&tick);
                state.wrote(devices, &inputs);
                *number += 1;
                // The presentation as the platform runs it: the pass's screen, then its pictures before it (D205).
                SCREEN.with_borrow_mut(|(screen, frame)| {
                    screen.draw(&sync, &state.scene(), frame);
                    let mut pictures = Vec::new();
                    screen.between(&sync, &state.scene(), &mut pictures);
                    SHOWN.with_borrow_mut(|shown| {
                        if let Some(shown) = shown {
                            shown.push((sync.to_string(), pictures, frame.clone()));
                        }
                    });
                    // While a message box waits, what its pass drew after it is kept; answered, drawn.
                    let waiting = state.waits_at() == "message";
                    assert_eq!(
                        !screen.after_wait.is_empty(),
                        waiting,
                        "kept while a box waits ({sync})"
                    );
                    if let Ok(dir) = std::env::var("ARENA_FRAMES")
                        && waiting
                    {
                        let mut bytes = frame.palette.clone();
                        bytes.extend(&frame.pixels);
                        std::fs::write(format!("{dir}/wait-{number}.raw"), bytes).unwrap();
                    }
                });
            }
        }
    }

    /// A tick's sync point, the pictures its pass showed before its screen, and the screen.
    type Shown = (String, Vec<rrc_runtime::present::Shown>, rrc_runtime::present::Frame);

    thread_local! {
        static SCREEN: std::cell::RefCell<(crate::Screen, rrc_runtime::present::Frame)> =
            std::cell::RefCell::new((crate::Screen::default(), rrc_runtime::present::Frame::new(320, 200)));
        /// While a test keeps them: each tick's sync point, the pictures its pass showed before its screen, and the
        /// screen.
        static SHOWN: std::cell::RefCell<Option<Vec<Shown>>> = const { std::cell::RefCell::new(None) };
    }

    /// Played live from power-on, Start New Game as the window shows it (Rrecreate D205): the main menu faded to
    /// black in its pass (+0111A's +16EF2: 7 steps, then black), then the story's `scroll.flc` from its first frame, a
    /// frame a tick, in order.
    /// The world's loop is looked at as the timer's next interrupt comes, 54.9 ms after the last, and a menu at the window's
    /// frames (Rrecreate D306).
    #[test]
    fn the_window_looks_again_as_the_timer_interrupts() {
        let (state, mut devices) = (Arena::default(), Devices::default());
        assert_eq!(state.waits_at(), "play");
        let mut us = 0;
        for n in 1..2000 {
            let due = state.due(&devices, us).unwrap();
            assert_eq!((interrupts(due - 1), interrupts(due)), (n - 1, n));
            assert!((54_925..=54_926).contains(&(due - us)), "{}", due - us);
            us = due;
        }
        devices.until = us + 14_286;
        assert_eq!(state.due(&devices, us), Some(us + 14_286), "a retrace waited for first");
    }

    #[test]
    fn the_settings_options_are_the_game_s_own_and_leave_the_rest_of_it() {
        let new = Arena { stage: crate::Stage::Game, ..Arena::default() };
        let mut state = new.clone();
        for option in Arena::OPTIONS.iter().filter(|option| option.name != "position") {
            for to in 0..option.values.len() {
                state.set_option(option.name, to);
                assert_eq!(state.option(option.name), (to, false), "{}", option.name);
            }
            state.set_option(option.name, new.option(option.name).0);
        }
        assert_eq!(state, new);
        // As a new game has them (`+2204C`): dissolved, the plain roll, the compass, no wait.
        state.player.state |= 0x2000;
        for option in Arena::OPTIONS {
            assert_eq!(state.option(option.name).0, option.begins, "{}", option.name);
        }
        // Set by its own key: the player's.
        state.keys.seen = vec![0; 0x80];
        state.keys.seen[0x3D] = 1;
        assert_eq!((state.option("hit").1, state.option("speed").1), (true, false));
    }

    #[test]
    fn the_player_s_place_stays_in_the_status_line_but_for_the_game_s_own_messages() {
        if std::env::var_os("RRC_GAME").is_none() {
            return;
        }
        let mut state = Arena { stage: crate::Stage::Game, ..Arena::default() };
        let formatted = state.formatted.clone();
        let mut said = |state: &mut Arena, cell| {
            state.player.cell = cell;
            state.set_option("position", 1);
            String::from_utf8_lossy(&state.status_own.1).into_owned()
        };
        let first = said(&mut state, 0x0C14);
        assert!(first.contains("10") && first.contains("12"), "{first}");
        assert_ne!(state.status.timer, 0);
        assert_ne!(said(&mut state, 0x0C16), first, "it goes with the player");
        assert_eq!(state.formatted, formatted, "what an automap note copies");
        // A message of the game's is read to its end, then it is there again.
        state.status = crate::Status::shown(0x8911, 5);
        said(&mut state, 0x0C16);
        assert_eq!((state.status.text, state.status.timer), (0x8911, 5));
        state.status.timer = 0;
        said(&mut state, 0x0C16);
        assert_eq!(state.status.text, crate::STATUS_FORMATTED);
        // Not where the world isn't walked.
        state.status.timer = 0;
        state.stage = crate::Stage::MainMenu;
        said(&mut state, 0x0C16);
        assert_eq!(state.status.timer, 0);
    }

    #[test]
    fn played_live_the_story_starts_from_the_menu_s_fade_and_the_flc_s_first_frame() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.rrc/start/cell-0");
        if !dir.join("state.json").is_file() {
            return;
        }
        let started = rrc_runtime::started::<Arena>(&dir).unwrap();
        let mut state = started.state;
        let mut devices = Devices::default();
        let mut host = Host::default();
        let inputs = state.power_on(&mut devices, &host, &started.power_on.unwrap_or_default());
        let tick = Tick { number: 0, sync: "power-on", inputs: &inputs, spun: None, next: None };
        Simulation::power_on(&mut state, &tick);
        skip_show(&mut state, &mut devices, &mut host, &mut 1);
        let letter = program().bytes(0x38A60 + 0x62 + 0x59, 1)[0];
        let code = (0..0x60u8)
            .find(|&c| program().bytes(PLAIN + u32::from(c), 1)[0] == letter.to_ascii_lowercase());
        let (d, h, n) = (&mut devices, &mut host, &mut 1u64);
        run(&mut state, d, h, 20, n);
        let menu = SCREEN.with_borrow(|(_, frame)| frame.clone());
        SHOWN.set(Some(Vec::new()));
        h.scancodes = vec![code.unwrap_or(0x1F)];
        run(&mut state, d, h, 20, n);
        h.scancodes = vec![code.unwrap_or(0x1F) | 0x80];
        run(&mut state, d, h, 60, n);
        let shown = SHOWN.take().unwrap_or_default();
        // The pass that took the key: the menu's fade, then the screen black.
        let at = shown.iter().position(|(_, pictures, _)| !pictures.is_empty()).expect("the menu's fade");
        let (fade, black) = (&shown[at].1, &shown[at].2);
        assert_eq!(fade.len(), 9, "the menu, 7 steps and their end, shown for none (D181)");
        assert!(fade.iter().all(|s| s.frame.pixels == menu.pixels), "the menu fades as it is");
        assert!(fade[0].frame.palette == menu.palette, "the menu until its first step is whole");
        assert!(fade[1].frame.palette != menu.palette && fade[1].refreshes == 3);
        assert!(black.palette.iter().all(|&c| c == 0) && black.pixels.iter().all(|&p| p == 0));
        // Then the FLC's frames from its first, each its tick's screen.
        let mut flc = crate::flc_player::Player::open("SCROLL.FLC").expect("scroll.flc");
        let frames: Vec<&rrc_runtime::present::Frame> = shown[at + 1..]
            .iter()
            .filter(|(sync, _, _)| sync == "show")
            .map(|(_, _, frame)| frame)
            .collect();
        let mut distinct: Vec<&rrc_runtime::present::Frame> = Vec::new();
        for f in frames {
            if distinct.last() != Some(&f) {
                distinct.push(f);
            }
        }
        assert!(distinct.len() >= 4, "the story's frames: {}", distinct.len());
        for (k, f) in distinct.iter().take(4).enumerate() {
            flc.decode(k);
            assert_eq!(f.pixels, flc.pixels, "the FLC's frame {k}");
        }
    }

    /// A key pressed and let go.
    fn key(state: &mut Arena, devices: &mut Devices, host: &mut Host, code: u8, number: &mut u64) {
        host.scancodes = vec![code];
        run(state, devices, host, 20, number);
        host.scancodes = vec![code | 0x80];
        run(state, devices, host, 20, number);
    }

    /// A show (the intro, the story) ended as a player ends it: Esc, as often as it takes.
    fn skip_show(state: &mut Arena, devices: &mut Devices, host: &mut Host, number: &mut u64) {
        for _ in 0..40 {
            if state.waits_at() != "show" {
                return;
            }
            key(state, devices, host, 0x01, number);
        }
        panic!("the show didn't end");
    }

    /// Each message box waiting answered: a click for the first, a key (space) for the rest.
    fn answer(state: &mut Arena, devices: &mut Devices, host: &mut Host, number: &mut u64) {
        let mut first = true;
        while state.waits_at() == "message" {
            if first {
                host.buttons = 1;
                run(state, devices, host, 5, number);
                host.buttons = 0;
                run(state, devices, host, 5, number);
                first = false;
            } else {
                key(state, devices, host, 0x39, number);
            }
        }
    }

    /// A left click at (x, y).
    fn click(
        state: &mut Arena,
        devices: &mut Devices,
        host: &mut Host,
        (x, y): (u16, u16),
        number: &mut u64,
    ) {
        host.mouse = Some((f32::from(x), f32::from(y)));
        run(state, devices, host, 10, number);
        host.buttons = 1;
        run(state, devices, host, 10, number);
        host.buttons = 0;
        run(state, devices, host, 20, number);
    }

    /// The main menu's Start New Game clicked, live from power-on.
    #[test]
    fn played_live_the_main_menu_takes_a_click() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.rrc/start/cell-0");
        if !dir.join("state.json").is_file() {
            return;
        }
        let started = rrc_runtime::started::<Arena>(&dir).unwrap();
        let mut state = started.state;
        let mut devices = Devices::default();
        let mut host = Host::default();
        let inputs = state.power_on(&mut devices, &host, &started.power_on.unwrap_or_default());
        let tick = Tick {
            number: 0,
            sync: "power-on",
            inputs: &inputs,
            spun: None,
            next: None,
        };
        Simulation::power_on(&mut state, &tick);
        // The intro, played live: Esc ends it.
        assert_eq!(state.waits_at(), "show", "the intro");
        skip_show(&mut state, &mut devices, &mut host, &mut 1);
        assert_eq!(state.stage, crate::Stage::MainMenu, "the main menu after the intro");
        let (d, h, n) = (&mut devices, &mut host, &mut 1u64);
        run(&mut state, d, h, 20, n);
        // Start New Game, pressed: the story waits for the button to be let go (+013ED), then plays; Esc ends it, and
        // the new game's choice waits.
        let b = program().u16s(0x38A60 + 0x62, 4);
        h.mouse = Some((f32::from(b[0] + b[2] / 2), f32::from(b[1] + b[3] / 2)));
        run(&mut state, d, h, 5, n);
        h.buttons = 1;
        run(&mut state, d, h, 10, n);
        assert_eq!(state.waits_at(), "show", "Start New Game clicked: the story, the button held");
        h.buttons = 0;
        run(&mut state, d, h, 10, n);
        skip_show(&mut state, d, h, n);
        assert_eq!(state.stage, crate::Stage::Creation, "the story ended by Esc");
        assert_eq!(state.creation, crate::creation::Creation::ClassHow, "no option picked yet");
    }

    /// Played live from power-on (`rrc start cell --tick 0`'s folder; skipped without it), as a player would: the
    /// main menu's Start New Game, the class's choice (Select), the list's first class (Enter), a name, the gender
    /// (M), a province clicked and kept (Y), the bonus points to the strength (the up arrow), Done (Esc), the
    /// attributes saved (S), the first face (Done), and into the start dungeon.
    #[test]
    fn played_live_from_power_on_a_new_game_reaches_the_dungeon() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.rrc/start/cell-0");
        if !dir.join("state.json").is_file() {
            return;
        }
        let started = rrc_runtime::started::<Arena>(&dir).unwrap();
        let mut state = started.state;
        let mut devices = Devices::default();
        let mut host = Host::default();
        let inputs = state.power_on(&mut devices, &host, &started.power_on.unwrap_or_default());
        let tick = Tick {
            number: 0,
            sync: "power-on",
            inputs: &inputs,
            spun: None,
            next: None,
        };
        Simulation::power_on(&mut state, &tick);
        // The intro, played live: Esc ends it.
        assert_eq!(state.waits_at(), "show", "the intro");
        skip_show(&mut state, &mut devices, &mut host, &mut 1);
        assert_eq!(state.stage, crate::Stage::MainMenu, "the main menu after the intro");
        // The main menu's Start New Game's key (its button's +59h), as a scan code.
        let letter = program().bytes(0x38A60 + 0x62 + 0x59, 1)[0];
        let code = (0..0x60u8)
            .find(|&c| program().bytes(PLAIN + u32::from(c), 1)[0] == letter.to_ascii_lowercase());
        let (d, h, n) = (&mut devices, &mut host, &mut 1u64);
        run(&mut state, d, h, 20, n);
        key(&mut state, d, h, code.unwrap_or(0x1F), n);
        // The story, its FLC's frames at its own wait: a key ends it.
        assert_eq!(state.waits_at(), "show", "Start New Game's story");
        run(&mut state, d, h, 20, n);
        key(&mut state, d, h, 0x01, n);
        assert_eq!(state.stage, crate::Stage::Creation, "Start New Game");
        for code in [0x1F, 0x1C, 0x1E, 0x1C, 0x32] {
            key(&mut state, d, h, code, n);
        }
        assert_eq!(
            state.creation,
            crate::creation::Creation::Race,
            "at the provinces' map"
        );
        // The province's question waits for a key (Rrecreate's live message box), then the map.
        assert_eq!(state.waits_at(), "message", "the province's question");
        answer(&mut state, d, h, n);
        let skyrim = crate::regions::PROVINCES
            .point_in(2)
            .expect("a point of Skyrim's");
        click(&mut state, d, h, skyrim, n);
        assert_eq!(
            state.creation,
            crate::creation::Creation::RaceConfirm,
            "a province picked"
        );
        key(&mut state, d, h, 0x15, n);
        // The story's four boxes, then the first roll's.
        assert_eq!(
            state.message_waits, 5,
            "the story's boxes and the first roll's"
        );
        answer(&mut state, d, h, n);
        assert_eq!(
            state.creation,
            crate::creation::Creation::Attributes,
            "the attributes"
        );
        // The up arrow beside the strength, above its middle: a click (held 140 ms, the mouse still) a point; the
        // arrows' 20 retraces waited out before the next poll (Rrecreate D143).
        let bonus = state.creating.bonus;
        let up = (0x29, state.creating.arrows_y + 2);
        click(&mut state, d, h, up, n);
        assert_eq!(state.creating.bonus, bonus - 1, "one point a click");
        // Done and Save with points left: "You must distribute all your bonus points." waits, then the screen again.
        let done = program().u16s(0x32760 + 0x5312, 4);
        let done = (done[0] + done[2] / 2, done[1] + done[3] / 2);
        let save = crate::creation::keep_box().boxes()[0];
        let save = (save[0] + save[2] / 2, save[1] + save[3] / 2);
        click(&mut state, d, h, done, n);
        click(&mut state, d, h, save, n);
        assert_eq!(state.waits_at(), "message", "the points left's message");
        answer(&mut state, d, h, n);
        assert_eq!(
            state.creation,
            crate::creation::Creation::Attributes,
            "the screen again"
        );
        assert_eq!(state.creating.bonus, bonus - 1, "the points as they were");
        for _ in 1..bonus {
            let up = (0x29, state.creating.arrows_y + 2);
            click(&mut state, d, h, up, n);
        }
        assert_eq!(state.creating.bonus, 0, "the bonus points spent");
        // Done, then Save, clicked.
        click(&mut state, d, h, done, n);
        assert_eq!(state.creation, crate::creation::Creation::Keep, "kept?");
        click(&mut state, d, h, save, n);
        assert_eq!(state.waits_at(), "message", "the face's message");
        answer(&mut state, d, h, n);
        assert_eq!(state.creation, crate::creation::Creation::Face, "the face");
        // Done (the face's second button, 3276:5E90's), then the story's cinematic, its frames at its own wait: with
        // no sound playing each chunk of its narration has ended at the next frame, and its pages turn to the text's
        // end.
        let done = program().u16s(0x32760 + 0x5E90 + 0x62, 4);
        click(
            &mut state,
            d,
            h,
            (done[0] + done[2] / 2, done[1] + done[3] / 2),
            n,
        );
        assert_eq!(state.waits_at(), "cinematic", "the story's cinematic");
        for _ in 0..60 {
            if state.live_cinematic.is_none() {
                break;
            }
            run(&mut state, d, h, 20, n);
        }
        assert_eq!(state.stage, crate::Stage::Game, "in the start dungeon");
        let frames = state.clock.frames;
        run(&mut state, d, h, 60, n);
        assert!(
            state.clock.frames > frames,
            "the world's passes run: {frames}, {}",
            state.clock.frames
        );
    }

    #[test]
    fn keys_set_their_states_and_queue_their_characters() {
        let mut k = Keyboard {
            keys: [0; 128],
            queue: [0; 111],
        };
        k.set(WRITE, RING);
        k.set(READ, RING);
        // The tables, as the program's data has them: 'e' at 12h, 'E' shifted.
        let (plain, shifted) = (
            |c: u8| program().bytes(PLAIN + u32::from(c), 1)[0],
            |c: u8| program().bytes(SHIFTED + u32::from(c), 1)[0],
        );
        if plain(0x12) != b'e' || shifted(0x12) != b'E' {
            return; // Without the person's copy of the game there are no tables to test with.
        }
        k.interrupt(0x12);
        assert_eq!(
            (
                k.keys[0x12],
                k.word(COUNT),
                k.queue[usize::from(RING - QUEUE_DS)]
            ),
            (0xFF, 1, b'e')
        );
        k.interrupt(0x92);
        assert_eq!(k.keys[0x12], 0, "let go");
        // Left Shift down is Right Shift's too, and shifts.
        k.interrupt(0x2A);
        assert_eq!((k.keys[LEFT_SHIFT], k.keys[RIGHT_SHIFT]), (0xFF, 0xFF));
        k.interrupt(0x12);
        assert_eq!(k.queue[usize::from(RING - QUEUE_DS) + 1], b'E');
        k.interrupt(0xAA);
        assert_eq!((k.keys[LEFT_SHIFT], k.keys[RIGHT_SHIFT]), (0, 0));
        // After F0h, a release (quirk key_f0_prefix kept).
        k.interrupt(0x12);
        k.interrupt_as(0xF0, true);
        k.interrupt_as(0x12, true);
        assert_eq!(k.keys[0x12], 0);
        // Fixed, F0h is key 70h's release, and the next byte a press.
        k.keys[0x70] = 0xFF;
        k.interrupt_as(0xF0, false);
        k.interrupt_as(0x12, false);
        assert_eq!((k.keys[0x70], k.keys[0x12]), (0, 0xFF));
    }

    /// `key_overflow_marks_last` both ways: from the ring's middle, E pressed and let go until the ring is full (its
    /// 100 bytes, the write pointer one behind the read one), then F pressed: kept, the overflow left set, F's press
    /// marks E (the last code kept) down and F not; fixed, F is down.
    #[test]
    fn a_press_past_a_full_queue_both_ways() {
        if program().bytes(PLAIN + 0x12, 1)[0] != b'e' {
            return; // Without the person's copy of the game there are no tables to test with.
        }
        let pressed = || {
            let mut k = Keyboard::new();
            k.set(WRITE, RING + 50);
            k.set(READ, RING + 50);
            while k.word(OVERFLOW) == 0 {
                k.interrupt(0x12);
                k.interrupt(0x92);
            }
            assert_eq!(k.word(COUNT), 99, "the ring full but one");
            k.interrupt(0x21);
            (k.keys[0x12], k.keys[0x21])
        };
        assert_eq!(pressed(), (0xFF, 0));
        rrc_runtime::fix("key_overflow_marks_last");
        assert_eq!(pressed(), (0, 0xFF));
    }

    /// `key_ring_full_unwrapped` both ways: from the ring emptied (both pointers at its start), E pressed 100 times
    /// and F once: kept, no overflow, the count 101 and F over the first E; fixed, the 100th E sets the overflow, the
    /// count 99 and the first E kept.
    #[test]
    fn a_full_ring_from_its_start_both_ways() {
        if program().bytes(PLAIN + 0x21, 1)[0] != b'f' {
            return; // Without the person's copy of the game there are no tables to test with.
        }
        let typed = || {
            let mut k = Keyboard::new();
            for _ in 0..100 {
                k.interrupt(0x12);
                k.interrupt(0x92);
            }
            k.interrupt(0x21);
            (k.word(OVERFLOW), k.word(COUNT), k.queue[usize::from(RING - QUEUE_DS)])
        };
        assert_eq!(typed(), (0, 101, b'f'));
        rrc_runtime::fix("key_ring_full_unwrapped");
        assert_eq!(typed(), (0xFFFF, 99, b'e'));
    }
}
