//! Read-only access to strings and tables in the user's `ULTIMAII.EXE`.
//!
//! The engine never embeds the original's messages or name lists: everything
//! below is a file offset, restated from a reference study of the executable
//! (see docs/SPEC.md §11). Strings are read at run time from the user's own
//! copy.

use crate::error::{AssetError, Result};

/// Size of the Upgrade / CD-ROM `ULTIMAII.EXE` used for verification.
pub const ULTIMAII_EXE_SIZE: usize = 37344;

/// File offsets of NUL-terminated string lists and labels.
pub mod str_off {
    /// `Hands`, `Dagger`, … `Quick Sword` (10 names, index 0 = hands).
    pub const WEAPONS: usize = 0x4F53;
    pub const WEAPON_COUNT: usize = 10;
    /// `Skin`, `Cloth`, … `Power` (7 names, index 0 = skin).
    pub const ARMOR: usize = 0x4F9E;
    pub const ARMOR_COUNT: usize = 7;
    /// `None`, `Light`, … `Kill` (10 names, index 0 = none).
    pub const SPELLS: usize = 0x4FCB;
    pub const SPELL_COUNT: usize = 10;
    /// `Ring` … `Tri-lithium` (16 names).
    pub const ITEMS: usize = 0x501D;
    pub const ITEM_COUNT: usize = 16;
    /// `Human`, `Elf`, `Dwarf`, `Hobbit`.
    pub const RACES: usize = 0x50D1;
    /// `Fighter`, `Cleric`, `Wizard`, `Thief`.
    pub const CLASSES: usize = 0x50E8;
    /// `Male`, then `Female`.
    pub const MALE: usize = 0x5269;
    pub const FEMALE: usize = 0x5272;
    /// Era labels, indexed by map tens digit (0..=4).
    pub const ERA_9000000_BC: usize = 0x377D; // tens 0, Pangea
    pub const ERA_LEGENDS: usize = 0x3768; // tens 4
    pub const ERA_1423_BC: usize = 0x3798; // tens 1
    pub const ERA_1990_AD: usize = 0x37AE; // tens 2
    pub const ERA_2112_AD: usize = 0x3752; // tens 3
    /// Settlement / feature names used when entering a place.
    pub const VILLAGE: usize = 0x3612; // "-Village"
    pub const TOWN: usize = 0x364A; // "-Town"
    pub const TOWER: usize = 0x367F; // "-Tower"
    pub const CASTLE: usize = 0x36B8; // "-Castle"
    pub const DUNGEON: usize = 0x36EF; // "-Dungeon"
    pub const SIGN_READS: usize = 0x3728; // "-The sign reads:"
    pub const INVALID_MOVE: usize = 0x0C04; // "--Invalid move!"
    /// Shop menu headings (the lists themselves follow in the file).
    pub const ARMOUR_SHOPPE: usize = 0x1F20;
    pub const WEAPONS_SHOPPE: usize = 0x2052;
    pub const FOOD_COSTS: usize = 0x199B;
    pub const PUB_WELCOME: usize = 0x17E7;
}

/// File offsets of the five era labels, in tens-digit order 0..=4.
pub const ERA_OFFSETS: [usize; 5] = [str_off::ERA_9000000_BC, str_off::ERA_1423_BC, str_off::ERA_1990_AD, str_off::ERA_2112_AD, str_off::ERA_LEGENDS];

#[derive(Debug, Clone)]
pub struct Exe {
    data: Vec<u8>,
}

impl Exe {
    pub fn new(data: Vec<u8>) -> Result<Self> {
        if data.len() != ULTIMAII_EXE_SIZE {
            return Err(AssetError::BadSize { what: "ULTIMAII.EXE".into(), expected: ULTIMAII_EXE_SIZE.to_string(), got: data.len() });
        }
        Ok(Exe { data })
    }

    /// Like `new` but without the size check (for synthetic test images).
    pub fn unchecked(data: Vec<u8>) -> Self {
        Exe { data }
    }

