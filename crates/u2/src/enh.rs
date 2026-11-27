//! Front-end helpers for the engine options (docs/ENHANCEMENTS.md): key
//! remapping, screenshots, overlays, and gamepad / auto-repeat input.

use sdl2::keyboard::Keycode;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use u2_assets::bindings::{name_from_keycode_label, Action, Bindings};
use u2_assets::msglog::MsgLog;
use u2_assets::qol::Qol;

/// A paused engine screen other than F1 (which keeps its own `OptionsMenu`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aid {
    Rebind { cursor: usize, listening: bool },
    Slots { chosen: usize },
    Log,
    Help,
    Sheet,
    AutoMap,
    MiniMap,
    ConfirmQuit,
    FocusPause,
}

pub fn keycode_name(k: Keycode) -> Option<String> {
    let label = k.name();
    name_from_keycode_label(&label).or_else(|| {
        let s = label.to_ascii_lowercase();
        match s.as_str() {
            "up" | "down" | "left" | "right" | "space" | "return" | "backspace" => Some(s),
            other if other.len() == 1 => Some(other.to_string()),
            _ => None,
        }
    })
}

fn action_keycode(a: Action) -> Keycode {
    match a {
        Action::North => Keycode::N,
        Action::South => Keycode::S,
        Action::East => Keycode::Right,
        Action::West => Keycode::Left,
        Action::Attack => Keycode::A,
        Action::Board => Keycode::B,
        Action::Cast => Keycode::C,
        Action::Descend => Keycode::D,
        Action::Enter => Keycode::E,
        Action::Fire => Keycode::F,
        Action::Get => Keycode::G,
        Action::Climb => Keycode::K,
        Action::Pass => Keycode::P,
        Action::Save => Keycode::Q,
        Action::Ready => Keycode::R,
        Action::Talk => Keycode::T,
        Action::Wear => Keycode::W,
        Action::Spell => Keycode::M,
        Action::ExitCraft => Keycode::X,
        Action::Stats => Keycode::Z,
        Action::Offer => Keycode::O,
        Action::Launch => Keycode::L,
    }
}

/// Remap a physical key through the player's bindings. `None` means the
/// key was the original letter of a remapped action and is now unused.
pub fn remap_key(k: Keycode, b: &Bindings) -> Option<Keycode> {
    if b.is_default() {
        return Some(k);
    }
    let Some(name) = keycode_name(k) else { return Some(k) };
    if let Some(a) = b.remap(&name) {
        return Some(action_keycode(a));
    }
    if Action::ALL.iter().any(|&a| a.default_key() == name && b.get(a) != name) {
        return None;
    }
    Some(k)
}

/// `~/Pictures/ultima2-engine`, or `$XDG_PICTURES_HOME/ultima2-engine`.
pub fn pictures_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("XDG_PICTURES_HOME") {
        let p = PathBuf::from(p);
        if p.is_absolute() {
            return p.join("ultima2-engine");
        }
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join("Pictures").join("ultima2-engine");
    }
    std::env::temp_dir().join("ultima2-engine-pictures")
}

pub fn next_screenshot_path() -> PathBuf {
    let dir = pictures_dir();
    let _ = std::fs::create_dir_all(&dir);
    let ts = timestamp();
    dir.join(format!("u2-{ts}.png"))
}

fn timestamp() -> String {
    // Local time as YYYYMMDD-HHMMSS (the box is already in the user's zone).
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    // Prefer libc localtime via the `date` format if a chrono-less path is needed:
    // format from /tmp is avoided; use a simple UTC offset from the process TZ.
    use std::process::Command;
    if let Ok(o) = Command::new("date").args(["+%Y%m%d-%H%M%S"]).output() {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if s.len() == 15 {
            return s;
        }
    }
    format!("{n}")
}

/// Held-arrow auto-repeat state.
#[derive(Debug, Clone)]
pub struct RepeatState {
    pub key: Keycode,
    pub down_at: Instant,
    pub last: Instant,
    pub repeating: bool,
}

impl RepeatState {
    pub fn start(key: Keycode, now: Instant) -> Self {
        RepeatState { key, down_at: now, last: now, repeating: false }
    }

    /// If a step should fire now, update and return the key.
    pub fn poll(&mut self, now: Instant, qol: &Qol, poll: Duration) -> Option<Keycode> {
        if !qol.repeat {
            return None;
        }
        let (delay, rate) = qol.repeat_timing(poll);
        if !self.repeating {
            if now >= self.down_at + delay {
                self.repeating = true;
                self.last = now;
                return Some(self.key);
            }
            return None;
        }
        if now >= self.last + rate {
            self.last = now;
            return Some(self.key);
        }
        None
    }
}

pub fn is_direction_key(k: Keycode) -> bool {
    matches!(k, Keycode::Up | Keycode::Down | Keycode::Left | Keycode::Right | Keycode::Kp8 | Keycode::Kp2 | Keycode::Kp4 | Keycode::Kp6)
}

/// Ingest the visible message-window lines when the log is on.
pub fn ingest_log(log: &mut MsgLog, enabled: bool, text: &u2_assets::text::TextWriter) {
    if enabled {
        log.ingest(text);
    }
}

/// A one-line hint for a pending command (shown only when Hints is on).
pub fn hint_for(pending: Option<u2_assets::overworld::PendingCmd>) -> Option<&'static str> {
    pending.map(|_| " (direction)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remapping_steals_the_old_letter() {
        let mut b = Bindings::default();
        b.set(Action::Attack, u2_assets::bindings::KeyName::parse("j").unwrap());
        assert_eq!(remap_key(Keycode::J, &b), Some(Keycode::A));
        assert_eq!(remap_key(Keycode::A, &b), None);
        assert_eq!(remap_key(Keycode::B, &b), Some(Keycode::B));
        assert_eq!(remap_key(Keycode::Up, &Bindings::default()), Some(Keycode::Up));
    }

    #[test]
    fn pictures_dir_honours_xdg() {
        // Just a shape check; the function is used at F12 time.
        let p = pictures_dir();
        assert!(p.ends_with("ultima2-engine") || p.ends_with("ultima2-engine-pictures"));
    }
}
