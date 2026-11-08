//! Monster tables (`MONxnn` / `MONgnn` per map, and the global `MONSTERS`
//! file). See docs/SPEC.md §7.
//!
//! Each per-map file is a 256-byte core (optional 128-byte DOS trailer)
//! holding eight parallel arrays of 32 slots: X, Y, hits, the map cell
//! currently occupied (tile id × 4), underlying terrain, town behavior,
//! and two signed wander deltas. `MONSTERS` is a 2048-byte core plus the same
//! optional trailer; it contains legacy first-person drawing point streams and is
//! preserved verbatim.

use crate::error::Result;
use crate::split_core_trailer;

pub const MAP_MONSTER_CORE: usize = 256;
pub const GLOBAL_MONSTER_CORE: usize = 2048;
pub const MAP_MONSTER_SLOTS: usize = 32;

/// One occupied (or empty) slot in a per-map monster file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterSlot {
    pub x: u8,
    pub y: u8,
    /// Hit points, or 0 when the slot is unused.
    pub hits: u8,
    /// Current map cell value (tile id × 4), matching the byte written
    /// onto the map at `(x, y)`.
    pub cell: u8,
    /// Original terrain byte restored when the creature leaves the cell.
    pub terrain: u8,
}

impl MonsterSlot {
    pub fn empty() -> Self {
        MonsterSlot { x: 0, y: 0, hits: 0, cell: 0, terrain: 0 }
    }

    pub fn is_occupied(self) -> bool {
        self.cell != 0 || self.hits != 0
    }

    pub fn tile_id(self) -> u8 {
        self.cell / 4
    }
}

/// The 256-byte monster table that travels with one map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapMonsters {
    pub raw: Vec<u8>,
}

impl MapMonsters {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, MAP_MONSTER_CORE)?;
        Ok(MapMonsters { raw: core.to_vec() })
    }

    pub fn empty() -> Self {
        MapMonsters { raw: vec![0u8; MAP_MONSTER_CORE] }
    }

    pub fn slot(&self, i: usize) -> MonsterSlot {
        if i >= MAP_MONSTER_SLOTS || self.raw.len() < MAP_MONSTER_CORE {
            return MonsterSlot::empty();
        }
        MonsterSlot {
            x: self.raw[i],
            y: self.raw[MAP_MONSTER_SLOTS + i],
            hits: self.raw[MAP_MONSTER_SLOTS * 2 + i],
            cell: self.raw[MAP_MONSTER_SLOTS * 3 + i],
            terrain: self.raw[MAP_MONSTER_SLOTS * 4 + i],
        }
    }

    pub fn set_slot(&mut self, i: usize, s: MonsterSlot) {
        if i >= MAP_MONSTER_SLOTS || self.raw.len() < MAP_MONSTER_CORE {
            return;
        }
        self.raw[i] = s.x;
        self.raw[MAP_MONSTER_SLOTS + i] = s.y;
        self.raw[MAP_MONSTER_SLOTS * 2 + i] = s.hits;
        self.raw[MAP_MONSTER_SLOTS * 3 + i] = s.cell;
        self.raw[MAP_MONSTER_SLOTS * 4 + i] = s.terrain;
    }

    /// Town behavior and signed wander deltas occupy the final three arrays.
    pub fn behavior(&self, i: usize) -> u8 {
        self.raw.get(160 + i).copied().unwrap_or(0)
    }

    pub fn set_behavior(&mut self, i: usize, mode: u8) {
        if i < 32 && self.raw.len() == 256 {
            self.raw[160 + i] = mode;
        }
    }

    pub fn wander(&self, i: usize) -> (i8, i8) {
        (self.raw.get(192 + i).copied().unwrap_or(0) as i8, self.raw.get(224 + i).copied().unwrap_or(0) as i8)
    }

    pub fn set_wander(&mut self, i: usize, x: i8, y: i8) {
        if i < 32 && self.raw.len() == 256 {
            self.raw[192 + i] = x as u8;
            self.raw[224 + i] = y as u8;
        }
    }

    pub fn slots(&self) -> impl Iterator<Item = MonsterSlot> + '_ {
        (0..MAP_MONSTER_SLOTS).map(|i| self.slot(i))
    }

    pub fn occupied(&self) -> impl Iterator<Item = MonsterSlot> + '_ {
        self.slots().filter(|s| s.is_occupied())
    }
}

/// The global `MONSTERS` table (2048-byte core).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalMonsters {
    pub raw: Vec<u8>,
}

