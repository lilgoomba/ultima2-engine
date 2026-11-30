//! The options menu (F1, a key the original never reads), modelled on the
//! Ultima I engine's: pages of settings switched while the game waits,
//! drawn as the original's own 40x25 text screen (the one Z)tats uses) so
//! it never breaks the faithful look. The front end runs it with the game
//! paused: no turn passes and timed waits resume where they were.

use crate::gamedir::VideoMode;
use crate::qol::{self, FoodUse, Qol, Scaling, Smoothing, SoundMode, Tileset, VideoChoice};
use crate::text::{TextOp, TextWriter};

/// Keys the menu reads (translated by the front end).
pub mod keys {
    pub const UP: u8 = 0x80;
    pub const DOWN: u8 = 0x81;
    pub const LEFT: u8 = 0x82;
    pub const RIGHT: u8 = 0x83;
    pub const PGUP: u8 = 0x84;
    pub const PGDN: u8 = 0x85;
    pub const TAB: u8 = 9;
    pub const ENTER: u8 = 13;
    pub const ESC: u8 = 27;
}

/// The menu's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Video,
    Fullscreen,
    Scaling,
    Aspect,
    Smoothing,
    Crt,
    Facing,
    Sound,
    MasterVol,
    SfxVol,
    Footsteps,
    Music,
    MusicVol,
    Turbo,
    Delay,
    SpaceSpeed,
    Food,
    AutoSave,
    ThiefSteal,
    Repeat,
    RepeatDelay,
    RepeatRate,
    Gamepad,
    Keys,
    GodMode,
    Slots,
    Log,
    Automap,
    Minimap,
    CharSheet,
    Help,
    Hints,
    ConfirmQuit,
}

/// The menu's pages (tabs), in order. Categories follow Ultima I. The
/// Ultima I Space page (front-view combat aids) has no Ultima II equivalent
/// and is omitted; Space speed lives on Gameplay, as it does there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Video,
    Sound,
    Gameplay,
    Controls,
    Interface,
}

impl Page {
    pub const ALL: [Page; 5] = [Page::Video, Page::Sound, Page::Gameplay, Page::Controls, Page::Interface];

    pub fn label(self) -> &'static str {
        match self {
            Page::Video => "Video",
            Page::Sound => "Sound",
            Page::Gameplay => "Gameplay",
            Page::Controls => "Controls",
            Page::Interface => "Interface",
        }
    }

    /// The page's rows, top to bottom.
    pub fn rows(self) -> &'static [Row] {
        match self {
            Page::Video => &[Row::Video, Row::Fullscreen, Row::Scaling, Row::Aspect, Row::Smoothing, Row::Crt, Row::Facing],
            Page::Sound => &[Row::Sound, Row::MasterVol, Row::SfxVol, Row::Footsteps, Row::Music, Row::MusicVol],
            Page::Gameplay => &[Row::Turbo, Row::Delay, Row::SpaceSpeed, Row::Food, Row::AutoSave, Row::ThiefSteal],
            Page::Controls => &[Row::Repeat, Row::RepeatDelay, Row::RepeatRate, Row::Gamepad, Row::Keys, Row::GodMode],
            Page::Interface => &[Row::Slots, Row::Log, Row::Automap, Row::Minimap, Row::CharSheet, Row::Help, Row::Hints, Row::ConfirmQuit],
        }
    }
}

/// Every row, page by page.
pub const ROWS: [Row; 33] = [
    Row::Video,
    Row::Fullscreen,
    Row::Scaling,
    Row::Aspect,
    Row::Smoothing,
    Row::Crt,
    Row::Facing,
    Row::Sound,
    Row::MasterVol,
    Row::SfxVol,
    Row::Footsteps,
    Row::Music,
    Row::MusicVol,
    Row::Turbo,
    Row::Delay,
    Row::SpaceSpeed,
    Row::Food,
    Row::AutoSave,
    Row::ThiefSteal,
    Row::Repeat,
    Row::RepeatDelay,
    Row::RepeatRate,
    Row::Gamepad,
    Row::Keys,
    Row::GodMode,
    Row::Slots,
    Row::Log,
    Row::Automap,
    Row::Minimap,
    Row::CharSheet,
    Row::Help,
    Row::Hints,
    Row::ConfirmQuit,
];

/// Where the values start: one blank after the longest label.
const VALUE_COL: u8 = 18;
/// The text width the menu uses (columns 2..=37).
const WIDTH: usize = 36;

const HEAD: u8 = 2;
const LABEL: u8 = 0;
const VALUE: u8 = 2;
const SELECTED: u8 = 4;
const NOTE: u8 = 6;

