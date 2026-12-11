//! The player's items and what equipping them does: an item's record (19 bytes from the record's +6Eh, 40 of
//! them: `Item`), its category (flags bits 2-3: 0 armour or a shield, 1 a weapon, 2 other, 3 none to wear), its
//! hand (bits 4-5), present (40h) and worn (80h); what a class may wield (`+190B2`) and whether a magic item fits
//! (`+19144`); equipping and taking off (`+18F45`: the weapon or shield in its way taken off, `+18F84`), the record's
//! derived numbers again (`+14F61`), and the readied weapon's type (`+18C5A`).

use crate::attributes::scale_up;
use crate::{Arena, Creature, Item, unported};

/// An item's flags: present, worn, magic.
const PRESENT: u8 = 0x40;
const WORN: u8 = 0x80;
const MAGIC: u8 = 1;
/// What each class may wield (segment 3276's DS:3C25: a word a class, the offset of a list of item classes ended
/// by FFh, 0 for any), and the shields it may carry (3C71); its armour's most (3CA4, by material).
const CLASS_WEAPONS: u32 = 0x36385;
const CLASS_SHIELDS: u32 = 0x363D1;
const CLASS_ARMOUR: u32 = 0x36404;
/// Segment 3276's base, for the lists' offsets.
const SEGMENT_3276: u32 = 0x32760;
/// The data segment, in the image.
const DS: u32 = 0x3BA00;
/// An item's class by its kind's low 7 bits (DS:36DD, signed: below 0 none), for kinds from 80h.
const ITEM_CLASSES: u32 = 0x3F0DD;
/// A weapon's hands by its class (DS:229E: 1 or 2).
const HANDS: u32 = DS + 0x229E;
/// A magic item of category 2 and hand 1: the amount its attribute takes, by its kind (DS:4AFE).
const AMOUNTS: u32 = DS + 0x4AFE;
/// A class's magic (3276:6150, by class & 1Fh: 0 none, 2 twice the intelligence's).
const CLASS_MAGIC: u32 = 0x388B0;

/// `+18C5A`'s weapon type of a record's `items`: the first worn of category 1 among those present (`+18E50`,
/// `+18E67`) by its item class (0 none, 1 below 0Bh, 2 to 5 for 0Bh to 0Eh, 5 for 0Fh, 6 above); none worn, 7 and
/// the hand of a worn item of class 3 and category 1 (2 without one). None for a worn weapon of condition FFFFh.
pub(crate) fn weapon_type_of(items: &[Item]) -> Option<i8> {
    let present = items.iter().take(40).filter(|i| i.flags & PRESENT != 0).count();
    let first = |test: &dyn Fn(&Item) -> bool| items.iter().take(present).position(test);
    let worn = first(&|i| i.flags & WORN != 0 && category(i) == 1);
    Some(match worn {
        None => {
            let hand = first(&|i| {
                i.flags & PRESENT != 0 && class_word(i.kind) == 3 && category(i) == 1 && i.flags & WORN != 0
            })
            .and_then(|i| items.get(i))
            .map_or(2, |i| u16::from(hand(i)));
            (hand + 7) as i8
        }
        Some(i) if items[i].condition == 0xFFFF => {
            unported("a worn weapon of condition FFFFh (ACD.EXE+18C7B)");
            return None;
        }
        Some(i) => match item_class(items[i].kind) {
            None | Some(0) => 0,
            Some(c) if c < 0x0B => 1,
            Some(c) if c < 0x0F => (c - 0x0B + 2) as i8,
            Some(0x0F) => 5,
            Some(_) => 6,
        },
    })
}

/// `+18DCE`: an item's category.
pub fn category(item: &Item) -> u8 {
    (item.flags & 0x0C) >> 2
}

