//! Plane modal flight, independently implemented from SPEC §20.
//! One poll is a simulation step; wall-clock pacing lives in `cadence` (SPEC §22),
//! derived from the Upgrade loader option. Rocket/space is in `rocket`.
use crate::{map::WorldMap, rules::TransportKind, save::PlayerRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    North,
    South,
    East,
    West,
}
impl Heading {
    pub fn delta(self) -> (i8, i8) {
        match self {
            Self::North => (0, -1),
            Self::South => (0, 1),
            Self::East => (1, 0),
            Self::West => (-1, 0),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightInput {
    Continue,
    Heading(Heading),
    Land,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaneFlight {
    pub heading: Heading,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    Started(PlaneFlight),
    MissingButton,
    NotPlane,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Poll {
    Flying { landing_rejected: bool },
    Landed,
    ExitInterior,
}

pub fn launch(p: &PlayerRecord, kind: TransportKind) -> Launch {
    if kind != TransportKind::Plane {
        return Launch::NotPlane;
    }
    if p.item(11) == 0 {
        return Launch::MissingButton;
    }
    Launch::Started(PlaneFlight { heading: Heading::North })
}
impl PlaneFlight {
    /// Direction changes move immediately. Idle/ignored keys and rejected L
    /// move once along the old heading. Successful L stays on the current cell.
    /// No terrain passability/hazards, food, AI, door clock or RNG calls in flight.
    pub fn poll(&mut self, p: &mut PlayerRecord, map: &WorldMap, interior: bool, input: FlightInput) -> Poll {
        if input == FlightInput::Land && map.cell(p.x() as usize, p.y() as usize) == 8 {
            return Poll::Landed;
        }
        if let FlightInput::Heading(h) = input {
            self.heading = h;
        }
        let (dx, dy) = self.heading.delta();
        p.set_pos(p.x().wrapping_add(dx as u8) & 63, p.y().wrapping_add(dy as u8) & 63);
        if interior && (p.x() == 0 || p.y() == 0) {
            Poll::ExitInterior
        } else {
            Poll::Flying { landing_rejected: input == FlightInput::Land }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_is_north_and_checks_button_without_consuming() {
        let mut p = PlayerRecord::empty();
        assert_eq!(launch(&p, TransportKind::Foot), Launch::NotPlane);
        assert_eq!(launch(&p, TransportKind::Plane), Launch::MissingButton);
        p.set_item(11, 99);
        let old = p.raw.clone();
        assert_eq!(launch(&p, TransportKind::Plane), Launch::Started(PlaneFlight { heading: Heading::North }));
        assert_eq!(p.raw, old);
    }
    #[test]
    fn idle_and_ignored_input_move_without_cost_and_cross_any_terrain() {
        let mut p = PlayerRecord::empty();
        p.set_pos(0, 0);
        p.set_food_hundredths(0);
        p.set_hits(1);
        let mut map = WorldMap::parse(&vec![92; 4096]).unwrap();
        let mut f = PlaneFlight { heading: Heading::North };
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Continue), Poll::Flying { landing_rejected: false });
        assert_eq!((p.x(), p.y()), (0, 63));
        assert_eq!((p.food_hundredths(), p.hits()), (0, 1));
        map.set_cell(0, 63, 0);
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
        assert_eq!((p.x(), p.y()), (0, 62));
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Heading(Heading::East)), Poll::Flying { landing_rejected: false });
        assert_eq!((p.x(), p.y()), (1, 62));
    }
    #[test]
    fn exact_grass_landing_keeps_position_craft_items_and_resources() {
        let mut p = PlayerRecord::empty();
        p.set_pos(10, 10);
        p.set_transport(TransportKind::Plane);
        let mut map = WorldMap::parse(&vec![8; 4096]).unwrap();
        let mut f = PlaneFlight { heading: Heading::West };
        let old = p.raw.clone();
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Landed);
        assert_eq!(p.raw, old);
        for raw in [0, 9, 10, 11, 112, 136, 192] {
            p.set_pos(10, 10);
            map.set_cell(10, 10, raw);
            assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
            assert_eq!((p.x(), p.y()), (9, 10));
        }
    }
    #[test]
    fn interior_exit_is_zero_coordinate_not_outdoor_wrap_boundary() {
        let mut p = PlayerRecord::empty();
        p.set_pos(1, 5);
        let map = WorldMap::parse(&vec![8; 4096]).unwrap();
        let mut f = PlaneFlight { heading: Heading::West };
        assert_eq!(f.poll(&mut p, &map, true, FlightInput::Continue), Poll::ExitInterior);
        assert_eq!((p.x(), p.y()), (0, 5));
        p.set_pos(0, 5);
        assert_eq!(f.poll(&mut p, &map, true, FlightInput::Land), Poll::Landed);
    }
    #[test]
    fn required_craft_and_launch_items_can_be_earned_by_combat_not_inventory_injection() {
        use crate::{
            battle::{self, AttackOutcome, Battlefield, CombatRng},
            map::MapId,
            monsters::{MapMonsters, MonsterSlot},
            save::off,
            transport::{self, Boarding},
        };
        let id = MapId::parse("MAPX40").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_food_hundredths(123456);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_ready_weapon(8);
        assert_eq!(p.raw[off::ITEMS..off::ITEMS + 16], vec![0; 16]);
        let mut map = WorldMap::parse(&vec![8; 4096]).unwrap();
        let mut mon = MapMonsters::empty();
        let mut rng = CombatRng::seeded(0);
        // Keys also have an existing legitimate combat source: guards give two.
        map.set_cell(11, 10, 0x60);
        mon.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 1, cell: 0x60, terrain: 8 });
        assert!(matches!(battle::attack(&mut Battlefield { player: &mut p, map: &mut map, monsters: &mut mon, id }, 11, 10, &mut rng), AttackOutcome::Hit { killed: true, .. }));
        assert_eq!(p.keys(), 2);
        for _ in 0..512 {
            map.set_cell(11, 10, 0xfc);
            mon.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 1, cell: 0xfc, terrain: 8 });
            let r = battle::attack(&mut Battlefield { player: &mut p, map: &mut map, monsters: &mut mon, id }, 11, 10, &mut rng);
            assert!(matches!(r, AttackOutcome::Hit { killed: true, .. }));
            if [7, 9, 11, 12, 15].iter().all(|&i| p.item(i) > 0) {
                break;
            }
        }
        assert!([7, 9, 11, 12, 15].iter().all(|&i| p.item(i) > 0), "Thief reward path must reach all board/launch requirements");
        let earned = p.raw[off::ITEMS..off::ITEMS + 16].to_vec();
        for (raw, kind) in [(72, TransportKind::Ship), (76, TransportKind::Plane), (80, TransportKind::Rocket)] {
            p.set_transport(TransportKind::Foot);
            map.set_cell(10, 10, raw);
            assert_eq!(transport::board(&mut p, &mut map, id, TransportKind::Foot), Boarding::Boarded(kind));
            if kind == TransportKind::Plane {
                assert!(matches!(launch(&p, kind), Launch::Started(_)));
            }
            assert_eq!(p.raw[off::ITEMS..off::ITEMS + 16], earned);
        }
    }

    #[test]
    fn airborne_plane_crosses_water_and_forest_and_lands_only_on_grass() {
        // SPEC §20: flight ignores ground passability; L succeeds only on raw grass 8.
        let mut p = PlayerRecord::empty();
        p.set_item(11, 1);
        p.set_pos(2, 2);
        let mut bytes = vec![8u8; 4096]; // grass
        bytes[2 * 64 + 3] = 0; // water
        bytes[2 * 64 + 4] = 12; // forest (tile 3)
        bytes[2 * 64 + 5] = 16; // mountain (tile 4)
        bytes[2 * 64 + 6] = 112; // road
        let map = WorldMap::parse(&bytes).unwrap();
        let mut f = PlaneFlight { heading: Heading::East };
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Continue), Poll::Flying { landing_rejected: false });
        assert_eq!((p.x(), p.y()), (3, 2), "crosses water");
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
        assert_eq!((p.x(), p.y()), (4, 2), "L on water is rejected and the plane keeps moving");
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
        assert_eq!((p.x(), p.y()), (5, 2), "L on forest is rejected");
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
        assert_eq!((p.x(), p.y()), (6, 2), "L on mountain is rejected");
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Flying { landing_rejected: true });
        assert_eq!((p.x(), p.y()), (7, 2), "L on road is rejected");
        assert_eq!(f.poll(&mut p, &map, false, FlightInput::Land), Poll::Landed);
        assert_eq!((p.x(), p.y()), (7, 2), "L on grass stays put");
    }
}
