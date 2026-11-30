//! The player's engine options, kept between runs in a small TOML file
//! (`~/.config/ultima2-engine/config.toml`, or under `$XDG_CONFIG_HOME`).
//! The in-game options menu (F1) and the turbo key (F4) write it. Nothing in
//! it is part of the game: PLAYER and the Q save are never touched.
//!
//! As in the Ultima I engine, only its own keys are read, as plain
//! `key = value` lines, and each is written only when it differs from the
//! faithful default. Anything else (comments, unknown keys, tables) is kept
//! as it was and written back unchanged, so a newer or hand-edited file
//! never stops the game from starting; an unusable line is reported and
//! skipped.

use crate::bindings::{Action, Bindings, KeyName};
use crate::qol::{FoodUse, Qol, Scaling, Smoothing, SoundMode, Tileset, VideoChoice, MESSAGE_DELAYS, MUSIC_VOLUMES, REPEAT_DELAYS, REPEAT_RATES, VOLUMES};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// The optional engine features; the default is the original game.
    pub qol: Qol,
    /// CGA, EGA, or Enhanced, when the player has chosen one in F1. `None`
    /// is the detected default (EGA when `EGATILES` is present, not Enhanced).
    pub video: Option<VideoChoice>,
    /// The window's last place and size (x, y, width, height), restored
    /// at start; fullscreen is kept in `qol`.
    pub window: Option<(i32, i32, u32, u32)>,
    /// Optional key remapping (only keys that differ from the original).
    pub bindings: Bindings,
    /// Lines that could not be used (reported, never fatal).
    pub warnings: Vec<String>,
    /// The file's other lines, kept as they were for saving: top-level ones
    /// (comments, unknown keys) and everything from the first table on.
    pub kept: Kept,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    pub top: Vec<String>,
    pub tables: Vec<String>,
}

const HEADER: [&str; 2] = ["# ultima2-engine options, written by the in-game options menu (F1).", "# None of these are original game behaviour; all defaults are the original."];