    /// Verified instruction operands, never an embedded original price table.
    pub fn shop_rules(&self) -> Result<crate::shops::ShopRules> {
        let read = |i: usize| self.data.get(i).copied().ok_or_else(|| AssetError::Invalid("truncated EXE shop parameters".into()));
        let seed = read(0x22BB)?;
        let rank_offset = read(0x22AE)?;
        let food_rank = read(0x19B3)?;
        let horse_rank = read(0x21AE)?;
        if seed == 0 || seed >> 4 > 9 || seed & 15 > 9 || !(8..=16).contains(&rank_offset) || !(1..=9).contains(&food_rank) || !(1..=9).contains(&horse_rank) {
            return Err(AssetError::Invalid("invalid EXE shop parameters".into()));
        }
        Ok(crate::shops::ShopRules { seed: (seed >> 4) as u16 * 10 + (seed & 15) as u16, rank_offset, food_rank, horse_rank })
    }

    /// Service price operands from SPEC §18; not an embedded original table.
    pub fn service_rules(&self, hotel_select: bool) -> Result<crate::services::ServiceRules> {
        let read = |i: usize| {
            let raw = *self.data.get(i).ok_or_else(|| AssetError::Invalid("truncated EXE service parameters".into()))?;
            if raw >> 4 > 9 || raw & 15 > 9 {
                return Err(AssetError::Invalid("invalid EXE service BCD price".into()));
            }
            Ok((raw >> 4) as u16 * 10 + (raw & 15) as u16)
        };
        Ok(crate::services::ServiceRules { drink_cost: read(0x181E)?, tribute_cost: read(0x4482)?, hotel_select })
    }

    /// Spawn constants are read from the verified Upgrade instruction operands,
    /// not embedded as a copied creature table. No damage table is needed.
    pub fn overhead_combat(&self) -> Result<crate::battle::OverheadRules> {
        let offsets = [
            (0xF49, 0xF50, 0xF5C),
            (0xF69, 0xF70, 0xF7C),
            (0xF89, 0xF90, 0xF9C),
            (0xFA9, 0xFB0, 0xFBC),
            (0xFD9, 0xFDF, 0xFEB),
            (0xFF8, 0xFFE, 0x100A),
            (0x1017, 0x101D, 0x1029),
            (0x1036, 0x103C, 0x1048),
            (0x1055, 0x105C, 0x1068),
        ];
        let mut spawns = [crate::battle::SpawnRule { terrain: 0, cell: 0, hits: 0 }; 9];
        for (rule, (terrain, cell, hits)) in spawns.iter_mut().zip(offsets) {
            let read = |i: usize| self.data.get(i).copied().ok_or_else(|| AssetError::Invalid("truncated EXE spawn parameters".into()));
            *rule = crate::battle::SpawnRule { terrain: read(terrain)?, cell: read(cell)?, hits: read(hits)? };
            if rule.terrain >= 20 || rule.cell == 0 || rule.cell % 4 != 0 || rule.hits == 0 {
                return Err(AssetError::Invalid("invalid EXE spawn parameters".into()));
            }
        }
        Ok(crate::battle::OverheadRules { spawns })
    }

    /// Known Upgrade layout only; never scan for plausible coordinates.
    pub fn time_doors(&self) -> Result<crate::time_doors::TimeDoorTable> {
        let start = crate::time_doors::TABLE_OFFSET;
        let bytes = self.data.get(start..start + crate::time_doors::TABLE_LEN).ok_or_else(|| AssetError::Invalid("ULTIMAII.EXE time-door table is truncated".into()))?;
        crate::time_doors::TimeDoorTable::parse(bytes)
    }

    /// Rocket/space coordinate, drift and seed operands, SPEC §21.
    pub fn space_rules(&self) -> Result<crate::rocket::SpaceRules> {
        crate::rocket::SpaceRules::from_exe_bytes(&self.data)
    }

    /// An inline message (CR bytes become spaces, trailing space trimmed).
    pub fn inline_message(&self, off: u16) -> String {
        let off = off as usize;
        let end = self.data[off.min(self.data.len())..].iter().position(|&b| b == 0).map_or(self.data.len(), |n| off + n);
        self.data[off.min(end)..end].iter().map(|&b| if b & 0x7F == 0x0D { ' ' } else { (b & 0x7F) as char }).collect::<String>().trim().to_string()
    }

    /// Raw bytes of the NUL-terminated string at a file offset.
    /// The whole owned executable image, for tables read in place.
    pub fn raw(&self) -> &[u8] {
        &self.data
    }

