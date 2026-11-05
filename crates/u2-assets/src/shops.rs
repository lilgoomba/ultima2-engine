//! Shop identification and prices. See docs/SPEC.md §14.
//!
//! Prices follow a Fibonacci scale published by the community and consistent
//! with the executable printing a computed number (no stored 20,32,52 table
//! was found in `ULTIMAII.EXE`). Discounts step down that scale from the
//! sum of Charisma and Intelligence. Shop type is read from letter tiles
//! near a shopkeeper on the town map.

use crate::map::{Terrain, WorldMap};

/// A Fibonacci-like scale used for weapon, armour, spell and food prices:
/// 4, 4, 8, 12, 20, 32, 52, 84, 136, 220, 356, 576, 932, …
pub fn price_scale(n: i32) -> u16 {
    if n <= 0 {
        return 4;
    }
    let (mut a, mut b) = (4u16, 4u16);
    for _ in 0..n {
        let c = a.saturating_add(b);
        a = b;
        b = c;
    }
    a
}

/// How many steps down the scale a character's Charisma+Intelligence unlocks.
/// Internal (byte) values: mid tier at 64, cheap tier at 128. The Upgrade
/// adds the two stats as 16-bit values so the sum does not wrap at 255.
pub fn discount_steps(charisma: u8, intelligence: u8) -> i32 {
    let sum = charisma as u16 + intelligence as u16;
    if sum >= 128 {
        2
    } else if sum >= 64 {
        1
    } else {
        0
    }
}

fn scaled(base_n: i32, charisma: u8, intelligence: u8) -> u16 {
    price_scale(base_n - discount_steps(charisma, intelligence))
}

/// Maximum-price index on the scale: dagger / Light / first armour = 4 (20 gold).
pub const FIRST_ITEM_N: i32 = 4;

/// Gold charged for 100 food at this character's discount.
pub fn food_price(charisma: u8, intelligence: u8) -> u16 {
    // Food uses the same slot as the third weapon (axe): scale index 6 = 52.
    scaled(6, charisma, intelligence)
}

/// Gold charged for weapon `index` (1 = dagger .. 8 = phaser). Quick Sword is not sold.
pub fn weapon_price(index: usize, charisma: u8, intelligence: u8) -> Option<u16> {
    if (1..=8).contains(&index) {
        Some(scaled(FIRST_ITEM_N + (index as i32 - 1), charisma, intelligence))
    } else {
        None
    }
}

/// Gold charged for armour `index` (1 = cloth .. 6 = power).
pub fn armor_price(index: usize, charisma: u8, intelligence: u8) -> Option<u16> {
    if (1..=6).contains(&index) {
        Some(scaled(FIRST_ITEM_N + (index as i32 - 1), charisma, intelligence))
    } else {
        None
    }
}

/// Gold charged for five copies of spell `index` (1 = Light .. 9 = Kill).
pub fn spell_price(index: usize, charisma: u8, intelligence: u8) -> Option<u16> {
    if (1..=9).contains(&index) {
        Some(scaled(FIRST_ITEM_N + (index as i32 - 1), charisma, intelligence))
    } else {
        None
    }
}

/// Gold charged for a horse at the transport shoppe.
pub fn horse_price(charisma: u8, intelligence: u8) -> u16 {
    // "I sell you horse" then a computed amount; public lists put a horse at the
    // first (20 gold) rung of the same scale before discounts.
    scaled(FIRST_ITEM_N, charisma, intelligence)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopKind {
    Weapons,
    Armour,
    Food,
    Spells,
    Transport,
    Pub,
    Oracle,
    Hotel,
}

impl ShopKind {
    pub fn label(self) -> &'static str {
        match self {
            ShopKind::Weapons => "Weapons",
            ShopKind::Armour => "Armour",
            ShopKind::Food => "Food",
            ShopKind::Spells => "Spells",
            ShopKind::Transport => "Transport",
            ShopKind::Pub => "Pub",
            ShopKind::Oracle => "Oracle",
            ShopKind::Hotel => "Hotel",
        }
    }

    fn from_word(word: &str) -> Option<ShopKind> {
        let w = word.to_ascii_uppercase();
        const RULES: &[(&str, ShopKind)] = &[
            ("WEAPON", ShopKind::Weapons),
            ("ARMOUR", ShopKind::Armour),
            ("ARMORY", ShopKind::Armour),
            ("ARMOURY", ShopKind::Armour),
            ("TRANSPORT", ShopKind::Transport),
            ("STABLE", ShopKind::Transport),
            ("HORSE", ShopKind::Transport),
            ("ORACLE", ShopKind::Oracle),
            ("HOTEL", ShopKind::Hotel),
            ("PUB", ShopKind::Pub),
            ("TAVERN", ShopKind::Pub),
            ("SPELL", ShopKind::Spells),
            ("WIZARD", ShopKind::Spells),
            ("MAGIC", ShopKind::Spells),
            ("MAGE", ShopKind::Spells),
            ("HOLY", ShopKind::Spells),
            ("CLERG", ShopKind::Spells),
            ("DELI", ShopKind::Food),
            ("FOOD", ShopKind::Food),
            ("FISH", ShopKind::Food),
            ("CHIP", ShopKind::Food),
            ("CHEF", ShopKind::Food),
            ("MESS", ShopKind::Food),
        ];
        for (key, kind) in RULES {
            if w.contains(key) {
                return Some(*kind);
            }
        }
        None
    }
}

