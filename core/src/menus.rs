//! The screens the command keys open over the world, at their click ticks (`wait_for_click`'s polls): the game
//! menu (`game_menu`, ACD.EXE+2542A). Each click tick is one poll; a click on a button runs it, and a button
//! answers with its carry whether the menu closes. SAVE GAME opens the save screen (`saving.rs`).

use rrc_runtime::Tick;
use rrc_runtime::original::program;

use crate::actions;
use crate::choice::ChoiceBox;
use crate::commands::Commands;
use crate::{Arena, unported};

/// DROP TO DOS's choice box (`+1621F`, `+16229`): its title (DS:4B50), its letters and options (yes, no), in the
/// screen's clip, of DS:1036's tiles, its texts in C0h (DS:9288).
fn drop_box() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(
        0x4B50,
        0x4B60,
        0x4B63,
        crate::interface::SCREEN_CLIP,
        crate::interface::MARBLE,
    );
    b.colour = 0xC0;
    b
}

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
    /// or Esc (x FFFF, signed below every button), waits for another. A button that leaves the menu as it was (the
    /// volumes, the detail) goes back to the wait (+254C3), which a held button passes round again with no tick: the
    /// volume a step each round (`arrives`: as many as the original went round). Esc is no answer here (the wait takes it only
    /// with `player_state` & 2, which the list of saved games alone sets: quirk `game_menu_ignores_escape`); fixed, pressed
    /// again it closes the menu, as CONTINUE does.
    pub(crate) fn game_menu_click(&mut self, tick: &Tick) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut arrived = false;
        loop {
            if arrived {
                if self.arrives("click", tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let mut commands = Commands {
                keys: &mut self.keys,
                movement: &mut self.movement,
                mouse: &mut self.mouse,
                weapon: &mut self.weapon,
                player: &mut self.player,
                flags: &mut self.flags,
            };
            let clicked = commands.poll_click(tick);
            // +16FA2: the poll copied the buffer, with the settings as the last round drew them.
            self.menu_settings = Some(self.settings.clone());
            let Some((x, y)) = clicked else {
                if rrc_runtime::keeps("game_menu_ignores_escape") || !commands.key_pressed(tick, actions::MENU) {
                    return false;
                }
                self.menu_pointer = Some((commands.mouse.x, commands.mouse.y));
                return true;
            };
            let commands = Commands {
                keys: &mut self.keys,
                movement: &mut self.movement,
                mouse: &mut self.mouse,
                weapon: &mut self.weapon,
                player: &mut self.player,
                flags: &mut self.flags,
            };
            // Where the poll drew the pointer, which a button that waits (DROP TO DOS's box) leaves on the screen.
            let pointer = (commands.mouse.x, commands.mouse.y);
            if commands.joystick_button(0x20) {
                return true;
            }
            let words = program().u16s(MENU_BUTTONS, MENU_BUTTONS_MAX * 5);
            let buttons: Vec<&[u16]> = words
                .chunks_exact(5)
                .take_while(|b| b[0] != 0xFFFF)
                .collect();
            self.menu_pointer = Some(pointer);
            let (sx, sy) = (x as i16, y as i16);
            let hit = buttons.iter().find(|b| {
                sx >= b[0] as i16 && sx <= b[2] as i16 && sy >= b[1] as i16 && sy <= b[3] as i16
            });
            match hit.map(|b| b[4]) {
                None => return false,
                // ACD.EXE+254D4 clears bit 0 of DS:A902 (the screen's) as it closes.
                Some(CLOSE) => return true,
                Some(handler @ (SOUND_UP | SOUND_DOWN | MUSIC_UP | MUSIC_DOWN | DETAIL)) => {
                    self.menu_button(handler, x, tick);
                }
                Some(handler) => return self.menu_button(handler, x, tick),
            }
        }
    }

    /// `menu_drop_to_dos` (ACD.EXE+259FB): the texts' font and tiles made current (+09AE6, +09AF8: DS:1026's, DS:1036's)
    /// and their colour C0h, then a yes and no choice box (`+1621F`) to its poll. No carry: the menu stays.
    fn drop_to_dos(&mut self, tick: &Tick) -> bool {
        if !self.open_choice(tick, &drop_box()) {
            return false;
        }
        self.dropping = true;
        self.run_dropping(tick, true);
        false
    }

    /// A tick at DROP TO DOS's wait (`choice_wait`). False: the menu stays.
    pub(crate) fn dropping_tick(&mut self, tick: &Tick) -> bool {
        self.run_dropping(tick, false);
        false
    }

    /// From the choice box's wait on (as `rest::run_camp`): reached in the pass (`arrived`), it is the next tick if the
    /// hit counts; else polled, and on. Yes: the program ends (`+220CD`: its memory, the sound drivers and the screen's
    /// mode given back, and its files deleted: `Arena::dropped_files`); no, or cancelled, the menu again.
    fn run_dropping(&mut self, tick: &Tick, mut arrived: bool) {
        let (mut polled, mut passed) = (0, 0);
        loop {
            if arrived {
                if self.arrives("choice_wait", tick, polled, passed) {
                    return;
                }
                passed += 1;
            }
            polled += 1;
            if let Some(choice) = self.choice_poll(tick, &drop_box()) {
                self.dropping = false;
                if choice == Some(0) {
                    self.pause_left(tick);
                    self.dropped_files();
                    self.ended = true;
                }
                return;
            }
            arrived = true;
        }
    }

    /// Quirk `pause_exit_cut` (`+25A19`): the program left from the game menu with nothing before it. Fixed, as from the main
    /// menu's Exit (`Arena::main_menu`): the palette faded to black, the music let go.
    fn pause_left(&mut self, tick: &Tick) {
        if !rrc_runtime::keeps("pause_exit_cut") {
            self.drawn.push(crate::drawn::Drawn::Darkened);
            self.music_driver.stop_song(tick);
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
            // +25BBC, +25BFE: the music's, and the music driver told (+25BDD, +25C1F: `+10DB8`).
            MUSIC_UP if s.music_volume < LOUDEST => {
                s.music_volume += 1;
                self.music_driver.volume_set(self.settings.music_volume);
            }
            MUSIC_DOWN if s.music_volume > 0 => {
                s.music_volume -= 1;
                self.music_driver.volume_set(self.settings.music_volume);
            }
            SOUND_UP | SOUND_DOWN | MUSIC_UP | MUSIC_DOWN => {}
            // +25A73: the detail from where the bar was clicked, a step each 5 pixels from 6.
            DETAIL => s.detail = u16::from((x.wrapping_sub(DETAIL_LEFT) / 5) as u8) + 6,
            // +25A47: `town_back`'s x 0, `world_flags` | 80h (world_loop ends at its next pass's top), `player_flags` |
            // 8000h (the game ended: the loop over places returns, and the game's main its menu again, `+010B0`), the
            // running game's log and towns' files deleted (DS:5CAF `log`, DS:5CB6 `re*`, DS:5CBD `in*`); the carry.
            NEW_GAME => {
                if let Some(x) = self.town.back.get_mut(0) {
                    *x = 0;
                }
                self.flags.world |= 0x80;
                self.player.flags |= 0x8000;
                self.delete_running_game();
                return true;
            }
            // +25A3E: the load screen, and the carry once it ended.
            LOAD_GAME => return self.load_game(tick),
            // +25A37: the save screen, and the carry (the menu closes) once it ended.
            SAVE_GAME => return self.save_game(tick),
            DROP_TO_DOS => return self.drop_to_dos(tick),
            other => unported(&format!("the game menu's button at 3542:{other:04X}")),
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use rrc_runtime::{Simulation, Tick};

    use crate::Arena;
    use crate::drawn::Drawn;

    #[test]
    fn the_program_left_from_the_game_menu_both_ways() {
        if std::env::var_os("RRC_GAME").is_none() {
            eprintln!("skipped: no game (RRC_GAME)");
            return;
        }
        let left = || {
            let mut a = Arena::start();
            a.music_driver.song_file = Some(1);
            let inputs = rrc_platform::inputs(&[]);
            a.pause_left(&Tick { number: 1, sync: "choice_wait", inputs: &inputs, spun: None, next: None });
            (a.drawn.contains(&Drawn::Darkened), a.music_driver.song_file.is_none())
        };
        assert_eq!(left(), (false, false), "at once");
        rrc_runtime::fix("pause_exit_cut");
        assert_eq!(left(), (true, true), "the screen dark first, the song let go");
    }
}
