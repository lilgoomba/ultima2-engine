//! The engine's own area music (an option, off by default).
//!
//! Nothing here comes from the original Ultima II, which has no music, and
//! none of the scores reuse Origin's or later Ultima soundtracks. Every
//! track is an original composition for this engine, kept as a compact
//! score: a key, a tempo, a chord progression, an arrangement and a seed
//! for the melody writer. The score is rendered to samples at run time by
//! a chiptune synthesizer (pulse and triangle waves, a noise drum kit, a
//! soft pad and an echo), so the repository holds no audio files.
//!
//! The synthesizer, the score writer, the renderer and the player are
//! ported from ultima1-engine (GPL-3.0-or-later). The compositions (the
//! scores below) are new, CC-BY-SA 4.0; the code remains GPL-3.0-or-later
//! like the engine (see CREDITS).

use std::f32::consts::TAU;

use crate::map::{MapGroup, MapId, MapKind};

/// What is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    /// Title and character-generation screens.
    Title,
    /// Earth overworld, 9,000,000 B.C. (Pangea, map tens 0).
    Pangea,
    /// Earth overworld, 1423 B.C. (map tens 1).
    Bc,
    /// Earth overworld, 1990 A.D. (map tens 2).
    Ad,
    /// Earth overworld, 2112 A.D. / Aftermath (map tens 3).
    Aftermath,
    /// Earth overworld, Time of Legends (map tens 4).
    Legends,
    /// Galactic wilderness (MAPGnn planets).
    Worlds,
    /// Villages and towns (map ones 1 or 2).
    Town,
    /// Castles other than Minax's (map ones 3, not MAPX03).
    Castle,
    /// Towers and dungeons (first-person).
    Dungeon,
    /// Space travel (rocket, helm, starfield).
    Space,
    /// Short and played once: a time door is taken.
    TimeDoor,
    /// Minax's castle (MAPX03).
    Lair,
    /// Short and played once: Minax defeated.
    Victory,
    /// Processional that loops while the ending is shown.
    Ending,
    /// Short and played once: the player has died.
    Death,
}

impl Track {
    pub const ALL: [Track; 16] = [
        Track::Title,
        Track::Pangea,
        Track::Bc,
        Track::Ad,
        Track::Aftermath,
        Track::Legends,
        Track::Worlds,
        Track::Town,
        Track::Castle,
        Track::Dungeon,
        Track::Space,
        Track::TimeDoor,
        Track::Lair,
        Track::Victory,
        Track::Ending,
        Track::Death,
    ];

    /// Whether it loops (area tracks and the ending) or plays once (stings).
    pub fn loops(self) -> bool {
        !matches!(self, Track::TimeDoor | Track::Victory | Track::Death)
    }

    pub fn name(self) -> &'static str {
        match self {
            Track::Title => "title",
            Track::Pangea => "pangea",
            Track::Bc => "bc",
            Track::Ad => "ad",
            Track::Aftermath => "aftermath",
            Track::Legends => "legends",
            Track::Worlds => "worlds",
            Track::Town => "town",
            Track::Castle => "castle",
            Track::Dungeon => "dungeon",
            Track::Space => "space",
            Track::TimeDoor => "timedoor",
            Track::Lair => "lair",
            Track::Victory => "victory",
            Track::Ending => "ending",
            Track::Death => "death",
        }
    }

    /// The composition's title, in the same style as the Ultima I engine's.
    pub fn title(self) -> &'static str {
        match self {
            Track::Title => "The Enchantress Waits",
            Track::Pangea => "The First Continent",
            Track::Bc => "Years Before",
            Track::Ad => "Nineteen Ninety",
            Track::Aftermath => "After the Fire",
            Track::Legends => "Time of Legends",
            Track::Worlds => "Between Worlds",
            Track::Town => "A Place to Rest",
            Track::Castle => "The King's Audience",
            Track::Dungeon => "Down the Dark Towers",
            Track::Space => "Between the Spheres",
            Track::TimeDoor => "The Gate Opens",
            Track::Lair => "Minax's Lair",
            Track::Victory => "The Enchantress Falls",
            Track::Ending => "The Ages Made Whole",
            Track::Death => "Cut Down",
        }
    }

    /// The area track for a place on the map (not stings, the ending, or death).
    pub fn for_play(map: MapId, in_space: bool, in_dungeon: bool) -> Track {
        if in_space {
            return Track::Space;
        }
        if in_dungeon || matches!(map.kind(), Some(MapKind::Tower | MapKind::Dungeon)) {
            return Track::Dungeon;
        }
        match map.kind() {
            Some(MapKind::Town) if map.group == MapGroup::X && map.number == 3 => Track::Lair,
            Some(MapKind::Town) if map.ones() == 3 => Track::Castle,
            Some(MapKind::Town) => Track::Town,
            Some(MapKind::Planet) if map.group == MapGroup::G => Track::Worlds,
            Some(MapKind::Planet) => match map.tens() {
                0 => Track::Pangea,
                1 => Track::Bc,
                2 => Track::Ad,
                3 => Track::Aftermath,
                4 => Track::Legends,
                _ => Track::Worlds,
            },
            _ => Track::Worlds,
        }
    }
}

