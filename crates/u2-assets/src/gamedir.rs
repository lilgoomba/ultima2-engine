//! Locating data files in a user-supplied game directory.
//!
//! DOS file names are case-insensitive; GOG installs may use any case, so we
//! match names case-insensitively. We also look in a few common
//! sub-directories used by GOG/DOSBox packaging.

use crate::error::{AssetError, Result};
use crate::exe::Exe;
use crate::map::{AnyMap, MapId};
use crate::monsters::{GlobalMonsters, MapMonsters};
use crate::pictures::{decode_cga_screen, decode_ega_screen, IndexedImage};
use crate::save::PlayerRecord;
use crate::talk::TalkFile;
use crate::tiles::{TileFileSpec, TileSet, CGA_TILES, EGA_TILES};
use std::path::{Path, PathBuf};

/// Graphics modes the DOS release / Upgrade ships data for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoMode {
    Ega,
    Cga,
}

impl VideoMode {
    pub fn world_tiles(self) -> TileFileSpec {
        match self {
            VideoMode::Ega => EGA_TILES,
            VideoMode::Cga => CGA_TILES,
        }
    }

    pub const ALL: [VideoMode; 2] = [VideoMode::Ega, VideoMode::Cga];

    pub fn parse(s: &str) -> Option<VideoMode> {
        match s.to_ascii_lowercase().as_str() {
            "ega" => Some(VideoMode::Ega),
            "cga" => Some(VideoMode::Cga),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            VideoMode::Ega => "ega",
            VideoMode::Cga => "cga",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoMode::Ega => "EGA",
            VideoMode::Cga => "CGA",
        }
    }
}

const SUBDIRS: [&str; 4] = ["", "ULTIMA2", "ultima2", "U2"];

pub struct GameDir {
    root: PathBuf,
}

