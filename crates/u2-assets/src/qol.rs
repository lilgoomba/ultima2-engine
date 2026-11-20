//! Optional engine settings (docs/ENHANCEMENTS.md). None of them is the
//! original's behaviour, and every default *is* the original's behaviour:
//! with `Qol::default()` the engine shows the same screens, keeps the same
//! timing, draws the same random numbers and writes the same PLAYER bytes as
//! without them. They live in the engine's own config file (`config.rs`),
//! never in the save. The front end applies the timing ones; `PlayState`
//! applies God mode and food use.

/// How fast food runs out (a rule change; the original rate by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoodUse {
    /// The original's costs (0.19 a step on foot, 0.10 a wait, ...).
    #[default]
    Original,
    /// Half of every cost the clock charges, exactly: odd hundredths are
    /// carried to the next charge (engine state only, never in PLAYER).
    Half,
    /// The clock never eats; buying, stealing and gremlins still change food.
    Off,
}

impl FoodUse {
    pub const ALL: [FoodUse; 3] = [FoodUse::Original, FoodUse::Half, FoodUse::Off];
    pub fn as_str(self) -> &'static str {
        match self {
            FoodUse::Original => "original",
            FoodUse::Half => "half",
            FoodUse::Off => "off",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FoodUse::Original => "Full",
            FoodUse::Half => "Half",
            FoodUse::Off => "Off",
        }
    }
    pub fn parse(s: &str) -> Option<FoodUse> {
        match s.trim().to_ascii_lowercase().as_str() {
            "original" | "full" | "on" => Some(FoodUse::Original),
            "half" => Some(FoodUse::Half),
            "off" | "none" => Some(FoodUse::Off),
            _ => None,
        }
    }
}

/// The food clock's charges under a [`FoodUse`] setting. `carry` is the
/// half-hundredth left over by an odd charge at Half (0 or 1); it is engine
/// state only and starts at 0 for each run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoodMeter {
    pub mode: FoodUse,
    pub carry: u8,
}

impl FoodMeter {
    pub fn new(mode: FoodUse) -> Self {
        FoodMeter { mode, carry: 0 }
    }

    /// What a charge of `hundredths` really costs, committing the carry.
    /// Original: the charge itself. Off: nothing. Half: `(carry + h) / 2`,
    /// keeping the remainder, so `n` charges of `h` cost `n*h/2` rounded
    /// down overall and never drift.
    pub fn charge(&mut self, hundredths: u32) -> u32 {
        match self.mode {
            FoodUse::Original => hundredths,
            FoodUse::Off => 0,
            FoodUse::Half => {
                let total = hundredths + u32::from(self.carry);
                self.carry = (total % 2) as u8;
                total / 2
            }
        }
    }
}

/// The message-delay choices, in per cent of the original's (as Ultima I).
pub const MESSAGE_DELAYS: [u8; 4] = [100, 50, 25, 0];

/// How much turbo divides every wait by (as Ultima I).
pub const TURBO: f64 = 4.0;

/// What kind of wait the front end is timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// A poll that reads the player's keys: plane flight, steering in
    /// space, the landing scan, the ending's flyover.
    Poll,
    /// A modal sequence that only shows text or an animation and waits:
    /// the launch and hyperwarp passages, the ending's destruction, the
    /// asleep-below-ground turns.
    Message,
}

/// The settings. `Qol::default()` is the faithful engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Qol {
    /// Every timed wait four times shorter (also F4).
    pub turbo: bool,
    /// Message waits in per cent of the original's (100, 50, 25, 0).
    pub message_delay: u8,
    /// How fast food goes (rule change).
    pub food_use: FoodUse,
    /// Testing cheat: Hits never fall, starvation and combat never kill,
    /// and a hit that lands kills. Off by default; not stored in the save.
    pub god_mode: bool,
}

impl Default for Qol {
    fn default() -> Self {
        Qol { turbo: false, message_delay: 100, food_use: FoodUse::Original, god_mode: false }
    }
}

/// The next of `list` after `v` (`back`: before), the first if `v` is not
/// in it.
pub fn cycle<T: Copy + PartialEq>(list: &[T], v: T, back: bool) -> T {
    match list.iter().position(|&x| x == v) {
        Some(i) => list[if back { (i + list.len() - 1) % list.len() } else { (i + 1) % list.len() }],
        None => list[0],
    }
}

