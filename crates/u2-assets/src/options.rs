//! The options menu (F1, a key the original never reads), modelled on the
//! Ultima I engine's: pages of settings switched while the game waits,
//! drawn as the original's own 40x25 text screen (the one Z)tats uses) so
//! it never breaks the faithful look. The front end runs it with the game
//! paused: no turn passes and timed waits resume where they were.

use crate::gamedir::VideoMode;
use crate::qol::{self, FoodUse, Qol, Scaling, Smoothing};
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
    Food,
    GodMode,
    Turbo,
    Delay,
}

/// The menu's pages (tabs), in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Video,
    Gameplay,
    Speed,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Video, Page::Gameplay, Page::Speed];

    pub fn label(self) -> &'static str {
        match self {
            Page::Video => "Video",
            Page::Gameplay => "Gameplay",
            Page::Speed => "Speed",
        }
    }

    /// The page's rows, top to bottom.
    pub fn rows(self) -> &'static [Row] {
        match self {
            Page::Video => &[Row::Video, Row::Fullscreen, Row::Scaling, Row::Aspect, Row::Smoothing],
            Page::Gameplay => &[Row::Food, Row::GodMode],
            Page::Speed => &[Row::Turbo, Row::Delay],
        }
    }
}

/// Every row, page by page.
pub const ROWS: [Row; 9] = [Row::Video, Row::Fullscreen, Row::Scaling, Row::Aspect, Row::Smoothing, Row::Food, Row::GodMode, Row::Turbo, Row::Delay];

/// Where the values start: one blank after the longest label.
const VALUE_COL: u8 = 16;
/// The text width the menu uses (columns 2..=37).
const WIDTH: usize = 36;

/// Text attributes (the driver's text colour table, SPEC §28): the
/// headings, the labels, the selected value and the notes.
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
            Row::Food => "Food use",
            Row::GodMode => "God mode",
            Row::Turbo => "Turbo",
            Row::Delay => "Msg delay",
        }
    }

    /// One line on what the setting does (at most two lines of the menu).
    pub fn describe(self) -> &'static str {
        match self {
            Row::Video => "The display: the original's EGA (16 colours) or CGA (4 colours).",
            Row::Fullscreen => "Fill the whole screen (also Alt+Enter).",
            Row::Scaling => "Whole pixels stay the same size; Fill or Stretch uses the window.",
            Row::Aspect => "Square pixels are the original 8:5; 4:3 is CRT aspect correction.",
            Row::Smoothing => "How the enlarged picture is smoothed.",
            Row::Food => "How fast food runs out: full, half or none (a rule change).",
            Row::GodMode => "Testing cheat: Hits stay up; your hits kill at once.",
            Row::Turbo => "Every timed wait runs four times as fast (also F4).",
            Row::Delay => "Text-only waits: warps, sleep and the ending's text.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Stay,
    /// A value changed (apply it and save the config).
    Changed,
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
}

impl OptionsMenu {
    pub fn new(qol: Qol) -> Self {
        Self::with_video(qol, VideoMode::Ega, [true, true])
    }

