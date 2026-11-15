//! The main menu (`+010C9`, from the game's main `+0102E` after the start-up): the intro (`+01246`) once, then
//! round after round its picture (`menu.img`, `+056CC`) and its screen of buttons (`buttons.rs`: Load Saved
//! Game, Start New Game, Exit), the palette faded to black after it (`+16EF2`); by `button_index`: 0, the load
//! screen and round again; 2, the program ends; 1, a new game: its intro (`+01323`), the character made
//! (`+13DD8`), its cinematic (`+1ED99`), then the game (`+00C66`).

use rrc_runtime::Tick;

use crate::{Arena, Modal, Stage, unported};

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
            _ => unported("the main menu's Exit (ACD.EXE+011B1): the program ends"),
        }
    }

    /// `+0117E`: the music let go (`+2FE28`), the first game's state (`first_game`: what a save doesn't hold), the
    /// screen black, `pal.col`, `player_state` | 4 and the load screen; a game loaded, its end enters the world
    /// (`Arena::click`, `+0A232`).
    fn load_from_menu(&mut self, tick: &Tick) {
        self.music_driver.stop_song();
        self.first_game();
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

    /// `+01130` on: the new game's intro (`+01323`: its music, `scroll.flc`, the story's scrolls until a key is
    /// down), then the character made (`+13DD8`).
    fn new_game(&mut self, tick: &Tick) {
        // +01323: the music let go (+2FE28), the intro's song (+2FA0F with DS:4D87), its screens, the song let go.
        self.music_driver.stop_song();
        self.music_driver.start_song(&crate::music::name_at(NEW_GAME_SONG), self.settings.music_volume);
        unported("the new game's intro (ACD.EXE+01323): scroll.flc and the story's scrolls");
        self.music_driver.stop_song();
        self.stage = Stage::Creation;
        self.begin_creation(tick);
    }
}
