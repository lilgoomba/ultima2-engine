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

use crate::qol::{FoodUse, Qol, MESSAGE_DELAYS};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// The optional engine features; the default is the original game.
    pub qol: Qol,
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
            match qol_key(&mut c.qol, k, &v) {
                Some(Ok(())) => {}
                Some(Err(want)) => c.warnings.push(format!("line {}: {k} wants {want}", n + 1)),
                None => c.kept.top.push(line.to_string()),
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
        _ => return None,
    };
    Some(r)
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

/// `$XDG_CONFIG_HOME/ultima2-engine/config.toml`, else
/// `$HOME/.config/ultima2-engine/config.toml`.
pub fn default_path() -> Option<PathBuf> {
    path_from(std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from), std::env::var_os("HOME").map(PathBuf::from))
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
        for k in ["turbo", "message_delay", "food_use", "god_mode"] {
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
                    let c = Config { qol: Qol { turbo, message_delay: delay, food_use: food, god_mode: god }, ..Default::default() };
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
        assert_eq!(path_from(Some("/x".into()), Some("/h".into())), Some(PathBuf::from("/x/ultima2-engine/config.toml")));
        assert_eq!(path_from(Some("rel".into()), Some("/h".into())), Some(PathBuf::from("/h/.config/ultima2-engine/config.toml")));
        assert_eq!(path_from(None, None), None);
    }
}
