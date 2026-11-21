//! Rocket launch, space navigation and the landing scan (SPEC §21).
//!
//! Independently written from plain-language findings. The planet coordinate
//! arrays, starfield drift tables, star-generator seeds and every message are
//! read from the user's own `ULTIMAII.EXE` at run time; nothing is embedded.
//! One [`Space::poll`] is one original loop iteration: an animation step, a
//! keyboard-reading command/digit step, or (in [`LandingScan`]) a scan step.
use crate::error::{AssetError, Result};
use crate::map::{MapGroup, MapId, WorldMap};
use crate::save::{off, PlayerRecord};

pub const STAR_COUNT: usize = 64;
/// Planet state meaning "deep space" (no orbit match).
pub const DEEP_SPACE: u8 = 10;
const PLANETS: usize = 10;

/// File offsets of runtime EXE operands and tables (SPEC §21).
pub mod exe_off {
    /// Three parallel 10-byte coordinate arrays; index 10 continues into the
    /// next array (and one byte past the third), as the original addresses it.
    pub const COORDS: usize = 0x7212;
    pub const COORDS_LEN: usize = 31;
    pub const DRIFT_X: usize = 0x6EAC;
    pub const DRIFT_Y: usize = 0x6EBC;
    /// Immediate operands of the two seed stores.
    pub const SEED_LOW: usize = 0x6F60;
    pub const SEED_HIGH: usize = 0x6F66;
}