#[derive(Clone, Copy)]
enum Inst {
    /// Pulse lead with this duty (eighths) and decay to a sustain.
    Lead(f32),
    /// Short plucked pulse.
    Pluck,
    /// Triangle bass, 4-bit stepped like the old chips.
    Bass,
    /// Thin fast arpeggio pulse.
    Arp,
    /// Two detuned soft saws through a low-pass: the "SNES strings".
    Pad,
    Kick,
    Snare,
    Hat,
}

struct Note {
    at: f32,
    len: f32,
    midi: f32,
    vel: f32,
    inst: Inst,
    wet: bool,
}

/// One chord: its root above the key's root (semitones) and its third,
/// fifth (and seventh) above that.
#[derive(Clone, Copy)]
struct Chord(i32, [i32; 3]);

const MAJ: [i32; 3] = [4, 7, 12];
const MIN: [i32; 3] = [3, 7, 12];
const DIM: [i32; 3] = [3, 6, 12];

struct Style {
    bpm: f32,
    root: i32,
    scale: [i32; 7],
    a: [Chord; 4],
    b: [Chord; 4],
    seed: u32,
    lead: Inst,
    /// Notes in the melody per bar, roughly (0: no melody).
    density: u32,
    arp: bool,
    pad: bool,
    /// Bass: 0 whole notes, 1 root-fifth halves, 2 driving eighths.
    bass: u8,
    /// Sixteen steps; k kick, s snare, h hat, '.' rest.
    drums: &'static str,
}

const IONIAN: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const AEOLIAN: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const HARMONIC: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const MIXOLYDIAN: [i32; 7] = [0, 2, 4, 5, 7, 9, 10];

fn style(t: Track) -> Option<Style> {
    let c = |r, q| Chord(r, q);
    Some(match t {
        Track::Title => Style {
            bpm: 70.0,
            root: 48,
            scale: AEOLIAN,
            a: [c(0, MIN), c(5, MIN), c(8, MAJ), c(3, MAJ)],
            b: [c(7, MAJ), c(0, MIN), c(5, MIN), c(8, MAJ)],
            seed: 17,
            lead: Inst::Lead(0.5),
            density: 3,
            arp: true,
            pad: true,
            bass: 0,
            drums: "................",
        },
        Track::Pangea => Style {
            bpm: 86.0,
            root: 52,
            scale: DORIAN,
            a: [c(0, MIN), c(5, MAJ), c(0, MIN), c(7, MAJ)],
            b: [c(3, MAJ), c(5, MAJ), c(10, MAJ), c(0, MIN)],
            seed: 13,
            lead: Inst::Pluck,
            density: 4,
            arp: false,
            pad: false,
            bass: 2,
            drums: "k.....h.k.s.....",
        },
        Track::Bc => Style {
            bpm: 94.0,
            root: 50,
            scale: PHRYGIAN,
            a: [c(0, MIN), c(8, MAJ), c(7, DIM), c(3, MAJ)],
            b: [c(1, MAJ), c(5, MIN), c(3, MAJ), c(0, MIN)],
            seed: 37,
            lead: Inst::Lead(0.5),
            density: 4,
            arp: true,
            pad: true,
            bass: 1,
            drums: "k...s...k.h.s...",
        },
        Track::Ad => Style {
            bpm: 116.0,
            root: 57,
            scale: IONIAN,
            a: [c(0, MAJ), c(7, MAJ), c(4, MIN), c(0, MAJ)],
            b: [c(5, MAJ), c(9, MIN), c(0, MAJ), c(7, MAJ)],
            seed: 43,
            lead: Inst::Lead(0.25),
            density: 6,
            arp: false,
            pad: false,
            bass: 2,
            drums: "k.hs.hk.s.h.k.hs",
        },
        Track::Aftermath => Style {
            bpm: 98.0,
            root: 46,
            scale: AEOLIAN,
            a: [c(0, MIN), c(10, MAJ), c(3, MAJ), c(8, MAJ)],
            b: [c(5, MIN), c(0, MIN), c(8, MAJ), c(7, MAJ)],
            seed: 53,
            lead: Inst::Pluck,
            density: 3,
            arp: false,
            pad: false,
            bass: 0,
            drums: "k.s.....k...s.h.",
        },
        Track::Legends => Style {
            bpm: 82.0,
            root: 53,
            scale: LYDIAN,
            a: [c(0, MAJ), c(7, MAJ), c(9, MIN), c(5, MAJ)],
            b: [c(2, MAJ), c(0, MAJ), c(7, MAJ), c(9, MIN)],
            seed: 59,
            lead: Inst::Lead(0.5),
            density: 4,
            arp: true,
            pad: true,
            bass: 1,
            drums: "k...s.h.....s.h.",
        },
        Track::Worlds => Style {
            bpm: 108.0,
            root: 54,
            scale: DORIAN,
            a: [c(0, MIN), c(7, MAJ), c(5, MAJ), c(3, MAJ)],
            b: [c(10, MAJ), c(0, MIN), c(7, MAJ), c(5, MAJ)],
            seed: 61,
            lead: Inst::Lead(0.125),
            density: 3,
            arp: true,
            pad: true,
            bass: 1,
            drums: "................",
        },
        Track::Town => Style {
            bpm: 104.0,
            root: 51,
            scale: MIXOLYDIAN,
            a: [c(0, MAJ), c(5, MAJ), c(7, MAJ), c(0, MAJ)],
            b: [c(5, MAJ), c(9, MIN), c(0, MAJ), c(7, MAJ)],
            seed: 67,
            lead: Inst::Lead(0.25),
            density: 5,
            arp: false,
            pad: true,
            bass: 1,
            drums: "k.h.s.h...h.s.hk",
        },
        Track::Castle => Style {
            bpm: 88.0,
            root: 47,
            scale: IONIAN,
            a: [c(0, MAJ), c(9, MIN), c(5, MAJ), c(7, MAJ)],
            b: [c(7, MAJ), c(5, MAJ), c(0, MAJ), c(4, MIN)],
            seed: 71,
            lead: Inst::Lead(0.5),
            density: 3,
            arp: true,
            pad: true,
            bass: 1,
            drums: "k.....s.k.....s.",
        },
        Track::Dungeon => Style {
            bpm: 62.0,
            root: 44,
            scale: PHRYGIAN,
            a: [c(0, MIN), c(10, MAJ), c(8, MAJ), c(5, MIN)],
            b: [c(1, MAJ), c(8, MAJ), c(5, MIN), c(0, MIN)],
            seed: 73,
            lead: Inst::Pluck,
            density: 2,
            arp: false,
            pad: true,
            bass: 0,
            drums: "k.........s.....",
        },
        Track::Space => Style {
            bpm: 94.0,
            root: 49,
            scale: DORIAN,
            a: [c(0, MIN), c(5, MAJ), c(10, MAJ), c(7, MAJ)],
            b: [c(8, MAJ), c(3, MAJ), c(0, MIN), c(5, MAJ)],
            seed: 79,
            lead: Inst::Lead(0.125),
            density: 3,
            arp: true,
            pad: true,
            bass: 1,
            drums: "................",
        },
        Track::Lair => Style {
            bpm: 136.0,
            root: 46,
            scale: HARMONIC,
            a: [c(0, MIN), c(8, MAJ), c(11, DIM), c(5, MIN)],
            b: [c(3, MAJ), c(11, DIM), c(0, MIN), c(8, MAJ)],
            seed: 83,
            lead: Inst::Lead(0.25),
            density: 6,
            arp: false,
            pad: false,
            bass: 2,
            drums: "ks..ks..k.hsks..",
        },
        Track::TimeDoor | Track::Victory | Track::Ending | Track::Death => return None,
    })
}

