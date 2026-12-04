//! Direct equipment commands, independently implemented from SPEC §16.
use crate::exe::Exe;
use crate::save::{off, PlayerRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipmentKind {
    Weapon,
    Armor,
    Spell,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Equipped(u8),
    NotOwned(u8),
    AttributeTooLow(u8),
}
impl EquipmentKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Weapon => "Ready weapon",
            Self::Armor => "Wear armour",
            Self::Spell => "Magic spell ready",
        }
    }
    pub fn name(self, exe: &Exe, index: u8) -> String {
        match self {
            Self::Weapon => exe.weapon_name(index as usize),
            Self::Armor => exe.armor_name(index as usize),
            Self::Spell => exe.spell_name(index as usize),
        }
    }
    pub fn prompt(self, exe: &Exe) -> String {
        let last = if self == Self::Armor { 6 } else { 9 };
        let choices: Vec<_> = (0..=last).map(|i| format!("{i}={}", self.name(exe, i))).collect();
        format!("{}: {}. Digit? (0 selects, Esc ignored)", self.label(), choices.join(", "))
    }
}

/// None means keep waiting, not a completed or cancelled command. Zero is a
/// selection. Only the selected byte changes; inventory is not consumed.
pub fn select(player: &mut PlayerRecord, kind: EquipmentKind, key: u8) -> Option<Selection> {
    if !key.is_ascii_digit() {
        return None;
    }
    let mut index = key - b'0';
    if kind == EquipmentKind::Armor && index >= 7 {
        index = 0;
    }
    if kind == EquipmentKind::Spell {
        player.set_ready_spell(index);
        return Some(Selection::Equipped(index));
    }
    let owned = index == 0
        || match kind {
            EquipmentKind::Weapon => player.weapon(index as usize - 1) != 0,
            EquipmentKind::Armor => player.armor(index as usize - 1) != 0,
            EquipmentKind::Spell => unreachable!(),
        };
    if !owned {
        return Some(Selection::NotOwned(index));
    }
    let attribute = player.byte(if kind == EquipmentKind::Weapon { off::AGI } else { off::STR });
    if 8 * index >= attribute {
        return Some(Selection::AttributeTooLow(index));
    }
    match kind {
        EquipmentKind::Weapon => player.set_ready_weapon(index),
        EquipmentKind::Armor => player.set_ready_armor(index),
        EquipmentKind::Spell => unreachable!(),
    }
    Some(Selection::Equipped(index))
}

/// The Ready/Wear check in SPEC §16: `8 × index` must be strictly less than
/// the raw packed-decimal attribute byte (agility for weapons, strength for
/// armour). This is the lowest **displayed** decimal (0..=99) that passes.
pub fn min_displayed_attribute(index: u8) -> u8 {
    let need = 8u16 * u16::from(index);
    for d in 0..=99u8 {
        if need < u16::from(packed_decimal(d)) {
            return d;
        }
    }
    99
}

