//! The optional enhanced sound effects (F1 → Sound → Enhanced; docs/ENHANCEMENTS.md).
//!
//! The original plays eleven PC-speaker effects (`speaker::Effect`) and is
//! silent for everything else (footsteps, doors, boarding, time doors, the
//! rocket, the plane). In the enhanced mode every one of those eleven is
//! replaced by a sound from the pack (`assets/enhanced/sounds/<event>.wav`),
//! and the events the original leaves silent get quiet sounds of their own.
//! An event with no file keeps the original beeps. Timing never changes.
//!
//! The pack format, WAV reader, resampler and review reel are ported from
//! the Ultima I engine (`soundpack.rs`, GPL-3.0-or-later). About two thirds
//! of the sounds are that engine's (CC BY-SA 4.0); the rest are new, made
//! by `tools/gen_enhanced_sounds.py` (see `assets/enhanced/sounds/CREDITS`).

use crate::map::{MapId, MapKind, Terrain};
use crate::overworld::PlayState;
use crate::rocket::msg;
use crate::rules::TransportKind;
use crate::speaker::{self, Effect};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// One enhanced sound, named after its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sfx {
    // Replace an original effect.
    /// Walking into something, "Invalid move!" (original Beep).
    Bump,
    /// "It's dark!", a burnt-out torch, a gremlin, "strong magic" (Beep).
    Error,
    /// Paralysis, the missing Brass Button, the plane's idle tick (Phrase0).
    Thud,
    /// "ARGH! A trap!" (Trap).
    Trap,
    /// A spell that fails, "No spell!", "Need wand or staff!" (CastFail).
    SpellFail,
    /// A monster swings at you (Sweep60ac, overworld and dungeon).
    MonsterAttack,
    /// A ship's cannons, once F's direction is chosen (Sweep60ac).
    Cannon,
    /// Your blow lands (Hit).
    Hit,
    /// "Minax is dead!!" (Hit).
    Kill,
    /// You take damage; trap follow-ups (Protect).
    Hurt,
    /// The Idol, Ring or force field saves you (Protect).
    Ward,
    /// "Minax cries ..." (Protect).
    MinaxCry,
    /// The follow-up thud of a heavy blow, "You feel a strange force!" (Force).
    Force,
    /// Magic that works: boots, cloak, missile, sleep, paralysis spells (Magic).
    Magic,
    /// You swing a weapon (Swing).
    Attack,
    /// Your attack misses (the second Swing).
    Miss,
    /// One star-field frame in space (SpaceClick).
    Starfield,
    // Silent in the original.
    /// A step in a town, castle, tower or dungeon.
    Step,
    /// A step through a door.
    Door,
    FootGrass,
    FootForest,
    Hooves,
    Waves,
    /// A step in a plane on the ground.
    Engine,
    /// Boarding or leaving a horse, ship, plane or rocket.
    Board,
    /// Gold changes hands.
    Coin,
    /// A time door is taken.
    TimeDoor,
    /// The rocket lifts off.
    RocketLaunch,
    /// "Hyperwarp engaged!"
    Hyperwarp,
    /// Landing on a planet.
    Landing,
    /// A crash landing.
    Crash,
    /// The rocket explodes.
    Explosion,
    PlaneTakeoff,
    PlaneLand,
    Death,
    /// Minax is slain.
    Victory,
}

impl Sfx {
    pub const ALL: [Sfx; 36] = [
        Sfx::Bump,
        Sfx::Error,
        Sfx::Thud,
        Sfx::Trap,
        Sfx::SpellFail,
        Sfx::MonsterAttack,
        Sfx::Cannon,
        Sfx::Hit,
        Sfx::Kill,
        Sfx::Hurt,
        Sfx::Ward,
        Sfx::MinaxCry,
        Sfx::Force,
        Sfx::Magic,
        Sfx::Attack,
        Sfx::Miss,
        Sfx::Starfield,
        Sfx::Step,
        Sfx::Door,
        Sfx::FootGrass,
        Sfx::FootForest,
        Sfx::Hooves,
        Sfx::Waves,
        Sfx::Engine,
        Sfx::Board,
        Sfx::Coin,
        Sfx::TimeDoor,
        Sfx::RocketLaunch,
        Sfx::Hyperwarp,
        Sfx::Landing,
        Sfx::Crash,
        Sfx::Explosion,
        Sfx::PlaneTakeoff,
        Sfx::PlaneLand,
        Sfx::Death,
        Sfx::Victory,
    ];

