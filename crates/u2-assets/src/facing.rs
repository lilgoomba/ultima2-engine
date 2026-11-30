//! Vehicle facing (docs/ENHANCEMENTS.md): craft face the last east or west
//! move. This is an engine option, never stored in the 256-byte PLAYER
//! record; a sidecar text file in the save folder keeps it.

use std::collections::BTreeSet;
use std::path::Path;

use crate::map::MapId;

/// The file written beside `PLAYER` in a `PLAYER.U2` (or slot) folder.
pub const FILE_NAME: &str = "facing";

/// Tile ids of craft the player can board (horse, ship, plane, rocket).
pub const CRAFT_TILES: [u8; 4] = [17, 18, 19, 20];

/// Whether a vehicle picture should be mirrored for a craft facing `left`.
///
/// Enhanced art: the horse and frigate (both frames) are drawn facing
/// right; the plane facing left; the rocket is upright and never turns.
/// The original EGA/CGA horse faces left (the opposite of the enhanced
/// picture); the original plane is a top-down view and the original ship
/// is nearly symmetric, so those follow the same left/right rule as the
/// horse (mirror when facing the other way than the stock picture).
pub fn vehicle_flip(tile: u8, left: bool, enhanced: bool) -> bool {
    match tile {
        17 => {
            if enhanced {
                left
            } else {
                !left
            }
        }
        18 => left,
        19 => {
            if enhanced {
                !left
            } else {
                left
            }
        }
        20 => false,
        _ => false,
    }
}

/// Ridden and parked facing, kept with the save folder rather than PLAYER.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facing {
    /// The vehicle the player is riding faces left (west). False is right,
    /// including a new game, a save with no sidecar, and the player on foot.
    pub face_left: bool,
    /// Map cells where a parked craft faces left, keyed by map and cell.
    pub parked_left: BTreeSet<(MapId, u8, u8)>,
}

impl Facing {
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        if self.face_left {
            s.push_str("facing left\n");
        }
        for (id, x, y) in &self.parked_left {
            s += &format!("parked_left {id} {x} {y}\n");
        }
        s
    }

    pub fn from_text(text: &str) -> Self {
        let mut f = Facing::default();
        for line in text.lines() {
            let mut w = line.split_whitespace();
            match w.next() {
                Some("facing") => f.face_left = w.next() == Some("left"),
                Some("parked_left") => {
                    if let (Some(id), Some(x), Some(y)) = (w.next().and_then(MapId::parse), w.next().and_then(|s| s.parse().ok()), w.next().and_then(|s| s.parse().ok())) {
                        f.parked_left.insert((id, x, y));
                    }
                }
                _ => {}
            }
        }
        f
    }

    pub fn has_facing(&self) -> bool {
        self.face_left || !self.parked_left.is_empty()
    }
}

/// Write the sidecar into a PLAYER.U2-shaped folder. An all-right state
/// removes the file so an older folder stays identical.
pub fn write_to(dir: &Path, facing: &Facing) -> Result<(), String> {
    let path = dir.join(FILE_NAME);
    if !facing.has_facing() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&path, facing.to_text()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Load the sidecar if it is there. A missing or unreadable file faces right.
pub fn load_from(dir: &Path) -> Facing {
    let path = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().find(|e| e.file_name().eq_ignore_ascii_case(FILE_NAME)).map(|e| e.path()),
        Err(_) => None,
    };
    match path.and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(t) => Facing::from_text(&t),
        None => Facing::default(),
    }
}

/// Drop the sidecar when a new character replaces the live save.
pub fn remove_from(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_name().eq_ignore_ascii_case(FILE_NAME) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapGroup;

    #[test]
    fn vehicle_flip_follows_each_picture_orientation() {
        // Enhanced horse and frigate face right; the plane faces left; the rocket never turns.
        assert!(vehicle_flip(17, true, true) && !vehicle_flip(17, false, true));
        assert!(vehicle_flip(18, true, true) && !vehicle_flip(18, false, true));
        assert!(!vehicle_flip(19, true, true) && vehicle_flip(19, false, true));
        assert!(!vehicle_flip(20, true, true) && !vehicle_flip(20, false, true));
        // Original horse faces left, so it is mirrored when facing right.
        assert!(!vehicle_flip(17, true, false) && vehicle_flip(17, false, false));
        assert!(vehicle_flip(18, true, false) && !vehicle_flip(18, false, false));
        assert!(vehicle_flip(19, true, false) && !vehicle_flip(19, false, false));
        assert!(!vehicle_flip(20, true, false) && !vehicle_flip(20, false, false));
        for t in [0u8, 2, 11, 16, 60] {
            assert!(!vehicle_flip(t, true, true) && !vehicle_flip(t, false, false), "{t}");
        }
    }

    #[test]
    fn sidecar_round_trips_and_an_older_folder_faces_right() {
        let id = MapId { group: MapGroup::X, number: 20 };
        let other = MapId { group: MapGroup::G, number: 10 };
        let mut f = Facing { face_left: true, ..Facing::default() };
        f.parked_left.insert((id, 12, 34));
        f.parked_left.insert((other, 0, 3));
        let t = f.to_text();
        assert!(t.contains("facing left\nparked_left MAPX20 12 34\nparked_left MAPG10 0 3\n"), "{t}");
        assert_eq!(Facing::from_text(&t), f);
        assert!(!Facing::from_text("").face_left && Facing::from_text("").parked_left.is_empty(), "an older sidecar faces right");
        let dir = std::env::temp_dir().join(format!("u2-facing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_to(&dir, &f).unwrap();
        assert_eq!(load_from(&dir), f);
        write_to(&dir, &Facing::default()).unwrap();
        assert!(!dir.join(FILE_NAME).exists(), "all-right drops the file");
        assert_eq!(load_from(&dir), Facing::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
