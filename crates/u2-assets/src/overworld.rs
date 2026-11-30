//! One turn of play: outdoor and town movement, boarding, combat, talking,
//! shops, and dungeon/tower crawling. Written from docs/SPEC.md.

use crate::battle::{self, AttackOutcome, CombatRng, CombatStatus, OverheadRules};
use crate::facing::{self, Facing};
use crate::map::{DungeonMap, MapId, MapKind, Terrain, WorldMap, MAP_HEIGHT, MAP_WIDTH};
use crate::monsters::MapMonsters;
use crate::rules::{enter_destination, wrap, TransportKind, WAIT_HUNDREDTHS};
use crate::save::PlayerRecord;
use crate::shops::{self, ShopKind};
use crate::talk::TalkFile;
use crate::time_doors::TimeDoorTable;
use crate::transport::{self, Boarding, GroundAttempt};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnKind {
    Move { dx: i32, dy: i32 },
    Pass,
    Wait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingCmd {
    Attack,
    Fire,
    Transact,
    Unlock,
    Offer,
    Steal,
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
    FlightStarted,
    FlightContinuing,
    /// Rocket launched: poll [`PlayState::space_poll`] at the space cadence.
    SpaceStarted,
    SpaceContinuing,
    /// Space landing accepted: load `dest` unless [`PlayState::has_cached_world`],
    /// then call [`PlayState::arrive_space`] and run the landing scan.
    NeedLanding {
        dest: MapId,
    },
    Unsupported,
    MissingTransportItem {
        index: usize,
    },
    Talk {
        text: String,
    },
    Shop {
        kind: ShopKind,
    },
    Service {
        kind: crate::services::ServiceKind,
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
    /// V with a helm: the map view is on screen until a key, then the host
    /// calls [`PlayState::close_helm_view`] (SPEC §24).
    HelmView,
    Starved,
    Dead,
    /// Minax fell: [`PlayState::ending`] now runs (SPEC §27).
    Won,
}

#[derive(Debug, Clone)]
pub struct PlayState {
    pub player: PlayerRecord,
    pub map: WorldMap,
    pub map_id: MapId,
    pub monsters: MapMonsters,
    pub talk: Option<TalkFile>,
    pub transport: TransportKind,
    pub flight: Option<crate::flight::PlaneFlight>,
    pub space: Option<Box<crate::rocket::Space>>,
    pub landing: Option<crate::rocket::LandingScan>,
    pub space_rules: Option<crate::rocket::SpaceRules>,
    /// Inline EXE message offsets for the host to display (SPEC §21).
    pub exe_messages: Vec<u16>,
    /// Below ground (map types 4 and 5): the first-person crawl (SPEC §25).
    pub crawl: Option<crate::crawl::Crawl>,
    /// EXE perspective tables and the monster picture, set by the host.
    pub crawl_tables: Option<crate::crawl::Tables>,
    /// The last dungeon turn's picture and driver calls, for the host.
    pub crawl_view: Option<crate::crawl::TurnOut>,
    /// Set once Minax is slain; the game is over and only the ending runs.
    pub ending: Option<crate::ending::Ending>,
    /// The original text window (rows 20..=23). Ending text is drawn here
    /// (SPEC §27); other play messages follow in a later pass.
    pub text: crate::text::TextWriter,
    pub message: String,
    /// Set when a command has finished so the host can CR and reprint "Cmd: ".
    pub play_line_done: bool,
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
    /// Water tile phase (tile 0), 0..=15, in steps of 4. The original
    /// advances this in the Cmd: wait (and other 0x4B02 map frames) once
    /// per three BIOS ticks when U2.CFG byte 2 is 1, and redraws every
    /// on-screen water cell at the new phase.
    pub water_scroll: u8,
    water_cell_phase: Vec<u8>,
    water_view_left: isize,
    water_view_top: isize,
    water_view_map: Option<MapId>,
    water_view_cols: usize,
    water_view_rows: usize,
    /// The first camera-moving blit after a load redraws every water cell.
    water_full_next: bool,
    /// Phase used for on-screen cells and for a new-map blit. Updated on
    /// the first horizontal pan (which is a full redraw); a vertical pan
    /// keeps this value (pixel-diff vs DOSBox-X, 2026-11-20).
    water_shown: u8,
    /// Set by arrive(): the next blit is a new place at current RAM.
    water_place_entry: bool,
    /// Speaker effects queued by a finished turn (CS:0BB9 / CS:1354).
    pub pending_effects: Vec<crate::speaker::Effect>,
    /// Death is a subtraction borrow, not simply a zero hit-point balance.
    pub game_over: bool,
    /// Text printed by the verified item commands (SPEC §24), in order.
    pub printed: Vec<crate::items::Out>,
    /// The helm view's plots (x, y, cell) while it is on screen.
    pub helm_view: Option<Vec<(u8, u8, u8)>>,
    /// Engine option (docs/ENHANCEMENTS.md), set by the host from the
    /// config: Hits never fall, combat, traps and starvation never kill, a
    /// landed blow kills. Story deaths (a crash landing, the Sun, open
    /// space) still end the game. Never stored in PLAYER. Off by default.
    pub god_mode: bool,
    /// Engine option: the food clock under the food-use setting (the
    /// default is the original rate). Its carry is engine state only.
    pub food: crate::qol::FoodMeter,
    /// Set after a time-door arrival or a landing so the host can write
    /// PLAYER.U2-auto when that option is on. Never stored in PLAYER.
    pub want_autosave: bool,
    /// Engine option: overhead thieves and dungeon gremlins take items or
    /// food. On (the default) is the original. Never stored in PLAYER.
    pub thief_steal: bool,
    /// Engine option: vehicles face the last east or west move. On (the
    /// default) matches Ultima I. Never stored in PLAYER.
    pub vehicle_facing: bool,
    /// The ridden vehicle faces left (west). False is right. A new game
    /// and a save with no sidecar start facing right.
    pub face_left: bool,
    /// Parked craft that face left, keyed by map and cell. Never in PLAYER.
    pub parked_left: BTreeSet<(MapId, u8, u8)>,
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
            flight: None,
            space: None,
            landing: None,
            space_rules: None,
            exe_messages: Vec::new(),
            crawl: None,
            crawl_tables: None,
            crawl_view: None,
            ending: None,
            text: crate::text::TextWriter::message_area(),
            message: String::new(),
            play_line_done: false,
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
            water_scroll: 0,
            water_cell_phase: Vec::new(),
            water_view_left: 0,
            water_view_top: 0,
            water_view_map: None,
            water_view_cols: 0,
            water_view_rows: 0,
            water_full_next: true,
            water_shown: 0,
            water_place_entry: false,
            pending_effects: Vec::new(),
            game_over: false,
            printed: Vec::new(),
            helm_view: None,
            god_mode: false,
            food: crate::qol::FoodMeter::default(),
            want_autosave: false,
            thief_steal: true,
            vehicle_facing: true,
            face_left: false,
            parked_left: BTreeSet::new(),
        }
    }

    pub fn enable_time_doors(&mut self, table: TimeDoorTable) -> crate::error::Result<()> {
        table.validate_phase(&self.player)?;
        self.time_doors = Some(table);
        Ok(())
    }

    /// Print `text` into the message window (rows 20..=23, right margin 0x1D)
    /// and keep `message` in sync for the window title. If the new string
    /// continues the current one (Attack-- then Attack--HIT!!!), only the
    /// suffix is drawn so the line is not doubled.
    pub fn show(&mut self, text: impl AsRef<str>) {
        let text = text.as_ref();
        if text.is_empty() {
            self.message.clear();
            return;
        }
        let suffix = if !self.message.is_empty() && text.starts_with(&self.message) { &text[self.message.len()..] } else { text };
        if !suffix.is_empty() {
            self.text.text(suffix.as_bytes());
        }
        self.message = text.to_string();
    }

    /// Start a new message-window line, then print `text`.
    pub fn show_line(&mut self, text: impl AsRef<str>) {
        if self.text.col != self.text.left {
            self.text.text(&[0x0D]);
        }
        // A fresh line should not be treated as a suffix of the previous message.
        self.message.clear();
        self.show(text);
    }

    /// Caller invokes once after resolving a completed command, never for an
    /// intermediate prompt or failed world load. The binary owns this boundary.
    pub fn finish_turn(&mut self) {
        self.finish_turn_with_water(true);
    }

    /// `reveal_water` is kept for callers; water itself is no longer stepped
    /// here. The original advances water on a 0x4B02 clock at the Cmd:
    /// prompt, not once per completed command (measured 2026-11-21).
    pub fn finish_turn_with_water(&mut self, _reveal_water: bool) {
        self.play_line_done = true;
        if !self.alive() || self.in_dungeon() || self.modal_active() {
            return;
        }
        if let Some(rules) = &self.combat_rules {
            // God mode: the phase runs exactly as the original's (the same
            // random draws), then any Hits it took are given back and a
            // death it caused (which zeroes hits, food, gold and experience)
            // is undone.
            let kept = (self.player.hits(), self.player.food_hundredths(), self.player.gold(), self.player.experience());
            let mut report = battle::monsters_turn(
                &mut battle::Battlefield { player: &mut self.player, map: &mut self.map, monsters: &mut self.monsters, id: self.map_id },
                self.transport,
                self.movement_phase,
                &mut self.combat_status,
                rules,
                &mut self.combat_rng,
                self.thief_steal,
            );
            if self.god_mode {
                if report.died {
                    report.died = false;
                    self.player.set_food_hundredths(kept.1);
                    self.player.set_gold(kept.2);
                    self.player.set_experience(kept.3);
                }
                if self.player.hits() < kept.0 {
                    self.player.set_hits(kept.0);
                }
            }
            // CS:0BB9 plays after the map render, including when the blow kills.
            self.pending_effects.extend(crate::speaker::planet_engagement(report.engagements, report.engagement_hits));
            if report.died {
                self.die();
                return;
            }
            if report.damage != 0 {
                self.show(format!("{}  Enemy damage: {}", self.message, report.damage));
            }
            for event in report.events {
                self.show(format!("{}  {event}", self.message));
            }
        }
        if self.outdoors() {
            if let Some(table) = &self.time_doors {
                table.advance(&mut self.player, self.map_id, &mut self.map);
            }
        }
        self.combat_status.tick();
    }

    /// One animation step: rotate the water tile up four rows and show
    /// that phase on every on-screen water cell.
    pub fn advance_water(&mut self) {
        if self.in_dungeon() {
            return;
        }
        self.water_scroll = self.water_scroll.wrapping_add(4) & 15;
        self.water_shown = self.water_scroll;
        self.water_cell_phase.fill(self.water_scroll);
    }

    /// A new map keeps the running phase (the original does not reset
    /// the water tile on Enter); the next blit uses `water_scroll`.
    pub fn reset_water_view(&mut self) {
        self.water_cell_phase.clear();
        self.water_view_map = None;
        self.water_place_entry = true;
    }

    /// Per-cell water phase for this frame. Every on-screen water cell
    /// uses the current `water_scroll`: the original updates them together
    /// on its 0x4B02 clock (measured 2026-11-21, America/Los_Angeles).
    pub fn prepare_water_phases(&mut self, left: isize, top: isize, cols: usize, rows: usize, wrap: bool, map_w: usize, map_h: usize) -> Vec<u8> {
        let _ = (wrap, map_w, map_h);
        let size = cols.saturating_mul(rows);
        let phases = vec![self.water_scroll; size];
        self.water_cell_phase = phases.clone();
        self.water_shown = self.water_scroll;
        self.water_view_left = left;
        self.water_view_top = top;
        self.water_view_map = Some(self.map_id);
        self.water_view_cols = cols;
        self.water_view_rows = rows;
        self.water_place_entry = false;
        self.water_full_next = false;
        phases
    }

    pub fn pay_door_food(&mut self) -> TurnResult {
        self.consume_food(transport::movement_cost(self.transport))
    }

    /// Commit a successfully loaded era transition. Restore source terrain
    /// before caching it, preserve craft, and do not create an arrival door.
    pub fn arrive_era(&mut self, dest: MapId, landing: (u8, u8), map: WorldMap, monsters: MapMonsters) {
        self.reset_water_view();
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
        self.show(format!("Time door -- {dest}"));
    }

    /// Plane flight, space or the landing scan: no overhead phases or saves.
    pub fn modal_active(&self) -> bool {
        self.flight.is_some() || self.space.is_some() || self.landing.is_some() || self.ending.is_some()
    }

    pub fn in_dungeon(&self) -> bool {
        self.crawl.is_some()
    }

    pub fn outdoors(&self) -> bool {
        !self.in_dungeon() && self.map_id.kind() == Some(MapKind::Planet)
    }

    pub fn alive(&self) -> bool {
        !self.game_over
    }

    /// The original death routine (0x0E62, SPEC §23): hits, food with its
    /// hundredths, experience and gold are zeroed and "<name> is dead!" is
    /// printed. Nothing is saved; only the Alt hot keys leave this state.
    pub fn die(&mut self) {
        let mut raw = self.player.to_bytes();
        crate::generation::apply_death(&mut raw);
        for (o, b) in raw.iter().enumerate().take(0x24).skip(0x1B) {
            self.player.set_byte(o, *b);
        }
        self.game_over = true;
        self.message.clear();
        self.exe_messages.push(crate::rocket::msg::IS_DEAD);
    }

    pub fn actor_tile(&self) -> u8 {
        self.transport.tile_id().unwrap_or_else(|| self.player.actor_tile())
    }

    /// Apply a heading: west faces left, east faces right, north/south keep it.
    pub fn note_heading(&mut self, dx: i32) {
        match dx.cmp(&0) {
            std::cmp::Ordering::Greater => self.face_left = false,
            std::cmp::Ordering::Less => self.face_left = true,
            std::cmp::Ordering::Equal => {}
        }
    }

    pub fn facing(&self) -> Facing {
        Facing { face_left: self.face_left, parked_left: self.parked_left.clone() }
    }

    pub fn apply_facing(&mut self, f: Facing) {
        self.face_left = f.face_left;
        self.parked_left = f.parked_left;
    }

    /// Whether the picture at (`x`, `y`) should be mirrored. `actor` is the
    /// party sprite (the ridden vehicle); otherwise a parked craft on this map.
    pub fn craft_flip(&self, tile: u8, x: u8, y: u8, actor: bool, enhanced: bool) -> bool {
        if !self.vehicle_facing {
            return false;
        }
        let left = if actor { self.face_left } else { self.parked_left.contains(&(self.map_id, x, y)) };
        facing::vehicle_flip(tile, left, enhanced)
    }

    /// Parked left-facing cells on the current map.
    pub fn parked_on_this_map(&self) -> Vec<(u8, u8)> {
        self.parked_left.iter().filter(|(id, _, _)| *id == self.map_id).map(|(_, x, y)| (*x, *y)).collect()
    }

    pub fn terrain_at(&self, x: u8, y: u8) -> Terrain {
        self.map.terrain(x as usize, y as usize)
    }

    fn consume_food(&mut self, hundredths: u32) -> TurnResult {
        self.turns = self.turns.saturating_add(1);
        let food = self.player.food_hundredths();
        // The food-use option decides what the charge really costs (the
        // original's by default).
        let hundredths = self.food.charge(hundredths);
        // The original starves on subtraction borrow, not merely when the
        // displayed integer reaches zero. A balance of exactly zero remains
        // alive until the next positive cost cannot be paid.
        if food < hundredths && self.god_mode {
            self.player.set_food_hundredths(0);
            TurnResult::Passed
        } else if food < hundredths {
            self.die();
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

    /// 0x0C33: one command turn, no food, and no "Pass" printed. Used
    /// after a finished shop or NPC transaction (the P command and the
    /// direction-prompt timeout are the only paths that print "Pass").
    pub fn end_command(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.pending = None;
        self.movement_phase = false;
        self.consume_food(0)
    }

    /// P is a command that passes without food cost on an overhead map.
    pub fn pass(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        if self.in_dungeon() {
            return self.crawl_key(crate::crawl::Key::Pass);
        }
        self.show("Pass");
        if self.combat_status.sleep != 0 {
            return TurnResult::Passed;
        }
        self.consume_food(0)
    }

    /// 0x2562 counter overflow: append "Pass" and leave through 0x0C30
    /// (beep, one command turn, no food). Each poll calls 0x4B96, then
    /// increments the 16-bit counter at DS:0x1F/0x20. With U2.CFG byte 2
    /// = 1 that wait is one BIOS tick, so overflow is 65,536 ticks
    /// (~59.99 min). The 2.75 s figure is only the 8088 estimate used
    /// when 0x4B96 is a no-op (byte 2 = 0). Not a 0x0911 wait.
    pub const DIRECTION_TIMEOUT_MS: u64 = 2_750;

    pub fn direction_timeout(&mut self) -> TurnResult {
        if self.pending.is_none() {
            return TurnResult::Unsupported;
        }
        self.pending = None;
        if !self.alive() {
            return TurnResult::Dead;
        }
        if !self.message.ends_with("Pass") {
            self.show(format!("{}Pass", self.message));
        }
        // 0x0C30: beep (the host maps a trailing "Pass" on a prompt), then
        // the same command-end phase as 0x0C33. No food is subtracted.
        TurnResult::Blocked
    }

    /// Space subtracts ten hundredths. The direction-prompt idle timeout
    /// is not this command: 0x2562 prints "Pass" and leaves through 0x0C30
    /// (beep, one command turn, no food).
    pub fn wait(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        if !self.in_dungeon() {
            self.show("Pass");
        }
        if self.in_dungeon() {
            return self.crawl_key(crate::crawl::Key::Pass);
        }
        if self.combat_status.sleep != 0 {
            return TurnResult::Passed;
        }
        self.consume_food(WAIT_HUNDREDTHS)
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) -> TurnResult {
        if !self.alive() {
            return if self.player.hits() == 0 { TurnResult::Dead } else { TurnResult::Starved };
        }
        self.pending = None;
        if self.in_dungeon() {
            return self.move_dungeon(dx, dy);
        }
        let dir = match (dx.signum(), dy.signum()) {
            (0, -1) => "North",
            (0, 1) => "South",
            (1, 0) => "East",
            (-1, 0) => "West",
            _ => "",
        };
        if !dir.is_empty() {
            // A fresh command must reprint the direction even when the
            // previous line was the same word ("East" then "East--Invalid
            // move!"). show() would otherwise treat an exact repeat as an
            // empty suffix and leave "Cmd: --Invalid move!" on the new line.
            self.message.clear();
            self.show(dir);
        }
        if self.combat_status.sleep != 0 {
            self.show("Asleep");
            return TurnResult::Passed;
        }
        // East/west, including a blocked try, set the facing; north/south keep it.
        self.note_heading(dx);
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
                self.show(format!("Leaving {dest}"));
                return TurnResult::NeedPlace { dest };
            }
            self.show("Invalid move!");
            return TurnResult::Blocked;
        }
        let raw = self.map.cell(nx as usize, ny as usize);
        // Use a copy so validated time-door loads remain transactional. The
        // successful load path pays precisely this cost in pay_door_food.
        let mut next = self.player.clone();
        let mut food = self.food;
        let result = transport::attempt_with(&mut next, self.transport, raw, self.combat_status.legs != 0, self.god_mode, &mut food);
        if result == GroundAttempt::Door && self.outdoors() && self.player.byte(crate::save::off::PLANET_STATE) == 0 {
            if let Some(table) = &self.time_doors {
                let slot = self.player.byte(crate::save::off::DOOR_INDEX) / 2;
                if table.position(self.map_id, slot) == Some((nx, ny)) {
                    if let Some((dest, landing)) = table.destination(self.map_id, slot) {
                        return TurnResult::NeedEra { dest, landing };
                    }
                }
            }
        }
        self.player = next;
        self.food = food;
        self.turns = self.turns.saturating_add(1);
        match result {
            GroundAttempt::Dead => {
                self.die();
                TurnResult::Dead
            }
            GroundAttempt::Blocked | GroundAttempt::Door => {
                let fail = if self.combat_status.legs != 0 { "Legs paralyzed!" } else { "Invalid move!" };
                // The direction was already echoed ("East"); the original then
                // appends "--Invalid move!" on the same Cmd: line.
                if !dir.is_empty() {
                    self.show(format!("{dir}--{fail}"));
                } else {
                    self.show(fail);
                }
                TurnResult::Blocked
            }
            GroundAttempt::Moved => {
                self.player.set_pos(nx, ny);
                self.movement_phase = !self.movement_phase;
                // show("") would wipe the direction echo ("North", ...) just printed.
                let extra = if raw / 4 == 1 {
                    "Swamp: 5 hits lost."
                } else if raw / 4 == 23 {
                    "Force field crossed (ring protects if owned)."
                } else {
                    ""
                };
                if !extra.is_empty() {
                    self.show(extra);
                }
                TurnResult::Moved
            }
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
            self.show("Only on foot!");
            return TurnResult::Blocked;
        }
        if self.in_dungeon() {
            self.show("what?");
            return TurnResult::Blocked;
        }
        let terrain = self.terrain_at(self.player.x(), self.player.y());
        if let Some(dest) = enter_destination(self.map_id, terrain) {
            self.return_position = Some((self.player.x(), self.player.y()));
            if self.outdoors() {
                self.overworld_stash = Some((self.map_id, self.map.clone(), self.monsters.clone()));
            }
            // The handler prints "Enter" then the place suffix on the same Cmd: line
            // (file 0x358C + 0x3613..0x36F0: "-Village", "-Town", "-Castle", "-Tower", "-Dungeon").
            let suffix = match terrain {
                crate::map::Terrain::Village => "-Village",
                crate::map::Terrain::Town => "-Town",
                crate::map::Terrain::Castle => "-Castle",
                crate::map::Terrain::Tower => "-Tower",
                crate::map::Terrain::DungeonEntrance => "-Dungeon",
                _ => "",
            };
            self.show(format!("Enter{suffix}"));
            TurnResult::NeedPlace { dest }
        } else if self.map_id.kind() == Some(MapKind::Town) {
            // E on an edge door / road also leaves a walled town.
            let x = self.player.x();
            let y = self.player.y();
            let edge = x == 0 || y == 0 || x == 63 || y == 63;
            if edge && matches!(terrain, Terrain::DoorOrI | Terrain::Road | Terrain::Grass | Terrain::Empty) {
                let dest = self.map_id.planet();
                self.show(format!("Leaving {dest}"));
                return TurnResult::NeedPlace { dest };
            }
            self.show("what?");
            TurnResult::Blocked
        } else {
            self.show("what?");
            TurnResult::Blocked
        }
    }

    /// Load an overhead destination (town/castle/planet).
    pub fn arrive(&mut self, dest: MapId, map: WorldMap, monsters: MapMonsters, talk: Option<TalkFile>) {
        self.reset_water_view();
        self.talk = talk;
        self.crawl = None;
        self.crawl_view = None;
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
    }

    /// Enter a dungeon (map type 5) or tower (4): the level file and its
    /// MON file fill DS 0x1800 and 0x137; level 0 at (5,5) facing east. The
    /// PLAYER position keeps the surface square (DS:0x5A/0x5B).
    pub fn arrive_dungeon(&mut self, dest: MapId, dungeon: DungeonMap, monsters: MapMonsters) {
        let mut cells: Vec<u8> = dungeon.levels.iter().flatten().copied().collect();
        cells.resize(4096, 0);
        let mut mons = monsters.raw;
        mons.resize(256, 0);
        self.crawl = Some(crate::crawl::Crawl::enter(cells, mons, dest.ones()));
        self.crawl_view = Some(crate::crawl::TurnOut::default());
        self.map_id = dest;
        self.pending = None;
        // 0x0C33 then the dungeon phase (0x135F): "It's dark!" when unlit.
        // A leading CR keeps that line off "Cmd: Enter-Dungeon".
        if self.crawl_tables.is_some() {
            self.printed.push(crate::items::Out::Char(0x0D));
            let _ = self.dungeon_entry_phase();
        }
    }

    fn dungeon_entry_phase(&mut self) -> TurnResult {
        self.crawl_turn(|c, p, r, sl, _, t| c.entry_phase(p, r, sl, t))
    }

    /// One dungeon/tower command through `f`, then the dungeon phase. The
    /// crawl reads and writes the PLAYER bytes in place (food, hits, gold,
    /// experience, tools); DS:0x26D is the shared sleep counter.
    fn crawl_turn(
        &mut self,
        f: impl FnOnce(&mut crate::crawl::Crawl, &mut Vec<u8>, &mut CombatRng, &mut u8, &mut u8, &crate::crawl::Tables) -> (crate::crawl::End, crate::crawl::TurnOut),
    ) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        let (Some(mut c), Some(tables)) = (self.crawl.take(), self.crawl_tables.take()) else {
            self.show("Dungeon tables are not loaded.");
            return TurnResult::Blocked;
        };
        let mut player = self.player.to_bytes();
        let len = player.len();
        player.resize(256, 0);
        player[crate::save::off::MAP_ONES] = self.map_type();
        let mut sleep = self.combat_status.sleep;
        let mut freeze = self.combat_status.freeze;
        // Engine options for this turn. The dungeon's 0.10 halves exactly to
        // 0.05, so the Half carry is never touched here.
        c.opts = crate::crawl::CrawlOpts {
            god: self.god_mode,
            food_cost: match self.food.mode {
                crate::qol::FoodUse::Original => 0x10,
                crate::qol::FoodUse::Half => 0x05,
                crate::qol::FoodUse::Off => 0x00,
            },
            thief_steal: self.thief_steal,
        };
        let (end, out) = f(&mut c, &mut player, &mut self.combat_rng, &mut sleep, &mut freeze, &tables);
        self.crawl_tables = Some(tables);
        let ones = self.player.byte(crate::save::off::MAP_ONES);
        for (o, &b) in player.iter().enumerate().take(len) {
            if o != crate::save::off::MAP_ONES {
                self.player.set_byte(o, b);
            }
        }
        self.player.set_byte(crate::save::off::MAP_ONES, ones);
        self.combat_status.sleep = sleep;
        self.combat_status.freeze = freeze;
        self.printed.extend(out.out.iter().copied());
        self.pending_effects.extend(out.sounds.iter().copied());
        self.crawl_view = Some(out);
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        self.turns = self.turns.saturating_add(1);
        match end {
            crate::crawl::End::Turn => {
                self.crawl = Some(c);
                TurnResult::Passed
            }
            crate::crawl::End::Death => {
                self.crawl = Some(c);
                self.die();
                TurnResult::Dead
            }
            // 0x3A44: back to the surface square kept in DS:0x5A/0x5B.
            crate::crawl::End::Surface => {
                self.crawl_view = None;
                TurnResult::NeedPlace { dest: self.map_id.planet() }
            }
        }
    }

    /// Arrow keys, space and the sleeping turn below ground (0x29C0).
    pub fn crawl_key(&mut self, key: crate::crawl::Key) -> TurnResult {
        self.crawl_turn(|c, p, r, sl, _, t| c.key(p, r, sl, key, t))
    }

    /// The dungeon level the party is on, if below ground.
    pub fn crawl_level(&self) -> Option<u8> {
        self.crawl.as_ref().map(|c| c.level)
    }

    /// U)nlock (0x44F1), overhead and below ground: the prompt, then a
    /// direction (SPEC §24).
    pub fn start_unlock(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.movement_phase = false;
        self.printed.push(crate::items::Out::Msg(crate::items::msg::UNLOCK));
        self.pending = Some(PendingCmd::Unlock);
        TurnResult::NeedDirection
    }
    fn unlock_direction(&mut self, dx: i32, dy: i32) -> TurnResult {
        self.item_command(|s| s.unlock(dx as i8, dy as i8))
    }
    pub fn launch(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.pending = None;
        self.movement_phase = false;
        if self.in_dungeon() {
            self.show("Plane flight in dungeons is unsupported.");
            return TurnResult::Unsupported;
        }
        if self.transport == TransportKind::Rocket {
            return self.launch_rocket();
        }
        match crate::flight::launch(&self.player, self.transport) {
            // 0x3AB0: "Launch what?" / "Launch--Plane" then the button check
            // (0x0C30) or the flight prompt.
            crate::flight::Launch::Started(f) => {
                self.flight = Some(f);
                self.message.clear();
                self.printed.extend([crate::items::Out::Msg(board_msg::LAUNCH_PLANE), crate::items::Out::Msg(board_msg::FLIGHT_CMD)]);
                TurnResult::FlightStarted
            }
            crate::flight::Launch::MissingButton => {
                self.consume_food(0);
                self.message.clear();
                self.printed.extend([crate::items::Out::Msg(board_msg::LAUNCH_PLANE), crate::items::Out::Msg(board_msg::NO_BUTTON), crate::items::Out::Char(0x0D)]);
                TurnResult::MissingTransportItem { index: 11 }
            }
            crate::flight::Launch::NotPlane => {
                self.consume_food(0);
                self.message.clear();
                self.printed.extend([crate::items::Out::Msg(board_msg::LAUNCH_WHAT), crate::items::Out::Char(0x0D)]);
                TurnResult::Blocked
            }
        }
    }
    fn launch_rocket(&mut self) -> TurnResult {
        let Some(rules) = self.space_rules.as_ref() else {
            self.show("Space tables from ULTIMAII.EXE are unavailable; no fuel spent.");
            return TurnResult::Unsupported;
        };
        let live = (self.player.x(), self.player.y());
        match crate::rocket::launch(&mut self.player, rules, live) {
            crate::rocket::Launch::Incapable => {
                self.exe_messages.extend([crate::rocket::msg::LAUNCH_ROCKET, crate::rocket::msg::INCAPABLE]);
                self.consume_food(0);
                TurnResult::Passed
            }
            crate::rocket::Launch::Started(mut space) => {
                self.exe_messages.append(&mut space.messages);
                self.space = Some(space);
                TurnResult::SpaceStarted
            }
        }
    }

    /// One original space iteration; `key` only matters when the session
    /// reads the keyboard (see [`crate::rocket::Space::reads_key`]).
    pub fn space_poll(&mut self, key: Option<crate::rocket::SpaceKey>) -> TurnResult {
        let (Some(space), Some(rules)) = (self.space.as_mut(), self.space_rules.as_ref()) else { return TurnResult::Unsupported };
        let event = space.poll(&mut self.player, rules, key);
        self.exe_messages.append(&mut space.messages);
        match event {
            crate::rocket::SpaceEvent::Continue => TurnResult::SpaceContinuing,
            crate::rocket::SpaceEvent::Aborted => {
                // Back at the launch spot, still aboard; fuel stays spent.
                self.space = None;
                self.consume_food(0);
                TurnResult::Passed
            }
            crate::rocket::SpaceEvent::Land(dest) => TurnResult::NeedLanding { dest },
        }
    }

    /// The destination is the departure world or an already visited world.
    pub fn has_cached_world(&self, dest: MapId) -> bool {
        (self.outdoors() && self.map_id == dest) || self.overworld_stash.as_ref().is_some_and(|(id, _, _)| *id == dest) || self.visited_worlds.iter().any(|(id, _, _)| *id == dest)
    }

    /// Commit a landing: keep the departure planet (with its mutations) in the
    /// world cache, select the destination (cached first), start the scan.
    /// `fresh` must be the loaded files when [`Self::has_cached_world`] is false.
    pub fn arrive_space(&mut self, dest: MapId, fresh: Option<(WorldMap, MapMonsters)>) {
        if !(self.outdoors() && self.map_id == dest) {
            let cached = self.visited_worlds.iter().position(|(id, _, _)| *id == dest).map(|i| {
                let (_, m, mon) = self.visited_worlds.remove(i);
                (m, mon)
            });
            let stashed = if cached.is_none() && self.overworld_stash.as_ref().is_some_and(|(id, _, _)| *id == dest) { self.overworld_stash.take().map(|(_, m, mon)| (m, mon)) } else { None };
            let (map, monsters) = cached.or(stashed).or(fresh).expect("uncached landing destination must be loaded");
            let old_map = std::mem::replace(&mut self.map, map);
            let old_mon = std::mem::replace(&mut self.monsters, monsters);
            let departing = if self.outdoors() { Some((self.map_id, old_map, old_mon)) } else { self.overworld_stash.take() };
            if let Some(entry) = departing {
                self.visited_worlds.retain(|(id, _, _)| *id != entry.0);
                self.visited_worlds.push(entry);
            }
        }
        self.map_id = dest;
        self.player.set_map_id(dest).expect("planet map id");
        self.space = None;
        self.crawl = None;
        self.crawl_view = None;
        self.talk = None;
        self.pending = None;
        self.return_position = None;
        self.overworld_stash = None;
        self.landing = Some(crate::rocket::LandingScan::new());
        self.player.set_pos(0, 0);
        self.exe_messages.push(crate::rocket::msg::PRESS_ANY_KEY);
    }

    /// Fail closed when an uncached destination cannot be loaded: stay at the
    /// launch spot (fuel and planet state as the original left them).
    pub fn abort_landing(&mut self, why: String) {
        self.space = None;
        self.show(format!("Landing failed: {why}"));
    }

    /// Start of each scan iteration: move the cursor (then the host renders
    /// and waits).
    pub fn landing_step(&mut self) {
        if let Some(scan) = self.landing.as_mut() {
            scan.advance();
            self.player.set_pos(scan.x, scan.y);
        }
    }

    /// A key read after the render wait sets down at the shown cell.
    pub fn landing_key(&mut self) -> TurnResult {
        let Some(scan) = self.landing.take() else { return TurnResult::Unsupported };
        match scan.land(&mut self.player, &self.map) {
            crate::rocket::ScanResult::Landed => {
                // 0x3B94: a grass landing prints nothing and leaves through 0x0C33 (CR).
                self.consume_food(0);
                self.message.clear();
                self.printed.push(crate::items::Out::Char(0x0D));
                TurnResult::Passed
            }
            _ => {
                self.die();
                TurnResult::Dead
            }
        }
    }

    pub fn flight_poll(&mut self, input: crate::flight::FlightInput) -> TurnResult {
        let interior = !self.outdoors();
        let Some(f) = self.flight.as_mut() else { return TurnResult::Unsupported };
        let poll = f.poll(&mut self.player, &self.map, interior, input);
        // 0x3C5F reads the key first: a heading prints its name and the prompt,
        // L prints "Land plane." or the refusal and the prompt. Leaving a
        // town's edge (0x263E) happens after that text.
        use crate::items::Out;
        self.message.clear();
        match input {
            crate::flight::FlightInput::Heading(h) => {
                self.printed.push(Out::Msg(match h {
                    crate::flight::Heading::North => board_msg::NORTH,
                    crate::flight::Heading::South => board_msg::SOUTH,
                    crate::flight::Heading::East => board_msg::EAST,
                    crate::flight::Heading::West => board_msg::WEST,
                }));
                self.note_heading(match h {
                    crate::flight::Heading::East => 1,
                    crate::flight::Heading::West => -1,
                    _ => 0,
                });
            }
            crate::flight::FlightInput::Land if poll == crate::flight::Poll::Landed => {
                self.printed.extend([Out::Msg(board_msg::LAND_PLANE), Out::Char(0x0D)]);
            }
            crate::flight::FlightInput::Land => self.printed.push(Out::Msg(board_msg::LAND_NOT_HERE)),
            crate::flight::FlightInput::Continue => {}
        }
        match poll {
            crate::flight::Poll::Landed => {
                self.flight = None;
                self.consume_food(0);
                TurnResult::Passed
            }
            crate::flight::Poll::ExitInterior => {
                self.flight = None;
                self.consume_food(0);
                TurnResult::NeedPlace { dest: self.map_id.planet() }
            }
            crate::flight::Poll::Flying { .. } => TurnResult::FlightContinuing,
        }
    }

    pub fn board(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.consume_food(0);
        self.pending = None;
        self.movement_phase = false;
        // 0x316F prints "Board", then one of the 0x3172.. inline strings; every
        // refusal leaves through 0x0C30 (beep), success through 0x0C33. Both print CR.
        use crate::items::Out;
        self.message.clear();
        self.printed.push(Out::Msg(board_msg::BOARD));
        let craft = (self.map.cell(self.player.x() as usize, self.player.y() as usize) & 0xfc) as usize;
        let r = match transport::board(&mut self.player, &mut self.map, self.map_id, self.transport) {
            Boarding::Boarded(kind) => {
                self.transport = kind;
                let (x, y) = (self.player.x(), self.player.y());
                self.face_left = self.parked_left.remove(&(self.map_id, x, y));
                self.printed.push(Out::Msg(match kind {
                    TransportKind::Horse => board_msg::HORSE,
                    TransportKind::Ship => board_msg::FRIGATE,
                    TransportKind::Plane => board_msg::PLANE,
                    _ => board_msg::ROCKET,
                }));
                TurnResult::Boarded(kind)
            }
            Boarding::MissingItem(index) => {
                // The rocket names itself before the Ankh check; ship and plane after.
                if craft == 80 {
                    self.printed.push(Out::Msg(board_msg::ROCKET));
                }
                self.printed.push(Out::Msg(match craft {
                    72 => board_msg::SHIP_REFUSED,
                    76 => board_msg::PLANE_REFUSED,
                    _ => board_msg::NO_ANKH,
                }));
                TurnResult::MissingTransportItem { index }
            }
            Boarding::NoCraft => {
                self.printed.push(Out::Msg(board_msg::WHAT));
                TurnResult::Blocked
            }
            Boarding::WrongContext | Boarding::AlreadyRiding => {
                self.printed.push(Out::Msg(board_msg::THINK_AGAIN));
                // The name prints byte by byte up to its NUL (no length cap).
                let name: Vec<u8> = self.player.raw.iter().take_while(|&&b| b != 0).copied().collect();
                self.printed.extend(name.into_iter().map(Out::Char));
                TurnResult::Blocked
            }
        };
        self.printed.push(Out::Char(0x0D));
        r
    }

    pub fn exit_craft(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.consume_food(0);
        self.pending = None;
        self.movement_phase = false;
        // 0x46D4: "X-it", then " what?" on foot or "-Not here!" off grass (ship: water too).
        use crate::items::Out;
        self.message.clear();
        self.printed.push(Out::Msg(board_msg::XIT));
        let r = if self.transport == TransportKind::Foot {
            self.printed.push(Out::Msg(board_msg::XIT_WHAT));
            TurnResult::Blocked
        } else if transport::dismount(&mut self.player, &mut self.map, self.transport) {
            let (x, y) = (self.player.x(), self.player.y());
            if self.face_left {
                self.parked_left.insert((self.map_id, x, y));
            }
            self.face_left = false;
            self.transport = TransportKind::Foot;
            TurnResult::Dismounted
        } else {
            self.printed.push(Out::Msg(board_msg::NOT_HERE));
            TurnResult::Blocked
        };
        self.printed.push(Out::Char(0x0D));
        r
    }

    pub fn start_attack(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.movement_phase = false;
        if self.in_dungeon() {
            // 0x2D8F then 0x3016: the target is the square ahead.
            return self.crawl_turn(|c, p, r, sl, _, t| c.attack(p, r, sl, t));
        }
        if self.combat_status.arms != 0 {
            self.show("Arms paralyzed!");
            return TurnResult::Blocked;
        }
        if self.combat_status.sleep != 0 {
            self.show("Asleep");
            return TurnResult::Passed;
        }
        self.pending = Some(PendingCmd::Attack);
        self.show("Attack--");
        TurnResult::NeedDirection
    }

    /// 0x2562's direction word, appended to the prompt ("Attack--",
    /// "Transact-", "Fire Direct-", "Offer gold direct-").
    pub fn direction_word(dx: i32, dy: i32) -> &'static str {
        match (dx.signum(), dy.signum()) {
            (0, -1) => "North",
            (0, 1) => "South",
            (1, 0) => "East",
            _ => "West",
        }
    }

    fn echo_direction(&mut self, dx: i32, dy: i32) {
        let w = Self::direction_word(dx, dy);
        if self.message.is_empty() {
            self.show(w);
        } else {
            self.show(format!("{}{w}", self.message));
        }
    }

    pub fn direction(&mut self, dx: i32, dy: i32) -> TurnResult {
        let pending = self.pending.take();
        // 0x2562 prints the word after every one of these prompts. Steal and
        // Unlock go through item_command, which already calls say_direction.
        if matches!(pending, Some(PendingCmd::Fire | PendingCmd::Attack | PendingCmd::Transact | PendingCmd::Offer)) {
            self.echo_direction(dx, dy);
        }
        // Transact and Offer then CR before the reply (0x8D after 0x2562).
        if matches!(pending, Some(PendingCmd::Transact | PendingCmd::Offer)) {
            self.text.text(&[0x0D]);
        }
        match pending {
            Some(PendingCmd::Fire) => self.fire_at(dx, dy),
            Some(PendingCmd::Attack) => self.attack_at(self.player.x() as i32 + dx, self.player.y() as i32 + dy),
            Some(PendingCmd::Unlock) => self.unlock_direction(dx, dy),
            Some(PendingCmd::Steal) => self.steal_direction(dx, dy),
            Some(PendingCmd::Transact) => self.transact_direction(dx, dy),
            Some(PendingCmd::Offer) => {
                if let Some(i) = shops::adjacent_npc(&self.player, &self.monsters, dx, dy) {
                    TurnResult::Service { kind: crate::services::ServiceKind::Offer { behavior: self.monsters.behavior(i) } }
                } else {
                    self.consume_food(0);
                    self.show("Offer to whom?");
                    TurnResult::Blocked
                }
            }
            None => self.try_move(dx, dy),
        }
    }

    fn attack_at(&mut self, x: i32, y: i32) -> TurnResult {
        match battle::attack_as(&mut battle::Battlefield { player: &mut self.player, map: &mut self.map, monsters: &mut self.monsters, id: self.map_id }, x, y, &mut self.combat_rng, self.god_mode) {
            // 0x2562 has already appended the direction; "--Miss" / "--HIT!!!" follow it.
            AttackOutcome::Miss => {
                self.show(format!("{}--Miss", self.message));
                TurnResult::Combat { dealt: 0, killed: false }
            }
            o => self.struck(&format!("{}--HIT!!!", self.message), o),
        }
    }

    /// Shared report for A)ttack and F)ire hits, including Minax (SPEC §27).
    /// `head` is the line so far ("Attack--East--HIT!!!" or "Fire Direct-East");
    /// the outcome's CR (kill line, "She's gone!!!") starts a new message-window
    /// line, as in the original (0x8D).
    fn struck(&mut self, head: &str, o: AttackOutcome) -> TurnResult {
        self.show(format!("{head}{}", o.text()));
        match o {
            AttackOutcome::Miss => TurnResult::Combat { dealt: 0, killed: false },
            AttackOutcome::Hit { damage, killed, .. } => TurnResult::Combat { dealt: damage, killed },
            AttackOutcome::MinaxFled => TurnResult::Combat { dealt: 0, killed: false },
            AttackOutcome::MinaxSlain => {
                self.text.ensure_message_window();
                self.text.text(crate::ending::DEAD.as_bytes());
                self.ending = Some(crate::ending::Ending::start());
                TurnResult::Won
            }
        }
    }

    /// F)ire (0x37C1): only a ship fires; anything else prints " what?".
    pub fn fire(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.movement_phase = false;
        if self.in_dungeon() || self.transport != TransportKind::Ship {
            self.show("Fire what?");
            return TurnResult::Blocked;
        }
        self.pending = Some(PendingCmd::Fire);
        self.show("Fire Direct-");
        TurnResult::NeedDirection
    }
    fn fire_at(&mut self, dx: i32, dy: i32) -> TurnResult {
        let (x, y) = (self.player.x() as i32 + dx, self.player.y() as i32 + dy);
        let o = battle::fire_as(&mut battle::Battlefield { player: &mut self.player, map: &mut self.map, monsters: &mut self.monsters, id: self.map_id }, x, y, &mut self.combat_rng, self.god_mode);
        self.struck(&self.message.clone(), o)
    }

    /// Original T asks for a direction; no automatic adjacent target search.
    pub fn transact(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.pending = Some(PendingCmd::Transact);
        self.movement_phase = false;
        self.show("Transact-");
        TurnResult::NeedDirection
    }
    fn transact_direction(&mut self, dx: i32, dy: i32) -> TurnResult {
        match shops::target(&self.player, self.map_id, &self.map, &self.monsters, dx, dy) {
            shops::ShopTarget::Shop(kind) => TurnResult::Shop { kind },
            shops::ShopTarget::Npc(i) => {
                let npc = self.monsters.slot(i);
                TurnResult::Service { kind: crate::services::ServiceKind::Npc { cell: npc.cell, behavior: self.monsters.behavior(i) } }
            }
            shops::ShopTarget::None => {
                self.show("Funny, no response!");
                TurnResult::Blocked
            }
        }
    }

    /// O pays an adjacent active NPC, not a counter. The prompt is the
    /// original "Offer gold direct-"; no target prints "Offer to whom?".
    pub fn offer(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.movement_phase = false;
        self.pending = Some(PendingCmd::Offer);
        self.show("Offer gold direct-");
        TurnResult::NeedDirection
    }

    /// Arrows below ground: up advances, down retreats, left/right turn.
    fn move_dungeon(&mut self, dx: i32, dy: i32) -> TurnResult {
        use crate::crawl::Key;
        let key = match (dx, dy) {
            (0, -1) => Key::Advance,
            (0, 1) => Key::Retreat,
            (-1, 0) => Key::Left,
            (1, 0) => Key::Right,
            _ => return TurnResult::Blocked,
        };
        self.crawl_key(key)
    }

    /// K)limb (0x39F1). Overhead the dispatch prints "-what?".
    pub fn climb(&mut self) -> TurnResult {
        self.use_ladder(true)
    }

    /// D)escend (0x354D).
    pub fn descend(&mut self) -> TurnResult {
        self.use_ladder(false)
    }

    fn use_ladder(&mut self, up: bool) -> TurnResult {
        if !self.in_dungeon() {
            self.show(if up { "Klimb what?" } else { "Descend what?" });
            return TurnResult::Blocked;
        }
        self.crawl_turn(|c, p, r, sl, _, t| c.ladder(p, r, sl, up, t))
    }

    /// The original's map-type byte (DS:0x4A, PLAYER 0x14) for the place
    /// the party is in: planet 0, village 1, town 2, castle 3, tower 4,
    /// dungeon 5.
    fn map_type(&self) -> u8 {
        self.map_id.ones()
    }

    /// Copy the data-segment state an item command reads (SPEC §24).
    fn item_state(&self) -> crate::items::ItemState {
        let mut player = self.player.to_bytes();
        player.resize(256, 0);
        player[crate::save::off::MAP_ONES] = self.map_type();
        let (x, y) = (self.player.x(), self.player.y());
        let mut cells = self.map.to_bytes();
        cells.resize(4096, 0);
        let tile = (self.map.cell(x as usize, y as usize) >> 1) & 0xFE;
        let mut mons = self.monsters.raw.clone();
        mons.resize(256, 0);
        crate::items::ItemState { player, cells, mons, rng: self.combat_rng.clone(), x, y, tile, level: 0, freeze: self.combat_status.freeze, light: 0, out: Vec::new() }
    }

    /// Write an item command's results back and take the command turn.
    fn finish_item(&mut self, s: crate::items::ItemState) -> TurnResult {
        let ones = self.player.byte(crate::save::off::MAP_ONES);
        for (o, &b) in s.player.iter().enumerate() {
            if o != crate::save::off::MAP_ONES {
                self.player.set_byte(o, b);
            }
        }
        self.player.set_byte(crate::save::off::MAP_ONES, ones);
        for y in 0..MAP_HEIGHT {
            for x in 0..MAP_WIDTH {
                let v = s.cells[y * 64 + x];
                if self.map.cell(x, y) != v {
                    self.map.set_cell(x, y, v);
                }
            }
        }
        if self.monsters.raw.len() == 256 {
            self.monsters.raw.copy_from_slice(&s.mons);
        }
        self.combat_rng = s.rng;
        self.combat_status.freeze = s.freeze;
        self.printed.extend(s.out);
        // 0x0C33 prints the CR that ends the command line.
        self.printed.push(crate::items::Out::Char(0x0D));
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        self.consume_food(0);
        TurnResult::Passed
    }

    fn item_command(&mut self, f: impl FnOnce(&mut crate::items::ItemState) -> crate::items::End) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        if self.in_dungeon() {
            // Below ground the letter runs through 0x0BFB, then 0x0C30/0x0C33
            // and the dungeon phase (G and I are reference-verified).
            return self.crawl_turn(|c, p, r, sl, fr, t| c.item(p, r, sl, fr, t, f));
        }
        let mut s = self.item_state();
        f(&mut s);
        self.finish_item(s)
    }

    /// Z)tats (0x4768): the screen's driver output; `None` without the EXE
    /// tables. Showing it takes no turn; [`PlayState::end_ztats`] does.
    pub fn ztats(&self) -> Option<Vec<crate::text::TextOp>> {
        self.crawl_tables.as_ref().map(|t| crate::text::ztats(&self.player, &t.name_strings))
    }
    /// After the key that closes Z)tats: 0x0C33 and the phase (SPEC §28).
    pub fn end_ztats(&mut self) -> TurnResult {
        self.item_command(|_| crate::items::End::Turn)
    }

    /// G)et (0x383B): sword/shield items overhead, chests below ground.
    pub fn get(&mut self) -> TurnResult {
        self.item_command(|s| s.get())
    }

    /// C)ast (0x330B): the ready spell, with a wand or staff. Overhead it
    /// always fails after using the spell; below ground see SPEC §26.
    pub fn cast(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        if self.in_dungeon() {
            return self.crawl_turn(|c, p, r, sl, _, t| c.cast(p, r, sl, t));
        }
        let Some(names) = self.crawl_tables.as_ref().map(|t| t.names) else {
            self.show("Spell names are not loaded.");
            return TurnResult::Blocked;
        };
        self.item_command(|s| {
            let ones = s.player[crate::save::off::MAP_ONES];
            crate::crawl::cast_prefix(&mut s.player, ones, &mut s.out, &names);
            crate::items::End::Turn
        })
    }

    /// I)gnite a torch (0x3994).
    pub fn ignite(&mut self) -> TurnResult {
        self.item_command(|s| s.ignite())
    }

    /// N)egate time with a coin (0x3DCE).
    pub fn negate(&mut self) -> TurnResult {
        self.item_command(|s| s.negate())
    }

    /// H (0x3982).
    pub fn hyper(&mut self) -> TurnResult {
        self.item_command(|s| s.hyper())
    }

    /// J)ump (0x39DC).
    pub fn jump(&mut self) -> TurnResult {
        self.item_command(|s| s.jump())
    }

    /// S)teal: print the prompt and wait for a direction.
    pub fn start_steal(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        self.message.clear();
        self.movement_phase = false;
        self.printed.push(crate::items::Out::Msg(crate::items::msg::STEAL));
        self.pending = Some(PendingCmd::Steal);
        TurnResult::NeedDirection
    }

    fn steal_direction(&mut self, dx: i32, dy: i32) -> TurnResult {
        self.item_command(|s| s.steal(dx as i8, dy as i8))
    }

    /// V)iew with a magical helm (0x457E).
    pub fn view(&mut self) -> TurnResult {
        if !self.alive() {
            return TurnResult::Dead;
        }
        let mut s = self.item_state();
        match s.view() {
            Err(_) => self.finish_item(s),
            Ok(plots) => {
                let ones = self.player.byte(crate::save::off::MAP_ONES);
                for (o, &b) in s.player.iter().enumerate() {
                    self.player.set_byte(o, b);
                }
                self.player.set_byte(crate::save::off::MAP_ONES, ones);
                self.printed.extend(s.out);
                self.message.clear();
                self.pending = None;
                self.movement_phase = false;
                self.helm_view = Some(plots);
                TurnResult::HelmView
            }
        }
    }

    /// The key after the helm view: the command turn completes.
    pub fn close_helm_view(&mut self) -> TurnResult {
        if self.helm_view.take().is_none() {
            return TurnResult::Blocked;
        }
        self.printed.push(crate::items::Out::Char(0x0D));
        self.consume_food(0);
        TurnResult::Passed
    }

    /// Y)ell: the prompt; the host echoes raw keys until Return and then
    /// calls [`PlayState::finish_yell`].
    pub fn start_yell(&mut self) {
        self.message.clear();
        self.pending = None;
        self.movement_phase = false;
        self.printed.push(crate::items::Out::Msg(crate::items::msg::YELL));
    }

    pub fn yell_key(&mut self, ascii: u8) -> bool {
        self.printed.push(crate::items::Out::Char(ascii));
        ascii == 0x0D
    }

    pub fn finish_yell(&mut self) -> TurnResult {
        if self.in_dungeon() {
            return self.crawl_turn(|c, p, r, sl, _, t| {
                let mut o = crate::crawl::TurnOut::default();
                let end = c.finish(p, r, sl, false, &mut o, t);
                (end, o)
            });
        }
        self.printed.push(crate::items::Out::Char(0x0D));
        self.consume_food(0);
        TurnResult::Passed
    }
}

