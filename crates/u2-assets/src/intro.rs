//! Start-up intro, title banner and D)emonstration (SPEC §10, §23).
//!
//! Every visible string is read from the user's own `ULTIMAII.EXE` at run
//! time. Pictures are loaded from the user's game files (EGA if present,
//! otherwise CGA) and are never packaged with the engine.

use crate::error::{AssetError, Result};
use crate::generation::Screen;
use crate::text::TextOp;

/// File offsets of the inline intro, title-banner and demonstration strings.
pub mod off {
    pub const ORIGIN: usize = 0x034E;
    pub const PRESENTS: usize = 0x0361;
    pub const PART: usize = 0x0390;
    pub const BEST: usize = 0x03A4;
    pub const FANTASY: usize = 0x03C7;
    pub const BY: usize = 0x03ED;
    pub const ULTIMA: usize = 0x0453;
    pub const REVENGE: usize = 0x046A;
    pub const OF_THE: usize = 0x047F;
    pub const ENCHANTRESS: usize = 0x0494;
    pub const COPYRIGHT: usize = 0x04AD;
    pub const AND_ORIGIN: usize = 0x04D8;
    /// Six demonstration slides, each with two caption lines (rows 23 and 24).
    pub const DEMO: [[usize; 2]; 6] = [[0x05D8, 0x0606], [0x0652, 0x0685], [0x06CF, 0x06FE], [0x073F, 0x0772], [0x07BC, 0x07EC], [0x083A, 0x086C]];
}

/// Picture stems in demonstration order (PICOUT … PICMIN). The dragon shown
/// after the text slides is `PICDRA`.
pub const DEMO_STEMS: [&str; 6] = ["PICOUT", "PICTWN", "PICCAS", "PICDNG", "PICSPA", "PICMIN"];
pub const DRAGON_STEM: &str = "PICDRA";

/// One 0x4B96 wait: int 21h AH=2C's hundredths change only on a BIOS tick
/// (~54.9 ms), not every 10 ms. Wall-clock vs DOSBox-X (U2.CFG byte 2 = 1)
/// matches `BIOS_TICK` at both cycles=auto and cycles=8000.
pub const TICK: std::time::Duration = crate::cadence::BIOS_TICK;
/// 0x888: DX = 0x60 ticks between the text slides (and before the dragon).
pub const INTRO_TICKS: u32 = 0x60;
/// 0x88F: DX = 0xA0 ticks on each demonstration picture.
pub const DEMO_TICKS: u32 = 0xA0;

/// A line of intro, title-banner or demonstration text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub row: u8,
    pub col: u8,
    pub attr: u8,
    pub text: Vec<u8>,
}

/// Strings copied from the user's EXE.
#[derive(Clone, Debug)]
pub struct IntroTexts {
    pub origin: Vec<u8>,
    pub presents: Vec<u8>,
    pub part: Vec<u8>,
    pub best: Vec<u8>,
    pub fantasy: Vec<u8>,
    pub by: Vec<u8>,
    pub ultima: Vec<u8>,
    pub revenge: Vec<u8>,
    pub of_the: Vec<u8>,
    pub enchantress: Vec<u8>,
    pub copyright: Vec<u8>,
    pub and_origin: Vec<u8>,
    pub demo: [[Vec<u8>; 2]; 6],
}

fn inline(exe: &[u8], o: usize) -> Result<Vec<u8>> {
    if o < 3 || o >= exe.len() || exe[o - 3] != 0xE8 {
        return Err(AssetError::Invalid(format!("unsupported EXE layout: no inline string at {o:#x}")));
    }
    let end = exe[o..].iter().position(|&b| b == 0).ok_or_else(|| AssetError::Invalid(format!("unterminated string at {o:#x}")))?;
    Ok(exe[o..o + end].to_vec())
}