impl GameDir {
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(AssetError::NotFound(format!("{} (not a directory)", root.display())));
        }
        Ok(GameDir { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Find `name` case-insensitively in the root or a known sub-directory.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
                    return Some(e.path());
                }
            }
        }
        None
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let p = self.find(name).ok_or_else(|| AssetError::NotFound(name.to_string()))?;
        Ok(std::fs::read(p)?)
    }

    /// Best available tile set, preferring EGA then CGA.
    pub fn detect_video_mode(&self) -> Option<VideoMode> {
        [VideoMode::Ega, VideoMode::Cga].into_iter().find(|m| self.find(m.world_tiles().file_name).is_some())
    }

    /// Like [`find`], but prefers a file of the same name inside `PLAYER.U2/`
    /// (the Upgrade's in-progress save folder) when one exists.
    pub fn find_play(&self, name: &str) -> Option<PathBuf> {
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case("PLAYER.U2") && e.path().is_dir() {
                    let Ok(inner) = std::fs::read_dir(e.path()) else { continue };
                    for f in inner.flatten() {
                        if f.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
                            return Some(f.path());
                        }
                    }
                }
            }
        }
        self.find(name)
    }

    pub fn read_play(&self, name: &str) -> Result<Vec<u8>> {
        let p = self.find_play(name).ok_or_else(|| AssetError::NotFound(name.to_string()))?;
        Ok(std::fs::read(p)?)
    }

    /// ASCII theme name in the last three bytes of `U2.CFG` (e.g. "ALT").
    /// Absent or non-alphanumeric bytes mean no theme is selected.
    pub fn theme_name(&self) -> Option<String> {
        let bytes = self.find("U2.CFG").and_then(|p| std::fs::read(p).ok())?;
        if bytes.len() < 11 {
            return None;
        }
        let raw = &bytes[8..11];
        if !raw.iter().all(u8::is_ascii_alphanumeric) {
            return None;
        }
        Some(raw.iter().map(|b| *b as char).collect())
    }

    /// A file inside `EGATHEME.{name}/` (or the CGA counterpart) when `U2.CFG`
    /// names a theme whose folder is present. The original applies this at
    /// runtime without copying over the game-folder files (verified by a
    /// pixel-diff of DOSBox-X against `EGATHEME.ALT` with the owned CFG).
    fn find_theme_file(&self, mode: VideoMode, file: &str) -> Option<PathBuf> {
        let theme = self.theme_name()?;
        let folder = match mode {
            VideoMode::Ega => format!("EGATHEME.{theme}"),
            VideoMode::Cga => format!("CGATHEME.{theme}"),
        };
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case(&folder) && e.path().is_dir() {
                    let Ok(inner) = std::fs::read_dir(e.path()) else { continue };
                    for f in inner.flatten() {
                        if f.file_name().to_string_lossy().eq_ignore_ascii_case(file) {
                            return Some(f.path());
                        }
                    }
                }
            }
        }
        None
    }

    fn find_theme_tiles(&self, mode: VideoMode) -> Option<PathBuf> {
        self.find_theme_file(mode, mode.world_tiles().file_name)
    }

    /// `ega.drv` with the theme's `EGACOLOR` overlaid on the 32-byte colour
    /// table at offset 0xF1 (monster, text, stars, helm view, ship) when that
    /// file is present. The owned ALT theme has no EGACOLOR, so the driver
    /// table is used unchanged.
    pub fn display_driver(&self) -> Result<Vec<u8>> {
        let mut drv = self.read("ega.drv")?;
        if let Some(path) = self.find_theme_file(VideoMode::Ega, "EGACOLOR") {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(colors) = <[u8; 32]>::try_from(bytes.as_slice()) {
                    const OFF: usize = 0xF1;
                    if drv.len() >= OFF + 32 {
                        drv[OFF..OFF + 32].copy_from_slice(&colors);
                    }
                }
            }
        }
        Ok(drv)
    }

    pub fn load_tiles(&self, mode: VideoMode) -> Result<TileSet> {
        let spec = mode.world_tiles();
        let path = self.find_theme_tiles(mode).or_else(|| self.find(spec.file_name));
        let path = path.ok_or_else(|| AssetError::NotFound(spec.file_name.to_string()))?;
        TileSet::decode_spec(&std::fs::read(path)?, &spec)
    }

    pub fn load_map(&self, id: MapId) -> Result<AnyMap> {
        AnyMap::parse(&self.read(&id.file_name())?, Some(id))
    }

    /// Load a map, preferring the in-progress copy under `PLAYER.U2/` so
    /// spawned creatures (written into the map) are visible.
    pub fn load_play_map(&self, id: MapId) -> Result<AnyMap> {
        AnyMap::parse(&self.read_play(&id.file_name())?, Some(id))
    }

    /// Owned Upgrade's optional attribute-selection flag, SPEC §18.
    pub fn hotel_selection(&self) -> Result<bool> {
        let bytes = self.find("U2.CFG").map(std::fs::read).transpose()?;
        crate::services::hotel_selection_config(bytes.as_deref())
    }

    /// Upgrade loader pacing option (U2.CFG byte 2), SPEC §22.
    pub fn cadence(&self) -> Result<crate::cadence::Cadence> {
        let bytes = self.find("U2.CFG").map(std::fs::read).transpose()?;
        crate::cadence::Cadence::from_cfg(bytes.as_deref())
    }

    pub fn load_exe(&self) -> Result<Exe> {
        Exe::new(self.read(REQUIRED_EXE)?)
    }

    pub fn load_map_named(&self, name: &str) -> Result<AnyMap> {
        let id = MapId::parse(name);
        let file = id.map(|i| i.file_name()).unwrap_or_else(|| name.to_string());
        AnyMap::parse(&self.read(&file)?, id)
    }

    /// Every `MAPXnn` / `MAPGnn` file in the folder, sorted by group then number.
    pub fn list_maps(&self) -> Vec<MapId> {
        let mut out = Vec::new();
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if let Some(id) = MapId::parse(&e.file_name().to_string_lossy()) {
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
            }
        }
        out.sort_by_key(|i| (matches!(i.group, crate::map::MapGroup::G), i.number));
        out
    }

    pub fn load_talk(&self, id: MapId) -> Result<TalkFile> {
        TalkFile::parse(&self.read(&id.tlk_name())?)
    }

    pub fn load_map_monsters(&self, id: MapId) -> Result<MapMonsters> {
        MapMonsters::parse(&self.read(&id.mon_name())?)
    }

    pub fn load_play_monsters(&self, id: MapId) -> Result<MapMonsters> {
        MapMonsters::parse(&self.read_play(&id.mon_name())?)
    }

    pub fn load_play_talk(&self, id: MapId) -> Result<TalkFile> {
        // Talk files are not snapshotted under PLAYER.U2/.
        TalkFile::parse(&self.read(&id.tlk_name())?)
    }

    /// Directory used by the Upgrade for in-progress saves (`PLAYER.U2/`).
    pub fn player_u2_dir(&self) -> PathBuf {
        if let Some(existing) = self.find_player_u2_dir() {
            return existing;
        }
        self.find(REQUIRED_EXE).and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.root.clone()).join("PLAYER.U2")
    }

    fn find_player_u2_dir(&self) -> Option<PathBuf> {
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case("PLAYER.U2") && e.path().is_dir() {
                    return Some(e.path());
                }
            }
        }
        None
    }

    /// Write `PLAYER` and outdoor map/monster snapshots into `PLAYER.U2/`.
    /// Settlement interiors are not written (the original only saves outdoors).
    /// Master files outside `PLAYER.U2/` are never touched.
    pub fn write_player_u2(&self, player: &PlayerRecord, maps: &[(MapId, &crate::map::WorldMap)], mons: &[(MapId, &MapMonsters)]) -> Result<PathBuf> {
        self.write_player_to(&self.player_u2_dir(), player, maps, mons)
    }

    /// Write a PLAYER.U2-shaped snapshot into `dir` (a slot folder or the
    /// official live save). Master files outside `dir` are never touched.
    pub fn write_player_to(&self, dir: &Path, player: &PlayerRecord, maps: &[(MapId, &crate::map::WorldMap)], mons: &[(MapId, &MapMonsters)]) -> Result<PathBuf> {
        player.validate_for_play()?;
        let saved_id = player.map_id().ok_or_else(|| AssetError::Invalid("PLAYER map location is invalid".into()))?;
        if saved_id.ones() != 0 {
            return Err(AssetError::Invalid("Only outdoors!".into()));
        }
        // Reject inconsistent snapshots before touching any destination file.
        if player.raw.len() != 256 || maps.iter().any(|(id, m)| id.ones() == 0 && (m.cells.len() != 4096 || m.id != Some(*id))) || mons.iter().any(|(id, m)| id.ones() == 0 && m.raw.len() != 256) {
            return Err(AssetError::Invalid("save snapshot size or map identity is inconsistent".into()));
        }
        std::fs::create_dir_all(dir)?;
        // Each file is staged, flushed, then renamed. PLAYER is published last.
        // This is per-file atomic replacement, not an all-files transaction.
        for (id, map) in maps {
            if id.ones() == 0 {
                replace_save_file(dir, &id.file_name(), &map.to_bytes())?;
            }
        }
        for (id, mon) in mons {
            if id.ones() == 0 {
                replace_save_file(dir, &id.mon_name(), &mon.raw)?;
            }
        }
        replace_save_file(dir, "PLAYER", &player.to_bytes())?;
        Ok(dir.to_path_buf())
    }

    /// The two PLAYER reads of the original start-up (SPEC §23): the record
    /// the play/create paths read (`PLAYER.U2/PLAYER`, else the root file)
    /// and the root `PLAYER` template read when replacing a character.
    pub fn player_records(&self) -> Result<(Vec<u8>, Vec<u8>)> {
        let template = self.read("PLAYER")?;
        let saved = match self.find_player_u2() {
            Some(p) => std::fs::read(p)?,
            None => template.clone(),
        };
        Ok((saved, template))
    }

    /// Accepting a generated character: write `PLAYER.U2/PLAYER`, delete the
    /// saved copies of the fourteen outdoor worlds (X0–X4, G1–G9) and replace
    /// them with copies of the master map/monster cores, as the original does.
    pub fn write_new_character(&self, record: &[u8]) -> Result<PathBuf> {
        if record.len() < 256 {
            return Err(AssetError::Invalid("PLAYER record must be 256 bytes".into()));
        }
        let dir = self.player_u2_dir();
        std::fs::create_dir_all(&dir)?;
        replace_save_file(&dir, "PLAYER", &record[..256])?;
        let worlds: Vec<MapId> = (0..5).map(|t| MapId { group: crate::map::MapGroup::X, number: t * 10 }).chain((1..10).map(|t| MapId { group: crate::map::MapGroup::G, number: t * 10 })).collect();
        for id in &worlds {
            for name in [id.file_name(), id.mon_name()] {
                if let Some(e) = std::fs::read_dir(&dir)?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(&name)) {
                    std::fs::remove_file(e.path())?;
                }
            }
        }
        for id in &worlds {
            for (name, len) in [(id.file_name(), 4096), (id.mon_name(), 256)] {
                let mut bytes = self.read(&name)?;
                bytes.resize(len, 0);
                replace_save_file(&dir, &name, &bytes)?;
            }
        }
        crate::facing::remove_from(&dir);
        Ok(dir)
    }

    pub fn load_global_monsters(&self) -> Result<GlobalMonsters> {
        GlobalMonsters::parse(&self.read("MONSTERS")?)
    }

    pub fn load_player(&self) -> Result<PlayerRecord> {
        // Prefer the in-progress copy under PLAYER.U2/ when present.
        if let Some(p) = self.find_player_u2() {
            return PlayerRecord::parse(&std::fs::read(p)?);
        }
        PlayerRecord::parse(&self.read("PLAYER")?)
    }

    fn find_player_u2(&self) -> Option<PathBuf> {
        for sub in SUBDIRS {
            let dir = self.root.join(sub);
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case("PLAYER.U2") && e.path().is_dir() {
                    let Ok(inner) = std::fs::read_dir(e.path()) else { continue };
                    for f in inner.flatten() {
                        if f.file_name().to_string_lossy().eq_ignore_ascii_case("PLAYER") {
                            return Some(f.path());
                        }
                    }
                }
            }
        }
        None
    }

    pub fn load_cga_picture(&self, name: &str) -> Result<IndexedImage> {
        decode_cga_screen(&self.read(name)?)
    }

    pub fn load_ega_picture(&self, name: &str) -> Result<IndexedImage> {
        decode_ega_screen(&self.read(name)?)
    }

    /// A full-screen picture, preferring `STEM.EGA` when that file exists and
    /// falling back to the CGA `STEM` file. The original loader is driver
    /// function 0x2D with picture index in AL (SPEC §10).
    pub fn load_screen_picture(&self, stem: &str) -> Result<(IndexedImage, VideoMode)> {
        self.load_screen_picture_in(stem, VideoMode::Ega)
    }

    /// As [`load_screen_picture`], but the chosen video mode is tried first
    /// (CGA uses the CGA `STEM` file even when a `STEM.EGA` is present).
    pub fn load_screen_picture_in(&self, stem: &str, mode: VideoMode) -> Result<(IndexedImage, VideoMode)> {
        let ega = format!("{stem}.EGA");
        let try_ega = || self.find_theme_file(VideoMode::Ega, &ega).or_else(|| self.find(&ega)).and_then(|path| decode_ega_screen(&std::fs::read(path).ok()?).ok().map(|img| (img, VideoMode::Ega)));
        let try_cga = || self.find_theme_file(VideoMode::Cga, stem).or_else(|| self.find(stem)).and_then(|path| decode_cga_screen(&std::fs::read(path).ok()?).ok().map(|img| (img, VideoMode::Cga)));
        match mode {
            VideoMode::Ega => try_ega().or_else(try_cga),
            VideoMode::Cga => try_cga().or_else(try_ega),
        }
        .ok_or(AssetError::NotFound(ega))
    }

    /// Whether this folder has the tile file for `mode`.
    pub fn has_video(&self, mode: VideoMode) -> bool {
        self.find(mode.world_tiles().file_name).is_some()
    }

    /// An optional user 8×8 font dump. `U2_FONT` (a 1,024- or 2,048-byte
    /// BIOS-style file) wins if set; otherwise `FONT8X8` / `FONT.8X8` /
    /// `U2.FNT` in the game folder. `None` if none is present (the engine
    /// then uses the public-domain fallback). A file of the wrong size
    /// fails closed. The IBM ROM glyphs are not packaged with the engine.
    pub fn load_user_font(&self) -> Result<Option<crate::font8x8::Font>> {
        if let Ok(path) = std::env::var("U2_FONT") {
            if !path.is_empty() {
                let data = std::fs::read(&path)?;
                return Ok(Some(crate::font8x8::from_bios_dump(&data)?));
            }
        }
        for name in crate::font8x8::USER_FONT_NAMES {
            if self.find(name).is_some() {
                return Ok(Some(crate::font8x8::from_bios_dump(&self.read(name)?)?));
            }
        }
        Ok(None)
    }
}

