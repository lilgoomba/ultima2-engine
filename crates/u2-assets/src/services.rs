//! Fresh implementation of overhead service/quest transactions, SPEC §18.
use crate::battle::CombatRng;
use crate::choice::{ChoiceMenu, ChoiceRow};
use crate::exe::Exe;
use crate::map::MapId;
use crate::save::{off, PlayerRecord};
use crate::talk::TalkFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    Pub,
    Oracle,
    Npc { cell: u8, behavior: u8 },
    Offer { behavior: u8 },
}
#[derive(Debug, Clone, Copy)]
pub struct ServiceRules {
    pub drink_cost: u16,
    pub tribute_cost: u16,
    pub hotel_select: bool,
}
/// The owned Upgrade loader supplies byte5 bit0. Missing CFG explicitly uses
/// the verified base/random path; present truncated files are errors.
pub fn hotel_selection_config(data: Option<&[u8]>) -> crate::error::Result<bool> {
    match data {
        None => Ok(false),
        Some(bytes) => bytes.get(5).map(|b| b & 1 != 0).ok_or_else(|| crate::error::AssetError::Invalid("U2.CFG is shorter than the service option byte".into())),
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceOutcome {
    Invalid,
    Unaffordable,
    PubHint(u8),
    OracleClue(u8),
    Tribute(u16),
    ThankYou,
    Sword,
    EarnRing,
    Ring,
    WeaponGift,
    Training,
    Dialogue(String),
    Fixed(usize),
}
impl ServiceOutcome {
    pub fn message(&self, exe: &Exe) -> String {
        self.message_with(exe, false)
    }

    /// Play-window text: CR bytes in the EXE string stay line breaks
    /// ("A jester sings:" then "HO HO HO!"), not spaces.
    pub fn message_for_window(&self, exe: &Exe) -> String {
        self.message_with(exe, true)
    }

    fn message_with(&self, exe: &Exe, keep_cr: bool) -> String {
        let s = |off: usize| if keep_cr { exe.s_lines(off) } else { exe.s(off) };
        match self {
            Self::Invalid => "No transaction.".into(),
            Self::Unaffordable => s(0x228B),
            Self::PubHint(i) => format!("Barkeep: {}", exe.nth(0x18BC, *i as usize + 1)),
            Self::OracleClue(i) => exe.nth(0x1D6A, *i as usize + 1),
            Self::Tribute(gain) => format!("{} {}: +{gain} hits.", s(0x444D), s(0x4491)),
            Self::ThankYou => s(0x3EBA),
            Self::Sword => s(0x3EF7),
            Self::EarnRing => s(0x3F21),
            Self::Ring => s(0x3F37),
            Self::WeaponGift => s(0x3F6B),
            Self::Training => s(0x3FAF),
            Self::Dialogue(text) => text.clone(),
            Self::Fixed(offset) => s(*offset),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    PubMenu,
    Tip,
    Oracle,
    Offer(u8),
    Attribute(u8),
}
#[derive(Debug, Clone)]
pub struct ServiceSession {
    phase: Phase,
    rules: ServiceRules,
    special_offers: bool,
}
fn pay(p: &mut PlayerRecord, cost: u16) -> Result<(), ServiceOutcome> {
    if p.gold() < cost {
        return Err(ServiceOutcome::Unaffordable);
    }
    p.set_gold(p.gold() - cost);
    Ok(())
}
fn decimal(raw: u8) -> u8 {
    (raw >> 4) * 10 + (raw & 15)
}
fn packed(value: u8) -> u8 {
    (value / 10) * 16 + value % 10
}
fn train(p: &mut PlayerRecord, attribute: u8, amount: u8) {
    let offset = off::STR + attribute as usize;
    // Four saturating packed-decimal additions of the offer digit (0x3F9A).
    let mut v = p.byte(offset);
    for _ in 0..4 {
        v = crate::items::bcd_add_saturating(v, amount);
    }
    p.set_byte(offset, v);
}
impl ServiceSession {
    /// Err is a completed immediate interaction (including successful tribute),
    /// not an instruction to retry. No turn or food is charged in this module.
    pub fn new(kind: ServiceKind, p: &mut PlayerRecord, id: MapId, rules: ServiceRules, talk: Option<&TalkFile>) -> Result<Self, ServiceOutcome> {
        let phase = match kind {
            ServiceKind::Pub => Phase::PubMenu,
            ServiceKind::Oracle => Phase::Oracle,
            ServiceKind::Offer { behavior } => Phase::Offer(behavior),
            ServiceKind::Npc { cell, behavior } => {
                if behavior >= 128 {
                    if behavior == 0x81 && p.byte(off::PLANET_STATE) == 9 && id.ones() == 3 {
                        p.set_byte(off::RING_QUEST, 1);
                    }
                    let index = behavior - 128;
                    let text = if index == 0 { None } else { talk.and_then(|t| t.dialogues.get(index as usize - 1)) };
                    return Err(ServiceOutcome::Dialogue(
                        text.map(|d| d.rows().join(" ")).unwrap_or_else(|| "Missing or invalid TLK selector; unchecked original traversal is not reproduced.".into()),
                    ));
                }
                if cell == 0x6C {
                    pay(p, rules.tribute_cost)?;
                    let high = p.byte(off::HITS);
                    let gain = if high < 0x50 {
                        3
                    } else if high < 0x75 {
                        2
                    } else if high < 0x99 {
                        1
                    } else {
                        0
                    };
                    p.set_byte(off::HITS, packed(decimal(high) + gain));
                    return Err(ServiceOutcome::Tribute(gain as u16 * 100));
                }
                return Err(ServiceOutcome::Fixed(match cell {
                    0x60 => 0x42E3,
                    0x64 => 0x430B,
                    0x68 => 0x432F,
                    0xF0 => 0x4362,
                    0xF4 => 0x438B,
                    0xF8 => 0x43AD,
                    0xFC => 0x43DC,
                    _ => 0x42A9,
                }));
            }
        };
        Ok(Self { phase, rules, special_offers: id.tens() == 3 && id.ones() == 2 })
    }
    pub fn prompt(&self) -> String {
        match self.phase {
            Phase::PubMenu => format!("Pub: 1=Drink ({} gold), 2=Tip. Digit? (Esc ignored)", self.rules.drink_cost),
            Phase::Tip => "Tip how much? 0-9 gold (Esc ignored)".into(),
            Phase::Oracle => "Oracle: how much? 0-9 x100 gold (Esc ignored)".into(),
            Phase::Offer(_) => "Offer how much? 0-9 x100 gold (Esc ignored)".into(),
            Phase::Attribute(_) => "1=Str, 2=Agi, 3=Sta, 4=Cha, 5=Wis, 6=Int. Digit? (already paid; Esc ignored)".into(),
        }
    }
    /// Overlay list for Pub and hotel attribute menus.
    pub fn choice_menu(&self) -> Option<ChoiceMenu> {
        match self.phase {
            Phase::PubMenu => Some(ChoiceMenu::new(
                "Pub",
                "Digit or Enter. Esc ignored.",
                vec![ChoiceRow { key: b'1', label: format!("1  Drink ({} gold)", self.rules.drink_cost) }, ChoiceRow { key: b'2', label: "2  Tip".into() }],
                Some(b'1'),
            )),
            Phase::Attribute(_) => {
                let rows = ["Str", "Agi", "Sta", "Cha", "Wis", "Int"].iter().enumerate().map(|(i, n)| ChoiceRow { key: b'1' + i as u8, label: format!("{}  {n}", i + 1) }).collect();
                Some(ChoiceMenu::new("Train attribute", "Digit or Enter. Already paid. Esc ignored.", rows, Some(b'1')))
            }
            _ => None,
        }
    }

    pub fn input(&mut self, p: &mut PlayerRecord, key: u8, rng: &mut CombatRng) -> Option<ServiceOutcome> {
        if !key.is_ascii_digit() {
            return None;
        }
        let digit = key - b'0';
        match self.phase {
            Phase::PubMenu => match digit {
                1 => {
                    if let Err(outcome) = pay(p, self.rules.drink_cost) {
                        return Some(outcome);
                    }
                    rng.byte(); // Original discards this value and always selects1.
                    Some(ServiceOutcome::PubHint(1))
                }
                2 => {
                    self.phase = Phase::Tip;
                    None
                }
                _ => Some(ServiceOutcome::Invalid),
            },
            Phase::Tip => {
                if let Err(outcome) = pay(p, digit as u16) {
                    return Some(outcome);
                }
                let delta = match rng.byte() {
                    0 => 0,
                    1..=127 => 1,
                    _ => 255,
                };
                let index = digit.wrapping_add(delta);
                Some(ServiceOutcome::PubHint(if index < 10 { index } else { 0 }))
            }
            Phase::Oracle => {
                if let Err(outcome) = pay(p, digit as u16 * 100) {
                    return Some(outcome);
                }
                Some(ServiceOutcome::OracleClue(digit))
            }
            Phase::Attribute(amount) => {
                if (1..=6).contains(&digit) {
                    train(p, digit - 1, amount);
                    Some(ServiceOutcome::Training)
                } else {
                    Some(ServiceOutcome::ThankYou)
                }
            }
            Phase::Offer(behavior) => {
                if let Err(outcome) = pay(p, digit as u16 * 100) {
                    return Some(outcome);
                }
                if behavior < 128 || !self.special_offers {
                    return Some(ServiceOutcome::ThankYou);
                }
                Some(match behavior {
                    0x81 if digit >= 5 => {
                        p.set_weapon(8, 1);
                        ServiceOutcome::Sword
                    }
                    0x81 => ServiceOutcome::ThankYou,
                    0x82 if digit < 5 => ServiceOutcome::ThankYou,
                    0x82 if p.byte(off::RING_QUEST) == 0 => ServiceOutcome::EarnRing,
                    0x82 => {
                        p.set_item(0, 1);
                        ServiceOutcome::Ring
                    }
                    0x83 => {
                        let index = (rng.byte() & 7) as usize;
                        p.set_weapon(index, (p.weapon(index) + 1) % 100);
                        ServiceOutcome::WeaponGift
                    }
                    _ => {
                        if self.rules.hotel_select {
                            self.phase = Phase::Attribute(digit);
                            return None;
                        }
                        let mut index = rng.byte() & 7;
                        if index < 6 && p.byte(off::STR + index as usize) == 0x99 {
                            let mut found = false;
                            for _ in 0..6 {
                                if p.byte(off::STR + index as usize) != 0x99 {
                                    found = true;
                                    break;
                                }
                                index = if index == 0 { 5 } else { index - 1 };
                            }
                            if !found {
                                index = 255;
                            }
                        }
                        if index < 6 {
                            train(p, index, digit);
                            ServiceOutcome::Training
                        } else {
                            ServiceOutcome::ThankYou
                        }
                    }
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id() -> MapId {
        MapId::parse("MAPX32").unwrap()
    }
    fn rules(select: bool) -> ServiceRules {
        ServiceRules { drink_cost: 7, tribute_cost: 51, hotel_select: select }
    }
    fn player() -> PlayerRecord {
        let mut p = PlayerRecord::empty();
        p.set_gold(9999);
        p.set_hits(4999);
        p.set_byte(off::MAP_TENS, 3);
        p.set_byte(off::MAP_ONES, 2);
        p
    }
    #[test]
    fn prices_are_runtime_operands_and_cfg_is_not_guessed_from_player() {
        let mut data = vec![0; 0x4483];
        data[0x181e] = 0x17;
        data[0x4482] = 0x63;
        let r = Exe::unchecked(data.clone()).service_rules(true).unwrap();
        assert_eq!(r.drink_cost, 17);
        assert_eq!(r.tribute_cost, 63);
        assert!(r.hotel_select);
        data[0x181e] = 0xff;
        assert!(Exe::unchecked(data).service_rules(false).is_err());
        assert!(Exe::unchecked(vec![]).service_rules(false).is_err());
        assert!(!hotel_selection_config(None).unwrap());
        assert!(hotel_selection_config(Some(&[0; 5])).is_err());
        assert!(hotel_selection_config(Some(&[0, 0, 0, 0, 0, 3])).unwrap());
        assert!(!hotel_selection_config(Some(&[0, 0, 0, 0, 0, 2])).unwrap());
    }
    #[test]
    fn king_immediately_pays_at_every_hit_threshold_even_if_no_gain() {
        for (before, after) in [(0, 300), (4999, 5299), (5000, 5200), (7499, 7699), (7500, 7600), (9899, 9999), (9900, 9900), (9999, 9999)] {
            let mut p = player();
            p.set_hits(before);
            p.set_gold(51);
            assert_eq!(ServiceSession::new(ServiceKind::Npc { cell: 0x6c, behavior: 0 }, &mut p, id(), rules(false), None).unwrap_err(), ServiceOutcome::Tribute(after - before));
            assert_eq!(p.hits(), after);
            assert_eq!(p.gold(), 0);
        }
        let mut p = player();
        p.set_gold(50);
        let raw = p.raw.clone();
        assert_eq!(ServiceSession::new(ServiceKind::Npc { cell: 0x6c, behavior: 0 }, &mut p, id(), rules(false), None).unwrap_err(), ServiceOutcome::Unaffordable);
        assert_eq!(p.raw, raw);
    }
    #[test]
    fn every_non_digit_is_free_while_zero_is_a_real_paid_or_free_choice() {
        for kind in [ServiceKind::Pub, ServiceKind::Oracle, ServiceKind::Offer { behavior: 0x84 }] {
            let mut p = player();
            let mut s = ServiceSession::new(kind, &mut p, id(), rules(true), None).unwrap();
            let raw = p.raw.clone();
            let mut rng = CombatRng::seeded(1);
            let old = rng.state;
            for key in (0..=255).filter(|b: &u8| !b.is_ascii_digit()) {
                assert_eq!(s.input(&mut p, key, &mut rng), None);
            }
            assert_eq!(p.raw, raw);
            assert_eq!(rng.state, old);
        }
        let mut p = player();
        p.set_gold(0);
        let mut rng = CombatRng::seeded(1);
        let mut s = ServiceSession::new(ServiceKind::Oracle, &mut p, id(), rules(false), None).unwrap();
        assert_eq!(s.input(&mut p, b'0', &mut rng), Some(ServiceOutcome::OracleClue(0)));
        assert_eq!(p.gold(), 0);
    }
    #[test]
    fn pub_drink_draw_is_discarded_and_tip_uses_signed_random_not_magnitude() {
        for value in 0..=255u8 {
            let mut p = player();
            p.set_gold(7);
            let mut rng = CombatRng { state: [0, 0, 0, 0, 0, value.wrapping_sub(1)] };
            let mut s = ServiceSession::new(ServiceKind::Pub, &mut p, id(), rules(false), None).unwrap();
            assert_eq!(s.input(&mut p, b'1', &mut rng), Some(ServiceOutcome::PubHint(1)));
            assert_eq!(p.gold(), 0);
            assert_eq!(rng.state[0], value);
            let mut s = ServiceSession::new(ServiceKind::Pub, &mut p, id(), rules(false), None).unwrap();
            p.set_gold(5);
            rng.state = [0, 0, 0, 0, 0, value.wrapping_sub(1)];
            assert_eq!(s.input(&mut p, b'2', &mut rng), None);
            assert_eq!(
                s.input(&mut p, b'5', &mut rng),
                Some(ServiceOutcome::PubHint(if value == 0 {
                    5
                } else if value < 128 {
                    6
                } else {
                    4
                }))
            );
            assert_eq!(p.gold(), 0);
        }
    }
    #[test]
    fn hotel_pays_before_selection_invalid_does_not_refund_and_gain_saturates() {
        let mut p = player();
        p.set_gold(900);
        p.set_byte(off::INT, 0x98);
        let mut rng = CombatRng::seeded(1);
        let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x84 }, &mut p, id(), rules(true), None).unwrap();
        assert_eq!(s.input(&mut p, b'9', &mut rng), None);
        assert_eq!(p.gold(), 0);
        assert_eq!(s.input(&mut p, 27, &mut rng), None);
        assert_eq!(s.input(&mut p, b'6', &mut rng), Some(ServiceOutcome::Training));
        assert_eq!(p.byte(off::INT), 0x99);
        for key in *b"0789" {
            let mut p = player();
            let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x84 }, &mut p, id(), rules(true), None).unwrap();
            s.input(&mut p, b'1', &mut rng);
            let paid = p.raw.clone();
            assert_eq!(s.input(&mut p, key, &mut rng), Some(ServiceOutcome::ThankYou));
            assert_eq!(p.raw, paid);
        }
    }
    #[test]
    fn special_offers_are_gated_to_the_aftermath_town() {
        // Official Hotel California keystrokes: offer 9, then attribute 1 or 2.
        // MAPX22 only thanks; MAPX32 trains. Matches the original executions.
        let mut rng = CombatRng::seeded(1);
        let mut p = player();
        p.set_gold(3207);
        p.set_byte(off::STR, 0x31);
        p.set_byte(off::AGI, 0x44);
        let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x84 }, &mut p, MapId::parse("MAPX22").unwrap(), rules(true), None).unwrap();
        assert_eq!(s.input(&mut p, b'9', &mut rng), Some(ServiceOutcome::ThankYou));
        assert_eq!(p.gold(), 2307);
        assert_eq!(p.byte(off::STR), 0x31);
        assert_eq!(p.byte(off::AGI), 0x44);

        let mut p = player();
        p.set_gold(3207);
        p.set_byte(off::STR, 0x31);
        p.set_byte(off::AGI, 0x44);
        let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x84 }, &mut p, MapId::parse("MAPX32").unwrap(), rules(true), None).unwrap();
        assert_eq!(s.input(&mut p, b'9', &mut rng), None);
        assert_eq!(p.gold(), 2307);
        assert_eq!(s.input(&mut p, b'1', &mut rng), Some(ServiceOutcome::Training));
        assert_eq!(p.byte(off::STR), 0x67);
        assert_eq!(p.byte(off::AGI), 0x44);
        p.set_gold(3207);
        let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x84 }, &mut p, MapId::parse("MAPX32").unwrap(), rules(true), None).unwrap();
        assert_eq!(s.input(&mut p, b'9', &mut rng), None);
        assert_eq!(s.input(&mut p, b'2', &mut rng), Some(ServiceOutcome::Training));
        assert_eq!(p.byte(off::AGI), 0x80);
    }
    #[test]
    fn quest_rewards_have_exact_gates_and_overwrite_not_increment() {
        let mut rng = CombatRng::seeded(1);
        for behavior in [0x81, 0x82] {
            let mut p = player();
            p.set_gold(500);
            p.set_byte(off::RING_QUEST, 1);
            p.set_weapon(8, 99);
            p.set_item(0, 99);
            let mut s = ServiceSession::new(ServiceKind::Offer { behavior }, &mut p, id(), rules(false), None).unwrap();
            let outcome = s.input(&mut p, b'5', &mut rng).unwrap();
            assert_eq!(p.gold(), 0);
            if behavior == 0x81 {
                assert_eq!(outcome, ServiceOutcome::Sword);
                assert_eq!(p.weapon(8), 1);
            } else {
                assert_eq!(outcome, ServiceOutcome::Ring);
                assert_eq!(p.item(0), 1);
            }
        }
        let mut p = player();
        p.set_byte(off::RING_QUEST, 0);
        let mut s = ServiceSession::new(ServiceKind::Offer { behavior: 0x82 }, &mut p, id(), rules(false), None).unwrap();
        assert_eq!(s.input(&mut p, b'5', &mut rng), Some(ServiceOutcome::EarnRing));
        assert_eq!(p.gold(), 9499);
        assert_eq!(p.item(0), 0);
    }
    #[test]
    fn named_npc_priority_quest_flag_and_invalid_selector_do_not_guess_tlk() {
        use crate::talk::Dialogue;
        let talk = TalkFile { dialogues: vec![Dialogue { text: "First".into() }, Dialogue { text: "Second".into() }] };
        let mut p = player();
        p.set_byte(off::MAP_ONES, 3);
        p.set_byte(off::PLANET_STATE, 9);
        assert_eq!(
            ServiceSession::new(ServiceKind::Npc { cell: 0x6c, behavior: 0x81 }, &mut p, MapId::parse("MAPX33").unwrap(), rules(false), Some(&talk)).unwrap_err(),
            ServiceOutcome::Dialogue("First".into())
        );
        assert_eq!(p.byte(off::RING_QUEST), 1);
        assert_eq!(p.gold(), 9999);
        let msg = ServiceSession::new(ServiceKind::Npc { cell: 0x60, behavior: 0xff }, &mut p, id(), rules(false), Some(&talk)).unwrap_err().message(&Exe::unchecked(vec![]));
        assert!(msg.contains("invalid TLK"));
        assert!(!msg.contains("First"));
    }
}
