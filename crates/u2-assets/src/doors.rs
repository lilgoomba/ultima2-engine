//! Horizontal overhead Unlock, independently implemented from SPEC §20.
use crate::{map::WorldMap, save::PlayerRecord};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    Opened,
    NoDoor,
    NoKeys,
}
pub fn unlock(p: &mut PlayerRecord, map: &mut WorldMap, dx: i32, dy: i32) -> Unlock {
    // DOS ignores vertical candidates. Fail closed on invalid/out-of-map
    // horizontal input instead of reproducing unchecked DS pointer reads.
    if dy != 0 || !matches!(dx, -1 | 1) {
        return Unlock::NoDoor;
    }
    let x = p.x() as i32 + dx;
    let y = p.y() as usize;
    if !(0..64).contains(&x) || map.cell(x as usize, y) != 160 {
        return Unlock::NoDoor;
    }
    // Raw packed-decimal byte: zero test, then `sbb 1; das` (also on non-BCD
    // bytes), as the shared handler in `items` does.
    let keys = p.byte(crate::save::off::KEYS);
    if keys == 0 {
        return Unlock::NoKeys;
    }
    p.set_byte(crate::save::off::KEYS, crate::items::bcd_dec(keys));
    let ground = map.cell(p.x() as usize, y) & 0xfc;
    map.set_cell(x as usize, y, ground);
    Unlock::Opened
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exact_horizontal_door_and_owned_key_changes_cells() {
        let mut p = PlayerRecord::empty();
        p.set_pos(10, 10);
        p.set_keys(1);
        let mut m = WorldMap::parse(&vec![112; 4096]).unwrap();
        m.set_cell(11, 10, 160);
        m.set_cell(10, 9, 160);
        assert_eq!(unlock(&mut p, &mut m, 0, -1), Unlock::NoDoor);
        assert_eq!(p.keys(), 1);
        assert_eq!(unlock(&mut p, &mut m, 1, 0), Unlock::Opened);
        assert_eq!(p.keys(), 0);
        assert_eq!(m.cell(11, 10), 112);
        assert_eq!((p.x(), p.y()), (10, 10));
    }
    #[test]
    fn rejects_missing_keys_variant_door_and_unbounded_memory_lookup() {
        let mut p = PlayerRecord::empty();
        p.set_pos(10, 10);
        let mut m = WorldMap::parse(&vec![8; 4096]).unwrap();
        m.set_cell(11, 10, 160);
        assert_eq!(unlock(&mut p, &mut m, 1, 0), Unlock::NoKeys);
        p.set_keys(99);
        m.set_cell(11, 10, 161);
        assert_eq!(unlock(&mut p, &mut m, 1, 0), Unlock::NoDoor);
        assert_eq!(p.keys(), 99);
        p.set_pos(0, 10);
        assert_eq!(unlock(&mut p, &mut m, -1, 0), Unlock::NoDoor);
        assert_eq!(p.keys(), 99);
    }
}