/// `+193CA`: whether U may use an item: one present (flags 40h) of category 3; of a kind from 80h, worn (80h) or of a
/// kind from 8Dh, but 88h; else worn and magic (flags 1): of category 2 in hand 0, or with an effect (+0Fh not 0) on no
/// attribute (+12h FFh) but C1h's (+11h).
pub fn usable(item: &Item) -> bool {
    if item.flags & 0x40 == 0 {
        return false;
    }
    let category = category(item);
    if category == 3 {
        return true;
    }
    if item.kind & 0x80 != 0 {
        return item.kind != 0x88 && (item.kind >= 0x8D || item.flags & 0x80 != 0);
    }
    if item.flags & 0x80 == 0 || item.flags & 1 == 0 {
        return false;
    }
    if category == 2 {
        return hand(item) == 0;
    }
    item.magic_attribute == 0xFF && item.magic_amount != 0xC1 && item.magic != 0
}

/// `+18DD9`: an item's hand (its flags' bits 4-5).
pub fn hand(item: &Item) -> u8 {
    (item.flags & 0x30) >> 4
}

/// `+18ED6`: an item's class: its kind below 80h, else the table's (DS:36DD), signed; carry (None) when that is
/// below 0.
pub fn item_class(kind: u8) -> Option<u16> {
    let class = class_word(kind);
    (class as i16 >= 0).then_some(class)
}

/// `+18ED6`'s AX: the kind below 80h, else the table's byte sign-extended.
pub(crate) fn class_word(kind: u8) -> u16 {
    if kind < 0x80 {
        return u16::from(kind);
    }
    let class =
        rrc_runtime::original::program().bytes(ITEM_CLASSES + u32::from(kind & 0x7F), 1)[0] as i8;
    class as i16 as u16
}

/// `+18E42`: a shield's class (7 to 10).
fn shield(class: u16) -> bool {
    (7..=10).contains(&class)
}

/// `+19132`: whether `class` is in the list at `at` in segment 3276 (FFh ends it).
fn listed(at: u16, class: u16) -> bool {
    let program = rrc_runtime::original::program();
    (0u32..256)
        .map(|i| program.bytes(SEGMENT_3276 + u32::from(at) + i, 1)[0])
        .take_while(|&b| b != 0xFF)
        .any(|b| u16::from(b) == class & 0xFF)
}

impl Arena {
    /// `+190B2`: whether the player's class (`class`, record +5 & 1Fh) may use the item: one of kind from 8Dh, or
    /// worn out (condition 0), or of category 3 can't; a weapon's class in its class's list (none, any); a shield's
    /// in its shields' list; armour no better than its most (the 11h class's of material 2 can't); other, yes.
    pub(crate) fn may_use(&self, index: usize, class: u8) -> bool {
        let Some(item) = self.player.record.items.get(index) else {
            return false;
        };
        if item.kind >= 0x8D || item.condition == 0 {
            return false;
        }
        let program = rrc_runtime::original::program();
        let word = |at: u32| program.u16s(at + 2 * u32::from(class), 1)[0];
        match category(item) {
            3 => false,
            1 => {
                let list = word(CLASS_WEAPONS);
                list == 0 || listed(list, class_word(item.kind))
            }
            0 => {
                let kind = item_class(item.kind);
                if kind.is_some_and(shield) {
                    return listed(word(CLASS_SHIELDS), kind.unwrap_or(0));
                }
                let most = program.bytes(CLASS_ARMOUR + u32::from(class), 1)[0];
                let worn = hand(item);
                worn >= most && !(class == 0x11 && worn == 2)
            }
            _ => true,
        }
    }

