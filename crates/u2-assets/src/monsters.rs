//! Monster tables (`MONxnn` / `MONgnn` per map, and the global `MONSTERS`
//! file). See docs/SPEC.md §7.
//!
//! File sizes are verified: each per-map file is a 256-byte core with an
//! optional 128-byte DOS trailer; `MONSTERS` is a 2048-byte core with the
//! same optional trailer. The record layout inside those cores is not
//! yet documented in public sources we checked and is marked UNKNOWN;
//! the raw bytes are preserved so a later pass can interpret them.

use crate::error::Result;
use crate::split_core_trailer;

pub const MAP_MONSTER_CORE: usize = 256;
pub const GLOBAL_MONSTER_CORE: usize = 2048;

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
}

/// The global `MONSTERS` table (2048-byte core).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalMonsters {
    pub raw: Vec<u8>,
}

impl GlobalMonsters {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, GLOBAL_MONSTER_CORE)?;
        Ok(GlobalMonsters { raw: core.to_vec() })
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
    fn global_monsters_size() {
        let data = vec![0u8; GLOBAL_MONSTER_CORE];
        assert_eq!(GlobalMonsters::parse(&data).unwrap().raw.len(), 2048);
        let mut tail = data.clone();
        tail.extend(vec![0u8; 128]);
        assert_eq!(GlobalMonsters::parse(&tail).unwrap().raw.len(), 2048);
        assert!(GlobalMonsters::parse(&[0u8; 2175]).is_err());
    }
}