    /// The file name (without `.wav`).
    pub fn name(self) -> &'static str {
        match self {
            Sfx::Bump => "bump",
            Sfx::Error => "error",
            Sfx::Thud => "thud",
            Sfx::Trap => "trap",
            Sfx::SpellFail => "spell_fail",
            Sfx::MonsterAttack => "monster_attack",
            Sfx::Cannon => "cannon",
            Sfx::Hit => "hit",
            Sfx::Kill => "kill",
            Sfx::Hurt => "hurt",
            Sfx::Ward => "ward",
            Sfx::MinaxCry => "minax_cry",
            Sfx::Force => "force",
            Sfx::Magic => "magic",
            Sfx::Attack => "attack",
            Sfx::Miss => "miss",
            Sfx::Starfield => "starfield",
            Sfx::Step => "step",
            Sfx::Door => "door",
            Sfx::FootGrass => "foot_grass",
            Sfx::FootForest => "foot_forest",
            Sfx::Hooves => "hooves",
            Sfx::Waves => "waves",
            Sfx::Engine => "engine",
            Sfx::Board => "board",
            Sfx::Coin => "coin",
            Sfx::TimeDoor => "time_door",
            Sfx::RocketLaunch => "rocket_launch",
            Sfx::Hyperwarp => "hyperwarp",
            Sfx::Landing => "landing",
            Sfx::Crash => "crash",
            Sfx::Explosion => "explosion",
            Sfx::PlaneTakeoff => "plane_takeoff",
            Sfx::PlaneLand => "plane_land",
            Sfx::Death => "death",
            Sfx::Victory => "victory",
        }
    }

    /// What it is played for.
    pub fn describe(self) -> &'static str {
        match self {
            Sfx::Bump => "invalid move: walking into a wall, water or a blocked door",
            Sfx::Error => "darkness, a burnt-out torch, a gremlin, strong magic, a pass",
            Sfx::Thud => "paralysis, the missing Brass Button, the idle plane tick",
            Sfx::Trap => "ARGH! A trap!",
            Sfx::SpellFail => "a spell fails: no spell, need wand or staff, failed",
            Sfx::MonsterAttack => "a monster swings at you (overworld or below ground)",
            Sfx::Cannon => "a ship fires its cannons",
            Sfx::Hit => "your blow lands",
            Sfx::Kill => "Minax is dead!!",
            Sfx::Hurt => "you take damage; each knock after a trap",
            Sfx::Ward => "the Idol, the Ring or a force field saves you",
            Sfx::MinaxCry => "Minax cries out",
            Sfx::Force => "the thud after a heavy blow; a strange force",
            Sfx::Magic => "magic that works: boots, cloak, missile, sleep, paralysis",
            Sfx::Attack => "you swing a weapon",
            Sfx::Miss => "your attack misses",
            Sfx::Starfield => "each star-field frame in space",
            Sfx::Step => "a step in a town, castle, tower or dungeon",
            Sfx::Door => "a step through a door",
            Sfx::FootGrass => "a step on foot over grass, roads and open ground",
            Sfx::FootForest => "a step on foot through forest or swamp",
            Sfx::Hooves => "a step on a horse",
            Sfx::Waves => "a move aboard a ship",
            Sfx::Engine => "a step in a plane on the ground",
            Sfx::Board => "boarding or leaving a horse, ship, plane or rocket",
            Sfx::Coin => "gold changes hands",
            Sfx::TimeDoor => "a time door carries you to another era",
            Sfx::RocketLaunch => "the rocket lifts off",
            Sfx::Hyperwarp => "Hyperwarp engaged!",
            Sfx::Landing => "landing on a planet",
            Sfx::Crash => "a crash landing",
            Sfx::Explosion => "the rocket explodes",
            Sfx::PlaneTakeoff => "the plane takes off",
            Sfx::PlaneLand => "the plane lands",
            Sfx::Death => "you die",
            Sfx::Victory => "Minax is slain",
        }
    }

    /// The original effect this sound replaces (`None`: silent in the original).
    pub fn original(self) -> Option<Effect> {
        Some(match self {
            Sfx::Bump | Sfx::Error => Effect::Beep,
            Sfx::Thud => Effect::Phrase0,
            Sfx::Trap => Effect::Trap,
            Sfx::SpellFail => Effect::CastFail,
            Sfx::MonsterAttack | Sfx::Cannon => Effect::Sweep60ac,
            Sfx::Hit | Sfx::Kill => Effect::Hit,
            Sfx::Hurt | Sfx::Ward | Sfx::MinaxCry => Effect::Protect,
            Sfx::Force => Effect::Force,
            Sfx::Magic => Effect::Magic,
            Sfx::Attack | Sfx::Miss => Effect::Swing,
            Sfx::Starfield => Effect::SpaceClick,
            _ => return None,
        })
    }

    /// The sound that stands in for an original effect when nothing more
    /// specific is known. Exhaustive: a new effect cannot be left out.
    pub fn for_effect(e: Effect) -> Sfx {
        match e {
            Effect::Beep => Sfx::Bump,
            Effect::Phrase0 => Sfx::Thud,
            Effect::Trap => Sfx::Trap,
            Effect::CastFail => Sfx::SpellFail,
            Effect::Sweep60ac => Sfx::MonsterAttack,
            Effect::Hit => Sfx::Hit,
            Effect::Protect => Sfx::Hurt,
            Effect::Force => Sfx::Force,
            Effect::Magic => Sfx::Magic,
            Effect::Swing => Sfx::Attack,
            Effect::SpaceClick => Sfx::Starfield,
        }
    }

    /// Played in a queue after the one before it (an original effect's slot,
    /// as the original's beeps follow each other), or alongside whatever is
    /// playing and restarting if it is still sounding (everything else).
    pub fn queued(self) -> bool {
        self.original().is_some() && !self.ambient()
    }

    /// Ambient sounds: far under the beeps (steps and the star field).
    pub fn ambient(self) -> bool {
        matches!(self, Sfx::Step | Sfx::FootGrass | Sfx::FootForest | Sfx::Hooves | Sfx::Waves | Sfx::Engine | Sfx::Starfield)
    }

    /// A footstep (only these obey the Footsteps option).
    pub fn is_footstep(self) -> bool {
        matches!(self, Sfx::Step | Sfx::Door | Sfx::FootGrass | Sfx::FootForest | Sfx::Hooves | Sfx::Waves | Sfx::Engine)
    }
}