impl Row {
    pub fn label(self) -> &'static str {
        match self {
            Row::Video => "Video",
            Row::Fullscreen => "Fullscreen",
            Row::Scaling => "Scaling",
            Row::Aspect => "Aspect",
            Row::Smoothing => "Smoothing",
            Row::Crt => "CRT filter",
            Row::Facing => "Vehicle turn",
            Row::Sound => "Sound",
            Row::MasterVol => "Master vol",
            Row::SfxVol => "Effects vol",
            Row::Footsteps => "Footsteps",
            Row::Music => "Music",
            Row::MusicVol => "Music volume",
            Row::Turbo => "Turbo",
            Row::Delay => "Msg delay",
            Row::SpaceSpeed => "Space speed",
            Row::Food => "Food use",
            Row::AutoSave => "Auto-save",
            Row::ThiefSteal => "Thief steals",
            Row::Repeat => "Arrow repeat",
            Row::RepeatDelay => "Repeat delay",
            Row::RepeatRate => "Repeat rate",
            Row::Gamepad => "Gamepad",
            Row::Keys => "Keys",
            Row::GodMode => "God mode",
            Row::Slots => "Save slots",
            Row::Log => "Message log",
            Row::Automap => "Dungeon map",
            Row::Minimap => "World map",
            Row::CharSheet => "Character",
            Row::Help => "Help screen",
            Row::Hints => "Hints",
            Row::ConfirmQuit => "Confirm quit",
        }
    }

    /// One line on what the setting does (at most two lines of the menu).
    pub fn describe(self) -> &'static str {
        match self {
            Row::Video => "The display: CGA, EGA, or the 32x32 enhanced pack over EGA.",
            Row::Fullscreen => "Fill the whole screen (also Alt+Enter).",
            Row::Scaling => "Whole pixels stay the same size; Fill or Stretch uses the window.",
            Row::Aspect => "Square pixels are the original 8:5; 4:3 is CRT aspect correction.",
            Row::Smoothing => "How the enlarged picture is smoothed.",
            Row::Crt => "Scanlines and a slight glow after smoothing (never in --screenshot).",
            Row::Facing => "They face the last east or west move. Parked craft keep it.",
            Row::Sound => "Effects: beeps, enhanced sounds or silence. Not music.",
            Row::MasterVol => "Loudness of everything, in per cent.",
            Row::SfxVol => "Loudness of the beeps and enhanced sounds, in per cent.",
            Row::Footsteps => "Steps, doors and boarding in the enhanced sounds.",
            Row::Music => "Our own music for each area, separate from the beeps.",
            Row::MusicVol => "How loud the music is (off is the Music row).",
            Row::Turbo => "Every timed wait runs four times as fast (also F4).",
            Row::Delay => "Text-only waits: warps, sleep and the ending's text.",
            Row::SpaceSpeed => "Space frames wait half as long.",
            Row::Food => "How fast food runs out: full, half or none (a rule change).",
            Row::AutoSave => "Writes PLAYER.U2-auto after a time door or landing. Q is not touched.",
            Row::ThiefSteal => "Off: thieves and gremlins take nothing. On is the original.",
            Row::Repeat => "Held arrows (and the pad) repeat at the rate below.",
            Row::RepeatDelay => "How long a held arrow waits before it repeats.",
            Row::RepeatRate => "Steps a second; 0 is one step per command-loop pass.",
            Row::Gamepad => "SDL game controllers: the pad moves, A confirms, Start opens F1.",
            Row::Keys => "Enter opens the rebinding list. F-keys and Esc stay reserved.",
            Row::GodMode => "Testing cheat: Hits stay up; your hits kill at once.",
            Row::Slots => "F2 picks a slot; F5/F9 quicksave and quickload. Q is unchanged.",
            Row::Log => "PgUp shows the last messages (the window still holds four lines).",
            Row::Automap => "Tab below ground shows tiles you have walked.",
            Row::Minimap => "Tab outdoors or in a town shows a map of seen tiles.",
            Row::CharSheet => "Z and F6 show a combined, paged Ztats. Off: Z is the original.",
            Row::Help => "F3 shows a command reference, including the engine keys.",
            Row::Hints => "A short hint is added when a command is waiting for a key.",
            Row::ConfirmQuit => "Ask before Esc or closing the window. Off is the original.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Stay,
    /// A value changed (apply it and save the config).
    Changed,
    /// Enter on the Keys row: open the rebinding screen.
    Rebind,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsMenu {
    /// Index into [`Page::ALL`].
    pub page: usize,
    /// Index into the page's rows.
    pub row: usize,
    pub qol: Qol,
    pub video: VideoMode,
    /// Whether [`VideoMode::ALL`] can be loaded from the game files.
    pub avail: [bool; 2],
    /// The enhanced pack is present, so Enhanced can be offered on Video.
    pub enhanced_avail: bool,
}

impl OptionsMenu {
    pub fn new(qol: Qol) -> Self {
        Self::with_video(qol, VideoMode::Ega, [true, true])
    }

    pub fn with_video(qol: Qol, video: VideoMode, avail: [bool; 2]) -> Self {
        Self::with_display(qol, video, avail, true)
    }

    pub fn with_display(qol: Qol, video: VideoMode, avail: [bool; 2], enhanced_avail: bool) -> Self {
        OptionsMenu { page: 0, row: 0, qol, video, avail, enhanced_avail }
    }

    pub fn choice(&self) -> VideoChoice {
        VideoChoice::from_parts(self.qol.tileset == Tileset::Enhanced, self.video)
    }

    pub fn page(&self) -> Page {
        Page::ALL[self.page]
    }

    pub fn current(&self) -> Row {
        self.page().rows()[self.row]
    }

    /// Show `r`'s page with `r` chosen.
    pub fn select(&mut self, r: Row) {
        for (p, page) in Page::ALL.iter().enumerate() {
            if let Some(i) = page.rows().iter().position(|&x| x == r) {
                (self.page, self.row) = (p, i);
            }
        }
    }

    fn turn_page(&mut self, back: bool) {
        let n = Page::ALL.len();
        self.page = if back { (self.page + n - 1) % n } else { (self.page + 1) % n };
        self.row = 0;
    }

    /// Put `rows` back to the original game's values.
    pub fn reset(&mut self, rows: &[Row]) {
        let d = Qol::default();
        let q = &mut self.qol;
        for &r in rows {
            match r {
                // R turns Enhanced off but keeps CGA/EGA, as Ultima I does;
                // O restores EGA.
                Row::Video => q.tileset = Tileset::Original,
                Row::Fullscreen => q.fullscreen = d.fullscreen,
                Row::Scaling => q.scaling = d.scaling,
                Row::Aspect => q.aspect_4_3 = d.aspect_4_3,
                Row::Smoothing => q.smoothing = d.smoothing,
                Row::Crt => q.crt = d.crt,
                Row::Facing => q.vehicle_facing = d.vehicle_facing,
                Row::Sound => q.sound = d.sound,
                Row::MasterVol => q.master_volume = d.master_volume,
                Row::SfxVol => q.sfx_volume = d.sfx_volume,
                Row::Footsteps => q.footsteps = d.footsteps,
                Row::Music => q.music = d.music,
                Row::MusicVol => q.music_volume = d.music_volume,
                Row::Turbo => q.turbo = d.turbo,
                Row::Delay => q.message_delay = d.message_delay,
                Row::SpaceSpeed => q.fast_space = d.fast_space,
                Row::Food => q.food_use = d.food_use,
                Row::AutoSave => q.auto_save = d.auto_save,
                Row::ThiefSteal => q.thief_steal = d.thief_steal,
                Row::Repeat => q.repeat = d.repeat,
                Row::RepeatDelay => q.repeat_delay = d.repeat_delay,
                Row::RepeatRate => q.repeat_rate = d.repeat_rate,
                Row::Gamepad => q.gamepad = d.gamepad,
                Row::Keys => {}
                Row::GodMode => q.god_mode = d.god_mode,
                Row::Slots => q.slots = d.slots,
                Row::Log => q.log = d.log,
                Row::Automap => q.automap = d.automap,
                Row::Minimap => q.minimap = d.minimap,
                Row::CharSheet => q.charsheet = d.charsheet,
                Row::Help => q.help = d.help,
                Row::Hints => q.hints = d.hints,
                Row::ConfirmQuit => q.confirm_quit = d.confirm_quit,
            }
        }
    }

    /// The value shown for `r`.
    pub fn value(&self, r: Row) -> String {
        let q = &self.qol;
        let on_off = |b, on: &str, off: &str| if b { on } else { off }.to_string();
        let pct = |n: u8| if n == 0 { "Mute".into() } else { format!("{n}%") };
        match r {
            Row::Video => self.choice().label().into(),
            Row::Fullscreen => on_off(q.fullscreen, "On (Alt+Enter)", "Off (Alt+Enter)"),
            Row::Scaling => q.scaling.label().into(),
            Row::Aspect => if q.aspect_4_3 { "4:3" } else { "Square" }.into(),
            Row::Smoothing => match q.smoothing {
                Smoothing::Off => "Off",
                Smoothing::Linear => "Linear",
                Smoothing::PixelArt => "Pixel art",
            }
            .into(),
            Row::Crt => on_off(q.crt, "On", "Off"),
            Row::Facing => on_off(q.vehicle_facing, "On", "Off"),
            Row::Sound => q.sound.label().into(),
            Row::MasterVol => pct(q.master_volume),
            Row::SfxVol => pct(q.sfx_volume),
            Row::Footsteps if q.sound != SoundMode::Enhanced => on_off(q.footsteps, "On (enh. sound)", "Off"),
            Row::Footsteps => on_off(q.footsteps, "On", "Off"),
            Row::Music => on_off(q.music, "On", "Off"),
            Row::MusicVol => format!("{}%", q.music_volume),
            Row::Turbo => on_off(q.turbo, "On (F4)", "Off (F4)"),
            Row::Delay if q.message_delay == 100 => "Original".into(),
            Row::Delay if q.message_delay == 0 => "None".into(),
            Row::Delay => format!("{}%", q.message_delay),
            Row::SpaceSpeed => on_off(q.fast_space, "Fast", "Original"),
            Row::Food => q.food_use.label().into(),
            Row::AutoSave => on_off(q.auto_save, "On (doors/space)", "Off"),
            Row::ThiefSteal => on_off(q.thief_steal, "On", "Off"),
            Row::Repeat => on_off(q.repeat, "On", "Off"),
            Row::RepeatDelay => format!("{} ms", q.repeat_delay),
            Row::RepeatRate if q.repeat_rate == 0 => "Original".into(),
            Row::RepeatRate => format!("{}/s", q.repeat_rate),
            Row::Gamepad => on_off(q.gamepad, "On", "Off"),
            Row::Keys => "Enter to edit".into(),
            Row::GodMode => on_off(q.god_mode, "On", "Off"),
            Row::Slots => on_off(q.slots, "On (F2/F5/F9)", "Off"),
            Row::Log => on_off(q.log, "On (PgUp)", "Off"),
            Row::Automap => on_off(q.automap, "On (Tab)", "Off"),
            Row::Minimap => on_off(q.minimap, "On (Tab)", "Off"),
            Row::CharSheet => on_off(q.charsheet, "On (Z, F6)", "Off"),
            Row::Help => on_off(q.help, "On (F3)", "Off"),
            Row::Hints => on_off(q.hints, "On", "Off"),
            Row::ConfirmQuit => on_off(q.confirm_quit, "On", "Off"),
        }
    }

    fn choice_available(&self, c: VideoChoice) -> bool {
        match c {
            VideoChoice::Enhanced => self.enhanced_avail && self.avail[0],
            VideoChoice::Ega => self.avail[0],
            VideoChoice::Cga => self.avail[1],
        }
    }

    fn cycle_video(&mut self, back: bool) {
        let cur = self.choice();
        let mut i = VideoChoice::ALL.iter().position(|&v| v == cur).unwrap_or(1);
        for _ in 0..VideoChoice::ALL.len() {
            i = if back { (i + VideoChoice::ALL.len() - 1) % VideoChoice::ALL.len() } else { (i + 1) % VideoChoice::ALL.len() };
            let next = VideoChoice::ALL[i];
            if self.choice_available(next) {
                self.video = next.mode();
                self.qol.tileset = next.tileset();
                return;
            }
        }
    }

    pub fn key(&mut self, k: u8) -> MenuKey {
        let n = self.page().rows().len();
        match k {
            keys::UP => {
                self.row = (self.row + n - 1) % n;
                MenuKey::Stay
            }
            keys::DOWN => {
                self.row = (self.row + 1) % n;
                MenuKey::Stay
            }
            keys::TAB | keys::PGDN | b']' => {
                self.turn_page(false);
                MenuKey::Stay
            }
            keys::PGUP | b'[' => {
                self.turn_page(true);
                MenuKey::Stay
            }
            k if (b'1'..=b'9').contains(&k) && usize::from(k - b'1') < Page::ALL.len() => {
                (self.page, self.row) = (usize::from(k - b'1'), 0);
                MenuKey::Stay
            }
            b'r' | b'R' => {
                self.reset(self.page().rows());
                MenuKey::Changed
            }
            b'o' | b'O' => {
                self.reset(&ROWS);
                if self.avail[0] {
                    self.video = VideoMode::Ega;
                }
                MenuKey::Changed
            }
            keys::ENTER if self.current() == Row::Keys => MenuKey::Rebind,
            keys::LEFT | keys::RIGHT | b' ' => {
                let back = k == keys::LEFT;
                match self.current() {
                    Row::Video => self.cycle_video(back),
                    Row::Fullscreen => self.qol.fullscreen ^= true,
                    Row::Scaling => self.qol.scaling = qol::cycle(&Scaling::ALL, self.qol.scaling, back),
                    Row::Aspect => self.qol.aspect_4_3 ^= true,
                    Row::Smoothing => self.qol.smoothing = qol::cycle(&Smoothing::ALL, self.qol.smoothing, back),
                    Row::Crt => self.qol.crt ^= true,
                    Row::Facing => self.qol.vehicle_facing ^= true,
                    Row::Sound => self.qol.sound = qol::cycle(&SoundMode::ALL, self.qol.sound, back),
                    Row::MasterVol => Qol::cycle_volume(&mut self.qol.master_volume, back),
                    Row::SfxVol => Qol::cycle_volume(&mut self.qol.sfx_volume, back),
                    Row::Footsteps => self.qol.footsteps ^= true,
                    Row::Music => self.qol.music ^= true,
                    Row::MusicVol => Qol::cycle_music_volume(&mut self.qol.music_volume, back),
                    Row::Turbo => self.qol.turbo ^= true,
                    Row::Delay => self.qol.cycle_delay(back),
                    Row::SpaceSpeed => self.qol.fast_space ^= true,
                    Row::Food => self.qol.food_use = qol::cycle(&FoodUse::ALL, self.qol.food_use, back),
                    Row::AutoSave => self.qol.auto_save ^= true,
                    Row::ThiefSteal => self.qol.thief_steal ^= true,
                    Row::Repeat => self.qol.repeat ^= true,
                    Row::RepeatDelay => self.qol.cycle_repeat_delay(back),
                    Row::RepeatRate => self.qol.cycle_repeat_rate(back),
                    Row::Gamepad => self.qol.gamepad ^= true,
                    Row::Keys => return MenuKey::Rebind,
                    Row::GodMode => self.qol.god_mode ^= true,
                    Row::Slots => self.qol.slots ^= true,
                    Row::Log => self.qol.log ^= true,
                    Row::Automap => self.qol.automap ^= true,
                    Row::Minimap => self.qol.minimap ^= true,
                    Row::CharSheet => self.qol.charsheet ^= true,
                    Row::Help => self.qol.help ^= true,
                    Row::Hints => self.qol.hints ^= true,
                    Row::ConfirmQuit => self.qol.confirm_quit ^= true,
                }
                MenuKey::Changed
            }
            keys::ENTER | keys::ESC => MenuKey::Close,
            _ => MenuKey::Stay,
        }
    }

    /// The menu as a text screen (driver character calls on a cleared
    /// screen), for the same renderer as Z)tats.
    pub fn draw(&self) -> Vec<TextOp> {
        let mut w = TextWriter::new();
        w.right = 0x27;
        let at = |w: &mut TextWriter, col: u8, row: u8, s: &str, attr: u8| {
            w.at(col, row);
            w.attr = attr;
            w.text(s.as_bytes());
        };
        let center = |s: &str| 2 + (WIDTH.saturating_sub(s.len()) / 2) as u8;
        let title = "Options  (the game is paused)";
        at(&mut w, center(title), 1, title, HEAD);
        // Tabs on two lines, as Ultima I, so five pages fit.
        for (line, pages) in [(3u8, 0..3usize), (4, 3..Page::ALL.len())] {
            let text: Vec<String> = pages.clone().map(|i| format!("{} {}", i + 1, Page::ALL[i].label())).collect();
            if text.is_empty() {
                continue;
            }
            let width = text.iter().map(|s| s.len()).sum::<usize>() + 2 * (text.len() - 1);
            let mut col = center(&" ".repeat(width));
            for (i, s) in pages.zip(&text) {
                at(&mut w, col, line, s, if i == self.page { SELECTED } else { LABEL });
                col += s.len() as u8 + 2;
            }
        }
        let rows = self.page().rows();
        for (i, &r) in rows.iter().enumerate() {
            let row = 6 + i as u8;
            let sel = i == self.row;
            if sel {
                at(&mut w, 2, row, ">", SELECTED);
            }
            at(&mut w, 4, row, &format!("{}:", r.label()), LABEL);
            at(&mut w, VALUE_COL, row, &format!("<{}>", self.value(r)), if sel { SELECTED } else { VALUE });
        }
        let under = (6 + rows.len() as u8).min(17);
        for (i, l) in wrap(self.current().describe(), WIDTH).iter().take(2).enumerate() {
            at(&mut w, 2, under + i as u8, l, LABEL);
        }
        let help = [format!("Tab/1-{}: page  R: reset  O: all", Page::ALL.len()), "Arrows/Space: change  Esc: resume".into()];
        for (i, h) in help.iter().enumerate() {
            at(&mut w, center(h), (under + 3 + i as u8).min(22), h, HEAD);
        }
        for (i, h) in ["Engine options, not the original's.", "Every default is the original game."].iter().enumerate() {
            at(&mut w, center(h), 23 + i as u8, h, NOTE);
        }
        w.ops
    }
}

/// `s` in lines of at most `w` characters, broken at spaces.
pub fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split(' ') {
        let cur = out.last_mut().expect("one line");
        if !cur.is_empty() && cur.len() + 1 + word.len() > w {
            out.push(word.to_string());
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(m: &mut OptionsMenu, r: Row) -> &mut OptionsMenu {
        m.select(r);
        m
    }

    fn screen(ops: &[TextOp]) -> Vec<String> {
        let mut rows = vec![vec![b' '; 40]; 25];
        for op in ops {
            if let TextOp::Put { col, row, ch, .. } = *op {
                rows[row as usize][col as usize] = ch;
            }
        }
        rows.into_iter().map(|r| String::from_utf8(r).unwrap()).collect()
    }

    #[test]
    fn every_row_on_one_page_and_fits() {
        let all: Vec<Row> = Page::ALL.iter().flat_map(|p| p.rows().iter().copied()).collect();
        assert_eq!(all, ROWS.to_vec());
        assert_eq!(Page::ALL.len(), 5);
        for r in ROWS {
            assert!(4 + r.label().len() + 1 < VALUE_COL as usize, "{r:?} label too long for column {VALUE_COL}");
            assert!(wrap(r.describe(), WIDTH).len() <= 2, "{r:?} describes in two lines");
        }
        // Eight Interface rows + description still sit above the footer.
        assert!(6 + Page::Interface.rows().len() + 2 <= 22);
        let help1 = format!("Tab/1-{}: page  R: reset  O: all", Page::ALL.len());
        let help2 = "Arrows/Space: change  Esc: resume";
        assert!(help1.len() <= WIDTH && help2.len() <= WIDTH, "footer {help1:?} / {help2:?}");
    }

    #[test]
    fn opens_at_the_defaults_and_toggles() {
        let mut m = OptionsMenu::new(Qol::default());
        assert_eq!((m.page(), m.current()), (Page::Video, Row::Video));
        assert_eq!(m.value(Row::Video), "EGA");
        assert_eq!(m.key(keys::RIGHT), MenuKey::Changed);
        assert_eq!((m.video, m.qol.tileset, m.value(Row::Video).as_str()), (VideoMode::Cga, Tileset::Original, "CGA"));
        m.key(keys::RIGHT);
        assert_eq!((m.video, m.qol.tileset, m.value(Row::Video).as_str()), (VideoMode::Ega, Tileset::Enhanced, "Enhanced"));
        m.key(keys::RIGHT);
        assert_eq!((m.video, m.qol.tileset, m.value(Row::Video).as_str()), (VideoMode::Ega, Tileset::Original, "EGA"));
        m.key(keys::RIGHT);
        assert_eq!(m.video, VideoMode::Cga);
        m.key(keys::DOWN);
        assert_eq!(m.current(), Row::Fullscreen);
        m.key(b' ');
        assert!(m.qol.fullscreen && m.value(Row::Fullscreen) == "On (Alt+Enter)");
        at(&mut m, Row::Scaling).key(keys::RIGHT);
        assert_eq!(m.qol.scaling, Scaling::Fill);
        m.key(keys::RIGHT);
        assert_eq!(m.qol.scaling, Scaling::Stretch);
        at(&mut m, Row::Aspect).key(keys::RIGHT);
        assert!(m.qol.aspect_4_3 && m.value(Row::Aspect) == "4:3");
        at(&mut m, Row::Smoothing).key(keys::RIGHT);
        assert_eq!((m.qol.smoothing, m.value(Row::Smoothing).as_str()), (Smoothing::Linear, "Linear"));
        m.key(keys::RIGHT);
        assert_eq!(m.value(Row::Smoothing), "Pixel art");
        m.key(keys::RIGHT);
        assert_eq!(m.qol.smoothing, Smoothing::Off);
        m.key(keys::LEFT);
        assert_eq!(m.qol.smoothing, Smoothing::PixelArt);
        at(&mut m, Row::Crt).key(keys::RIGHT);
        assert!(m.qol.crt && m.value(Row::Crt) == "On");
        at(&mut m, Row::Facing);
        assert_eq!(m.value(Row::Facing), "On");
        m.key(keys::RIGHT);
        assert!(!m.qol.vehicle_facing && m.value(Row::Facing) == "Off");
        at(&mut m, Row::Video).key(keys::RIGHT); // CGA -> Enhanced
        assert_eq!((m.qol.tileset, m.value(Row::Video).as_str()), (Tileset::Enhanced, "Enhanced"));
        m.key(b'r');
        assert!(
            !m.qol.fullscreen && m.qol.scaling == Scaling::Whole && !m.qol.aspect_4_3 && m.qol.smoothing == Smoothing::Off && !m.qol.crt && m.qol.vehicle_facing && m.qol.tileset == Tileset::Original,
            "R resets the Video page's window rows and turns Enhanced off"
        );
        assert_eq!(m.video, VideoMode::Ega, "R on Enhanced leaves the EGA base");
        at(&mut m, Row::Video).key(keys::RIGHT);
        assert_eq!(m.video, VideoMode::Cga);
        m.key(b'r');
        assert_eq!((m.video, m.qol.tileset), (VideoMode::Cga, Tileset::Original), "R keeps CGA");
        m.key(b'2');
        assert_eq!((m.page(), m.current()), (Page::Sound, Row::Sound));
        assert_eq!(m.value(Row::Sound), "Original");
        assert_eq!(m.qol.sound, SoundMode::Original, "the default is the original");
        m.key(keys::RIGHT);
        assert_eq!((m.qol.sound, m.value(Row::Sound).as_str()), (SoundMode::Enhanced, "Enhanced"));
        m.key(keys::RIGHT);
        assert_eq!((m.qol.sound, m.value(Row::Sound).as_str()), (SoundMode::Mute, "Mute"));
        m.key(keys::RIGHT);
        assert_eq!(m.qol.sound, SoundMode::Original, "one row cycles Original / Enhanced / Mute");
        m.key(keys::LEFT);
        assert_eq!(m.qol.sound, SoundMode::Mute);
        assert_eq!(m.value(Row::Footsteps), "On (enh. sound)");
        at(&mut m, Row::Footsteps).key(b' ');
        assert!(!m.qol.footsteps && m.value(Row::Footsteps) == "Off");
        m.key(b' ');
        at(&mut m, Row::MasterVol).key(keys::LEFT);
        assert_eq!(m.qol.master_volume, 75);
        assert_eq!(m.value(Row::Music), "Off");
        assert_eq!(m.value(Row::MusicVol), "50%");
        at(&mut m, Row::Music).key(keys::RIGHT);
        assert!(m.qol.music && m.value(Row::Music) == "On");
        at(&mut m, Row::MusicVol).key(keys::RIGHT);
        assert_eq!(m.qol.music_volume, 60);
        m.key(b'3');
        assert_eq!((m.page(), m.current()), (Page::Gameplay, Row::Turbo));
        m.key(b' ');
        assert!(m.qol.turbo && m.value(Row::Turbo) == "On (F4)");
        at(&mut m, Row::Delay).key(keys::RIGHT);
        assert_eq!((m.qol.message_delay, m.value(Row::Delay)), (50, "50%".to_string()));
        at(&mut m, Row::SpaceSpeed).key(b' ');
        assert!(m.qol.fast_space && m.value(Row::SpaceSpeed) == "Fast");
        at(&mut m, Row::Food).key(keys::RIGHT);
        assert_eq!(m.qol.food_use, FoodUse::Half);
        m.key(b'r');
        assert!(!m.qol.turbo && m.qol.message_delay == 100 && !m.qol.fast_space && m.qol.food_use == FoodUse::Original && !m.qol.auto_save && m.qol.thief_steal, "R resets Gameplay");
        at(&mut m, Row::ThiefSteal);
        assert_eq!(m.value(Row::ThiefSteal), "On");
        m.key(keys::RIGHT);
        assert!(!m.qol.thief_steal && m.value(Row::ThiefSteal) == "Off");
        m.key(b'r');
        assert!(m.qol.thief_steal, "R restores Thief steals to On");
        assert_eq!(m.qol.sound, SoundMode::Mute, "other pages kept");
        m.key(b'4');
        assert_eq!(m.page(), Page::Controls);
        at(&mut m, Row::Keys);
        assert_eq!(m.key(keys::ENTER), MenuKey::Rebind);
        at(&mut m, Row::GodMode).key(keys::RIGHT);
        assert!(m.qol.god_mode);
        m.key(b'5');
        assert_eq!((m.page(), m.current()), (Page::Interface, Row::Slots));
        assert_eq!(m.value(Row::Slots), "On (F2/F5/F9)");
        m.key(keys::RIGHT);
        assert!(!m.qol.slots);
        at(&mut m, Row::ConfirmQuit);
        assert_eq!(m.value(Row::ConfirmQuit), "Off");
        m.key(keys::RIGHT);
        assert!(m.qol.confirm_quit);
        m.key(b'O');
        assert_eq!(m.qol, Qol::default());
        assert_eq!(m.video, VideoMode::Ega);
        assert_eq!(m.key(keys::ENTER), MenuKey::Close);
        assert_eq!(m.key(keys::ESC), MenuKey::Close);
        assert_eq!(m.key(b'q'), MenuKey::Stay);
    }

    #[test]
    fn pages_turn_and_wrap() {
        let mut m = OptionsMenu::new(Qol::default());
        m.key(keys::UP);
        assert_eq!(m.current(), Row::Facing, "up wraps within the Video page");
        m.key(keys::PGUP);
        assert_eq!((m.page(), m.row), (Page::Interface, 0));
        m.key(b']');
        assert_eq!(m.page(), Page::Video);
        m.key(b'2');
        assert_eq!(m.page(), Page::Sound);
        m.key(b'5');
        assert_eq!(m.page(), Page::Interface);
        m.key(b'6');
        assert_eq!(m.page(), Page::Interface, "no sixth page");
        m.key(b'1');
        assert_eq!(m.page(), Page::Video);
    }

    #[test]
    fn drawn_as_a_text_screen() {
        let m = OptionsMenu::new(Qol::default());
        let ops = m.draw();
        let s = screen(&ops);
        assert!(s[1].contains("Options"));
        assert!(s[3].contains("1 Video") && s[3].contains("2 Sound") && s[3].contains("3 Gameplay"));
        assert!(s[4].contains("4 Controls") && s[4].contains("5 Interface"));
        assert!(s[6].contains("Video:") && s[6].contains("<EGA>") && s[6].contains('>'));
        assert!(s[7].contains("Fullscreen:") && s[7].contains("<Off (Alt+Enter)>"));
        assert!(s[8].contains("Scaling:") && s[8].contains("<Whole pixels>"));
        assert!(s[9].contains("Aspect:") && s[9].contains("<Square>"));
        assert!(s[10].contains("Smoothing:") && s[10].contains("<Off>"));
        assert!(s[11].contains("CRT filter:") && s[11].contains("<Off>"));
        assert!(!s.iter().any(|l| l.contains("Tiles:")), "Tiles is folded into Video");
        assert!(ops.iter().all(|o| matches!(o, TextOp::Put { col, row, .. } if *col < 40 && *row < 25)), "no scroll, all on screen");
        let mut m = m;
        m.key(b'3');
        let s = screen(&m.draw());
        assert!(s[6].contains("Turbo:") && s[6].contains("<Off (F4)>"));
        assert!(s[7].contains("Msg delay:") && s[7].contains("<Original>"));
        assert!(s[8].contains("Space speed:") && s[8].contains("<Original>"));
        m.key(b'5');
        let s = screen(&m.draw());
        assert!(s[6].contains("Save slots:") && s[6].contains("<On (F2/F5/F9)>"));
        assert!(s[13].contains("Confirm quit:") && s[13].contains("<Off>"));
        assert!(!s.iter().any(|l| l.contains("Message text")), "Message text is not a menu row; Enhanced video selects it");
    }

    /// When `U2_ENH_PORT_DIR` is set, write a PNG of each F1 page (and a CRT
    /// sample) for the enhancement-port screenshots.
    #[test]
    fn write_enh_port_frames_when_asked() {
        let Ok(dir) = std::env::var("U2_ENH_PORT_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        use crate::font8x8::FONT8X8;
        use crate::palette::EGA_PALETTE;
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let mut m = OptionsMenu::new(Qol::default());
        for (i, name) in ["video", "sound", "gameplay", "controls", "interface"].iter().enumerate() {
            m.page = i;
            m.row = 0;
            write_ops_png(&dir.join(format!("f1-{name}.png")), &m.draw(), &colours, &FONT8X8, &EGA_PALETTE);
        }
        // The merged Video row at each choice, for F1 documentation shots.
        m.page = 0;
        m.row = 0;
        write_ops_png(&dir.join("f1-video-ega.png"), &m.draw(), &colours, &FONT8X8, &EGA_PALETTE);
        m.key(keys::RIGHT);
        write_ops_png(&dir.join("f1-video-cga.png"), &m.draw(), &colours, &FONT8X8, &EGA_PALETTE);
        m.key(keys::RIGHT);
        write_ops_png(&dir.join("f1-video-enhanced.png"), &m.draw(), &colours, &FONT8X8, &EGA_PALETTE);
        m.key(b'o');
        // Sample of the CRT filter on a 32x20 white-on-black block.
        let mut rgb = vec![0u8; 32 * 20 * 3];
        for y in 4..16 {
            for x in 8..24 {
                rgb[(y * 32 + x) * 3..((y * 32 + x) * 3 + 3)].copy_from_slice(&[180u8, 220, 255]);
            }
        }
        let out = crate::qol::crt(&rgb, 32, 20, 3);
        write_rgb_png(&dir.join("crt-filter-sample.png"), 32 * 3, 20 * 3, &out);
        // Other engine screens.
        write_ops_png(&dir.join("help-f3.png"), &crate::aids::help_screen(), &colours, &FONT8X8, &EGA_PALETTE);
        write_ops_png(&dir.join("message-log.png"), &crate::msglog::MsgLog::default().draw(), &colours, &FONT8X8, &EGA_PALETTE);
        let b = crate::bindings::Bindings::default();
        write_ops_png(&dir.join("keys-rebind.png"), &crate::aids::rebind_screen(&b, 0, false), &colours, &FONT8X8, &EGA_PALETTE);
        // Confirm-quit prompt (same text as the host overlay).
        let mut w = crate::text::TextWriter::new();
        w.right = 0x27;
        w.at(4, 10);
        w.attr = 2;
        w.text(b"Quit the game?  Y / N");
        w.at(6, 12);
        w.attr = 0;
        w.text(b"(Esc is No. The game is paused.)");
        write_ops_png(&dir.join("confirm-quit.png"), &w.ops, &colours, &FONT8X8, &EGA_PALETTE);
        // Character sheet from a temporary copy of the official FILE, if present.
        let official = std::path::Path::new("/workspace/u2-reference/playthrough/runs/run1/checkpoints/11-str-99/PLAYER");
        if let Ok(bytes) = std::fs::read(official) {
            if let Ok(p) = crate::save::PlayerRecord::parse(&bytes) {
                let map = crate::map::MapId::parse("MAPX00").unwrap();
                write_ops_png(&dir.join("character-f6.png"), &crate::aids::legacy_character_screen(&p, map, "Foot"), &colours, &FONT8X8, &EGA_PALETTE);
            }
        }
        // Slot picker against an empty temporary game folder (never the official dir).
        let root = std::env::temp_dir().join(format!("u2-enh-port-slots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        if let Ok(g) = crate::gamedir::GameDir::new(&root) {
            write_ops_png(&dir.join("slots-f2.png"), &crate::aids::slot_screen(&g, 0), &colours, &FONT8X8, &EGA_PALETTE);
        }
        let _ = std::fs::remove_dir_all(&root);
        // Optional play-frame CRT compare: U2_ENH_PORT_PLAY_PNG is a 320x200 RGB PNG.
        if let Ok(src) = std::env::var("U2_ENH_PORT_PLAY_PNG") {
            if let Ok((w, h, rgb)) = read_rgb_png(std::path::Path::new(&src)) {
                write_rgb_png(&dir.join("ega-play-crt-off.png"), w, h, &rgb);
                let on = crate::qol::crt(&rgb, w as usize, h as usize, 3);
                write_rgb_png(&dir.join("ega-play-crt-on.png"), w * 3, h * 3, &on);
            }
        }
    }

    fn write_ops_png(path: &std::path::Path, ops: &[TextOp], colours: &[u8; 8], font: &crate::font8x8::Font, palette: &[[u8; 3]; 16]) {
        use crate::text::render_into_with;
        let mut idx = vec![0u8; 320 * 200];
        render_into_with(ops, colours, &mut idx, font);
        let mut rgb = vec![0u8; 320 * 200 * 3];
        for (i, &v) in idx.iter().enumerate() {
            rgb[i * 3..i * 3 + 3].copy_from_slice(&palette[v as usize & 15]);
        }
        write_rgb_png(path, 320, 200, &rgb);
    }

    fn write_rgb_png(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
        let f = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(rgb).unwrap();
    }

    fn read_rgb_png(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let dec = png::Decoder::new(f);
        let mut reader = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(info.buffer_size());
        if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
            return Err(format!("expected 8-bit RGB, got {:?} {:?}", info.color_type, info.bit_depth));
        }
        Ok((info.width, info.height, buf))
    }
}