    pub fn bytes_at(&self, off: usize) -> Vec<u8> {
        self.data.get(off..).map(|d| d.iter().take_while(|&&b| b != 0).copied().collect()).unwrap_or_default()
    }

    /// NUL-terminated string at a file offset. CR and other non-printables
    /// become spaces (window titles, one-line summaries).
    pub fn s(&self, off: usize) -> String {
        self.s_mapped(off, false)
    }

    /// The same string, keeping CR (0x0D / 0x8D) as `\r` so the play
    /// window can start a new line, as the original's 0x51DF does.
    pub fn s_lines(&self, off: usize) -> String {
        self.s_mapped(off, true)
    }

    fn s_mapped(&self, off: usize, keep_cr: bool) -> String {
        if off >= self.data.len() {
            return String::new();
        }
        let end = self.data[off..].iter().position(|&b| b == 0).map_or(self.data.len(), |p| off + p);
        self.data[off..end]
            .iter()
            .map(|&b| {
                if keep_cr && b & 0x7F == 0x0D {
                    '\r'
                } else if (32..127).contains(&b) {
                    b as char
                } else {
                    ' '
                }
            })
            .collect()
    }

    /// `index`th NUL-terminated string in a sequential list starting at `off`.
    pub fn nth(&self, off: usize, index: usize) -> String {
        let mut o = off;
        for _ in 0..index {
            if o >= self.data.len() {
                return String::new();
            }
            o += self.data[o..].iter().position(|&b| b == 0).map_or(0, |p| p + 1);
        }
        self.s(o)
    }

    pub fn weapon_name(&self, i: usize) -> String {
        if i < str_off::WEAPON_COUNT {
            self.nth(str_off::WEAPONS, i)
        } else {
            String::new()
        }
    }

    pub fn armor_name(&self, i: usize) -> String {
        if i < str_off::ARMOR_COUNT {
            self.nth(str_off::ARMOR, i)
        } else {
            String::new()
        }
    }

    pub fn spell_name(&self, i: usize) -> String {
        if i < str_off::SPELL_COUNT {
            self.nth(str_off::SPELLS, i)
        } else {
            String::new()
        }
    }

    pub fn item_name(&self, i: usize) -> String {
        if i < str_off::ITEM_COUNT {
            self.nth(str_off::ITEMS, i)
        } else {
            String::new()
        }
    }

    pub fn race_name(&self, i: usize) -> String {
        if (1..=4).contains(&i) {
            self.nth(str_off::RACES, i - 1)
        } else {
            String::new()
        }
    }

    pub fn class_name(&self, i: usize) -> String {
        if (1..=4).contains(&i) {
            self.nth(str_off::CLASSES, i - 1)
        } else {
            String::new()
        }
    }

    /// Era banner for map tens digit 0..=4, read from the executable.
    pub fn era_label(&self, tens: u8) -> String {
        ERA_OFFSETS.get(tens as usize).map(|&o| self.s(o)).unwrap_or_default()
    }

    pub fn invalid_move(&self) -> String {
        self.s(str_off::INVALID_MOVE)
    }

    /// Planet name for index 0..=9 (Earth, Mercury, …, Planet X), read from
    /// the executable. The original strings end at CR (0x8D) and a period.
    pub fn planet_name(&self, index: u8) -> String {
        const OFFS: [usize; 10] = [0x72F8, 0x7306, 0x7316, 0x7324, 0x7331, 0x7341, 0x7350, 0x735F, 0x736F, 0x737D];
        let Some(&off) = OFFS.get(index as usize) else {
            return String::new();
        };
        if off >= self.data.len() {
            return String::new();
        }
        let s: String = self.data[off..].iter().copied().take_while(|&b| (32..127).contains(&b)).map(|b| b as char).collect();
        let s = s.trim_end_matches('.').trim();
        if s.eq_ignore_ascii_case("X") {
            "Planet X".into()
        } else {
            s.to_string()
        }
    }

    /// Era banner without the "Anos: " prefix, for a plain-words location.
    pub fn era_name(&self, tens: u8) -> String {
        self.era_label(tens).trim().strip_prefix("Anos:").unwrap_or("").trim().to_string()
    }
}