/// One point in a legacy MONSTERS drawing stream; not a combat statistic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterDrawingPoint {
    pub x: u8,
    pub y: u8,
    pub color: u8,
}

impl GlobalMonsters {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, GLOBAL_MONSTER_CORE)?;
        Ok(GlobalMonsters { raw: core.to_vec() })
    }

    /// Decode a terminated point stream at a runtime-selected offset. Eight
    /// 256-byte pages are addressable; page zero also has substream offsets.
    pub fn drawing_at(&self, offset: usize) -> Result<Vec<MonsterDrawingPoint>> {
        let mut i = offset;
        let mut points = Vec::new();
        while let Some(&x) = self.raw.get(i) {
            if x == 0 {
                return Ok(points);
            }
            let packed = *self.raw.get(i + 1).ok_or_else(|| crate::error::AssetError::Invalid("truncated MONSTERS point".into()))?;
            points.push(MonsterDrawingPoint { x, y: packed & 31, color: packed >> 5 });
            i += 2;
        }
        Err(crate::error::AssetError::Invalid("unterminated MONSTERS drawing".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_monsters_core_and_trailer() {
        let mut data = vec![0u8; MAP_MONSTER_CORE];
        data[3] = 0x1E;
        let m = MapMonsters::parse(&data).unwrap();
        assert_eq!(m.raw.len(), 256);
        assert_eq!(m.raw[3], 0x1E);
        let mut tail = data.clone();
        tail.extend(vec![0x1A; 128]);
        assert_eq!(MapMonsters::parse(&tail).unwrap().raw, data);
        assert!(MapMonsters::parse(&[0u8; 100]).is_err());
    }

    #[test]
    fn parallel_arrays_round_trip() {
        let mut m = MapMonsters::empty();
        let s = MonsterSlot { x: 16, y: 5, hits: 16, cell: 48, terrain: 8 };
        m.set_slot(1, s);
        assert_eq!(m.slot(1), s);
        assert!(!m.slot(0).is_occupied());
        assert_eq!(m.occupied().count(), 1);
        assert_eq!(m.slot(1).tile_id(), 12); // orc
        let raw = m.raw.clone();
        assert_eq!(raw[1], 16);
        assert_eq!(raw[32 + 1], 5);
        assert_eq!(raw[64 + 1], 16);
        assert_eq!(raw[96 + 1], 48);
        assert_eq!(raw[128 + 1], 8);
    }

    #[test]
    fn global_monsters_size() {
        let data = vec![0u8; GLOBAL_MONSTER_CORE];
        assert_eq!(GlobalMonsters::parse(&data).unwrap().raw.len(), 2048);
        let mut tail = data.clone();
        tail.extend(vec![0u8; 128]);
        assert_eq!(GlobalMonsters::parse(&tail).unwrap().raw.len(), 2048);
        assert!(GlobalMonsters::parse(&[0u8; 2175]).is_err());
    }
    #[test]
    fn final_mon_arrays_are_behavior_and_signed_wander_not_unused() {
        let mut m = MapMonsters::empty();
        m.set_behavior(31, 0x81);
        m.set_wander(31, -1, 1);
        let loaded = MapMonsters::parse(&m.raw).unwrap();
        assert_eq!(loaded.raw[0xbf], 0x81);
        assert_eq!(loaded.raw[0xdf], 255);
        assert_eq!(loaded.raw[0xff], 1);
        assert_eq!(loaded.behavior(31), 0x81);
        assert_eq!(loaded.wander(31), (-1, 1));
    }
    #[test]
    fn global_monsters_points_are_bounded_and_color_is_not_an_hp_field() {
        let mut data = vec![0; GLOBAL_MONSTER_CORE];
        data[256..261].copy_from_slice(&[10, (3 << 5) | 20, 11, (7 << 5) | 1, 0]);
        let m = GlobalMonsters::parse(&data).unwrap();
        assert_eq!(m.drawing_at(256).unwrap(), vec![MonsterDrawingPoint { x: 10, y: 20, color: 3 }, MonsterDrawingPoint { x: 11, y: 1, color: 7 }]);
        assert!(m.drawing_at(0).unwrap().is_empty());
        assert!(m.drawing_at(2048).is_err());
        let m = GlobalMonsters::parse(&vec![1; GLOBAL_MONSTER_CORE]).unwrap();
        assert!(m.drawing_at(0).is_err());
        assert!(m.drawing_at(2047).is_err());
    }
}
