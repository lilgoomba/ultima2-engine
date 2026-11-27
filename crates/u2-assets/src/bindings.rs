//! Optional key remapping (F1 → Controls → Keys). Defaults match the
//! original's letters and arrows; only engine-reserved keys (F1–F12,
//! Alt-R / Alt-M / Alt-X, Alt+Enter, Ctrl-S) cannot be bound.

use std::collections::BTreeMap;

/// A command or movement the player can rebind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    North,
    South,
    East,
    West,
    Attack,
    Board,
    Cast,
    Descend,
    Enter,
    Fire,
    Get,
    Climb,
    Pass,
    Save,
    Ready,
    Talk,
    Wear,
    Spell,
    ExitCraft,
    Stats,
    Offer,
    Launch,
}

impl Action {
    pub const ALL: [Action; 22] = [
        Action::North,
        Action::South,
        Action::East,
        Action::West,
        Action::Attack,
        Action::Board,
        Action::Cast,
        Action::Descend,
        Action::Enter,
        Action::Fire,
        Action::Get,
        Action::Climb,
        Action::Pass,
        Action::Save,
        Action::Ready,
        Action::Talk,
        Action::Wear,
        Action::Spell,
        Action::ExitCraft,
        Action::Stats,
        Action::Offer,
        Action::Launch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::North => "North",
            Action::South => "South",
            Action::East => "East",
            Action::West => "West",
            Action::Attack => "Attack",
            Action::Board => "Board",
            Action::Cast => "Cast",
            Action::Descend => "Descend",
            Action::Enter => "Enter",
            Action::Fire => "Fire",
            Action::Get => "Get",
            Action::Climb => "Climb",
            Action::Pass => "Pass",
            Action::Save => "Save (Q)",
            Action::Ready => "Ready weapon",
            Action::Talk => "Talk",
            Action::Wear => "Wear",
            Action::Spell => "Ready spell",
            Action::ExitCraft => "X-it",
            Action::Stats => "Ztats",
            Action::Offer => "Offer gold",
            Action::Launch => "Launch",
        }
    }

    /// Config key (`key_attack`, ...).
    pub fn config_key(self) -> &'static str {
        match self {
            Action::North => "key_north",
            Action::South => "key_south",
            Action::East => "key_east",
            Action::West => "key_west",
            Action::Attack => "key_attack",
            Action::Board => "key_board",
            Action::Cast => "key_cast",
            Action::Descend => "key_descend",
            Action::Enter => "key_enter",
            Action::Fire => "key_fire",
            Action::Get => "key_get",
            Action::Climb => "key_climb",
            Action::Pass => "key_pass",
            Action::Save => "key_save",
            Action::Ready => "key_ready",
            Action::Talk => "key_talk",
            Action::Wear => "key_wear",
            Action::Spell => "key_spell",
            Action::ExitCraft => "key_exit",
            Action::Stats => "key_stats",
            Action::Offer => "key_offer",
            Action::Launch => "key_launch",
        }
    }

    pub fn from_config_key(k: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|a| a.config_key() == k)
    }

    /// The original's letter or named key for this action.
    pub fn default_key(self) -> &'static str {
        match self {
            Action::North => "n",
            Action::South => "s",
            // E is Enter in this game; east is the right arrow / keypad.
            Action::East => "right",
            Action::West => "left",
            Action::Attack => "a",
            Action::Board => "b",
            Action::Cast => "c",
            Action::Descend => "d",
            Action::Enter => "e",
            Action::Fire => "f",
            Action::Get => "g",
            Action::Climb => "k",
            Action::Pass => "p",
            Action::Save => "q",
            Action::Ready => "r",
            Action::Talk => "t",
            Action::Wear => "w",
            Action::Spell => "m",
            Action::ExitCraft => "x",
            Action::Stats => "z",
            Action::Offer => "o",
            Action::Launch => "l",
        }
    }
}

/// A single printable or named key (`"a"`, `"right"`, `"space"`, `"f12"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyName(pub String);

impl KeyName {
    pub fn parse(s: &str) -> Option<KeyName> {
        let s = s.trim().to_ascii_lowercase();
        if s.is_empty() || s.len() > 16 {
            return None;
        }
        if is_reserved(&s) {
            return None;
        }
        Some(KeyName(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_reserved(s: &str) -> bool {
    matches!(s, "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11" | "f12" | "escape" | "esc" | "tab" | "pageup" | "pagedown" | "pgup" | "pgdn")
}

/// Custom bindings; missing entries use [`Action::default_key`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bindings {
    pub map: BTreeMap<Action, KeyName>,
}

impl Bindings {
    pub fn get(&self, a: Action) -> &str {
        self.map.get(&a).map(|k| k.as_str()).unwrap_or(a.default_key())
    }

    pub fn set(&mut self, a: Action, k: KeyName) {
        if k.as_str() == a.default_key() {
            self.map.remove(&a);
        } else {
            self.map.insert(a, k);
        }
    }

    pub fn is_default(&self) -> bool {
        self.map.is_empty()
    }

    /// If `name` is bound to an action, the original key that action should
    /// produce (so the rest of the engine can keep using the original letters).
    /// Arrows and letters that are not remapped come back as `None` (use the
    /// physical key as-is).
    pub fn remap(&self, name: &str) -> Option<Action> {
        let name = name.to_ascii_lowercase();
        for a in Action::ALL {
            if self.get(a) == name {
                return Some(a);
            }
        }
        None
    }
}

/// Map an SDL / BIOS-style name: letters, `up`/`down`/`left`/`right`,
/// `space`, `return`, keypad `kp0`–`kp9`.
pub fn name_from_keycode_label(label: &str) -> Option<String> {
    let s = label.trim().to_ascii_lowercase();
    let s = match s.as_str() {
        "up" | "down" | "left" | "right" | "space" | "return" | "enter" | "backspace" => s,
        "kp_enter" | "kpenter" => "enter".into(),
        other if other.len() == 1 && other.as_bytes()[0].is_ascii_alphanumeric() => other.to_string(),
        other if other.starts_with("kp") => other.to_string(),
        _ => return None,
    };
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_original_letters() {
        let b = Bindings::default();
        assert!(b.is_default());
        assert_eq!(b.get(Action::Attack), "a");
        assert_eq!(b.get(Action::Enter), "e");
        assert_eq!(b.get(Action::East), "right");
        assert_eq!(Action::from_config_key("key_attack"), Some(Action::Attack));
        assert!(KeyName::parse("f1").is_none());
        assert!(KeyName::parse("j").is_some());
        let mut b = Bindings::default();
        b.set(Action::Attack, KeyName::parse("j").unwrap());
        assert_eq!(b.get(Action::Attack), "j");
        assert_eq!(b.remap("j"), Some(Action::Attack));
        assert_eq!(b.remap("a"), None, "the old letter is freed");
        b.set(Action::Attack, KeyName::parse("a").unwrap());
        assert!(b.is_default());
    }
}