/// Inline message strings, as file offsets into the user's EXE.
pub mod msg {
    pub const LAUNCH_ROCKET: u16 = 0x3AD5;
    pub const INCAPABLE: u16 = 0x3AEE;
    pub const PREPARE_LAUNCH: u16 = 0x3B26;
    pub const PRESS_ANY_KEY: u16 = 0x3B84;
    pub const FUEL: u16 = 0x6BF0;
    pub const XENO: u16 = 0x6C0A;
    pub const YAKO: u16 = 0x6C24;
    pub const ZABO: u16 = 0x6C3E;
    pub const EXPLODED: u16 = 0x6C5E;
    pub const CMD: u16 = 0x6C80;
    pub const LEFT: u16 = 0x6CDB;
    pub const RIGHT: u16 = 0x6CF3;
    pub const CLIMB: u16 = 0x6D0D;
    pub const DIVE: u16 = 0x6D27;
    pub const ENGAGED: u16 = 0x7000;
    pub const OFF_COURSE: u16 = 0x7096;
    pub const NO_FUEL: u16 = 0x70CF;
    pub const WARP_XENO: u16 = 0x70F5;
    pub const WARP_YAKO: u16 = 0x7112;
    pub const WARP_ZABO: u16 = 0x7122;
    pub const PREPARE_WARP: u16 = 0x7132;
    pub const SUN: u16 = 0x7249;
    pub const DEEP_SPACE: u16 = 0x7291;
    pub const ORBITING: u16 = 0x72B9;
    /// Planet names, index 0..=9.
    pub const PLANET_NAMES: [u16; 10] = [0x72F8, 0x7306, 0x7316, 0x7324, 0x7331, 0x7341, 0x7350, 0x735F, 0x736F, 0x737D];
    pub const LANDING_REQUESTED: u16 = 0x7395;
    pub const DENIED: u16 = 0x73B6;
    /// Follows the character name after a crash landing.
    pub const IS_DEAD: u16 = 0x0E8E;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRules {
    coords: [u8; exe_off::COORDS_LEN],
    drift_x: [u8; 16],
    drift_y: [u8; 16],
    seed: [u8; 2],
}

impl SpaceRules {
    pub fn from_exe_bytes(data: &[u8]) -> Result<Self> {
        let get = |o: usize, n: usize| data.get(o..o + n).ok_or_else(|| AssetError::Invalid("ULTIMAII.EXE space tables are truncated".into()));
        let mut r = SpaceRules { coords: [0; exe_off::COORDS_LEN], drift_x: [0; 16], drift_y: [0; 16], seed: [0; 2] };
        r.coords.copy_from_slice(get(exe_off::COORDS, exe_off::COORDS_LEN)?);
        r.drift_x.copy_from_slice(get(exe_off::DRIFT_X, 16)?);
        r.drift_y.copy_from_slice(get(exe_off::DRIFT_Y, 16)?);
        r.seed = [get(exe_off::SEED_LOW, 1)?[0], get(exe_off::SEED_HIGH, 1)?[0]];
        // Shape checks for the known Upgrade layout; never search for tables.
        let planets_ok = r.coords[..30].iter().all(|&c| c <= 9);
        let drift_ok = r.drift_x.iter().all(|&d| d != 0) && r.drift_y[..8].iter().all(|&d| d != 0 && d < 0x80);
        if !planets_ok || !drift_ok {
            return Err(AssetError::Invalid("ULTIMAII.EXE space tables do not match the verified Upgrade layout".into()));
        }
        Ok(r)
    }
    /// Coordinates indexed exactly as the original's three parallel arrays.
    pub fn planet_coords(&self, index: u8) -> [u8; 3] {
        let i = index as usize;
        [self.coords.get(i).copied().unwrap_or(0), self.coords.get(i + 10).copied().unwrap_or(0), self.coords.get(i + 20).copied().unwrap_or(0)]
    }
    /// Highest-index match wins; no match is deep space.
    pub fn orbit(&self, c: [u8; 3]) -> u8 {
        (0..PLANETS as u8).rev().find(|&i| self.planet_coords(i) == c).unwrap_or(DEEP_SPACE)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starfield {
    pub x: [u8; STAR_COUNT],
    pub y: [u8; STAR_COUNT],
    pub seed: [u8; 2],
    /// Ship screen anchor; direction commands only move the view.
    pub ship: (u8, u8),
}

pub const SHIP_HOME: (u8, u8) = (0x80, 0x40);

impl Starfield {
    fn new() -> Self {
        Starfield { x: [0; STAR_COUNT], y: [0; STAR_COUNT], seed: [0; 2], ship: SHIP_HOME }
    }
    fn reset(&mut self, rules: &SpaceRules) {
        self.seed = rules.seed;
    }
    /// Two-byte additive generator separate from the combat RNG.
    pub fn rand(&mut self) -> u8 {
        let (a, carry) = self.seed[0].overflowing_add(9);
        let r = a.wrapping_add(self.seed[1]).wrapping_add(carry as u8);
        self.seed[1] = self.seed[0];
        self.seed[0] = r;
        r
    }
    fn populate(&mut self, rules: &SpaceRules) {
        self.reset(rules);
        for i in (0..STAR_COUNT).rev() {
            self.x[i] = self.rand();
            self.y[i] = self.rand() & 0x7F;
        }
    }
    /// One frame: every star drifts away from the ship anchor, faster with
    /// distance; leaving the field respawns it from the generator.
    pub fn step(&mut self, rules: &SpaceRules) {
        let (sx, sy) = self.ship;
        for i in 0..STAR_COUNT {
            let (x, y) = (self.x[i], self.y[i]);
            let nx = if x >= sx { x.checked_add(rules.drift_x[((x - sx) >> 4) as usize]) } else { x.checked_sub(rules.drift_x[((sx - x - 1) >> 4) as usize]) };
            let ny = nx.and_then(|_| {
                let v = if y >= sy { y.wrapping_add(rules.drift_y[((y - sy) >> 4) as usize]) } else { y.wrapping_sub(rules.drift_y[((sy - y - 1) >> 4) as usize]) };
                (v & 0x80 == 0).then_some(v)
            });
            match (nx, ny) {
                (Some(nx), Some(ny)) => {
                    self.x[i] = nx;
                    self.y[i] = ny;
                }
                _ => {
                    self.x[i] = self.rand();
                    self.y[i] = self.rand() & 0x7F;
                }
            }
        }
    }
}

/// Origin of the 256×128 star field in the 320×160 play window (EGA driver
/// words at 0xCE and 0xD0; both are 16 on the owned driver).
pub const FIELD_X: usize = 16;
pub const FIELD_Y: usize = 16;
/// EGA driver: four star colours (index & 3) and the ship-plus colour.
pub const DRV_STAR_COLOURS: usize = 0x101;
pub const DRV_SHIP_COLOUR: usize = 0x110;
pub const DEFAULT_STAR_COLOURS: [u8; 4] = [15, 9, 12, 14];
pub const DEFAULT_SHIP_COLOUR: u8 = 8;

/// Colours from the user's `ega.drv`, when the table is present.
pub fn space_colours(driver: &[u8]) -> Option<([u8; 4], u8)> {
    let stars: [u8; 4] = driver.get(DRV_STAR_COLOURS..DRV_STAR_COLOURS + 4)?.try_into().ok()?;
    let ship = *driver.get(DRV_SHIP_COLOUR)?;
    Some((stars, ship))
}

/// One space frame as 320×160 colour-table indices (SPEC §21). Stars are one
/// pixel at (16+x, 16+y); the ship is a 7-pixel plus in the ship colour,
/// centred on the anchor, with the centre drawn only once.
pub fn render_starfield(stars: &Starfield, star_colours: &[u8; 4], ship_colour: u8) -> Vec<u8> {
    const W: usize = 320;
    const H: usize = 160;
    let mut px = vec![0u8; W * H];
    let mut plot = |x: isize, y: isize, c: u8| {
        if (0..W as isize).contains(&x) && (0..H as isize).contains(&y) {
            px[y as usize * W + x as usize] = c;
        }
    };
    for i in 0..STAR_COUNT {
        plot(FIELD_X as isize + stars.x[i] as isize, FIELD_Y as isize + stars.y[i] as isize, star_colours[i & 3]);
    }
    let sx = FIELD_X as isize + stars.ship.0 as isize;
    let sy = FIELD_Y as isize + stars.ship.1 as isize;
    for d in -3..=3 {
        plot(sx, sy + d, ship_colour);
    }
    for d in -3..=3 {
        if d != 0 {
            plot(sx + d, sy, ship_colour);
        }
    }
    px
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceKey {
    /// The original's translated Left/Right/Up/Down arrow codes.
    Left,
    Right,
    Climb,
    Dive,
    Hyperwarp,
    Land,
    Digit(u8),
    /// Any other key byte.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Non-interactive frames. Stage 0 = pre-warp (H only), 1 and 2 = warp.
    Warp {
        stage: u8,
        left: u8,
        launch: bool,
    },
    Command,
    Digit(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceEvent {
    Continue,
    /// Exploded or hit the Sun: back to the launch spot, still aboard.
    Aborted,
    /// Load this world, then run [`LandingScan`].
    Land(MapId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    pub stars: Starfield,
    pub coords: [u8; 3],
    phase: Phase,
    /// Inline EXE message offsets emitted since the caller last drained them.
    pub messages: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    Incapable,
    Started(Box<Space>),
}

fn bcd_dec(v: u8) -> u8 {
    let n = (v >> 4) * 10 + (v & 15);
    let n = n.wrapping_sub(1);
    ((n / 10) << 4) | (n % 10)
}

/// Rocket L. `live` is the current position; outdoor launches record it as
/// the departure point (PLAYER 0x33..0x35). Fuel is item 15.
pub fn launch(p: &mut PlayerRecord, rules: &SpaceRules, live: (u8, u8)) -> Launch {
    let fuel = off::ITEMS + 15;
    if p.byte(fuel) == 0 {
        return Launch::Incapable;
    }
    if p.byte(off::MAP_ONES) == 0 {
        p.set_byte(off::ROCKET_X, live.0);
        p.set_byte(off::ROCKET_Y, live.1);
        p.set_byte(off::ROCKET_FLAG, 1);
    }
    let mut s = Space {
        stars: Starfield::new(),
        coords: rules.planet_coords(p.byte(off::PLANET_STATE)),
        phase: Phase::Warp { stage: 1, left: 128, launch: true },
        messages: vec![msg::LAUNCH_ROCKET, msg::PREPARE_LAUNCH],
    };
    p.set_byte(fuel, bcd_dec(p.byte(fuel)));
    // Fuel/Xeno/Yako/Zabo are stamped in the status column (space_status_ops),
    // not printed as message-window lines.
    s.stars.populate(rules);
    s.begin_warp(rules);
    Launch::Started(Box::new(s))
}

impl Space {
    /// True when the next poll reads the keyboard (command or digit prompt).
    pub fn reads_key(&self) -> bool {
        matches!(self.phase, Phase::Command | Phase::Digit(_))
    }
    /// True while the coordinate prompt is waiting for a digit.
    pub fn awaiting_digit(&self) -> bool {
        matches!(self.phase, Phase::Digit(_))
    }

    fn begin_warp(&mut self, rules: &SpaceRules) {
        self.messages.push(msg::ENGAGED);
        self.stars.reset(rules);
        let launch = matches!(self.phase, Phase::Warp { launch: true, .. });
        self.phase = Phase::Warp { stage: 1, left: 128, launch };
    }

    /// Sun check, then orbit lookup. Returns false on the Sun.
    fn orbit(&mut self, p: &mut PlayerRecord, rules: &SpaceRules) -> bool {
        if self.coords == [4, 4, 4] {
            self.messages.push(msg::SUN);
            return false;
        }
        let planet = rules.orbit(self.coords);
        p.set_byte(off::PLANET_STATE, planet);
        if planet == DEEP_SPACE {
            self.messages.push(msg::DEEP_SPACE);
        } else {
            self.messages.extend([msg::ORBITING, msg::PLANET_NAMES[planet as usize]]);
        }
        true
    }

    fn command_prompt(&mut self) {
        self.phase = Phase::Command;
        self.messages.push(msg::CMD);
    }

    /// Advance one original loop iteration. `key` is consulted only when
    /// [`Space::reads_key`] was true; otherwise the caller keeps it queued.
    pub fn poll(&mut self, p: &mut PlayerRecord, rules: &SpaceRules, key: Option<SpaceKey>) -> SpaceEvent {
        self.stars.step(rules);
        match self.phase {
            Phase::Warp { stage, left, launch } => {
                let left = left - 1;
                if left != 0 {
                    self.phase = Phase::Warp { stage, left, launch };
                    return SpaceEvent::Continue;
                }
                match stage {
                    0 => {
                        self.phase = Phase::Warp { stage: 0, left: 1, launch: false };
                        self.begin_warp(rules);
                    }
                    1 => {
                        self.stars.reset(rules);
                        self.phase = Phase::Warp { stage: 2, left: 128, launch };
                    }
                    _ => {
                        // Off course when the packed fuel byte has both low bits set.
                        if p.byte(off::ITEMS + 15) & 3 == 3 {
                            self.messages.push(msg::OFF_COURSE);
                            for c in self.coords.iter_mut() {
                                *c = self.stars.rand() & 7;
                            }
                        }
                        if !self.orbit(p, rules) {
                            return SpaceEvent::Aborted;
                        }
                        if launch && p.byte(off::READY_ARMOR) < 5 {
                            self.messages.push(msg::EXPLODED);
                            return SpaceEvent::Aborted;
                        }
                        self.command_prompt();
                    }
                }
                SpaceEvent::Continue
            }
            Phase::Digit(i) => {
                if let Some(SpaceKey::Digit(d)) = key {
                    self.coords[i as usize] = d;
                    match i {
                        0 => {
                            self.messages.push(msg::WARP_YAKO);
                            self.phase = Phase::Digit(1);
                        }
                        1 => {
                            self.messages.push(msg::WARP_ZABO);
                            self.phase = Phase::Digit(2);
                        }
                        _ => {
                            self.messages.push(msg::PREPARE_WARP);
                            self.stars.reset(rules);
                            self.phase = Phase::Warp { stage: 0, left: 32, launch: false };
                        }
                    }
                }
                SpaceEvent::Continue
            }
            Phase::Command => {
                let Some(key) = key else { return SpaceEvent::Continue };
                let view = |s: &mut Space, m: u16, ship: (u8, u8)| {
                    s.messages.push(m);
                    s.stars.ship = ship;
                    s.command_prompt();
                };
                match key {
                    SpaceKey::Left => view(self, msg::LEFT, (0x20, 0x40)),
                    SpaceKey::Right => view(self, msg::RIGHT, (0xDF, 0x40)),
                    SpaceKey::Climb => view(self, msg::CLIMB, (0x80, 0x10)),
                    SpaceKey::Dive => view(self, msg::DIVE, (0x80, 0x6F)),
                    SpaceKey::Hyperwarp => {
                        let fuel = off::ITEMS + 15;
                        if p.byte(fuel) == 0 {
                            self.messages.push(msg::NO_FUEL);
                            self.command_prompt();
                        } else {
                            p.set_byte(fuel, bcd_dec(p.byte(fuel)));
                            self.stars.ship = SHIP_HOME;
                            self.messages.push(msg::WARP_XENO);
                            self.phase = Phase::Digit(0);
                        }
                    }
                    SpaceKey::Land => {
                        self.stars.ship = SHIP_HOME;
                        self.messages.push(msg::LANDING_REQUESTED);
                        if !self.orbit(p, rules) {
                            return SpaceEvent::Aborted;
                        }
                        let planet = p.byte(off::PLANET_STATE);
                        if planet == DEEP_SPACE {
                            self.messages.push(msg::DENIED);
                            self.command_prompt();
                            return SpaceEvent::Continue;
                        }
                        // One final frame before the world loads.
                        self.stars.step(rules);
                        let dest = if planet == 0 { MapId { group: MapGroup::X, number: 40 } } else { MapId { group: MapGroup::G, number: planet * 10 } };
                        return SpaceEvent::Land(dest);
                    }
                    SpaceKey::Digit(_) | SpaceKey::Other => self.stars.ship = SHIP_HOME,
                }
                SpaceEvent::Continue
            }
        }
    }
}

/// The post-landing scan: the cursor sweeps the newly loaded world and a key
/// chooses where to set down. Only raw grass (masked with 0x7F) is survivable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LandingScan {
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanResult {
    Scanning,
    Landed,
    Crashed,
}

impl Default for LandingScan {
    fn default() -> Self {
        Self::new()
    }
}

impl LandingScan {
    pub fn new() -> Self {
        LandingScan { x: 0, y: 0 }
    }
    /// Move first, then (after the render wait) read the key.
    pub fn advance(&mut self) {
        self.y = (self.y + 2) & 0x3F;
        if self.y & 7 == 0 {
            self.x = (self.x + 1) & 0x3F;
        }
    }
    /// Apply a pressed key at the current position. Updates the player's
    /// position and rocket bookkeeping, or zeroes vital counters on a crash.
    pub fn land(&self, p: &mut PlayerRecord, map: &WorldMap) -> ScanResult {
        p.set_pos(self.x, self.y);
        if map.cell(self.x as usize, self.y as usize) & 0x7F != 8 {
            for o in off::HITS..=off::GOLD + 1 {
                p.set_byte(o, 0);
            }
            return ScanResult::Crashed;
        }
        if p.byte(off::PLANET_STATE) == 0 {
            p.set_byte(off::ROCKET_FLAG, 0);
        } else {
            p.set_byte(off::ROCKET_X, self.x);
            p.set_byte(off::ROCKET_Y, self.y);
            p.set_byte(off::ROCKET_FLAG, 1);
        }
        ScanResult::Landed
    }
}

#[cfg(test)]
pub fn synthetic_rules() -> SpaceRules {
    let mut coords = [0u8; exe_off::COORDS_LEN];
    for i in 0..10 {
        coords[i] = (i as u8 + 1) % 10;
        coords[i + 10] = (i as u8 * 3) % 10;
        coords[i + 20] = 9 - i as u8;
    }
    coords[30] = 0x90;
    let mut drift_x = [0; 16];
    let mut drift_y = [0; 16];
    for i in 0..16 {
        drift_x[i] = i as u8 + 1;
        drift_y[i] = (i as u8 % 8) + 1;
    }
    SpaceRules { coords, drift_x, drift_y, seed: [0x11, 0x22] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MAP_CORE_SIZE;

    fn player(fuel: u8, armour: u8, planet: u8) -> PlayerRecord {
        let mut p = PlayerRecord::empty();
        p.set_byte(off::ITEMS + 15, fuel);
        p.set_byte(off::READY_ARMOR, armour);
        p.set_byte(off::PLANET_STATE, planet);
        p
    }
    fn warp_to_command(s: &mut Space, p: &mut PlayerRecord, r: &SpaceRules) -> SpaceEvent {
        loop {
            let e = s.poll(p, r, None);
            if e != SpaceEvent::Continue || s.reads_key() {
                return e;
            }
        }
    }

    #[test]
    fn fuel_gate_and_deduction() {
        let r = synthetic_rules();
        let mut p = player(0, 6, 0);
        assert_eq!(launch(&mut p, &r, (1, 2)), Launch::Incapable);
        assert_eq!(p.byte(off::ROCKET_FLAG), 0);
        let mut p = player(0x10, 6, 0);
        let Launch::Started(s) = launch(&mut p, &r, (1, 2)) else { panic!() };
        assert_eq!(p.byte(off::ITEMS + 15), 0x09);
        assert_eq!((p.byte(off::ROCKET_X), p.byte(off::ROCKET_Y), p.byte(off::ROCKET_FLAG)), (1, 2, 1));
        assert_eq!(s.coords, r.planet_coords(0));
        assert!(!s.reads_key());
    }

    #[test]
    fn armour_gate_explodes_only_after_launch_warp() {
        let r = synthetic_rules();
        for armour in 0..7u8 {
            let mut p = player(0x21, armour, 0);
            let Launch::Started(mut s) = launch(&mut p, &r, (0, 0)) else { panic!() };
            let mut frames = 0;
            let e = loop {
                frames += 1;
                let e = s.poll(&mut p, &r, None);
                if e != SpaceEvent::Continue || s.reads_key() {
                    break e;
                }
            };
            assert_eq!(frames, 256);
            assert_eq!(e == SpaceEvent::Aborted, armour < 5);
        }
    }

    #[test]
    fn off_course_uses_low_fuel_bits_and_three_masked_draws() {
        let r = synthetic_rules();
        for fuel in [0x04u8, 0x08, 0x14] {
            // After deduction these end in 3 or 7.
            let mut p = player(fuel, 6, 0);
            let Launch::Started(mut s) = launch(&mut p, &r, (0, 0)) else { panic!() };
            let _ = warp_to_command(&mut s, &mut p, &r);
            assert!(s.messages.contains(&msg::OFF_COURSE));
            assert!(s.coords.iter().all(|&c| c < 8));
        }
        let mut p = player(0x05, 6, 0);
        let Launch::Started(mut s) = launch(&mut p, &r, (0, 0)) else { panic!() };
        assert_eq!(warp_to_command(&mut s, &mut p, &r), SpaceEvent::Continue);
        assert!(!s.messages.contains(&msg::OFF_COURSE));
        assert_eq!(p.byte(off::PLANET_STATE), r.orbit(r.planet_coords(0)));
    }

    #[test]
    fn hyperwarp_digits_land_and_deep_space_denial() {
        let r = synthetic_rules();
        let mut p = player(0x62, 6, 0);
        let Launch::Started(mut s) = launch(&mut p, &r, (0, 0)) else { panic!() };
        warp_to_command(&mut s, &mut p, &r);
        // Deep space: an unused coordinate triple.
        let target = (0..1000).map(|n| [n / 100 % 10, n / 10 % 10, n % 10]).map(|c| c.map(|v| v as u8)).find(|c| r.orbit(*c) == DEEP_SPACE && *c != [4, 4, 4]).unwrap();
        assert_eq!(s.poll(&mut p, &r, Some(SpaceKey::Hyperwarp)), SpaceEvent::Continue);
        assert_eq!(p.byte(off::ITEMS + 15), 0x60);
        for d in target {
            s.poll(&mut p, &r, Some(SpaceKey::Other));
            s.poll(&mut p, &r, Some(SpaceKey::Digit(d)));
        }
        assert!(!s.reads_key());
        warp_to_command(&mut s, &mut p, &r);
        assert_eq!(p.byte(off::PLANET_STATE), DEEP_SPACE);
        assert_eq!(s.poll(&mut p, &r, Some(SpaceKey::Land)), SpaceEvent::Continue);
        assert!(s.messages.ends_with(&[msg::DENIED, msg::CMD]));
        // Now to planet 3.
        s.poll(&mut p, &r, Some(SpaceKey::Hyperwarp));
        for d in r.planet_coords(3) {
            s.poll(&mut p, &r, Some(SpaceKey::Digit(d)));
        }
        warp_to_command(&mut s, &mut p, &r);
        assert_eq!(s.poll(&mut p, &r, Some(SpaceKey::Land)), SpaceEvent::Land(MapId { group: MapGroup::G, number: 30 }));
    }

    #[test]
    fn sun_aborts_and_view_keys_do_not_move_coordinates() {
        let r = synthetic_rules();
        let mut p = player(0x50, 6, 0);
        let Launch::Started(mut s) = launch(&mut p, &r, (0, 0)) else { panic!() };
        warp_to_command(&mut s, &mut p, &r);
        let before = s.coords;
        for k in [SpaceKey::Left, SpaceKey::Right, SpaceKey::Climb, SpaceKey::Dive, SpaceKey::Other] {
            s.poll(&mut p, &r, Some(k));
            assert_eq!(s.coords, before);
        }
        s.poll(&mut p, &r, Some(SpaceKey::Hyperwarp));
        for d in [4, 4, 4] {
            s.poll(&mut p, &r, Some(SpaceKey::Digit(d)));
        }
        let planet = p.byte(off::PLANET_STATE);
        assert_eq!(warp_to_command(&mut s, &mut p, &r), SpaceEvent::Aborted);
        assert_eq!(p.byte(off::PLANET_STATE), planet);
        assert_eq!(s.messages.last(), Some(&msg::SUN));
    }

    #[test]
    fn landing_scan_sweep_grass_and_crash() {
        let mut cells = vec![9u8; MAP_CORE_SIZE];
        cells[16 * 64 + 1] = 8 | 0x80;
        let map = WorldMap::parse_named(&cells, None).unwrap();
        let mut scan = LandingScan::new();
        let mut seen = Vec::new();
        for _ in 0..4 {
            scan.advance();
            seen.push((scan.x, scan.y));
        }
        assert_eq!(seen, vec![(0, 2), (0, 4), (0, 6), (1, 8)]);
        let mut scan = LandingScan { x: 1, y: 16 };
        let mut p = player(1, 6, 3);
        assert_eq!(scan.land(&mut p, &map), ScanResult::Landed);
        assert_eq!((p.byte(off::ROCKET_X), p.byte(off::ROCKET_Y), p.byte(off::ROCKET_FLAG)), (1, 16, 1));
        scan.advance();
        let mut p = player(1, 6, 0);
        p.set_hits(50);
        assert_eq!(scan.land(&mut p, &map), ScanResult::Crashed);
        assert_eq!(p.hits(), 0);
        assert_eq!(p.food_hundredths(), 0);
    }

    #[test]
    fn rules_reject_wrong_layout() {
        assert!(SpaceRules::from_exe_bytes(&[0; 100]).is_err());
        assert!(SpaceRules::from_exe_bytes(&vec![0; 0x8000]).is_err());
    }

    #[test]
    fn starfield_pixels_use_the_driver_origin_colours_and_centred_plus() {
        let mut s = Starfield::new();
        // Park every unused star off the pixels we assert on.
        s.x = [50; 64];
        s.y = [50; 64];
        s.x[0] = 0;
        s.y[0] = 0;
        s.x[1] = 255;
        s.y[1] = 127;
        s.x[2] = 10;
        s.y[2] = 20;
        s.x[3] = 11;
        s.y[3] = 21;
        s.ship = SHIP_HOME;
        let colours = DEFAULT_STAR_COLOURS;
        let px = render_starfield(&s, &colours, DEFAULT_SHIP_COLOUR);
        assert_eq!(px.len(), 320 * 160);
        assert_eq!(px[16 * 320 + 16], 15, "star 0 at origin is colour 0");
        assert_eq!(px[(16 + 127) * 320 + (16 + 255)], 9, "star 1 at the far corner is colour 1");
        assert_eq!(px[(16 + 20) * 320 + (16 + 10)], 12);
        assert_eq!(px[(16 + 21) * 320 + (16 + 11)], 14);
        let (cx, cy) = (16 + 128, 16 + 64);
        assert_eq!(px[cy * 320 + cx], DEFAULT_SHIP_COLOUR);
        for d in 1..=3 {
            assert_eq!(px[(cy - d) * 320 + cx], DEFAULT_SHIP_COLOUR);
            assert_eq!(px[(cy + d) * 320 + cx], DEFAULT_SHIP_COLOUR);
            assert_eq!(px[cy * 320 + cx - d], DEFAULT_SHIP_COLOUR);
            assert_eq!(px[cy * 320 + cx + d], DEFAULT_SHIP_COLOUR);
        }
        // A view-left anchor stays inside the play window, including the plus arms.
        s.ship = (32, 64);
        let px = render_starfield(&s, &colours, DEFAULT_SHIP_COLOUR);
        assert_eq!(px[(16 + 64) * 320 + (16 + 32 - 3)], DEFAULT_SHIP_COLOUR);
        assert!(space_colours(&[0; 0x110]).is_none());
        let mut drv = vec![0u8; 0x111];
        drv[0x101..0x105].copy_from_slice(&[1, 2, 3, 4]);
        drv[0x110] = 7;
        assert_eq!(space_colours(&drv), Some(([1, 2, 3, 4], 7)));
    }
}