impl Qol {
    /// The factor a wait of kind `w` is multiplied by: exactly 1.0 for
    /// every wait with the settings at their defaults.
    pub fn wait_factor(&self, w: Wait) -> f64 {
        let mut f = if self.turbo { 1.0 / TURBO } else { 1.0 };
        if w == Wait::Message {
            f *= f64::from(self.message_delay.min(100)) / 100.0;
        }
        f
    }

    /// `d` scaled for a wait of kind `w`. The default returns `d` itself
    /// (no float round trip), so the original pacing is kept to the nanosecond.
    pub fn scaled(&self, d: std::time::Duration, w: Wait) -> std::time::Duration {
        let f = self.wait_factor(w);
        if f == 1.0 {
            d
        } else {
            d.mul_f64(f)
        }
    }

    /// Whether any speed setting differs from the original.
    pub fn faster(&self) -> bool {
        self.turbo || self.message_delay != 100
    }

    /// The next message delay in [`MESSAGE_DELAYS`] (`back`: the one before).
    pub fn cycle_delay(&mut self, back: bool) {
        self.message_delay = cycle(&MESSAGE_DELAYS, self.message_delay, back);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn defaults_are_the_original() {
        let q = Qol::default();
        assert!(!q.turbo && !q.god_mode && q.message_delay == 100 && q.food_use == FoodUse::Original);
        assert!(!q.faster());
        let d = Duration::from_nanos(164_776_317);
        for w in [Wait::Poll, Wait::Message] {
            assert_eq!(q.wait_factor(w), 1.0);
            assert_eq!(q.scaled(d, w), d, "bit-exact original period");
        }
        let mut m = FoodMeter::default();
        assert_eq!((0..50).map(|_| m.charge(19)).sum::<u32>(), 950);
        assert_eq!(m.carry, 0);
    }

    #[test]
    fn speed_settings() {
        let q = Qol { turbo: true, ..Qol::default() };
        assert_eq!(q.wait_factor(Wait::Poll), 0.25);
        assert_eq!(q.wait_factor(Wait::Message), 0.25);
        let q = Qol { message_delay: 50, ..Qol::default() };
        assert_eq!((q.wait_factor(Wait::Poll), q.wait_factor(Wait::Message)), (1.0, 0.5));
        let q = Qol { message_delay: 0, turbo: true, ..Qol::default() };
        assert_eq!(q.scaled(Duration::from_millis(100), Wait::Message), Duration::ZERO);
        assert_eq!(q.scaled(Duration::from_millis(100), Wait::Poll), Duration::from_millis(25));
        let mut q = Qol::default();
        let mut seen = vec![];
        for _ in 0..4 {
            q.cycle_delay(false);
            seen.push(q.message_delay);
        }
        assert_eq!(seen, [50, 25, 0, 100]);
        q.cycle_delay(true);
        assert_eq!(q.message_delay, 0);
    }

    #[test]
    fn half_food_accumulator_is_exact() {
        // 0.19 a step: 9, 10, 9, 10 ... and exactly half over any even count.
        let mut m = FoodMeter::new(FoodUse::Half);
        let paid: Vec<u32> = (0..4).map(|_| m.charge(19)).collect();
        assert_eq!(paid, [9, 10, 9, 10]);
        let mut m = FoodMeter::new(FoodUse::Half);
        let total: u32 = (0..1000).map(|_| m.charge(19)).sum();
        assert_eq!((total, m.carry), (9500, 0), "1000 steps cost exactly 95.00 food");
        // Mixed costs (walk 0.19, horse 0.38, wait 0.10, dungeon 0.10).
        let mut m = FoodMeter::new(FoodUse::Half);
        let costs = [19u32, 38, 10, 19, 10, 19, 38, 19, 10, 19, 19];
        let paid: u32 = costs.iter().map(|&c| m.charge(c)).sum();
        let full: u32 = costs.iter().sum();
        assert_eq!(paid * 2 + u32::from(m.carry), full, "nothing lost or invented");
        assert_eq!(FoodMeter::new(FoodUse::Off).charge(38), 0);
        assert_eq!(FoodMeter::new(FoodUse::Original).charge(38), 38);
        assert_eq!(FoodUse::parse("FULL"), Some(FoodUse::Original));
        for f in FoodUse::ALL {
            assert_eq!(FoodUse::parse(f.as_str()), Some(f));
        }
    }
}