/// Build a tiny synthetic EXE image with the documented strings planted at
/// their real offsets, for unit tests that must not ship original bytes.
pub fn synthetic_exe() -> Exe {
    let mut data = vec![0u8; ULTIMAII_EXE_SIZE];
    let put = |data: &mut [u8], off: usize, s: &str| {
        data[off..off + s.len()].copy_from_slice(s.as_bytes());
        data[off + s.len()] = 0;
    };
    // Sequential lists. Offsets must stay in increasing order without overlap.
    let mut cur = str_off::WEAPONS;
    for name in ["Hands", "Dagger", "Mace", "Axe", "Bow", "Sword", "Great Sword", "Light Sword", "Phaser", "Quick Sword"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    cur = str_off::ARMOR;
    for name in ["Skin", "Cloth", "Leather", "Chain", "Plate", "Reflect", "Power"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    cur = str_off::SPELLS;
    for name in ["None", "Light", "Down Ladder", "Up Ladder", "PassWall", "Surface", "Prayer", "Magic Missile", "Blink", "Kill"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    cur = str_off::ITEMS;
    for name in ["Ring", "Wand", "Staff", "Boots", "Cloak", "Helm", "Gem", "Ankh", "Red Gem", "Skull Key", "Green Gem", "Brass Button", "Blue Tassle", "Strange Coin", "Green Idol", "Tri-lithium"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    cur = str_off::RACES;
    for name in ["Human", "Elf", "Dwarf", "Hobbit"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    cur = str_off::CLASSES;
    for name in ["Fighter", "Cleric", "Wizard", "Thief"] {
        put(&mut data, cur, name);
        cur += name.len() + 1;
    }
    put(&mut data, str_off::MALE, "Male");
    put(&mut data, str_off::FEMALE, "Female");
    put(&mut data, str_off::ERA_2112_AD, "Anos: 2112 A.D.");
    put(&mut data, str_off::ERA_LEGENDS, "Anos: Legends!");
    put(&mut data, str_off::ERA_9000000_BC, "Anos: 9,000,000 B.C.");
    put(&mut data, str_off::ERA_1423_BC, "Anos: 1423 B.C.");
    put(&mut data, str_off::ERA_1990_AD, "Anos: 1990 A.D.");
    put(&mut data, str_off::VILLAGE, "-Village");
    put(&mut data, str_off::TOWN, "-Town");
    put(&mut data, str_off::TOWER, "-Tower");
    put(&mut data, str_off::CASTLE, "-Castle");
    put(&mut data, str_off::DUNGEON, "-Dungeon");
    put(&mut data, str_off::INVALID_MOVE, "--Invalid move!");
    // Planet names (file offsets; the original terminates them with 0x8D).
    for (off, s) in [
        (0x72F8, "Earth."),
        (0x7306, "Mercury."),
        (0x7316, "Venus."),
        (0x7324, "Mars."),
        (0x7331, "Jupiter."),
        (0x7341, "Saturn."),
        (0x7350, "Uranus."),
        (0x735F, "Neptune."),
        (0x736F, "Pluto."),
        (0x737D, "X."),
    ] {
        put(&mut data, off, s);
        data[off + s.len()] = 0x8D;
    }
    Exe::unchecked(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_names_match_spec_order() {
        let e = synthetic_exe();
        assert_eq!(e.weapon_name(0), "Hands");
        assert_eq!(e.weapon_name(1), "Dagger");
        assert_eq!(e.weapon_name(9), "Quick Sword");
        assert_eq!(e.armor_name(0), "Skin");
        assert_eq!(e.armor_name(6), "Power");
        assert_eq!(e.spell_name(1), "Light");
        assert_eq!(e.item_name(15), "Tri-lithium");
        assert_eq!(e.race_name(1), "Human");
        assert_eq!(e.race_name(2), "Elf");
        assert_eq!(e.class_name(1), "Fighter");
        assert_eq!(e.era_label(0), "Anos: 9,000,000 B.C.");
        assert_eq!(e.era_label(2), "Anos: 1990 A.D.");
        assert_eq!(e.era_label(4), "Anos: Legends!");
        assert!(e.invalid_move().contains("Invalid"));
        assert_eq!(e.planet_name(0), "Earth");
        assert_eq!(e.planet_name(1), "Mercury");
        assert_eq!(e.planet_name(9), "Planet X");
        assert_eq!(e.era_name(2), "1990 A.D.");
    }

    #[test]
    fn rejects_wrong_size() {
        assert!(Exe::new(vec![0; 10]).is_err());
    }
}
