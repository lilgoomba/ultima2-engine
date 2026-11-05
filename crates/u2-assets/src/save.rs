//! Player save (`PLAYER`, and `PLAYER.U2/PLAYER`). See docs/SPEC.md §8.
//!
//! The logical record is 256 bytes. On disk it may be followed by a
//! 128-byte DOS trailer (`PLAYER` in the game folder is often 384 bytes;
//! the in-progress copy under `PLAYER.U2/` is 256). Fields below were
//! established from public hex-cheat notes and checked against an owned
//! save; the raw record is preserved so unknown bytes round-trip.

use crate::error::Result;
use crate::split_core_trailer;

pub const SAVE_CORE_SIZE: usize = 256;
pub const NAME_LEN: usize = 16;
pub const WEAPON_COUNT: usize = 9;
pub const ARMOR_COUNT: usize = 6;
pub const ITEM_COUNT: usize = 16;

/// Documented field offsets.
pub mod off {
    pub const NAME: usize = 0x00; // ASCIIZ, 16 bytes
    pub const SEX: usize = 0x10; // b'M' or b'F'
    pub const RACE: usize = 0x11; // 1..=4
    pub const CLASS: usize = 0x12; // 1..=4
    /// Ready weapon index (0 = hands, 1..=9 = dagger..quicksword).
    pub const READY_WEAPON: usize = 0x13;
    pub const STR: usize = 0x15;
    pub const AGI: usize = 0x16;
    pub const STA: usize = 0x17;
    pub const CHA: usize = 0x18;
    pub const WIS: usize = 0x19;
    pub const INT: usize = 0x1A;
    pub const HITS: usize = 0x1B; // u16le
    pub const FOOD: usize = 0x1D; // u16le
    pub const EXP: usize = 0x20; // u16le
    pub const GOLD: usize = 0x22; // u16le
    pub const POS_X: usize = 0x24;
    pub const POS_Y: usize = 0x25;
    /// Ready armour index (0 = skin, 1..=6 = cloth..power).
    pub const READY_ARMOR: usize = 0x2C;
    /// Ready spell index (0 = none, 1..=9 = light..kill).
    pub const READY_SPELL: usize = 0x2D;
    pub const TORCHES: usize = 0x2E;
    pub const KEYS: usize = 0x2F;
    pub const TOOLS: usize = 0x30;
    pub const WEAPONS: usize = 0x41; // 9 bytes: dagger..quicksword
    pub const ARMOR: usize = 0x61; // 6 bytes: cloth..power
    /// Overworld return X/Y, written when entering a settlement (DS:5A/5B).
    pub const WORLD_X: usize = 0x5A;
    pub const WORLD_Y: usize = 0x5B;
    pub const ITEMS: usize = 0xA0; // 16 bytes: ring..tri-lithium
    /// Spell counts for Light..Kill (9 bytes). File offsets restated from the
    /// Ztats loop in `ULTIMAII.EXE`, which reads spells at DS:[di+0xB6] the
    /// same way it reads weapons at DS:[di+0x76] and armour at DS:[di+0x96];
    /// those memory addresses sit 0x36 above the known file offsets 0x41 and
    /// 0x61, so the file spell table starts at 0xB7 - 0x36 = 0x81.
    pub const SPELLS: usize = 0x81;
}

