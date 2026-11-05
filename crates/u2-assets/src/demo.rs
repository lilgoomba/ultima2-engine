//! Procedurally generated placeholder assets for `--demo` mode.
//!
//! These are *original* placeholder graphics and a synthetic map, generated
//! at runtime from code. They are deliberately not copies of Origin's art.
//! The demo tiles are encoded into the documented EGA packed format and
//! the map into the documented 64x64 `tile_id * 4` format, so `--demo`
//! exercises the same parsers used for real game files.

use crate::map::MAP_CORE_SIZE;
use crate::tiles::{encode_tile, TileEncoding, EGA_TILES};

const T: usize = 16;

fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

struct Canvas(Vec<u8>);

impl Canvas {
    fn new(c: u8) -> Self {
        Canvas(vec![c; T * T])
    }
    fn set(&mut self, x: i32, y: i32, c: u8) {
        if (0..T as i32).contains(&x) && (0..T as i32).contains(&y) {
            self.0[y as usize * T + x as usize] = c;
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, c);
            }
        }
    }
    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: u8) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r + r / 2 {
                    self.set(cx + x, cy + y, c);
                }
            }
        }
    }
    fn speckle(&mut self, seed: u32, one_in: u32, c: u8) {
        for y in 0..T as u32 {
            for x in 0..T as u32 {
                if hash(x, y, seed) % one_in == 0 {
                    self.set(x as i32, y as i32, c);
                }
            }
        }
    }
}

fn grass() -> Canvas {
    let mut c = Canvas::new(2);
    c.speckle(11, 7, 10);
    c
}

fn tile(index: usize) -> Vec<u8> {
    let c = match index {
        0 => {
            // Water: blue field with wave dashes.
            let mut c = Canvas::new(1);
            for y in (1..T as i32).step_by(4) {
                let off = (y * 5) % 8;
                for x in 0..4 {
                    c.set(off + x, y, 9);
                    c.set((off + x + 9) % T as i32, y + 2, 11);
                }
            }
            c
        }
        1 => {
            // Swamp: dark green with purple flecks.
            let mut c = Canvas::new(2);
            c.speckle(3, 5, 5);
            c.speckle(9, 9, 8);
            c
        }
        2 => grass(),
        3 => {
            let mut c = grass();
            for (cx, cy) in [(4, 5), (11, 4), (8, 11)] {
                c.rect(cx, cy + 2, cx, cy + 4, 6);
                c.disc(cx, cy, 3, 10);
                c.set(cx - 1, cy - 1, 2);
                c.set(cx + 1, cy + 1, 2);
            }
            c
        }
        4 => {
            let mut c = grass();
            for y in 2..15 {
                let half = (y - 2) / 2 + 1;
                for x in 8 - half..=7 + half {
                    let col = if y < 6 {
                        15
                    } else if x < 8 {
                        7
                    } else {
                        8
                    };
                    c.set(x, y, col);
                }
            }
            c
        }
        6 => {
            let mut c = grass();
            c.rect(3, 6, 12, 13, 6);
            c.rect(4, 7, 11, 12, 4);
            c.rect(7, 10, 8, 13, 6);
            c.set(6, 8, 14);
            c.set(9, 8, 14);
            c
        }
        7 => {
            let mut c = grass();
            c.rect(6, 2, 9, 13, 8);
            c.rect(5, 4, 10, 5, 7);
            c
        }
        8 => {
            let mut c = grass();
            c.rect(3, 7, 12, 13, 7);
            c.rect(4, 5, 7, 13, 7);
            c.rect(9, 5, 11, 13, 8);
            c.rect(7, 10, 8, 13, 6);
            c.set(5, 7, 14);
            c.set(10, 7, 14);
            c
        }
        9 => {
            let mut c = Canvas::new(0);
            c.rect(2, 2, 13, 13, 8);
            c.rect(4, 4, 11, 11, 0);
            c.rect(7, 11, 8, 13, 0);
            c
        }
        10 => {
            let mut c = grass();
            c.rect(7, 3, 8, 12, 6);
            c.rect(5, 3, 10, 6, 4);
            c
        }
        28 => {
            let mut c = Canvas::new(6);
            c.speckle(2, 11, 7);
            c
        }
        30 => {
            let mut c = Canvas::new(8);
            c.rect(0, 0, 15, 0, 7);
            c.rect(0, 15, 15, 15, 7);
            c
        }
        48 => {
            let mut c = grass();
            c.disc(8, 8, 6, 5);
            c.disc(8, 8, 4, 13);
            c.disc(8, 8, 2, 15);
            c
        }
        n if (32..=57).contains(&n) => {
            // Letter-like blob so the alphabet slots are distinct.
            let mut c = Canvas::new(0);
            c.rect(3, 2, 12, 13, 15);
            c.rect(5, 4, 10, 11, 0);
            let h = (n as u32).wrapping_mul(17);
            c.speckle(h, 4, 14);
            c
        }
        _ => {
            let mut c = Canvas::new(0);
            let col = (index as u8 % 14) + 1;
            c.disc(8, 8, 5, col);
            c.speckle(index as u32 + 3, 6, 15);
            c
        }
    };
    c.0
}