impl Config {
    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        let mut in_tables = false;
        for (n, line) in text.lines().enumerate() {
            let l = strip_comment(line).trim();
            if l.starts_with('[') {
                in_tables = true;
            }
            if in_tables {
                c.kept.tables.push(line.to_string());
                continue;
            }
            if HEADER.contains(&line.trim_end()) {
                continue;
            }
            if l.is_empty() {
                c.kept.top.push(line.to_string());
                continue;
            }
            let Some((k, v)) = l.split_once('=') else {
                c.warnings.push(format!("line {}: not `key = value`", n + 1));
                c.kept.top.push(line.to_string());
                continue;
            };
            let (k, v) = (k.trim(), unquote(v.trim()));
            match k {
                "video" => match VideoChoice::parse(&v) {
                    Some(x) => {
                        c.video = Some(x);
                        if x.enhanced() {
                            c.qol.tileset = Tileset::Enhanced;
                        }
                    }
                    None => c.warnings.push(format!("line {}: video wants cga, ega or enhanced", n + 1)),
                },
                "window" => match parse_window(&v) {
                    Some(w) => c.window = Some(w),
                    None => c.warnings.push(format!("line {}: window wants \"x,y,width,height\"", n + 1)),
                },
                k if Action::from_config_key(k).is_some() => match KeyName::parse(&v) {
                    Some(name) => c.bindings.set(Action::from_config_key(k).expect("checked"), name),
                    None => c.warnings.push(format!("line {}: {k} wants a key name (not an engine key)", n + 1)),
                },
                _ => match qol_key(&mut c.qol, k, &v) {
                    Some(Ok(())) => {}
                    Some(Err(want)) => c.warnings.push(format!("line {}: {k} wants {want}", n + 1)),
                    None => c.kept.top.push(line.to_string()),
                },
            }
        }
        c
    }

    pub fn to_toml(&self) -> String {
        let mut s = String::new();
        for h in HEADER {
            s += h;
            s.push('\n');
        }
        let (q, d) = (&self.qol, Qol::default());
        let video = if self.qol.tileset == Tileset::Enhanced { Some(VideoChoice::Enhanced) } else { self.video.filter(|v| !v.enhanced()) };
        if let Some(v) = video {
            s += &format!("video = \"{}\"   # cga | ega | enhanced\n", v.as_str());
        }
        if q.fullscreen != d.fullscreen {
            s += &format!("fullscreen = {}   # also Alt+Enter\n", q.fullscreen);
        }
        if q.scaling != d.scaling {
            s += &format!("scaling = \"{}\"   # whole | fill | stretch\n", q.scaling.as_str());
        }
        if q.aspect_4_3 != d.aspect_4_3 {
            s += "aspect = \"4:3\"   # square | 4:3\n";
        }
        if q.smoothing != d.smoothing {
            s += &format!("smoothing = \"{}\"   # off | linear | pixel-art\n", q.smoothing.as_str());
        }
        if q.turbo != d.turbo {
            s += &format!("turbo = {}   # every timed wait 4x shorter (also F4)\n", q.turbo);
        }
        if q.message_delay != d.message_delay {
            s += &format!("message_delay = {}   # per cent of the original: 100 | 50 | 25 | 0\n", q.message_delay);
        }
        if q.food_use != d.food_use {
            s += &format!("food_use = \"{}\"   # original | half | off\n", q.food_use.as_str());
        }
        if q.god_mode != d.god_mode {
            s += &format!("god_mode = {}   # testing cheat: Hits never fall; hits kill\n", q.god_mode);
        }
        if q.crt != d.crt {
            s += &format!("crt = {}   # scanlines after smoothing (also --crt)\n", q.crt);
        }
        if q.vehicle_facing != d.vehicle_facing {
            s += &format!("vehicle_facing = {}   # vehicles face the last east or west move\n", q.vehicle_facing);
        }
        if q.sound != d.sound {
            s += &format!("sfx = \"{}\"   # sound effects: original | mute | enhanced (alias sound; also --sound / --mute)\n", q.sound.as_str());
        }
        if q.footsteps != d.footsteps {
            s += &format!("footsteps = {}   # movement sounds in enhanced sound\n", q.footsteps);
        }
        if q.master_volume != d.master_volume {
            s += &format!("master_volume = {}   # per cent: 0 | 25 | 50 | 75 | 100\n", q.master_volume);
        }
        if q.sfx_volume != d.sfx_volume {
            s += &format!("sfx_volume = {}   # per cent: 0 | 25 | 50 | 75 | 100\n", q.sfx_volume);
        }
        if q.music != d.music {
            s += &format!("music = {}   # engine area music, off by default (also --music)\n", q.music);
        }
        if q.music_volume != d.music_volume {
            s += &format!("music_volume = {}   # per cent: 10..=100 in steps of 10 (default 50)\n", q.music_volume);
        }
        if q.fast_space != d.fast_space {
            s += &format!("fast_space = {}   # space waits half as long\n", q.fast_space);
        }
        if q.slots != d.slots {
            s += &format!("save_slots = {}   # F2 slots and F5/F9 quicksave (alias slots)\n", q.slots);
        }
        if q.auto_save != d.auto_save {
            s += &format!("auto_save = {}   # write PLAYER.U2-auto after a time door or landing\n", q.auto_save);
        }
        if q.thief_steal != d.thief_steal {
            s += &format!("thief_steal = {}   # thieves and gremlins take items or food\n", q.thief_steal);
        }
        if q.log != d.log {
            s += &format!("message_log = {}   # PgUp (alias log)\n", q.log);
        }
        if q.automap != d.automap {
            s += &format!("automap = {}   # Tab in a dungeon\n", q.automap);
        }
        if q.minimap != d.minimap {
            s += &format!("minimap = {}   # Tab outdoors and in towns\n", q.minimap);
        }
        if q.charsheet != d.charsheet {
            s += &format!("character_screen = {}   # Z shows it, F6 too (alias charsheet)\n", q.charsheet);
        }
        if q.help != d.help {
            s += &format!("help_screen = {}   # F3 (alias help)\n", q.help);
        }
        if q.hints != d.hints {
            s += &format!("hints = {}   # short prompts in the message window\n", q.hints);
        }
        if q.repeat != d.repeat {
            s += &format!("arrow_repeat = {}   # held arrows repeat (alias repeat)\n", q.repeat);
        }
        if q.repeat_delay != d.repeat_delay {
            s += &format!("repeat_delay = {}   # ms: 250 | 400 | 600 | 800\n", q.repeat_delay);
        }
        if q.repeat_rate != d.repeat_rate {
            s += &format!("repeat_rate = {}   # steps/s: 0 | 4 | 8 | 12 | 16\n", q.repeat_rate);
        }
        if q.gamepad != d.gamepad {
            s += &format!("gamepad = {}   # SDL game controllers\n", q.gamepad);
        }
        if q.confirm_quit != d.confirm_quit {
            s += &format!("confirm_quit = {}   # ask before Esc or window close\n", q.confirm_quit);
        }
        for a in Action::ALL {
            let name = self.bindings.get(a);
            if name != a.default_key() {
                s += &format!("{} = \"{}\"\n", a.config_key(), name);
            }
        }
        if let Some((x, y, w, h)) = self.window {
            s += &format!("window = \"{x},{y},{w},{h}\"   # x, y, width, height (remembered)\n");
        }
        for l in self.kept.top.iter().chain(&self.kept.tables) {
            s += l;
            s.push('\n');
        }
        s
    }

    /// The file's choices; a missing file is the defaults.
    pub fn load(path: &Path) -> Config {
        match std::fs::read_to_string(path) {
            Ok(t) => Config::parse(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => Config { warnings: vec![format!("{}: {e}", path.display())], ..Default::default() },
        }
    }

    /// Write the file (and its folder) through a temporary file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        std::fs::rename(&tmp, path)
    }
}