/// Preserve an existing DOS filename's case. Never leave a truncated save
/// when writing or flushing fails. Temporary files stay in the same directory
/// so the final rename does not cross filesystems.
fn replace_save_file(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let target = std::fs::read_dir(dir)?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name)).map(|e| e.path()).unwrap_or_else(|| dir.join(name));
    let temp = dir.join(format!(".{name}.{}-{}.tmp", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.map_err(AssetError::Io)
}

/// Files the engine cannot start without.
pub const REQUIRED_EXE: &str = "ULTIMAII.EXE";

impl GameDir {
    /// The required files this folder lacks (empty: maps can be viewed).
    pub fn missing(&self) -> Vec<String> {
        let mut m = Vec::new();
        if self.find(REQUIRED_EXE).is_none() {
            m.push(REQUIRED_EXE.to_string());
        }
        if self.detect_video_mode().is_none() {
            m.push("EGATILES or CGATILES".into());
        }
        if self.list_maps().is_empty() {
            m.push("a map file (MAPX00, MAPG50, ...)".into());
        }
        m
    }
}

/// The first of `candidates` holding every required file. Otherwise an error
/// naming each place tried and what it lacks.
pub fn locate(candidates: &[PathBuf]) -> std::result::Result<PathBuf, String> {
    let mut tried = Vec::new();
    for c in candidates {
        let why = match GameDir::new(c) {
            Err(_) => "no such folder".to_string(),
            Ok(g) => {
                let m = g.missing();
                if m.is_empty() {
                    return Ok(c.clone());
                }
                format!("missing {}", m.join(", "))
            }
        };
        let line = format!("  {} ({why})", c.display());
        if !tried.contains(&line) {
            tried.push(line);
        }
    }
    Err(format!(
        "The Ultima II game files were not found.\n\nLooked in:\n{}\n\nNeeded: {}, EGATILES or CGATILES, and at least one map file \
         (MAPX00, MAPX20, MAPG50, ...). The other files of the game (MONxnn, TLKxnn, PIC*, PLAYER, MONSTERS) are used when present.\n\n\
         Copy the files of your own copy of Ultima II into one of the folders above, put this program next to them \
         (or next to their ULTIMA2 folder), or start it with --game-dir <folder>.",
        tried.join("\n"),
        REQUIRED_EXE
    ))
}

/// The folder the engine keeps its own data in: `$XDG_DATA_HOME/ultima2-engine`,
/// else `$HOME/.local/share/ultima2-engine` (`%APPDATA%\ultima2-engine` on
/// Windows when neither is set).
pub fn data_dir_from(xdg: Option<PathBuf>, home: Option<PathBuf>, appdata: Option<PathBuf>) -> Option<PathBuf> {
    let xdg = xdg.filter(|p| p.is_absolute());
    let base = xdg.or_else(|| home.map(|h| h.join(".local/share"))).or(appdata)?;
    Some(base.join("ultima2-engine"))
}

/// [`data_dir_from`] for this process's environment.
pub fn data_dir() -> Option<PathBuf> {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    data_dir_from(var("XDG_DATA_HOME"), var("HOME"), var("APPDATA"))
}

/// Candidate folders to search for the game files, in order.
pub fn game_dir_candidates(cli: Option<PathBuf>, exe_dir: Option<PathBuf>) -> Vec<PathBuf> {
    let mut c = Vec::new();
    if let Some(p) = cli {
        c.push(p);
    }
    if let Some(p) = std::env::var_os("U2_GAME_DIR").filter(|v| !v.is_empty()) {
        c.push(PathBuf::from(p));
    }
    if let Some(p) = exe_dir {
        c.push(p.clone());
        c.push(p);
    }
    if let Ok(cwd) = std::env::current_dir() {
        c.push(cwd);
    }
    if let Some(d) = data_dir() {
        c.push(d.join("game"));
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_reports_each_place_and_what_it_lacks() {
        let root = std::env::temp_dir().join(format!("u2-locate-{}", std::process::id()));
        let empty = root.join("empty");
        let full = root.join("full");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(full.join("ULTIMA2")).unwrap();
        let inner = full.join("ULTIMA2");
        std::fs::write(inner.join("ULTIMAII.EXE"), b"x").unwrap();
        std::fs::write(inner.join("egatiles"), vec![0u8; EGA_TILES.expected_size()]).unwrap();
        std::fs::write(inner.join("MAPX00"), vec![0u8; 4096]).unwrap();
        let gone = root.join("gone");
        let e = locate(&[gone.clone(), empty.clone()]).unwrap_err();
        assert!(e.contains(&format!("{} (no such folder)", gone.display())), "{e}");
        assert!(e.contains("missing ULTIMAII.EXE"), "{e}");
        assert_eq!(locate(&[empty.clone(), full.clone()]).unwrap(), full);
        std::fs::remove_file(inner.join("ULTIMAII.EXE")).unwrap();
        assert!(locate(std::slice::from_ref(&full)).unwrap_err().contains("missing ULTIMAII.EXE"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn write_player_u2_round_trips_in_a_temp_folder() {
        use crate::map::{MapGroup, MapId, WorldMap, MAP_CORE_SIZE};
        use crate::monsters::MapMonsters;
        use crate::save::PlayerRecord;
        let root = std::env::temp_dir().join(format!("u2-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // required files so GameDir::new is enough (write does not check missing())
        std::fs::write(root.join("ULTIMAII.EXE"), b"x").unwrap();
        let g = GameDir::new(&root).unwrap();
        let mut p = PlayerRecord::empty();
        p.set_name("Saver");
        p.set_hits(100);
        p.set_food(50);
        p.set_pos(3, 4);
        p.set_spell(0, 7);
        p.set_map_id(MapId { group: MapGroup::X, number: 20 }).unwrap();
        let mut cells = vec![8u8; MAP_CORE_SIZE];
        cells[4 * 64 + 3] = 12;
        let map = WorldMap::parse_named(&cells, Some(MapId { group: MapGroup::X, number: 20 })).unwrap();
        let mon = MapMonsters::empty();
        let dir = g.write_player_u2(&p, &[(MapId { group: MapGroup::X, number: 20 }, &map)], &[(MapId { group: MapGroup::X, number: 20 }, &mon)]).unwrap();
        assert!(dir.ends_with("PLAYER.U2"));
        let loaded = g.load_player().unwrap();
        assert_eq!(loaded.name(), "Saver");
        assert_eq!((loaded.x(), loaded.y()), (3, 4));
        assert_eq!(loaded.spell(0), 7);
        let map_bytes = std::fs::read(dir.join("MAPX20")).unwrap();
        assert_eq!(map_bytes.len(), MAP_CORE_SIZE);
        assert_eq!(map_bytes[4 * 64 + 3], 12);
        assert_eq!(std::fs::read(dir.join("MONX20")).unwrap().len(), 256);
        // town snapshots must be refused
        let town = MapId { group: MapGroup::X, number: 22 };
        g.write_player_u2(&p, &[(town, &map)], &[]).unwrap();
        assert!(!dir.join("MAPX22").exists());
        // A slot snapshot must not touch the official PLAYER.U2 folder.
        let official = std::fs::read(dir.join("PLAYER")).unwrap();
        let slot = root.join("PLAYER.U2-quick");
        p.set_pos(9, 9);
        g.write_player_to(&slot, &p, &[(MapId { group: MapGroup::X, number: 20 }, &map)], &[(MapId { group: MapGroup::X, number: 20 }, &mon)]).unwrap();
        assert_eq!(std::fs::read(dir.join("PLAYER")).unwrap(), official, "official save stayed put");
        let q = crate::save::PlayerRecord::parse(&std::fs::read(slot.join("PLAYER")).unwrap()).unwrap();
        assert_eq!((q.x(), q.y()), (9, 9));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn data_dir_prefers_xdg() {
        let root = std::env::temp_dir(); // absolute on Windows as well as Unix
        let xdg = root.join("xdg");
        let home = root.join("home");
        assert_eq!(data_dir_from(Some(xdg.clone()), Some(home.clone()), None).unwrap(), xdg.join("ultima2-engine"));
        assert_eq!(data_dir_from(None, Some(home.clone()), None).unwrap(), home.join(".local/share/ultima2-engine"));
        assert_eq!(data_dir_from(Some("relative".into()), Some(home.clone()), None).unwrap(), home.join(".local/share/ultima2-engine"));
    }
    #[test]
    fn saves_beside_nested_install_and_preserves_lowercase_names() {
        use crate::map::MapId;
        let root = std::env::temp_dir().join(format!("u2-case-save-{}", std::process::id()));
        let install = root.join("ULTIMA2");
        let save_dir = install.join("player.u2");
        std::fs::create_dir_all(&save_dir).unwrap();
        std::fs::write(install.join("ultimaii.exe"), b"master").unwrap();
        std::fs::write(save_dir.join("player"), [0; 256]).unwrap();
        let g = GameDir::new(&root).unwrap();
        let mut p = PlayerRecord::empty();
        p.set_name("Case");
        p.set_gold(1234);
        p.set_map_id(MapId::parse("MAPX30").unwrap()).unwrap();
        assert_eq!(g.write_player_u2(&p, &[], &[]).unwrap(), save_dir);
        assert_eq!(g.load_player().unwrap(), p);
        assert_eq!(std::fs::read_dir(&save_dir).unwrap().count(), 1); // no duplicate PLAYER, no temporary files
        assert_eq!(std::fs::read(install.join("ultimaii.exe")).unwrap(), b"master");
        assert!(!root.join("PLAYER.U2").exists());
        let before = std::fs::read(save_dir.join("player")).unwrap();
        p.set_map_id(MapId::parse("MAPX32").unwrap()).unwrap();
        assert!(g.write_player_u2(&p, &[], &[]).is_err());
        assert_eq!(std::fs::read(save_dir.join("player")).unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn load_tiles_prefers_the_cfg_theme_folder_over_installed_tiles() {
        let root = std::env::temp_dir().join(format!("u2-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("EGATHEME.ALT")).unwrap();
        let installed = vec![0u8; EGA_TILES.expected_size()];
        let mut themed = vec![0u8; EGA_TILES.expected_size()];
        themed[0] = 0x12;
        std::fs::write(root.join("EGATILES"), &installed).unwrap();
        std::fs::write(root.join("EGATHEME.ALT").join("EGATILES"), &themed).unwrap();
        std::fs::write(root.join("U2.CFG"), [0, 0, 1, 2, 0, 1, 0, 0, b'A', b'L', b'T']).unwrap();
        let g = GameDir::new(&root).unwrap();
        let set = g.load_tiles(VideoMode::Ega).unwrap();
        assert_eq!(g.theme_name().as_deref(), Some("ALT"));
        assert_eq!(set.pixel(0, 0, 0), 0x1);
        assert_eq!(set.pixel(0, 1, 0), 0x2);
        std::fs::remove_dir_all(root.join("EGATHEME.ALT")).unwrap();
        let set = g.load_tiles(VideoMode::Ega).unwrap();
        assert_eq!(set.pixel(0, 0, 0), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn theme_folder_supplies_egacolor_and_pictures_when_present() {
        let root = std::env::temp_dir().join(format!("u2-theme-extras-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("EGATHEME.C64")).unwrap();
        let mut drv = vec![0u8; 0xF1 + 32];
        drv[0xF1..0xF1 + 32].fill(0x01);
        std::fs::write(root.join("ega.drv"), &drv).unwrap();
        let colors = [0x0Au8; 32];
        std::fs::write(root.join("EGATHEME.C64").join("EGACOLOR"), colors).unwrap();
        // A 64,000-byte EGA picture is one palette index per pixel, all 7s in the theme.
        let themed = vec![7u8; 64_000];
        let installed = vec![3u8; 64_000];
        std::fs::write(root.join("PICSPA.EGA"), &installed).unwrap();
        std::fs::write(root.join("EGATHEME.C64").join("PICSPA.EGA"), &themed).unwrap();
        std::fs::write(root.join("U2.CFG"), [0, 0, 1, 2, 0, 1, 0, 0, b'C', b'6', b'4']).unwrap();
        let g = GameDir::new(&root).unwrap();
        let overlay = g.display_driver().unwrap();
        assert_eq!(&overlay[0xF1..0xF1 + 32], colors.as_slice());
        let (img, mode) = g.load_screen_picture("PICSPA").unwrap();
        assert_eq!(mode, VideoMode::Ega);
        assert_eq!(img.pixels[0], 7);
        // Without a theme folder, the installed picture and driver table are used.
        std::fs::remove_dir_all(root.join("EGATHEME.C64")).unwrap();
        let overlay = g.display_driver().unwrap();
        assert_eq!(&overlay[0xF1..0xF1 + 32], &[0x01u8; 32]);
        let (img, _) = g.load_screen_picture("PICSPA").unwrap();
        assert_eq!(img.pixels[0], 3);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_replacement_cleans_staging_file() {
        let root = std::env::temp_dir().join(format!("u2-failed-save-{}", std::process::id()));
        std::fs::create_dir_all(root.join("PLAYER")).unwrap(); // a directory cannot be replaced with a file
        assert!(replace_save_file(&root, "PLAYER", b"new").is_err());
        assert!(root.join("PLAYER").is_dir());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
