//! Original PC-speaker effects, measured from the owned EXE and played as
//! generated square-wave tones.
//!
//! There is no `SFX.DRV` on the owned copy. Every effect is a near call into
//! the speaker routines at file 0x5E95..0x61FC (CS = file − 0x200). Those
//! program PIT timer 2 (mode 3, command 0xB6) with a divisor in BX and leave
//! the speaker on for a counted number of delay ticks through 0x5ED2.
//!
//! DS:0x58C is the 0x5ED2 inner-loop count. It is not initialised in the
//! load image (DS ≠ CS; no store to that word was found), so it is treated
//! as 0: each tick is one inner iteration. Duration is converted at an 8088
//! 4.772727 MHz estimate of 36 cycles per tick (~7.54 µs). DS:0x54D is the
//! mute flag: 0 plays, non-zero (Ctrl-S xor 0xFF) is silent.
//!
//! The tables and sweep parameters below are the original's; the engine never
//! packages recorded samples.

/// 8253 PIT input clock used for timer 2.
pub const PIT_HZ: f64 = 1_193_182.0;
/// 8088 cycles in one 0x5ED2 tick when DS:0x58C is 0 (mov/dec/jns/dec/jne).
pub const TICK_CYCLES: f64 = 36.0;
/// 4.772727 MHz NTSC 8088 clock (14.31818 MHz / 3).
pub const CPU_HZ: f64 = 4_772_727.0;
/// Microseconds per 0x5ED2 tick at the clock above.
pub const TICK_USEC: f64 = TICK_CYCLES / CPU_HZ * 1_000_000.0;

/// One PIT tone, or a rest when `divisor` is `REST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub divisor: u16,
    pub ticks: u32,
}

/// A 0x5F09 rest (divisor 0xFFFF): speaker off for `ticks`.
pub const REST: u16 = 0xFFFF;

/// Named effects, each a measured entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// 0x5E95: period 0x500, 0x4000 ticks. Invalid move, darkness, gremlin.
    Beep,
    /// 0x60C7 / phrase 0: period 0x4000, 0x0500 ticks. Paralysis, missing button.
    Phrase0,
    /// 0x603B. "ARGH! A trap!"
    Trap,
    /// 0x6083 falling tone. Failed cast, no spell, need wand or staff.
    CastFail,
    /// 0x60AC.
    Sweep60ac,
    /// 0x60D7. "HIT!!!", "Hit!", "Minax is dead!!"
    Hit,
    /// 0x60F2. Field/idol/trap follow-up.
    Protect,
    /// 0x61A6. "HIT!!!" follow-up, "You feel a strange force!"
    Force,
    /// 0x61C3. Paralysis, boots/cloak, missile, sleep.
    Magic,
    /// 0x61E0. "Attack--" and "--Miss".
    Swing,
    /// Space-loop 0x5ED2 with CX=1 (one tick, a click).
    SpaceClick,
}

impl Effect {
    /// Every effect the original plays (the enhanced pack maps each one).
    pub const ALL: [Effect; 11] =
        [Effect::Beep, Effect::Phrase0, Effect::Trap, Effect::CastFail, Effect::Sweep60ac, Effect::Hit, Effect::Protect, Effect::Force, Effect::Magic, Effect::Swing, Effect::SpaceClick];

    pub fn tones(self) -> Vec<Tone> {
        match self {
            Effect::Beep => vec![Tone { divisor: 0x500, ticks: 0x4000 }],
            Effect::Phrase0 => vec![Tone { divisor: 0x4000, ticks: 0x0500 }],
            Effect::Trap => sweep(0x100, 0x4000, 1, 0x1000, 0x80),
            Effect::CastFail => falling(),
            Effect::Sweep60ac => sweep(0x300, 0x1000, 2, 0x200, 8),
            Effect::Hit => sweep(0x200, 0x3000, 0x20, 0xE00, 8),
            Effect::Protect => sweep(0x800, 0x1800, 0x47, 0x800, 8),
            Effect::Force => sweep(0x2F8, 0x320, 0xFFFF, 0x50, 0xF00),
            Effect::Magic => sweep(0x492, 0x4C0, 0xFFFF, 0x5C, 0xB00),
            Effect::Swing => sweep(0x400, 0x1000, 1, 0x200, 0x80),
            // Mid-range of the CS:726B random period (0x100 + (rnd & 0x1F00)).
            Effect::SpaceClick => vec![Tone { divisor: 0x1000, ticks: 1 }],
        }
    }
}