/// A tiny repeatable random sequence for the melody writer.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

/// Bar rhythms in sixteenths, from sparse to busy.
const RHYTHMS: [&[u32]; 9] = [&[16], &[8, 8], &[12, 4], &[4, 4, 8], &[6, 2, 8], &[4, 4, 4, 4], &[6, 2, 4, 4], &[2, 2, 4, 4, 4], &[3, 3, 2, 4, 2, 2]];

/// The nearest scale degree's pitch to `want` among `root` + `scale`.
fn snap(want: i32, root: i32, scale: &[i32]) -> i32 {
    (want - 3..=want + 3).filter(|p| scale.contains(&((p - root).rem_euclid(12)))).min_by_key(|p| (p - want).abs()).unwrap_or(want)
}

/// The score as notes (times in beats).

/// The score as notes (times in beats).
fn score(t: Track) -> (Vec<Note>, f32, f32) {
    if t == Track::Ending {
        return ending_score();
    }
    let n = |at: f32, len: f32, midi: i32, vel: f32, inst: Inst, wet: bool| Note { at, len, midi: midi as f32, vel, inst, wet };
    let mut v = Vec::new();
    let Some(s) = style(t) else {
        return sting_score(t);
    };
    let mut r = Rng(s.seed.wrapping_mul(2_654_435_761).max(1));
    let bars = 16;
    // The melody: four-bar phrases A A' B A'', each bar's rhythm and shape
    // written once and replayed on the chord of the moment.
    let mut motifs: Vec<(Vec<u32>, Vec<i32>)> = Vec::new();
    for _ in 0..4 {
        let pick = (s.density as usize + r.below(3) as usize).saturating_sub(1).min(RHYTHMS.len() - 1);
        let rh = RHYTHMS[pick].to_vec();
        let shape = rh.iter().map(|_| r.below(5) as i32 - 2).collect();
        motifs.push((rh, shape));
    }
    let mut last = s.root + 24;
    for bar in 0..bars {
        let ch = if bar < 8 { s.a[bar % 4] } else { s.b[bar % 4] };
        let base = s.root + ch.0;
        let beat = bar as f32 * 4.0;
        let tones: Vec<i32> = std::iter::once(0).chain(ch.1).map(|x| base + x).collect();
        // Pad and arpeggio.
        if s.pad {
            for &x in &tones[..3] {
                v.push(n(beat, 4.0, x + 12, 0.16, Inst::Pad, true));
            }
        }
        if s.arp {
            let step = if s.bpm > 110.0 { 0.25 } else { 0.5 };
            let mut i = 0;
            let mut at = 0.0;
            while at < 4.0 {
                let x = tones[[0, 1, 2, 3, 2, 1][i % 6]];
                v.push(n(beat + at, step * 0.9, x + 12, 0.22, Inst::Arp, true));
                at += step;
                i += 1;
            }
        }
        // Bass.
        let low = base - 12 - if base - 12 > 45 { 12 } else { 0 };
        match s.bass {
            0 => v.push(n(beat, 4.0, low, 0.8, Inst::Bass, false)),
            1 => {
                v.push(n(beat, 2.0, low, 0.8, Inst::Bass, false));
                v.push(n(beat + 2.0, 2.0, low + ch.1[1], 0.7, Inst::Bass, false));
            }
            _ => {
                for k in 0..8 {
                    let x = if k % 4 == 3 { low + 12 } else { low };
                    v.push(n(beat + k as f32 * 0.5, 0.45, x, 0.7, Inst::Bass, false));
                }
            }
        }
        // Drums (a fill on each phrase's last bar).
        let pat: Vec<u8> = if bar % 4 == 3 && s.drums.contains('s') { "k.s.k.s.s.ssssss".bytes().collect() } else { s.drums.bytes().collect() };
        for (k, &d) in pat.iter().enumerate() {
            let inst = match d {
                b'k' => Inst::Kick,
                b's' => Inst::Snare,
                b'h' => Inst::Hat,
                _ => continue,
            };
            v.push(n(beat + k as f32 * 0.25, 0.25, 0, 0.7, inst, false));
        }
        // Melody.
        if s.density == 0 {
            continue;
        }
        let which = [0, 1, 2, 0][bar % 4] + if bar % 8 >= 4 { 0 } else { 0 };
        let (rh, shape) = &motifs[if bar >= 8 && bar % 4 != 3 { (which + 2) % 4 } else { which }];
        let mut at = 0u32;
        for (j, (&len, &d)) in rh.iter().zip(shape).enumerate() {
            let strong = at % 8 == 0;
            let mut want = last + d * 2;
            if want > s.root + 31 {
                want -= 7;
            }
            if want < s.root + 14 {
                want += 7;
            }
            let p = if strong {
                // A chord tone on the strong beats.
                *tones.iter().flat_map(|&x| [x + 12, x + 24]).collect::<Vec<_>>().iter().min_by_key(|&&x| (x - want).abs()).unwrap_or(&want)
            } else {
                snap(want, s.root, &s.scale)
            };
            let end_phrase = bar % 8 == 7 && j + 1 == rh.len();
            let p = if end_phrase { base + 24 - if base + 24 > s.root + 31 { 12 } else { 0 } } else { p };
            // A rest now and then keeps it breathing.
            if !(j > 0 && r.below(7) == 0) {
                v.push(n(beat + at as f32 / 4.0, len as f32 / 4.0 * 0.92, p, 0.55, s.lead, true));
            }
            last = p;
            at += len;
        }
    }
    (v, s.bpm, bars as f32 * 4.0)
}

