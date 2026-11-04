//! The screens the command keys open over the world, at their click ticks (`wait_for_click`'s polls): the game
//! menu (`game_menu`, ACD.EXE+2542A). Each click tick is one poll; a click on a button runs it, and a button
//! answers with its carry whether the menu closes. SAVE GAME opens the save screen (`saving.rs`).

use rrc_runtime::Tick;
use rrc_runtime::original::program;

use crate::commands::Commands;
use crate::{Arena, unported};

/// The game menu's buttons (DS:5C2C): x0, y0, x1, y1, the handler's near address in segment 3542h (FFFFh:
/// CONTINUE, which closes it), to the first x of FFFFh.
const MENU_BUTTONS: u32 = 0x4162C;
const MENU_BUTTONS_MAX: usize = 16;
const CLOSE: u16 = 0xFFFF;
/// The handlers, by their near address.
const NEW_GAME: u16 = 0x0627;
const LOAD_GAME: u16 = 0x061E;
const SAVE_GAME: u16 = 0x0617;
const DROP_TO_DOS: u16 = 0x05DB;
const SOUND_UP: u16 = 0x0785;
const MUSIC_UP: u16 = 0x079C;
const SOUND_DOWN: u16 = 0x07C6;
const MUSIC_DOWN: u16 = 0x07DE;
const DETAIL: u16 = 0x0653;
/// The detail bar's left (its button's x0, DS:5C86).
const DETAIL_LEFT: u16 = 203;
/// The volumes' most.
const LOUDEST: u8 = 100;

impl Arena {
    /// `game_menu` (ACD.EXE+2542A) at a click tick: Esc's menu, drawn when it opened (the presentation's:
    /// `interface::Menu`), waits for a click (`wait_for_click`); a click on a button runs it (the pointer taken
    /// off first, +0541E, and drawn again after, +05454), and true when the menu closes. A click on no button,
    /// or Esc (x FFFF, signed below every button), waits for another.
    pub(crate) fn game_menu_click(&mut self, tick: &Tick) -> bool {
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        let Some((x, y)) = commands.poll_click(tick) else {
            return false;
        };
        if commands.joystick_button(0x20) {
            return true;
        }
        let words = program().u16s(MENU_BUTTONS, MENU_BUTTONS_MAX * 5);
        let buttons: Vec<&[u16]> = words
            .chunks_exact(5)
            .take_while(|b| b[0] != 0xFFFF)
            .collect();
        let (sx, sy) = (x as i16, y as i16);
        let hit = buttons.iter().find(|b| {
            sx >= b[0] as i16 && sx <= b[2] as i16 && sy >= b[1] as i16 && sy <= b[3] as i16
        });
        match hit.map(|b| b[4]) {
            None => false,
            // ACD.EXE+254D4 clears bit 0 of DS:A902 (the screen's) as it closes.
            Some(CLOSE) => true,
            Some(handler) => self.menu_button(handler, x, tick),
        }
    }

    /// A button's handler (segment 3542h): its carry, whether the menu closes. The settings' buttons redraw
    /// their box (+25C28) or the bar (+25C68): the presentation's, from the settings.
    fn menu_button(&mut self, handler: u16, x: u16, tick: &Tick) -> bool {
        let s = &mut self.settings;
        match handler {
            // +25BA5, +25BE6: the sound's volume a step up or down, within 0 to 100.
            SOUND_UP if s.sound_volume < LOUDEST => s.sound_volume += 1,
            SOUND_DOWN if s.sound_volume > 0 => s.sound_volume -= 1,
            // +25BBC, +25BFE: the music's, and the music driver told (+10DB8: not ported, nor the music).
            MUSIC_UP if s.music_volume < LOUDEST => s.music_volume += 1,
            MUSIC_DOWN if s.music_volume > 0 => s.music_volume -= 1,
            SOUND_UP | SOUND_DOWN | MUSIC_UP | MUSIC_DOWN => {}
            // +25A73: the detail from where the bar was clicked, a step each 5 pixels from 6.
            DETAIL => s.detail = u16::from((x.wrapping_sub(DETAIL_LEFT) / 5) as u8) + 6,
            NEW_GAME => unported("the game menu's NEW GAME (ACD.EXE+25A47)"),
            // +25A3E: the load screen, and the carry once it ended.
            LOAD_GAME => return self.load_game(tick),
            // +25A37: the save screen, and the carry (the menu closes) once it ended.
            SAVE_GAME => return self.save_game(tick),
            DROP_TO_DOS => unported("the game menu's DROP TO DOS (ACD.EXE+259FB)"),
            other => unported(&format!("the game menu's button at 3542:{other:04X}")),
        }
        false
    }
}
