//! Earth time doors, restated from docs/SPEC.md §14. Coordinates are read
//! only from the owned executable, never embedded or heuristically scanned.

use crate::error::{AssetError, Result};
use crate::map::{MapGroup, MapId, WorldMap};
use crate::monsters::MapMonsters;
use crate::save::{off, PlayerRecord};

pub const TABLE_OFFSET: usize = 0x2998;
pub const TABLE_LEN: usize = 40;
pub const DOOR_CELL: u8 = 48 * 4;

#[derive(Debug, Clone)]
pub struct TimeDoorTable {
    positions: [[(u8, u8); 4]; 5],
}

impl TimeDoorTable {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != TABLE_LEN {
            return Err(AssetError::Invalid("time-door table must contain 40 bytes".into()));
        }
        let mut positions = [[(0, 0); 4]; 5];
        for (era, row) in positions.iter_mut().enumerate() {
            for (slot, p) in row.iter_mut().enumerate() {
                let i = era * 8 + slot * 2;
                *p = (bytes[i], bytes[i + 1]);
                if p.0 >= 64 || p.1 >= 64 {
                    return Err(AssetError::Invalid("time-door coordinate outside world".into()));
                }
            }
            for i in 0..4 {
                if row[..i].contains(&row[i]) {
                    return Err(AssetError::Invalid("duplicate time-door coordinates in era".into()));
                }
            }
        }
        Ok(Self { positions })
    }

    pub fn position(&self, id: MapId, slot: u8) -> Option<(u8, u8)> {
        if id.group != MapGroup::X || id.ones() != 0 {
            return None;
        }
        self.positions.get(id.tens() as usize)?.get(slot as usize).copied()
    }

    pub fn destination(&self, source: MapId, slot: u8) -> Option<(MapId, (u8, u8))> {
        self.position(source, slot)?;
        let era = slot + u8::from(slot >= source.tens());
        let id = MapId { group: MapGroup::X, number: era * 10 };
        Some((id, self.position(id, slot)?))
    }

    pub fn validate_phase(&self, player: &PlayerRecord) -> Result<()> {
        let index = player.byte(off::DOOR_INDEX);
        if index > 6 || index & 1 != 0 {
            return Err(AssetError::Invalid("PLAYER time-door index must be 0, 2, 4 or 6".into()));
        }
        if player.byte(off::DOOR_TERRAIN) >= 0x14 {
            return Err(AssetError::Invalid("PLAYER time-door underlying terrain is invalid".into()));
        }
        Ok(())
    }

    /// Restore only an extant door, never overwrite an object that replaced it.
    pub fn close(&self, player: &PlayerRecord, id: MapId, map: &mut WorldMap) {
        if let Some((x, y)) = self.position(id, player.byte(off::DOOR_INDEX) / 2) {
            if map.cell(x as usize, y as usize) == DOOR_CELL {
                map.set_cell(x as usize, y as usize, player.byte(off::DOOR_TERRAIN));
            }
        }
    }

    /// One completed outdoor command, after movement/travel and occupation.
    /// Interiors must not call this. Zero countdown intentionally wraps to 255.
    pub fn advance(&self, player: &mut PlayerRecord, id: MapId, map: &mut WorldMap, monsters: &MapMonsters) {
        if self.position(id, 0).is_none() || player.byte(off::PLANET_STATE) != 0 {
            return;
        }
        let countdown = player.byte(off::DOOR_COUNTDOWN).wrapping_sub(1);
        player.set_byte(off::DOOR_COUNTDOWN, countdown);
        if countdown != 0 {
            return;
        }
        self.close(player, id, map);
        let index = player.byte(off::DOOR_INDEX).wrapping_add(2) & 7;
        player.set_byte(off::DOOR_INDEX, index);
        player.set_byte(off::DOOR_COUNTDOWN, 8);
        let (x, y) = self.position(id, index / 2).expect("validated Earth era and door index");
        let cell = map.cell(x as usize, y as usize);
        // Original actors are written into the map. This engine overlays its
        // party; also honor MON occupation if a caller keeps it separate.
        let occupied = (player.x(), player.y()) == (x, y) || monsters.occupied().any(|m| (m.x, m.y) == (x, y));
        if cell < 0x14 && !occupied {
            player.set_byte(off::DOOR_TERRAIN, cell);
            map.set_cell(x as usize, y as usize, DOOR_CELL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overworld::{PlayState, TurnResult};
    use crate::rules::TransportKind;

    fn table() -> TimeDoorTable {
        // Deliberately synthetic, not extracted game coordinates.
        let bytes: Vec<_> = (0..5).flat_map(|era| (0..4).flat_map(move |slot| [10 + slot * 3, 10 + era * 3])).collect();
        TimeDoorTable::parse(&bytes).unwrap()
    }
    fn id(era: u8) -> MapId {
        MapId { group: MapGroup::X, number: era * 10 }
    }
    fn state() -> PlayState {
        let mut p = PlayerRecord::empty();
        p.set_hits(100);
        p.set_food(100);
        p.set_map_id(id(2)).unwrap();
        p.set_byte(off::DOOR_COUNTDOWN, 8);
        p.set_byte(off::DOOR_TERRAIN, 8);
        let map = WorldMap::parse_named(&vec![8; 4096], Some(id(2))).unwrap();
        let mut st = PlayState::new(p, map, id(2));
        st.enable_time_doors(table()).unwrap();
        st
    }
    fn door_cell(st: &PlayState, slot: u8) -> u8 {
        let (x, y) = table().position(st.map_id, slot).unwrap();
        st.map.cell(x as usize, y as usize)
    }

    #[test]
    fn runtime_reader_checks_bounds_size_and_duplicates_without_scan_fallback() {
        assert!(TimeDoorTable::parse(&[0; 39]).is_err());
        assert!(TimeDoorTable::parse(&[0; 40]).is_err());
        assert!(TimeDoorTable::parse(&[64; 40]).is_err());
        assert!(crate::exe::Exe::unchecked(vec![0; TABLE_OFFSET + TABLE_LEN - 1]).time_doors().is_err());
        let mut exe = vec![0; crate::exe::ULTIMAII_EXE_SIZE];
        for era in 0..5 {
            for slot in 0..4 {
                let i = TABLE_OFFSET + era * 8 + slot * 2;
                exe[i] = slot as u8;
                exe[i + 1] = era as u8;
            }
        }
        let a = crate::exe::Exe::new(exe.clone()).unwrap().time_doors().unwrap();
        assert_eq!(a.position(id(3), 2), Some((2, 3)));
        exe[TABLE_OFFSET + 3 * 8 + 4] = 40;
        let b = crate::exe::Exe::new(exe).unwrap().time_doors().unwrap();
        assert_eq!(b.position(id(3), 2), Some((40, 3)));
    }

    #[test]
    fn all_twenty_routes_use_same_destination_slot_not_reciprocal_guess() {
        let t = table();
        for era in 0..5 {
            let mut destinations = vec![];
            for slot in 0..4 {
                let (dest, landing) = t.destination(id(era), slot).unwrap();
                assert_eq!(dest.tens(), if slot < era { slot } else { slot + 1 });
                assert_eq!(landing, t.position(dest, slot).unwrap());
                assert_ne!(dest, id(era));
                destinations.push(dest.tens());
            }
            assert_eq!(destinations, (0..5).filter(|e| *e != era).collect::<Vec<_>>());
        }
        let first = t.destination(id(2), 0).unwrap().0;
        assert_eq!(first, id(0));
        assert_eq!(t.destination(first, 0).unwrap().0, id(1)); // not back to era 2
        assert!(t.destination(id(5), 0).is_none());
        assert!(t.destination(MapId { group: MapGroup::G, number: 20 }, 0).is_none());
        assert!(t.destination(MapId { group: MapGroup::X, number: 21 }, 0).is_none());
        assert!(t.destination(id(2), 4).is_none());
    }

    #[test]
    fn eight_turn_rotation_restores_underlying_terrain_and_wraps_index() {
        let mut st = state();
        for phase in 1..=4 {
            for _ in 0..7 {
                st.pass();
                st.finish_turn();
                assert_eq!(st.player.byte(off::DOOR_INDEX), ((phase - 1) % 4) * 2);
            }
            st.wait();
            st.finish_turn();
            assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 8);
            assert_eq!(st.player.byte(off::DOOR_INDEX), (phase % 4) * 2);
            assert_eq!(door_cell(&st, phase % 4), DOOR_CELL);
            assert_eq!(st.map.cells.iter().filter(|&&c| c == DOOR_CELL).count(), 1);
            if phase > 1 {
                assert_eq!(door_cell(&st, (phase - 1) % 4), 8);
            }
        }
        assert_eq!(st.player.food_hundredths(), 9960);
    }

    #[test]
    fn suppressed_phase_is_not_retried_and_replaced_old_door_is_not_erased() {
        let mut st = state();
        let (x, y) = table().position(st.map_id, 1).unwrap();
        st.player.set_pos(x, y);
        st.player.set_byte(off::DOOR_COUNTDOWN, 1);
        st.finish_turn();
        assert_eq!(door_cell(&st, 1), 8);
        st.player.set_pos(0, 0);
        for _ in 0..7 {
            st.finish_turn();
            assert_eq!(door_cell(&st, 1), 8);
        }
        st.finish_turn();
        assert_eq!(door_cell(&st, 2), DOOR_CELL);
        let (x, y) = table().position(st.map_id, 2).unwrap();
        st.map.set_cell(x as usize, y as usize, 68); // craft replaces old door
        let (x, y) = table().position(st.map_id, 3).unwrap();
        st.map.set_cell(x as usize, y as usize, 240); // actor suppresses next door
        st.player.set_byte(off::DOOR_COUNTDOWN, 1);
        st.finish_turn();
        assert_eq!(door_cell(&st, 2), 68);
        assert_eq!(door_cell(&st, 3), 240);
        assert!(!st.map.cells.contains(&DOOR_CELL));
    }

    #[test]
    fn raw_threshold_and_separate_monster_occupation_match_original_map_check() {
        for cell in 0..=255 {
            let mut st = state();
            st.player.set_byte(off::DOOR_COUNTDOWN, 1);
            let (x, y) = table().position(st.map_id, 1).unwrap();
            st.map.set_cell(x as usize, y as usize, cell);
            st.finish_turn();
            assert_eq!(door_cell(&st, 1), if cell < 20 { DOOR_CELL } else { cell });
            if cell < 20 {
                assert_eq!(st.player.byte(off::DOOR_TERRAIN), cell);
            }
        }
        let mut st = state();
        st.player.set_byte(off::DOOR_COUNTDOWN, 1);
        let (x, y) = table().position(st.map_id, 1).unwrap();
        st.monsters.set_slot(0, crate::monsters::MonsterSlot { x, y, hits: 10, cell: 240, terrain: 8 });
        st.finish_turn();
        assert_eq!(door_cell(&st, 1), 8);
    }

    #[test]
    fn zero_countdown_wraps_and_clock_freezes_off_earth_or_indoors() {
        let mut st = state();
        st.player.set_byte(off::DOOR_COUNTDOWN, 0);
        st.finish_turn();
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 255);
        for _ in 0..255 {
            st.finish_turn();
        }
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 8);
        assert_eq!(st.player.byte(off::DOOR_INDEX), 2);
        for id in [MapId { group: MapGroup::G, number: 20 }, MapId { group: MapGroup::X, number: 21 }, id(5)] {
            st.map_id = id;
            st.finish_turn();
            assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 8);
        }
        st.map_id = id(2);
        st.player.set_byte(off::PLANET_STATE, 1);
        st.finish_turn();
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 8);
    }

    #[test]
    fn stepping_triggers_only_active_door_with_verified_craft_and_food() {
        for transport in [TransportKind::Foot, TransportKind::Horse, TransportKind::Plane, TransportKind::Ship, TransportKind::Rocket] {
            let mut st = state();
            st.transport = transport;
            let (x, y) = table().position(st.map_id, 0).unwrap();
            st.map.set_cell(x as usize, y as usize, DOOR_CELL);
            st.player.set_pos(x - 1, y);
            let before = st.player.clone();
            let r = st.try_move(1, 0);
            if matches!(transport, TransportKind::Ship | TransportKind::Rocket) {
                assert_eq!(r, TurnResult::Blocked);
            } else {
                let (dest, landing) = table().destination(st.map_id, 0).unwrap();
                assert_eq!(r, TurnResult::NeedEra { dest, landing });
                assert_eq!(st.player, before); // loading must succeed before charging/transition
                assert_eq!(st.pay_door_food(), TurnResult::Passed);
                assert_eq!(st.player.food_hundredths(), 10000 - if transport == TransportKind::Foot { 19 } else { 38 });
            }
            st.player.set_pos(x, y);
            assert!(!matches!(st.enter(), TurnResult::NeedEra { .. }));
            st.player.set_pos(x - 1, y);
            st.player.set_byte(off::DOOR_INDEX, 2);
            assert_eq!(st.try_move(1, 0), TurnResult::Blocked);
        }
    }

    #[test]
    fn invalid_phase_rejected_not_silently_repaired() {
        let mut st = state();
        st.player.set_byte(off::DOOR_INDEX, 7);
        assert!(st.enable_time_doors(table()).is_err());
        st.player.set_byte(off::DOOR_INDEX, 0);
        st.player.set_byte(off::DOOR_TERRAIN, DOOR_CELL);
        assert!(st.enable_time_doors(table()).is_err());
    }
}