/// 0x5FA9: triangular sweep of PIT divisors.
///
/// `start`/`end` are AX/BX, `step` is CX, `slices` is DX, `bp` is halved for
/// the 0x5ED2 tick count of each slice. A step of 0xFFFF is rewritten to 1
/// and the sweep starts at `end` downward, matching `0 − CX` not being
/// negative.
pub fn sweep(start: u16, end: u16, step: u16, slices: u16, bp: u16) -> Vec<Tone> {
    let ticks = (bp / 2) as u32;
    let (step, mut down) = if signed_neg(0u16.wrapping_sub(step)) { (step, false) } else { (0u16.wrapping_sub(step), true) };
    if step == 0 {
        return Vec::new();
    }
    let mut left = slices;
    let mut out = Vec::new();
    let mut cur;
    if down {
        cur = end;
    } else {
        cur = start;
    }
    while left > 0 {
        if !down {
            loop {
                out.push(Tone { divisor: cur, ticks });
                left -= 1;
                if left == 0 {
                    return out;
                }
                let next = cur.wrapping_add(step);
                if next < end {
                    cur = next;
                } else {
                    cur = end;
                    break;
                }
            }
        }
        loop {
            out.push(Tone { divisor: cur, ticks });
            left -= 1;
            if left == 0 {
                return out;
            }
            let next = cur.wrapping_sub(step);
            if next > start {
                cur = next;
            } else {
                cur = start;
                down = false;
                break;
            }
        }
    }
    out
}

fn signed_neg(x: u16) -> bool {
    (x as i16) < 0
}

/// 0x6083: period starts at 0x800 and falls by 0x40; each slice's ticks start
/// at 0x100 and fall by 2, until the period goes negative.
pub fn falling() -> Vec<Tone> {
    let mut out = Vec::new();
    let mut bx: i16 = 0x800;
    let mut dx: u16 = 0x100;
    while bx >= 0 {
        out.push(Tone { divisor: bx as u16, ticks: dx as u32 });
        dx = dx.wrapping_sub(2);
        bx -= 0x40;
    }
    out
}

/// Hertz for a PIT divisor. A 0 divisor is the 16-bit wrap (65536).
pub fn hz(divisor: u16) -> f64 {
    if divisor == REST {
        0.0
    } else {
        let d = if divisor == 0 { 65_536.0 } else { f64::from(divisor) };
        PIT_HZ / d
    }
}

/// Length of a tone in seconds at the 8088 estimate.
pub fn seconds(ticks: u32) -> f64 {
    f64::from(ticks) * TICK_USEC / 1_000_000.0
}

/// Render square-wave samples (mono i16) for a sequence of tones.
pub fn render(tones: &[Tone], sample_rate: u32, amplitude: i16) -> Vec<i16> {
    let mut out = Vec::new();
    for t in tones {
        let n = ((seconds(t.ticks) * f64::from(sample_rate)).round() as usize).max(1);
        if t.divisor == REST || amplitude == 0 {
            out.resize(out.len() + n, 0);
            continue;
        }
        let f = hz(t.divisor);
        for i in 0..n {
            let phase = f64::from(i as u32) * f / f64::from(sample_rate);
            let s = if phase.fract() < 0.5 { amplitude } else { amplitude.wrapping_neg() };
            out.push(s);
        }
    }
    out
}

