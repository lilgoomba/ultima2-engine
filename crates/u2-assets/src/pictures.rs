//! Full-screen pictures (`PICCAS`, `PICDNG`, `PICDRA`, `PICMIN`, `PICOUT`,
//! `PICSPA`, `PICTWN`, and the Upgrade's `*.EGA` counterparts). See
//! docs/SPEC.md §9.

use crate::error::{AssetError, Result};
use crate::split_core_trailer;

pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 200;
pub const CGA_SCREEN_SIZE: usize = 16_384;
pub const EGA_SCREEN_SIZE: usize = SCREEN_W * SCREEN_H; // 64,000
pub const PIC_INDEX_SIZE: usize = 200;

/// A decoded indexed-colour image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

fn check(what: &str, data: &[u8], want: usize) -> Result<()> {
    if data.len() != want {
        return Err(AssetError::BadSize { what: what.into(), expected: want.to_string(), got: data.len() });
    }
    Ok(())
}

/// A CGA video-memory dump (16,384 bytes, optionally plus a 128-byte trailer).
/// Bank 0 (offset 0) holds even scanlines, bank 1 (offset 8192) odd
/// scanlines; 80 bytes per line, 2 bits per pixel, leftmost pixel in
/// bits 7-6. Each bank is 8,000 bytes followed by 192 bytes of padding.
pub fn decode_cga_screen(data: &[u8]) -> Result<IndexedImage> {
    let (core, _) = if data.len() == CGA_SCREEN_SIZE || data.len() == CGA_SCREEN_SIZE + crate::TRAILER_LEN {
        split_core_trailer(data, CGA_SCREEN_SIZE)?
    } else {
        return Err(AssetError::BadSize { what: "CGA picture".into(), expected: format!("{CGA_SCREEN_SIZE} or {}", CGA_SCREEN_SIZE + crate::TRAILER_LEN), got: data.len() });
    };
    let mut pixels = vec![0u8; SCREEN_W * SCREEN_H];
    for y in 0..SCREEN_H {
        let base = (y & 1) * 8192 + (y >> 1) * 80;
        for xb in 0..80 {
            let b = core[base + xb];
            for k in 0..4 {
                pixels[y * SCREEN_W + xb * 4 + k] = (b >> (6 - 2 * k)) & 3;
            }
        }
    }
    Ok(IndexedImage { width: SCREEN_W, height: SCREEN_H, pixels })
}

/// An Upgrade EGA picture: 320x200, one byte per pixel, values 0..=15.
pub fn decode_ega_screen(data: &[u8]) -> Result<IndexedImage> {
    check("EGA picture", data, EGA_SCREEN_SIZE)?;
    Ok(IndexedImage { width: SCREEN_W, height: SCREEN_H, pixels: data.to_vec() })
}

/// A `PIC*.IDX` companion file. The 200-byte layout is not yet established
/// (UNKNOWN); the raw bytes are kept for a later pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureIndex {
    pub raw: Vec<u8>,
}

impl PictureIndex {
    pub fn parse(data: &[u8]) -> Result<Self> {
        check("PIC index", data, PIC_INDEX_SIZE)?;
        Ok(PictureIndex { raw: data.to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cga_even_bank_first() {
        let mut d = vec![0u8; CGA_SCREEN_SIZE];
        d[0] = 0b11_10_01_00; // first even line, four pixels
        d[8192] = 0b00_01_10_11; // first odd line
        let img = decode_cga_screen(&d).unwrap();
        assert_eq!(&img.pixels[0..4], &[3, 2, 1, 0]);
        assert_eq!(&img.pixels[320..324], &[0, 1, 2, 3]);
        let mut tail = d.clone();
        tail.extend(vec![0x1A; 128]);
        assert_eq!(decode_cga_screen(&tail).unwrap().pixels[0], 3);
        assert!(decode_cga_screen(&[0u8; 10]).is_err());
    }

    #[test]
    fn ega_linear_is_one_byte_per_pixel() {
        let mut d = vec![0u8; EGA_SCREEN_SIZE];
        d[0] = 0x0C;
        d[320] = 0x05;
        let img = decode_ega_screen(&d).unwrap();
        assert_eq!(img.pixels[0], 0x0C);
        assert_eq!(img.pixels[320], 0x05);
        assert!(decode_ega_screen(&d[1..]).is_err());
    }

    #[test]
    fn index_is_two_hundred_bytes() {
        assert!(PictureIndex::parse(&[0u8; 199]).is_err());
        assert_eq!(PictureIndex::parse(&[0u8; 200]).unwrap().raw.len(), 200);
    }
}
