//! One outdoor turn on a planet map: movement, passability, food and the
//! turn counter. Written from docs/SPEC.md §12.

use crate::map::{MapId, Terrain, WorldMap, MAP_HEIGHT, MAP_WIDTH};
use crate::rules::{enter_destination, wrap, TileEffect, FOOD_PER_TURN};
use crate::save::PlayerRecord;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnKind {
    Move { dx: i32, dy: i32 },
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnResult {
    Moved,
    Passed,
    Blocked,
    /// Stepped toward a creature; combat is not implemented.
    Combat,
    /// Stepped toward a settlement; entry is not implemented.
    Entered {
        dest: MapId,
    },
    /// Stepped toward a time door; travel is not implemented.
    TimeDoor,
    /// Stepped toward a parked transport; boarding is not implemented.
    Board,
    Starved,
    Dead,
}

#[derive(Debug, Clone)]
pub struct OutdoorState {
    pub player: PlayerRecord,
    pub map: WorldMap,
    pub map_id: MapId,
    pub message: String,
    pub turns: u32,
}

impl OutdoorState {
    pub fn new(player: PlayerRecord, map: WorldMap, map_id: MapId) -> Self {
        OutdoorState { player, map, map_id, message: String::new(), turns: 0 }
    }

    pub fn alive(&self) -> bool {
        self.player.hits() > 0 && self.player.food() > 0
    }

    pub fn terrain_at(&self, x: u8, y: u8) -> Terrain {
        self.map.terrain(x as usize, y as usize)
    }

    fn consume_food(&mut self) -> TurnResult {
        self.turns = self.turns.saturating_add(1);
        let food = self.player.food();
        if food <= FOOD_PER_TURN {
            self.player.set_food(0);
            self.message = "You have starved!".into();
            TurnResult::Starved
        } else {
            self.player.set_food(food - FOOD_PER_TURN);
            TurnResult::Passed
        }
    }

    pub fn pass(&mut self) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        self.message.clear();
        self.consume_food()
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        let nx = wrap(self.player.x() as i32 + dx, MAP_WIDTH);
        let ny = wrap(self.player.y() as i32 + dy, MAP_HEIGHT);
        let terrain = self.terrain_at(nx, ny);
        match TileEffect::of(terrain) {
            TileEffect::Walk | TileEffect::Sign => {
                self.player.set_pos(nx, ny);
                let r = self.consume_food();
                if r != TurnResult::Starved {
                    self.message.clear();
                    TurnResult::Moved
                } else {
                    r
                }
            }
            TileEffect::Blocked => {
                self.message = "Invalid move!".into();
                TurnResult::Blocked
            }
            TileEffect::Combat => {
                self.message = "Combat is not implemented yet.".into();
                TurnResult::Combat
            }
            TileEffect::Enter => {
                let dest = enter_destination(self.map_id, terrain).unwrap_or(self.map_id);
                self.message = format!("Entering {dest} is not implemented yet.");
                TurnResult::Entered { dest }
            }
            TileEffect::TimeDoor => {
                self.message = "Time doors are not implemented yet.".into();
                TurnResult::TimeDoor
            }
            TileEffect::Board => {
                self.message = "Boarding is not implemented yet.".into();
                TurnResult::Board
            }
        }
    }

    pub fn apply(&mut self, kind: TurnKind) -> TurnResult {
        match kind {
            TurnKind::Pass => self.pass(),
            TurnKind::Move { dx, dy } => self.try_move(dx, dy),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{MapGroup, MAP_CORE_SIZE};
    use crate::save::off;

    fn grass_world() -> (PlayerRecord, WorldMap) {
        let mut cells = vec![2 * 4; MAP_CORE_SIZE]; // grass
        cells[5 * 64 + 4] = 4 * 4; // mountain at (4,5)
        cells[5 * 64 + 6] = 12 * 4; // orc at (6,5)
        cells[5 * 64 + 7] = 6 * 4; // town at (7,5)
        let map = WorldMap::parse_named(&cells, Some(MapId { group: MapGroup::X, number: 20 })).unwrap();
        let mut p = PlayerRecord::empty();
        p.set_name("Hero");
        p.set_hits(400);
        p.set_food(10);
        p.set_pos(5, 5);
        p.set_byte(off::CLASS, 1);
        (p, map)
    }

    #[test]
    fn walk_block_combat_enter_food_and_wrap() {
        let (p, map) = grass_world();
        let mut st = OutdoorState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        assert_eq!(st.try_move(0, -1), TurnResult::Moved); // to (5,4) grass
        assert_eq!((st.player.x(), st.player.y()), (5, 4));
        assert_eq!(st.player.food(), 9);
        assert_eq!(st.turns, 1);

        st.player.set_pos(5, 5);
        assert_eq!(st.try_move(-1, 0), TurnResult::Blocked); // mountain at (4,5)
        assert_eq!((st.player.x(), st.player.y()), (5, 5));
        assert_eq!(st.player.food(), 9); // no food on a blocked move

        assert_eq!(st.try_move(1, 0), TurnResult::Combat); // orc at (6,5)
        assert_eq!(st.player.x(), 5);

        assert_eq!(st.try_move(2, 0), TurnResult::Entered { dest: MapId { group: MapGroup::X, number: 22 } });
        assert!(st.message.contains("MAPX22"));

        st.player.set_pos(0, 0);
        assert_eq!(st.try_move(-1, 0), TurnResult::Moved);
        assert_eq!(st.player.x(), 63);

        st.player.set_food(1);
        assert_eq!(st.pass(), TurnResult::Starved);
        assert_eq!(st.player.food(), 0);
        assert!(!st.alive());
    }
}