    /// `+19144`: whether an item fits as worn: armour (kind from 80h), one worn, or one not magic does, and one not of
    /// category 2. A magic item of category 2 (`+1915E`: its hand, bits 4-5, in DS:12A0, its kind in DS:12A2) is
    /// tested against each worn one of its kind's class and category 2 among the items present (`+18D9A`), in turn:
    /// one of its own hand, or both hands not 0, decides (`+191AD`); one where either hand is 0 doesn't. None, it fits.
    pub(crate) fn fits(&self, index: usize) -> bool {
        let items = &self.player.record.items;
        let Some(item) = items.get(index) else {
            return false;
        };
        if item.kind & 0x80 != 0 || item.flags & WORN != 0 || item.flags & MAGIC == 0 {
            return true;
        }
        if category(item) != 2 {
            return true;
        }
        let (own, kind) = (hand(item), item.kind);
        let present = items.iter().take(40).filter(|i| i.flags & PRESENT != 0).count();
        for other in items.iter().take(present) {
            let worn = other.flags & PRESENT != 0
                && class_word(other.kind) == u16::from(kind)
                && category(other) == 2
                && other.flags & WORN != 0;
            if !worn {
                continue;
            }
            let theirs = hand(other);
            if theirs == own || (theirs != 0 && own != 0) {
                // +191AD: of hand 0, never; of a hand, kind 3 with one of kind 8Ah or 8Bh worn.
                return own != 0 && kind == 3 && matches!(other.kind, 0x8A | 0x8B);
            }
        }
        true
    }

    /// `+18F45`: worn or taken off. Armour of kind 80h to 88h first loses its hand. Worn, taken off (`+16A5A`);
    /// else what's in its way taken off (`+18F84`), its magic on (`+169B4`), the record's numbers again (`+14F61`).
    /// Its worn bit flipped.
    pub(crate) fn wear(&mut self, index: usize) {
        let Some(item) = self.player.record.items.get_mut(index) else {
            return;
        };
        if item.kind & 0x80 != 0 && item.kind <= 0x88 {
            item.flags &= 0xCF;
        }
        if item.flags & WORN != 0 {
            self.take_off_effects(index);
        } else {
            self.out_of_the_way(index);
            self.magic_on(index);
            derive(&mut self.player.record);
        }
        if let Some(item) = self.player.record.items.get_mut(index) {
            item.flags ^= WORN;
        }
    }

    /// `+18F84`: a weapon takes off the worn weapon (`+18E67`), and a two-handed one (its hands byte not 1) the worn
    /// shield too (`+18FDF`); armour takes off the worn armour of its own class (`+18D9A`), a shield the worn shield or
    /// two-handed weapon (`+18FDF`).
    fn out_of_the_way(&mut self, index: usize) {
        let items = &self.player.record.items;
        let Some(item) = items.get(index) else { return };
        match category(item) {
            1 => {
                let two_handed = item.hands.wrapping_sub(1) != 0;
                if let Some(worn) = self.worn_weapon() {
                    self.take_off(worn);
                }
                if two_handed {
                    self.shield_out_of_the_way();
                }
            }
            0 => {
                let kind = item_class(item.kind);
                if kind.is_some_and(shield) {
                    self.shield_out_of_the_way();
                } else {
                    if let Some(worn) = self.worn_like(class_word(item.kind), 0) {
                        self.take_off(worn);
                    }
                }
            }
            _ => {}
        }
    }

    /// `+191CD`: the item at a place gone: its effects off; a potion one fewer (its count, +1, from 0) and still there
    /// while the count isn't below 0; the later items up one.
    pub(crate) fn item_remove(&mut self, index: usize) {
        self.take_off_effects(index);
        let items = &mut self.player.record.items;
        let Some(item) = items.get_mut(index) else {
            return;
        };
        if category(item) == 3 {
            item.flags |= PRESENT;
            item.count = item.count.wrapping_sub(1);
            if (item.count as i16) >= 0 {
                return;
            }
        }
        let last = items.len().min(40) - 1;
        items[index..=last].rotate_left(1);
        items[last] = Item::from_record(&[0; 19]);
    }

