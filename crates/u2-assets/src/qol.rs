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

/// How the 320×200 picture fills the window (as Ultima I). The default is
/// the engine without the option: whole multiples, letterboxed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scaling {
    /// Whole multiples only, letterboxed: every pixel the same size.
    #[default]
    Whole,
    /// As large as the window allows at the right shape (pixels may differ
    /// by one in size).
    Fill,
    /// The picture fills the window; the shape may change.
    Stretch,
}

impl Scaling {
    pub const ALL: [Scaling; 3] = [Scaling::Whole, Scaling::Fill, Scaling::Stretch];
    pub fn as_str(self) -> &'static str {
        match self {
            Scaling::Whole => "whole",
            Scaling::Fill => "fill",
            Scaling::Stretch => "stretch",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Scaling::Whole => "Whole pixels",
            Scaling::Fill => "Fill window",
            Scaling::Stretch => "Stretch",
        }
    }
    pub fn parse(s: &str) -> Option<Scaling> {
        match s.trim().to_ascii_lowercase().as_str() {
            "whole" | "integer" => Some(Scaling::Whole),
            "fill" => Some(Scaling::Fill),
            "stretch" => Some(Scaling::Stretch),
            _ => None,
        }
    }
}

/// How the picture is smoothed when it is enlarged (an engine option, as
/// Ultima I). The default is hard square pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Smoothing {
    /// Nearest-neighbour stretch (the engine without the option).
    #[default]
    Off,
    /// The graphics card's bilinear filter (`SDL_RENDER_SCALE_QUALITY` = 1).
    Linear,
    /// Scale2x / EPX until the picture is at least 1280 wide, then bilinear
    /// for any remaining stretch.
    PixelArt,
}

impl Smoothing {
    pub const ALL: [Smoothing; 3] = [Smoothing::Off, Smoothing::Linear, Smoothing::PixelArt];
    pub fn as_str(self) -> &'static str {
        match self {
            Smoothing::Off => "off",
            Smoothing::Linear => "linear",
            Smoothing::PixelArt => "pixel-art",
        }
    }
    pub fn parse(s: &str) -> Option<Smoothing> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => Some(Smoothing::Off),
            "linear" | "bilinear" => Some(Smoothing::Linear),
            "pixel-art" | "pixelart" | "pixel_art" | "xbr" => Some(Smoothing::PixelArt),
            _ => None,
        }
    }
}

/// Where the picture sits in a `ww`×`wh` window: centred, letterboxed
/// unless `Stretch`. `pw`×`ph` is the picture's shape (320×200, or
/// 320×240 when 4:3 aspect correction is on).
pub fn fit(ww: u32, wh: u32, pw: u32, ph: u32, s: Scaling) -> (i32, i32, u32, u32) {
    let (ww, wh, pw, ph) = (ww.max(1), wh.max(1), pw.max(1), ph.max(1));
    if s == Scaling::Stretch {
        return (0, 0, ww, wh);
    }
    let n = (ww / pw).min(wh / ph);
    let (w, h) = if s == Scaling::Whole && n >= 1 {
        (pw * n, ph * n)
    } else if ww as u64 * ph as u64 <= wh as u64 * pw as u64 {
        (ww, ((ww as u64 * ph as u64) / pw as u64).max(1) as u32)
    } else {
        (((wh as u64 * pw as u64) / ph as u64).max(1) as u32, wh)
    };
    (((ww - w) / 2) as i32, ((wh - h) / 2) as i32, w, h)
}