/// Effects implied by a command result and the message already written for it.
///
/// This is a conservative map from the measured call sites next to those
/// strings. A trap plays 0x603B then 0x60F2 four times; an overworld HIT!!!
/// plays the attack swing, the hit sweep and the force sweep; a dungeon
/// "Hit!" is the hit sweep alone.
pub fn effects_for(message: &str, combat_hit: Option<bool>) -> Vec<Effect> {
    let m = message;
    if m.contains("ARGH! A trap!") {
        return vec![Effect::Trap, Effect::Protect, Effect::Protect, Effect::Protect, Effect::Protect];
    }
    // F)ire (0x37C1): " Direct-", then 0x2562 reads the direction, and only
    // then 0x60AC (the cannon). The bare prompt and a 0x2562 "Pass" play no
    // cannon. A hit adds 0x60D7 before the 0x2E19 damage path; a surviving
    // Minax ("She's gone!!!") adds 0x61A6 there. A miss is 0x3009 "--Miss",
    // silent.
    if let Some(rest) = m.split("Fire Direct-").nth(1) {
        if !["North", "South", "East", "West"].iter().any(|w| rest.starts_with(w)) {
            return if rest.starts_with("Pass") { vec![Effect::Beep] } else { Vec::new() };
        }
        if rest.contains("--Miss") {
            return vec![Effect::Sweep60ac];
        }
        if rest.contains("She's gone") {
            return vec![Effect::Sweep60ac, Effect::Hit, Effect::Force];
        }
        return vec![Effect::Sweep60ac, Effect::Hit];
    }
    if m.contains("Need wand or staff!") || m.contains("No spell!") || m.contains("Failed!") {
        return vec![Effect::CastFail];
    }
    if m.contains("HIT!!!") {
        return vec![Effect::Swing, Effect::Hit, Effect::Force];
    }
    if m.contains("Hit!") {
        return vec![Effect::Hit];
    }
    if m.contains("--Miss") || m.ends_with("Miss") {
        return vec![Effect::Swing, Effect::Swing];
    }
    if m.contains("Minax is dead") {
        return vec![Effect::Hit];
    }
    if m.contains("You feel a strange force!") {
        return vec![Effect::Force];
    }
    if m.contains("Saved by Idol") || m.contains("Minax cries") || m.contains("Ring protects") || m.contains("Field causes") {
        return vec![Effect::Protect];
    }
    if m.contains("Brass Button") {
        return vec![Effect::Phrase0];
    }
    if m.contains("paraliz") || m.contains("Paraliz") || m.contains("paralyz") || m.contains("Paralyz") {
        // Overworld "Paralized!" uses phrase 0; Legs/Arms lines use 0x61C3.
        if m.contains("Legs") || m.contains("Arms") {
            return vec![Effect::Magic];
        }
        return vec![Effect::Phrase0];
    }
    if m.contains("Magical Boots") || m.contains("Magical Cloak") || m.contains("Magic Missile") || m.contains("Sleep Spell") {
        return vec![Effect::Magic];
    }
    // 0x2562 overflow prints "Pass" after the prompt and leaves through 0x0C30.
    if m.ends_with("Pass") && m != "Pass" {
        return vec![Effect::Beep];
    }
    if m.contains("Invalid move!") || m.contains("It's dark!") || m.contains("Torch Burned out!") || m.contains("torch is blown out") || m.contains("Gremlin stole") || m.contains("strong magic") {
        return vec![Effect::Beep];
    }
    match combat_hit {
        Some(true) => vec![Effect::Swing, Effect::Hit, Effect::Force],
        Some(false) => vec![Effect::Swing, Effect::Swing],
        None => Vec::new(),
    }
}

