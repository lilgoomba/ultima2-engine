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
        for class in 1..=4 {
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
}