impl IntroTexts {
    /// Every string must be the operand of a near call (E8 xx xx) in this build.
    pub fn from_exe_bytes(exe: &[u8]) -> Result<Self> {
        let last = off::DEMO[5][1];
        if exe.len() < last + 1 {
            return Err(AssetError::Invalid("EXE too small for the intro and demonstration".into()));
        }
        let pair = |a: [usize; 2]| -> Result<[Vec<u8>; 2]> { Ok([inline(exe, a[0])?, inline(exe, a[1])?]) };
        Ok(IntroTexts {
            origin: inline(exe, off::ORIGIN)?,
            presents: inline(exe, off::PRESENTS)?,
            part: inline(exe, off::PART)?,
            best: inline(exe, off::BEST)?,
            fantasy: inline(exe, off::FANTASY)?,
            by: inline(exe, off::BY)?,
            ultima: inline(exe, off::ULTIMA)?,
            revenge: inline(exe, off::REVENGE)?,
            of_the: inline(exe, off::OF_THE)?,
            enchantress: inline(exe, off::ENCHANTRESS)?,
            copyright: inline(exe, off::COPYRIGHT)?,
            and_origin: inline(exe, off::AND_ORIGIN)?,
            demo: [pair(off::DEMO[0])?, pair(off::DEMO[1])?, pair(off::DEMO[2])?, pair(off::DEMO[3])?, pair(off::DEMO[4])?, pair(off::DEMO[5])?],
        })
    }

    fn line(row: u8, col: u8, attr: u8, text: &[u8]) -> Line {
        Line { row, col, attr, text: text.to_vec() }
    }

    pub fn origin_slide(&self) -> [Line; 2] {
        [Self::line(10, 16, 0, &self.origin), Self::line(12, 11, 0, &self.presents)]
    }

    pub fn part_slide(&self) -> [Line; 4] {
        [Self::line(8, 16, 0, &self.part), Self::line(10, 9, 0, &self.best), Self::line(12, 7, 0, &self.fantasy), Self::line(14, 12, 0, &self.by)]
    }

    pub fn title_banner(&self) -> [Line; 6] {
        [
            Self::line(1, 15, 1, &self.ultima),
            Self::line(3, 16, 2, &self.revenge),
            Self::line(5, 16, 2, &self.of_the),
            Self::line(7, 14, 2, &self.enchantress),
            Self::line(22, 6, 2, &self.copyright),
            Self::line(23, 15, 2, &self.and_origin),
        ]
    }

    /// Caption columns on row 24 (row 23 is always column 0). Attribute 5 is
    /// left from the title's D echo (0x4B2B).
    const DEMO_COL: [u8; 6] = [0, 2, 4, 1, 1, 8];

    pub fn demo_slide(&self, i: u8) -> [Line; 2] {
        let i = i as usize;
        let col = Self::DEMO_COL[i];
        [Self::line(0x17, 0, 5, &self.demo[i][0]), Self::line(0x18, col, 5, &self.demo[i][1])]
    }
}

/// Paint the "Ultima ][ / Revenge of the Enchantress" banner on the title menu.
pub fn paint_title_banner(screen: &mut Screen, t: &IntroTexts) {
    paint_title_strings(screen, &t.ultima, &t.revenge, &t.of_the, &t.enchantress, &t.copyright, &t.and_origin);
}

/// Same banner from strings already loaded with the title menu texts.
pub fn paint_title_strings(screen: &mut Screen, ultima: &[u8], revenge: &[u8], of_the: &[u8], enchantress: &[u8], copyright: &[u8], and_origin: &[u8]) {
    for (row, col, attr, text) in [(1u8, 15u8, 1u8, ultima), (3, 16, 2, revenge), (5, 16, 2, of_the), (7, 14, 2, enchantress), (22, 6, 2, copyright), (23, 15, 2, and_origin)] {
        screen.at(row, col);
        screen.color = attr;
        screen.print(text);
    }
    screen.color = 0;
}

/// One scene of the start-up intro or the looping demonstration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Origin,
    Part,
    Dragon,
    Demo(u8),
}

/// What the host should do after a timeout, a skip key, or Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Present `scene` (a new picture and/or text).
    Show,
    /// Leave for the title menu.
    Title,
}

/// Start-up intro and D)emonstration state (DS 0x239 is `looping`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intro {
    pub scene: Scene,
    /// Set when D is chosen; after the last slide the intro repeats.
    pub looping: bool,
}

impl Intro {
    pub fn startup() -> Self {
        Intro { scene: Scene::Origin, looping: false }
    }

    /// D on the title menu jumps to the first demonstration picture (0x5AF)
    /// and sets the loop flag.
    pub fn demonstration() -> Self {
        Intro { scene: Scene::Demo(0), looping: true }
    }