fn packed_decimal(d: u8) -> u8 {
    (d / 10) * 16 + d % 10
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseRequirement {
    /// `"Agi"` or `"Str"`, the compact attribute label.
    pub attr: &'static str,
    /// Minimum displayed decimal that would pass Ready or Wear.
    pub min: u8,
}

impl UseRequirement {
    pub fn label(self) -> String {
        format!("{} {}", self.attr, self.min)
    }
}

/// Weapons need agility, armour needs strength. Magic-ready has no check;
/// Cast's wand/staff and dungeon rules are not per-item.
pub fn use_requirement(kind: EquipmentKind, index: u8) -> Option<UseRequirement> {
    let index = if kind == EquipmentKind::Armor && index >= 7 { 0 } else { index };
    let attr = match kind {
        EquipmentKind::Weapon => "Agi",
        EquipmentKind::Armor => "Str",
        EquipmentKind::Spell => return None,
    };
    Some(UseRequirement { attr, min: min_displayed_attribute(index) })
}

/// Same predicate as [`select`] after ownership: `8 * index < raw attribute`.
/// Spells are always usable at the Magic-ready step.
pub fn can_use(player: &PlayerRecord, kind: EquipmentKind, index: u8) -> bool {
    let index = if kind == EquipmentKind::Armor && index >= 7 { 0 } else { index };
    match kind {
        EquipmentKind::Spell => true,
        EquipmentKind::Weapon => 8 * index < player.byte(off::AGI),
        EquipmentKind::Armor => 8 * index < player.byte(off::STR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player() -> PlayerRecord {
        let mut p = PlayerRecord::parse(&[0; 256]).unwrap();
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_ready_weapon(4);
        p.set_ready_armor(3);
        p.set_ready_spell(2);
        p
    }
    #[test]
    fn ignored_keys_including_escape_do_not_cancel_or_mutate() {
        for kind in [EquipmentKind::Weapon, EquipmentKind::Armor, EquipmentKind::Spell] {
            for key in 0u8..=255 {
                if key.is_ascii_digit() {
                    continue;
                }
                let mut p = player();
                let before = p.clone();
                assert_eq!(select(&mut p, kind, key), None);
                assert_eq!(p, before);
            }
        }
    }
    #[test]
    fn ownership_is_checked_before_attribute_and_selection_does_not_consume() {
        for (kind, offset, count) in [(EquipmentKind::Weapon, off::WEAPONS, 9), (EquipmentKind::Armor, off::ARMOR, 6)] {
            for index in 1..=count {
                let mut p = player();
                let before = p.clone();
                assert_eq!(select(&mut p, kind, b'0' + index), Some(Selection::NotOwned(index)));
                assert_eq!(p, before);
                p.set_byte(offset + index as usize - 1, 0x99);
                let mut expected = p.clone();
                expected.set_byte(if kind == EquipmentKind::Weapon { off::READY_WEAPON } else { off::READY_ARMOR }, index);
                assert_eq!(select(&mut p, kind, b'0' + index), Some(Selection::Equipped(index)));
                assert_eq!(p, expected);
            }
        }
    }
    #[test]
    fn thresholds_are_strict_and_use_raw_bcd_not_decimal() {
        for (kind, attr, max) in [(EquipmentKind::Weapon, off::AGI, 9), (EquipmentKind::Armor, off::STR, 6)] {
            for index in 0..=max {
                for raw in 0..=153 {
                    let mut p = player();
                    p.raw[off::WEAPONS..off::WEAPONS + 9].fill(1);
                    p.raw[off::ARMOR..off::ARMOR + 6].fill(1);
                    p.set_byte(attr, raw);
                    let before = p.clone();
                    let result = select(&mut p, kind, b'0' + index);
                    assert_eq!(result, Some(if 8 * index < raw { Selection::Equipped(index) } else { Selection::AttributeTooLow(index) }));
                    if 8 * index >= raw {
                        assert_eq!(p, before);
                    }
                }
            }
        }
    }
    #[test]
    fn zero_is_real_selection_and_high_armour_digits_select_skin() {
        for digit in b'7'..=b'9' {
            let mut p = player();
            assert_eq!(select(&mut p, EquipmentKind::Armor, digit), Some(Selection::Equipped(0)));
            assert_eq!(p.ready_armor(), 0);
        }
        let mut p = player();
        assert_eq!(select(&mut p, EquipmentKind::Weapon, b'0'), Some(Selection::Equipped(0)));
        assert_eq!(p.ready_weapon(), 0);
    }
    #[test]
    fn spells_need_no_ownership_class_or_attributes_and_are_not_cast() {
        for class in 0..4 {
            for digit in b'0'..=b'9' {
                let mut p = player();
                p.set_byte(off::CLASS, class);
                p.set_byte(off::STR, 0);
                p.set_byte(off::AGI, 0);
                let before = p.clone();
                assert_eq!(select(&mut p, EquipmentKind::Spell, digit), Some(Selection::Equipped(digit - b'0')));
                let mut expected = before;
                expected.set_ready_spell(digit - b'0');
                assert_eq!(p, expected);
            }
        }
    }

    #[test]
    fn displayed_requirement_and_usability_match_ready_and_wear() {
        // A few sheet values, including BCD that is not equal to the raw byte
        // (decimal 19 is packed 0x19 = 25, which is what an axe needs).
        let sheets = [0u8, 1, 9, 10, 11, 19, 20, 21, 25, 29, 30, 31, 40, 49, 50, 99];
        for (kind, attr, max) in [(EquipmentKind::Weapon, off::AGI, 9), (EquipmentKind::Armor, off::STR, 6)] {
            for index in 0..=max {
                let req = use_requirement(kind, index).expect("weapons and armour have a threshold");
                assert_eq!(req.attr, if kind == EquipmentKind::Weapon { "Agi" } else { "Str" });
                assert_eq!(req.min, min_displayed_attribute(index));
                let mut p = player();
                p.raw[off::WEAPONS..off::WEAPONS + 9].fill(1);
                p.raw[off::ARMOR..off::ARMOR + 6].fill(1);
                for d in sheets {
                    p.set_byte(attr, packed_decimal(d));
                    p.set_byte(if kind == EquipmentKind::Weapon { off::STR } else { off::AGI }, 0x99);
                    let usable = can_use(&p, kind, index);
                    assert_eq!(usable, d >= req.min, "{kind:?} index {index} sheet {d} min {}", req.min);
                    let mut q = p.clone();
                    match select(&mut q, kind, b'0' + index) {
                        Some(Selection::Equipped(i)) => {
                            assert_eq!(i, index);
                            assert!(usable, "select equipped a too-weak item: {kind:?} {index} sheet {d}");
                        }
                        Some(Selection::AttributeTooLow(i)) => {
                            assert_eq!(i, index);
                            assert!(!usable, "select rejected a usable item: {kind:?} {index} sheet {d}");
                        }
                        other => panic!("unexpected {other:?} for {kind:?} {index} sheet {d}"),
                    }
                }
            }
        }
        assert!(use_requirement(EquipmentKind::Spell, 5).is_none());
        let mut p = player();
        p.set_byte(off::STR, 0);
        p.set_byte(off::AGI, 0);
        assert!(can_use(&p, EquipmentKind::Spell, 5));
        assert_eq!(select(&mut p, EquipmentKind::Spell, b'5'), Some(Selection::Equipped(5)));
    }
}