    /// `+19251`: the items put in order: armour, shields, weapons, category 2 (those of hand 0, then the rest), potions;
    /// within each, by class, in `+1934D`'s order.
    pub(crate) fn items_sort(&mut self) {
        let items = &mut self.player.record.items;
        let count = items
            .iter()
            .take(40)
            .filter(|i| i.flags & PRESENT != 0)
            .count();
        if count == 0 {
            return;
        }
        let mut order: Vec<usize> = Vec::new();
        let listed =
            |order: &mut Vec<usize>, class: u16, category_: u8, test: &dyn Fn(&Item) -> bool| {
                for (i, item) in items.iter().enumerate().take(count) {
                    if item.flags & PRESENT != 0
                        && class_word(item.kind) == class
                        && category(item) == category_
                        && test(item)
                    {
                        order.push(i);
                    }
                }
            };
        for class in [2, 6, 0, 3, 4, 1, 5, 7, 8, 9, 10] {
            listed(&mut order, class, 0, &|_| true);
        }
        for class in 0..18 {
            listed(&mut order, class, 1, &|_| true);
        }
        for others in [false, true] {
            for class in 0..4 {
                listed(&mut order, class, 2, &|i| (hand(i) != 0) == others);
            }
        }
        for class in 0..15 {
            listed(&mut order, class, 3, &|_| true);
        }
        let len = order.len();
        for place in 0..len {
            let from = order[place];
            let at = order.iter().position(|&o| o == place).unwrap_or(len - 1);
            order[at] = from;
            items.swap(place, from);
            order[place] = place;
        }
    }

    /// `+16A5A` and the worn bit flipped.
    fn take_off(&mut self, index: usize) {
        self.take_off_effects(index);
        if let Some(item) = self.player.record.items.get_mut(index) {
            item.flags ^= WORN;
        }
    }

    /// `+16A5A`: a worn item's effect off: a magic one's (an enchantment, +0Fh not FFh) of an attribute (+12h not
    /// FFh) takes its amount (+11h) off the attribute as 0-100 (`+17447`, `+17474`, FFh at most), and off what the
    /// status effects of kind 4 kept of it (`+2F1E7`); an amount C1h takes `player_flags`' 1000h off. Then the
    /// record's numbers again (`+14F61`).
    fn take_off_effects(&mut self, index: usize) {
        let Some(item) = self.player.record.items.get(index).cloned() else {
            return;
        };
        if item.flags & WORN != 0 {
            if item.flags & MAGIC != 0 && item.magic != 0xFF && item.magic_attribute != 0xFF {
                let attribute = usize::from(item.magic_attribute);
                let r = &mut self.player.record;
                let value = percent(i16::from(r.attributes.get(attribute).copied().unwrap_or(0)));
                // +16A7E: SUB AL, the amount off the attribute's 0-100 in a byte: below it, the byte wraps.
                let lower = if rrc_runtime::keeps("item_off_attribute_wraps") {
                    i16::from((value as u8).wrapping_sub(item.magic_amount))
                } else {
                    (value - i16::from(item.magic_amount)).max(0)
                };
                let lower = scale_up(lower).clamp(0, 0xFF) as u8;
                if let Some(a) = r.attributes.get_mut(attribute) {
                    *a = lower;
                }
                let amount = scale_up(i16::from(item.magic_amount)).clamp(0, 0xFF) as u8;
                self.status_kept_lowered(attribute, amount);
            }
            if item.magic_amount == 0xC1 {
                self.player.flags &= !0x1000;
            }
        }
        derive(&mut self.player.record);
    }

