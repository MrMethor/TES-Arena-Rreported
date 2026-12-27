//! A new level (roadmap phase 6; notes/systems.md, "The level-up"): the game's minute's `level_check` (+26B38) finds
//! the experience makes a new level; each level gained the health's most grows and `+26C29` runs (`+26B50`); then
//! `+12974`: a message box (`+17773`), and, unless every base attribute is FFh (`+12B06`), the attributes' screen of
//! buttons (the creation's, `+12B6C`) with bonus points to spend, its buttons' wait `button_wait`.

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;
use crate::sheet_page::{BONUS, PAGE};
use crate::{Arena, unported};

/// The classes' dice for the health a level adds (DS:2BD5).
const HEALTH_DICE: u32 = 0x3BA00 + 0x2BD5;
/// The quest's state that makes the level-up's 50 points (DS:0FDD 8Eh, `+12986`).
const QUEST_STAGE: usize = 0x0FDD;
/// `+17773`'s sound (DS:4F18, `fanfare1.voc`) and message (DS:4F25); the points left's message (DS:3E17).
const FANFARE: u32 = 0x3BA00 + 0x4F18;
const GAINED_TEXT: u32 = 0x3BA00 + 0x4F25;
const POINTS_LEFT_TEXT: u32 = 0x3BA00 + 0x3E17;
/// The arrows' button's y and their middle (DS:1297) as `+12C35` puts them.
const ARROWS_Y: u16 = 0x30;

/// A picture's name the program holds.
fn picture(at: u32) -> String {
    crate::texts::name(rrc_runtime::original::program().bytes(at, 13))
}

/// The level-up's screen while it runs: the port's own, unmapped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelUp {
    /// The record's `stamina` and `magic` as the level-up found them (put back at its end).
    pub stamina: u16,
    pub magic: u16,
    /// DS:12B2: the attributes as they were; DS:129C as it was (pushed); DS:12AE.
    pub kept: [u8; 8],
    pub bonus_before: u8,
    pub fifty: bool,
    /// The level's map and floor while the screen runs (`+0A611` lets their memory go, `+0A6B5` has them back).
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    /// The level's second map (MAP2), let go with them.
    #[serde(default)]
    pub map2: Option<Vec<u16>>,
    /// DS:1244: the places of the worn items whose attributes `+19913` took off, for `+1994E` to put back.
    #[serde(default)]
    pub worn_off: Vec<usize>,
    /// Opened by the Oghma Infinium's chest (`+238F4`): `Arena::artifact_read` at its end.
    #[serde(default)]
    pub artifact: bool,
}

impl Arena {
    /// `+26B50`: for each level gained, the health's most more by a draw below the class's die + 1 + `health_shown`,
    /// and `+26C29`; then `+12974`. True when its screen waits.
    pub(crate) fn level_gained(&mut self, tick: &Tick, levels: u8) -> bool {
        // +26B7D (level_check, before `+12974`): DS:103A's tiles made current; +26B8C, as the screen ends, DS:1036's.
        self.drawn.push(Drawn::Tiles(crate::interface::MARBLE2));
        let class = u32::from(self.player.record.class & 0x1F);
        let die = u16::from(rrc_runtime::original::program().bytes(HEALTH_DICE + class, 1)[0]);
        for _ in 0..levels {
            let more = self.random.below(die).wrapping_add(1).wrapping_add(self.player.record.health_shown as u16);
            self.player.record.max_hp = self.player.record.max_hp.wrapping_add(more);
            self.player_levels();
        }
        self.level_up_screen(tick, u32::from(levels), false)
    }

