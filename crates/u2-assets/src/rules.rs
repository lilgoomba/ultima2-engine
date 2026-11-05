//! Outdoor rules written from docs/SPEC.md §12: passability on foot,
//! food consumed each turn, wrap on planet maps, and the mapping from an
//! overworld settlement tile to a destination `MapId`.
//!
//! No original tables are embedded. Name strings come from [`crate::exe::Exe`].

use crate::map::{MapId, Terrain};

/// How a tile behaves when the party walks into it on foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileEffect {
    /// The party may stand here.
    Walk,
    /// Impassable (mountain, wall, water without a ship, …).
    Blocked,
    /// A creature occupies the cell; combat is not implemented yet.
    Combat,
    /// A horse, ship, plane or rocket the party could board.
    Board,
    /// A village, town, castle, tower or dungeon entrance.
    Enter,
    /// A time door / moongate.
    TimeDoor,
    /// A signpost (look/read; not a move-into destination).
    Sign,
}

impl TileEffect {
    pub fn of(terrain: Terrain) -> TileEffect {
        match terrain {
            Terrain::Water | Terrain::Mountain | Terrain::Wall | Terrain::Forcefield | Terrain::EmptyCounter | Terrain::CounterEndLeft | Terrain::CounterEndRight => TileEffect::Blocked,
            Terrain::SeaMonster
            | Terrain::Orc
            | Terrain::Daemon
            | Terrain::Devil
            | Terrain::Balron
            | Terrain::Minax
            | Terrain::Guard
            | Terrain::Jester
            | Terrain::Fighter
            | Terrain::Cleric
            | Terrain::Mage
            | Terrain::Thief => TileEffect::Combat,
            Terrain::Horse | Terrain::Ship | Terrain::Airplane | Terrain::Rocket => TileEffect::Board,
            Terrain::Village | Terrain::Town | Terrain::Castle | Terrain::Tower | Terrain::DungeonEntrance => TileEffect::Enter,
            Terrain::Moongate => TileEffect::TimeDoor,
            Terrain::Signpost => TileEffect::Sign,
            _ => TileEffect::Walk,
        }
    }
}

/// Last map-number digit for a settlement / dungeon tile, given the
/// current planet map. The destination is the same group and tens digit
/// with this ones digit (village → 1, town → 2, castle → 3, tower → 4,
/// dungeon → 5). Verified against the files that pair with each unique
/// feature on the Earth / planetary maps.
pub fn enter_ones(terrain: Terrain) -> Option<u8> {
    match terrain {
        Terrain::Village => Some(1),
        Terrain::Town => Some(2),
        Terrain::Castle => Some(3),
        Terrain::Tower => Some(4),
        Terrain::DungeonEntrance => Some(5),
        _ => None,
    }
}

pub fn enter_destination(from: MapId, terrain: Terrain) -> Option<MapId> {
    enter_ones(terrain).map(|ones| from.planet().with_ones(ones))
}

/// Food units eaten at the end of a turn on foot. The manual describes
/// food dwindling every turn; the observed rate on foot is 1.
pub const FOOD_PER_TURN: u16 = 1;

/// Wrap a coordinate onto a `size`-wide (or tall) torus.
pub fn wrap(v: i32, size: usize) -> u8 {
    let s = size as i32;
    (((v % s) + s) % s) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapGroup;

    #[test]
    fn foot_passability() {
        assert_eq!(TileEffect::of(Terrain::Grass), TileEffect::Walk);
        assert_eq!(TileEffect::of(Terrain::Forest), TileEffect::Walk);
        assert_eq!(TileEffect::of(Terrain::Swamp), TileEffect::Walk);
        assert_eq!(TileEffect::of(Terrain::Road), TileEffect::Walk);
        assert_eq!(TileEffect::of(Terrain::Water), TileEffect::Blocked);
        assert_eq!(TileEffect::of(Terrain::Mountain), TileEffect::Blocked);
        assert_eq!(TileEffect::of(Terrain::Wall), TileEffect::Blocked);
        assert_eq!(TileEffect::of(Terrain::Orc), TileEffect::Combat);
        assert_eq!(TileEffect::of(Terrain::Village), TileEffect::Enter);
        assert_eq!(TileEffect::of(Terrain::Moongate), TileEffect::TimeDoor);
        assert_eq!(TileEffect::of(Terrain::Ship), TileEffect::Board);
    }

    #[test]
    fn earth_1990_destinations() {
        let earth = MapId { group: MapGroup::X, number: 20 };
        assert_eq!(enter_destination(earth, Terrain::Village).unwrap().to_string(), "MAPX21");
        assert_eq!(enter_destination(earth, Terrain::Town).unwrap().to_string(), "MAPX22");
        assert_eq!(enter_destination(earth, Terrain::Castle).unwrap().to_string(), "MAPX23");
        assert_eq!(enter_destination(earth, Terrain::Tower).unwrap().to_string(), "MAPX24");
        assert_eq!(enter_destination(earth, Terrain::DungeonEntrance).unwrap().to_string(), "MAPX25");
        assert_eq!(enter_destination(earth, Terrain::Grass), None);
        let pangea = MapId { group: MapGroup::X, number: 00 };
        assert_eq!(enter_destination(pangea, Terrain::Castle).unwrap().to_string(), "MAPX03");
    }

    #[test]
    fn torus_wrap() {
        assert_eq!(wrap(0, 64), 0);
        assert_eq!(wrap(-1, 64), 63);
        assert_eq!(wrap(64, 64), 0);
        assert_eq!(wrap(65, 64), 1);
    }
}