/// The enhanced sounds for what `speaker::effects_for` (or the front end)
/// would play as `effects`, given the message printed for it. Same count and
/// order as the effects, so the timing is the original's.
pub fn sequence(message: &str, effects: &[Effect]) -> Vec<Sfx> {
    let m = message;
    let mut out: Vec<Sfx> = effects.iter().map(|&e| Sfx::for_effect(e)).collect();
    for (i, e) in effects.iter().enumerate() {
        out[i] = match e {
            Effect::Beep if !m.contains("Invalid move!") => Sfx::Error,
            Effect::Sweep60ac if m.contains("Fire Direct-") => Sfx::Cannon,
            Effect::Hit if m.contains("Minax is dead") => Sfx::Kill,
            Effect::Protect if m.contains("Saved by Idol") || m.contains("Ring protects") || m.contains("Field causes") => Sfx::Ward,
            Effect::Protect if m.contains("Minax cries") => Sfx::MinaxCry,
            _ => out[i],
        };
    }
    // A miss is two swings: the swing, then its whiff.
    if effects == [Effect::Swing, Effect::Swing] {
        out[1] = Sfx::Miss;
    }
    out
}

/// The sound for an inline EXE message the front end drains (`None`: none).
pub fn for_exe_message(m: u16) -> Option<Sfx> {
    match m {
        msg::ENGAGED => Some(Sfx::Hyperwarp),
        msg::EXPLODED => Some(Sfx::Explosion),
        _ => None,
    }
}

/// What the footsteps and event watcher sees of the game between two looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snap {
    pub map: MapId,
    pub kind: Option<MapKind>,
    /// x, y and dungeon level.
    pub pos: (u8, u8, u8),
    pub below: bool,
    pub transport: TransportKind,
    pub gold: u16,
    pub alive: bool,
    pub flight: bool,
    pub space: bool,
    pub landing: bool,
    /// What the party stands on (overworld and town only).
    pub ground: Terrain,
}

