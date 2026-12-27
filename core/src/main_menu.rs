//! The main menu (`+010C9`, from the game's main `+0102E` after the start-up): the intro (`+01246`) once, then
//! round after round its picture (`menu.img`, `+056CC`) and its screen of buttons (`buttons.rs`: Load Saved
//! Game, Start New Game, Exit), the palette faded to black after it (`+16EF2`); by `button_index`: 0, the load
//! screen and round again; 2, the program ends; 1, a new game: its intro (`+01323`), the character made
//! (`+13DD8`), its cinematic (`+1ED99`), then the game (`+00C66`).

use rrc_runtime::Tick;

use crate::{Arena, Modal, Stage};

/// The main menu's buttons, by `button_index`.
const LOAD: u16 = 0;
const NEW_GAME: u16 = 1;
/// The new game's intro's song (DS:4D87).
const NEW_GAME_SONG: u16 = 0x4D87;
/// The load screen's palette (DS:1304).
const PALETTE: &str = "pal.col";

impl Arena {
    /// A tick at the main menu's poll (`button_wait`): its rounds; closed, by the button.
    pub(crate) fn main_menu(&mut self, tick: &Tick) {
        if !self.run_buttons(tick, true) {
            return;
        }
        // +0111A: the palette faded to black (+16EF2: DS:929E's 768 bytes 0, +05E3E), the presentation's.
        match self.buttons.index {
            NEW_GAME => self.new_game(tick),
            LOAD => self.load_from_menu(tick),
            // +011B1, Drop to Dos: the music let go (+2FE28), and the program ends as DROP TO DOS ends it (`+220CD`).
            _ => {
                self.drawn.push(crate::drawn::Drawn::Darkened);
                self.music_driver.stop_song(tick);
                self.dropped_files();
                self.ended = true;
            }
        }
    }

    /// `+0117E`: the music let go (`+2FE28`), the first game's state (`first_game`: what a save doesn't hold), the
    /// screen black, `pal.col`, `player_state` | 4 and the load screen; a game loaded, its end enters the world
    /// (`Arena::click`, `+0A232`).
    fn load_from_menu(&mut self, tick: &Tick) {
        // +0111A's fade to black first (+16EF2), from the screen the polls left.
        self.drawn.push(crate::drawn::Drawn::Darkened);
        self.music_driver.stop_song(tick);
        self.first_game(tick);
        // +01188: the buffer cleared and copied to the screen; `pal.col` (DS:1304) read and given to the DAC.
        self.drawn.extend([
            crate::drawn::Drawn::Cleared,
            crate::drawn::Drawn::Copied,
            crate::drawn::Drawn::Palette(PALETTE.into()),
        ]);
        self.player.state |= 4;
        self.stage = Stage::Game;
        self.modal = Modal::Save;
        if self.load_game(tick) {
            self.load_closed(tick);
        }
    }

    /// `+01130` on: the new game's story (`+01323`: its music, `scroll.flc`, the story's pictures until Esc), then
    /// the character made (`+13DD8`).
    fn new_game(&mut self, tick: &Tick) {
        // +01323: the music let go (+2FE28), the story's song (+2FA0F with DS:4D87), the story (`story.rs`), the song
        // let go, the palette black (+16EF2, the presentation's).
        // After the polls before the click, +0111A's fade to black (+16EF2), the story's first step, before the music
        // is let go. Played live (no recorded run), the story goes on at the ticks of its own wait (`show_tick`).
        self.drawn.push(crate::drawn::Drawn::Show);
        self.story = Some(crate::story::Story { shown: vec![crate::story::Step::Black] });
        self.music_driver.stop_song(tick);
        self.music_driver.start_song(&crate::music::name_at(NEW_GAME_SONG), self.settings.music_volume);
        if !crate::story::recorded(tick) {
            self.live_story = Some(crate::story::Live::new(crate::story::Show::Story));
            return;
        }
        let mut story = self.show(crate::story::Show::Story, tick);
        story.shown.insert(0, crate::story::Step::Black);
        self.story = Some(story);
        self.after_story_scroll(tick);
    }

    /// Played live, a show's next step; at its end what follows it: the intro's, the main menu; the story's, the rest
    /// of `+01323` and the creation.
    pub(crate) fn show_tick(&mut self, tick: &Tick) {
        let Some(mut live) = self.live_story.take() else { return };
        if self.show_step(&mut live, tick) {
            // The next screen drawn at this tick, after the show's last steps (its fade to black).
            match live.show {
                crate::story::Show::Intro => self.main_menu_first(tick),
                crate::story::Show::Story => self.after_story_scroll(tick),
            }
        } else {
            self.live_story = Some(live);
        }
    }

    /// `+010E2`, the main menu's round after a load screen cancelled: `pointer_drawn` & FFFEh, the screen's clip
    /// (`+09A9C`), the buffer cleared, then `menu.img` and the buttons as after the intro. `player_state` keeps the 4
    /// `+0119D` set until a round's choice (+01167 for a new game, +0119D again for a load).
    pub(crate) fn main_menu_round(&mut self, tick: &Tick) {
        self.drawn.push(crate::drawn::Drawn::PointerForgotten);
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.main_menu_first(tick);
    }

    /// `+010C9`'s round after the intro: the free disk's check (`+16E14`: under 5 MB a message, not ported), then
    /// the main menu's screen of buttons, its first round to its poll: `button_index` 0, the key queue emptied, the
    /// button that chose NEW GAME (or ended the intro) let go.
    pub(crate) fn main_menu_first(&mut self, tick: &Tick) {
        self.stage = Stage::MainMenu;
        self.drawn.push(crate::drawn::Drawn::MainMenu);
        self.enter(crate::buttons::Screen::MainMenu);
        self.round_begun(tick);
    }

    /// `+01388`: the song let go, the palette black (+16EF2, the presentation's); then `+13DD8`, the character made.
    fn after_story_scroll(&mut self, tick: &Tick) {
        self.music_driver.stop_song(tick);
        self.story.get_or_insert_default().shown.push(crate::story::Step::Black);
        self.stage = Stage::Creation;
        self.begin_creation(tick);
    }
}
