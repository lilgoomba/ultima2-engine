//! One turn of play: outdoor and town movement, boarding, combat, talking,
//! shops, and dungeon/tower crawling. Written from docs/SPEC.md.

use crate::battle::{self, AttackOutcome, CombatRng, CombatStatus, OverheadRules};
use crate::map::{DungeonCell, DungeonMap, MapId, MapKind, Terrain, WorldMap, DUNGEON_SIDE, MAP_HEIGHT, MAP_WIDTH};
use crate::monsters::MapMonsters;
use crate::rules::{can_step, enter_destination, wrap, TileEffect, TransportKind, FOOT_MOVE_HUNDREDTHS, HORSE_MOVE_HUNDREDTHS, WAIT_HUNDREDTHS};
use crate::save::PlayerRecord;
use crate::shops::{self, ShopKind};
use crate::talk::TalkFile;
use crate::time_doors::TimeDoorTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnKind {
    Move { dx: i32, dy: i32 },
    Pass,
    Wait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingCmd {
    Attack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnResult {
    Moved,
    Passed,
    Blocked,
    /// A creature was struck. `killed` requires damage strictly greater than HP.
    Combat {
        dealt: u8,
        killed: bool,
    },
    /// Caller should load `dest` and call [`PlayState::arrive`] or
    /// [`PlayState::arrive_dungeon`].
    NeedPlace {
        dest: MapId,
    },
    /// Load a validated Earth era, then call `arrive_era`; failed loads must
    /// leave source terrain, position, phase and world cache unchanged.
    NeedEra {
        dest: MapId,
        landing: (u8, u8),
    },
    Boarded(TransportKind),
    Dismounted,
    Talk {
        text: String,
    },
    Shop {
        kind: ShopKind,
    },
    Healed {
        gained: u16,
        cost: u16,
    },
    Bought {
        what: String,
        cost: u16,
    },
    NeedDirection,
    Starved,
    Dead,
}

#[derive(Debug, Clone)]
pub struct PlayState {
    pub player: PlayerRecord,
    pub map: WorldMap,
    pub map_id: MapId,
    pub monsters: MapMonsters,
    pub talk: Option<TalkFile>,
    pub transport: TransportKind,
    pub dungeon: Option<DungeonMap>,
    pub dungeon_level: u8,
    pub message: String,
    pub turns: u32,
    pub pending: Option<PendingCmd>,
    /// Planet map set aside while the party is inside a settlement or dungeon.
    pub overworld_stash: Option<(MapId, WorldMap, MapMonsters)>,
    /// Return coordinates are transient DS:5A/5B in the original. The file
    /// offsets 0x24/0x25 also hold the current position at an outdoor save;
    /// keep a separate copy while interior movement updates player.x/y.
    pub return_position: Option<(u8, u8)>,
    pub time_doors: Option<TimeDoorTable>,
    /// Departed outdoor worlds, with their mutations; current world is separate.
    pub visited_worlds: Vec<(MapId, WorldMap, MapMonsters)>,
    pub combat_rules: Option<OverheadRules>,
    pub combat_rng: CombatRng,
    pub combat_status: CombatStatus,
    pub movement_phase: bool,
    /// Death is a subtraction borrow, not simply a zero hit-point balance.
    pub game_over: bool,
}

/// Historical name used by the first outdoor-movement milestone.
pub type OutdoorState = PlayState;

impl PlayState {
    pub fn new(player: PlayerRecord, map: WorldMap, map_id: MapId) -> Self {
        PlayState {
            map,
            map_id,
            monsters: MapMonsters::empty(),
            talk: None,
            transport: player.transport().unwrap_or(TransportKind::Foot),
            player,
            dungeon: None,
            dungeon_level: 0,
            message: String::new(),
            turns: 0,
            pending: None,
            overworld_stash: None,
            return_position: None,
            time_doors: None,
            visited_worlds: Vec::new(),
            combat_rules: None,
            combat_rng: CombatRng::from_clock(),
            combat_status: CombatStatus::default(),
            movement_phase: false,
            game_over: false,
        }
    }

    pub fn enable_time_doors(&mut self, table: TimeDoorTable) -> crate::error::Result<()> {
        table.validate_phase(&self.player)?;
        self.time_doors = Some(table);
        Ok(())
    }

    /// Caller invokes once after resolving a completed command, never for an
    /// intermediate prompt or failed world load. The binary owns this boundary.
    pub fn finish_turn(&mut self) {
        if !self.alive() || self.in_dungeon() {
            return;
        }
        if let Some(rules) = &self.combat_rules {
            let report = battle::monsters_turn(
                &mut battle::Battlefield { player: &mut self.player, map: &mut self.map, monsters: &mut self.monsters, id: self.map_id },
                self.transport,
                self.movement_phase,
                &mut self.combat_status,
                rules,
                &mut self.combat_rng,
            );
            if report.died {
                self.game_over = true;
                self.message = "You have died!".into();
                return;
            }
            if report.damage != 0 {
                self.message.push_str(&format!("  Enemy damage: {}", report.damage));
            }
            for event in report.events {
                self.message.push_str(&format!("  {event}"));
            }
        }
        if self.outdoors() {
            if let Some(table) = &self.time_doors {
                table.advance(&mut self.player, self.map_id, &mut self.map);
            }
        }
        self.combat_status.tick();
    }

    /// Food on the verified walking/horse/taxi door-entry path.
    pub fn pay_door_food(&mut self) -> TurnResult {
        self.consume_food(if self.transport == TransportKind::Foot { FOOT_MOVE_HUNDREDTHS } else { HORSE_MOVE_HUNDREDTHS })
    }

    /// Commit a successfully loaded era transition. Restore source terrain
    /// before caching it, preserve craft, and do not create an arrival door.
    pub fn arrive_era(&mut self, dest: MapId, landing: (u8, u8), map: WorldMap, monsters: MapMonsters) {
        if let Some(table) = &self.time_doors {
            table.close(&self.player, self.map_id, &mut self.map);
        }
        self.visited_worlds.retain(|(id, _, _)| *id != dest && *id != self.map_id);
        self.visited_worlds.push((self.map_id, std::mem::replace(&mut self.map, map), std::mem::replace(&mut self.monsters, monsters)));
        self.map_id = dest;
        self.player.set_map_id(dest).expect("validated era destination");
        self.player.set_pos(landing.0, landing.1);
        self.player.set_transport(self.transport);
        self.talk = None;
        self.pending = None;
        self.return_position = None;
        self.overworld_stash = None;
        self.message = format!("Time door — {dest}");
    }

    pub fn in_dungeon(&self) -> bool {
        self.dungeon.is_some()
    }

    pub fn outdoors(&self) -> bool {
        !self.in_dungeon() && self.map_id.kind() == Some(MapKind::Planet)
    }

    pub fn alive(&self) -> bool {
        !self.game_over
    }

    pub fn actor_tile(&self) -> u8 {
        self.transport.tile_id().unwrap_or_else(|| self.player.actor_tile())
    }

    pub fn terrain_at(&self, x: u8, y: u8) -> Terrain {
        self.map.terrain(x as usize, y as usize)
    }

    fn consume_food(&mut self, hundredths: u32) -> TurnResult {
        self.turns = self.turns.saturating_add(1);
        let food = self.player.food_hundredths();
        // The original starves on subtraction borrow, not merely when the
        // displayed integer reaches zero. A balance of exactly zero remains
        // alive until the next positive cost cannot be paid.
        if food < hundredths {
            self.player.set_food_hundredths(0);
            self.player.set_hits(0);
            self.player.set_gold(0);
            self.player.set_experience(0);
            self.game_over = true;
            self.message = "You have starved!".into();
            TurnResult::Starved
        } else {
            self.player.set_food_hundredths(food - hundredths);
            TurnResult::Passed
        }
    }

    /// Resolve one modal numeric equipment choice. Ignored input costs no turn;
    /// the binary invokes finish_turn once after displaying a completed result.
    pub fn select_equipment(&mut self, kind: crate::equipment::EquipmentKind, key: u8) -> Option<crate::equipment::Selection> {
        if !self.alive() {
            return None;
        }
        let selection = crate::equipment::select(&mut self.player, kind, key)?;
        self.pending = None;
        self.movement_phase = false;
        self.consume_food(0);
        Some(selection)
    }

    /// P is a command that passes without food cost on an overhead map.
    pub fn pass(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        if self.combat_status.sleep != 0 {
            return TurnResult::Passed;
        }
        self.consume_food(if self.in_dungeon() { WAIT_HUNDREDTHS } else { 0 })
    }

    /// Space (and idle timeout in the original) subtracts ten hundredths.
    pub fn wait(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        if self.combat_status.sleep != 0 {
            return TurnResult::Passed;
        }
        self.consume_food(WAIT_HUNDREDTHS)
    }

    fn movement_cost(&self) -> u32 {
        if self.in_dungeon() {
            WAIT_HUNDREDTHS
        } else {
            match self.transport {
                TransportKind::Foot => FOOT_MOVE_HUNDREDTHS,
                TransportKind::Horse => HORSE_MOVE_HUNDREDTHS,
                TransportKind::Ship | TransportKind::Plane | TransportKind::Rocket => 0,
            }
        }
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        self.pending = None;
        if self.combat_status.sleep != 0 {
            self.message = "Asleep".into();
            return TurnResult::Passed;
        }
        if self.combat_status.legs != 0 {
            self.message = "Legs paralyzed!".into();
            return TurnResult::Blocked;
        }
        if self.in_dungeon() {
            return self.move_dungeon(dx, dy);
        }
        let width = if self.outdoors() { MAP_WIDTH } else { MAP_WIDTH };
        let (nx, ny, off_map) = if self.outdoors() {
            (wrap(self.player.x() as i32 + dx, MAP_WIDTH), wrap(self.player.y() as i32 + dy, MAP_HEIGHT), false)
        } else {
            let tx = self.player.x() as i32 + dx;
            let ty = self.player.y() as i32 + dy;
            if tx < 0 || ty < 0 || tx >= MAP_WIDTH as i32 || ty >= MAP_HEIGHT as i32 {
                (0, 0, true)
            } else {
                (tx as u8, ty as u8, false)
            }
        };
        let _ = width;
        if off_map {
            // Walking off a settlement returns to the planet.
            if self.map_id.kind() == Some(MapKind::Town) {
                let dest = self.map_id.planet();
                self.message = format!("Leaving {dest}");
                return TurnResult::NeedPlace { dest };
            }
            self.message = "Invalid move!".into();
            return TurnResult::Blocked;
        }
        let terrain = self.terrain_at(nx, ny);
        if terrain == Terrain::Moongate {
            // Only the phase-selected, occupied map door can trigger travel.
            if self.outdoors() && self.player.byte(crate::save::off::PLANET_STATE) == 0 && matches!(self.transport, TransportKind::Foot | TransportKind::Horse | TransportKind::Plane) {
                if let Some(table) = &self.time_doors {
                    let slot = self.player.byte(crate::save::off::DOOR_INDEX) / 2;
                    if table.position(self.map_id, slot) == Some((nx, ny)) {
                        if let Some((dest, landing)) = table.destination(self.map_id, slot) {
                            // Charge only after caller has successfully loaded the world.
                            return TurnResult::NeedEra { dest, landing };
                        }
                    }
                }
            }
            self.message = "Invalid move!".into();
            return TurnResult::Blocked;
        }
        let effect = TileEffect::of(terrain);
        if matches!(effect, TileEffect::Combat | TileEffect::Npc) && !matches!(self.transport, TransportKind::Plane | TransportKind::Ship) {
            self.message = "Invalid move! Use A then a direction to attack.".into();
            return TurnResult::Blocked;
        }
        if !can_step(terrain, self.transport) {
            self.message = "Invalid move!".into();
            return TurnResult::Blocked;
        }
        self.player.set_pos(nx, ny);
        let r = self.consume_food(self.movement_cost());
        if r == TurnResult::Starved {
            r
        } else {
            self.movement_phase = !self.movement_phase;
            self.message.clear();
            TurnResult::Moved
        }
    }

    pub fn apply(&mut self, kind: TurnKind) -> TurnResult {
        match kind {
            TurnKind::Pass => self.pass(),
            TurnKind::Wait => self.wait(),
            TurnKind::Move { dx, dy } => self.try_move(dx, dy),
        }
    }

    /// E)nter settlements and dungeons. Time doors trigger on movement, not E.
    pub fn enter(&mut self) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        if self.transport != TransportKind::Foot {
            self.message = "Only on foot!".into();
            return TurnResult::Blocked;
        }
        if self.in_dungeon() {
            self.message = "what?".into();
            return TurnResult::Blocked;
        }
        let terrain = self.terrain_at(self.player.x(), self.player.y());
        if let Some(dest) = enter_destination(self.map_id, terrain) {
            self.return_position = Some((self.player.x(), self.player.y()));
            if self.outdoors() {
                self.overworld_stash = Some((self.map_id, self.map.clone(), self.monsters.clone()));
            }
            self.message = format!("Entering {dest}");
            TurnResult::NeedPlace { dest }
        } else if self.map_id.kind() == Some(MapKind::Town) {
            // E on an edge door / road also leaves a walled town.
            let x = self.player.x();
            let y = self.player.y();
            let edge = x == 0 || y == 0 || x == 63 || y == 63;
            if edge && matches!(terrain, Terrain::DoorOrI | Terrain::Road | Terrain::Grass | Terrain::Empty) {
                let dest = self.map_id.planet();
                self.message = format!("Leaving {dest}");
                return TurnResult::NeedPlace { dest };
            }
            self.message = "what?".into();
            TurnResult::Blocked
        } else {
            self.message = "what?".into();
            TurnResult::Blocked
        }
    }

    /// Load an overhead destination (town/castle/planet).
    pub fn arrive(&mut self, dest: MapId, map: WorldMap, monsters: MapMonsters, talk: Option<TalkFile>) {
        self.talk = talk;
        self.dungeon = None;
        self.pending = None;
        if dest.kind() == Some(MapKind::Planet) {
            if let Some((id, stashed, stashed_mon)) = self.overworld_stash.take() {
                if id == dest {
                    self.map = stashed;
                    self.monsters = stashed_mon;
                    self.map_id = dest;
                    if let Some((wx, wy)) = self.return_position.take() {
                        self.player.set_pos(wx, wy);
                    }
                    self.message = format!("{}", dest);
                    return;
                }
                self.overworld_stash = Some((id, stashed, stashed_mon));
            }
            self.map = map;
            self.map_id = dest;
            self.monsters = monsters;
            if let Some((wx, wy)) = self.return_position.take() {
                self.player.set_pos(wx, wy);
            }
        } else {
            self.map = map;
            self.map_id = dest;
            self.monsters = monsters;
            let (x, y) = entry_square(&self.map);
            self.player.set_pos(x, y);
        }
        self.message = format!("{}", dest);
    }

    /// Load a dungeon or tower; the party appears on the surface-most ladder.
    pub fn arrive_dungeon(&mut self, dest: MapId, dungeon: DungeonMap) {
        let entry = if dest.kind() == Some(MapKind::Dungeon) {
            dungeon.find_cell(0, DungeonCell::LadderUp).or_else(|| dungeon.find_cell(0, DungeonCell::LadderBoth))
        } else {
            dungeon.find_cell(0, DungeonCell::LadderDown).or_else(|| dungeon.find_cell(0, DungeonCell::LadderBoth))
        };
        let (x, y) = entry.unwrap_or((1, 1));
        self.dungeon = Some(dungeon);
        self.dungeon_level = 0;
        self.map_id = dest;
        self.player.set_pos(x, y);
        self.pending = None;
        self.message = format!("{}", dest);
    }

    pub fn board(&mut self) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        if self.transport != TransportKind::Foot {
            self.message = "Think again".into();
            return TurnResult::Blocked;
        }
        let (px, py) = (self.player.x(), self.player.y());
        let mut found = None;
        for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let x = px as i32 + dx;
            let y = py as i32 + dy;
            if x < 0 || y < 0 || x >= MAP_WIDTH as i32 || y >= MAP_HEIGHT as i32 {
                continue;
            }
            let t = self.terrain_at(x as u8, y as u8);
            if let Some(kind) = TransportKind::from_terrain(t) {
                found = Some((x as u8, y as u8, kind));
                break;
            }
        }
        let Some((x, y, kind)) = found else {
            self.message = "Board what?".into();
            return TurnResult::Blocked;
        };
        // Step onto the craft if we boarded from an adjacent square.
        if (x, y) != (px, py) {
            self.player.set_pos(x, y);
        }
        self.transport = kind;
        self.message = match kind {
            TransportKind::Horse => "Horse".into(),
            TransportKind::Ship => "Ship".into(),
            TransportKind::Plane => "Plane".into(),
            TransportKind::Rocket => "Rocket".into(),
            TransportKind::Foot => String::new(),
        };
        TurnResult::Boarded(kind)
    }

    /// X-it: leave the current craft on this cell (or the nearest water
    /// for a ship if we can step onto adjacent land).
    pub fn exit_craft(&mut self) -> TurnResult {
        if self.transport == TransportKind::Foot {
            self.message = "X-it what?".into();
            return TurnResult::Blocked;
        }
        let (px, py) = (self.player.x(), self.player.y());
        if self.transport == TransportKind::Ship {
            let mut land = None;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let x = px as i32 + dx;
                let y = py as i32 + dy;
                if x < 0 || y < 0 || x >= MAP_WIDTH as i32 || y >= MAP_HEIGHT as i32 {
                    continue;
                }
                let t = self.terrain_at(x as u8, y as u8);
                if can_step(t, TransportKind::Foot) {
                    land = Some((x as u8, y as u8));
                    break;
                }
            }
            let Some((lx, ly)) = land else {
                self.message = "Think again".into();
                return TurnResult::Blocked;
            };
            if let Some(tile) = self.transport.tile_id() {
                self.map.set_cell(px as usize, py as usize, tile * 4);
            }
            self.player.set_pos(lx, ly);
        } else if let Some(tile) = self.transport.tile_id() {
            self.map.set_cell(px as usize, py as usize, tile * 4);
        }
        self.transport = TransportKind::Foot;
        self.message = "X-it".into();
        TurnResult::Dismounted
    }

    pub fn start_attack(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.movement_phase = false;
        if self.combat_status.arms != 0 {
            self.message = "Arms paralyzed!".into();
            return TurnResult::Blocked;
        }
        if self.combat_status.sleep != 0 {
            self.message = "Asleep".into();
            return TurnResult::Passed;
        }
        self.pending = Some(PendingCmd::Attack);
        self.message = "Attack--".into();
        TurnResult::NeedDirection
    }

    pub fn direction(&mut self, dx: i32, dy: i32) -> TurnResult {
        match self.pending.take() {
            Some(PendingCmd::Attack) => {
                if self.in_dungeon() {
                    self.message = "No foe there.".into();
                    return TurnResult::Blocked;
                }
                self.attack_at(self.player.x() as i32 + dx, self.player.y() as i32 + dy)
            }
            None => self.try_move(dx, dy),
        }
    }

    fn attack_at(&mut self, x: i32, y: i32) -> TurnResult {
        match battle::attack(&mut battle::Battlefield { player: &mut self.player, map: &mut self.map, monsters: &mut self.monsters, id: self.map_id }, x, y, &mut self.combat_rng) {
            AttackOutcome::Miss => {
                self.message = "Attack--Miss".into();
                TurnResult::Combat { dealt: 0, killed: false }
            }
            AttackOutcome::UnsupportedMinax => {
                self.message = "Minax encounter is not implemented.".into();
                TurnResult::Blocked
            }
            AttackOutcome::Hit { damage, killed, gold, experience } => {
                self.message = if killed { format!("Killed--Gold+{gold} Exp.+{experience}") } else { format!("Hit! ({damage})") };
                TurnResult::Combat { dealt: damage, killed }
            }
        }
    }

    /// T)ransact with an adjacent (or current) NPC or shopkeeper.
    pub fn transact(&mut self) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        let (px, py) = (self.player.x() as i32, self.player.y() as i32);
        let mut target = None;
        for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let x = px + dx;
            let y = py + dy;
            if x < 0 || y < 0 || x >= MAP_WIDTH as i32 || y >= MAP_HEIGHT as i32 {
                continue;
            }
            let t = self.terrain_at(x as u8, y as u8);
            if matches!(t, Terrain::Shopkeep | Terrain::Jester | Terrain::King | Terrain::Guard | Terrain::Fighter | Terrain::Cleric | Terrain::Mage | Terrain::Thief) {
                target = Some((x as u8, y as u8, t));
                if !matches!(t, Terrain::Guard) {
                    break;
                }
            }
        }
        let Some((x, y, t)) = target else {
            self.message = "Transact-".into();
            return TurnResult::Blocked;
        };
        if t == Terrain::King {
            return self.heal_at_king();
        }
        if t == Terrain::Shopkeep {
            if let Some(kind) = shops::shop_kind_at(&self.map, x as usize, y as usize) {
                self.message = format!("{} Shoppe", kind.label());
                return TurnResult::Shop { kind };
            }
        }
        let text = self.dialogue_for(x, y);
        self.message = text.clone();
        TurnResult::Talk { text }
    }

    fn dialogue_for(&self, x: u8, y: u8) -> String {
        let slot = (0..32).find(|&i| {
            let s = self.monsters.slot(i);
            s.is_occupied() && s.x == x && s.y == y
        });
        if let (Some(talk), Some(i)) = (self.talk.as_ref(), slot) {
            if !talk.dialogues.is_empty() {
                let d = &talk.dialogues[i % talk.dialogues.len()];
                return d.rows().join(" ");
            }
        }
        if let Some(talk) = self.talk.as_ref() {
            if let Some(d) = talk.dialogues.first() {
                return d.rows().join(" ");
            }
        }
        "They have nothing to say.".into()
    }

    fn heal_at_king(&mut self) -> TurnResult {
        const COST: u16 = 50;
        const GAIN: u16 = 150;
        if self.player.gold() < COST {
            self.message = "Not enough gold.".into();
            return TurnResult::Blocked;
        }
        self.player.set_gold(self.player.gold() - COST);
        self.player.set_hits(self.player.hits().saturating_add(GAIN));
        self.message = format!("The king heals you (+{GAIN} hits, -{COST} gold)");
        TurnResult::Healed { gained: GAIN, cost: COST }
    }

    pub fn buy(&mut self, kind: ShopKind, choice: usize) -> TurnResult {
        let cha = self.player.charisma();
        let int = self.player.intelligence();
        match kind {
            ShopKind::Food => {
                let cost = shops::food_price(cha, int);
                if self.player.gold() < cost {
                    self.message = "Not enough gold.".into();
                    return TurnResult::Blocked;
                }
                self.player.set_gold(self.player.gold() - cost);
                self.player.set_food(self.player.food().saturating_add(100));
                self.message = format!("Food +100 (-{cost} gold)");
                TurnResult::Bought { what: "food".into(), cost }
            }
            ShopKind::Weapons => {
                let Some(cost) = shops::weapon_price(choice, cha, int) else {
                    self.message = "No such weapon.".into();
                    return TurnResult::Blocked;
                };
                if self.player.gold() < cost {
                    self.message = "Not enough gold.".into();
                    return TurnResult::Blocked;
                }
                self.player.set_gold(self.player.gold() - cost);
                let i = choice - 1;
                self.player.set_weapon(i, self.player.weapon(i).saturating_add(1));
                self.message = format!("Bought weapon {choice} (-{cost} gold)");
                TurnResult::Bought { what: format!("weapon {choice}"), cost }
            }
            ShopKind::Armour => {
                let Some(cost) = shops::armor_price(choice, cha, int) else {
                    self.message = "No such armour.".into();
                    return TurnResult::Blocked;
                };
                if self.player.gold() < cost {
                    self.message = "Not enough gold.".into();
                    return TurnResult::Blocked;
                }
                self.player.set_gold(self.player.gold() - cost);
                let i = choice - 1;
                self.player.set_armor(i, self.player.armor(i).saturating_add(1));
                self.message = format!("Bought armour {choice} (-{cost} gold)");
                TurnResult::Bought { what: format!("armour {choice}"), cost }
            }
            ShopKind::Spells => {
                let Some(cost) = shops::spell_price(choice, cha, int) else {
                    self.message = "No such spell.".into();
                    return TurnResult::Blocked;
                };
                if self.player.gold() < cost {
                    self.message = "Not enough gold.".into();
                    return TurnResult::Blocked;
                }
                self.player.set_gold(self.player.gold() - cost);
                let i = choice - 1;
                self.player.set_spell(i, self.player.spell(i).saturating_add(5));
                self.message = format!("Bought 5 of spell {choice} (-{cost} gold)");
                TurnResult::Bought { what: format!("spell {choice}"), cost }
            }
            ShopKind::Transport => {
                let cost = shops::horse_price(cha, int);
                if self.player.gold() < cost {
                    self.message = "Not enough gold.".into();
                    return TurnResult::Blocked;
                }
                self.player.set_gold(self.player.gold() - cost);
                self.transport = TransportKind::Horse;
                self.message = format!("Bought a horse (-{cost} gold)");
                TurnResult::Bought { what: "horse".into(), cost }
            }
            ShopKind::Pub | ShopKind::Oracle | ShopKind::Hotel => {
                self.message = format!("{}: not implemented yet.", kind.label());
                TurnResult::Blocked
            }
        }
    }

    fn move_dungeon(&mut self, dx: i32, dy: i32) -> TurnResult {
        let x = self.player.x() as i32 + dx;
        let y = self.player.y() as i32 + dy;
        if x < 0 || y < 0 || x >= DUNGEON_SIDE as i32 || y >= DUNGEON_SIDE as i32 {
            self.message = "Invalid move!".into();
            return TurnResult::Blocked;
        }
        let Some(d) = self.dungeon.as_ref() else {
            return TurnResult::Blocked;
        };
        let cell = d.kind_at(self.dungeon_level as usize, x as usize, y as usize);
        match cell {
            DungeonCell::Wall => {
                self.message = "Invalid move!".into();
                TurnResult::Blocked
            }
            DungeonCell::SecretDoor
            | DungeonCell::Door
            | DungeonCell::Floor
            | DungeonCell::Chest
            | DungeonCell::LadderUp
            | DungeonCell::LadderDown
            | DungeonCell::LadderBoth
            | DungeonCell::Other(_) => {
                self.player.set_pos(x as u8, y as u8);
                let r = self.consume_food(self.movement_cost());
                if r == TurnResult::Starved {
                    r
                } else {
                    self.message.clear();
                    TurnResult::Moved
                }
            }
        }
    }

    /// K)limb a ladder (up, toward the surface in a dungeon).
    pub fn climb(&mut self) -> TurnResult {
        self.use_ladder(true)
    }

    /// D)escend a ladder.
    pub fn descend(&mut self) -> TurnResult {
        self.use_ladder(false)
    }

    fn use_ladder(&mut self, up: bool) -> TurnResult {
        let Some(d) = self.dungeon.as_ref() else {
            self.message = if up { "Klimb what?" } else { "Descend what?" }.into();
            return TurnResult::Blocked;
        };
        let cell = d.kind_at(self.dungeon_level as usize, self.player.x() as usize, self.player.y() as usize);
        let can_up = matches!(cell, DungeonCell::LadderUp | DungeonCell::LadderBoth);
        let can_down = matches!(cell, DungeonCell::LadderDown | DungeonCell::LadderBoth);
        if up && can_up {
            if self.dungeon_level == 0 && self.map_id.kind() == Some(MapKind::Dungeon) {
                let dest = self.map_id.planet();
                self.message = format!("Leaving {dest}");
                return TurnResult::NeedPlace { dest };
            }
            if self.dungeon_level > 0 {
                self.dungeon_level -= 1;
                self.message = format!("Level {}", self.dungeon_level);
                return self.consume_food(self.movement_cost());
            }
        }
        if !up && can_down {
            if self.dungeon_level == 0 && self.map_id.kind() == Some(MapKind::Tower) {
                let dest = self.map_id.planet();
                self.message = format!("Leaving {dest}");
                return TurnResult::NeedPlace { dest };
            }
            if (self.dungeon_level as usize) + 1 < d.level_count() {
                self.dungeon_level += 1;
                self.message = format!("Level {}", self.dungeon_level);
                return self.consume_food(self.movement_cost());
            }
        }
        self.message = "what?".into();
        TurnResult::Blocked
    }

    /// G)et a chest on the current dungeon cell.
    pub fn get_chest(&mut self) -> TurnResult {
        let Some(d) = self.dungeon.as_mut() else {
            self.message = "Get what?".into();
            return TurnResult::Blocked;
        };
        let lv = self.dungeon_level as usize;
        let (x, y) = (self.player.x() as usize, self.player.y() as usize);
        if d.kind_at(lv, x, y) != DungeonCell::Chest {
            self.message = "Get what?".into();
            return TurnResult::Blocked;
        }
        d.set_cell(lv, x, y, 0x00);
        let gold = 20u16;
        self.player.set_gold(self.player.gold().saturating_add(gold));
        self.message = format!("Gold+{gold}");
        TurnResult::Bought { what: "chest".into(), cost: 0 }
    }
}