/// Original E)nter village/town/castle routines all set DS:0/1 to (31,62).
fn entry_square(_map: &WorldMap) -> (u8, u8) {
    (31, 62)
}

/// Inline strings of B (0x316F) and X (0x46D4) in the owned EXE.
mod board_msg {
    pub const BOARD: u16 = 0x3172;
    pub const THINK_AGAIN: u16 = 0x3182;
    pub const WHAT: u16 = 0x31C3;
    pub const HORSE: u16 = 0x31D9;
    pub const SHIP_REFUSED: u16 = 0x3201;
    pub const FRIGATE: u16 = 0x323C;
    pub const PLANE_REFUSED: u16 = 0x3264;
    pub const PLANE: u16 = 0x328C;
    pub const ROCKET: u16 = 0x32AD;
    pub const NO_ANKH: u16 = 0x32BF;
    pub const XIT: u16 = 0x46D7;
    pub const XIT_WHAT: u16 = 0x46E6;
    pub const NOT_HERE: u16 = 0x4715;
    pub const LAUNCH_WHAT: u16 = 0x3AC2;
    pub const LAUNCH_PLANE: u16 = 0x3BFD;
    pub const NO_BUTTON: u16 = 0x3C15;
    pub const FLIGHT_CMD: u16 = 0x3C53;
    pub const NORTH: u16 = 0x3CE8;
    pub const SOUTH: u16 = 0x3D03;
    pub const EAST: u16 = 0x3D1E;
    pub const WEST: u16 = 0x3D39;
    pub const LAND_PLANE: u16 = 0x3D5D;
    pub const LAND_NOT_HERE: u16 = 0x3D75;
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
    fn direction_timeout_prints_pass_beeps_and_costs_no_food() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        let food = st.player.food_hundredths();
        let turns = st.turns;
        assert_eq!(st.start_attack(), TurnResult::NeedDirection);
        assert_eq!(st.message, "Attack--");
        assert_eq!(st.direction_timeout(), TurnResult::Blocked);
        assert_eq!(st.pending, None);
        assert_eq!(st.message, "Attack--Pass");
        assert_eq!(st.player.food_hundredths(), food);
        assert_eq!(st.turns, turns);
        assert_eq!(st.direction_timeout(), TurnResult::Unsupported);
    }

    #[test]
    fn direction_prompts_echo_the_word_and_do_not_print_pass() {
        use crate::monsters::MonsterSlot;
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 22 });
        // A jester one step east, so T then East is a real transaction.
        st.map.set_cell(6, 5, 0x60);
        st.monsters.set_slot(1, MonsterSlot { x: 6, y: 5, hits: 10, cell: 0x60, terrain: 8 });
        st.monsters.set_behavior(1, 0);
        assert_eq!(st.transact(), TurnResult::NeedDirection);
        assert_eq!(st.message, "Transact-");
        let r = st.direction(1, 0);
        assert!(matches!(r, TurnResult::Service { .. }), "{r:?}");
        assert_eq!(st.message, "Transact-East");
        assert!(!st.message.contains("Pass"));
        assert!(!st.message.contains("direction?"));

        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        assert_eq!(st.start_attack(), TurnResult::NeedDirection);
        let _ = st.direction(1, 0);
        assert!(st.message.starts_with("Attack--East"), "{}", st.message);
        assert!(!st.message.contains("Pass"));

        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.transport = crate::rules::TransportKind::Ship;
        assert_eq!(st.fire(), TurnResult::NeedDirection);
        assert_eq!(st.message, "Fire Direct-");
        // F alone plays nothing; the cannon (0x60AC) sounds once, after the direction.
        assert_eq!(crate::speaker::effects_for(&st.message, None), vec![]);
        let r = st.direction(0, -1);
        assert!(st.message.starts_with("Fire Direct-North"), "{}", st.message);
        let hit = matches!(r, TurnResult::Combat { .. }).then_some(true);
        let fx = crate::speaker::effects_for(&st.message, hit);
        assert_eq!(fx.iter().filter(|&&e| e == crate::speaker::Effect::Sweep60ac).count(), 1, "{fx:?}");
        assert_eq!(crate::sfx::sequence(&st.message, &fx)[0], crate::sfx::Sfx::Cannon);

        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.offer();
        assert_eq!(st.message, "Offer gold direct-");
        let r = st.direction(-1, 0);
        assert_eq!(r, TurnResult::Blocked);
        assert_eq!(st.message, "Offer to whom?");
        // The direction was echoed, then CR, then the failure line — "Pass" is not used.
        assert!(!format!("{:?}", st.text.ops).contains("Pass") && !st.message.contains("Pass"));
    }

    #[test]
    fn walk_block_enter_food_and_wrap() {
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        assert_eq!(st.water_scroll, 0);
        st.finish_turn();
        assert_eq!(st.water_scroll, 0, "commands do not themselves step water");
        st.advance_water();
        assert_eq!(st.water_scroll, 4);
        st.advance_water();
        assert_eq!(st.water_scroll, 8);
        st.advance_water();
        assert_eq!(st.water_scroll, 12);
        st.advance_water();
        assert_eq!(st.water_scroll, 0, "four steps wrap the 16-row tile");
        st.water_scroll = 0;
        let p0 = st.prepare_water_phases(6, 20, 20, 10, true, 64, 64);
        assert!(p0.iter().all(|&p| p == 0));
        st.advance_water();
        let p1 = st.prepare_water_phases(7, 20, 20, 10, true, 64, 64);
        assert!(p1.iter().all(|&p| p == 4), "every water cell follows the current phase");
        st.water_scroll = 8;
        let p2 = st.prepare_water_phases(6, 20, 20, 10, true, 64, 64);
        assert!(p2.iter().all(|&p| p == 8), "a pan does not keep a stale water phase");
        assert_eq!(st.try_move(0, -1), TurnResult::Moved); // to (5,4) grass
        assert_eq!(st.message, "North");
        assert_eq!((st.player.x(), st.player.y()), (5, 4));
        assert_eq!(st.player.food_hundredths(), 981);
        assert_eq!(st.turns, 1);

        st.player.set_pos(5, 5);
        assert_eq!(st.try_move(-1, 0), TurnResult::Blocked); // mountain at (4,5)
        assert_eq!((st.player.x(), st.player.y()), (5, 5));
        assert_eq!(st.player.food_hundredths(), 962);

        // Walking onto the town icon is allowed; E)nter requests the interior.
        assert_eq!(st.try_move(2, 0), TurnResult::Moved);
        assert_eq!((st.player.x(), st.player.y()), (7, 5));
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: MapId { group: MapGroup::X, number: 22 } });
        assert!(st.message.contains("Enter-Town"));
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
        let (mut p, map) = grass_world();
        p.set_item(12, 1);
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.player.set_pos(7, 5); // adjacency is not boarding
        assert_eq!(st.board(), TurnResult::Blocked);
        st.player.set_pos(8, 5);
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Ship));
        assert_eq!(st.transport, TransportKind::Ship);
        assert_eq!((st.player.x(), st.player.y()), (8, 5));
        // sail south onto water
        assert_eq!(st.try_move(0, 1), TurnResult::Moved);
        assert_eq!((st.player.x(), st.player.y()), (8, 6));
        // food is not eaten at sea
        assert_eq!(st.player.food(), 10);
        // X deposits the ship on water without moving to adjacent land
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
    fn dungeon_crawl_turns_and_klimb_out() {
        use crate::map::{DungeonMap, MAP_CORE_SIZE as SZ};
        let mut data = vec![0u8; SZ];
        data[0x55] = 0x10; // ladder up at the entry square (5,5), level 0
        data[0x56] = 0x80; // wall ahead at (6,5)
        let d = DungeonMap::parse_named(&data, MapId::parse("MAPX25")).unwrap();
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.return_position = Some((5, 5));
        st.arrive_dungeon(MapId { group: MapGroup::X, number: 25 }, d, MapMonsters::empty());
        st.crawl_tables = crate::crawl::Tables::from_exe(&vec![0; crate::crawl::TABLE_CS as usize + 0x200 + crate::crawl::TABLE_LEN]);
        st.combat_rng = CombatRng { state: [0; 6] };
        assert!(st.in_dungeon());
        let food = st.player.food_hundredths();
        assert_eq!(st.try_move(0, -1), TurnResult::Passed);
        let c = st.crawl.as_ref().unwrap();
        assert_eq!((c.x, c.y, c.level), (5, 5, 0));
        assert!(st.printed.contains(&crate::items::Out::Msg(crate::crawl::msg::BLOCKED)));
        assert_eq!(st.player.food_hundredths(), food - 10);
        assert_eq!(st.try_move(-1, 0), TurnResult::Passed);
        let c = st.crawl.as_ref().unwrap();
        assert_eq!((c.dx, c.dy), (0, 0xFF));
        assert_eq!(st.climb(), TurnResult::NeedPlace { dest: MapId { group: MapGroup::X, number: 20 } });
        assert!(st.crawl.is_none());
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
        assert_eq!(st.exe_messages, vec![crate::rocket::msg::IS_DEAD]);
        assert_eq!((st.player.food(), st.player.gold(), st.player.experience()), (0, 0, 0));
    }
    #[test]
    fn god_mode_keeps_hits_and_life_with_the_same_random_draws() {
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
        // A blow that would kill: undone, and the RNG moved exactly as without God mode.
        st.player.set_hits(damage - 1);
        let mut plain = st.clone();
        st.god_mode = true;
        st.finish_turn();
        plain.finish_turn();
        assert!(!plain.alive() && st.alive());
        assert_eq!(st.combat_rng.state, plain.combat_rng.state, "same random sequence");
        assert_eq!(st.player.hits(), damage - 1, "Hits never fall");
        assert_eq!((st.player.food(), st.player.gold()), (10, 200), "death's zeroing undone");
        assert!(st.exe_messages.is_empty());
        // Swamp and force field cost no Hits; starvation empties the larder instead of killing.
        st.map.set_cell(10, 9, 4); // swamp
        st.monsters = MapMonsters::empty();
        assert_eq!(st.try_move(0, -1), TurnResult::Moved);
        assert_eq!(st.player.hits(), damage - 1);
        st.player.set_food_hundredths(9);
        assert_eq!(st.wait(), TurnResult::Passed);
        assert_eq!(st.player.food_hundredths(), 0);
        assert_eq!(st.try_move(0, 1), TurnResult::Moved);
        assert!(st.alive());
        // Off again: the original rules.
        st.god_mode = false;
        assert_eq!(st.try_move(0, 1), TurnResult::Dead);
    }

    #[test]
    fn god_mode_blow_that_lands_kills_and_misses_still_miss() {
        let (mut p, mut map) = grass_world();
        p.set_pos(10, 10);
        p.set_byte(off::AGI, 0x80); // every hit roll succeeds
        map.set_cell(11, 10, 48);
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        enable_synthetic_combat(&mut st);
        st.monsters.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 250, cell: 48, terrain: 8 });
        let mut plain = st.clone();
        plain.start_attack();
        assert_eq!(plain.direction(1, 0), TurnResult::Combat { dealt: battle::player_damage(&plain.player), killed: false });
        st.god_mode = true;
        st.start_attack();
        assert!(matches!(st.direction(1, 0), TurnResult::Combat { killed: true, .. }));
        assert_eq!(st.monsters.slot(31).cell, 0);
        // AGI 0: the roll fails, God mode or not.
        st.monsters.set_slot(30, MonsterSlot { x: 11, y: 10, hits: 10, cell: 48, terrain: 8 });
        st.player.set_byte(off::AGI, 0);
        st.start_attack();
        assert_eq!(st.direction(1, 0), TurnResult::Combat { dealt: 0, killed: false });
    }

    #[test]
    fn food_use_full_half_and_off() {
        let walk = |mode: crate::qol::FoodUse, steps: usize| {
            let (p, map) = grass_world();
            let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
            st.food = crate::qol::FoodMeter::new(mode);
            for i in 0..steps {
                st.player.set_pos(5, 5);
                assert_eq!(st.try_move(0, if i % 2 == 0 { -1 } else { 1 }), TurnResult::Moved);
                st.wait();
            }
            st.player.food_hundredths()
        };
        use crate::qol::FoodUse;
        // Each round: a 0.19 step and a 0.10 wait.
        assert_eq!(walk(FoodUse::Original, 10), 1000 - 290);
        assert_eq!(walk(FoodUse::Half, 10), 1000 - 145);
        assert_eq!(walk(FoodUse::Off, 10), 1000);
        // Half runs out at twice the distance; Off never does.
        let (p, map) = grass_world();
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.food = crate::qol::FoodMeter::new(FoodUse::Half);
        st.player.set_food_hundredths(10);
        assert_eq!(st.wait(), TurnResult::Passed);
        assert_eq!(st.wait(), TurnResult::Passed);
        assert_eq!(st.player.food_hundredths(), 0);
        assert_eq!(st.wait(), TurnResult::Starved);
    }

    #[test]
    fn default_options_are_the_original_engine() {
        let (p, map) = grass_world();
        let st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        assert!(!st.god_mode);
        assert!(st.thief_steal);
        assert!(st.vehicle_facing);
        assert!(!st.face_left && st.parked_left.is_empty(), "a new game faces right");
        assert_eq!(st.food, crate::qol::FoodMeter::default());
        assert_eq!(st.food.mode, crate::qol::FoodUse::Original);
        assert_eq!(crate::crawl::CrawlOpts::default(), crate::crawl::CrawlOpts { god: false, food_cost: 0x10, thief_steal: true });
    }

    #[test]
    fn vehicle_faces_last_sideways_move_and_parks_with_it() {
        let (mut p, mut map) = grass_world();
        // A horse on open grass, away from the mountain and the orc.
        map.set_cell(10, 5, 17 * 4);
        p.set_pos(10, 5);
        let id = MapId { group: MapGroup::X, number: 20 };
        let mut st = PlayState::new(p, map, id);
        assert!(!st.face_left, "a horse starts facing right");
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Horse));
        assert!(!st.face_left);
        assert_eq!(st.try_move(-1, 0), TurnResult::Moved);
        assert!(st.face_left);
        assert_eq!(st.try_move(0, -1), TurnResult::Moved);
        assert_eq!(st.try_move(0, 1), TurnResult::Moved);
        assert!(st.face_left, "up and down keep the facing");
        let (x, y) = (st.player.x(), st.player.y());
        assert_eq!(st.exit_craft(), TurnResult::Dismounted);
        assert!(st.parked_left.contains(&(id, x, y)), "parked facing left");
        assert!(!st.face_left, "on foot faces right until the next craft");
        st.player.set_pos(x, y);
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Horse));
        assert!(st.face_left && st.parked_left.is_empty(), "boarding again keeps it");
        assert_eq!(st.try_move(1, 0), TurnResult::Moved);
        assert!(!st.face_left);
        // A blocked west try still faces left.
        st.player.set_pos(5, 5);
        assert_eq!(st.try_move(-1, 0), TurnResult::Blocked);
        assert!(st.face_left);
        st.vehicle_facing = false;
        assert!(!st.craft_flip(17, st.player.x(), st.player.y(), true, false), "the option off never mirrors");
        st.vehicle_facing = true;
        assert!(!st.craft_flip(17, st.player.x(), st.player.y(), true, false), "original horse faces left, so a left facing is not mirrored");
        assert!(st.craft_flip(17, st.player.x(), st.player.y(), true, true), "enhanced horse faces right: facing left is mirrored");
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
    #[test]
    fn all_overhead_settlement_edges_return_without_charging_a_step() {
        for ones in 1..=3 {
            for (x, y, dx, dy) in [(0, 10, -1, 0), (63, 10, 1, 0), (10, 0, 0, -1), (10, 63, 0, 1)] {
                let (p, map) = grass_world();
                let mut st = PlayState::new(p, map, MapId::parse("MAPX20").unwrap());
                st.map_id = MapId::parse(&format!("MAPX2{ones}")).unwrap();
                st.player.set_pos(x, y);
                let food = st.player.food_hundredths();
                assert_eq!(st.try_move(dx, dy), TurnResult::NeedPlace { dest: MapId::parse("MAPX20").unwrap() });
                assert_eq!(st.player.food_hundredths(), food);
            }
        }
    }

    #[test]
    fn item_commands_take_one_turn_and_write_back() {
        let (mut p, mut map) = grass_world();
        map.set_cell(5, 5, 22 * 4); // sword under the party
        p.set_byte(0xA5, 1); // helm
        p.set_byte(0xAD, 0x10); // coins
        let mut st = PlayState::new(p, map, MapId { group: MapGroup::X, number: 20 });
        st.combat_rng = CombatRng { state: [0; 6] };
        let food = st.player.food_hundredths();
        assert_eq!(st.get(), TurnResult::Passed);
        assert_eq!(st.map.cell(5, 5), 8);
        assert_eq!(st.player.byte(0x41), 1); // first roll 1: weapon 1
        assert_eq!(st.turns, 1);
        assert_eq!(st.player.food_hundredths(), food);
        assert_eq!(st.negate(), TurnResult::Passed);
        assert_eq!((st.player.byte(0xAD), st.combat_status.freeze), (0x09, 0x14));
        assert_eq!(st.view(), TurnResult::HelmView);
        assert_eq!(st.player.byte(0xA5), 0);
        assert_eq!(st.helm_view.as_ref().map(Vec::len), Some(4096));
        assert_eq!(st.close_helm_view(), TurnResult::Passed);
        assert!(st.helm_view.is_none());
        assert_eq!(st.start_steal(), TurnResult::NeedDirection);
        assert_eq!(st.direction(1, 0), TurnResult::Passed);
        assert_eq!(st.turns, 4);
        assert_eq!(st.player.byte(crate::save::off::MAP_ONES), 0);
    }
}
