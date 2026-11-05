//! The character's creation (`+13DD8`, from the main menu's Start New Game). Its start: the creation's music
//! (`+2FA0F` with DS:3ECF), DS:12BA 1, `input_flags` & FDFFh, `player_state` | 10h, DS:1299 0, `game_minutes` 0;
//! the player's record cleared (DS:01A4, 41Eh bytes), and DS:0F76 (0Bh), DS:0E6E (A4h, the quests) and the D0h
//! after those (its SI is set to DS:0DCA, but the clear goes on from DI: DS:0F12 to 0FE1); `+1EC67` (DS:0AB2 FFh,
//! DS:0FDD to 0FEF 0, DS:0FE4 FFh), DS:0FD4 to 0FDD FFh, the keys empty (C5h each); a font (DS:3EF2) and a
//! picture (DS:3AE0) loaded (the presentation's). Then its screens: how the class is chosen (`+13EF9`), ...

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::{Arena, Creature, Item, unported};

/// The record's item slots (types.toml's `creature`: `item[40]`).
const ITEMS: usize = 40;
/// The keys' slots, empty (C5h).
const KEYS: usize = 12;
const NO_KEY: u8 = 0xC5;
/// The player's block's bytes the start clears or sets (DS offsets, the carried `saved.engine`'s).
const CLEARED: [std::ops::Range<usize>; 4] = [0x01A4..0x05C2, 0x0F76..0x0F81, 0x0E6E..0x0F12, 0x0F12..0x0FE2];
/// "How do you wish\rto select your class?\r" (3276:3520), which `+08D14` (sprintf, no format in it) copies to
/// DS:1044, the box's title; its letters (DS:3F6A, "GS") and options (DS:3F6D: Generate, Select).
const CLASS_HOW: u32 = 0x32760 + 0x3520;
const CLASS_LETTERS: u16 = 0x3F6A;
const CLASS_OPTIONS: u16 = 0x3F6D;
/// The whole screen's clip (`clip_rect`), which the creation's screens draw in, and the tiles its boxes are
/// made of: `parch.cif`'s 20 by 20 (DS:3AE0, `+0756C` reads them into DS:1038, `+09AF8` makes them current).
const SCREEN_CLIP: [u16; 4] = [0, 0, 319, 199];
const PARCHMENT: (u16, u16) = (20, 20);

/// Where the creation waits: the port's own, unmapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Creation {
    /// `+13EF9`'s choice box: how the class is chosen (Generate, Select).
    #[default]
    ClassHow,
}

/// `+13EF9`'s choice box.
fn class_how() -> ChoiceBox {
    let mut b = ChoiceBox::in_program(0x1044, CLASS_LETTERS, CLASS_OPTIONS, SCREEN_CLIP, PARCHMENT);
    b.title = crate::choice::text(CLASS_HOW);
    b
}

impl Arena {
    /// `+13DD8`'s start, then the first screen to its wait.
    pub(crate) fn begin_creation(&mut self, tick: &Tick) {
        unported("the creation's music (ACD.EXE+2FA0F with DS:3ECF)");
        self.movement.input_flags &= 0xFDFF;
        self.player.state |= 0x10;
        self.clock.minutes = 0;
        self.player.record = Creature {
            items: vec![Item::default(); ITEMS],
            ..Creature::default()
        };
        for range in CLEARED {
            for at in range {
                self.saved.set_engine_byte(at, 0);
            }
        }
        // +1EC67.
        self.saved.set_engine_byte(0x0AB2, 0xFF);
        for at in 0x0FDD..0x0FF0 {
            self.saved.set_engine_byte(at, 0);
        }
        self.saved.set_engine_byte(0x0FE4, 0xFF);
        for at in 0x0FD4..0x0FDE {
            self.saved.set_engine_byte(at, 0xFF);
        }
        self.player.keys = vec![NO_KEY; KEYS];
        for at in 0x0652..0x0652 + KEYS {
            self.saved.set_engine_byte(at, NO_KEY);
        }
        self.class_how(tick);
    }

    /// `+13EF9`: the palette black (+16EF6), the screen cleared, `startgam.mnu` drawn (+17619 with 40h), the font
    /// DS:1026's (the presentation's), then how the class is chosen in a choice box, to its poll.
    fn class_how(&mut self, tick: &Tick) {
        self.creation = Creation::ClassHow;
        if !self.open_choice(tick, &class_how()) {
            return;
        }
        self.creation_tick(tick, false);
    }

    /// A tick at one of the creation's waits (`polled`: from its poll), and on to the next.
    pub(crate) fn creation_tick(&mut self, tick: &Tick, polled: bool) {
        let (mut polls, mut passed) = (0u64, 0u64);
        let mut arrived = !polled;
        loop {
            if arrived {
                let more = tick.inputs.more_rounds() || tick.spun.is_some_and(|spun| passed < spun);
                if self.reaches("choice_wait", tick) || (polls >= 2 && !more) {
                    return;
                }
                passed += 1;
            }
            polls += 1;
            match self.creation {
                Creation::ClassHow => match self.choice_poll(tick, &class_how()) {
                    None => {}
                    // +13F46: 0, Generate: the questions; else (Select, or cancelled) the classes' list (+13F95).
                    Some(Some(0)) => {
                        unported("the class from the ten questions (ACD.EXE+13F4A)");
                        return;
                    }
                    Some(_) => {
                        unported("the class from the list (ACD.EXE+13FB8)");
                        return;
                    }
                },
            }
            arrived = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_is_chosen_in_a_choice_box() {
        let b = class_how();
        assert_eq!(b.title, b"How do you wish\rto select your class?\r");
        assert_eq!(b.letters, b"GS");
        assert_eq!(b.options, [b"Generate\r".to_vec(), b"Select\r".to_vec()]);
    }
}