    /// `+169B4`: a magic item's effect on. One of a kind from 80h is the artifact DS:1AA4 names (`%arc`). One with an
    /// enchantment (+0Fh not FFh): of no attribute (+12h FFh) but the amount C1h (+11h), `player_flags`' 1000h; of an
    /// attribute, its amount on the attribute as 0-100 (`+17447`): DS:4AFE's by its kind for category 2 of hand 1
    /// (10, 15, 20, 25), else 10; to 100 at most, then the attribute FFh and the amount what reached it; the attribute
    /// as 0-255 again (`+17474`).
    fn magic_on(&mut self, index: usize) {
        let Some(item) = self.player.record.items.get(index).cloned() else {
            return;
        };
        if item.kind & 0x80 != 0 {
            self.artifact_broken = item.kind;
            return;
        }
        if item.flags & MAGIC == 0 || item.magic == 0xFF {
            return;
        }
        if item.magic_attribute == 0xFF {
            if item.magic_amount == 0xC1 {
                self.player.flags |= 0x1000;
            }
            return;
        }
        let attribute = usize::from(item.magic_attribute);
        let value = percent(i16::from(
            self.player.record.attributes.get(attribute).copied().unwrap_or(0),
        ));
        let by = if category(&item) == 2 && hand(&item) == 1 {
            rrc_runtime::original::program().bytes(AMOUNTS + u32::from(item.kind), 1)[0]
        } else {
            10
        };
        let (attribute_value, amount) = if value + i16::from(by) >= 100 {
            (0xFF, (100 - value) as u8)
        } else {
            (scale_up(value + i16::from(by)) as u8, by)
        };
        let r = &mut self.player.record;
        if let Some(a) = r.attributes.get_mut(attribute) {
            *a = attribute_value;
        }
        if let Some(i) = r.items.get_mut(index) {
            i.magic_amount = amount;
        }
    }

    /// `+18E50`, `+18E67`: the items present (DS:129D's count, `+18DB2`), and the first of them worn of category 1.
    fn worn_weapon(&self) -> Option<usize> {
        let items = &self.player.record.items;
        let present = items
            .iter()
            .take(40)
            .filter(|i| i.flags & PRESENT != 0)
            .count();
        items
            .iter()
            .take(present)
            .position(|i| i.flags & WORN != 0 && category(i) == 1)
    }

    /// `+18FDF`: the first worn shield or two-handed weapon (`+18E88`) taken off (`+16A5A`, the worn bit).
    fn shield_out_of_the_way(&mut self) {
        if let Some(worn) = self.worn_shield_or_two_handed() {
            self.take_off(worn);
        }
    }

    /// `+18E88`: among the first DS:129D items, the first worn one of a class (`+18ED6`; a negative one passed) that is
    /// a shield (category 0, classes 7 to 0Ah, `+18E42`) or a two-handed weapon (category 1, DS:229E's byte by its
    /// class 2); category 2 and 3 passed.
    fn worn_shield_or_two_handed(&self) -> Option<usize> {
        let program = rrc_runtime::original::program();
        let items = &self.player.record.items;
        let present = items.iter().take(40).filter(|i| i.flags & PRESENT != 0).count();
        items.iter().take(present).position(|i| {
            let Some(class) = item_class(i.kind).filter(|_| i.flags & WORN != 0) else {
                return false;
            };
            match category(i) {
                0 => shield(class),
                1 => program.bytes(HANDS + u32::from(class), 1)[0] == 2,
                _ => false,
            }
        })
    }

    /// `+18D9A` with `+18F13`: among the first DS:129D items, a present one of item class `class` and category
    /// `category` that is worn.
    pub(crate) fn worn_like(&self, class: u16, category_: u16) -> Option<usize> {
        let items = &self.player.record.items;
        let present = items
            .iter()
            .take(40)
            .filter(|i| i.flags & PRESENT != 0)
            .count();
        items.iter().take(present).position(|i| {
            i.flags & PRESENT != 0
                && class_word(i.kind) == class
                && u16::from(category(i)) == category_
                && i.flags & WORN != 0
        })
    }

    /// `+18C5A`: the readied weapon's type (`weapon_type`): the worn weapon's by its item class (0 none, 1 below
    /// 0Bh, 2 to 5 for 0Bh to 0Eh, 5 for 0Fh, 6 above); none worn, 7 and the hand of a worn item of class 3 and
    /// category 1 (2 without one).
    pub(crate) fn weapon_type(&mut self) {
        if let Some(r#type) = weapon_type_of(&self.player.record.items) {
            self.weapon.r#type = r#type;
        }
    }
}