/// Beats and tempo of the written score (tests, the demo, and docs).
pub fn score_timing(t: Track) -> (f32, f32) {
    let (_, bpm, beats) = score(t);
    (beats, bpm)
}

fn sting_score(t: Track) -> (Vec<Note>, f32, f32) {
    let n = |at: f32, len: f32, midi: i32, vel: f32, inst: Inst, wet: bool| Note { at, len, midi: midi as f32, vel, inst, wet };
    let mut v = Vec::new();
    match t {
        Track::TimeDoor => {
            // Rising open fifths: a brief gate, not a fanfare.
            let tune = [
                (0.0, 0.25, 60),
                (0.25, 0.25, 67),
                (0.5, 0.25, 72),
                (0.75, 0.5, 79),
                (1.25, 0.25, 67),
                (1.5, 0.25, 74),
                (1.75, 0.25, 79),
                (2.0, 0.5, 86),
                (2.5, 0.25, 72),
                (2.75, 0.25, 79),
                (3.0, 0.25, 84),
                (3.25, 2.5, 91),
            ];
            for (a, l, m) in tune {
                v.push(n(a, l, m, 0.75, Inst::Lead(0.125), true));
                v.push(n(a, l, m - 12, 0.28, Inst::Arp, true));
            }
            for m in [60, 67, 72] {
                v.push(n(3.0, 2.8, m, 0.3, Inst::Pad, true));
            }
            v.push(n(0.0, 0.2, 0, 0.6, Inst::Hat, false));
            v.push(n(3.25, 0.3, 0, 0.5, Inst::Kick, false));
            (v, 100.0, 8.0)
        }
        Track::Victory => {
            // A minor answered by A major; a different contour from a
            // simple rising C-major triad.
            let tune = [(0.0, 0.5, 57), (0.5, 0.5, 64), (1.0, 1.0, 69), (2.0, 0.5, 65), (2.5, 0.5, 64), (3.0, 1.0, 62), (4.0, 0.4, 64), (4.4, 0.4, 69), (4.8, 0.4, 73), (5.2, 0.8, 76), (6.0, 3.5, 81)];
            for (a, l, m) in tune {
                v.push(n(a, l, m, 0.8, Inst::Lead(0.5), true));
                v.push(n(a, l, m - 12, 0.28, Inst::Arp, true));
            }
            for m in [57, 61, 64] {
                v.push(n(6.0, 3.5, m, 0.35, Inst::Pad, true));
            }
            v.push(n(6.0, 3.5, 33, 0.8, Inst::Bass, false));
            for b in [0.0, 1.0, 2.0, 4.0, 6.0] {
                v.push(n(b, 0.25, 0, 0.75, if b == 6.0 { Inst::Kick } else { Inst::Snare }, false));
            }
            (v, 110.0, 10.0)
        }
        Track::Death => {
            // A broken fall, not a straight descending scale, ending on a
            // held low E.
            let tune = [(0.0, 0.5, 72), (0.5, 1.5, 67), (2.0, 0.5, 69), (2.5, 1.0, 64), (3.5, 0.5, 60), (4.0, 1.0, 62), (5.0, 2.0, 55), (7.0, 3.0, 52)];
            for (a, l, m) in tune {
                v.push(n(a, l, m, 0.7, Inst::Lead(0.5), true));
            }
            for m in [52, 55, 59] {
                v.push(n(0.0, 4.0, m, 0.22, Inst::Pad, true));
                v.push(n(4.0, 6.0, m - 7, 0.28, Inst::Pad, true));
            }
            v.push(n(7.0, 3.0, 28, 0.8, Inst::Bass, false));
            v.push(n(7.0, 0.5, 0, 0.85, Inst::Kick, false));
            (v, 80.0, 11.0)
        }
        _ => (v, 120.0, 1.0),
    }
}