    /// `+12974`: the record's stamina and magic kept; DS:12AE 1 at the quest's stage 8Eh, else the message box
    /// (`+17773`: a sound, DS:4F25); every base attribute FFh (`+12B06`), the health its most and back; else the
    /// worn items' attributes taken off (`+19913`, not ported), the attributes kept (DS:12B2) and made the base's
    /// (`+12947`), DS:12BA 1, `player_state` | 10h, the bonus points 3 + a draw below 4 a level (50 at the quest's
    /// stage), at most the room left below 100 (`+12AE9`), and the screen (`+12B6C`). True when it waits.
    pub(crate) fn level_up_screen(&mut self, tick: &Tick, levels: u32, artifact: bool) -> bool {
        let r = &self.player.record;
        let mut state = LevelUp { stamina: r.stamina, magic: r.magic, artifact, ..Default::default() };
        state.fifty = self.saved.engine_byte(QUEST_STAGE) == 0x8E;
        if !state.fifty {
            // +17773: the fanfare (+23CCB: a sample playing stopped, the VOC started; the digital sound on here),
            // and the message box in DS:102C's font, DS:1036's tiles, colour 60h (+15C2E), centred on the clip the
            // minute's check finds (the view's rectangle, in the command keys and the rest alike).
            self.sounds.push(crate::sound::Started {
                sound: 0xFF,
                name: picture(FANFARE),
                cell: self.player.cell,
                volume: None,
                joined: false,
                cut: false,
            });
            let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
            self.boxed_message_over_view(tick, crate::choice::text(GAINED_TEXT), look);
        }
        if self.player.record.base_attributes.iter().all(|&a| a == 0xFF) {
            let r = &mut self.player.record;
            r.hp = r.max_hp;
            r.stamina = state.stamina;
            r.magic = state.magic;
            if artifact {
                self.artifact_read();
            } else {
                self.drawn.push(Drawn::Tiles(crate::interface::MARBLE));
            }
            return false;
        }
        // +129AE: the pointer off; +129B3 (+0A611): the palette and the screen kept, the level's map and floor let go
        // while the screen runs.
        self.drawn.extend([Drawn::PointerOff, Drawn::KeepScreen]);
        state.map = self.map.take();
        self.map_let_go();
        state.floor = self.floor.take();
        state.map2 = self.map2.take();
        state.worn_off = self.worn_attributes_off();
        state.kept = self.player.record.attributes;
        // +12947: the base shown as 0-100 (+17447), and the attributes the base.
        let r = &mut self.player.record;
        r.base_attributes = r.base_attributes.map(|a| crate::items::percent(i16::from(a)) as u8);
        r.attributes = r.base_attributes;
        // +129F5: the screen's clip (+09A98), left so: the pass's end keeps it (DS:BA58).
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.player.state |= 0x10;
        // +12A18: the buffer cleared (+09426); +12A1F: the palette faded to black, the buffer and the screen cleared.
        self.drawn.extend([Drawn::Cleared, Drawn::Darkened]);
        state.bonus_before = self.creating.bonus;
        let mut bonus: u16 = 0;
        for _ in 0..levels {
            bonus = bonus.wrapping_add(self.random.below(4)).wrapping_add(3);
        }
        self.creating.bonus = if state.fifty { 0x32 } else { bonus as u8 };
        // +12A58: at the quest's stage DS:1299 0 (the page drawn).
        if state.fifty {
            self.creating.page_there = 0;
        }
        // DS:1299 left 1 by the character's making or the last level-up, with no blow dealt or taken since nor the
        // equipment's page opened (`creating.page_there`): the page isn't drawn, the screen stays black (quirk
        // levelup_page_undrawn: fixed, drawn).
        if !rrc_runtime::keeps("levelup_page_undrawn") {
            self.creating.page_there = 0;
        }
        self.level_up = Some(state);
        self.level_up_round(tick)
    }

    /// `+12A5D`'s round: the bonus at most the room below 100 (`+12AE9`), the screen entered and run to its wait.
    /// True when it waits; else it ended (`+12A82` on).
    fn level_up_round(&mut self, tick: &Tick) -> bool {
        let room: u16 = self
            .player
            .record
            .attributes
            .iter()
            .map(|&a| 100u16.wrapping_sub(u16::from(a)) & 0xFF)
            .sum();
        if room < 0x100 && (room as u8) < self.creating.bonus {
            self.creating.bonus = room as u8;
        }
        // +12B8A: the buttons let go, the pointer off, `button_flags` | 4; with DS:1299 0 the page drawn.
        self.buttons_let_go(tick);
        self.drawn.push(Drawn::PointerOff);
        self.buttons.flags |= 4;
        if self.creating.page_there == 0 {
            self.level_up_page();
        }
        self.creating.entered = true;
        self.buttons.screens.clear();
        self.enter(crate::buttons::Screen::Attributes);
        if !self.run_buttons(tick, false) {
            return true;
        }
        self.level_up_closed(tick)
    }

    /// `+12BA3`: DS:1297 38h, DS:1296 0; the page and the bonus points' box (`+17619` with 10h) copied to the
    /// screen, the page kept (`+12BFE`), the buffer cleared (`+09426`); the page again, its texts (`+12721`), the
    /// box, the points (`+12C26`), the arrows (`+12C35`: kept, drawn at 30h), the figure (`+12707`), the sheet's
    /// palette (`+12FD5`); the buffer copied.
    fn level_up_page(&mut self) {
        self.creating.picked = 0;
        self.creating.arrows_y = ARROWS_Y;
        self.creating.arrows_middle = ARROWS_Y as u8 + 8;
        self.page_texts_made();
        let drawn = [
            Drawn::Picture(picture(PAGE), 0x10),
            Drawn::Picture(picture(BONUS), 0x10),
            Drawn::Copied,
            Drawn::KeepPage,
            Drawn::Cleared,
            Drawn::Picture(picture(PAGE), 0x10),
            self.page_texts(),
            Drawn::Picture(picture(BONUS), 0x10),
            self.bonus_text(),
            Drawn::KeepArrows,
            Drawn::Arrows(ARROWS_Y),
            Drawn::PointerOff,
            Drawn::Figure(self.figure()),
        ];
        self.drawn.extend(drawn);
        let pieces = self.pieces_worn();
        self.drawn.extend(pieces);
        self.drawn.extend([Drawn::Palette(picture(crate::sheet_page::PALETTE)), Drawn::Copied]);
    }

