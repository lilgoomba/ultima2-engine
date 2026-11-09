//! Player save (`PLAYER`, and `PLAYER.U2/PLAYER`). See docs/SPEC.md §8.
//!
//! The logical record is 256 bytes. On disk it may be followed by a
//! 128-byte DOS trailer (`PLAYER` in the game folder is often 384 bytes;
//! the in-progress copy under `PLAYER.U2/` is 256). Fields below were
//! established from public hex-cheat notes and checked against an owned
//! save; the raw record is preserved so unknown bytes round-trip.

use crate::error::{AssetError, Result};
use crate::map::{MapGroup, MapId};
use crate::rules::TransportKind;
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
    pub const RACE: usize = 0x12; // zero-based
    pub const CLASS: usize = 0x11; // zero-based
    /// Ready weapon index (0 = hands, 1..=9 = dagger..quicksword).
    pub const READY_WEAPON: usize = 0x2B;
    pub const SPAWN_COUNTER: usize = 0x2A; // binary, DS:0x60
    pub const MAP_TENS: usize = 0x13;
    pub const MAP_ONES: usize = 0x14;
    pub const STR: usize = 0x15;
    pub const AGI: usize = 0x16;
    pub const STA: usize = 0x17;
    pub const CHA: usize = 0x18;
    pub const WIS: usize = 0x19;
    pub const INT: usize = 0x1A;
    pub const HITS: usize = 0x1B; // two packed-BCD bytes, high digits first
    pub const FOOD: usize = 0x1D; // two packed-BCD bytes, high digits first
    pub const FOOD_FRACTION: usize = 0x1F; // packed-BCD hundredths
    pub const EXP: usize = 0x20; // two packed-BCD bytes, high digits first
    pub const GOLD: usize = 0x22; // two packed-BCD bytes, high digits first
    pub const POS_X: usize = 0x24;
    pub const POS_Y: usize = 0x25;
    /// Ready armour index (0 = skin, 1..=6 = cloth..power).
    pub const READY_ARMOR: usize = 0x2C;
    /// Ready spell index (0 = none, 1..=9 = light..kill).
    pub const READY_SPELL: usize = 0x2D;
    pub const TORCHES: usize = 0x2E;
    pub const KEYS: usize = 0x2F;
    pub const TOOLS: usize = 0x30;
    /// Rocket departure/landing bookkeeping (DS:69..6B minus 36), SPEC §21.
    /// Written by launch/landing; the Upgrade's readers of it are bypassed.
    pub const ROCKET_FLAG: usize = 0x33;
    pub const ROCKET_X: usize = 0x34;
    pub const ROCKET_Y: usize = 0x35;
    /// Binary Earth/planet state and time-door phase (DS:6D..70 minus 36).
    pub const RING_QUEST: usize = 0x36; // earned by the planet9 castle conversation
    pub const PLANET_STATE: usize = 0x37;
    pub const DOOR_INDEX: usize = 0x38; // doubled: 0, 2, 4, 6
    pub const DOOR_COUNTDOWN: usize = 0x39; // binary, decrement wraps
    pub const DOOR_TERRAIN: usize = 0x3A;
    pub const WEAPONS: usize = 0x41; // 9 bytes: dagger..quicksword
    pub const ARMOR: usize = 0x61; // 6 bytes: cloth..power
    /// Upgrade: current craft (tile id times 2; 0 means on foot).
    pub const TRANSPORT: usize = 0xFE;
    /// Upgrade: 0 = X (Earth), 1 = G (galactic).
    pub const MAP_GROUP: usize = 0xFF;
    pub const ITEMS: usize = 0xA0; // 16 bytes: ring..tri-lithium
    /// Spell counts for Light..Kill. DS:0xB7 minus PLAYER buffer DS:0x36.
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
    Human = 0,
    Elf = 1,
    Dwarf = 2,
    Hobbit = 3,
}

