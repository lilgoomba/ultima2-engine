//! Player save (`PLAYER`, and `PLAYER.U2/PLAYER`). See docs/SPEC.md §8.
//!
//! The logical record is 256 bytes. On disk it may be followed by a
//! 128-byte DOS trailer (`PLAYER` in the game folder is often 384 bytes;
//! the in-progress copy under `PLAYER.U2/` is 256). Offset 0 is an ASCIIZ
//! name of at most 16 bytes. The rest of the layout is not yet established
//! and is preserved verbatim in [`PlayerRecord::raw`].

use crate::error::Result;
use crate::split_core_trailer;

pub const SAVE_CORE_SIZE: usize = 256;
pub const NAME_LEN: usize = 16;

/// Documented field offsets.
pub mod off {
    pub const NAME: usize = 0x00; // ASCIIZ, 16 bytes
}

/// A 256-byte player record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRecord {
    pub raw: Vec<u8>,
}

impl PlayerRecord {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (core, _) = split_core_trailer(data, SAVE_CORE_SIZE)?;
        Ok(PlayerRecord { raw: core.to_vec() })
    }

    /// The ASCIIZ name at offset 0 (lossy if the bytes are not UTF-8;
    /// the original uses ASCII).
    pub fn name(&self) -> &str {
        let end = self.raw.iter().take(NAME_LEN).position(|&b| b == 0).unwrap_or(NAME_LEN.min(self.raw.len()));
        std::str::from_utf8(&self.raw[..end]).unwrap_or("")
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.raw.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_asciiz_name() {
        let mut data = vec![0u8; SAVE_CORE_SIZE];
        data[..4].copy_from_slice(b"Test");
        let p = PlayerRecord::parse(&data).unwrap();
        assert_eq!(p.name(), "Test");
        assert_eq!(p.to_bytes(), data);
    }

    #[test]
    fn empty_name_and_trailer() {
        let data = vec![0u8; SAVE_CORE_SIZE];
        assert_eq!(PlayerRecord::parse(&data).unwrap().name(), "");
        let mut tail = data.clone();
        tail.push(0x1A);
        tail.extend_from_slice(&[0u8; 127]);
        assert_eq!(PlayerRecord::parse(&tail).unwrap().raw.len(), 256);
        assert!(PlayerRecord::parse(&[0u8; 10]).is_err());
    }
}