/// 65 EGA tiles (16x16 packed 4-bit) matching [`EGA_TILES`].
pub fn demo_egatiles() -> Vec<u8> {
    let mut out = Vec::with_capacity(EGA_TILES.expected_size());
    for i in 0..EGA_TILES.count {
        out.extend(encode_tile(&tile(i), TileEncoding::EgaPacked, T, T).expect("demo tile encodes"));
    }
    out
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn value_at(ix: i32, iy: i32, seed: u32) -> f32 {
    (hash(ix as u32, iy as u32, seed) as f32) / (u32::MAX as f32)
}

/// Bilinear value noise at cell coordinates scaled by the caller.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let a = lerp(value_at(x0, y0, seed), value_at(x0 + 1, y0, seed), fx);
    let b = lerp(value_at(x0, y0 + 1, seed), value_at(x0 + 1, y0 + 1, seed), fx);
    lerp(a, b, fy)
}

fn elevation(x: usize, y: usize, seed: u32) -> f32 {
    let nx = x as f32 / 8.0;
    let ny = y as f32 / 8.0;
    let n = noise(nx, ny, seed) * 0.55 + noise(nx * 2.0, ny * 2.0, seed ^ 1) * 0.30 + noise(nx * 4.0, ny * 4.0, seed ^ 2) * 0.15;
    let dx = (x as f32 - 32.0) / 26.0;
    let dy = (y as f32 - 32.0) / 26.0;
    let island = (1.0 - (dx * dx + dy * dy)).max(0.0);
    n * 0.5 + island * 0.7
}

fn cell_for(x: usize, y: usize, seed: u32) -> u8 {
    let e = elevation(x, y, seed);
    let id = if e < 0.72 {
        0 // water
    } else if e < 0.82 {
        2 // grass
    } else if e < 0.95 {
        if hash(x as u32, y as u32, seed ^ 9) % 4 == 0 {
            3
        } else {
            2
        }
    } else if e < 1.12 {
        3
    } else {
        4 // mountain
    };
    if e > 0.82 {
        let h = hash(x as u32, y as u32, seed ^ 99);
        if h % 280 == 0 {
            return 6 * 4; // town
        }
        if h % 280 == 1 {
            return 8 * 4; // castle
        }
        if h % 280 == 2 {
            return 9 * 4; // dungeon
        }
        if h % 280 == 3 {
            return 48 * 4; // time door
        }
    }
    id * 4
}

/// A 4096-byte synthetic 64x64 world. `seed` changes the land layout.
pub fn demo_map(seed: u32) -> Vec<u8> {
    let mut data = vec![0u8; MAP_CORE_SIZE];
    for y in 0..64 {
        for x in 0..64 {
            data[y * 64 + x] = cell_for(x, y, seed);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::WorldMap;
    use crate::tiles::TileSet;

    #[test]
    fn demo_files_parse_with_the_real_decoders() {
        let tiles = TileSet::decode_spec(&demo_egatiles(), &EGA_TILES).unwrap();
        assert_eq!(tiles.len(), 65);
        assert_eq!(tiles.width, 16);
        let map = WorldMap::parse(&demo_map(1)).unwrap();
        assert_eq!((map.width, map.height), (64, 64));
        // The rim is ocean for seed 1 (high ridge penalty).
        assert_eq!(map.tile_at(0, 0), 0);
        assert_eq!(demo_map(1), demo_map(1));
        assert_ne!(demo_map(1), demo_map(2));
    }
}