impl Race {
    pub fn from_u8(v: u8) -> Option<Race> {
        match v {
            0 => Some(Race::Human),
            1 => Some(Race::Elf),
            2 => Some(Race::Dwarf),
            3 => Some(Race::Hobbit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Fighter = 0,
    Cleric = 1,
    Wizard = 2,
    Thief = 3,
}

impl Class {
    pub fn from_u8(v: u8) -> Option<Class> {
        match v {
            0 => Some(Class::Fighter),
            1 => Some(Class::Cleric),
            2 => Some(Class::Wizard),
            3 => Some(Class::Thief),
            _ => None,
        }
    }

    /// Overworld tile id used to draw this class (fighter = 60 .. thief = 63).
    pub fn tile_id(self) -> u8 {
        60 + self as u8
    }
}

/// A 256-byte player record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRecord {
    pub raw: Vec<u8>,
}

fn decode_bcd(v: u8) -> u8 {
    (v >> 4) * 10 + (v & 15)
}

fn encode_bcd(v: u8) -> u8 {
    let v = v.min(99);
    ((v / 10) << 4) | (v % 10)
}

fn valid_bcd(v: u8) -> bool {
    v >> 4 < 10 && v & 15 < 10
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

    fn number(&self, o: usize) -> u16 {
        decode_bcd(self.byte(o)) as u16 * 100 + decode_bcd(self.byte(o + 1)) as u16
    }

    fn set_number(&mut self, o: usize, v: u16) {
        // Preserve the pre-existing saturation policy, now within the format's
        // four decimal digits. Original overflow varies by command; see SPEC.
        let v = v.min(9999);
        self.set_byte(o, encode_bcd((v / 100) as u8));
        self.set_byte(o + 1, encode_bcd((v % 100) as u8));
    }

    /// Check interpretation before playing or saving. Parsing alone preserves
    /// all bytes, even a damaged or hex-edited record, for read-only inspection.
    pub fn validate_for_play(&self) -> Result<()> {
        self.map_id().ok_or_else(|| AssetError::Invalid("PLAYER map location is invalid; refusing to guess a map".into()))?;
        self.transport().ok_or_else(|| AssetError::Invalid("PLAYER transport is not recognized".into()))?;
        if self.x() >= 64 || self.y() >= 64 {
            return Err(AssetError::Invalid("PLAYER position is outside the 64x64 map".into()));
        }
        for o in [off::HITS, off::FOOD, off::EXP, off::GOLD] {
            if !valid_bcd(self.byte(o)) || !valid_bcd(self.byte(o + 1)) {
                return Err(AssetError::Invalid(format!("PLAYER number at {o:#04x} is not packed decimal (older engine saves used an incompatible binary encoding)")));
            }
        }
        let ranges = [(off::FOOD_FRACTION, 1), (off::TORCHES, 3), (off::WEAPONS, WEAPON_COUNT), (off::ARMOR, ARMOR_COUNT), (off::SPELLS, SPELL_COUNT), (off::ITEMS, ITEM_COUNT)];
        for (start, count) in ranges {
            for o in start..start + count {
                if !valid_bcd(self.byte(o)) {
                    return Err(AssetError::Invalid(format!("PLAYER count at {o:#04x} is not packed decimal")));
                }
            }
        }
        Ok(())
    }

    /// Serialized map number and Upgrade disk group, without fallback guesses.
    pub fn map_id(&self) -> Option<MapId> {
        let tens = self.byte(off::MAP_TENS);
        let ones = self.byte(off::MAP_ONES);
        if tens > 9 || ones > 5 {
            return None;
        }
        let group = match self.byte(off::MAP_GROUP) {
            0 => MapGroup::X,
            1 => MapGroup::G,
            _ => return None,
        };
        Some(MapId { group, number: tens * 10 + ones })
    }

    pub fn set_map_id(&mut self, id: MapId) -> Result<()> {
        if id.number > 99 || id.kind().is_none() {
            return Err(AssetError::Invalid(format!("not a supported map id: {id}")));
        }
        self.set_byte(off::MAP_TENS, id.tens());
        self.set_byte(off::MAP_ONES, id.ones());
        self.set_byte(off::MAP_GROUP, if id.group == MapGroup::X { 0 } else { 1 });
        Ok(())
    }

    pub fn transport(&self) -> Option<TransportKind> {
        match self.byte(off::TRANSPORT) {
            0 => Some(TransportKind::Foot),
            0x22 => Some(TransportKind::Horse),
            0x24 => Some(TransportKind::Ship),
            0x26 => Some(TransportKind::Plane),
            0x28 => Some(TransportKind::Rocket),
            _ => None,
        }
    }

    pub fn set_transport(&mut self, kind: TransportKind) {
        self.set_byte(off::TRANSPORT, kind.tile_id().map_or(0, |t| t * 2));
    }

    /// Food in hundredths, including the third byte in the original record.
    pub fn food_hundredths(&self) -> u32 {
        self.food() as u32 * 100 + decode_bcd(self.byte(off::FOOD_FRACTION)) as u32
    }

    pub fn set_food_hundredths(&mut self, food: u32) {
        let food = food.min(999_999);
        self.set_food((food / 100) as u16);
        self.set_byte(off::FOOD_FRACTION, encode_bcd((food % 100) as u8));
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
        self.number(off::HITS)
    }
    pub fn set_hits(&mut self, v: u16) {
        self.set_number(off::HITS, v);
    }
    pub fn food(&self) -> u16 {
        self.number(off::FOOD)
    }
    pub fn set_food(&mut self, v: u16) {
        self.set_number(off::FOOD, v);
    }
    pub fn experience(&self) -> u16 {
        self.number(off::EXP)
    }
    pub fn gold(&self) -> u16 {
        self.number(off::GOLD)
    }
    pub fn set_gold(&mut self, v: u16) {
        self.set_number(off::GOLD, v);
    }
    pub fn set_experience(&mut self, v: u16) {
        self.set_number(off::EXP, v);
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
        decode_bcd(self.byte(off::TORCHES))
    }
    pub fn keys(&self) -> u8 {
        decode_bcd(self.byte(off::KEYS))
    }
    pub fn tools(&self) -> u8 {
        decode_bcd(self.byte(off::TOOLS))
    }

    pub fn weapon(&self, i: usize) -> u8 {
        if i < WEAPON_COUNT {
            decode_bcd(self.byte(off::WEAPONS + i))
        } else {
            0
        }
    }
    pub fn armor(&self, i: usize) -> u8 {
        if i < ARMOR_COUNT {
            decode_bcd(self.byte(off::ARMOR + i))
        } else {
            0
        }
    }
    pub fn item(&self, i: usize) -> u8 {
        if i < ITEM_COUNT {
            decode_bcd(self.byte(off::ITEMS + i))
        } else {
            0
        }
    }
    pub fn set_weapon(&mut self, i: usize, v: u8) {
        if i < WEAPON_COUNT {
            self.set_byte(off::WEAPONS + i, encode_bcd(v));
        }
    }
    pub fn set_armor(&mut self, i: usize, v: u8) {
        if i < ARMOR_COUNT {
            self.set_byte(off::ARMOR + i, encode_bcd(v));
        }
    }
    pub fn set_item(&mut self, i: usize, v: u8) {
        if i < ITEM_COUNT {
            self.set_byte(off::ITEMS + i, encode_bcd(v));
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
        self.set_byte(off::TORCHES, encode_bcd(v));
    }
    pub fn set_keys(&mut self, v: u8) {
        self.set_byte(off::KEYS, encode_bcd(v));
    }
    pub fn set_tools(&mut self, v: u8) {
        self.set_byte(off::TOOLS, encode_bcd(v));
    }

    /// Count of spell `i` (0 = Light .. 8 = Kill).
    pub fn spell(&self, i: usize) -> u8 {
        if i < SPELL_COUNT {
            decode_bcd(self.byte(off::SPELLS + i))
        } else {
            0
        }
    }
    pub fn set_spell(&mut self, i: usize, v: u8) {
        if i < SPELL_COUNT {
            self.set_byte(off::SPELLS + i, encode_bcd(v));
        }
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
        p.set_experience(0);
        p.set_gold(400);
        p.set_pos(10, 20);
        p.set_byte(off::READY_WEAPON, 5);
        p.set_byte(off::READY_ARMOR, 3);
        p.set_byte(off::WEAPONS + 4, 1); // sword
        p.set_byte(off::ARMOR + 2, 1); // chain
        p.set_byte(off::ITEMS, 2); // rings
        p.set_spell(0, 5); // Light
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
        assert_eq!(p.actor_tile(), 60);
        assert_eq!(p.class().unwrap().tile_id(), 60);
        assert_eq!(Class::Wizard.tile_id(), 62);
        let raw = p.to_bytes();
        let q = PlayerRecord::parse(&raw).unwrap();
        assert_eq!(q, p);
    }

    #[test]
    fn unknown_sex_race_class_are_none() {
        let mut p = PlayerRecord::empty();
        p.set_byte(off::RACE, 255);
        p.set_byte(off::CLASS, 255);
        assert_eq!(p.sex(), None);
        assert_eq!(p.race(), None);
        assert_eq!(p.class(), None);
    }
    #[test]
    fn packed_decimal_is_high_byte_first_not_binary() {
        let mut p = PlayerRecord::empty();
        // Synthetic digits chosen to differ in both byte order and encoding.
        for (offset, value, expected) in [(off::HITS, 1234, [0x12, 0x34]), (off::FOOD, 400, [0x04, 0x00]), (off::EXP, 9876, [0x98, 0x76]), (off::GOLD, 14, [0x00, 0x14])] {
            p.set_number(offset, value);
            assert_eq!(&p.raw[offset..offset + 2], &expected);
            assert_eq!(p.number(offset), value);
        }
        p.set_gold(u16::MAX);
        assert_eq!(&p.raw[off::GOLD..off::GOLD + 2], &[0x99, 0x99]);
    }

    #[test]
    fn all_packed_decimal_values_round_trip() {
        let mut p = PlayerRecord::empty();
        for n in 0..=9999 {
            p.set_hits(n);
            assert_eq!(p.hits(), n);
            assert!(valid_bcd(p.byte(off::HITS)) && valid_bcd(p.byte(off::HITS + 1)));
        }
        for n in 0..=99 {
            p.set_weapon(0, n);
            p.set_armor(0, n);
            p.set_spell(0, n);
            p.set_item(0, n);
            p.set_keys(n);
            p.set_torches(n);
            p.set_tools(n);
            assert_eq!((p.weapon(0), p.armor(0), p.spell(0), p.item(0), p.keys(), p.torches(), p.tools()), (n, n, n, n, n, n, n));
        }
    }

    #[test]
    fn map_weapon_transport_and_unknown_bytes_are_independent() {
        let mut p = PlayerRecord::empty();
        p.raw[0x5A..0x5C].copy_from_slice(&[0xAA, 0xBB]); // not return coordinates in the file
        p.set_map_id(MapId { group: MapGroup::G, number: 70 }).unwrap();
        p.set_ready_weapon(9);
        p.set_pos(63, 0);
        p.set_transport(TransportKind::Ship);
        assert_eq!((p.raw[0x13], p.raw[0x14], p.raw[0x2B], p.raw[0xFE], p.raw[0xFF]), (7, 0, 9, 0x24, 1));
        let loaded = PlayerRecord::parse(&p.to_bytes()).unwrap();
        assert_eq!(loaded.map_id(), Some(MapId { group: MapGroup::G, number: 70 }));
        assert_eq!(loaded.ready_weapon(), 9);
        assert_eq!(loaded.transport(), Some(TransportKind::Ship));
        assert_eq!(&loaded.raw[0x5A..0x5C], &[0xAA, 0xBB]);
        assert!(loaded.validate_for_play().is_ok());
        for kind in [TransportKind::Foot, TransportKind::Horse, TransportKind::Ship, TransportKind::Plane, TransportKind::Rocket] {
            p.set_transport(kind);
            assert_eq!(p.transport(), Some(kind));
        }
    }

    #[test]
    fn fractional_food_and_invalid_records() {
        let mut p = PlayerRecord::empty();
        p.set_food_hundredths(123456);
        assert_eq!(&p.raw[off::FOOD..=off::FOOD_FRACTION], &[0x12, 0x34, 0x56]);
        assert_eq!(p.food_hundredths(), 123456);
        assert!(p.validate_for_play().is_ok());
        p.raw[off::HITS] = 0xAF;
        let p = PlayerRecord::parse(&p.to_bytes()).unwrap(); // raw inspection is lossless
        assert!(p.validate_for_play().is_err());
        let mut p = PlayerRecord::empty();
        p.raw[off::MAP_GROUP] = 2;
        assert_eq!(p.map_id(), None);
        assert!(p.validate_for_play().is_err());
        p.raw[off::MAP_GROUP] = 0;
        p.raw[off::MAP_ONES] = 9;
        assert_eq!(p.map_id(), None);
    }
    #[test]
    fn creation_and_actor_layout_is_class_then_race_zero_based_not_swapped() {
        let mut p = PlayerRecord::empty();
        for (raw, class) in [(0, Class::Fighter), (1, Class::Cleric), (2, Class::Wizard), (3, Class::Thief)] {
            p.set_byte(0x11, raw);
            p.set_byte(0x12, 0);
            assert_eq!(p.class(), Some(class));
            assert_eq!(p.race(), Some(Race::Human));
            assert_eq!(p.actor_tile(), 60 + raw);
        }
        p.set_race(Race::Hobbit);
        p.set_class(Class::Wizard);
        assert_eq!((p.byte(0x11), p.byte(0x12)), (2, 3));
    }
}