impl Snap {
    pub fn of(st: &PlayState) -> Snap {
        let (pos, below, ground) = match &st.crawl {
            Some(c) => ((c.x, c.y, c.level), true, Terrain::Empty),
            None => ((st.player.x(), st.player.y(), 0), false, st.terrain_at(st.player.x(), st.player.y())),
        };
        Snap {
            map: st.map_id,
            kind: st.map_id.kind(),
            pos,
            below,
            transport: st.transport,
            gold: st.player.gold(),
            alive: st.alive(),
            flight: st.flight.is_some(),
            space: st.space.is_some(),
            landing: st.landing.is_some(),
            ground,
        }
    }
}

/// The silent-original events between two looks at the game, in order.
/// `steps` is the Footsteps option. Nothing is returned for the first look.
pub fn events(prev: &Snap, now: &Snap, steps: bool) -> Vec<Sfx> {
    let mut v = Vec::new();
    if prev.alive && !now.alive {
        if prev.landing {
            v.push(Sfx::Crash);
        }
        v.push(Sfx::Death);
        return v;
    }
    if !now.alive {
        return v;
    }
    if !prev.space && now.space {
        v.push(Sfx::RocketLaunch);
    }
    if prev.flight != now.flight {
        v.push(if now.flight { Sfx::PlaneTakeoff } else { Sfx::PlaneLand });
    }
    if prev.map != now.map {
        if prev.space && !now.space {
            v.push(Sfx::Landing);
        } else if prev.map.group == now.map.group && prev.map.tens() != now.map.tens() && prev.map.ones() == 0 && now.map.ones() == 0 {
            v.push(Sfx::TimeDoor);
        } else if !now.space {
            v.push(Sfx::Door);
        }
        return v;
    }
    if prev.transport != now.transport {
        v.push(Sfx::Board);
    } else if prev.pos != now.pos && !prev.flight && !now.flight && !now.space && steps {
        if let Some(s) = footstep(now) {
            v.push(s);
        }
    }
    if prev.gold != now.gold {
        v.push(Sfx::Coin);
    }
    v
}

/// The step sound for arriving at `now`.
pub fn footstep(now: &Snap) -> Option<Sfx> {
    if now.below {
        return Some(Sfx::Step);
    }
    match now.transport {
        TransportKind::Horse => Some(Sfx::Hooves),
        TransportKind::Ship => Some(Sfx::Waves),
        TransportKind::Plane => Some(Sfx::Engine),
        TransportKind::Rocket => None,
        TransportKind::Foot => Some(match (now.kind, now.ground) {
            (_, Terrain::DoorOrI) => Sfx::Door,
            (Some(MapKind::Town), _) => Sfx::Step,
            (_, Terrain::Forest | Terrain::Swamp) => Sfx::FootForest,
            _ => Sfx::FootGrass,
        }),
    }
}

/// Decoded sounds, mono 16-bit at the output rate, levelled to the beeps.
#[derive(Debug, Default, Clone)]
pub struct SoundPack {
    pub rate: u32,
    pub clips: BTreeMap<Sfx, Arc<Vec<i16>>>,
    pub warnings: Vec<String>,
}

/// The beeps' amplitude in the engine's output (`audio.rs`).
pub const BEEP_AMP: i16 = 8_000;
/// The amplitude the pack's files are levelled for (the Ultima I engine's beeps).
pub const PACK_AMP: i16 = 6_000;

impl SoundPack {
    /// Loads `dir/<event>.wav` for every event, resampled to `rate` and scaled
    /// from the pack's beep level to this engine's.
    pub fn load(dir: &Path, rate: u32) -> SoundPack {
        let mut p = SoundPack { rate, ..Default::default() };
        let k = f32::from(BEEP_AMP) / f32::from(PACK_AMP);
        for s in Sfx::ALL {
            let f = dir.join(format!("{}.wav", s.name()));
            let Ok(bytes) = std::fs::read(&f) else { continue };
            match decode_wav(&bytes) {
                Ok((r, data)) => {
                    let mut c = resample(&data, r, rate);
                    for x in &mut c {
                        *x = (f32::from(*x) * k).round().clamp(-32768.0, 32767.0) as i16;
                    }
                    p.clips.insert(s, Arc::new(c));
                }
                Err(e) => p.warnings.push(format!("{}: {e}", f.display())),
            }
        }
        p
    }