/// Reads one option into `q`: `None` if `k` is not one of ours,
/// `Some(Err(what it wants))` if the value is wrong.
fn qol_key(q: &mut Qol, k: &str, v: &str) -> Option<Result<(), &'static str>> {
    let flag = |v: &str| match v.to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => Ok(true),
        "false" | "off" | "no" | "0" => Ok(false),
        _ => Err("true or false"),
    };
    let r = match k {
        "turbo" => flag(v).map(|b| q.turbo = b),
        "god_mode" => flag(v).map(|b| q.god_mode = b),
        "food_use" => FoodUse::parse(v).map(|x| q.food_use = x).ok_or("original, half or off"),
        "message_delay" => match v.trim_end_matches('%').parse::<u8>() {
            Ok(d) if MESSAGE_DELAYS.contains(&d) => {
                q.message_delay = d;
                Ok(())
            }
            _ => Err("100, 50, 25 or 0"),
        },
        "fullscreen" => flag(v).map(|b| q.fullscreen = b),
        "scaling" => Scaling::parse(v).map(|x| q.scaling = x).ok_or("whole, fill or stretch"),
        "aspect" | "aspect_4_3" => match v.to_ascii_lowercase().as_str() {
            "4:3" | "4/3" | "crt" | "true" | "on" | "yes" | "1" => {
                q.aspect_4_3 = true;
                Ok(())
            }
            "square" | "8:5" | "off" | "false" | "no" | "0" => {
                q.aspect_4_3 = false;
                Ok(())
            }
            _ => Err("square or 4:3"),
        },
        "smoothing" => Smoothing::parse(v).map(|x| q.smoothing = x).ok_or("off, linear or pixel-art"),
        "tiles" | "tileset" => Tileset::parse(v).map(|x| q.tileset = x).ok_or("original or enhanced"),
        "crt" => flag(v).map(|b| q.crt = b),
        "vehicle_facing" | "vehicle_turn" => flag(v).map(|b| q.vehicle_facing = b),
        "sfx" | "sound" => SoundMode::parse(v).map(|x| q.sound = x).ok_or("original, mute or enhanced"),
        "footsteps" => flag(v).map(|b| q.footsteps = b),
        // Retired: Readable is tied to Enhanced video. Accept and ignore; dropped on save.
        "message_text" | "msg_text" => Ok(()),
        // Retired: the cursor-key creator is the only generation screen.
        "classic_creator" => Ok(()),
        "master_volume" => parse_step(v, &VOLUMES).map(|n| q.master_volume = n).ok_or("0, 25, 50, 75 or 100"),
        "sfx_volume" | "effects_volume" => parse_step(v, &VOLUMES).map(|n| q.sfx_volume = n).ok_or("0, 25, 50, 75 or 100"),
        "music" => flag(v).map(|b| q.music = b),
        "music_volume" => parse_step(v, &MUSIC_VOLUMES).map(|n| q.music_volume = n).ok_or("10, 20, ... or 100"),
        "fast_space" => flag(v).map(|b| q.fast_space = b),
        "save_slots" | "slots" => flag(v).map(|b| q.slots = b),
        "auto_save" => flag(v).map(|b| q.auto_save = b),
        "thief_steal" | "thieves_steal" => flag(v).map(|b| q.thief_steal = b),
        "message_log" | "log" => flag(v).map(|b| q.log = b),
        "automap" | "dungeon_map" => flag(v).map(|b| q.automap = b),
        "minimap" | "world_map" => flag(v).map(|b| q.minimap = b),
        "character_screen" | "charsheet" => flag(v).map(|b| q.charsheet = b),
        "help_screen" | "help" => flag(v).map(|b| q.help = b),
        "hints" => flag(v).map(|b| q.hints = b),
        "arrow_repeat" | "repeat" => flag(v).map(|b| q.repeat = b),
        "repeat_delay" => parse_step(v, &REPEAT_DELAYS).map(|n| q.repeat_delay = n).ok_or("250, 400, 600 or 800"),
        "repeat_rate" => parse_step(v, &REPEAT_RATES).map(|n| q.repeat_rate = n).ok_or("0, 4, 8, 12 or 16"),
        "gamepad" => flag(v).map(|b| q.gamepad = b),
        "confirm_quit" => flag(v).map(|b| q.confirm_quit = b),
        _ => return None,
    };
    Some(r)
}