    pub fn picture_stem(&self) -> Option<&'static str> {
        match self.scene {
            Scene::Dragon => Some(DRAGON_STEM),
            Scene::Demo(i) => Some(DEMO_STEMS[i as usize]),
            Scene::Origin | Scene::Part => None,
        }
    }

    /// Key-polled 0x4B96 ticks to wait on this scene. After `PICDRA` the
    /// program calls the same 96-tick wait as the text slides (measured
    /// 5.25–5.28 s on DOSBox-X, cycles=8000 and auto, 2026-11-28), then the
    /// 5 × 0x2C00 busy loop and 0x0911 index 8, which are zero/negligible
    /// on this Upgrade build (SPEC §22).
    pub fn wait_ticks(&self) -> u32 {
        match self.scene {
            Scene::Origin | Scene::Part | Scene::Dragon => INTRO_TICKS,
            Scene::Demo(_) => DEMO_TICKS,
        }
    }

    pub fn lines(&self, t: &IntroTexts) -> Vec<Line> {
        match self.scene {
            Scene::Origin => t.origin_slide().to_vec(),
            Scene::Part => t.part_slide().to_vec(),
            Scene::Dragon => Vec::new(),
            Scene::Demo(i) => t.demo_slide(i).to_vec(),
        }
    }

    /// Cell puts for the current scene, including caption spaces (attribute 5
    /// blanks the picture under the leading pad of each demonstration line).
    pub fn text_ops(&self, t: &IntroTexts) -> Vec<TextOp> {
        ops_from_lines(&self.lines(t))
    }

    /// Timeout or any key but Escape: the next scene, or the title.
    pub fn advance(&mut self) -> Step {
        match self.scene {
            Scene::Origin => {
                self.scene = Scene::Part;
                Step::Show
            }
            Scene::Part => {
                self.scene = Scene::Dragon;
                Step::Show
            }
            Scene::Dragon if self.looping => {
                self.scene = Scene::Demo(0);
                Step::Show
            }
            Scene::Dragon => Step::Title,
            Scene::Demo(i) if i + 1 < DEMO_STEMS.len() as u8 => {
                self.scene = Scene::Demo(i + 1);
                Step::Show
            }
            Scene::Demo(_) => {
                self.scene = Scene::Origin;
                Step::Show
            }
        }
    }
}

