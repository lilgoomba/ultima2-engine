//! Ground craft only, independently implemented from SPEC §19.
//! Launch/airborne/space rules are explicitly separate, not guessed here.
use crate::map::{MapId, Terrain, WorldMap};
use crate::qol::FoodMeter;
use crate::rules::{can_step, TransportKind, FOOT_MOVE_HUNDREDTHS, HORSE_MOVE_HUNDREDTHS, PLANE_MOVE_HUNDREDTHS};
use crate::save::PlayerRecord;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boarding {
    Boarded(TransportKind),
    WrongContext,
    AlreadyRiding,
    NoCraft,
    MissingItem(usize),
}
/// B never looks at adjacent cells. Gate items are checked, not consumed.
pub fn board(p: &mut PlayerRecord, map: &mut WorldMap, id: MapId, current: TransportKind) -> Boarding {
    if id.ones() >= 4 {
        return Boarding::WrongContext;
    }
    if current != TransportKind::Foot {
        return Boarding::AlreadyRiding;
    }
    let raw = map.cell(p.x() as usize, p.y() as usize) & 0xfc;
    let kind = match raw {
        68 => TransportKind::Horse,
        72 => TransportKind::Ship,
        76 => TransportKind::Plane,
        80 => TransportKind::Rocket,
        _ => return Boarding::NoCraft,
    };
    let gate = match kind {
        TransportKind::Ship => Some(12),
        TransportKind::Plane => Some(9),
        TransportKind::Rocket => Some(7),
        _ => None,
    };
    if let Some(index) = gate {
        if p.item(index) == 0 {
            return Boarding::MissingItem(index);
        }
    }
    map.set_cell(p.x() as usize, p.y() as usize, if kind == TransportKind::Ship { 0 } else { 8 });
    p.set_transport(kind); // Owned Upgrade's persistence hook.
    Boarding::Boarded(kind)
}
/// X deposits the craft without changing coordinates. No shore search.
pub fn dismount(p: &mut PlayerRecord, map: &mut WorldMap, current: TransportKind) -> bool {
    let Some(tile) = current.tile_id() else {
        return false;
    };
    let raw = map.cell(p.x() as usize, p.y() as usize) & 0xfc;
    if raw != 8 && !(current == TransportKind::Ship && raw == 0) {
        return false;
    }
    map.set_cell(p.x() as usize, p.y() as usize, tile * 4);
    p.set_transport(TransportKind::Foot);
    true
}
pub fn movement_cost(kind: TransportKind) -> u32 {
    match kind {
        TransportKind::Foot => FOOT_MOVE_HUNDREDTHS,
        TransportKind::Horse => HORSE_MOVE_HUNDREDTHS,
        TransportKind::Plane => PLANE_MOVE_HUNDREDTHS,
        TransportKind::Ship | TransportKind::Rocket => 0,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundAttempt {
    Moved,
    Blocked,
    Door,
    Dead,
}
fn kill(p: &mut PlayerRecord) {
    p.set_hits(0);
    p.set_food_hundredths(0);
    p.set_experience(0);
    p.set_gold(0);
}
/// Resolve hazards BEFORE paralysis, then food BEFORE passability. Position,
/// era loading and the one AI phase are owned by PlayState/the binary.
pub fn attempt(p: &mut PlayerRecord, kind: TransportKind, raw: u8, paralyzed: bool) -> GroundAttempt {
    attempt_with(p, kind, raw, paralyzed, false, &mut FoodMeter::default())
}

/// [`attempt`] under the engine options (docs/ENHANCEMENTS.md): `god` keeps
/// Hits from falling and turns starvation into an empty larder, and `food`
/// decides what the step's food cost really is. With `god` off and the
/// default meter this is exactly the original.
pub fn attempt_with(p: &mut PlayerRecord, kind: TransportKind, raw: u8, paralyzed: bool, god: bool, food: &mut FoodMeter) -> GroundAttempt {
    let terrain = Terrain::from_tile_id(raw / 4);
    let damage = match terrain {
        Terrain::Swamp => 5,
        Terrain::Forcefield if p.item(0) == 0 => 1000,
        _ => 0,
    };
    if !god {
        if p.hits() < damage {
            kill(p);
            return GroundAttempt::Dead;
        }
        p.set_hits(p.hits() - damage);
    }
    if paralyzed || kind == TransportKind::Rocket {
        return GroundAttempt::Blocked;
    }
    let cost = food.charge(movement_cost(kind));
    if p.food_hundredths() < cost {
        if !god {
            kill(p);
            return GroundAttempt::Dead;
        }
        p.set_food_hundredths(0);
    } else {
        p.set_food_hundredths(p.food_hundredths() - cost);
    }
    if !can_step(terrain, kind) {
        return GroundAttempt::Blocked;
    }
    if terrain == Terrain::Moongate {
        GroundAttempt::Door
    } else {
        GroundAttempt::Moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapId;
    fn setup(raw: u8) -> (PlayerRecord, WorldMap, MapId) {
        let id = MapId::parse("MAPX20").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_food_hundredths(123456);
        p.set_hits(1234);
        let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        map.set_cell(10, 10, raw);
        (p, map, id)
    }
    #[test]
    fn underfoot_only_and_exact_required_items_not_consumed() {
        for (raw, kind, gate, ground) in [(68, TransportKind::Horse, None, 8), (72, TransportKind::Ship, Some(12), 0), (76, TransportKind::Plane, Some(9), 8), (80, TransportKind::Rocket, Some(7), 8)]
        {
            let (mut p, mut map, id) = setup(8);
            map.set_cell(11, 10, raw);
            assert_eq!(board(&mut p, &mut map, id, TransportKind::Foot), Boarding::NoCraft);
            assert_eq!(p.x(), 10);
            map.set_cell(10, 10, raw);
            if let Some(index) = gate {
                assert_eq!(board(&mut p, &mut map, id, TransportKind::Foot), Boarding::MissingItem(index));
                assert_eq!(map.cell(10, 10), raw);
                p.set_item(index, 99);
            }
            let old_items = p.raw[0xa0..0xb0].to_vec();
            assert_eq!(board(&mut p, &mut map, id, TransportKind::Foot), Boarding::Boarded(kind));
            assert_eq!(map.cell(10, 10), ground);
            assert_eq!(p.transport(), Some(kind));
            assert_eq!(p.raw[0xa0..0xb0], old_items);
            assert!(dismount(&mut p, &mut map, kind));
            assert_eq!(map.cell(10, 10), raw);
            assert_eq!(p.transport(), Some(TransportKind::Foot));
            assert_eq!((p.x(), p.y()), (10, 10));
            assert_eq!(p.food_hundredths(), 123456);
        }
    }
    #[test]
    fn exiting_on_road_or_adjacent_land_is_not_invented() {
        for kind in [TransportKind::Horse, TransportKind::Ship, TransportKind::Plane, TransportKind::Rocket] {
            let (mut p, mut map, _) = setup(112);
            p.set_transport(kind);
            let before = p.raw.clone();
            assert!(!dismount(&mut p, &mut map, kind));
            assert_eq!(p.raw, before);
            assert_eq!(map.cell(10, 10), 112);
        }
    }
    #[test]
    fn grounded_plane_is_not_flight_and_blocked_attempts_pay() {
        let (mut p, _, _) = setup(8);
        assert_eq!(attempt(&mut p, TransportKind::Plane, 16, false), GroundAttempt::Blocked);
        assert_eq!(p.food_hundredths(), 123418);
        assert_eq!(attempt(&mut p, TransportKind::Plane, 12, false), GroundAttempt::Blocked);
        assert_eq!(p.food_hundredths(), 123380);
        assert_eq!(attempt(&mut p, TransportKind::Ship, 72, false), GroundAttempt::Blocked);
        assert_eq!(p.food_hundredths(), 123380);
        assert_eq!(attempt(&mut p, TransportKind::Rocket, 8, false), GroundAttempt::Blocked);
        assert_eq!(p.food_hundredths(), 123380);
    }
    #[test]
    fn hazards_precede_paralysis_passability_and_rocket_immobility() {
        let (mut p, _, _) = setup(8);
        p.set_hits(5);
        assert_eq!(attempt(&mut p, TransportKind::Horse, 4, true), GroundAttempt::Blocked);
        assert_eq!(p.hits(), 0);
        assert_eq!(p.food_hundredths(), 123456);
        p.set_hits(1000);
        assert_eq!(attempt(&mut p, TransportKind::Rocket, 92, false), GroundAttempt::Blocked);
        assert_eq!(p.hits(), 0);
        p.set_hits(999);
        p.set_gold(1234);
        assert_eq!(attempt(&mut p, TransportKind::Plane, 92, true), GroundAttempt::Dead);
        assert_eq!(p.hits(), 0);
        assert_eq!(p.food_hundredths(), 0);
        assert_eq!(p.gold(), 0);
        p.set_item(0, 1);
        p.set_hits(999);
        assert_eq!(attempt(&mut p, TransportKind::Rocket, 92, true), GroundAttempt::Blocked);
        assert_eq!(p.hits(), 999);
        assert_eq!(p.item(0), 1);
    }
    #[test]
    fn zero_food_balance_survives_until_borrow_and_keeps_fraction() {
        let (mut p, _, _) = setup(8);
        p.set_food_hundredths(38);
        assert_eq!(attempt(&mut p, TransportKind::Plane, 8, false), GroundAttempt::Moved);
        assert_eq!(p.food_hundredths(), 0);
        assert_eq!(p.hits(), 1234);
        assert_eq!(attempt(&mut p, TransportKind::Foot, 16, false), GroundAttempt::Dead);
        assert_eq!(p.hits(), 0);
    }
}
