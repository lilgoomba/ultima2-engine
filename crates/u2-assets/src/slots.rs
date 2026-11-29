//! Extra save slots beside `PLAYER.U2` (docs/ENHANCEMENTS.md). Slot 1 is the
//! original in-progress folder Q writes; slots 2–5 and the quick slot are
//! sibling folders. Nothing here is written into the PLAYER record.

use crate::gamedir::GameDir;
use crate::save::PlayerRecord;
use std::path::{Path, PathBuf};

/// A numbered slot (1 is the official `PLAYER.U2` folder), the F5 quick
/// slot, or the opt-in auto-save slot written on time-door / space landings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Number(u8),
    Quick,
    Auto,
}

impl Slot {
    pub const NUMBERS: [Slot; 5] = [Slot::Number(1), Slot::Number(2), Slot::Number(3), Slot::Number(4), Slot::Number(5)];

    pub fn label(self) -> String {
        match self {
            Slot::Number(n) => format!("Slot {n}"),
            Slot::Quick => "Quick".into(),
            Slot::Auto => "Auto".into(),
        }
    }
}

/// Directory for `slot` next to the game's `PLAYER.U2` folder.
pub fn slot_dir(g: &GameDir, slot: Slot) -> PathBuf {
    let official = g.player_u2_dir();
    match slot {
        Slot::Number(1) | Slot::Number(0) => official,
        Slot::Number(n) => official.with_file_name(format!("PLAYER.U2-slot{n}")),
        Slot::Quick => official.with_file_name("PLAYER.U2-quick"),
        Slot::Auto => official.with_file_name("PLAYER.U2-auto"),
    }
}

/// Whether `dir` looks like a written slot (has a PLAYER file).
pub fn occupied(dir: &Path) -> bool {
    dir.join("PLAYER").is_file() || dir.join("player").is_file()
}

/// A one-line summary for the slot screen (name if the record parses).
pub fn summary(dir: &Path) -> String {
    let p = if dir.join("PLAYER").is_file() { dir.join("PLAYER") } else { dir.join("player") };
    match std::fs::read(&p).ok().and_then(|b| PlayerRecord::parse(&b).ok()) {
        Some(rec) => {
            let name = rec.name().trim();
            if name.is_empty() {
                "saved".into()
            } else {
                name.to_string()
            }
        }
        None if occupied(dir) => "saved".into(),
        None => "empty".into(),
    }
}

/// Recursively copy a slot folder. The destination is replaced.
pub fn copy_slot(src: &Path, dst: &Path) -> Result<(), String> {
    if !occupied(src) {
        return Err("that slot is empty".into());
    }
    if dst.exists() {
        std::fs::remove_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    }
    copy_dir(src, dst)
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    for ent in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let ent = ent.map_err(|e| e.to_string())?;
        let to = dst.join(ent.file_name());
        let ty = ent.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            copy_dir(&ent.path(), &to)?;
        } else {
            std::fs::copy(ent.path(), &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
    }
    Ok(())
}

/// Delete a non-official slot folder. Slot 1 (the live `PLAYER.U2`) is left
/// alone so a typo cannot wipe the official in-progress save this way.
pub fn delete_slot(g: &GameDir, slot: Slot) -> Result<(), String> {
    match slot {
        Slot::Number(1) => Err("slot 1 is the live save; use Q in game, or copy over it from another slot".into()),
        other => {
            let d = slot_dir(g, other);
            if d.exists() {
                std::fs::remove_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn slot_paths_sit_beside_player_u2() {
        let root = std::env::temp_dir().join(format!("u2-slots-path-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        // A stub GameDir root is enough for player_u2_dir (it joins PLAYER.U2).
        let g = GameDir::new(&root).unwrap();
        let official = g.player_u2_dir();
        assert_eq!(official, root.join("PLAYER.U2"));
        assert_eq!(slot_dir(&g, Slot::Number(1)), official);
        assert_eq!(slot_dir(&g, Slot::Number(3)), root.join("PLAYER.U2-slot3"));
        assert_eq!(slot_dir(&g, Slot::Quick), root.join("PLAYER.U2-quick"));
        assert_eq!(slot_dir(&g, Slot::Auto), root.join("PLAYER.U2-auto"));
        assert_eq!(summary(&official), "empty");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_and_summary_round_trip() {
        let root = std::env::temp_dir().join(format!("u2-slots-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let src = root.join("PLAYER.U2");
        fs::create_dir_all(&src).unwrap();
        let mut rec = vec![0u8; 256];
        rec[..6].copy_from_slice(b"Avatar");
        rec[0x0C] = b'M';
        fs::write(src.join("PLAYER"), &rec).unwrap();
        fs::write(src.join("MAPX00"), vec![1u8; 16]).unwrap();
        let dst = root.join("PLAYER.U2-quick");
        copy_slot(&src, &dst).unwrap();
        assert_eq!(summary(&dst), "Avatar");
        assert_eq!(fs::read(dst.join("MAPX00")).unwrap(), vec![1u8; 16]);
        // Replacing an existing destination wipes the old files.
        fs::write(dst.join("STALE"), b"x").unwrap();
        copy_slot(&src, &dst).unwrap();
        assert!(!dst.join("STALE").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