/// "The Ages Made Whole": an original, hand-written A-major processional.
/// 16 bars, 4/4, 76 bpm (about 50.5 seconds), four four-bar phrases: the
/// worlds gathered, the years unmade, a quiet remembrance, and the ages
/// made whole. No battle drums. Pulse lead, harp-like plucks, a soft
/// string pad and sustained triangle bass use the ported synth and echo.
/// The final tonic opens back into the first phrase.
fn ending_score() -> (Vec<Note>, f32, f32) {
    let mut notes = Vec::new();
    let mut add = |at, len, midi: i32, vel, inst, wet| {
        notes.push(Note { at, len, midi: midi as f32, vel, inst, wet });
    };
    let melody = [
        [69, 73, 76],
        [76, 78, 81],
        [73, 71, 69],
        [71, 73, 76],
        [74, 76, 81],
        [78, 76, 73],
        [71, 74, 76],
        [78, 76, 73],
        [76, 78, 81],
        [83, 81, 78],
        [76, 73, 71],
        [69, 73, 76],
        [74, 78, 81],
        [78, 76, 73],
        [71, 69, 73],
        [69, 69, 69],
    ];
    let harmony = [
        Chord(0, MAJ),
        Chord(7, MAJ),
        Chord(9, MIN),
        Chord(0, MAJ),
        Chord(5, MAJ),
        Chord(0, MAJ),
        Chord(2, MIN),
        Chord(7, MAJ),
        Chord(9, MIN),
        Chord(5, MAJ),
        Chord(0, MAJ),
        Chord(7, MAJ),
        Chord(5, MAJ),
        Chord(7, MAJ),
        Chord(0, MAJ),
        Chord(0, MAJ),
    ];
    for bar in 0..16 {
        let at = bar as f32 * 4.0;
        let chord = harmony[bar];
        let root = 57 + chord.0;
        let tones = [root, root + chord.1[0], root + chord.1[1]];
        for pitch in tones {
            add(at, 3.9, pitch + 12, 0.15, Inst::Pad, true);
        }
        add(at, 3.8, root - 12, 0.55, Inst::Bass, false);
        for (step, degree) in [0, 1, 2, 1, 0, 2, 1, 2].into_iter().enumerate() {
            add(at + step as f32 * 0.5, 0.43, tones[degree] + 12, 0.22, Inst::Pluck, true);
        }
        if bar == 15 {
            add(at, 3.8, 69, 0.46, Inst::Lead(0.5), true);
        } else {
            for (beat, len, pitch) in [(0.0, 0.9, melody[bar][0]), (1.0, 0.9, melody[bar][1]), (2.0, 1.8, melody[bar][2])] {
                add(at + beat, len, pitch, 0.46, Inst::Lead(0.5), true);
            }
        }
    }
    (notes, 76.0, 64.0)
}

fn midi_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// Render one note into `out` (additive).
fn voice(out: &mut [f32], rate: f32, start: usize, n: &Note, secs: f32, noise: &mut Rng) {
    let f = midi_hz(n.midi);
    let total = ((secs + 0.35) * rate) as usize;
    let mut phase = 0f32;
    let mut phase2 = 0f32;
    let mut lp = 0f32;
    let mut held = 0f32;
    for i in 0..total {
        let Some(o) = out.get_mut(start + i) else { break };
        let t = i as f32 / rate;
        let rel = if t > secs { (1.0 - (t - secs) / 0.08).max(0.0) } else { 1.0 };
        // A 3 ms rise, so no note starts with a click.
        let rise = (t / 0.003).min(1.0);
        let x = match n.inst {
            Inst::Lead(duty) => {
                let vib = if t > 0.18 { 1.0 + 0.004 * (TAU * 5.5 * t).sin() } else { 1.0 };
                phase = (phase + f * vib / rate).fract();
                let env = (t / 0.01).min(1.0) * (0.7 + 0.3 * (-t * 6.0).exp());
                let s = if phase < duty { 1.0 } else { -1.0 };
                s * env * rel * 0.32
            }
            Inst::Pluck => {
                phase = (phase + f / rate).fract();
                let s = if phase < 0.25 { 1.0 } else { -1.0 };
                s * rise * (-t * 7.0).exp() * rel.min(1.0) * 0.36
            }
            Inst::Arp => {
                phase = (phase + f / rate).fract();
                let s = if phase < 0.125 { 1.0 } else { -1.0 };
                s * rise * (-t * 10.0).exp() * rel * 0.3
            }
            Inst::Bass => {
                // From the triangle's zero crossing.
                if i == 0 {
                    phase = 0.25;
                }
                phase = (phase + f / rate).fract();
                let tri = 4.0 * (phase - 0.5).abs() - 1.0;
                ((tri * 8.0).round() / 8.0) * rise * rel * (0.85 + 0.15 * (-t * 4.0).exp()) * 0.5
            }
            Inst::Pad => {
                phase = (phase + f * 1.003 / rate).fract();
                phase2 = (phase2 + f * 0.997 / rate).fract();
                let saw = (phase * 2.0 - 1.0) + (phase2 * 2.0 - 1.0);
                lp += (saw - lp) * 0.06;
                let env = (t / 0.25).min(1.0);
                let rel = if t > secs { (1.0 - (t - secs) / 0.3).max(0.0) } else { 1.0 };
                lp * env * rel * 0.25
            }
            Inst::Kick => {
                if t > 0.25 {
                    break;
                }
                let fk = 120.0 * (-t * 25.0).exp() + 45.0;
                phase = (phase + fk / rate).fract();
                (TAU * phase).sin() * (-t * 18.0).exp() * 0.9
            }
            Inst::Snare => {
                if t > 0.15 {
                    break;
                }
                let nz = (noise.next() >> 16) as f32 / 32768.0 - 1.0;
                phase = (phase + 190.0 / rate).fract();
                (nz * 0.7 + (TAU * phase).sin() * 0.3) * (-t * 22.0).exp() * 0.55
            }
            Inst::Hat => {
                if t > 0.05 {
                    break;
                }
                let nz = (noise.next() >> 16) as f32 / 32768.0 - 1.0;
                let hp = nz - held;
                held = nz;
                hp * (-t * 70.0).exp() * 0.25
            }
        };
        *o += x * n.vel;
    }
}