fn letter_of(t: Terrain) -> Option<char> {
    match t {
        Terrain::Letter(c) => Some(c),
        Terrain::DoorOrI => Some('I'),
        _ => None,
    }
}

/// Horizontal letter-tile words on the map (length >= 3).
pub fn letter_words(map: &WorldMap) -> Vec<(String, usize, usize)> {
    let mut words = Vec::new();
    for y in 0..map.height {
        let mut run = String::new();
        let mut sx = 0;
        for x in 0..map.width {
            if let Some(c) = letter_of(map.terrain(x, y)) {
                if run.is_empty() {
                    sx = x;
                }
                run.push(c);
            } else {
                if run.len() >= 3 {
                    words.push((run.clone(), sx, y));
                }
                run.clear();
            }
        }
        if run.len() >= 3 {
            words.push((run, sx, y));
        }
    }
    words
}

/// Shop kind advertised by letter tiles nearest to `(x, y)`.
pub fn shop_kind_at(map: &WorldMap, x: usize, y: usize) -> Option<ShopKind> {
    let mut best: Option<(u32, ShopKind)> = None;
    for (word, wx, wy) in letter_words(map) {
        let Some(kind) = ShopKind::from_word(&word) else { continue };
        let cx = wx + word.len() / 2;
        let dx = cx.abs_diff(x) as u32;
        let dy = wy.abs_diff(y) as u32;
        let d = dx + dy;
        if d > 12 {
            continue;
        }
        if best.as_ref().map_or(true, |(bd, _)| d < *bd) {
            best = Some((d, kind));
        }
    }
    best.map(|(_, k)| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_matches_published_max_prices() {
        // dagger..phaser = 20,32,52,84,136,220,356,576
        let expected = [20u16, 32, 52, 84, 136, 220, 356, 576];
        for (i, &p) in expected.iter().enumerate() {
            assert_eq!(weapon_price(i + 1, 10, 10), Some(p), "weapon {}", i + 1);
        }
        assert_eq!(weapon_price(0, 10, 10), None);
        assert_eq!(weapon_price(9, 10, 10), None);
        assert_eq!(food_price(10, 10), 52);
        assert_eq!(spell_price(9, 10, 10), Some(932)); // Kill
        assert_eq!(armor_price(1, 10, 10), Some(20));
        assert_eq!(horse_price(10, 10), 20);
    }

    #[test]
    fn discounts_step_down_the_scale() {
        // displayed "20"+"20" are bytes 0x20+0x20 = 64 -> one step: 52 -> 32
        assert_eq!(discount_steps(0x20, 0x20), 1);
        assert_eq!(food_price(0x20, 0x20), 32);
        // 0x40+0x40 = 128 -> two steps: 52 -> 20
        assert_eq!(discount_steps(0x40, 0x40), 2);
        assert_eq!(food_price(0x40, 0x40), 20);
        assert_eq!(weapon_price(1, 0x40, 0x40), Some(8)); // dagger two steps down from 20
    }

    #[test]
    fn upgrade_sum_does_not_wrap() {
        // 200+200 = 400, still the cheap tier (the unpatched wrap would be 144)
        assert_eq!(discount_steps(200, 200), 2);
    }

    #[test]
    fn shop_kind_from_nearby_words() {
        use crate::map::{WorldMap, MAP_CORE_SIZE};
        let mut cells = vec![29 * 4; MAP_CORE_SIZE]; // empty ground
                                                     // spell "PUB" at (10, 10) using letters P,U,B = tiles 47, 52, 33?
                                                     // P=47? tiles: 32=A ... 41=J, so P = 41+(15-9)=47? A=32, B=33, ... I=40, J=41, K=42, L=43, M=44, N=45, O=46, P=47.
                                                     // U = 49+(20-17)= 49+3=52? R=49, S=50, T=51, U=52. Yes.
        let put = |cells: &mut [u8], x: usize, y: usize, tile: u8| cells[y * 64 + x] = tile * 4;
        put(&mut cells, 10, 10, 47); // P
        put(&mut cells, 11, 10, 52); // U
        put(&mut cells, 12, 10, 33); // B
        put(&mut cells, 11, 12, 26); // shopkeep
        let map = WorldMap::parse_named(&cells, None).unwrap();
        assert_eq!(shop_kind_at(&map, 11, 12), Some(ShopKind::Pub));
        assert_eq!(ShopKind::from_word("ARMOURY"), Some(ShopKind::Armour));
        assert_eq!(ShopKind::from_word("WIZARDRY"), Some(ShopKind::Spells));
        assert_eq!(ShopKind::from_word("ALFREDS"), None);
    }
}
