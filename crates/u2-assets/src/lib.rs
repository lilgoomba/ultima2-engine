//! Asset loaders for Ultima II (the MS-DOS port of *Ultima II: The Revenge
//! of the Enchantress*).
//!
//! Everything here is written fresh from the plain-language specification in
//! `docs/SPEC.md`, which is built from public documentation and observation of
//! a legally owned original copy. No original code or game data is embedded;
//! tests use synthetic data built from the spec.

pub mod choice;
pub mod demo;
pub mod equipment;
pub mod error;
pub mod exe;
pub mod gamedir;
pub mod map;
pub mod monsters;
pub mod overworld;
pub mod palette;
pub mod pictures;
pub mod render;
pub mod rules;
pub mod save;
pub mod services;
pub mod shops;
pub mod talk;
pub mod tiles;

pub use error::{AssetError, Result};

/// Split a DOS file that is either exactly `core` bytes or `core` plus a
/// 128-byte trailing block (typically starting with `0x1A`, the DOS EOF mark).
///
/// Many Ultima II data files on the CD-ROM / Upgrade copy use this layout:
/// a fixed-size payload followed by an optional 128-byte tail that is not
/// part of the logical record (see docs/SPEC.md).
pub fn split_core_trailer(data: &[u8], core: usize) -> Result<(&[u8], Option<&[u8]>)> {
    if data.len() == core {
        Ok((data, None))
    } else if data.len() == core + TRAILER_LEN {
        Ok((&data[..core], Some(&data[core..])))
    } else {
        Err(AssetError::BadSize { what: format!("{core}-byte record"), expected: format!("{core} or {}", core + TRAILER_LEN), got: data.len() })
    }
}

/// Length of the optional DOS EOF tail appended to many U2 data files.
pub const TRAILER_LEN: usize = 128;

/// Earth time doors; implemented from the independently verified specification.
pub mod time_doors;
pub mod transport;

/// Verified overhead combat; distinct from preserved local drafts.
pub mod battle;

pub mod flight;
pub mod generation;
pub mod intro;
pub mod items;

pub mod cadence;
pub mod crawl;
pub mod doors;
pub mod dscene;
pub mod ending;
pub mod font8x8;
pub mod rocket;
pub mod sfx;
pub mod speaker;
pub mod text;

/// Engine options (not original behaviour; every default is the original):
/// the settings, their config file and the F1 menu (docs/ENHANCEMENTS.md).
pub mod aids;
pub mod bindings;
pub mod config;
pub mod enhanced;
pub mod facing;
pub mod msglog;
pub mod music;
pub mod options;
pub mod portable;
pub mod qol;
pub mod readable;
pub mod slots;