fn parse_window(v: &str) -> Option<(i32, i32, u32, u32)> {
    let p: Vec<&str> = v.split(',').map(str::trim).collect();
    if p.len() != 4 {
        return None;
    }
    Some((p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?, p[3].parse().ok()?))
}

fn strip_comment(l: &str) -> &str {
    // A `#` outside quotes starts a comment.
    let mut quoted = false;
    for (i, ch) in l.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &l[..i],
            _ => {}
        }
    }
    l
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2 && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\''))) {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

fn parse_step<T: Copy + PartialEq + std::str::FromStr>(v: &str, allowed: &[T]) -> Option<T> {
    let n: T = v.trim_end_matches('%').parse().ok()?;
    allowed.contains(&n).then_some(n)
}

/// `$XDG_CONFIG_HOME/ultima2-engine/config.toml`, else
/// `$HOME/.config/ultima2-engine/config.toml`.
pub fn default_path() -> Option<PathBuf> {
    path_from(std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from), std::env::var_os("HOME").map(PathBuf::from))
}

/// Config next to the AppImage or binary (`--portable`).
pub fn portable_path(exe_dir: &Path) -> PathBuf {
    exe_dir.join("ultima2-engine").join("config.toml")
}

pub fn path_from(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let base = match xdg.filter(|p| p.is_absolute()) {
        Some(x) => x,
        None => home.filter(|h| !h.as_os_str().is_empty())?.join(".config"),
    };
    Some(base.join("ultima2-engine").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_write_nothing_and_read_back() {
        let d = Config::default();
        assert_eq!(d.qol, Qol::default());
        let t = d.to_toml();
        for k in [
            "turbo",
            "message_delay",
            "food_use",
            "god_mode",
            "video",
            "fullscreen",
            "scaling",
            "aspect",
            "smoothing",
            "window",
            "tiles",
            "tileset",
            "crt",
            "vehicle_facing",
            "sound",
            "sfx",
            "footsteps",
            "message_text",
            "msg_text",
            "master_volume",
            "sfx_volume",
            "music",
            "music_volume",
            "fast_space",
            "save_slots",
            "auto_save",
            "thief_steal",
            "message_log",
            "automap",
            "minimap",
            "character_screen",
            "help_screen",
            "hints",
            "arrow_repeat",
            "repeat_delay",
            "repeat_rate",
            "gamepad",
            "confirm_quit",
            "classic_creator",
            "key_",
        ] {
            assert!(!t.lines().any(|l| l.starts_with(k)), "{k} written at its default:\n{t}");
        }
        assert_eq!(Config::parse(&t), d);
        assert_eq!(Config::parse(""), d);
    }

    #[test]
    fn round_trip_every_value() {
        for food in FoodUse::ALL {
            for delay in MESSAGE_DELAYS {
                for (turbo, god) in [(false, false), (true, false), (false, true), (true, true)] {
                    let c = Config { qol: Qol { turbo, message_delay: delay, food_use: food, god_mode: god, ..Qol::default() }, ..Default::default() };
                    assert_eq!(Config::parse(&c.to_toml()), c, "{:?}", c.qol);
                }
            }
        }
    }

    #[test]
    fn tolerant_parse_keeps_other_lines() {
        let text = "# mine\nfuture_key = 3\nturbo = on\nmessage_delay = \"25%\"\nfood_use = 'HALF'\ngod_mode = maybe\nnonsense\n[window]\nx = 1\n";
        let c = Config::parse(text);
        assert!(c.qol.turbo && c.qol.message_delay == 25 && c.qol.food_use == FoodUse::Half && !c.qol.god_mode);
        assert_eq!(c.warnings.len(), 2, "{:?}", c.warnings);
        let out = c.to_toml();
        for l in ["# mine", "future_key = 3", "nonsense", "[window]", "x = 1"] {
            assert!(out.lines().any(|x| x == l), "{l} kept:\n{out}");
        }
        assert_eq!(Config::parse("message_delay = 30\n").qol.message_delay, 100);
        // Writing again changes nothing.
        let again = Config::parse(&out);
        assert_eq!(again.to_toml(), out);
    }

    #[test]
    fn file_round_trip_and_paths() {
        let dir = std::env::temp_dir().join(format!("u2-config-test-{}", std::process::id()));
        let p = dir.join("ultima2-engine").join("config.toml");
        assert_eq!(Config::load(&p), Config::default(), "a missing file is the defaults");
        let c = Config { qol: Qol { god_mode: true, food_use: FoodUse::Off, ..Qol::default() }, ..Default::default() };
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p), c);
        std::fs::remove_dir_all(&dir).unwrap();
        // An absolute XDG dir wins; build it from temp_dir so it is absolute on Windows too.
        let xdg = std::env::temp_dir();
        assert_eq!(path_from(Some(xdg.clone()), Some("/h".into())), Some(xdg.join("ultima2-engine").join("config.toml")));
        assert_eq!(path_from(Some("rel".into()), Some("/h".into())), Some(PathBuf::from("/h").join(".config").join("ultima2-engine").join("config.toml")));
        assert_eq!(path_from(None, None), None);
    }

    #[test]
    fn video_scaling_and_window_round_trip() {
        let c = Config {
            video: Some(VideoChoice::Cga),
            qol: Qol { fullscreen: true, scaling: Scaling::Fill, aspect_4_3: true, ..Qol::default() },
            window: Some((-5, 40, 1280, 800)),
            ..Default::default()
        };
        let t = c.to_toml();
        assert!(t.contains("video = \"cga\""), "{t}");
        assert!(t.contains("fullscreen = true"), "{t}");
        assert!(t.contains("scaling = \"fill\""), "{t}");
        assert!(t.contains("aspect = \"4:3\""), "{t}");
        assert!(t.contains("window = \"-5,40,1280,800\""), "{t}");
        assert_eq!(Config::parse(&t), c);
        let c2 = Config::parse("video = EGA\nscaling = integer\naspect = square\nfullscreen = no\nwindow = \"0,0,960,600\"\n");
        assert_eq!(c2.video, Some(VideoChoice::Ega));
        assert_eq!(c2.qol.scaling, Scaling::Whole);
        assert!(!c2.qol.aspect_4_3 && !c2.qol.fullscreen);
        assert_eq!(c2.window, Some((0, 0, 960, 600)));
        let bad = Config::parse("video = tandy\nscaling = huge\nwindow = \"1,2,3\"\naspect = maybe\n");
        assert_eq!((bad.video, bad.window, bad.qol.scaling, bad.warnings.len()), (None, None, Scaling::Whole, 4));
        // Stretch and CGA labels parse.
        assert_eq!(Config::parse("scaling = stretch\nvideo = 'cga'\n").qol.scaling, Scaling::Stretch);
    }

    #[test]
    fn smoothing_round_trip() {
        assert!(!Config::default().to_toml().contains("smoothing"));
        for sm in Smoothing::ALL {
            let c = Config { qol: Qol { smoothing: sm, ..Qol::default() }, ..Default::default() };
            let t = c.to_toml();
            assert_eq!(Config::parse(&t).qol.smoothing, sm);
            if sm == Smoothing::Off {
                assert!(!t.contains("smoothing"), "{t}");
            } else {
                assert!(t.contains(&format!("smoothing = \"{}\"", sm.as_str())), "{t}");
            }
        }
        assert_eq!(Config::parse("smoothing = bilinear\n").qol.smoothing, Smoothing::Linear);
        assert_eq!(Config::parse("smoothing = \"pixelart\"\n").qol.smoothing, Smoothing::PixelArt);
        assert_eq!(Config::parse("smoothing = xbr\n").qol.smoothing, Smoothing::PixelArt);
        assert_eq!(Config::parse("smoothing = none\n").qol.smoothing, Smoothing::Off);
        let bad = Config::parse("smoothing = hq4x\n");
        assert_eq!((bad.qol.smoothing, bad.warnings.len()), (Smoothing::Off, 1));
    }

    #[test]
    fn tiles_round_trip() {
        assert!(!Config::default().to_toml().contains("tiles"));
        assert!(!Config::default().to_toml().contains("video"));
        for ts in Tileset::ALL {
            let c = Config { video: if ts == Tileset::Enhanced { Some(VideoChoice::Enhanced) } else { None }, qol: Qol { tileset: ts, ..Qol::default() }, ..Default::default() };
            let t = c.to_toml();
            let back = Config::parse(&t);
            assert_eq!(back.qol.tileset, ts);
            if ts == Tileset::Original {
                assert!(!t.contains("tiles") && !t.contains("video"), "{t}");
                assert_eq!(back.video, None);
            } else {
                assert!(t.contains("video = \"enhanced\""), "{t}");
                assert!(!t.contains("tiles ="), "{t}");
                assert_eq!(back.video, Some(VideoChoice::Enhanced));
            }
        }
        // tiles= remains an alias for video=enhanced.
        assert_eq!(Config::parse("tiles = pack\n").qol.tileset, Tileset::Enhanced);
        assert_eq!(Config::parse("video = enhanced\n").video, Some(VideoChoice::Enhanced));
        assert_eq!(Config::parse("video = enhanced\n").qol.tileset, Tileset::Enhanced);
        assert_eq!(Config::parse("tileset = original\n").qol.tileset, Tileset::Original);
        let bad = Config::parse("tiles = huge\n");
        assert_eq!((bad.qol.tileset, bad.warnings.len()), (Tileset::Original, 1));
    }

    #[test]
    fn new_options_round_trip() {
        let mut c = Config {
            video: Some(VideoChoice::Enhanced),
            qol: Qol {
                crt: true,
                tileset: Tileset::Enhanced,
                sound: SoundMode::Mute,
                master_volume: 50,
                sfx_volume: 25,
                music: true,
                music_volume: 80,
                fast_space: true,
                slots: false,
                log: true,
                automap: true,
                minimap: true,
                charsheet: true,
                help: true,
                hints: true,
                repeat: true,
                repeat_delay: 600,
                repeat_rate: 8,
                gamepad: true,
                confirm_quit: true,
                thief_steal: false,
                vehicle_facing: false,
                ..Qol::default()
            },
            ..Default::default()
        };
        c.bindings.set(Action::Attack, KeyName::parse("j").unwrap());
        let t = c.to_toml();
        for needle in [
            "crt = true",
            "video = \"enhanced\"",
            "sfx = \"mute\"",
            "master_volume = 50",
            "sfx_volume = 25",
            "music = true",
            "music_volume = 80",
            "fast_space = true",
            "save_slots = false",
            "message_log = true",
            "automap = true",
            "minimap = true",
            "character_screen = true",
            "help_screen = true",
            "hints = true",
            "arrow_repeat = true",
            "repeat_delay = 600",
            "repeat_rate = 8",
            "gamepad = true",
            "confirm_quit = true",
            "thief_steal = false",
            "vehicle_facing = false",
            "key_attack = \"j\"",
        ] {
            assert!(t.contains(needle), "missing {needle} in:\n{t}");
        }
        let back = Config::parse(&t);
        assert_eq!(back.qol, c.qol);
        assert_eq!(back.bindings.get(Action::Attack), "j");
        // Aliases and defaults.
        let a = Config::parse("slots = off\nlog = on\ncharsheet = yes\nhelp = 1\nrepeat = true\neffects_volume = 75\nsound = enhanced\n");
        assert!(!a.qol.slots && a.qol.log && a.qol.charsheet && a.qol.help && a.qol.repeat);
        assert_eq!(a.qol.sfx_volume, 75);
        assert_eq!(a.qol.sound, SoundMode::Enhanced, "the old sound key still works, and enhanced is real now");
        assert!(Config::parse("repeat_delay = 123\n").warnings.len() == 1);
        assert!(portable_path(Path::new("/opt")).ends_with("ultima2-engine/config.toml"));
    }

    #[test]
    fn sfx_modes_round_trip_default_and_old_key() {
        assert_eq!(Config::default().qol.sound, SoundMode::Original);
        assert!(!Config::default().to_toml().contains("sfx"), "the default writes nothing");
        for m in SoundMode::ALL {
            let c = Config { qol: Qol { sound: m, ..Qol::default() }, ..Default::default() };
            assert_eq!(Config::parse(&c.to_toml()).qol.sound, m, "{m:?}");
            // The old key reads the same, and a save rewrites it as sfx.
            let old = Config::parse(&format!("sound = \"{}\"\n", m.as_str()));
            assert_eq!(old.qol.sound, m);
            assert!(!old.to_toml().contains("sound ="), "{}", old.to_toml());
            assert_eq!(Config::parse(&format!("sfx = {}\n", m.as_str())).qol.sound, m);
        }
        assert_eq!(Config::parse("sfx = loud\n").warnings.len(), 1);
        let c = Config { qol: Qol { footsteps: false, ..Qol::default() }, ..Default::default() };
        assert!(c.to_toml().contains("footsteps = false"));
        assert!(!Config::parse(&c.to_toml()).qol.footsteps);
        // Music is its own setting: nothing about sfx changes it.
        let c = Config::parse("sfx = mute\nmusic = true\n");
        assert!(c.qol.music && c.qol.music_gain() > 0.0 && c.qol.sfx_gain() == 0.0);
    }

    #[test]
    fn music_volume_rejects_odd_steps() {
        let c = Config::parse("music_volume = 55\nmusic = true\n");
        assert!(c.qol.music);
        assert_eq!(c.qol.music_volume, 50);
        assert_eq!(c.warnings.len(), 1);
    }

    #[test]
    fn legacy_message_text_key_is_ignored_and_dropped() {
        // The F1 row is gone; Readable follows Enhanced video. A leftover
        // key must not error, must not change settings, and must not be
        // written back (including as a kept unknown line).
        let c = Config::parse("message_text = \"readable\"\nmsg_text = clear\nvideo = \"ega\"\n");
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        assert_eq!(c.qol.tileset, Tileset::Original);
        assert_ne!(c.video, Some(VideoChoice::Enhanced));
        let t = c.to_toml();
        assert!(!t.contains("message_text") && !t.contains("msg_text"), "{t}");
        assert!(!c.kept.top.iter().any(|l| l.contains("message_text") || l.contains("msg_text")), "{:?}", c.kept);
        let junk = Config::parse("message_text = not-a-value\n");
        assert!(junk.warnings.is_empty(), "{:?}", junk.warnings);
        assert!(!junk.to_toml().contains("message_text"));
        assert!(!junk.kept.top.iter().any(|l| l.contains("message_text")));
    }

    #[test]
    fn legacy_classic_creator_key_is_ignored_and_dropped() {
        // Typed entry is no longer offered. A leftover key must not error,
        // must not change settings, and must not be written back.
        let c = Config::parse("classic_creator = true\nvideo = \"ega\"\n");
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let t = c.to_toml();
        assert!(!t.contains("classic_creator"), "{t}");
        assert!(!c.kept.top.iter().any(|l| l.contains("classic_creator")), "{:?}", c.kept);
        let junk = Config::parse("classic_creator = not-a-value\n");
        assert!(junk.warnings.is_empty(), "{:?}", junk.warnings);
        assert!(!junk.to_toml().contains("classic_creator"));
        assert!(!junk.kept.top.iter().any(|l| l.contains("classic_creator")));
    }
}
