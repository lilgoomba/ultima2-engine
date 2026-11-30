//! Overhead combat, independently implemented from docs/SPEC.md §15.
//! MONSTERS is drawing data; per-map MON records are authoritative here.
use crate::map::{MapId, WorldMap};
use crate::monsters::{MapMonsters, MonsterSlot};
use crate::rules::TransportKind;
use crate::save::{off, PlayerRecord};

#[derive(Debug, Clone)]
pub struct CombatRng {
    pub state: [u8; 6],
}
impl CombatRng {
    pub fn seeded(seed: u8) -> Self {
        Self { state: [seed.wrapping_add(1), seed.wrapping_add(1), seed, seed, seed, seed] }
    }
    pub fn from_clock() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Self::seeded((t.as_millis() / 55) as u8)
    }
    pub fn byte(&mut self) -> u8 {
        let first = self.state[1] as u16 + self.state[4] as u16 + 1;
        let value = ((first & 255) + self.state[5] as u16 + (first >> 8)) as u8;
        self.state.copy_within(1..5, 2);
        self.state[0] = value;
        self.state[1] = value;
        value
    }
}
#[derive(Debug, Clone, Copy)]
pub struct SpawnRule {
    pub terrain: u8,
    pub cell: u8,
    pub hits: u8,
}
#[derive(Debug, Clone)]
pub struct OverheadRules {
    pub spawns: [SpawnRule; 9],
}
#[derive(Debug, Clone, Default)]
pub struct CombatStatus {
    pub freeze: u8,
    pub legs: u8,
    pub arms: u8,
    pub sleep: u8,
}
impl CombatStatus {
    pub fn tick(&mut self) {
        self.freeze = self.freeze.saturating_sub(1);
        self.legs = self.legs.saturating_sub(1);
        self.arms = self.arms.saturating_sub(1);
        self.sleep = self.sleep.saturating_sub(1);
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum AttackOutcome {
    Miss,
    Hit {
        damage: u8,
        killed: bool,
        gold: u16,
        experience: u16,
    },
    /// A blow Minax survived: she moves to the transposed square (SPEC §27).
    MinaxFled,
    /// Minax's hits were exceeded: the caller runs the ending (SPEC §27).
    MinaxSlain,
}
impl AttackOutcome {
    /// The original's text after the target line: "--Miss" (0x3009), the
    /// kill line, or "She's gone!!!" (CR is 0x8D).
    pub fn text(&self) -> String {
        match self {
            AttackOutcome::Miss => "--Miss".into(),
            AttackOutcome::Hit { killed: true, gold, experience, .. } => format!("\rKilled--Gold+{gold:02}--Exp.+{experience:02}"),
            AttackOutcome::Hit { .. } | AttackOutcome::MinaxSlain => String::new(),
            AttackOutcome::MinaxFled => "\rShe's gone!!!".into(),
        }
    }
}
#[derive(Debug, Default)]
pub struct MonsterTurn {
    pub damage: u16,
    pub died: bool,
    pub events: Vec<String>,
    /// CS:0BB9 prelude: planet-only `inc [0x20]` when a monster steps onto the party.
    pub engagements: u8,
    /// CS:0BB9 prelude: `inc [0x21]` when that step fails the armour roll.
    pub engagement_hits: u8,
}

pub fn player_damage(player: &PlayerRecord) -> u8 {
    // Valid ready indices cannot overflow; preserve the byte arithmetic too.
    player.byte(off::STR).wrapping_add(player.ready_weapon().wrapping_mul(8)) / 4
}
fn bcd(v: u8) -> u16 {
    (v >> 4) as u16 * 10 + (v & 15) as u16
}
/// `clc; adc al, amount; daa` on the raw count byte (modulo 100 for packed
/// decimal; non-decimal bytes follow the CPU's adjust as the original does).
fn add_count(p: &mut PlayerRecord, offset: usize, amount: u8) {
    p.set_byte(offset, crate::items::bcd_add(p.byte(offset), amount));
}
fn item(p: &PlayerRecord, i: usize) -> bool {
    p.byte(off::ITEMS + i) != 0
}

pub struct Battlefield<'a> {
    pub player: &'a mut PlayerRecord,
    pub map: &'a mut WorldMap,
    pub monsters: &'a mut MapMonsters,
    pub id: MapId,
}

pub fn attack(field: &mut Battlefield<'_>, x: i32, y: i32, rng: &mut CombatRng) -> AttackOutcome {
    attack_as(field, x, y, rng, false)
}

/// [`attack`]; with `sure_kill` (God mode, docs/ENHANCEMENTS.md) a blow that
/// lands kills, Minax included. Misses, the hit roll and every random draw
/// are unchanged.
pub fn attack_as(field: &mut Battlefield<'_>, x: i32, y: i32, rng: &mut CombatRng, sure_kill: bool) -> AttackOutcome {
    let id = field.id;
    let Some(i) = target(field.monsters, x, y) else {
        return AttackOutcome::Miss;
    };
    let monsters = &mut *field.monsters;
    if rng.byte() / 2 >= field.player.byte(off::AGI) {
        return AttackOutcome::Miss;
    }
    if id.ones() != 0 {
        for guard in 0..8 {
            monsters.set_behavior(guard, 1);
        }
        monsters.set_behavior(i, 1);
    }
    let damage = player_damage(field.player);
    strike(field, i, damage, rng, sure_kill)
}

/// F)ire (0x37C1): ship cannons. Same adjacent-target search as A)ttack but no
/// paralysis check, no hit roll and no guard anger; damage is `rnd | 0x20`.
/// The caller checks the craft (only tile 0x24 fires; others print " what?").
pub fn fire(field: &mut Battlefield<'_>, x: i32, y: i32, rng: &mut CombatRng) -> AttackOutcome {
    fire_as(field, x, y, rng, false)
}

/// [`fire`]; with `sure_kill` (God mode) the shot kills.
pub fn fire_as(field: &mut Battlefield<'_>, x: i32, y: i32, rng: &mut CombatRng, sure_kill: bool) -> AttackOutcome {
    let Some(i) = target(field.monsters, x, y) else {
        return AttackOutcome::Miss;
    };
    let damage = rng.byte() | 0x20;
    strike(field, i, damage, rng, sure_kill)
}

fn target(monsters: &MapMonsters, x: i32, y: i32) -> Option<usize> {
    (1..32).rev().find(|&i| {
        let s = monsters.slot(i);
        s.cell != 0 && s.x as i32 == x && s.y as i32 == y
    })
}

/// The shared damage path (0x2E19).
fn strike(field: &mut Battlefield<'_>, i: usize, damage: u8, rng: &mut CombatRng, sure_kill: bool) -> AttackOutcome {
    let player = &mut *field.player;
    let map = &mut *field.map;
    let monsters = &mut *field.monsters;
    let mut s = monsters.slot(i);
    if damage <= s.hits && !sure_kill {
        s.hits -= damage;
        if s.cell != 0x40 {
            monsters.set_slot(i, s);
            return AttackOutcome::Hit { damage, killed: false, gold: 0, experience: 0 };
        }
        // 0x2E38: restore the square, then move to (y, x); the remembered
        // terrain byte is kept and the new square's own terrain is overwritten.
        map.set_cell(s.x as usize, s.y as usize, s.terrain);
        (s.x, s.y) = (s.y, s.x);
        map.set_cell(s.x as usize, s.y as usize, s.cell);
        monsters.set_slot(i, s);
        monsters.set_behavior(i, 0x84);
        return AttackOutcome::MinaxFled;
    }
    map.set_cell(s.x as usize, s.y as usize, s.terrain);
    if s.cell == 0x40 {
        return AttackOutcome::MinaxSlain;
    }
    match s.cell {
        0x60 => add_count(player, off::KEYS, 2),
        0xFC => {
            if rng.byte() < 64 {
                add_count(player, off::TOOLS, 1);
            }
            let i = (rng.byte() & 15) as usize;
            if i != 0 {
                add_count(player, off::ITEMS + i, 1);
            }
        }
        0xF0 => {
            if rng.byte() < 64 {
                add_count(player, off::ITEMS + 5, 1);
            }
            let torches = (rng.byte() & 3) + 1;
            add_count(player, off::TORCHES, torches);
        }
        0xF8 => {
            let i = (rng.byte() & 1) as usize + 1;
            add_count(player, off::ITEMS + i, 1);
        }
        _ => {}
    }
    monsters.set_slot(i, MonsterSlot::empty());
    let gold = bcd((rng.byte() & 0x17) | 1);
    let experience = (rng.byte() & 3) as u16 + 1;
    player.set_gold((player.gold() + gold) % 10000);
    player.set_experience((player.experience() + experience) % 10000);
    AttackOutcome::Hit { damage, killed: true, gold, experience }
}

fn step(p: u8, m: u8) -> i8 {
    (p.wrapping_sub(m).wrapping_mul(4) as i8).signum()
}
fn shifted(v: u8, d: i8) -> u8 {
    v.wrapping_add(d as u8) & 63
}
fn near(a: u8, b: u8) -> bool {
    (a.wrapping_sub(b) as i8).unsigned_abs() < 3
}
fn passable(cell: u8, creature: u8, x: u8, y: u8, town: bool, frozen: bool) -> bool {
    if frozen || (town && (x == 0 || y == 0)) {
        return false;
    }
    if creature == 0x2C || creature == 0x48 {
        return cell == 0;
    }
    if creature < 0x78 && cell == 0x5C {
        return true;
    }
    !matches!(cell, 0 | 4 | 16) && (cell < 20 || cell == 0x70)
}
fn relocate(monsters: &mut MapMonsters, map: &mut WorldMap, i: usize, x: u8, y: u8) {
    let mut s = monsters.slot(i);
    map.set_cell(s.x as usize, s.y as usize, s.terrain);
    s.x = x;
    s.y = y;
    s.terrain = map.cell(x as usize, y as usize);
    map.set_cell(x as usize, y as usize, s.cell);
    monsters.set_slot(i, s);
}
fn special(cell: u8, p: &mut PlayerRecord, status: &mut CombatStatus, rng: &mut CombatRng, aggregate: &mut u8, events: &mut Vec<String>) {
    let (protection, label) = match cell {
        0x34 => (3, "Legs paralyzed"),
        0x38 => (4, "Arms paralyzed"),
        0x3C => (14, "Sleep spell"),
        0xF8 => {
            *aggregate = aggregate.wrapping_add(64);
            events.push("Magic missile".into());
            return;
        }
        _ => return,
    };
    if item(p, protection) && rng.byte() >= 64 {
        events.push(format!("Saved from {label}"));
        return;
    }
    let duration = rng.byte() & 15;
    match cell {
        0x34 => status.legs = duration,
        0x38 => status.arms = duration,
        _ => status.sleep = duration,
    }
    events.push(label.into());
}

/// Existing creatures act in descending slot order, then one spawn attempt,
/// then one combined BCD damage roll. Does not tick doors or status counters.
pub fn monsters_turn(field: &mut Battlefield<'_>, transport: TransportKind, skip_horse: bool, status: &mut CombatStatus, rules: &OverheadRules, rng: &mut CombatRng, thief_steal: bool) -> MonsterTurn {
    let id = field.id;
    let player = &mut *field.player;
    let map = &mut *field.map;
    let monsters = &mut *field.monsters;
    let town = id.ones() != 0;
    let mut result = MonsterTurn::default();
    let mut aggregate = 0u8;
    let forest = map.cell(player.x() as usize, player.y() as usize) / 4 == 3;
    for i in (if town { 0 } else { 1 }..32).rev() {
        'act: {
            let s = monsters.slot(i);
            if s.cell == 0 {
                break 'act;
            }
            if !town && transport == TransportKind::Horse && skip_horse && !matches!(s.cell, 0x48 | 0x3C | 0x2C) {
                break 'act;
            }
            let mode = if town { monsters.behavior(i) } else { 1 };
            if mode == 0 || mode >= 128 {
                break 'act;
            }
            if mode >= 3 {
                let (mut dx, mut dy) = monsters.wander(i);
                if rng.byte() < 64 {
                    dx = (rng.byte() as i8).signum();
                    dy = (rng.byte() as i8).signum();
                    monsters.set_wander(i, dx, dy);
                }
                let x = shifted(s.x, dx);
                let y = shifted(s.y, dy);
                if (4..60).contains(&x) && (4..60).contains(&y) && x != player.x() && y != player.y() && matches!(map.cell(x as usize, y as usize), 8 | 0x70) {
                    relocate(monsters, map, i, x, y);
                }
                break 'act;
            }
            if mode == 1 && near(player.x(), s.x) && near(player.y(), s.y) && rng.byte() < 32 {
                special(s.cell, player, status, rng, &mut aggregate, &mut result.events);
            }
            let mut dx = step(player.x(), s.x);
            let mut dy = step(player.y(), s.y);
            if mode == 1 && s.hits < 15 {
                dx = -dx;
                dy = -dy;
            }
            let x = shifted(s.x, dx);
            let y = shifted(s.y, dy);
            if mode == 1 && (x, y) == (player.x(), player.y()) {
                // Planet maps only: the 0x0B4D / 0x0B79 counters feed CS:0BB9.
                if !town {
                    result.engagements = result.engagements.wrapping_add(1);
                }
                if s.cell == 0xFC && rng.byte() < 64 {
                    let n = (rng.byte() & 15) as usize;
                    if thief_steal && item(player, n) {
                        player.set_byte(off::ITEMS + n, crate::items::bcd_dec(player.byte(off::ITEMS + n)));
                        result.events.push("A thief stole an item".into());
                    }
                }
                let roll = rng.byte();
                if roll < 128 && (roll & 7) >= player.ready_armor() {
                    if !town {
                        result.engagement_hits = result.engagement_hits.wrapping_add(1);
                    }
                    aggregate = aggregate.wrapping_add((s.hits >> 2) + 1);
                    if forest {
                        aggregate = aggregate.wrapping_mul(2);
                    }
                }
                break 'act;
            }
            if s.hits < 16 {
                let mut healed = s;
                healed.hits += 1;
                monsters.set_slot(i, healed);
            }
            for (x, y) in [(x, y), (s.x, y), (x, s.y)] {
                // The original skips the Y-only attempt if its delta is zero.
                if x == s.x && y == s.y {
                    break 'act;
                }
                if passable(map.cell(x as usize, y as usize), s.cell, x, y, town, status.freeze != 0) {
                    if (x, y) != (player.x(), player.y()) {
                        relocate(monsters, map, i, x, y);
                    }
                    break;
                }
            }
        }
        // Town loop 0x1240: after every slot's action, Minax strikes from
        // within 3 squares (0x118E), 100 hits per cry.
        let s = monsters.slot(i);
        let close = |a: u8, b: u8| (a.wrapping_sub(b) as i8).unsigned_abs() < 4;
        if town && s.cell == 0x40 && close(s.x, player.x()) && close(s.y, player.y()) {
            result.events.push("Minax cries: Die fool!".into());
            let (hi, borrow) = crate::crawl::sbb_das(player.byte(off::HITS), 1, false);
            player.set_byte(off::HITS, hi);
            if borrow {
                die(player);
                result.died = true;
                return result;
            }
        }
    }
    if !town {
        spawn(player, map, monsters, rules, rng);
    }
    if aggregate != 0 {
        let raw_damage = (rng.byte() & aggregate & 0x77) + 1;
        let base = bcd(raw_damage);
        // The town penalty is applied after base subtraction, in the high BCD byte.
        result.damage = base + if town { id.ones() as u16 * 100 } else { 0 };
        if player.hits() < result.damage {
            die(player);
            result.died = true;
        } else {
            player.set_hits(player.hits() - result.damage);
        }
    }
    result
}
/// Death at 0xE62 clears hits, food, gold and experience.
fn die(player: &mut PlayerRecord) {
    player.set_hits(0);
    player.set_food_hundredths(0);
    player.set_gold(0);
    player.set_experience(0);
}
fn spawn(player: &mut PlayerRecord, map: &mut WorldMap, monsters: &mut MapMonsters, rules: &OverheadRules, rng: &mut CombatRng) {
    let Some(i) = (1..32).rev().find(|&i| monsters.slot(i).cell == 0) else {
        return;
    };
    let x = rng.byte();
    if x >= 63 {
        return;
    }
    // Original writes tentative coordinates into the free slot even when a
    // later check fails. Preserve these inactive/stale bytes in saves too.
    let mut candidate = monsters.slot(i);
    candidate.x = x;
    monsters.set_slot(i, candidate);
    let y = rng.byte();
    if y >= 128 {
        return;
    }
    let y = y & 63;
    let counter = player.byte(off::SPAWN_COUNTER).wrapping_add(1);
    let slot = if counter == 0 { 8 } else { counter.trailing_zeros() as usize };
    let r = rules.spawns[slot];
    let terrain = map.cell(x as usize, y as usize);
    candidate.y = y;
    candidate.terrain = terrain;
    monsters.set_slot(i, candidate);
    if terrain == r.terrain {
        player.set_byte(off::SPAWN_COUNTER, counter);
        monsters.set_slot(i, MonsterSlot { x, y, hits: r.hits, cell: r.cell, terrain });
        map.set_cell(x as usize, y as usize, r.cell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapGroup;
    fn id(ones: u8) -> MapId {
        MapId { group: MapGroup::X, number: 20 + ones }
    }
    fn setup() -> (PlayerRecord, WorldMap, MapMonsters) {
        let mut p = PlayerRecord::empty();
        p.set_map_id(id(0)).unwrap();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_byte(off::AGI, 0x99);
        (p, WorldMap::parse_named(&vec![8; 4096], Some(id(0))).unwrap(), MapMonsters::empty())
    }
    fn field<'a>(p: &'a mut PlayerRecord, map: &'a mut WorldMap, mon: &'a mut MapMonsters, ones: u8) -> Battlefield<'a> {
        Battlefield { player: p, map, monsters: mon, id: id(ones) }
    }
    fn put(map: &mut WorldMap, mon: &mut MapMonsters, i: usize, x: u8, y: u8, hits: u8, cell: u8) {
        let terrain = map.cell(x as usize, y as usize);
        map.set_cell(x as usize, y as usize, cell);
        mon.set_slot(i, MonsterSlot { x, y, hits, cell, terrain });
    }
    fn first(roll: u8) -> CombatRng {
        CombatRng { state: [0, 0, 0, 0, 0, roll.wrapping_sub(1)] }
    }
    fn no_spawn() -> OverheadRules {
        // wholly synthetic table, deliberately no matching terrain
        OverheadRules { spawns: [SpawnRule { terrain: 255, cell: 48, hits: 16 }; 9] }
    }
    fn turn(p: &mut PlayerRecord, map: &mut WorldMap, mon: &mut MapMonsters, ones: u8, rng: &mut CombatRng) -> MonsterTurn {
        monsters_turn(&mut field(p, map, mon, ones), TransportKind::Foot, false, &mut CombatStatus::default(), &no_spawn(), rng, true)
    }
    #[test]
    fn accuracy_is_raw_agility_compared_to_half_random_byte() {
        let (mut p, mut map, mut mon) = setup();
        put(&mut map, &mut mon, 31, 11, 10, 255, 48);
        for decimal in 0..100u8 {
            let raw = (decimal / 10) * 16 + decimal % 10;
            p.set_byte(off::AGI, raw);
            let mut hits = 0;
            for roll in 0..=255u8 {
                let outcome = attack(&mut field(&mut p, &mut map, &mut mon, 0), 11, 10, &mut first(roll));
                assert_eq!(matches!(outcome, AttackOutcome::Hit { .. }), roll / 2 < raw);
                hits += usize::from(matches!(outcome, AttackOutcome::Hit { .. }));
            }
            assert_eq!(hits, (raw as usize * 2).min(256));
        }
    }
    #[test]
    fn equipped_weapon_damage_uses_raw_strength_including_unarmed_zero() {
        let (mut p, _, _) = setup();
        for decimal in 0..100u8 {
            for w in 0..10 {
                let raw = (decimal / 10) * 16 + decimal % 10;
                p.set_byte(off::STR, raw);
                p.set_ready_weapon(w);
                assert_eq!(player_damage(&p), raw / 4 + 2 * w);
            }
        }
        p.set_byte(off::STR, 0x99);
        p.set_ready_weapon(9);
        assert_eq!(player_damage(&p), 56);
        p.set_byte(off::STR, 0);
        p.set_ready_weapon(0);
        assert_eq!(player_damage(&p), 0);
    }
    #[test]
    fn exact_damage_does_not_kill_then_borrow_restores_terrain_and_wraps_rewards() {
        let (mut p, mut map, mut mon) = setup();
        p.set_ready_weapon(2);
        p.set_gold(9999);
        p.set_experience(9999);
        p.set_byte(off::KEYS, 0x99);
        put(&mut map, &mut mon, 31, 11, 10, 4, 0x60);
        mon.set_behavior(31, 3);
        mon.set_wander(31, -1, 1);
        let r = attack(&mut field(&mut p, &mut map, &mut mon, 2), 11, 10, &mut first(255));
        assert!(matches!(r, AttackOutcome::Hit { damage: 4, killed: false, .. }));
        assert_eq!(mon.slot(31).hits, 0);
        assert_eq!(mon.slot(31).cell, 0x60);
        assert_eq!(mon.behavior(31), 1);
        for i in 0..8 {
            assert_eq!(mon.behavior(i), 1);
        }
        let r = attack(&mut field(&mut p, &mut map, &mut mon, 2), 11, 10, &mut first(255));
        let AttackOutcome::Hit { killed: true, gold, experience, .. } = r else { panic!("{r:?}") };
        assert_eq!(p.gold(), (9999 + gold) % 10000);
        assert_eq!(p.experience(), (9999 + experience) % 10000);
        assert_eq!(p.keys(), 1);
        assert_eq!(map.cell(11, 10), 8);
        assert_eq!(mon.slot(31), MonsterSlot::empty());
        assert_eq!(mon.behavior(31), 1);
        assert_eq!(mon.wander(31), (-1, 1));
    }
    #[test]
    fn no_phantom_kills_no_slot_zero_target_and_no_map_edge_wrap() {
        let (mut p, mut map, mut mon) = setup();
        let mut rng = first(0);
        let before = rng.state;
        map.set_cell(11, 10, 48);
        put(&mut map, &mut mon, 0, 11, 10, 1, 48);
        assert_eq!(attack(&mut field(&mut p, &mut map, &mut mon, 0), 11, 10, &mut rng), AttackOutcome::Miss);
        assert_eq!(rng.state, before);
        assert_eq!(p.gold(), 0);
        mon.set_slot(0, MonsterSlot::empty());
        p.set_pos(0, 10);
        put(&mut map, &mut mon, 31, 63, 10, 1, 48);
        assert_eq!(attack(&mut field(&mut p, &mut map, &mut mon, 0), -1, 10, &mut rng), AttackOutcome::Miss);
        assert_eq!(mon.slot(31).hits, 1);
    }
    #[test]
    fn highest_matching_slot_wins_and_misses_do_not_anger_guards() {
        let (mut p, mut map, mut mon) = setup();
        put(&mut map, &mut mon, 1, 11, 10, 64, 48);
        put(&mut map, &mut mon, 31, 11, 10, 64, 48);
        p.set_ready_weapon(2);
        p.set_byte(off::AGI, 0);
        assert_eq!(attack(&mut field(&mut p, &mut map, &mut mon, 1), 11, 10, &mut first(0)), AttackOutcome::Miss);
        assert_eq!(mon.behavior(1), 0);
        p.set_byte(off::AGI, 0x99);
        attack(&mut field(&mut p, &mut map, &mut mon, 1), 11, 10, &mut first(255));
        assert_eq!(mon.slot(31).hits, 60);
        assert_eq!(mon.slot(1).hits, 64);
    }
    #[test]
    fn armor_connects_for_exactly_eight_minus_armor_of_sixteen_cases() {
        for armor in 0..7 {
            let mut connected = 0;
            for roll in 0..=255u8 {
                let (mut p, mut map, mut mon) = setup();
                p.set_ready_armor(armor);
                put(&mut map, &mut mon, 31, 11, 10, 16, 48);
                // First roll 200 suppresses specials; second roll is controlled.
                let state = if roll == 0 { [0, 0, 0, 54, 1, 198] } else { [0, 0, 0, if roll < 201 { roll.wrapping_sub(202) } else { roll - 201 }, 0, 199] };
                let mut rng = CombatRng { state };
                let mut check = rng.clone();
                assert_eq!(check.byte(), 200);
                assert_eq!(check.byte(), roll);
                let r = turn(&mut p, &mut map, &mut mon, 0, &mut rng);
                let hit = roll < 128 && (roll & 7) >= armor;
                assert_eq!(r.damage != 0, hit);
                connected += usize::from(hit);
            }
            assert_eq!(connected, (8 - armor) as usize * 16);
        }
    }
    #[test]
    fn flee_and_regeneration_thresholds_are_different() {
        for (hp, x, after) in [(14, 13, 15), (15, 11, 16), (16, 11, 16)] {
            let (mut p, mut map, mut mon) = setup();
            put(&mut map, &mut mon, 31, 12, 10, hp, 48);
            turn(&mut p, &mut map, &mut mon, 0, &mut first(255));
            assert_eq!((mon.slot(31).x, mon.slot(31).hits), (x, after));
        }
    }
    #[test]
    fn diagonal_then_y_then_x_with_terrain_restore_and_freeze() {
        let (mut p, mut map, mut mon) = setup();
        p.set_pos(8, 8);
        map.set_cell(9, 9, 16);
        put(&mut map, &mut mon, 31, 10, 10, 64, 48);
        turn(&mut p, &mut map, &mut mon, 0, &mut first(255));
        assert_eq!((mon.slot(31).x, mon.slot(31).y), (10, 9));
        assert_eq!(map.cell(10, 10), 8);
        let mut status = CombatStatus { freeze: 2, ..CombatStatus::default() };
        monsters_turn(&mut field(&mut p, &mut map, &mut mon, 0), TransportKind::Foot, false, &mut status, &no_spawn(), &mut first(255), true);
        assert_eq!((mon.slot(31).x, mon.slot(31).y), (10, 9));
    }
    #[test]
    fn horse_skips_land_monsters_but_not_sea_monsters() {
        let (mut p, mut map, mut mon) = setup();
        map.cells.fill(0);
        put(&mut map, &mut mon, 31, 12, 10, 64, 48);
        put(&mut map, &mut mon, 30, 10, 12, 64, 0x2c);
        monsters_turn(&mut field(&mut p, &mut map, &mut mon, 0), TransportKind::Horse, true, &mut CombatStatus::default(), &no_spawn(), &mut first(255), true);
        assert_eq!((mon.slot(31).x, mon.slot(31).y), (12, 10));
        assert_eq!((mon.slot(30).x, mon.slot(30).y), (10, 11));
    }
    #[test]
    fn town_modes_follow_and_wander_do_not_become_guessed_attacks() {
        for mode in [0, 2, 0x80, 0x81] {
            let (mut p, mut map, mut mon) = setup();
            put(&mut map, &mut mon, 31, 11, 10, 64, 48);
            mon.set_behavior(31, mode);
            let r = turn(&mut p, &mut map, &mut mon, 2, &mut first(255));
            assert_eq!(r.damage, 0);
            assert_eq!((mon.slot(31).x, mon.slot(31).y), (11, 10));
        }
        let (mut p, mut map, mut mon) = setup();
        p.set_pos(9, 8);
        put(&mut map, &mut mon, 31, 10, 10, 64, 48);
        mon.set_behavior(31, 3);
        mon.set_wander(31, -1, 0);
        turn(&mut p, &mut map, &mut mon, 2, &mut first(255));
        assert_eq!((mon.slot(31).x, mon.slot(31).y), (10, 10)); // candidate shares party's x
    }
    #[test]
    fn specials_use_protection_rolls_and_wizard_bypasses_armor() {
        for (cell, protection) in [(0x34, 3), (0x38, 4), (0x3c, 14)] {
            for protected in [false, true] {
                let (mut p, mut map, mut mon) = setup();
                put(&mut map, &mut mon, 31, 12, 10, 64, cell);
                if protected {
                    p.set_byte(off::ITEMS + protection, 1);
                }
                let mut status = CombatStatus::default();
                monsters_turn(&mut field(&mut p, &mut map, &mut mon, 0), TransportKind::Foot, false, &mut status, &no_spawn(), &mut first(0), true);
                let duration = match cell {
                    0x34 => status.legs,
                    0x38 => status.arms,
                    _ => status.sleep,
                };
                assert_eq!(duration, if protected { 2 } else { 1 });
            }
        }
        let (mut p, mut map, mut mon) = setup();
        p.set_ready_armor(6);
        put(&mut map, &mut mon, 31, 12, 10, 64, 0xf8);
        let r = turn(&mut p, &mut map, &mut mon, 0, &mut first(0));
        assert!(r.damage > 0);
        assert!(r.events.iter().any(|e| e == "Magic missile"));
    }

    #[test]
    fn planet_step_on_player_counts_engagements_and_armour_hits() {
        let (mut p, mut map, mut mon) = setup();
        p.set_ready_armor(0);
        put(&mut map, &mut mon, 31, 11, 10, 20, 48);
        // first() yields R, then R+1. R=32 skips the near-special; 33 fails armour 0.
        let r = turn(&mut p, &mut map, &mut mon, 0, &mut first(32));
        assert_eq!(r.engagements, 1);
        assert_eq!(r.engagement_hits, 1);
        assert!(r.damage != 0);

        let (mut p, mut map, mut mon) = setup();
        p.set_ready_armor(7);
        put(&mut map, &mut mon, 31, 11, 10, 20, 48);
        let r = turn(&mut p, &mut map, &mut mon, 0, &mut first(32));
        assert_eq!(r.engagements, 1);
        assert_eq!(r.engagement_hits, 0);
        assert_eq!(r.damage, 0);

        // Towns do not use the CS:0BB9 counters.
        let (mut p, mut map, mut mon) = setup();
        p.set_map_id(id(2)).unwrap();
        p.set_ready_armor(0);
        put(&mut map, &mut mon, 31, 11, 10, 20, 48);
        mon.set_behavior(31, 1);
        let r = turn(&mut p, &mut map, &mut mon, 2, &mut first(32));
        assert_eq!(r.engagements, 0);
        assert_eq!(r.engagement_hits, 0);
    }
    #[test]
    fn town_bonus_depends_on_map_digit_and_exact_player_zero_is_not_death() {
        for ones in 0..=3 {
            let (mut p, mut map, mut mon) = setup();
            put(&mut map, &mut mon, 31, 11, 10, 16, 48);
            mon.set_behavior(31, 1);
            let mut rng = CombatRng { state: [0, 0, 0, 55, 0, 199] }; // second roll zero connects
            let base = turn(&mut p, &mut map, &mut mon, ones, &mut rng.clone()).damage;
            assert!((1 + ones as u16 * 100..=8 + ones as u16 * 100).contains(&base));
            p.set_hits(base);
            let r = turn(&mut p, &mut map, &mut mon, ones, &mut rng);
            assert_eq!(p.hits(), 0);
            assert!(!r.died);
            p.set_food(100);
            p.set_gold(123);
            p.set_experience(456);
            let r = turn(&mut p, &mut map, &mut mon, ones, &mut CombatRng { state: [0, 0, 0, 55, 0, 199] });
            assert!(r.died);
            assert_eq!((p.food(), p.gold(), p.experience()), (0, 0, 0));
        }
    }
    #[test]
    fn spawn_reads_supplied_parameters_preserves_failed_coordinates_and_counter() {
        let (mut p, mut map, mut mon) = setup();
        let rules = OverheadRules { spawns: [SpawnRule { terrain: 8, cell: 52, hits: 77 }; 9] };
        spawn(&mut p, &mut map, &mut mon, &rules, &mut CombatRng::seeded(0));
        assert_eq!(mon.slot(31), MonsterSlot { x: 2, y: 3, hits: 77, cell: 52, terrain: 8 });
        assert_eq!(p.byte(off::SPAWN_COUNTER), 1);
        let (mut p, mut map, mut mon) = setup();
        spawn(&mut p, &mut map, &mut mon, &no_spawn(), &mut CombatRng::seeded(0));
        assert_eq!(mon.slot(31), MonsterSlot { x: 2, y: 3, hits: 0, cell: 0, terrain: 8 });
        assert_eq!(p.byte(off::SPAWN_COUNTER), 0);
    }
    #[test]
    fn runtime_exe_spawn_reader_rejects_missing_parameters() {
        assert!(crate::exe::Exe::unchecked(vec![0; 32]).overhead_combat().is_err());
        assert!(crate::exe::Exe::new(vec![0; crate::exe::ULTIMAII_EXE_SIZE]).unwrap().overhead_combat().is_err());
    }

    fn turn_opt(p: &mut PlayerRecord, map: &mut WorldMap, mon: &mut MapMonsters, ones: u8, rng: &mut CombatRng, thief_steal: bool) -> MonsterTurn {
        monsters_turn(&mut field(p, map, mon, ones), TransportKind::Foot, false, &mut CombatStatus::default(), &no_spawn(), rng, thief_steal)
    }

    #[test]
    fn thief_steals_an_occupied_item_slot_when_the_option_is_on() {
        // first() yields R, then R+1. R=32 skips the near-special; 33 succeeds the
        // 1/4 steal roll; 34 & 15 selects item slot 2; then the armour roll.
        let (mut p, mut map, mut mon) = setup();
        p.set_byte(off::ITEMS + 2, 0x02);
        p.set_ready_armor(0);
        put(&mut map, &mut mon, 31, 11, 10, 20, 0xFC);
        let r = turn_opt(&mut p, &mut map, &mut mon, 0, &mut first(32), true);
        assert_eq!(p.byte(off::ITEMS + 2), 0x01);
        assert!(r.events.iter().any(|e| e == "A thief stole an item"));
        assert_eq!(r.engagements, 1);
        assert!(r.damage != 0);
    }

    #[test]
    fn thief_takes_nothing_when_the_option_is_off() {
        let (mut p, mut map, mut mon) = setup();
        p.set_byte(off::ITEMS + 2, 0x02);
        p.set_ready_armor(0);
        put(&mut map, &mut mon, 31, 11, 10, 20, 0xFC);
        let r = turn_opt(&mut p, &mut map, &mut mon, 0, &mut first(32), false);
        assert_eq!(p.byte(off::ITEMS + 2), 0x02, "inventory is untouched");
        assert!(!r.events.iter().any(|e| e.contains("thief")), "no steal message");
        assert_eq!(r.engagements, 1);
        assert!(r.damage != 0, "the normal blow still lands");
    }
}