/// `+1945C`: the armour at a place of the body (`place`, 0 to 6): the +4 of the first armour worn there (`+18D9A`:
/// present and worn, category 0, its class the place); the +4 of the first shield worn (`+18DE4`: of the first as
/// many slots as items are present, classes 7 to 10 in turn) where its class's table (DS:5DC5's pointers, a byte a
/// place) has the place's byte negative (`+18E1A`); and the magic's (`+19498`).
pub fn place_armour(r: &Creature, place: u16) -> i16 {
    let worn = |i: &&Item| i.flags & 0xC0 == 0xC0;
    let armour = r
        .items
        .iter()
        .filter(worn)
        .find(|i| category(i) == 0 && item_class(i.kind) == Some(place))
        .map_or(0, |i| i16::from(i.low as i8));
    let present = r.items.iter().filter(|i| i.flags & 0x40 != 0).count();
    let held = &r.items[..present.min(r.items.len())];
    let shield = (7..=10u16).find_map(|class| {
        held.iter().filter(worn).find(|i| category(i) == 0 && item_class(i.kind) == Some(class))
    });
    let shield = shield.map_or(0, |i| {
        let class = item_class(i.kind).unwrap_or(7);
        let program = rrc_runtime::original::program();
        let table = u32::from(program.u16s(DS + SHIELD_TABLES + 2 * u32::from(class - 7), 1)[0]);
        let covers = (program.bytes(DS + table + u32::from(place), 1)[0] as i8) < 0;
        if covers { i16::from(i.low as i8) } else { 0 }
    });
    armour.wrapping_add(shield).wrapping_add(magic_armour(r))
}

/// `+19498`: for the classes 0 to 3, the first worn item of category 2, that class and its bits 4 and 5 2
/// (`+194C9`), of a kind below 80h: its +4; then (`+194F1`) 15 with a ring 85h worn, and the +4 of each of 8Ah, 8Bh
/// and 8Ch worn (`+195AD`: the first of the kind worn).
fn magic_armour(r: &Creature) -> i16 {
    let worn = |i: &&Item| i.flags & 0xC0 == 0xC0;
    let mut sum = 0i16;
    for class in 0..4u16 {
        let found = r
            .items
            .iter()
            .filter(worn)
            .find(|i| category(i) == 2 && item_class(i.kind) == Some(class) && (i.flags & 0x30) >> 4 == 2);
        if let Some(i) = found
            && i.kind < 0x80
        {
            sum = sum.wrapping_add(i16::from(i.low as i8));
        }
    }
    let worn_kind = |kind: u8| r.items.iter().find(|i| i.flags & 0x80 != 0 && i.kind == kind);
    let mut rings: i16 = if worn_kind(0x85).is_some() { 0x0F } else { 0 };
    for kind in 0x8A..=0x8C {
        if let Some(i) = worn_kind(kind) {
            rings = rings.wrapping_add(i16::from(i.low as i8));
        }
    }
    sum.wrapping_add(rings)
}

/// DS:5DC5: the shields' tables of the places they cover, a pointer a class (7 to 10).
const SHIELD_TABLES: u32 = 0x5DC5;

/// `+17447`: `v` × 100 / 256, rounded away from zero from half.
pub(crate) fn percent(v: i16) -> i16 {
    let p = i32::from(v) * 100;
    let (q, r) = (p / 256, (p % 256).abs());
    let q = q as i16;
    if r >= 0x80 {
        if v >= 0 {
            q.wrapping_add(1)
        } else {
            q.wrapping_sub(1)
        }
    } else {
        q
    }
}

/// `+15113`'s two results for `points`: the most (BX) and the points (AX), which differ for the class 23h (the
/// most three times them, the points none).
pub(crate) fn spell_points(class: u8, points: i16) -> (u16, u16) {
    let most = magic(class, points);
    if class == 0x23 {
        (most, 0)
    } else {
        (most, most)
    }
}

