//! Independently implemented retail rules from SPEC §17. Names and numeric
//! pricing parameters are read from the owned EXE; no original tables here.
use crate::choice::{ChoiceMenu, ChoiceRow};
use crate::equipment::EquipmentKind;
use crate::exe::Exe;
use crate::map::{MapId, WorldMap};
use crate::monsters::MapMonsters;
use crate::save::{off, PlayerRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopKind {
    Weapons,
    Armour,
    Food,
    Cleric,
    Wizard,
    Transport,
    Pub,
    Oracle,
    Hotel,
}
impl ShopKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Weapons => "Weapons",
            Self::Armour => "Armour",
            Self::Food => "Food",
            Self::Cleric => "Cleric spells",
            Self::Wizard => "Wizard spells",
            Self::Transport => "Horse",
            Self::Pub => "Pub",
            Self::Oracle => "Oracle",
            Self::Hotel => "Hotel",
        }
    }
    fn index(self, digit: u8) -> Option<u8> {
        match self {
            Self::Weapons if (1..=8).contains(&digit) => Some(digit),
            Self::Armour | Self::Cleric if (1..=6).contains(&digit) => Some(digit),
            Self::Wizard if (1..=6).contains(&digit) => Some(if digit >= 4 { digit + 3 } else { digit }),
            Self::Food | Self::Transport => Some(0),
            _ => None,
        }
    }
    pub fn item_name(self, exe: &Exe, index: u8) -> String {
        match self {
            Self::Weapons => EquipmentKind::Weapon.name(exe, index),
            Self::Armour => EquipmentKind::Armor.name(exe, index),
            Self::Cleric | Self::Wizard => EquipmentKind::Spell.name(exe, index),
            _ => self.label().into(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopTarget {
    None,
    Npc(usize),
    Shop(ShopKind),
}
/// Original active NPC priority; O uses this even outdoors.
pub fn adjacent_npc(p: &PlayerRecord, mon: &MapMonsters, dx: i32, dy: i32) -> Option<usize> {
    if !matches!((dx, dy), (1, 0) | (-1, 0) | (0, 1) | (0, -1)) {
        return None;
    }
    let (x, y) = (p.x() as i32 + dx, p.y() as i32 + dy);
    (1..32).rev().find(|&i| {
        let s = mon.slot(i);
        s.cell != 0 && s.x as i32 == x && s.y as i32 == y
    })
}
/// Original target priority and counter/quadrant dispatch. No sign scanning.
pub fn target(p: &PlayerRecord, id: MapId, map: &WorldMap, mon: &MapMonsters, dx: i32, dy: i32) -> ShopTarget {
    if !matches!((dx, dy), (1, 0) | (-1, 0) | (0, 1) | (0, -1)) {
        return ShopTarget::None;
    }
    let (x, y) = (p.x() as i32 + dx, p.y() as i32 + dy);
    if let Some(i) = adjacent_npc(p, mon, dx, dy) {
        return if id.ones() != 0 { ShopTarget::Npc(i) } else { ShopTarget::None };
    }
    if id.ones() == 0 || id.ones() > 3 {
        return ShopTarget::None;
    }
    let (xx, yy) = (x + dx, y + dy);
    if !(0..64).contains(&x) || !(0..64).contains(&y) || !(0..64).contains(&xx) || !(0..64).contains(&yy) {
        return ShopTarget::None;
    }
    let counter = map.cell(x as usize, y as usize);
    if !(counter >= 128 || counter == 0x7c) || map.cell(xx as usize, yy as usize) != 0x68 {
        return ShopTarget::None;
    }
    let east = p.x() >= 32;
    let south = p.y() >= 32;
    ShopTarget::Shop(if id.ones() == 2 {
        match (east, south) {
            (false, false) => ShopKind::Weapons,
            (true, false) => ShopKind::Armour,
            (false, true) => ShopKind::Pub,
            (true, true) => ShopKind::Transport,
        }
    } else {
        match (east, south) {
            (false, false) => ShopKind::Oracle,
            (true, false) => ShopKind::Food,
            (false, true) => ShopKind::Wizard,
            (true, true) => ShopKind::Cleric,
        }
    })
}
#[derive(Debug, Clone, Copy)]
pub struct ShopRules {
    pub seed: u16,
    pub rank_offset: u8,
    pub food_rank: u8,
    pub horse_rank: u8,
}
impl ShopRules {
    pub fn price(self, p: &PlayerRecord, kind: ShopKind, index: u8) -> u16 {
        let decimal = |raw: u8| (raw >> 4) as u16 * 10 + (raw & 15) as u16;
        let sum = (decimal(p.charisma()) + decimal(p.intelligence())).min(99) as u8;
        let packed = (sum / 10) * 16 + sum % 10;
        let bits = (8 - packed.leading_zeros() as u8).max(1);
        let rank = match kind {
            ShopKind::Food => self.food_rank,
            ShopKind::Transport => self.horse_rank,
            ShopKind::Armour => index * 2,
            _ => index,
        };
        let (mut a, mut b) = (self.seed, self.seed);
        for _ in 0..(rank + self.rank_offset).saturating_sub(bits) {
            let next = (a + b) % 10000;
            a = b;
            b = next;
        }
        b
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub kind: ShopKind,
    pub index: u8,
    pub cost: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Bought(Quote),
    Declined,
    InvalidChoice,
    Unaffordable,
    WrongClass,
    Unsupported(ShopKind),
}
impl Outcome {
    pub fn message(self, exe: &Exe) -> String {
        match self {
            Self::Bought(q) => format!("Bought {} (-{} gold)", q.kind.item_name(exe, q.index), q.cost),
            Self::Declined => "No purchase.".into(),
            Self::InvalidChoice => "No such stock. No purchase.".into(),
            Self::Unaffordable => "You do not have that much gold!".into(),
            Self::WrongClass => "This spell merchant does not serve your class.".into(),
            Self::Unsupported(kind) => format!("{} interaction is not verified/implemented.", kind.label()),
        }
    }
}
#[derive(Debug, Clone)]
pub struct ShopSession {
    pub kind: ShopKind,
    pub quote: Option<Quote>,
    rules: ShopRules,
}
impl ShopSession {
    pub fn new(kind: ShopKind, p: &PlayerRecord, rules: ShopRules) -> Result<Self, Outcome> {
        if matches!(kind, ShopKind::Pub | ShopKind::Oracle | ShopKind::Hotel) {
            return Err(Outcome::Unsupported(kind));
        }
        if (kind == ShopKind::Cleric && p.byte(off::CLASS) != 1) || (kind == ShopKind::Wizard && p.byte(off::CLASS) != 2) {
            return Err(Outcome::WrongClass);
        }
        let quote = if matches!(kind, ShopKind::Food | ShopKind::Transport) { Some(Quote { kind, index: 0, cost: rules.price(p, kind, 0) }) } else { None };
        Ok(Self { kind, quote, rules })
    }
    pub fn prompt(&self, exe: &Exe) -> String {
        if let Some(q) = self.quote {
            let amount = match q.kind {
                ShopKind::Food => 100,
                ShopKind::Cleric | ShopKind::Wizard => 5,
                _ => 1,
            };
            return format!("{}: {} x{} for {} gold. Y/N?", q.kind.label(), q.kind.item_name(exe, q.index), amount, q.cost);
        }
        let max = if self.kind == ShopKind::Weapons { 8 } else { 6 };
        let choices: Vec<_> = (1..=max).map(|i| format!("{i}={}", self.kind.item_name(exe, self.kind.index(i).unwrap()))).collect();
        format!("{}: {}. Digit? (0 leaves; Esc ignored)", self.kind.label(), choices.join(", "))
    }

    /// Overlay list for a digit catalog. Food / horse quotes have no list.
    pub fn choice_menu(&self, exe: &Exe, player: &PlayerRecord) -> Option<ChoiceMenu> {
        if self.quote.is_some() {
            return None;
        }
        let max = if self.kind == ShopKind::Weapons { 8 } else { 6 };
        let mut rows = vec![ChoiceRow::new(b'0', "0  Leave")];
        for d in 1..=max {
            let index = self.kind.index(d)?;
            let name = self.kind.item_name(exe, index);
            let gold = self.rules.price(player, self.kind, index);
            let mut row = ChoiceRow::priced(b'0' + d, format!("{d}  {name}"), gold);
            let kind = match self.kind {
                ShopKind::Weapons => Some(EquipmentKind::Weapon),
                ShopKind::Armour => Some(EquipmentKind::Armor),
                _ => None,
            };
            if let Some(kind) = kind {
                row = row.with_use(kind, index, player);
            }
            rows.push(row);
        }
        Some(ChoiceMenu::new(self.kind.label(), "Digit or Enter. 0 leaves.", rows, Some(b'0')))
    }
    /// None is an unfinished modal interaction. A finished rejection also ends
    /// this command; callers must not reopen it or charge a separate turn.
    pub fn input(&mut self, p: &mut PlayerRecord, key: u8) -> Option<Outcome> {
        let Some(q) = self.quote else {
            if !key.is_ascii_digit() {
                return None;
            }
            let Some(index) = self.kind.index(key - b'0') else {
                return Some(Outcome::InvalidChoice);
            };
            self.quote = Some(Quote { kind: self.kind, index, cost: self.rules.price(p, self.kind, index) });
            return None;
        };
        if !key.eq_ignore_ascii_case(&b'Y') {
            return Some(Outcome::Declined);
        }
        if p.gold() < q.cost {
            return Some(Outcome::Unaffordable);
        }
        p.set_gold(p.gold() - q.cost);
        match q.kind {
            // `clc; adc al, n; daa` on the raw count byte (file 0x1A1A,
            // 0x1BA4, 0x1F1D.., 0x2044): modulo 100 for packed decimal.
            ShopKind::Weapons => bump(p, off::WEAPONS + q.index as usize - 1, 1),
            ShopKind::Armour => bump(p, off::ARMOR + q.index as usize - 1, 1),
            ShopKind::Cleric | ShopKind::Wizard => bump(p, off::SPELLS + q.index as usize - 1, 5),
            ShopKind::Food => bump(p, off::FOOD, 1),
            _ => {}
        }
        Some(Outcome::Bought(q))
    }
}

fn bump(p: &mut PlayerRecord, offset: usize, n: u8) {
    p.set_byte(offset, crate::items::bcd_add(p.byte(offset), n));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> ShopRules {
        ShopRules { seed: 7, rank_offset: 9, food_rank: 2, horse_rank: 5 }
    }
    fn player() -> PlayerRecord {
        let mut p = PlayerRecord::empty();
        p.set_gold(9999);
        p.set_food_hundredths(999999);
        p
    }
    fn purchase(kind: ShopKind, p: &mut PlayerRecord, choice: u8) -> Outcome {
        let mut s = ShopSession::new(kind, p, rules()).unwrap();
        if s.quote.is_none() {
            assert_eq!(s.input(p, b'0' + choice), None);
        }
        s.input(p, b'Y').unwrap()
    }
    #[test]
    fn pricing_uses_packed_sum_bitlength_and_runtime_seed_not_old_tiers() {
        let mut p = player();
        p.set_byte(off::CHA, 0x11);
        assert_eq!(rules().price(&p, ShopKind::Weapons, 1), 91);
        p.set_byte(off::CHA, 0x99);
        p.set_byte(off::INT, 0x99);
        let capped = rules().price(&p, ShopKind::Armour, 6);
        p.set_byte(off::CHA, 0x50);
        p.set_byte(off::INT, 0x49);
        assert_eq!(rules().price(&p, ShopKind::Armour, 6), capped);
        assert_ne!(rules().price(&p, ShopKind::Armour, 3), rules().price(&p, ShopKind::Weapons, 3));
    }
    #[test]
    fn exact_payment_succeeds_and_unaffordable_preserves_all_bytes() {
        for kind in [ShopKind::Weapons, ShopKind::Armour, ShopKind::Food, ShopKind::Transport, ShopKind::Cleric, ShopKind::Wizard] {
            let mut p = player();
            p.set_byte(off::CLASS, if kind == ShopKind::Cleric { 1 } else { 2 });
            let mut s = ShopSession::new(kind, &p, rules()).unwrap();
            if s.quote.is_none() {
                s.input(&mut p, b'1');
            }
            let price = s.quote.unwrap().cost;
            assert!(price > 0);
            p.set_gold(price - 1);
            let before = p.clone();
            assert_eq!(s.input(&mut p, b'Y'), Some(Outcome::Unaffordable));
            assert_eq!(p, before);
            p.set_gold(price);
            assert!(matches!(purchase(kind, &mut p, 1), Outcome::Bought(_)));
            assert_eq!(p.gold(), 0);
        }
    }
    #[test]
    fn stock_bounds_and_all_non_digit_selection_input_are_original() {
        for kind in [ShopKind::Weapons, ShopKind::Armour, ShopKind::Cleric, ShopKind::Wizard] {
            for key in 0u8..=255 {
                let mut p = player();
                p.set_byte(off::CLASS, if kind == ShopKind::Cleric { 1 } else { 2 });
                let before = p.clone();
                let mut s = ShopSession::new(kind, &p, rules()).unwrap();
                let result = s.input(&mut p, key);
                if !key.is_ascii_digit() {
                    assert_eq!(result, None);
                    assert!(s.quote.is_none());
                } else if key == b'0' || key > if kind == ShopKind::Weapons { b'8' } else { b'6' } {
                    assert_eq!(result, Some(Outcome::InvalidChoice));
                } else {
                    assert_eq!(result, None);
                    assert!(s.quote.is_some());
                }
                assert_eq!(p, before);
            }
        }
    }
    #[test]
    fn only_yes_confirms_and_escape_declines_quote_not_selection() {
        for key in [0, 27, b'N', b'0', b'9', b' '] {
            let mut p = player();
            let before = p.clone();
            let mut s = ShopSession::new(ShopKind::Food, &p, rules()).unwrap();
            assert_eq!(s.input(&mut p, key), Some(Outcome::Declined));
            assert_eq!(p, before);
        }
    }
    #[test]
    fn deliveries_wrap_counts_food_and_keep_fraction_and_ready_equipment() {
        let mut p = player();
        p.set_weapon(0, 99);
        p.set_armor(0, 99);
        p.set_ready_weapon(8);
        p.set_ready_armor(4);
        p.set_ready_spell(9);
        purchase(ShopKind::Weapons, &mut p, 1);
        purchase(ShopKind::Armour, &mut p, 1);
        assert_eq!((p.weapon(0), p.armor(0)), (0, 0));
        p.set_byte(off::CLASS, 2);
        p.set_spell(6, 99);
        purchase(ShopKind::Wizard, &mut p, 4);
        assert_eq!(p.spell(6), 4);
        purchase(ShopKind::Food, &mut p, 0);
        assert_eq!(p.food_hundredths(), 9999);
        assert_eq!((p.ready_weapon(), p.ready_armor(), p.ready_spell()), (8, 4, 9));
    }
    #[test]
    fn spell_classes_and_unsupported_services_do_not_guess_rewards() {
        for class in 0..4 {
            let mut p = player();
            p.set_byte(off::CLASS, class);
            assert_eq!(ShopSession::new(ShopKind::Cleric, &p, rules()).is_ok(), class == 1);
            assert_eq!(ShopSession::new(ShopKind::Wizard, &p, rules()).is_ok(), class == 2);
        }
        for kind in [ShopKind::Pub, ShopKind::Oracle, ShopKind::Hotel] {
            let p = player();
            assert_eq!(ShopSession::new(kind, &p, rules()).unwrap_err(), Outcome::Unsupported(kind));
        }
    }
    #[test]
    fn runtime_reader_rejects_truncated_or_invalid_parameters() {
        assert!(Exe::unchecked(vec![]).shop_rules().is_err());
        assert!(Exe::unchecked(vec![0; crate::exe::ULTIMAII_EXE_SIZE]).shop_rules().is_err());
    }

    #[test]
    fn overlay_price_equals_the_quoted_transaction_price() {
        let exe = Exe::unchecked(vec![]);
        let catalogs = [ShopKind::Weapons, ShopKind::Armour, ShopKind::Cleric, ShopKind::Wizard];
        let quotes = [ShopKind::Food, ShopKind::Transport];
        let characters = [(0x00, 0x00, 1), (0x10, 0x10, 1), (0x11, 0x00, 1), (0x25, 0x25, 1), (0x50, 0x49, 1), (0x99, 0x99, 1), (0x12, 0x34, 2), (0x01, 0x99, 2), (0x30, 0x05, 2)];
        for (cha, int, class) in characters {
            let mut p = player();
            p.set_byte(off::CHA, cha);
            p.set_byte(off::INT, int);
            p.set_byte(off::CLASS, class);
            for kind in catalogs {
                let ok = ShopSession::new(kind, &p, rules());
                if (kind == ShopKind::Cleric && class != 1) || (kind == ShopKind::Wizard && class != 2) {
                    assert!(ok.is_err(), "{kind:?} class {class}");
                    continue;
                }
                let session = ok.unwrap();
                let menu = session.choice_menu(&exe, &p).expect("catalog should have a list");
                let mut seen = 0;
                for row in &menu.rows {
                    if row.key == b'0' {
                        assert_eq!(row.price, None, "Leave has no price");
                        continue;
                    }
                    let index = kind.index(row.key - b'0').unwrap();
                    let expected = rules().price(&p, kind, index);
                    assert_eq!(row.price, Some(expected), "{kind:?} digit {} cha={cha:02x} int={int:02x}", row.key - b'0');
                    let mut buy = ShopSession::new(kind, &p, rules()).unwrap();
                    assert_eq!(buy.input(&mut p, row.key), None);
                    assert_eq!(buy.quote.unwrap().cost, expected, "Y/N quote must match the list");
                    seen += 1;
                }
                let max = if kind == ShopKind::Weapons { 8 } else { 6 };
                assert_eq!(seen, max);
            }
            for kind in quotes {
                let session = ShopSession::new(kind, &p, rules()).unwrap();
                assert!(session.choice_menu(&exe, &p).is_none(), "{kind:?} has no list");
                assert_eq!(session.quote.unwrap().cost, rules().price(&p, kind, 0));
            }
        }
    }

    #[test]
    fn catalog_requirements_match_ready_wear_and_unusable_items_can_still_be_bought() {
        let exe = Exe::unchecked(vec![]);
        let mut p = player();
        p.set_byte(off::CLASS, 0);
        p.set_byte(off::AGI, 0x20); // displayed 20
        p.set_byte(off::STR, 0x20);
        p.set_gold(9999);
        let weapons = ShopSession::new(ShopKind::Weapons, &p, rules()).unwrap().choice_menu(&exe, &p).unwrap();
        let armour = ShopSession::new(ShopKind::Armour, &p, rules()).unwrap().choice_menu(&exe, &p).unwrap();
        let sword = weapons.rows.iter().find(|r| r.key == b'5').unwrap();
        let dagger = weapons.rows.iter().find(|r| r.key == b'1').unwrap();
        let plate = armour.rows.iter().find(|r| r.key == b'4').unwrap();
        let cloth = armour.rows.iter().find(|r| r.key == b'1').unwrap();
        assert_eq!(sword.requirement.unwrap().label(), "Agi 29");
        assert!(!sword.usable);
        assert_eq!(dagger.requirement.unwrap().label(), "Agi 9");
        assert!(dagger.usable);
        assert_eq!(plate.requirement.unwrap().label(), "Str 21");
        assert!(!plate.usable);
        assert!(cloth.usable);
        // Buying is still allowed, as in the original.
        let before = (p.weapon(4), p.gold());
        let mut buy = ShopSession::new(ShopKind::Weapons, &p, rules()).unwrap();
        assert_eq!(buy.input(&mut p, b'5'), None);
        let cost = buy.quote.unwrap().cost;
        assert_eq!(cost, sword.price.unwrap());
        assert!(matches!(buy.input(&mut p, b'Y'), Some(Outcome::Bought(_))));
        assert_eq!(p.weapon(4), before.0 + 1);
        assert_eq!(p.gold(), before.1 - cost);
        // Spell catalogs have no Ready/Wear/Cast per-item requirement.
        p.set_byte(off::CLASS, 2);
        let wizard = ShopSession::new(ShopKind::Wizard, &p, rules()).unwrap().choice_menu(&exe, &p).unwrap();
        assert!(wizard.rows.iter().all(|r| r.requirement.is_none() && r.usable));
    }
}