    pub fn get(&self, s: Sfx) -> Option<&Arc<Vec<i16>>> {
        self.clips.get(&s)
    }
}

/// A review reel: for every event in turn, its original effect (if it has
/// one), a short gap, the pack's sound, a longer gap. Returns the samples at
/// the pack's rate and one line per event.
pub fn demo_reel(p: &SoundPack) -> (Vec<i16>, Vec<String>) {
    let rate = p.rate.max(8000);
    let gap = |ms: u32| vec![0i16; (rate * ms / 1000) as usize];
    let mut out = gap(300);
    let mut lines = Vec::new();
    for (i, s) in Sfx::ALL.iter().enumerate() {
        let at = out.len() as f64 / f64::from(rate);
        let beep = s.original().map(|e| speaker::render(&e.tones(), rate, BEEP_AMP));
        if let Some(b) = &beep {
            // The long sweeps are shown in full only once (their first second).
            let n = b.len().min(rate as usize * 2);
            out.extend_from_slice(&b[..n]);
            out.extend(gap(400));
        }
        let enh = p.get(*s);
        if let Some(c) = enh {
            out.extend_from_slice(c);
        }
        out.extend(gap(900));
        let what = match (s.original(), enh.is_some()) {
            (Some(e), true) => format!("original {e:?}, then enhanced {}.wav", s.name()),
            (Some(e), false) => format!("original {e:?} only (no enhanced sound: falls back)"),
            (None, true) => format!("silent in the original; enhanced {}.wav", s.name()),
            (None, false) => "silent in both".to_string(),
        };
        lines.push(format!("{:2}. {:>2}:{:04.1}  {:<15} {what}", i + 1, (at / 60.0) as u32, at % 60.0, s.name()));
    }
    (out, lines)
}

/// Reads a PCM WAV (8- or 16-bit, any channel count; channels are averaged).
/// Returns the rate and mono samples.
pub fn decode_wav(b: &[u8]) -> Result<(u32, Vec<i16>), String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut o = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while o + 8 <= b.len() {
        let id = &b[o..o + 4];
        let len = u32_at(o + 4) as usize;
        let body = o + 8;
        let end = (body + len).min(b.len());
        if id == b"fmt " && len >= 16 {
            fmt = Some((u16_at(body), u16_at(body + 2), u32_at(body + 4), u16_at(body + 14)));
        } else if id == b"data" {
            let (tag, ch, rate, bits) = fmt.ok_or("data before fmt")?;
            if tag != 1 {
                return Err(format!("format {tag} is not PCM"));
            }
            let ch = usize::from(ch.max(1));
            let d = &b[body..end];
            let samples: Vec<i32> = match bits {
                16 => d.chunks_exact(2).map(|c| i32::from(i16::from_le_bytes([c[0], c[1]]))).collect(),
                8 => d.iter().map(|&v| (i32::from(v) - 128) << 8).collect(),
                _ => return Err(format!("{bits}-bit samples are not supported")),
            };
            let mono = samples.chunks_exact(ch).map(|f| (f.iter().sum::<i32>() / ch as i32) as i16).collect();
            return Ok((rate, mono));
        }
        o = body + len + (len & 1);
    }
    Err("no data chunk".into())
}