/// The track as mono 16-bit samples at `rate`. A looping track's end runs
/// seamlessly into its start (the tails of its last notes are folded
/// onto its beginning).
pub fn render(t: Track, rate: u32) -> Vec<i16> {
    let (notes, bpm, beats) = score(t);
    let r = rate as f32;
    let spb = 60.0 / bpm;
    let len = (beats * spb * r) as usize;
    let tail = (2.0 * r) as usize;
    let mut dry = vec![0f32; len + tail];
    let mut wet = vec![0f32; len + tail];
    let mut noise = Rng(0x1234_5678);
    for n in &notes {
        let start = (n.at * spb * r) as usize;
        voice(if n.wet { &mut wet } else { &mut dry }, r, start, n, n.len * spb, &mut noise);
    }
    // The echo: a dotted-eighth delay with feedback, on the wet bus.
    let d = ((0.75 * spb * r) as usize).max(1);
    for i in d..wet.len() {
        wet[i] += wet[i - d] * 0.32;
    }
    let mut mix: Vec<f32> = dry.iter().zip(&wet).map(|(a, b)| a + b).collect();
    // A soft low-pass over everything (the raw pulses are harsh; the
    // consoles' output stages rounded them off).
    let a = 1.0 - (-TAU * 5000.0 / r).exp();
    for _ in 0..2 {
        let mut y = 0f32;
        for x in mix.iter_mut() {
            y += (*x - y) * a;
            *x = y;
        }
    }
    if t.loops() {
        let (body, over) = mix.split_at_mut(len);
        for (i, x) in over.iter().enumerate() {
            body[i % len] += *x;
        }
        mix.truncate(len);
    }
    // Every track at the same loudness (RMS 0.09 of full scale, about
    // 12 dB under the effects at the default 50% volume), its peaks kept
    // under 0.6.
    let peak = mix.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
    let rms = (mix.iter().map(|x| x * x).sum::<f32>() / mix.len().max(1) as f32).sqrt().max(1e-6);
    let g = (0.09 / rms).min(0.6 / peak) * 32767.0;
    if !t.loops() {
        // A sting ends where its echo falls under -50 dBFS, with a short fade.
        let floor = 0.003 * 32767.0 / g;
        while mix.last().is_some_and(|x| x.abs() < floor) {
            mix.pop();
        }
        let fade = ((0.05 * r) as usize).min(mix.len());
        let n = mix.len();
        for (i, x) in mix[n - fade..].iter_mut().enumerate() {
            *x *= 1.0 - i as f32 / fade as f32;
        }
    }
    mix.iter().map(|x| (x * g).round().clamp(-32768.0, 32767.0) as i16).collect()
}

/// Music playback for a mixer: the current track, the one fading out,
/// the volume and the pause, mixed one sample at a time.
#[derive(Default)]
pub struct Player {
    cur: Option<(Track, std::sync::Arc<Vec<i16>>, usize)>,
    old: Option<(std::sync::Arc<Vec<i16>>, usize, bool)>,
    /// Samples into the crossfade, out of `fade_len`.
    fade: usize,
    fade_len: usize,
    /// 0.0 ..= 1.0.
    pub volume: f32,
    pub paused: bool,
}

impl Player {
    pub fn new(rate: u32) -> Self {
        Player { fade_len: rate as usize, volume: 0.5, ..Default::default() }
    }

    /// What is playing (or fading in).
    pub fn current(&self) -> Option<Track> {
        self.cur.as_ref().map(|c| c.0)
    }

