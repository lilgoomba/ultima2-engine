//! The ending after Minax falls (0x74A0), independently implemented from
//! docs/SPEC.md §27. Three stages: 64 destruction frames, the Earth map of
//! 2112 (MAPX30) loaded by the caller, then an endless flyover.
use crate::battle::CombatRng;
use crate::map::WorldMap;

/// Printed at the start (0x74A9); CR is 0x8D in the original.
pub const DEAD: &str = "\r\r     Minax is dead!!\rAll her works shall die!\r";
/// Printed before the map load (0x751A).
pub const FORCE: &str = "\rYou feel a strange force!";
/// Printed after the map load (0x7552, 0x75B1).
pub const SAVED: &str = "\r\rYou have saved the universe,\rand completed Ultima ][! Seek\rnow to conquer wicked Exodus,\rFound in Ultima ]I[-D ]II[-P!";
/// The cell each destruction write stores (0x74FA).
pub const RUIN: u8 = 0x74;
/// The actor tile during the flyover (DS 0x13; the rocket).
pub const ACTOR: u8 = 0x28;
/// Destruction frames (0x74DA) and writes per frame (0x74E2).
pub const ROUNDS: u8 = 0x40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// `done` of [`ROUNDS`] destruction frames shown on the current map.
    Destroy { done: u8 },
    /// The caller must load MAPX30 into the map cells, then call [`Ending::loaded`].
    NeedEarth,
    /// The endless flyover over a wrapping map, the actor at (x, y).
    Flyover { x: u8, y: u8 },
}

#[derive(Debug, Clone)]
pub struct Ending {
    pub stage: Stage,
    /// Everything printed so far, CR-separated.
    pub text: String,
}

impl Ending {
    pub fn start() -> Self {
        Ending { stage: Stage::Destroy { done: 0 }, text: DEAD.into() }
    }
    /// One frame. Destruction writes 64 ruins at (rnd & 63, rnd & 63); after
    /// the last it prints the force line and asks for the map.
    pub fn frame(&mut self, map: &mut WorldMap, rng: &mut CombatRng) {
        match self.stage {
            Stage::Destroy { done } => {
                for _ in 0..0x40 {
                    let x = rng.byte() & 63;
                    let y = rng.byte() & 63;
                    map.set_cell(x as usize, y as usize, RUIN);
                }
                let done = done + 1;
                if done == ROUNDS {
                    self.text.push_str(FORCE);
                    self.stage = Stage::NeedEarth;
                } else {
                    self.stage = Stage::Destroy { done };
                }
            }
            Stage::NeedEarth => {}
            Stage::Flyover { x, y } => {
                let y2 = (y + 1) & 63;
                let x2 = if y2 & 3 == 0 { (x + 1) & 63 } else { x };
                self.stage = Stage::Flyover { x: x2, y: y2 };
            }
        }
    }
    /// After the caller replaced the map cells with MAPX30: print the final
    /// lines and start the flyover at (0, 0); the first frame shows (0, 1).
    pub fn loaded(&mut self) {
        if self.stage == Stage::NeedEarth {
            self.text.push_str(SAVED);
            self.stage = Stage::Flyover { x: 0, y: 0 };
        }
    }
    /// The last `n` printed lines, for a message area.
    pub fn last_lines(&self, n: usize) -> Vec<&str> {
        let lines: Vec<&str> = self.text.split('\r').collect();
        lines[lines.len().saturating_sub(n)..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stages_and_flyover_path() {
        let mut map = WorldMap::parse_named(&[8u8; 4096], None).unwrap();
        let mut rng = CombatRng::seeded(5);
        let mut e = Ending::start();
        for _ in 0..ROUNDS {
            e.frame(&mut map, &mut rng);
        }
        assert_eq!(e.stage, Stage::NeedEarth);
        assert!(map.cells.contains(&RUIN));
        e.loaded();
        let mut path = vec![];
        for _ in 0..8 {
            e.frame(&mut map, &mut rng);
            let Stage::Flyover { x, y } = e.stage else { panic!() };
            path.push((x, y));
        }
        assert_eq!(path, [(0, 1), (0, 2), (0, 3), (1, 4), (1, 5), (1, 6), (1, 7), (2, 8)]);
        assert!(e.text.ends_with("]II[-P!"));
    }
}
