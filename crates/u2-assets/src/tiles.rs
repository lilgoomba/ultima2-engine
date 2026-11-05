//! Tile graphics decoders (`EGATILES`, `CGATILES`).
//!
//! Formats per docs/SPEC.md §3. Neither file has a header and neither is
//! compressed. Tile size and count are fixed by the Upgrade's extracted
//! files (and originally by the executable), so we carry them in
//! [`TileFileSpec`].

use crate::error::{AssetError, Result};

/// Pixel encoding of a tile file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileEncoding {
    /// EGA packed 4-bit: two pixels per byte, high nibble first. Pixel
    /// values are 0..=15. This is the layout of the Upgrade's `EGATILES`
    /// (not the row-planar packing used by Ultima I).
    EgaPacked,
    /// CGA linear: 4 pixels per byte, bits 7-6 are the leftmost pixel.
    CgaLinear,
}

impl TileEncoding {
    /// Bytes required to store one `w`x`h` tile.
    pub fn bytes_per_tile(self, w: usize, h: usize) -> Result<usize> {
        let (align, bytes_per_row) = match self {
            TileEncoding::EgaPacked => (2, w / 2),
            TileEncoding::CgaLinear => (4, w / 4),
        };
        if w == 0 || h == 0 || w % align != 0 {
            return Err(AssetError::Invalid(format!("tile width {w} not a positive multiple of {align} for {self:?}")));
        }
        Ok(bytes_per_row * h)
    }
}

/// Static description of one documented tile file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileFileSpec {
    pub file_name: &'static str,
    pub encoding: TileEncoding,
    pub width: usize,
    pub height: usize,
    /// Number of tiles stored in the file (including the extra 65th tile
    /// present in the Upgrade's extracted files).
    pub count: usize,
}

impl TileFileSpec {
    pub fn expected_size(&self) -> usize {
        self.encoding.bytes_per_tile(self.width, self.height).expect("static spec is valid") * self.count
    }
}

/// Overworld / town tiles, EGA: 65 x 16x16 packed 4-bit.
pub const EGA_TILES: TileFileSpec = TileFileSpec { file_name: "EGATILES", encoding: TileEncoding::EgaPacked, width: 16, height: 16, count: 65 };
/// Overworld / town tiles, CGA: 65 x 16x16 linear 2-bit.
pub const CGA_TILES: TileFileSpec = TileFileSpec { file_name: "CGATILES", encoding: TileEncoding::CgaLinear, width: 16, height: 16, count: 65 };

/// All documented tile files.
pub const ALL_TILE_FILES: [TileFileSpec; 2] = [EGA_TILES, CGA_TILES];

/// A decoded set of equally sized tiles. Each tile is `width * height`
/// palette indices (0..=15 for EGA, 0..=3 for CGA), row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileSet {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Vec<u8>>,
}

impl TileSet {
    /// Decode a headerless tile file. The data length must be an exact
    /// multiple of the per-tile size.
    pub fn decode(data: &[u8], encoding: TileEncoding, width: usize, height: usize) -> Result<Self> {
        let bpt = encoding.bytes_per_tile(width, height)?;
        if data.is_empty() || data.len() % bpt != 0 {
            return Err(AssetError::BadSize { what: format!("{encoding:?} {width}x{height} tile data"), expected: format!("a non-zero multiple of {bpt}"), got: data.len() });
        }
        let tiles = data.chunks_exact(bpt).map(|chunk| decode_tile(chunk, encoding, width, height)).collect();
        Ok(TileSet { width, height, tiles })
    }

    /// Decode a file according to a documented spec, enforcing its exact size.
    pub fn decode_spec(data: &[u8], spec: &TileFileSpec) -> Result<Self> {
        if data.len() != spec.expected_size() {
            return Err(AssetError::BadSize { what: spec.file_name.to_string(), expected: spec.expected_size().to_string(), got: data.len() });
        }
        Self::decode(data, spec.encoding, spec.width, spec.height)
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Pixel value at (x, y) of tile `idx`.
    pub fn pixel(&self, idx: usize, x: usize, y: usize) -> u8 {
        self.tiles[idx][y * self.width + x]
    }
}

fn decode_tile(chunk: &[u8], enc: TileEncoding, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    match enc {
        TileEncoding::EgaPacked => {
            for (i, px) in out.iter_mut().enumerate() {
                let b = chunk[i / 2];
                *px = if i % 2 == 0 { b >> 4 } else { b & 0x0F };
            }
        }
        TileEncoding::CgaLinear => {
            for (i, px) in out.iter_mut().enumerate() {
                let b = chunk[i / 4];
                *px = (b >> (6 - 2 * (i % 4))) & 0x03;
            }
        }
    }
    out
}

/// Encode one tile (row-major palette indices) into the given encoding.
/// Used to build synthetic test fixtures and the `--demo` tile set; it is
/// the exact inverse of the decoder.
pub fn encode_tile(pixels: &[u8], enc: TileEncoding, w: usize, h: usize) -> Result<Vec<u8>> {
    let bpt = enc.bytes_per_tile(w, h)?;
    if pixels.len() != w * h {
        return Err(AssetError::Invalid(format!("expected {} pixels, got {}", w * h, pixels.len())));
    }
    let mut out = vec![0u8; bpt];
    match enc {
        TileEncoding::EgaPacked => {
            for (i, &v) in pixels.iter().enumerate() {
                out[i / 2] |= if i % 2 == 0 { (v & 0xF) << 4 } else { v & 0xF };
            }
        }
        TileEncoding::CgaLinear => {
            for (i, &v) in pixels.iter().enumerate() {
                out[i / 4] |= (v & 3) << (6 - 2 * (i % 4));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_file_sizes_match_spec() {
        assert_eq!(EGA_TILES.expected_size(), 8320);
        assert_eq!(CGA_TILES.expected_size(), 4160);
        assert_eq!(EGA_TILES.count, 65);
        assert_eq!(CGA_TILES.count, 65);
    }

    #[test]
    fn ega_packed_round_trip() {
        let mut pix = vec![0u8; 16 * 16];
        pix[0] = 0xA;
        pix[1] = 0x5;
        pix[16] = 0xF;
        let enc = encode_tile(&pix, TileEncoding::EgaPacked, 16, 16).unwrap();
        assert_eq!(enc.len(), 128);
        assert_eq!(enc[0], 0xA5);
        let set = TileSet::decode(&enc, TileEncoding::EgaPacked, 16, 16).unwrap();
        assert_eq!(set.pixel(0, 0, 0), 0xA);
        assert_eq!(set.pixel(0, 1, 0), 0x5);
        assert_eq!(set.pixel(0, 0, 1), 0xF);
    }

    #[test]
    fn cga_linear_round_trip() {
        let mut pix = vec![0u8; 16 * 16];
        pix[0] = 2;
        pix[1] = 1;
        pix[2] = 3;
        pix[3] = 0;
        let enc = encode_tile(&pix, TileEncoding::CgaLinear, 16, 16).unwrap();
        assert_eq!(enc[0], 0b10_01_11_00);
        let set = TileSet::decode(&enc, TileEncoding::CgaLinear, 16, 16).unwrap();
        assert_eq!(&set.tiles[0][..4], &[2, 1, 3, 0]);
    }

    #[test]
    fn decode_spec_rejects_wrong_size() {
        assert!(TileSet::decode_spec(&[0u8; 128], &EGA_TILES).is_err());
        let data = vec![0u8; EGA_TILES.expected_size()];
        let set = TileSet::decode_spec(&data, &EGA_TILES).unwrap();
        assert_eq!(set.len(), 65);
    }
}