    /// A tick at the level-up's screen's wait. True when it ended.
    pub(crate) fn level_up_tick(&mut self, tick: &Tick) -> bool {
        if self.level_up.is_none() {
            unported("a wait in the level-up's screen the port didn't open (a transplant into it)");
            return false;
        }
        if !self.run_buttons(tick, true) {
            return false;
        }
        !self.level_up_closed(tick)
    }

    /// The screen closed (`+12A6B` on): DS:1299 1; points left, a message box (DS:3E17) and the round again; else
    /// the end. True when the screen waits again.
    fn level_up_closed(&mut self, tick: &Tick) -> bool {
        self.creating.page_there = 1;
        // +12B6C's end: `button_flags` & FBh, the buttons let go (`wait_buttons_up`).
        self.buttons.flags &= 0xFB;
        self.buttons_let_go(tick);
        if self.creating.bonus != 0 {
            // +12A7A: `+1730C` in the font and colour the screen left (the sheet's), in the tiles current, DS:1036's
            // (marble), centred on the screen: the world's, under the sheet's palette (quirk `level_up_box_tiles`;
            // fixed, the sheet's, as the character's making has them, +14650).
            let tiles = match rrc_runtime::keeps("level_up_box_tiles") {
                true => crate::interface::MARBLE,
                false => crate::interface::MARBLE2,
            };
            let look = (crate::sheet_page::FONT, tiles, crate::sheet_page::COLOUR);
            self.boxed_message(tick, crate::choice::text(POINTS_LEFT_TEXT), look);
            return self.level_up_round(tick);
        }
        self.level_up_ended();
        false
    }

    /// `+19913`: among as many first places as items are present (`+18DB2`), each worn magic item (flags 40h, 80h,
    /// 1) that changes an attribute (+12h not FFh) taken off (`item_wear`), its place kept (DS:1244).
    fn worn_attributes_off(&mut self) -> Vec<usize> {
        let items = &self.player.record.items;
        let count = items.iter().take(0x28).filter(|i| i.flags & 0x40 != 0).count();
        let mut off = Vec::new();
        for index in 0..count {
            let Some(item) = self.player.record.items.get(index) else { break };
            if item.flags & 0xC1 == 0xC1 && item.magic_attribute != 0xFF {
                off.push(index);
                self.wear(index);
            }
        }
        off
    }

    /// `+12A82`: the attributes made 0-255 (`+12952`), DS:129C back, the kept ones too, what was added (`+12B47`)
    /// the base, the kept attributes with it added (`+12B5C`), the worn items back (`+1994E`), `record_derive`;
    /// `player_state` & FFEFh, DS:12BA 0, DS:CD00 FFFFh; the stamina and magic as they were.
    fn level_up_ended(&mut self) {
        let Some(state) = self.level_up.take() else { return };
        self.liquid_forgotten();
        // +12952: 0-100 made 0-255 (100 is FFh).
        let up = |a: u8| if a == 100 { 0xFF } else { crate::attributes::scale_up(i16::from(a as i8)) as u8 };
        let r = &mut self.player.record;
        let now = r.attributes.map(up);
        self.creating.bonus = state.bonus_before;
        let kept = state.kept.map(up);
        let added: [u8; 8] = std::array::from_fn(|i| now[i].wrapping_sub(kept[i]));
        r.base_attributes = now;
        r.attributes = std::array::from_fn(|i| kept[i].wrapping_add(added[i]));
        // +1994E: the worn items taken off put on again (`item_wear`).
        for &index in &state.worn_off {
            self.wear(index);
        }
        let r = &mut self.player.record;
        crate::items::derive(r);
        r.stamina = state.stamina;
        r.magic = state.magic;
        self.player.state &= 0xFFEF;
        // +12AD6: the pointer off; +12ADB (+0A6B5): the level's map and floor back, the palette black, the screen
        // back (+0A7A0) and copied (+0946A), the palette faded back to the one kept (+05E3E).
        self.drawn.extend([
            Drawn::PointerOff,
            Drawn::Black,
            Drawn::ScreenBack,
            Drawn::Copied,
            Drawn::PaletteBack,
        ]);
        self.map = state.map;
        self.map_block(true);
        self.floor = state.floor;
        self.map2 = state.map2;
        if state.artifact {
            self.artifact_read();
        } else {
            // +26B8C.
            self.drawn.push(Drawn::Tiles(crate::interface::MARBLE));
        }
    }
}