    pub fn with_video(qol: Qol, video: VideoMode, avail: [bool; 2]) -> Self {
        OptionsMenu { page: 0, row: 0, qol, video, avail }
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
                // Reset keeps the chosen display, as Ultima I does; EGA is
                // restored only by O or by changing the row.
                Row::Video => {}
                Row::Fullscreen => q.fullscreen = d.fullscreen,
                Row::Scaling => q.scaling = d.scaling,
                Row::Aspect => q.aspect_4_3 = d.aspect_4_3,
                Row::Smoothing => q.smoothing = d.smoothing,
                Row::Food => q.food_use = d.food_use,
                Row::GodMode => q.god_mode = d.god_mode,
                Row::Turbo => q.turbo = d.turbo,
                Row::Delay => q.message_delay = d.message_delay,
            }
        }
    }

    /// The value shown for `r`.
    pub fn value(&self, r: Row) -> String {
        let q = &self.qol;
        match r {
            Row::Video => self.video.label().into(),
            Row::Fullscreen => if q.fullscreen { "On (Alt+Enter)" } else { "Off (Alt+Enter)" }.into(),
            Row::Scaling => q.scaling.label().into(),
            Row::Aspect => if q.aspect_4_3 { "4:3" } else { "Square" }.into(),
            Row::Smoothing => match q.smoothing {
                Smoothing::Off => "Off",
                Smoothing::Linear => "Linear",
                Smoothing::PixelArt => "Pixel art",
            }
            .into(),
            Row::Food => q.food_use.label().into(),
            Row::GodMode => if q.god_mode { "On" } else { "Off" }.into(),
            Row::Turbo => if q.turbo { "On (F4)" } else { "Off (F4)" }.into(),
            Row::Delay if q.message_delay == 100 => "Original".into(),
            Row::Delay if q.message_delay == 0 => "None".into(),
            Row::Delay => format!("{}%", q.message_delay),
        }
    }

    fn cycle_video(&mut self, back: bool) {
        let mut i = VideoMode::ALL.iter().position(|&v| v == self.video).unwrap_or(0);
        for _ in 0..VideoMode::ALL.len() {
            i = if back { (i + VideoMode::ALL.len() - 1) % VideoMode::ALL.len() } else { (i + 1) % VideoMode::ALL.len() };
            if self.avail[i] {
                self.video = VideoMode::ALL[i];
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
            keys::LEFT | keys::RIGHT | b' ' => {
                let back = k == keys::LEFT;
                let cur = self.current();
                match cur {
                    Row::Video => self.cycle_video(back),
                    Row::Fullscreen => self.qol.fullscreen ^= true,
                    Row::Scaling => self.qol.scaling = qol::cycle(&Scaling::ALL, self.qol.scaling, back),
                    Row::Aspect => self.qol.aspect_4_3 ^= true,
                    Row::Smoothing => self.qol.smoothing = qol::cycle(&Smoothing::ALL, self.qol.smoothing, back),
                    Row::Food => self.qol.food_use = qol::cycle(&FoodUse::ALL, self.qol.food_use, back),
                    Row::GodMode => self.qol.god_mode ^= true,
                    Row::Turbo => self.qol.turbo ^= true,
                    Row::Delay => self.qol.cycle_delay(back),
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
        // The tabs; the page shown in the selected colour.
        let tabs: Vec<String> = Page::ALL.iter().enumerate().map(|(i, p)| format!("{} {}", i + 1, p.label())).collect();
        let width = tabs.iter().map(|s| s.len()).sum::<usize>() + 3 * (tabs.len() - 1);
        let mut col = center(&" ".repeat(width));
        for (i, s) in tabs.iter().enumerate() {
            at(&mut w, col, 3, s, if i == self.page { SELECTED } else { LABEL });
            col += s.len() as u8 + 3;
        }
        let rows = self.page().rows();
        for (i, &r) in rows.iter().enumerate() {
            let row = 5 + 2 * i as u8;
            let sel = i == self.row;
            if sel {
                at(&mut w, 2, row, ">", SELECTED);
            }
            at(&mut w, 4, row, &format!("{}:", r.label()), LABEL);
            at(&mut w, VALUE_COL, row, &format!("<{}>", self.value(r)), if sel { SELECTED } else { VALUE });
        }
        // Five Video rows still leave two lines for the description before the help at row 17.
        let under = (6 + 2 * rows.len() as u8).min(15);
        for (i, l) in wrap(self.current().describe(), WIDTH).iter().take(2).enumerate() {
            at(&mut w, 2, under + i as u8, l, LABEL);
        }
        let help = [format!("Tab/1-{}: page  R: reset  O: all", Page::ALL.len()), "Arrows/Space: change".into(), "F1, Enter or Esc: resume".into()];
        for (i, h) in help.iter().enumerate() {
            at(&mut w, center(h), 17 + i as u8, h, HEAD);
        }
        for (i, h) in ["Engine options, not the original's.", "Every default is the original game."].iter().enumerate() {
            at(&mut w, center(h), 21 + i as u8, h, NOTE);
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
        for r in ROWS {
            assert!(4 + r.label().len() + 1 < VALUE_COL as usize, "{r:?}");
            assert!(wrap(r.describe(), WIDTH).len() <= 2, "{r:?} describes in two lines");
        }
    }

    #[test]
    fn opens_at_the_defaults_and_toggles() {
        let mut m = OptionsMenu::new(Qol::default());
        assert_eq!((m.page(), m.current()), (Page::Video, Row::Video));
        assert_eq!(m.value(Row::Video), "EGA");
        assert_eq!(m.key(keys::RIGHT), MenuKey::Changed);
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
        m.key(b'r');
        assert!(!m.qol.fullscreen && m.qol.scaling == Scaling::Whole && !m.qol.aspect_4_3 && m.qol.smoothing == Smoothing::Off, "R resets the Video page's window rows");
        assert_eq!(m.video, VideoMode::Cga, "R keeps the chosen display");
        m.key(b'2');
        assert_eq!((m.page(), m.current()), (Page::Gameplay, Row::Food));
        assert_eq!(m.value(Row::Food), "Full");
        assert_eq!(m.key(keys::RIGHT), MenuKey::Changed);
        assert_eq!(m.qol.food_use, FoodUse::Half);
        m.key(b' ');
        assert_eq!(m.qol.food_use, FoodUse::Off);
        m.key(keys::LEFT);
        assert_eq!(m.qol.food_use, FoodUse::Half);
        m.key(keys::DOWN);
        assert_eq!(m.current(), Row::GodMode);
        m.key(keys::RIGHT);
        assert!(m.qol.god_mode);
        assert_eq!(m.key(keys::TAB), MenuKey::Stay);
        assert_eq!((m.page(), m.current()), (Page::Speed, Row::Turbo));
        m.key(b' ');
        assert!(m.qol.turbo && m.value(Row::Turbo) == "On (F4)");
        at(&mut m, Row::Delay).key(keys::RIGHT);
        assert_eq!((m.qol.message_delay, m.value(Row::Delay)), (50, "50%".to_string()));
        m.key(keys::LEFT);
        m.key(keys::LEFT);
        assert_eq!(m.value(Row::Delay), "None");
        m.key(b'r');
        assert!(!m.qol.turbo && m.qol.message_delay == 100, "R resets the Speed page");
        assert!(m.qol.god_mode, "other pages kept");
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
        assert_eq!(m.current(), Row::Smoothing, "up wraps within the Video page");
        m.key(keys::PGUP);
        assert_eq!((m.page(), m.row), (Page::Speed, 0));
        m.key(b']');
        assert_eq!(m.page(), Page::Video);
        m.key(b'2');
        assert_eq!(m.page(), Page::Gameplay);
        m.key(b'3');
        assert_eq!(m.page(), Page::Speed);
        m.key(b'4');
        assert_eq!(m.page(), Page::Speed, "no fourth page");
        m.key(b'1');
        assert_eq!(m.page(), Page::Video);
    }

    #[test]
    fn drawn_as_a_text_screen() {
        let m = OptionsMenu::new(Qol::default());
        let ops = m.draw();
        let s = screen(&ops);
        assert!(s[1].contains("Options"));
        assert!(s[3].contains("1 Video") && s[3].contains("2 Gameplay") && s[3].contains("3 Speed"));
        assert!(s[5].contains("Video:") && s[5].contains("<EGA>") && s[5].contains('>'));
        assert!(s[7].contains("Fullscreen:") && s[7].contains("<Off (Alt+Enter)>"));
        assert!(s[9].contains("Scaling:") && s[9].contains("<Whole pixels>"));
        assert!(s[11].contains("Aspect:") && s[11].contains("<Square>"));
        assert!(s[13].contains("Smoothing:") && s[13].contains("<Off>"));
        assert!(s[15].contains("The display:"));
        assert!(s[22].contains("default is the original"));
        assert!(ops.iter().all(|o| matches!(o, TextOp::Put { col, row, .. } if *col < 40 && *row < 25)), "no scroll, all on screen");
        let mut m = m;
        m.key(b'2');
        let s = screen(&m.draw());
        assert!(s[5].contains("Food use:") && s[5].contains("<Full>"));
        m.key(b'3');
        let s = screen(&m.draw());
        assert!(s[5].contains("Turbo:") && s[5].contains("<Off (F4)>"));
        assert!(s[7].contains("Msg delay:") && s[7].contains("<Original>"));
    }
}