/// The picture size `fit` should use: the framebuffer, or a 4:3 rectangle
/// of the same width when aspect correction is on (320×200 becomes 320×240).
pub fn art_size(fb_w: u32, fb_h: u32, aspect_4_3: bool) -> (u32, u32) {
    if aspect_4_3 {
        (fb_w.max(1), (fb_w.max(1) * 3 / 4).max(1))
    } else {
        (fb_w.max(1), fb_h.max(1))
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
    /// Fullscreen (borderless desktop; also Alt+Enter).
    pub fullscreen: bool,
    pub scaling: Scaling,
    /// Draw the 320×200 picture in a 4:3 rectangle (CRT aspect correction).
    /// Off (square 8:5 pixels) is the original.
    pub aspect_4_3: bool,
    pub smoothing: Smoothing,
}

impl Default for Qol {
    fn default() -> Self {
        Qol { turbo: false, message_delay: 100, food_use: FoodUse::Original, god_mode: false, fullscreen: false, scaling: Scaling::Whole, aspect_4_3: false, smoothing: Smoothing::Off }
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

/// One pass of the published EPX / Scale2x edge rule: every pixel becomes
/// four, and a corner takes a neighbour's colour where two adjacent
/// neighbours agree and the other pair differ. Flat areas and straight
/// edges stay as they are; diagonal staircases become steps half the size.
pub fn scale2x(rgb: &[u8], w: usize, h: usize) -> Vec<u8> {
    let px = |x: usize, y: usize| -> [u8; 3] {
        let i = (y * w + x) * 3;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    };
    let mut out = vec![0u8; w * h * 12];
    let ow = w * 2;
    for y in 0..h {
        for x in 0..w {
            let e = px(x, y);
            let b = px(x, y.saturating_sub(1));
            let hh = px(x, (y + 1).min(h - 1));
            let d = px(x.saturating_sub(1), y);
            let f = px((x + 1).min(w - 1), y);
            let q = if b != hh && d != f { [if d == b { d } else { e }, if b == f { f } else { e }, if d == hh { d } else { e }, if hh == f { f } else { e }] } else { [e; 4] };
            for (k, c) in q.iter().enumerate() {
                let (ox, oy) = (x * 2 + (k & 1), y * 2 + (k >> 1));
                let i = (oy * ow + ox) * 3;
                out[i..i + 3].copy_from_slice(c);
            }
        }
    }
    out
}

/// The pixel-art smoother: [`scale2x`] until the picture is at least 1280
/// wide (twice for the 320-wide original screens). Returns the new size
/// and pixels.
pub fn pixel_art(rgb: &[u8], w: usize, h: usize) -> (usize, usize, Vec<u8>) {
    let (mut w, mut h, mut v) = (w, h, rgb.to_vec());
    while w < 1280 && w > 0 && h > 0 {
        v = scale2x(&v, w, h);
        w *= 2;
        h *= 2;
    }
    (w, h, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn defaults_are_the_original() {
        let q = Qol::default();
        assert!(!q.turbo && !q.god_mode && q.message_delay == 100 && q.food_use == FoodUse::Original);
        assert!(!q.fullscreen && !q.aspect_4_3 && q.scaling == Scaling::Whole && q.smoothing == Smoothing::Off);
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

    #[test]
    fn fit_centres_and_letterboxes() {
        // Whole multiples, centred, at odd sizes (as Ultima I).
        assert_eq!(fit(1024, 557, 320, 200, Scaling::Whole), (192, 78, 640, 400));
        assert_eq!(fit(960, 600, 320, 200, Scaling::Whole), (0, 0, 960, 600));
        assert_eq!(fit(1001, 999, 640, 400, Scaling::Whole), (180, 299, 640, 400));
        // Smaller than the picture: shrunk at the right shape.
        assert_eq!(fit(500, 600, 640, 400, Scaling::Whole), (0, 144, 500, 312));
        // Fill: as large as fits.
        assert_eq!(fit(1024, 557, 320, 200, Scaling::Fill), (66, 0, 891, 557));
        assert_eq!(fit(800, 900, 320, 200, Scaling::Fill), (0, 200, 800, 500));
        // Stretch: the whole window.
        assert_eq!(fit(1024, 557, 320, 200, Scaling::Stretch), (0, 0, 1024, 557));
        // 4:3 correction: 320×200 is drawn as 320×240.
        assert_eq!(art_size(320, 200, false), (320, 200));
        assert_eq!(art_size(320, 200, true), (320, 240));
        assert_eq!(fit(960, 720, 320, 240, Scaling::Whole), (0, 0, 960, 720));
        assert_eq!(fit(960, 600, 320, 240, Scaling::Whole), (160, 60, 640, 480));
        assert_eq!(fit(960, 600, 320, 240, Scaling::Fill), (80, 0, 800, 600));
        for s in Scaling::ALL {
            assert_eq!(Scaling::parse(s.as_str()), Some(s));
        }
        assert_eq!(Scaling::parse("integer"), Some(Scaling::Whole));
    }

    #[test]
    fn scale2x_rounds_diagonals_and_keeps_flat_areas() {
        // A 3×3 picture: black with a white staircase in the corner.
        let (k, w) = ([0u8; 3], [255u8; 3]);
        let img = [w, w, k, w, k, k, k, k, k];
        let rgb: Vec<u8> = img.iter().flatten().copied().collect();
        let out = scale2x(&rgb, 3, 3);
        let at = |x: usize, y: usize| [out[(y * 6 + x) * 3], out[(y * 6 + x) * 3 + 1], out[(y * 6 + x) * 3 + 2]];
        // The black centre's top-left quarter turns white (its left and
        // upper neighbours are both white): the step is smoothed.
        assert_eq!(at(2, 2), w);
        assert_eq!(at(3, 3), k);
        assert_eq!(at(5, 5), k, "flat corner unchanged");
        assert_eq!(at(0, 0), w);
        let flat = vec![7u8; 4 * 4 * 3];
        assert!(scale2x(&flat, 4, 4).iter().all(|&b| b == 7));
        let (w2, h2, v) = pixel_art(&vec![1u8; 320 * 200 * 3], 320, 200);
        assert_eq!((w2, h2, v.len()), (1280, 800, 1280 * 800 * 3));
        assert_eq!(pixel_art(&vec![1u8; 640 * 400 * 3], 640, 400).0, 1280);
        for s in Smoothing::ALL {
            assert_eq!(Smoothing::parse(s.as_str()), Some(s));
        }
        assert_eq!(Smoothing::parse("bilinear"), Some(Smoothing::Linear));
        assert_eq!(Smoothing::parse("pixelart"), Some(Smoothing::PixelArt));
        assert_eq!(Smoothing::parse("xbr"), Some(Smoothing::PixelArt));
        assert_eq!(Smoothing::parse("none"), Some(Smoothing::Off));
        assert_eq!(Smoothing::parse("hqx"), None);
    }
}