/// Linear-interpolation resampling.
pub fn resample(s: &[i16], from: u32, to: u32) -> Vec<i16> {
    if from == to || s.is_empty() || from == 0 {
        return s.to_vec();
    }
    let n = (s.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    let step = f64::from(from) / f64::from(to);
    (0..n)
        .map(|i| {
            let x = i as f64 * step;
            let k = x as usize;
            let f = x - k as f64;
            let a = f64::from(s[k.min(s.len() - 1)]);
            let b = f64::from(s[(k + 1).min(s.len() - 1)]);
            (a + (b - a) * f).round() as i16
        })
        .collect()
}

/// Mono 16-bit PCM WAV (the music module's writer).
pub fn encode_wav(rate: u32, s: &[i16]) -> Vec<u8> {
    crate::music::encode_wav(rate, s)
}

/// Loudness as heard: the RMS of the loudest 50 ms of a sound (the whole
/// sound if shorter).
pub fn loudness(s: &[i16], rate: u32) -> f64 {
    let w = ((rate / 20) as usize).clamp(1, s.len().max(1));
    if s.is_empty() {
        return 0.0;
    }
    let sq: Vec<f64> = s.iter().map(|&x| f64::from(x) * f64::from(x)).collect();
    let mut acc: f64 = sq[..w.min(sq.len())].iter().sum();
    let mut best = acc;
    for i in w..sq.len() {
        acc += sq[i] - sq[i - w];
        best = best.max(acc);
    }
    (best / w as f64).sqrt()
}

/// The sounds folder to use: `<pack dir>/sounds`.
pub fn sounds_dir(pack_dir: &Path) -> std::path::PathBuf {
    pack_dir.join("sounds")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced/sounds")
    }

    #[test]
    fn wav_round_trip_and_resample() {
        let s: Vec<i16> = (0..100).map(|i| (i * 100) as i16).collect();
        let (r, d) = decode_wav(&encode_wav(22050, &s)).unwrap();
        assert_eq!((r, d.clone()), (22050, s));
        let up = resample(&d, 22050, 44100);
        assert_eq!(up.len(), 200);
        assert_eq!(up[2], d[1]);
        assert!(decode_wav(b"RIFF....WAVEjunk").is_err());
    }

    #[test]
    fn every_original_effect_has_an_enhanced_sound_and_every_sound_a_home() {
        // Every effect the original plays maps to a sound whose original() is that effect.
        for e in Effect::ALL {
            let s = Sfx::for_effect(e);
            assert_eq!(s.original(), Some(e), "{e:?}");
            assert_eq!(s.queued(), e != Effect::SpaceClick, "only the star-field click restarts instead of queueing");
        }
        // ...and every sound that replaces an effect is reachable from the messages.
        let mut reachable = std::collections::BTreeSet::new();
        for e in Effect::ALL {
            reachable.insert(Sfx::for_effect(e));
        }
        for (msg, fx) in [
            ("Invalid move!", vec![Effect::Beep]),
            ("It's dark!", vec![Effect::Beep]),
            ("Fire Direct-East--Miss", vec![Effect::Sweep60ac]),
            ("Minax is dead!!", vec![Effect::Hit]),
            ("Saved by Idol", vec![Effect::Protect]),
            ("Ring protects", vec![Effect::Protect]),
            ("Field causes", vec![Effect::Protect]),
            ("Minax cries", vec![Effect::Protect]),
            ("Attack--East--Miss", vec![Effect::Swing, Effect::Swing]),
        ] {
            let seq = sequence(msg, &fx);
            assert_eq!(seq.len(), fx.len());
            reachable.extend(seq);
        }
        for s in Sfx::ALL {
            if s.original().is_some() {
                assert!(reachable.contains(&s), "{s:?} is never chosen");
            }
        }
        assert_eq!(Sfx::ALL.len(), Sfx::ALL.iter().collect::<std::collections::BTreeSet<_>>().len());
    }

    #[test]
    fn sequences_keep_the_originals_count_and_pick_by_message() {
        let all = [Effect::Swing, Effect::Hit, Effect::Force];
        assert_eq!(sequence("Attack--East--HIT!!!", &all), vec![Sfx::Attack, Sfx::Hit, Sfx::Force]);
        assert_eq!(sequence("", &[Effect::Swing, Effect::Swing]), vec![Sfx::Attack, Sfx::Miss]);
        assert_eq!(sequence("Invalid move!", &[Effect::Beep]), vec![Sfx::Bump]);
        assert_eq!(sequence("Gremlin stole", &[Effect::Beep]), vec![Sfx::Error]);
        assert_eq!(sequence("ARGH! A trap!", &[Effect::Trap, Effect::Protect, Effect::Protect, Effect::Protect, Effect::Protect]), vec![Sfx::Trap, Sfx::Hurt, Sfx::Hurt, Sfx::Hurt, Sfx::Hurt]);
        assert_eq!(sequence("Fire Direct-East--Miss", &[Effect::Sweep60ac]), vec![Sfx::Cannon]);
        assert_eq!(sequence("Fire Direct-North", &[Effect::Sweep60ac, Effect::Hit]), vec![Sfx::Cannon, Sfx::Hit]);
        assert_eq!(sequence("", &[Effect::Sweep60ac, Effect::Protect]), vec![Sfx::MonsterAttack, Sfx::Hurt]);
        // The messages the original plays effects for all map to the same count.
        for msg in [
            "ARGH! A trap!",
            "Fire Direct-East--Miss",
            "Failed!",
            "HIT!!!",
            "Hit!",
            "Attack--North--Miss",
            "Minax is dead!!",
            "You feel a strange force!",
            "Saved by Idol",
            "Brass Button",
            "--Paralized!",
            "Legs paralyzed!",
            "Magical Boots",
            "Attack--Pass",
            "Invalid move!",
        ] {
            let e = speaker::effects_for(msg, None);
            assert!(!e.is_empty(), "{msg}");
            assert_eq!(sequence(msg, &e).len(), e.len(), "{msg}");
        }
    }

    fn snap() -> Snap {
        Snap {
            map: MapId::parse("MAPX20").unwrap(),
            kind: Some(MapKind::Planet),
            pos: (10, 10, 0),
            below: false,
            transport: TransportKind::Foot,
            gold: 100,
            alive: true,
            flight: false,
            space: false,
            landing: false,
            ground: Terrain::Grass,
        }
    }

    #[test]
    fn events_watch_the_game() {
        let a = snap();
        assert_eq!(events(&a, &a, true), vec![]);
        let step = Snap { pos: (11, 10, 0), ..a };
        assert_eq!(events(&a, &step, true), vec![Sfx::FootGrass]);
        assert_eq!(events(&a, &step, false), vec![], "Footsteps off");
        assert_eq!(events(&a, &Snap { ground: Terrain::Forest, ..step }, true), vec![Sfx::FootForest]);
        assert_eq!(events(&a, &Snap { transport: TransportKind::Horse, ..step }, true), vec![Sfx::Board], "boarding is not a step");
        let h = Snap { transport: TransportKind::Horse, ..a };
        assert_eq!(events(&h, &Snap { pos: (11, 10, 0), ..h }, true), vec![Sfx::Hooves]);
        let s = Snap { transport: TransportKind::Ship, ..a };
        assert_eq!(events(&s, &Snap { pos: (9, 10, 0), ..s }, true), vec![Sfx::Waves]);
        let p = Snap { transport: TransportKind::Plane, ..a };
        assert_eq!(events(&p, &Snap { pos: (9, 10, 0), ..p }, true), vec![Sfx::Engine]);
        assert_eq!(events(&p, &Snap { flight: true, pos: (9, 9, 0), ..p }, true), vec![Sfx::PlaneTakeoff]);
        assert_eq!(events(&Snap { flight: true, ..p }, &Snap { pos: (9, 9, 0), ..p }, true), vec![Sfx::PlaneLand]);
        // Towns, doors, below ground.
        let town = Snap { map: MapId::parse("MAPX22").unwrap(), kind: Some(MapKind::Town), ..a };
        assert_eq!(events(&a, &town, true), vec![Sfx::Door], "entering a town");
        assert_eq!(events(&town, &Snap { pos: (11, 10, 0), ..town }, true), vec![Sfx::Step]);
        assert_eq!(events(&town, &Snap { pos: (11, 10, 0), ground: Terrain::DoorOrI, ..town }, true), vec![Sfx::Door]);
        let down = Snap { below: true, ..a };
        assert_eq!(events(&down, &Snap { pos: (10, 11, 0), ..down }, true), vec![Sfx::Step]);
        assert_eq!(events(&down, &Snap { pos: (10, 10, 1), ..down }, true), vec![Sfx::Step], "a ladder is a step too");
        // Gold, era travel, space.
        assert_eq!(events(&a, &Snap { gold: 90, ..a }, true), vec![Sfx::Coin]);
        let era = Snap { map: MapId::parse("MAPX10").unwrap(), ..a };
        assert_eq!(events(&a, &era, true), vec![Sfx::TimeDoor]);
        let launch = Snap { space: true, transport: TransportKind::Rocket, ..a };
        assert_eq!(events(&Snap { transport: TransportKind::Rocket, ..a }, &launch, true), vec![Sfx::RocketLaunch]);
        let landed = Snap { map: MapId::parse("MAPG10").unwrap(), transport: TransportKind::Rocket, ..a };
        assert_eq!(events(&launch, &landed, true), vec![Sfx::Landing]);
        // Death, after a rocket crash too.
        let dead = Snap { alive: false, ..a };
        assert_eq!(events(&a, &dead, true), vec![Sfx::Death]);
        assert_eq!(events(&Snap { landing: true, ..a }, &dead, true), vec![Sfx::Crash, Sfx::Death]);
        assert_eq!(events(&dead, &dead, true), vec![]);
        // Flying and space steps are not footsteps.
        assert_eq!(events(&Snap { flight: true, ..p }, &Snap { flight: true, pos: (1, 1, 0), ..p }, true), vec![]);
    }

    #[test]
    fn exe_messages_pick_hyperwarp_and_explosion() {
        assert_eq!(for_exe_message(msg::ENGAGED), Some(Sfx::Hyperwarp));
        assert_eq!(for_exe_message(msg::EXPLODED), Some(Sfx::Explosion));
        assert_eq!(for_exe_message(msg::CMD), None);
    }

    #[test]
    fn shipped_pack_covers_every_event_and_credits_each() {
        let dir = pack_dir();
        let p = SoundPack::load(&dir, 44100);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        let credits = std::fs::read_to_string(dir.join("CREDITS")).unwrap();
        for s in Sfx::ALL {
            let c = p.get(s).unwrap_or_else(|| panic!("no {}.wav", s.name()));
            assert!(!c.is_empty() && c.len() < 44100 * 3, "{}", s.name());
            assert!(credits.contains(&format!("{}.wav", s.name())), "{} not credited", s.name());
        }
        assert!(credits.contains("CC-BY-SA 4.0"));
        let files = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "wav")).count();
        assert_eq!(files, Sfx::ALL.len(), "a stray or missing wav");
    }

    #[test]
    fn shipped_sounds_are_levelled_to_the_beeps() {
        let p = SoundPack::load(&pack_dir(), 44100);
        let amp = BEEP_AMP;
        for s in Sfx::ALL {
            let c = p.get(s).unwrap();
            let l = loudness(c, 44100);
            let peak = c.iter().map(|x| i32::from(*x).abs()).max().unwrap();
            assert!(peak <= 2 * i32::from(amp), "{} peaks at {peak}", s.name());
            let secs = c.len() as f64 / 44100.0;
            match s.original() {
                Some(e) if !s.ambient() && s != Sfx::Miss => {
                    let beep = loudness(&speaker::render(&e.tones(), 44100, amp), 44100);
                    let r = l / beep;
                    assert!((0.65..=0.95).contains(&r), "{} at {r:.2} of the beep", s.name());
                }
                // Ambient: well under the beeps.
                _ if s.ambient() => assert!(l < 0.2 * f64::from(amp), "{} {l}", s.name()),
                // The whiff after a swing is quiet (Ultima I's rule for it).
                Some(_) => assert!(l < 0.35 * f64::from(amp) && secs <= 0.4, "{} {l}", s.name()),
                // The original is silent here: under the beeps (the U1 rule: death, victory and the crash replace beeps in Ultima I).
                _ => {
                    let loud = matches!(s, Sfx::Death | Sfx::Victory | Sfx::Crash | Sfx::Explosion);
                    assert!(l < if loud { 1.0 } else { 0.65 } * f64::from(amp), "{} {l}", s.name());
                    assert!(secs <= 3.0, "{} lasts {secs}", s.name());
                }
            }
        }
    }

    #[test]
    fn missing_files_fall_back() {
        let dir = std::env::temp_dir().join(format!("u2snd{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hit.wav"), encode_wav(44100, &[3, 6, 9])).unwrap();
        std::fs::write(dir.join("kill.wav"), b"junk").unwrap();
        let p = SoundPack::load(&dir, 44100);
        assert_eq!(p.get(Sfx::Hit).map(|c| c.as_slice()), Some(&[4i16, 8, 12][..]), "scaled from the pack's beep level to ours");
        assert!(p.get(Sfx::Kill).is_none() && p.get(Sfx::Bump).is_none());
        assert_eq!(p.warnings.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn demo_reel_lists_every_event() {
        let mut p = SoundPack { rate: 8000, ..Default::default() };
        p.clips.insert(Sfx::Hit, Arc::new(vec![100; 80]));
        let (w, l) = demo_reel(&p);
        assert_eq!(l.len(), Sfx::ALL.len());
        let hit = l.iter().find(|x| x.contains(" hit ")).unwrap();
        assert!(hit.contains("then enhanced"));
        assert!(l[0].contains("falls back"));
        assert!(w.len() > 8000 * 10);
    }
}