/// `+15113`: the spell points `points` give a class (record +5): none without its 20h bit (or for 23h); E6h the
/// points; else by its magic (3276:6150): 0 one and a half, 2 twice, other one and three quarters; 23h three times.
fn magic(class: u8, points: i16) -> u16 {
    let p = points as u16;
    let mut total = 0u16;
    if class & 0x20 != 0 && class != 0x23 {
        total = p;
        if class != 0xE6 {
            let kind =
                rrc_runtime::original::program().bytes(CLASS_MAGIC + u32::from(class & 0x1F), 1)[0];
            if kind == 2 {
                total = total.wrapping_add(p);
            } else {
                if kind != 0 {
                    total = total.wrapping_add(p >> 2);
                }
                total = total.wrapping_add(p >> 1);
            }
        }
    }
    if class == 0x23 {
        p.wrapping_mul(3)
    } else {
        total
    }
}

/// `+14FFE`: (the eighth attribute less 80h, and 0Ch) / 19h, which is meant doubled, and it's the divisor that's doubled:
/// 50 for every record (quirk `fight_bonus_fifty`).
pub fn fight_bonus(attribute: u8) -> i16 {
    if rrc_runtime::keeps("fight_bonus_fifty") {
        0x32
    } else {
        ((i16::from(attribute) - 0x80 + 0x0C) / 0x19) * 2
    }
}

/// `+14F61`: what a record's attributes give, as the port models them: the damage bonus (strength), the most
/// spell points (intelligence, `+15113`), defence and to-hit (agility), the fight bonus (the luck's divisor
/// doubled: 50, quirk `fight_bonus_fifty`), the resistance (endurance).
pub fn derive(r: &mut Creature) {
    let a = |i: usize| i16::from(r.attributes[i]);
    r.damage_bonus = (a(0) - 0x80 + 6) / 13;
    r.carry_most = (a(0) * 2) as u16;
    r.max_magic = magic(r.class, percent(a(1)));
    r.magic_defence = -(a(2) - 0x80);
    r.defence = a(3) - 0x80;
    r.to_hit = a(3) - 0x80;
    r.armour_agility = a(3) - 0x80;
    r.health_shown = (a(5) - 0x80 + 0x0C) / 0x19;
    r.charisma = a(6) - 0x80;
    r.fight_bonus = fight_bonus(r.attributes[7]);
    r.resistance = r.attributes[5] >> 2;
    r.health_bonus = (a(5) - 0x74) / 0x19;
    derive_rest(r);
}

/// The rest of `+14F61`'s numbers, which a save holds: +3Dh the most spell points as +68h (`+15113`'s BX), +3Fh
/// the intelligence less 80h, +45h the willpower less 80h shifted right as a word, +4Dh (10Ch less the speed) / 19h,
/// +51h twice the endurance, +5Fh (the willpower and the endurance added in a byte, and 200h) / 400h and +6Ah (the
/// strength and the intelligence so, and 400h) / 800h (both 0), +64h the willpower's 80h less it, its low byte.
pub(crate) fn derive_rest(r: &mut Creature) {
    let a = |i: usize| i16::from(r.attributes[i]);
    r.magic_derived = magic(r.class, percent(a(1)));
    r.intelligence_bonus = a(1) - 0x80;
    r.willpower_half = ((a(2) - 0x80) as u16) >> 1;
    r.speed_factor = (0x10C - a(4)) / 0x19;
    r.endurance_double = (a(5) * 2) as u16;
    r.willpower_endurance = ((u16::from(r.attributes[2].wrapping_add(r.attributes[5])) + 0x200) / 0x400) as u8;
    r.strength_intelligence = ((u16::from(r.attributes[0].wrapping_add(r.attributes[1])) + 0x400) / 0x800) as u8;
    r.magic_defence_low = (-(a(2) - 0x80)) as u8;
}