/// Original E)nter village/town/castle routines all set DS:0/1 to (31,62).
fn entry_square(_map: &WorldMap) -> (u8, u8) {
    (31, 62)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{MapGroup, MAP_CORE_SIZE};
    use crate::monsters::MonsterSlot;
    use crate::save::off;

    fn grass_world() -> (PlayerRecord, WorldMap) {
        let mut cells = vec![2 * 4; MAP_CORE_SIZE]; // grass
        cells[5 * 64 + 4] = 4 * 4; // mountain at (4,5)
        cells[5 * 64 + 6] = 12 * 4; // orc at (6,5)
        cells[5 * 64 + 7] = 6 * 4; // town at (7,5)
        cells[5 * 64 + 8] = 18 * 4; // ship at (8,5)
        cells[6 * 64 + 8] = 0; // water at (8,6) so the ship has sea
        let map = WorldMap::parse_named(&cells, Some(MapId { group: MapGroup::X, number: 20 })).unwrap();
        let mut p = PlayerRecord::empty();
        p.set_name("Hero");
        p.set_hits(400);
        p.set_food(10);
        p.set_gold(200);
        p.set_pos(5, 5);
        p.set_byte(off::CLASS, 1);
        p.set_byte(off::STR, 40);
        p.set_byte(off::READY_WEAPON, 3);
        (p, map)
    }

    #[test]
    fn walk_block_enter_food_and_wrap() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        assert_eq!(st.try_move(0, -1), TurnResult::Moved); // to (5,4) grass
        assert_eq!((st.player.x(), st.player.y()), (5, 4));
        assert_eq!(st.player.food_hundredths(), 981);
        assert_eq!(st.turns, 1);

        st.player.set_pos(5, 5);
        assert_eq!(st.try_move(-1, 0), TurnResult::Blocked); // mountain at (4,5)
        assert_eq!((st.player.x(), st.player.y()), (5, 5));
        assert_eq!(st.player.food_hundredths(), 981);

        // Walking onto the town icon is allowed; E)nter requests the interior.
        assert_eq!(st.try_move(2, 0), TurnResult::Moved);
        assert_eq!((st.player.x(), st.player.y()), (7, 5));
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: MapId { group: MapGroup::X, number: 22 } });
        assert!(st.message.contains("MAPX22"));
        assert_eq!(st.return_position, Some((7, 5)));

        st.player.set_pos(0, 0);
        assert_eq!(st.try_move(-1, 0), TurnResult::Moved);
        assert_eq!(st.player.x(), 63);

        st.player.set_food_hundredths(9);
        assert_eq!(st.wait(), TurnResult::Starved);
        assert_eq!(st.player.food(), 0);
        assert!(!st.alive());
    }

    #[test]
    fn combat_kills_and_restores_terrain() {
        let (mut p, map) = grass_world();
        p.set_byte(off::AGI, 0x99);
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        let mut mon = MapMonsters::empty();
        mon.set_slot(1, MonsterSlot { x: 6, y: 5, hits: 4, cell: 12 * 4, terrain: 2 * 4 });
        st.monsters = mon;
        assert_eq!(st.try_move(1, 0), TurnResult::Blocked); // no automatic bump attack
        assert_eq!(st.start_attack(), TurnResult::NeedDirection);
        let r = st.direction(1, 0);
        match r {
            TurnResult::Combat { killed, .. } => assert!(killed, "{r:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(st.terrain_at(6, 5), Terrain::Grass);
        assert!(!st.monsters.slot(1).is_occupied());
        assert!(st.player.gold() > 200);
        assert!(st.player.experience() > 0);
    }

    #[test]
    fn board_ship_and_sail() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.player.set_pos(7, 5); // next to the ship at (8,5)
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Ship));
        assert_eq!(st.transport, TransportKind::Ship);
        assert_eq!((st.player.x(), st.player.y()), (8, 5));
        // sail south onto water
        assert_eq!(st.try_move(0, 1), TurnResult::Moved);
        assert_eq!((st.player.x(), st.player.y()), (8, 6));
        // food is not eaten at sea
        assert_eq!(st.player.food(), 10);
        // X-it back onto land to the west (town at 7,5 is standable; from 8,6 west is (7,6) grass)
        st.player.set_pos(8, 5);
        assert_eq!(st.exit_craft(), TurnResult::Dismounted);
        assert_eq!(st.transport, TransportKind::Foot);
        assert_eq!(st.terrain_at(8, 5), Terrain::Ship);
    }

    #[test]
    fn enter_requires_foot() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.player.set_pos(7, 5);
        st.transport = TransportKind::Horse;
        assert_eq!(st.enter(), TurnResult::Blocked);
        assert!(st.message.contains("foot"));
    }

    #[test]
    fn shop_buy_food() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.player.set_byte(off::CHA, 10);
        st.player.set_byte(off::INT, 10);
        let before = st.player.food();
        let gold = st.player.gold();
        assert_eq!(st.buy(ShopKind::Food, 1), TurnResult::Bought { what: "food".into(), cost: 52 });
        assert_eq!(st.player.food(), before + 100);
        assert_eq!(st.player.gold(), gold - 52);
    }

    #[test]
    fn dungeon_climb_and_chest() {
        use crate::map::{DungeonMap, MAP_CORE_SIZE as SZ};
        let mut data = vec![0u8; SZ];
        data[1] = 0x10; // ladder up at (1,0) level 0
        data[2] = 0x20; // ladder down at (2,0)
        data[3] = 0x40; // chest at (3,0)
        data[4] = 0x80; // wall at (4,0)
        data[256 + 2] = 0x00; // floor at level 1 (2,0)
        let d = DungeonMap::parse_named(&data, MapId::parse("MAPX25")).unwrap();
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.arrive_dungeon(MapId { group: MapGroup::X, number: 25 }, d);
        assert_eq!((st.player.x(), st.player.y()), (1, 0)); // spawned on ladder up
                                                            // walk to chest
        st.player.set_pos(3, 0);
        let gold = st.player.gold();
        assert!(matches!(st.get_chest(), TurnResult::Bought { .. }));
        assert_eq!(st.player.gold(), gold + 20);
        // wall blocks
        st.player.set_pos(3, 0);
        assert_eq!(st.try_move(1, 0), TurnResult::Blocked);
        // climb the surface ladder to leave
        st.player.set_pos(1, 0);
        assert_eq!(st.climb(), TurnResult::NeedPlace { dest: MapId { group: MapGroup::X, number: 20 } });
    }

    #[test]
    fn town_off_map_returns_home() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 22 });
        st.player.set_pos(0, 5);
        match st.try_move(-1, 0) {
            TurnResult::NeedPlace { dest } => assert_eq!(dest, MapId { group: MapGroup::X, number: 20 }),
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn fractional_food_carries_and_pass_differs_from_wait() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId::parse("MAPX20").unwrap());
        st.player.set_pos(10, 10);
        st.player.set_food_hundredths(100);
        assert_eq!(st.pass(), TurnResult::Passed);
        assert_eq!(st.player.food_hundredths(), 100);
        assert_eq!(st.try_move(1, 0), TurnResult::Moved);
        assert_eq!(st.player.food_hundredths(), 81);
        assert_eq!(st.wait(), TurnResult::Passed);
        assert_eq!(st.player.food_hundredths(), 71);
        st.transport = TransportKind::Horse;
        assert_eq!(st.try_move(1, 0), TurnResult::Moved);
        assert_eq!(st.player.food_hundredths(), 33);
        st.player.set_food_hundredths(10);
        assert_eq!(st.wait(), TurnResult::Passed); // exact zero is not a subtraction borrow
        assert!(st.alive());
        assert_eq!(st.wait(), TurnResult::Starved);
        assert_eq!(st.player.hits(), 0);
    }

    #[test]
    fn settlement_round_trip_preserves_planet_and_unknown_player_bytes() {
        let (p, map) = grass_world();
        let id = MapId::parse("MAPX20").unwrap();
        let mut st = PlayState::new(p, map.clone(), id);
        st.player.raw[0x5A] = 0xAB;
        st.player.set_pos(7, 5);
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: MapId::parse("MAPX22").unwrap() });
        st.arrive(MapId::parse("MAPX22").unwrap(), map.clone(), MapMonsters::empty(), None);
        assert_eq!((st.player.x(), st.player.y()), (31, 62));
        st.player.set_pos(20, 20); // interior walking must not overwrite outdoor return position
        st.arrive(id, map, MapMonsters::empty(), None);
        assert_eq!((st.player.x(), st.player.y()), (7, 5));
        assert_eq!(st.player.raw[0x5A], 0xAB);
        assert!(st.return_position.is_none());
    }
    fn enable_synthetic_combat(st: &mut PlayState) {
        st.combat_rules = Some(OverheadRules { spawns: [battle::SpawnRule { terrain: 255, cell: 48, hits: 16 }; 9] });
        st.combat_rng = CombatRng { state: [0, 0, 0, 55, 0, 199] };
    }
    #[test]
    fn overhead_turns_advance_ai_on_pass_and_statuses_block_only_verified_actions() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        enable_synthetic_combat(&mut st);
        st.monsters.set_slot(31, MonsterSlot { x: 8, y: 4, hits: 64, cell: 48, terrain: 8 });
        st.map.set_cell(8, 4, 48);
        st.pass();
        st.finish_turn();
        assert_eq!((st.monsters.slot(31).x, st.monsters.slot(31).y), (7, 4)); // town and ship block the diagonal/Y attempts
        st.combat_status.legs = 2;
        let before = st.player.food_hundredths();
        assert_eq!(st.try_move(0, -1), TurnResult::Blocked);
        st.finish_turn();
        assert_eq!(st.combat_status.legs, 1);
        assert_eq!(st.player.food_hundredths(), before);
        st.combat_status.arms = 2;
        assert_eq!(st.start_attack(), TurnResult::Blocked);
        st.finish_turn();
        assert_eq!(st.combat_status.arms, 1);
        assert!(st.pending.is_none());
    }
    #[test]
    fn exact_zero_hits_survives_until_borrow_and_combat_death_clears_resources() {
        let (mut p, mut map) = grass_world();
        p.set_pos(10, 10);
        p.set_hits(9999);
        map.set_cell(11, 10, 48);
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        enable_synthetic_combat(&mut st);
        st.monsters.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 16, cell: 48, terrain: 8 });
        let mut trial = st.clone();
        trial.finish_turn();
        let damage = 9999 - trial.player.hits();
        assert!(damage > 0);
        st.player.set_hits(damage);
        st.finish_turn();
        assert_eq!(st.player.hits(), 0);
        assert!(st.alive());
        st.combat_rng = CombatRng { state: [0, 0, 0, 55, 0, 199] };
        st.finish_turn();
        assert!(!st.alive());
        assert_eq!(st.message, "You have died!");
        assert_eq!((st.player.food(), st.player.gold(), st.player.experience()), (0, 0, 0));
    }
    #[test]
    fn monster_moves_before_door_rotation_and_suppresses_opening() {
        let (mut p, mut map) = grass_world();
        let id = MapId { group: MapGroup::X, number: 20 };
        let data: Vec<_> = (0..5).flat_map(|e| (0..4).flat_map(move |s| [10 + s * 3, 10 + e * 3])).collect();
        let table = TimeDoorTable::parse(&data).unwrap();
        let (x, y) = table.position(id, 1).unwrap();
        p.set_pos(x + 1, y);
        p.set_byte(off::DOOR_COUNTDOWN, 1);
        p.set_byte(off::DOOR_TERRAIN, 8);
        map.set_cell((x - 1) as usize, y as usize, 48);
        let mut st = PlayState::new(p, map, id);
        enable_synthetic_combat(&mut st);
        st.enable_time_doors(table).unwrap();
        st.monsters.set_slot(31, MonsterSlot { x: x - 1, y, hits: 64, cell: 48, terrain: 8 });
        st.pass();
        st.finish_turn();
        assert_eq!((st.monsters.slot(31).x, st.monsters.slot(31).y), (x, y));
        assert_eq!(st.player.byte(off::DOOR_INDEX), 2);
        assert_eq!(st.map.cell(x as usize, y as usize), 48);
    }
}