/// CS:0BB9, after the planet map render: one 0x60AC per monster that stepped
/// onto the party (`inc [0x20]`), and 0x60F2 (Protect) on the first `hits`
/// of those (`inc [0x21]` on a failed armour roll). `dec [0x21]` going
/// negative skips Protect for the remaining swings.
pub fn planet_engagement(swings: u8, hits: u8) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut swings = swings;
    let mut hits = hits;
    while swings != 0 {
        out.push(Effect::Sweep60ac);
        swings = swings.wrapping_sub(1);
        let (next, wrapped) = hits.overflowing_sub(1);
        hits = next;
        if !wrapped {
            out.push(Effect::Protect);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beep_and_phrase0_are_the_measured_periods() {
        assert_eq!(Effect::Beep.tones(), vec![Tone { divisor: 0x500, ticks: 0x4000 }]);
        assert_eq!(Effect::Phrase0.tones(), vec![Tone { divisor: 0x4000, ticks: 0x0500 }]);
        assert!((hz(0x500) - PIT_HZ / 1280.0).abs() < 0.01);
        // 0x4000 ticks × 36 / 4.772727e6 ≈ 123.9 ms
        assert!((seconds(0x4000) * 1000.0 - 123.9).abs() < 1.0);
    }

    #[test]
    fn falling_tone_starts_at_0x800_and_stops_when_bx_goes_negative() {
        let t = falling();
        assert_eq!(t.first(), Some(&Tone { divisor: 0x800, ticks: 0x100 }));
        assert_eq!(t[1], Tone { divisor: 0x7C0, ticks: 0xFE });
        assert_eq!(t.last(), Some(&Tone { divisor: 0, ticks: 0x100 - 2 * (t.len() as u32 - 1) }));
        // 0x800 / 0x40 + 1 (the zero) = 33 slices
        assert_eq!(t.len(), 33);
    }

    #[test]
    fn trap_sweep_is_a_one_way_climb_of_4096_slices() {
        let t = Effect::Trap.tones();
        assert_eq!(t.len(), 0x1000);
        assert_eq!(t[0], Tone { divisor: 0x100, ticks: 0x40 });
        assert_eq!(t[1], Tone { divisor: 0x101, ticks: 0x40 });
        assert_eq!(t[0xFFF], Tone { divisor: 0x100 + 0xFFF, ticks: 0x40 });
    }

    #[test]
    fn force_sweep_rewrites_step_ffff_and_starts_at_the_end() {
        let t = Effect::Force.tones();
        assert_eq!(t.len(), 0x50);
        assert_eq!(t[0], Tone { divisor: 0x320, ticks: 0x780 });
        assert_eq!(t[1], Tone { divisor: 0x31F, ticks: 0x780 });
        // 0x320 − 0x2F8 = 40, so index 40 is the start, then it climbs
        assert_eq!(t[0x28], Tone { divisor: 0x2F8, ticks: 0x780 });
        assert_eq!(t[0x29], Tone { divisor: 0x2F9, ticks: 0x780 });
    }

    #[test]
    fn hit_sweep_uses_a_0x20_step_and_four_ticks() {
        let t = Effect::Hit.tones();
        assert_eq!(t.len(), 0xE00);
        assert_eq!(t[0], Tone { divisor: 0x200, ticks: 4 });
        assert_eq!(t[1], Tone { divisor: 0x220, ticks: 4 });
    }

    #[test]
    fn effects_for_maps_the_measured_call_sites() {
        assert_eq!(effects_for("Invalid move!", None), vec![Effect::Beep]);
        assert_eq!(effects_for("ARGH! A trap!", None), vec![Effect::Trap, Effect::Protect, Effect::Protect, Effect::Protect, Effect::Protect]);
        assert_eq!(effects_for("Attack--East--HIT!!!", None), vec![Effect::Swing, Effect::Hit, Effect::Force]);
        assert_eq!(effects_for("Hit!", None), vec![Effect::Hit]);
        assert_eq!(effects_for("Attack--East--Miss", None), vec![Effect::Swing, Effect::Swing]);
        assert_eq!(effects_for("Legs paralyzed!", None), vec![Effect::Magic]);
        assert_eq!(effects_for("--Paralized!", None), vec![Effect::Phrase0]);
        assert_eq!(effects_for("Need wand or staff!", None), vec![Effect::CastFail]);
        assert_eq!(effects_for("Attack--Pass", None), vec![Effect::Beep]);
        assert_eq!(effects_for("Pass", None), vec![]);
        // The F prompt itself is silent; the cannon fires once the direction is read.
        assert_eq!(effects_for("Fire Direct-", None), vec![]);
        assert_eq!(effects_for("Fire Direct-East--Miss", Some(true)), vec![Effect::Sweep60ac]);
        assert_eq!(effects_for("Fire Direct-North", Some(true)), vec![Effect::Sweep60ac, Effect::Hit]);
        assert_eq!(effects_for("Fire Direct-West\rKilled--Gold+05--Exp.+10", Some(true)), vec![Effect::Sweep60ac, Effect::Hit]);
        assert_eq!(effects_for("Fire Direct-South\rShe's gone!!!", Some(true)), vec![Effect::Sweep60ac, Effect::Hit, Effect::Force]);
        assert_eq!(effects_for("Fire Direct-Pass", None), vec![Effect::Beep]);
        assert_eq!(effects_for("", Some(true)), vec![Effect::Swing, Effect::Hit, Effect::Force]);
    }

    #[test]
    fn direction_prompts_play_nothing_until_the_direction_is_read() {
        // Every prompt that calls 0x2562 plays its sound after the key, never
        // while it waits (0x37C1 Fire, 0x2D8F Attack, 0x4250 Transact,
        // 0x44F1 Unlock, 0x4125 Steal, 0x3E2E Offer).
        for prompt in ["Fire Direct-", "Attack--", "Transact-", "Unlock direction-", "Steal direct-", "Offer gold direct-"] {
            assert_eq!(effects_for(prompt, None), vec![], "{prompt}");
        }
    }

    #[test]
    fn planet_engagement_plays_60ac_per_swing_and_protect_per_hit() {
        assert_eq!(planet_engagement(0, 0), vec![]);
        assert_eq!(planet_engagement(1, 0), vec![Effect::Sweep60ac]);
        assert_eq!(planet_engagement(1, 1), vec![Effect::Sweep60ac, Effect::Protect]);
        assert_eq!(planet_engagement(3, 2), vec![Effect::Sweep60ac, Effect::Protect, Effect::Sweep60ac, Effect::Protect, Effect::Sweep60ac]);
        // leftover hits are unused once swings are exhausted
        assert_eq!(planet_engagement(1, 3), vec![Effect::Sweep60ac, Effect::Protect]);
    }

    #[test]
    fn render_writes_a_non_silent_square_wave() {
        let s = render(&Effect::Beep.tones(), 22_050, 1000);
        assert!(s.len() > 1000);
        assert!(s.contains(&1000));
        assert!(s.contains(&-1000));
    }
}