    /// Change to `t` with its samples, crossfading from what played.
    pub fn start(&mut self, t: Track, s: std::sync::Arc<Vec<i16>>) {
        if self.current() == Some(t) {
            return;
        }
        self.old = self.cur.take().map(|(t0, s0, p)| (s0, p, t0.loops()));
        self.fade = if self.old.is_some() { 0 } else { self.fade_len };
        // A sting starts at once, over a quick fade of the area track.
        if !t.loops() {
            self.fade = self.fade_len * 3 / 4;
        }
        self.cur = Some((t, s, 0));
    }

    /// Fade out to silence.
    pub fn stop(&mut self) {
        if let Some((t, s, p)) = self.cur.take() {
            self.old = Some((s, p, t.loops()));
            self.fade = 0;
        }
    }

    /// The next sample to add into the mix.
    pub fn sample(&mut self) -> i32 {
        if self.paused {
            return 0;
        }
        let fl = self.fade_len.max(1) as f32;
        let k = (self.fade as f32 / fl).min(1.0);
        let mut acc = 0f32;
        if let Some((t, s, p)) = &mut self.cur {
            if *p >= s.len() && t.loops() {
                *p = 0;
            }
            if let Some(&x) = s.get(*p) {
                acc += f32::from(x) * k;
                *p += 1;
            }
        }
        if let Some((s, p, lp)) = &mut self.old {
            if *p >= s.len() && *lp {
                *p = 0;
            }
            if let Some(&x) = s.get(*p) {
                acc += f32::from(x) * (1.0 - k);
                *p += 1;
            }
        }
        if self.fade < self.fade_len {
            self.fade += 1;
        } else {
            self.old = None;
        }
        (acc * self.volume) as i32
    }

    /// A one-shot has played through (or nothing is current).
    pub fn finished(&self) -> bool {
        match &self.cur {
            Some((t, s, p)) if !t.loops() => *p >= s.len(),
            None => true,
            _ => false,
        }
    }
}