pub const SPELL_COUNT: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub fn from_byte(b: u8) -> Option<Sex> {
        match b {
            b'M' | b'm' => Some(Sex::Male),
            b'F' | b'f' => Some(Sex::Female),
            _ => None,
        }
    }

    pub fn as_byte(self) -> u8 {
        match self {
            Sex::Male => b'M',
            Sex::Female => b'F',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Race {
    Human = 1,
    Elf = 2,
    Dwarf = 3,
    Hobbit = 4,
}

impl Race {
    pub fn from_u8(v: u8) -> Option<Race> {
        match v {
            1 => Some(Race::Human),
            2 => Some(Race::Elf),
            3 => Some(Race::Dwarf),
            4 => Some(Race::Hobbit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Fighter = 1,
    Cleric = 2,
    Wizard = 3,
    Thief = 4,
}

impl Class {
    pub fn from_u8(v: u8) -> Option<Class> {
        match v {
            1 => Some(Class::Fighter),
            2 => Some(Class::Cleric),
            3 => Some(Class::Wizard),
            4 => Some(Class::Thief),
            _ => None,
        }
    }

    /// Overworld tile id used to draw this class (fighter = 60 .. thief = 63).
    pub fn tile_id(self) -> u8 {
        59 + self as u8
    }
}

/// A 256-byte player record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRecord {
    pub raw: Vec<u8>,
}

fn rd16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

impl PlayerRecord {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, SAVE_CORE_SIZE)?;
        Ok(PlayerRecord { raw: core.to_vec() })
    }

    pub fn empty() -> Self {
        PlayerRecord { raw: vec![0u8; SAVE_CORE_SIZE] }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.raw.clone()
    }

    pub fn byte(&self, o: usize) -> u8 {
        self.raw.get(o).copied().unwrap_or(0)
    }

    pub fn set_byte(&mut self, o: usize, v: u8) {
        if o < self.raw.len() {
            self.raw[o] = v;
        }
    }

    pub fn u16_at(&self, o: usize) -> u16 {
        if o + 1 < self.raw.len() {
            rd16(&self.raw, o)
        } else {
            0
        }
    }

    pub fn set_u16(&mut self, o: usize, v: u16) {
        if o + 1 < self.raw.len() {
            self.raw[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
    }

    /// The ASCIIZ name at offset 0 (lossy if the bytes are not UTF-8;
    /// the original uses ASCII).
    pub fn name(&self) -> &str {
        let end = self.raw.iter().take(NAME_LEN).position(|&b| b == 0).unwrap_or(NAME_LEN.min(self.raw.len()));
        std::str::from_utf8(&self.raw[..end]).unwrap_or("")
    }

    pub fn set_name(&mut self, name: &str) {
        for b in self.raw.iter_mut().take(NAME_LEN) {
            *b = 0;
        }
        let bytes = name.as_bytes();
        let n = bytes.len().min(NAME_LEN - 1);
        self.raw[..n].copy_from_slice(&bytes[..n]);
    }

    pub fn sex(&self) -> Option<Sex> {
        Sex::from_byte(self.byte(off::SEX))
    }

    pub fn set_sex(&mut self, s: Sex) {
        self.set_byte(off::SEX, s.as_byte());
    }

    pub fn race(&self) -> Option<Race> {
        Race::from_u8(self.byte(off::RACE))
    }

    pub fn set_race(&mut self, r: Race) {
        self.set_byte(off::RACE, r as u8);
    }

    pub fn class(&self) -> Option<Class> {
        Class::from_u8(self.byte(off::CLASS))
    }

    pub fn set_class(&mut self, c: Class) {
        self.set_byte(off::CLASS, c as u8);
    }

    pub fn strength(&self) -> u8 {
        self.byte(off::STR)
    }
    pub fn agility(&self) -> u8 {
        self.byte(off::AGI)
    }
    pub fn stamina(&self) -> u8 {
        self.byte(off::STA)
    }
    pub fn charisma(&self) -> u8 {
        self.byte(off::CHA)
    }
    pub fn wisdom(&self) -> u8 {
        self.byte(off::WIS)
    }
    pub fn intelligence(&self) -> u8 {
        self.byte(off::INT)
    }

    pub fn hits(&self) -> u16 {
        self.u16_at(off::HITS)
    }
    pub fn set_hits(&mut self, v: u16) {
        self.set_u16(off::HITS, v);
    }
    pub fn food(&self) -> u16 {
        self.u16_at(off::FOOD)
    }
    pub fn set_food(&mut self, v: u16) {
        self.set_u16(off::FOOD, v);
    }
    pub fn experience(&self) -> u16 {
        self.u16_at(off::EXP)
    }
    pub fn gold(&self) -> u16 {
        self.u16_at(off::GOLD)
    }
    pub fn set_gold(&mut self, v: u16) {
        self.set_u16(off::GOLD, v);
    }
    pub fn set_experience(&mut self, v: u16) {
        self.set_u16(off::EXP, v);
    }

    pub fn x(&self) -> u8 {
        self.byte(off::POS_X)
    }
    pub fn y(&self) -> u8 {
        self.byte(off::POS_Y)
    }
    pub fn set_pos(&mut self, x: u8, y: u8) {
        self.set_byte(off::POS_X, x);
        self.set_byte(off::POS_Y, y);
    }

    pub fn ready_weapon(&self) -> u8 {
        self.byte(off::READY_WEAPON)
    }
    pub fn ready_armor(&self) -> u8 {
        self.byte(off::READY_ARMOR)
    }
    pub fn ready_spell(&self) -> u8 {
        self.byte(off::READY_SPELL)
    }

    pub fn torches(&self) -> u8 {
        self.byte(off::TORCHES)
    }
    pub fn keys(&self) -> u8 {
        self.byte(off::KEYS)
    }
    pub fn tools(&self) -> u8 {
        self.byte(off::TOOLS)
    }

    pub fn weapon(&self, i: usize) -> u8 {
        if i < WEAPON_COUNT {
            self.byte(off::WEAPONS + i)
        } else {
            0
        }
    }
    pub fn armor(&self, i: usize) -> u8 {
        if i < ARMOR_COUNT {
            self.byte(off::ARMOR + i)
        } else {
            0
        }
    }
    pub fn item(&self, i: usize) -> u8 {
        if i < ITEM_COUNT {
            self.byte(off::ITEMS + i)
        } else {
            0
        }
    }
    pub fn set_weapon(&mut self, i: usize, v: u8) {
        if i < WEAPON_COUNT {
            self.set_byte(off::WEAPONS + i, v);
        }
    }
    pub fn set_armor(&mut self, i: usize, v: u8) {
        if i < ARMOR_COUNT {
            self.set_byte(off::ARMOR + i, v);
        }
    }
    pub fn set_item(&mut self, i: usize, v: u8) {
        if i < ITEM_COUNT {
            self.set_byte(off::ITEMS + i, v);
        }
    }
    pub fn set_ready_weapon(&mut self, v: u8) {
        self.set_byte(off::READY_WEAPON, v);
    }
    pub fn set_ready_armor(&mut self, v: u8) {
        self.set_byte(off::READY_ARMOR, v);
    }
    pub fn set_ready_spell(&mut self, v: u8) {
        self.set_byte(off::READY_SPELL, v);
    }
    pub fn set_torches(&mut self, v: u8) {
        self.set_byte(off::TORCHES, v);
    }
    pub fn set_keys(&mut self, v: u8) {
        self.set_byte(off::KEYS, v);
    }
    pub fn set_tools(&mut self, v: u8) {
        self.set_byte(off::TOOLS, v);
    }

    /// Count of spell `i` (0 = Light .. 8 = Kill).
    pub fn spell(&self, i: usize) -> u8 {
        if i < SPELL_COUNT {
            self.byte(off::SPELLS + i)
        } else {
            0
        }
    }
    pub fn set_spell(&mut self, i: usize, v: u8) {
        if i < SPELL_COUNT {
            self.set_byte(off::SPELLS + i, v);
        }
    }

    pub fn world_x(&self) -> u8 {
        self.byte(off::WORLD_X)
    }
    pub fn world_y(&self) -> u8 {
        self.byte(off::WORLD_Y)
    }
    pub fn set_world_pos(&mut self, x: u8, y: u8) {
        self.set_byte(off::WORLD_X, x);
        self.set_byte(off::WORLD_Y, y);
    }

    /// Tile used to draw the party on an overworld map.
    pub fn actor_tile(&self) -> u8 {
        self.class().map(|c| c.tile_id()).unwrap_or(60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PlayerRecord {
        let mut p = PlayerRecord::empty();
        p.set_name("Test");
        p.set_sex(Sex::Female);
        p.set_race(Race::Elf);
        p.set_class(Class::Fighter);
        p.set_byte(off::STR, 20);
        p.set_byte(off::AGI, 21);
        p.set_byte(off::STA, 22);
        p.set_byte(off::CHA, 15);
        p.set_byte(off::WIS, 12);
        p.set_byte(off::INT, 18);
        p.set_hits(400);
        p.set_food(398);
        p.set_u16(off::EXP, 0);
        p.set_gold(400);
        p.set_pos(10, 20);
        p.set_byte(off::READY_WEAPON, 5);
        p.set_byte(off::READY_ARMOR, 3);
        p.set_byte(off::WEAPONS + 4, 1); // sword
        p.set_byte(off::ARMOR + 2, 1); // chain
        p.set_byte(off::ITEMS, 2); // rings
        p.set_spell(0, 5); // Light
        p.set_world_pos(12, 13);
        p
    }

    #[test]
    fn reads_asciiz_name() {
        let mut data = vec![0u8; SAVE_CORE_SIZE];
        data[..4].copy_from_slice(b"Test");
        let p = PlayerRecord::parse(&data).unwrap();
        assert_eq!(p.name(), "Test");
        assert_eq!(p.to_bytes(), data);
    }

    #[test]
    fn empty_name_and_trailer() {
        let data = vec![0u8; SAVE_CORE_SIZE];
        assert_eq!(PlayerRecord::parse(&data).unwrap().name(), "");
        let mut tail = data.clone();
        tail.push(0x1A);
        tail.extend_from_slice(&[0u8; 127]);
        assert_eq!(PlayerRecord::parse(&tail).unwrap().raw.len(), 256);
        assert!(PlayerRecord::parse(&[0u8; 10]).is_err());
    }

    #[test]
    fn round_trips_documented_fields() {
        let p = sample();
        assert_eq!(p.name(), "Test");
        assert_eq!(p.sex(), Some(Sex::Female));
        assert_eq!(p.race(), Some(Race::Elf));
        assert_eq!(p.class(), Some(Class::Fighter));
        assert_eq!(p.strength(), 20);
        assert_eq!(p.agility(), 21);
        assert_eq!(p.stamina(), 22);
        assert_eq!((p.hits(), p.food(), p.gold()), (400, 398, 400));
        assert_eq!((p.x(), p.y()), (10, 20));
        assert_eq!(p.ready_weapon(), 5);
        assert_eq!(p.weapon(4), 1);
        assert_eq!(p.armor(2), 1);
        assert_eq!(p.item(0), 2);
        assert_eq!(p.spell(0), 5);
        assert_eq!((p.world_x(), p.world_y()), (12, 13));
        assert_eq!(p.actor_tile(), 60);
        assert_eq!(p.class().unwrap().tile_id(), 60);
        assert_eq!(Class::Wizard.tile_id(), 62);
        let raw = p.to_bytes();
        let q = PlayerRecord::parse(&raw).unwrap();
        assert_eq!(q, p);
    }

    #[test]
    fn unknown_sex_race_class_are_none() {
        let p = PlayerRecord::empty();
        assert_eq!(p.sex(), None);
        assert_eq!(p.race(), None);
        assert_eq!(p.class(), None);
    }
}