/// Text ops for a list of lines, including spaces so they cover a picture.
pub fn ops_from_lines(lines: &[Line]) -> Vec<TextOp> {
    let mut ops = Vec::new();
    for line in lines {
        for (i, &ch) in line.text.iter().enumerate() {
            let col = line.col.wrapping_add(i as u8);
            ops.push(TextOp::Put { col, row: line.row, ch, attr: line.attr });
        }
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> Vec<u8> {
        let mut e = vec![0u8; 0x1000];
        let mut put = |o: usize, s: &[u8]| {
            e[o - 3] = 0xE8;
            e[o..o + s.len()].copy_from_slice(s);
            e[o + s.len()] = 0;
        };
        put(off::ORIGIN, b"Origin");
        put(off::PRESENTS, b"presents");
        put(off::PART, b"Part");
        put(off::BEST, b"best");
        put(off::FANTASY, b"fantasy");
        put(off::BY, b"by");
        put(off::ULTIMA, b"Ultima");
        put(off::REVENGE, b"Revenge");
        put(off::OF_THE, b"of  the");
        put(off::ENCHANTRESS, b"Enchantress");
        put(off::COPYRIGHT, b"(C)");
        put(off::AND_ORIGIN, b"and Origin");
        let caps = [
            [b"battle".as_slice(), b"earth".as_slice()],
            [b"clues".as_slice(), b"pub".as_slice()],
            [b"kings".as_slice(), b"help".as_slice()],
            [b"dungeons".as_slice(), b"towers".as_slice()],
            [b"galaxy".as_slice(), b"planets".as_slice()],
            [b"time".as_slice(), b"Minax".as_slice()],
        ];
        for (i, pair) in off::DEMO.iter().enumerate() {
            put(pair[0], caps[i][0]);
            put(pair[1], caps[i][1]);
        }
        e
    }

    #[test]
    fn missing_or_unterminated_strings_fail_closed() {
        assert!(IntroTexts::from_exe_bytes(&[0u8; 10]).is_err());
        let mut e = exe();
        e[off::ORIGIN - 3] = 0x90;
        assert!(IntroTexts::from_exe_bytes(&e).is_err());
        let mut e = exe();
        e[off::ORIGIN..].fill(b'X');
        assert!(IntroTexts::from_exe_bytes(&e).is_err());
    }

    #[test]
    fn startup_walks_origin_part_dragon_then_the_title() {
        let t = IntroTexts::from_exe_bytes(&exe()).unwrap();
        let mut intro = Intro::startup();
        assert_eq!(intro.scene, Scene::Origin);
        assert_eq!(intro.picture_stem(), None);
        assert_eq!(intro.wait_ticks(), INTRO_TICKS);
        assert_eq!(intro.lines(&t)[0].text, b"Origin");
        assert_eq!(intro.advance(), Step::Show);
        assert_eq!(intro.scene, Scene::Part);
        assert_eq!(intro.lines(&t)[3].row, 14);
        assert_eq!(intro.advance(), Step::Show);
        assert_eq!(intro.scene, Scene::Dragon);
        assert_eq!(intro.picture_stem(), Some("PICDRA"));
        assert_eq!(intro.wait_ticks(), INTRO_TICKS, "the dragon stays for the same 96 ticks as the text slides");
        assert!(intro.text_ops(&t).is_empty());
        assert_eq!(intro.advance(), Step::Title);
        assert!(!intro.looping);
    }

    #[test]
    fn demonstration_walks_six_pictures_then_repeats_the_intro() {
        let t = IntroTexts::from_exe_bytes(&exe()).unwrap();
        let mut intro = Intro::demonstration();
        assert!(intro.looping);
        assert_eq!(intro.picture_stem(), Some("PICOUT"));
        assert_eq!(intro.wait_ticks(), DEMO_TICKS);
        let ops = intro.text_ops(&t);
        assert!(ops.iter().any(|op| matches!(op, TextOp::Put { row: 0x17, ch: b'b', attr: 5, .. })));
        // Leading spaces of a real caption would land in attribute 5; the
        // synthetic "pub" line starts at column 2 on slide 2? slide 1 second line col 2.
        assert_eq!(intro.advance(), Step::Show);
        for want in ["PICTWN", "PICCAS", "PICDNG", "PICSPA", "PICMIN"] {
            assert_eq!(intro.picture_stem(), Some(want));
            assert_eq!(intro.advance(), Step::Show);
        }
        assert_eq!(intro.scene, Scene::Origin);
        assert!(intro.looping);
        assert_eq!(intro.advance(), Step::Show);
        assert_eq!(intro.advance(), Step::Show);
        assert_eq!(intro.scene, Scene::Dragon);
        assert_eq!(intro.advance(), Step::Show);
        assert_eq!(intro.scene, Scene::Demo(0));
    }

    #[test]
    fn demo_caption_columns_and_title_banner_positions() {
        let t = IntroTexts::from_exe_bytes(&exe()).unwrap();
        let cols: Vec<u8> = (0..6).map(|i| t.demo_slide(i)[1].col).collect();
        assert_eq!(cols, vec![0, 2, 4, 1, 1, 8]);
        let banner = t.title_banner();
        assert_eq!((banner[0].row, banner[0].col, banner[0].attr), (1, 15, 1));
        assert_eq!((banner[1].row, banner[1].col, banner[1].attr), (3, 16, 2));
        assert_eq!((banner[5].row, banner[5].col, banner[5].attr), (23, 15, 2));
        let mut s = Screen::default();
        paint_title_banner(&mut s, &t);
        assert!(s.lines()[1].contains("Ultima"));
        assert!(s.lines()[3].contains("Revenge"));
        assert_eq!(s.cells[1][15].1, 1);
        assert_eq!(s.cells[3][16].1, 2);
    }

    #[test]
    fn wait_periods_are_the_original_tick_counts() {
        assert_eq!(TICK, crate::cadence::BIOS_TICK);
        assert_eq!(TICK * INTRO_TICKS, crate::cadence::BIOS_TICK * 0x60);
        assert_eq!(TICK * DEMO_TICKS, crate::cadence::BIOS_TICK * 0xA0);
        assert_eq!((TICK * INTRO_TICKS).as_millis(), 5_272);
        assert_eq!((TICK * DEMO_TICKS).as_millis(), 8_788);
    }
}