/// Mono 16-bit PCM WAV (the same header the Ultima I engine writes).
pub fn encode_wav(rate: u32, s: &[i16]) -> Vec<u8> {
    let data = (s.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data.to_le_bytes());
    for x in s {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

/// First `loop_secs` of each looping track (the whole sting), with `gap`
/// seconds of silence between them, in [`Track::ALL`] order.
pub fn render_medley(rate: u32, loop_secs: f32, gap: f32) -> Vec<i16> {
    let mut out = Vec::new();
    let g = (gap * rate as f32) as usize;
    for t in Track::ALL {
        let mut s = render(t, rate);
        if t.loops() {
            let keep = ((loop_secs * rate as f32) as usize).min(s.len());
            let fade = ((0.08 * rate as f32) as usize).min(keep);
            let n = keep;
            for (i, x) in s[n - fade..n].iter_mut().enumerate() {
                *x = (i32::from(*x) * (fade - i) as i32 / fade as i32) as i16;
            }
            s.truncate(keep);
        }
        out.extend_from_slice(&s);
        out.extend(std::iter::repeat(0i16).take(g));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(name: &str) -> MapId {
        MapId::parse(name).unwrap()
    }

    #[test]
    fn ending_score_duration_determinism() {
        let rendered = render(Track::Ending, 8000);
        let expect = (64.0 * 60.0 / 76.0 * 8000.0) as usize;
        assert_eq!(rendered.len(), expect);
        assert_eq!(rendered, render(Track::Ending, 8000));
        assert!(Track::Ending.loops());
        assert_ne!(rendered, render(Track::Victory, 8000));
        assert_ne!(rendered, render(Track::Title, 8000));
    }

    #[test]
    fn looping_scores_match_bpm_and_bar_count() {
        for t in Track::ALL {
            if !t.loops() {
                continue;
            }
            let (beats, bpm) = score_timing(t);
            assert!((beats - 64.0).abs() < 1e-6, "{t:?} bars {beats}");
            let s = render(t, 8000);
            let expect = (beats * 60.0 / bpm * 8000.0) as usize;
            assert_eq!(s.len(), expect, "{t:?}");
        }
    }

    #[test]
    fn ending_player_loops_without_restarting_and_leaves_for_title() {
        use std::sync::Arc;
        let mut player = Player::new(10);
        player.volume = 0.5;
        player.start(Track::Ending, Arc::new(vec![2000; 5]));
        for _ in 0..20 {
            assert_eq!(player.sample(), 1000);
        }
        player.start(Track::Ending, Arc::new(vec![7; 5]));
        assert_eq!(player.sample(), 1000, "no refresh of existing loop");
        player.start(Track::Title, Arc::new(vec![-2000; 50]));
        for _ in 0..20 {
            player.sample();
        }
        assert_eq!(player.current(), Some(Track::Title));
        assert_eq!(player.sample(), -1000, "ending no longer leaks after crossfade");
        player.stop();
        for _ in 0..20 {
            player.sample();
        }
        assert_eq!(player.sample(), 0);
    }

    #[test]
    fn every_track_renders_and_loops_or_ends() {
        for t in Track::ALL {
            let s = render(t, 8000);
            let secs = s.len() as f32 / 8000.0;
            if t.loops() {
                assert!((20.0..70.0).contains(&secs), "{t:?} {secs}");
            } else {
                assert!((2.0..12.0).contains(&secs), "{t:?} {secs}");
            }
            let peak = s.iter().map(|x| i32::from(*x).abs()).max().unwrap();
            assert!(peak > 8000 && peak < 20000, "{t:?} level {peak}");
        }
    }

    /// Clipping, gaps of silence inside a loop, a click where a loop
    /// wraps round, and loudness (RMS) kept to a narrow band.
    #[test]
    fn tracks_are_clean_level_and_loop_smoothly() {
        let rate = 22_050;
        for t in Track::ALL {
            let s = render(t, rate);
            let f: Vec<f32> = s.iter().map(|&x| f32::from(x) / 32768.0).collect();
            let clipped = s.iter().filter(|x| x.unsigned_abs() >= 32767).count();
            let rms = (f.iter().map(|x| x * x).sum::<f32>() / f.len() as f32).sqrt();
            let (mut run, mut gap) = (0usize, 0usize);
            for x in &f {
                run = if x.abs() < 0.003 { run + 1 } else { 0 };
                gap = gap.max(run);
            }
            let gap_s = gap as f32 / rate as f32;
            let steps: Vec<f32> = f.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let mut sorted = steps.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let p99 = sorted[sorted.len() * 99 / 100];
            let wrap = (f[0] - f[f.len() - 1]).abs();
            assert_eq!(clipped, 0, "{t:?} clips");
            assert!((0.08..0.11).contains(&rms), "{t:?} loudness {rms}");
            assert!(gap_s < 0.5, "{t:?} goes silent for {gap_s} s");
            if t.loops() {
                assert!(wrap <= p99 * 1.5, "{t:?} clicks at the loop: {wrap} vs {p99}");
            }
        }
    }

    #[test]
    fn rendering_is_repeatable_and_tracks_differ() {
        assert_eq!(render(Track::Town, 4000), render(Track::Town, 4000));
        assert_ne!(render(Track::Town, 4000), render(Track::Castle, 4000));
        let hashes: Vec<(Track, u64)> = Track::ALL
            .iter()
            .copied()
            .map(|t| {
                let s = render(t, 4000);
                let mut h = 0u64;
                for (i, x) in s.iter().enumerate() {
                    h = h.wrapping_mul(16777619) ^ (*x as u16 as u64) ^ (i as u64);
                }
                (t, h)
            })
            .collect();
        for i in 0..hashes.len() {
            for j in 0..i {
                assert_ne!(hashes[i].1, hashes[j].1, "{:?} collided with {:?}", hashes[i].0, hashes[j].0);
            }
        }
    }

    #[test]
    fn player_crossfades_pauses_and_loops() {
        use std::sync::Arc;
        let mut p = Player::new(10);
        p.volume = 1.0;
        assert_eq!(p.sample(), 0, "silent before anything starts");
        p.start(Track::Town, Arc::new(vec![1000; 5]));
        assert_eq!(p.sample(), 1000, "the first track starts at full level");
        for _ in 0..20 {
            assert_eq!(p.sample(), 1000, "and loops");
        }
        p.start(Track::Castle, Arc::new(vec![-1000; 50]));
        let first = p.sample();
        assert!(first > 500, "still mostly the old one: {first}");
        for _ in 0..12 {
            p.sample();
        }
        assert_eq!(p.sample(), -1000, "faded over");
        p.paused = true;
        assert_eq!(p.sample(), 0);
        p.paused = false;
        p.volume = 0.5;
        assert_eq!(p.sample(), -500);
        p.start(Track::Castle, Arc::new(vec![7; 5]));
        assert_eq!(p.sample(), -500, "the same track again carries on");
        p.start(Track::Death, Arc::new(vec![2000; 3]));
        assert!(!p.finished());
        for _ in 0..40 {
            p.sample();
        }
        assert_eq!(p.sample(), 0, "a sting plays once");
        assert!(p.finished());
        assert_eq!(p.current(), Some(Track::Death));
    }

    #[test]
    fn places_have_tracks() {
        assert_eq!(Track::for_play(map("MAPX00"), false, false), Track::Pangea);
        assert_eq!(Track::for_play(map("MAPX10"), false, false), Track::Bc);
        assert_eq!(Track::for_play(map("MAPX20"), false, false), Track::Ad);
        assert_eq!(Track::for_play(map("MAPX30"), false, false), Track::Aftermath);
        assert_eq!(Track::for_play(map("MAPX40"), false, false), Track::Legends);
        assert_eq!(Track::for_play(map("MAPG10"), false, false), Track::Worlds);
        assert_eq!(Track::for_play(map("MAPX22"), false, false), Track::Town);
        assert_eq!(Track::for_play(map("MAPX21"), false, false), Track::Town);
        assert_eq!(Track::for_play(map("MAPX23"), false, false), Track::Castle);
        assert_eq!(Track::for_play(map("MAPX03"), false, false), Track::Lair);
        assert_eq!(Track::for_play(map("MAPX24"), false, false), Track::Dungeon);
        assert_eq!(Track::for_play(map("MAPX25"), false, false), Track::Dungeon);
        assert_eq!(Track::for_play(map("MAPX20"), false, true), Track::Dungeon);
        assert_eq!(Track::for_play(map("MAPX20"), true, false), Track::Space);
        assert!(Track::TimeDoor.loops() == false && Track::Victory.loops() == false && Track::Death.loops() == false);
        assert!(Track::Title.loops() && Track::Ending.loops());
    }

    #[test]
    fn encode_wav_header_is_valid() {
        let s = [0i16, 1, -1];
        let w = encode_wav(44100, &s);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(w.len(), 44 + 6);
    }
}
