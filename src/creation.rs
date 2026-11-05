//! The character's creation (`+13DD8`, from the main menu's Start New Game). Its start: the creation's music
//! (`+2FA0F` with DS:3ECF), DS:12BA 1, `input_flags` & FDFFh, `player_state` | 10h, DS:1299 0, `game_minutes` 0;
//! the player's record cleared (DS:01A4, 41Eh bytes), and DS:0F76 (0Bh), DS:0E6E (A4h, the quests) and the D0h
//! after those (its SI is set to DS:0DCA, but the clear goes on from DI: DS:0F12 to 0FE1); `+1EC67` (DS:0AB2 FFh,
//! DS:0FDD to 0FEF 0, DS:0FE4 FFh), DS:0FD4 to 0FDD FFh, the keys empty (C5h each); a font (DS:3EF2) and a
//! picture (DS:3AE0) loaded (the presentation's). Then its screens: how the class is chosen (`+13EF9`), ...

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::choice::ChoiceBox;
use crate::listbox::Spec;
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
/// The classes' list (`+13FB8`): the classes by their place in it (DS:2AEE, 18), in the list box of kind 6
/// (`+17074`: popup2.img, the title DS:3F56 at (160, 32), its spec DS:515A), its rows the font's (DS:1026's,
/// font_a.dat: `+17074` makes it current).
const CLASSES: u32 = DS + 0x2AEE;
const CLASS_COUNT: u16 = 18;
const CLASS_LIST: Spec = Spec { at: 0x515A };
const LIST_FONT: u32 = 0x3F47C;
/// The image's data segment.
const DS: u32 = 0x3BA00;
/// The weapons' tables `+201F2` makes a weapon from, by its kind: the hands (DS:229E), the weight (DS:22B0, a
/// word), the price (DS:22D4), the damage (DS:22FB: low, high).
const WEAPON_HANDS: u32 = DS + 0x229E;
const WEAPON_WEIGHTS: u32 = DS + 0x22B0;
const WEAPON_PRICES: u32 = DS + 0x22D4;
const WEAPON_DAMAGE: u32 = DS + 0x22FB;
/// The item `+20971` builds, its flags: 40h in use, 4 (the 1 of a magic one off).
const NEW_ITEM_FLAGS: u8 = 0x44;
/// The item's 19 bytes, and the record's first slot (DS:0212) `+1401C` copies it to.
const ITEM_SIZE: usize = 0x13;
const FIRST_SLOT: usize = 0x0212;

/// Where the creation waits: the port's own, unmapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Creation {
    /// `+13EF9`'s choice box: how the class is chosen (Generate, Select).
    #[default]
    ClassHow,
    /// `+13FB8`'s list box: the class.
    ClassList,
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
        let mut waiting = self.creation;
        loop {
            // A wait of its own: its rounds counted from its arrival.
            if self.creation != waiting {
                (waiting, polls, passed) = (self.creation, 0, 0);
            }
            if arrived {
                let sync = match self.creation {
                    Creation::ClassHow => "choice_wait",
                    Creation::ClassList => "list_wait",
                };
                let more = tick.inputs.more_rounds() || tick.spun.is_some_and(|spun| passed < spun);
                if self.reaches(sync, tick) || (polls >= 2 && !more) {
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
                    Some(_) => self.class_list(tick),
                },
                Creation::ClassList => {
                    if let Some(chosen) = self.list_poll(tick, CLASS_LIST, list_row()) {
                        self.class_chosen(chosen);
                        unported("the name (ACD.EXE+14051)");
                        return;
                    }
                }
            }
            arrived = true;
        }
    }
}

impl Arena {
    /// `+13FB8`: the classes' names listed (DS:1044, the presentation's), `button_flags` 0, and the list box
    /// (`+17074` kind 6: `button_flags` kept and 0, then its loop `+31C30`: & FEh, set up).
    fn class_list(&mut self, tick: &Tick) {
        self.creation = Creation::ClassList;
        self.buttons.flags = 0;
        self.open_list(tick, CLASS_LIST, CLASS_COUNT, list_row());
    }

    /// The list's end: `+17074` puts `button_flags` back (0), and a row at or past the count (a byte's compare)
    /// becomes the last; `+13FB8`: the class its place's (DS:2AEE), the record's +5 (`+13EF9`); and `+1401C`.
    fn class_chosen(&mut self, chosen: u16) {
        self.buttons.flags = 0;
        let mut chosen = chosen;
        if chosen as u8 >= CLASS_COUNT as u8 {
            chosen = (chosen & 0xFF00) | (CLASS_COUNT - 1);
        }
        let class = rrc_runtime::original::program().bytes(CLASSES + u32::from(chosen), 1)[0];
        self.player.record.class = class;
        self.class_weapon(class & 0x1F);
    }

    /// `+1401C`: the class's weapon (`+201F2`, of kind 1 for a class below 6, 2 below 12, else 3) in the record's
    /// first slot, and the weapon's type (`+18C5A`).
    fn class_weapon(&mut self, class: u8) {
        let kind = if class >= 12 {
            3
        } else if class >= 6 {
            2
        } else {
            1
        };
        let bytes = new_weapon(kind);
        for (i, &b) in bytes.iter().enumerate() {
            self.saved.set_engine_byte(FIRST_SLOT + i, b);
        }
        if let Some(slot) = self.player.record.items.first_mut() {
            *slot = Item::from_record(&bytes);
        }
        self.weapon_type();
    }
}

/// The list's rows: its font's first byte.
fn list_row() -> u8 {
    crate::interface::Font::named(LIST_FONT).byte(0)
}

/// `+201F2` with a weapon's kind (BL; not FFh, which picks one at random: not ported) and level 0 (AL): its
/// level then 20, which the kind's (DS:22E6) is at most for the three kinds `+1401C` asks; and `+20971`, its 19
/// bytes: the kind, its weight (+1), hands (+3) and damage (+4, +5); its condition and its most (+6, +8: the
/// weight's high byte times 100, or 50 for 80h, 25 for 40h, `+20C52`); its price (+0Ah: the table's times 3 / 4, at
/// least 1); the flags 44h (+0Eh); not magic (DS:13F4 0): no effect (+0Fh 0) and no material (+10h FFh).
fn new_weapon(kind: u8) -> [u8; ITEM_SIZE] {
    let program = rrc_runtime::original::program();
    let k = u32::from(kind);
    let byte = |at: u32| program.bytes(at, 1)[0];
    let weight = program.u16s(WEAPON_WEIGHTS + 2 * k, 1)[0];
    let condition: u16 = match weight {
        0x80 => 50,
        0x40 => 25,
        w => (w >> 8).wrapping_mul(100),
    };
    let price = ((u32::from(byte(WEAPON_PRICES + k)) * 3) >> 2).max(1);
    let mut item = [0u8; ITEM_SIZE];
    item[0] = kind;
    item[1..3].copy_from_slice(&weight.to_le_bytes());
    item[3] = byte(WEAPON_HANDS + k);
    item[4] = byte(WEAPON_DAMAGE + 2 * k);
    item[5] = byte(WEAPON_DAMAGE + 2 * k + 1);
    item[6..8].copy_from_slice(&condition.to_le_bytes());
    item[8..10].copy_from_slice(&condition.to_le_bytes());
    item[0x0A..0x0E].copy_from_slice(&price.to_le_bytes());
    item[0x0E] = NEW_ITEM_FLAGS;
    item[0x10] = 0xFF;
    item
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
