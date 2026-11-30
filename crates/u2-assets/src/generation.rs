//! Title menu choices, "no character" / "character exists" prompts, player
//! generation and the global Alt hot keys of the Upgrade build (SPEC §23).
//!
//! Every visible string is read from the user's own `ULTIMAII.EXE` at run
//! time; this module only knows where the strings are and what the original
//! routines do with each key. The text screen is modelled cell by cell
//! (character and colour byte) so tests can compare it with the original.

use crate::error::{AssetError, Result};

pub const ROWS: usize = 25;
pub const COLS: usize = 41;
pub const RECORD: usize = 256;

/// File offsets of the inline strings and tables used here.
pub mod off {
    pub const CHAR_EXISTS: usize = 0x566B;
    pub const HEADER: usize = 0x569E;
    pub const POINTS_LABEL: usize = 0x56BF;
    pub const BODY: usize = 0x56F4;
    pub const MALE: usize = 0x595B;
    pub const FEMALE: usize = 0x5988;
    pub const RACES: [usize; 4] = [0x59C9, 0x59F7, 0x5A23, 0x5A54];
    pub const TYPES: [usize; 4] = [0x5A9E, 0x5ACE, 0x5AFD, 0x5B2F];
    pub const NAME_BLANK: usize = 0x5B6E;
    pub const BEEP: usize = 0x5C99;
    pub const NO_CHARACTER: usize = 0x09C6;
    pub const CREATE_Q: usize = 0x801B;
    pub const REPLACE_Q: usize = 0x8048;
    pub const DEAD_PREFIX: usize = 0x0E85;
    pub const DEAD: usize = 0x0E8E;
    pub const TITLE_TYPE: usize = 0x04F0;
    pub const TITLE_CHOICES: [usize; 3] = [0x0504, 0x052B, 0x0557];
    pub const TITLE_PROMPT: usize = 0x0581;
    pub const TITLE_ULTIMA: usize = 0x0453;
    pub const TITLE_REVENGE: usize = 0x046A;
    pub const TITLE_OF_THE: usize = 0x047F;
    pub const TITLE_ENCHANTRESS: usize = 0x0494;
    pub const TITLE_COPYRIGHT: usize = 0x04AD;
    pub const TITLE_AND_ORIGIN: usize = 0x04D8;
    /// Name table read by the summary printer (CS 0x4C60).
    pub const NAME_TABLE: usize = 0x4E60;
    /// Four (scan code, translated byte) pairs used by the key reader.
    pub const KEY_TABLE: usize = 0x5109;
    /// Start of the load image (CS:0000).
    pub const LOAD_IMAGE: usize = 0x200;
}

/// The strings and tables this module needs, copied from the user's EXE.
#[derive(Clone, Debug)]
pub struct Texts {
    pub char_exists: Vec<u8>,
    pub header: Vec<u8>,
    pub points_label: Vec<u8>,
    pub body: Vec<u8>,
    pub male: Vec<u8>,
    pub female: Vec<u8>,
    pub races: [Vec<u8>; 4],
    pub types: [Vec<u8>; 4],
    pub name_blank: Vec<u8>,
    pub beep: Vec<u8>,
    pub no_character: Vec<u8>,
    pub create_q: Vec<u8>,
    pub replace_q: Vec<u8>,
    pub dead_prefix: Vec<u8>,
    pub dead: Vec<u8>,
    pub title_type: Vec<u8>,
    pub title_choices: [Vec<u8>; 3],
    pub title_prompt: Vec<u8>,
    pub title_ultima: Vec<u8>,
    pub title_revenge: Vec<u8>,
    pub title_of_the: Vec<u8>,
    pub title_enchantress: Vec<u8>,
    pub title_copyright: Vec<u8>,
    pub title_and_origin: Vec<u8>,
    key_table: [(u8, u8); 4],
    /// CS segment image (load image, zero padded to 64 KiB) for the summary
    /// name table, which the original indexes without bounds.
    code: Vec<u8>,
}

impl Texts {
    /// Every string must be the operand of a near call (E8 xx xx) in this
    /// build; anything else is an unsupported layout.
    pub fn from_exe_bytes(exe: &[u8]) -> Result<Self> {
        let inline = |o: usize| -> Result<Vec<u8>> {
            if o < 3 || o >= exe.len() || exe[o - 3] != 0xE8 {
                return Err(AssetError::Invalid(format!("unsupported EXE layout: no inline string at {o:#x}")));
            }
            let end = exe[o..].iter().position(|&b| b == 0).ok_or_else(|| AssetError::Invalid(format!("unterminated string at {o:#x}")))?;
            Ok(exe[o..o + end].to_vec())
        };
        let four = |a: [usize; 4]| -> Result<[Vec<u8>; 4]> { Ok([inline(a[0])?, inline(a[1])?, inline(a[2])?, inline(a[3])?]) };
        if exe.len() < off::KEY_TABLE + 8 || exe.len() < off::NAME_TABLE {
            return Err(AssetError::Invalid("EXE too small for player generation".into()));
        }
        let k = &exe[off::KEY_TABLE..off::KEY_TABLE + 8];
        let mut code = exe[off::LOAD_IMAGE..].to_vec();
        code.resize(0x10000, 0);
        Ok(Texts {
            char_exists: inline(off::CHAR_EXISTS)?,
            header: inline(off::HEADER)?,
            points_label: inline(off::POINTS_LABEL)?,
            body: inline(off::BODY)?,
            male: inline(off::MALE)?,
            female: inline(off::FEMALE)?,
            races: four(off::RACES)?,
            types: four(off::TYPES)?,
            name_blank: inline(off::NAME_BLANK)?,
            beep: inline(off::BEEP)?,
            no_character: inline(off::NO_CHARACTER)?,
            create_q: inline(off::CREATE_Q)?,
            replace_q: inline(off::REPLACE_Q)?,
            dead_prefix: inline(off::DEAD_PREFIX)?,
            dead: inline(off::DEAD)?,
            title_type: inline(off::TITLE_TYPE)?,
            title_choices: [inline(off::TITLE_CHOICES[0])?, inline(off::TITLE_CHOICES[1])?, inline(off::TITLE_CHOICES[2])?],
            title_prompt: inline(off::TITLE_PROMPT)?,
            title_ultima: inline(off::TITLE_ULTIMA)?,
            title_revenge: inline(off::TITLE_REVENGE)?,
            title_of_the: inline(off::TITLE_OF_THE)?,
            title_enchantress: inline(off::TITLE_ENCHANTRESS)?,
            title_copyright: inline(off::TITLE_COPYRIGHT)?,
            title_and_origin: inline(off::TITLE_AND_ORIGIN)?,
            key_table: [(k[0], k[1]), (k[2], k[3]), (k[4], k[5]), (k[6], k[7])],
            code,
        })
    }

    /// The string after the `n`th NUL of the summary table (n wraps as a byte
    /// sum in the original, so any value is accepted; the scan wraps at 64 KiB).
    pub fn table_string(&self, n: u8) -> Vec<u8> {
        let base = off::NAME_TABLE - off::LOAD_IMAGE;
        let mut i = base;
        let mut left = if n == 0 { 0x10000usize } else { n as usize };
        loop {
            while self.code[i & 0xFFFF] != 0 {
                i += 1;
            }
            left -= 1;
            i += 1;
            if left == 0 {
                break;
            }
            if i - base > 0x10000 * 2 {
                return Vec::new();
            }
        }
        let mut out = Vec::new();
        while self.code[i & 0xFFFF] != 0 && out.len() < 0x10000 {
            out.push(self.code[i & 0xFFFF]);
            i += 1;
        }
        out
    }

    /// The death line: two line feeds, the name, then the "is dead" text.
    pub fn death_message(&self, name: &str) -> String {
        let clean = |s: &[u8]| s.iter().map(|&b| b & 0x7F).filter(|&b| (0x20..0x7F).contains(&b)).map(char::from).collect::<String>();
        format!("{name}{}", clean(&self.dead)).trim().to_string()
    }
}

/// One BIOS keystroke: ASCII byte and scan code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub ascii: u8,
    pub scan: u8,
}

impl Key {
    pub const fn new(ascii: u8, scan: u8) -> Self {
        Key { ascii, scan }
    }
}

/// Alt hot keys checked on every keystroke the original reads through its
/// BIOS wrapper (not during name entry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    /// Alt-X: leave to DOS.
    Exit,
    /// Alt-R: restart from the saved game.
    Reload,
    /// Alt-M: restart the program (title).
    Restart,
}

pub fn hotkey(k: Key) -> Option<Hotkey> {
    if k.ascii != 0 {
        return None;
    }
    match k.scan {
        0x2D => Some(Hotkey::Exit),
        0x13 => Some(Hotkey::Reload),
        0x32 => Some(Hotkey::Restart),
        _ => None,
    }
}

/// Ctrl-Right / Ctrl-Left adjust the busy-delay calibration word, which the
/// Upgrade keeps in PLAYER bytes 0x3E/0x3F (DS:0x74): minus/plus 0x200,
/// unchanged below the 0x068A base or above 0x3A00. Returns true when the
/// keystroke was one of them (it is then consumed as "no key").
pub fn speed_key(k: Key, record: &mut [u8]) -> bool {
    if k.ascii != 0 || !(k.scan == 0x73 || k.scan == 0x74) {
        return false;
    }
    let w = u16::from_le_bytes([record[0x3E], record[0x3F]]);
    let next = if k.scan == 0x74 { w.wrapping_sub(0x200) } else { w.wrapping_add(0x200) };
    let keep = if k.scan == 0x74 { next < 0x068A } else { next > 0x3A00 };
    if !keep {
        record[0x3E..0x40].copy_from_slice(&next.to_le_bytes());
    }
    true
}

/// What the original command-key reader returns for one keystroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    /// A key (translated, upper-cased).
    Key(u8),
    /// The keystroke is consumed but reported as "no key" (Ctrl-S sound
    /// toggle, Ctrl-Left/Right speed adjustment).
    Nothing,
    Hot(Hotkey),
}

impl Texts {
    pub fn read_key(&self, k: Key) -> Read {
        if let Some(h) = hotkey(k) {
            return Read::Hot(h);
        }
        let mut al = k.ascii;
        if matches!(al, 0x05 | 0x0E | 0x17) {
            al = 0;
        } else if al == 0x13 {
            return Read::Nothing;
        } else if al == 0 {
            if k.scan == 0x74 || k.scan == 0x73 {
                return Read::Nothing;
            }
            al = self.key_table.iter().rev().find(|(s, _)| *s == k.scan).map_or(0, |(_, a)| *a);
        }
        if al.is_ascii_lowercase() {
            al &= 0xDF;
        }
        Read::Key(al)
    }
}

/// 40-column text screen with the original's cursor, wrap and scroll rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub cells: Vec<[(u8, u8); COLS]>,
    pub row: u8,
    pub col: u8,
    right: u8,
    pub color: u8,
}

impl Default for Screen {
    fn default() -> Self {
        Screen { cells: vec![[(b' ', 0); COLS]; ROWS], row: 0, col: 0, right: 0x28, color: 0 }
    }
}

impl Screen {
    /// Clear, home the cursor, restore the right margin, colour 0.
    pub fn clear(&mut self) {
        *self = Screen::default();
    }

    pub fn at(&mut self, row: u8, col: u8) {
        self.row = row;
        self.col = col;
    }

    fn newline(&mut self) {
        self.row = self.row.wrapping_add(1);
        if self.row == 0x18 {
            for r in 0x14..0x17 {
                self.cells[r] = self.cells[r + 1];
            }
            self.cells[0x17] = [(b' ', 0); COLS];
            self.row = 0x17;
        }
    }

    pub fn put(&mut self, ch: u8) {
        let c = ch & 0x7F;
        match c {
            0x0D => {
                self.col = 0;
                self.newline();
            }
            0x0A => self.newline(),
            _ => {
                if (self.row as usize) < ROWS && (self.col as usize) < COLS {
                    self.cells[self.row as usize][self.col as usize] = (c, self.color);
                }
                self.col = self.col.wrapping_add(1);
                if self.right < self.col {
                    self.col = 0;
                    self.newline();
                }
            }
        }
    }

    pub fn print(&mut self, s: &[u8]) {
        for &b in s {
            self.put(b);
        }
    }

    pub fn bcd(&mut self, v: u8) {
        self.put((v >> 4) | 0x30);
        self.put((v & 0x0F) | 0x30);
    }

    /// FNV-1a over every (character, colour) cell, row-major.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for row in &self.cells {
            for &(c, a) in row {
                for b in [c, a] {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01B3);
                }
            }
        }
        h
    }

    /// Printable text of each row, trailing blanks removed.
    pub fn lines(&self) -> Vec<String> {
        self.cells.iter().map(|r| r.iter().map(|&(c, _)| if (0x20..0x7F).contains(&c) { c as char } else { ' ' }).collect::<String>().trim_end().to_string()).collect()
    }

    /// Drawn cells as text ops. Spaces in attribute 0 (the cleared background)
    /// are omitted so a picture under a demonstration caption stays visible
    /// outside the printed lines; spaces in any other attribute are kept.
    pub fn ops(&self) -> Vec<crate::text::TextOp> {
        let mut ops = Vec::new();
        for (r, row) in self.cells.iter().enumerate() {
            for (c, &(ch, attr)) in row.iter().enumerate() {
                if ch != b' ' || attr != 0 {
                    ops.push(crate::text::TextOp::Put { col: c as u8, row: r as u8, ch, attr });
                }
            }
        }
        ops
    }
}

/// x86 DAA after an 8-bit add.
pub fn add_daa(a: u8, b: u8) -> u8 {
    let (r, cf) = a.overflowing_add(b);
    let af = (a & 0x0F) + (b & 0x0F) > 0x0F;
    let mut al = r;
    if (r & 0x0F) > 9 || af {
        al = al.wrapping_add(6);
    }
    if r > 0x99 || cf {
        al = al.wrapping_add(0x60);
    }
    al
}

/// x86 SUB then DAS; returns the result and the final carry (borrow).
pub fn sub_das(a: u8, b: u8) -> (u8, bool) {
    let (r, cf) = a.overflowing_sub(b);
    let af = (a & 0x0F) < (b & 0x0F);
    let mut al = r;
    let mut carry = false;
    if (r & 0x0F) > 9 || af {
        let (v, borrow) = al.overflowing_sub(6);
        al = v;
        carry = cf || borrow;
    }
    if r > 0x99 || cf {
        al = al.wrapping_sub(0x60);
        carry = true;
    }
    (al, carry)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Title,
    /// Y/N after "Create a new character?" (no character) or "Replace…".
    Confirm {
        replace: bool,
    },
    /// Engine cursor creator (SPEC §23): arrow-key stats and highlighted lists.
    Easy(Easy),
    Stat {
        index: u8,
        first: Option<u8>,
    },
    Sex,
    Race,
    Type,
    Name {
        len: u8,
    },
    Satisfactory,
    Finished,
}

/// Stages of the engine cursor creator. Sex, race and type are chosen from a
/// highlighted list; the name is still typed, as in the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Easy {
    Stat { index: u8 },
    Sex { sel: u8 },
    Race { sel: u8 },
    Type { sel: u8 },
    Satisfactory { sel: u8 },
}

/// Result of one keystroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    /// Demonstration chosen on the title menu (SPEC §10, §23).
    Demo,
    /// Load the saved game and play (title P, or Alt-R).
    Play,
    /// Generation accepted: write `record`, reset the saved worlds, then play.
    Created,
    /// Restart the program (title).
    Restart,
    Exit,
}

/// Title menu and character generation state.
#[derive(Clone, Debug)]
pub struct FrontEnd {
    pub screen: Screen,
    /// The in-memory PLAYER record (DS:0x36).
    pub record: [u8; RECORD],
    /// What the first PLAYER read returns (`PLAYER.U2/PLAYER`, else the root file).
    saved: [u8; RECORD],
    /// The root `PLAYER` file, read when replacing a character.
    template: [u8; RECORD],
    points: u8,
    phase: Phase,
    /// When true, generation uses the original typed flow. Only
    /// [`FrontEnd::reference_create`] sets this, for `U2_GENERATION_REFERENCE`.
    /// The game always uses the cursor-key screen.
    typed: bool,
    /// Statistic values as allocated, before sex/race/type bonuses.
    easy_base: [u8; 6],
}

fn record(bytes: &[u8]) -> [u8; RECORD] {
    let mut r = [0u8; RECORD];
    let n = bytes.len().min(RECORD);
    r[..n].copy_from_slice(&bytes[..n]);
    r
}

const STAT_BASE: usize = 0x15;

/// The PLAYER record a successful original generation writes for these
/// choices: pre-bonus BCD statistics, sex (`b'M'` or `b'F'`), race and type
/// 0..=3 (Human..Hobbit, Fighter..Thief), and a name of at most twelve
/// characters. Bytes the original does not touch are copied from `start`
/// (the root template when replacing, otherwise the empty saved record).
pub fn apply_creation_rules(start: &[u8], stats: [u8; 6], sex: u8, race: u8, typ: u8, name: &[u8]) -> [u8; RECORD] {
    let mut r = record(start);
    for b in &mut r[1..=14] {
        *b = 0;
    }
    for (i, &b) in name.iter().take(12).enumerate() {
        r[i] = b;
    }
    r[0x10] = sex;
    r[0x11] = typ;
    r[0x12] = race;
    r[STAT_BASE..STAT_BASE + 6].copy_from_slice(&stats);
    if sex == b'M' {
        r[STAT_BASE] = add_daa(r[STAT_BASE], 0x05);
    } else if sex == b'F' {
        r[STAT_BASE + 3] = add_daa(r[STAT_BASE + 3], 0x10);
    }
    let (stat, add) = match race {
        0 => (5, 0x05),
        1 => (1, 0x05),
        2 => (0, 0x05),
        _ => (4, 0x10),
    };
    r[STAT_BASE + stat] = add_daa(r[STAT_BASE + stat], add);
    let (stat, add) = match typ {
        0 => (0, 0x15),
        1 => (4, 0x10),
        2 => (5, 0x10),
        _ => (1, 0x10),
    };
    r[STAT_BASE + stat] = add_daa(r[STAT_BASE + stat], add);
    r[0x24] = 0x14;
    r[0x25] = 0x14;
    r[0x13] = 2;
    r[0x1B] = 4;
    r[0x1D] = 4;
    r[0x22] = 4;
    r
}

impl FrontEnd {
    fn new(saved: &[u8], template: &[u8]) -> Self {
        FrontEnd { screen: Screen::default(), record: record(saved), saved: record(saved), template: record(template), points: 0x90, phase: Phase::Title, typed: false, easy_base: [0; 6] }
    }

    /// The title menu (after the intro, SPEC §23).
    pub fn title(t: &Texts, saved: &[u8], template: &[u8]) -> Self {
        let mut f = FrontEnd::new(saved, template);
        f.draw_title(t);
        f
    }

    /// The play path after the PLAYER read: `None` when a character exists.
    pub fn play_check(t: &Texts, saved: &[u8], template: &[u8]) -> Option<Self> {
        let mut f = FrontEnd::new(saved, template);
        if f.record[0] != 0 {
            return None;
        }
        f.screen.clear();
        f.screen.at(12, 10);
        f.screen.print(&t.no_character);
        f.confirm_prompt(t);
        Some(f)
    }

    /// Like [`FrontEnd::play_check`], but a Y at the create prompt starts the
    /// original typed routine. For `U2_GENERATION_REFERENCE` only.
    pub fn reference_play_check(t: &Texts, saved: &[u8], template: &[u8]) -> Option<Self> {
        let mut f = FrontEnd::play_check(t, saved, template)?;
        f.typed = true;
        Some(f)
    }

    /// The C choice: check for an existing character, then generate on the
    /// cursor-key screen (the only creator in the game).
    pub fn create(t: &Texts, saved: &[u8], template: &[u8]) -> Self {
        let mut f = FrontEnd::new(saved, template);
        f.begin_create(t);
        f
    }

    /// Original typed generation, kept only so `U2_GENERATION_REFERENCE` can
    /// compare executions of the Upgrade routine. The game never starts this.
    pub fn reference_create(t: &Texts, saved: &[u8], template: &[u8]) -> Self {
        let mut f = FrontEnd::new(saved, template);
        f.typed = true;
        f.begin_create(t);
        f
    }

    pub fn finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// True while keys are read raw (no hot keys, case kept).
    pub fn raw_input(&self) -> bool {
        matches!(self.phase, Phase::Name { .. })
    }

    fn draw_title(&mut self, t: &Texts) {
        self.screen.clear();
        crate::intro::paint_title_strings(&mut self.screen, &t.title_ultima, &t.title_revenge, &t.title_of_the, &t.title_enchantress, &t.title_copyright, &t.title_and_origin);
        self.screen.at(0x0B, 5);
        self.screen.print(&t.title_type);
        for (i, s) in t.title_choices.iter().enumerate() {
            self.screen.at(0x0D + 2 * i as u8, 6);
            self.screen.print(s);
        }
        self.screen.at(0x13, 5);
        self.screen.print(&t.title_prompt);
        self.phase = Phase::Title;
    }

    fn begin_create(&mut self, t: &Texts) {
        self.screen.clear();
        self.screen.at(12, 6);
        self.record = self.saved;
        if self.record[0] == 0 {
            self.begin_generation(t);
            return;
        }
        self.screen.clear();
        self.screen.at(9, 1);
        self.screen.print(&t.char_exists);
        // Summary: name, experience high byte, sex, race and type names.
        self.screen.at(0x0B, 5);
        self.screen.color = 2;
        for &b in self.record.iter().take_while(|&&b| b != 0) {
            self.screen.put(b);
        }
        self.screen.at(0x0C, 5);
        self.screen.bcd(self.record[0x20]);
        self.screen.put(b' ');
        self.screen.print(if self.record[0x10] == b'M' { &t.male } else { &t.female });
        self.screen.put(b' ');
        self.screen.print(&t.table_string(self.record[0x12].wrapping_add(0x44)));
        self.screen.put(b' ');
        self.screen.print(&t.table_string(self.record[0x11].wrapping_add(0x48)));
        self.screen.color = 0;
        self.confirm_prompt(t);
    }

    fn confirm_prompt(&mut self, t: &Texts) {
        let replace = self.record[0] != 0;
        if replace {
            self.screen.at(0x0E, 1);
            self.screen.print(&t.replace_q);
        } else {
            self.screen.at(0x0E, 5);
            self.screen.print(&t.create_q);
        }
        self.screen.at(0x0E, 0x23);
        self.phase = Phase::Confirm { replace };
    }

    fn begin_generation(&mut self, t: &Texts) {
        if self.typed {
            self.paint_generation_form(t, 0x90);
            self.screen.at(4, 0x1A);
            self.phase = Phase::Stat { index: 0, first: None };
            return;
        }
        self.begin_cursor(t);
    }

    fn paint_generation_form(&mut self, t: &Texts, points: u8) {
        self.screen.clear();
        self.screen.color = 2;
        self.screen.print(&t.header);
        self.screen.color = 0;
        self.screen.print(&t.points_label);
        self.screen.color = 7;
        self.points = points;
        self.screen.bcd(self.points);
        self.screen.color = 0;
        self.screen.print(&t.body);
    }

    fn reprint_stat(&mut self, index: usize) {
        self.screen.at(4 + index as u8, 0x1A);
        self.screen.color = 6;
        self.screen.bcd(self.record[STAT_BASE + index]);
    }

    fn bonus(&mut self, index: usize, add: u8) {
        self.record[STAT_BASE + index] = add_daa(self.record[STAT_BASE + index], add);
        self.reprint_stat(index);
    }

    /// Feed one keystroke.
    pub fn key(&mut self, t: &Texts, k: Key) -> Outcome {
        if let Phase::Name { len } = self.phase {
            return self.name_key(t, k.ascii, len);
        }
        if matches!(self.phase, Phase::Easy(_)) {
            if hotkey(k).is_none() && speed_key(k, &mut self.record) {
                return Outcome::Continue;
            }
            match hotkey(k) {
                Some(Hotkey::Exit) => return Outcome::Exit,
                Some(Hotkey::Reload) => return Outcome::Play,
                Some(Hotkey::Restart) => return Outcome::Restart,
                None => return self.easy_key(t, k),
            }
        }
        if hotkey(k).is_none() && speed_key(k, &mut self.record) {
            return Outcome::Continue;
        }
        let al = match t.read_key(k) {
            Read::Hot(Hotkey::Exit) => return Outcome::Exit,
            Read::Hot(Hotkey::Reload) => return Outcome::Play,
            Read::Hot(Hotkey::Restart) => return Outcome::Restart,
            Read::Nothing => return Outcome::Continue,
            Read::Key(al) => al,
        };
        match self.phase {
            Phase::Title => {
                self.screen.color = 5;
                self.screen.put(al);
                match al {
                    b'D' => Outcome::Demo,
                    b'P' => Outcome::Play,
                    b'C' => {
                        self.begin_create(t);
                        Outcome::Continue
                    }
                    _ => {
                        self.draw_title(t);
                        Outcome::Continue
                    }
                }
            }
            Phase::Confirm { replace } => {
                self.screen.color = 5;
                self.screen.put(al);
                match al {
                    b'Y' if replace => {
                        self.record = self.template;
                        self.begin_generation(t);
                        Outcome::Continue
                    }
                    b'Y' => {
                        self.begin_create(t);
                        Outcome::Continue
                    }
                    b'N' => Outcome::Restart,
                    _ => {
                        self.screen.at(0x0E, 0x23);
                        Outcome::Continue
                    }
                }
            }
            Phase::Stat { index, first } => {
                if !al.is_ascii_digit() {
                    return Outcome::Continue;
                }
                self.screen.color = 6;
                self.screen.put(al);
                let Some(hi) = first else {
                    self.phase = Phase::Stat { index, first: Some((al - b'0') << 4) };
                    return Outcome::Continue;
                };
                let value = hi + (al - b'0');
                self.record[STAT_BASE + index as usize] = value;
                let (left, borrow) = sub_das(self.points, value);
                if value < 0x0A || borrow {
                    self.screen.print(&t.beep);
                    self.begin_generation(t);
                    return Outcome::Continue;
                }
                self.screen.color = 7;
                self.points = left;
                self.screen.at(2, 0x21);
                self.screen.bcd(left);
                self.screen.color = 0;
                if index < 5 {
                    self.screen.at(5 + index, 0x1A);
                    self.phase = Phase::Stat { index: index + 1, first: None };
                } else {
                    self.screen.at(0x0B, 0x14);
                    self.phase = Phase::Sex;
                }
                Outcome::Continue
            }
            Phase::Sex => {
                self.record[0x10] = al;
                let (text, stat, add) = match al {
                    b'M' => (&t.male, 0, 0x05),
                    b'F' => (&t.female, 3, 0x10),
                    _ => return Outcome::Continue,
                };
                self.screen.color = 3;
                self.screen.print(text);
                self.bonus(stat, add);
                self.screen.at(0x0C, 0x14);
                self.phase = Phase::Race;
                Outcome::Continue
            }
            Phase::Race => {
                self.record[0x12] = al;
                // Human: intelligence, elf: agility, dwarf: strength, hobbit: wisdom.
                let (stat, add) = match al {
                    b'1' => (5, 0x05),
                    b'2' => (1, 0x05),
                    b'3' => (0, 0x05),
                    b'4' => (4, 0x10),
                    _ => {
                        self.screen.at(0x0C, 0x14);
                        return Outcome::Continue;
                    }
                };
                self.screen.color = 3;
                self.screen.print(&t.races[(al - b'1') as usize]);
                self.bonus(stat, add);
                self.after_race();
                Outcome::Continue
            }
            Phase::Type => {
                self.record[0x11] = al;
                // Fighter: strength, cleric: wisdom, wizard: intelligence, thief: agility.
                let (stat, add) = match al {
                    b'1' => (0, 0x15),
                    b'2' => (4, 0x10),
                    b'3' => (5, 0x10),
                    b'4' => (1, 0x10),
                    _ => {
                        // The original rejoins the race epilogue, which
                        // subtracts '1' from the race byte once more.
                        self.after_race();
                        return Outcome::Continue;
                    }
                };
                self.screen.color = 3;
                self.screen.print(&t.types[(al - b'1') as usize]);
                self.bonus(stat, add);
                self.record[0x11] = self.record[0x11].wrapping_sub(0x31);
                self.begin_name(t);
                Outcome::Continue
            }
            Phase::Satisfactory => {
                self.screen.color = 5;
                self.screen.put(al);
                match al {
                    b'N' => self.begin_generation(t),
                    b'Y' => return self.accept_creation(),
                    _ => self.screen.at(0x10, 0x1D),
                }
                Outcome::Continue
            }
            Phase::Name { .. } | Phase::Easy(_) | Phase::Finished => Outcome::Continue,
        }
    }

    fn after_race(&mut self) {
        self.record[0x12] = self.record[0x12].wrapping_sub(0x31);
        self.screen.at(0x0D, 0x14);
        self.phase = Phase::Type;
    }

    fn begin_name(&mut self, t: &Texts) {
        self.screen.at(0x0E, 0x14);
        self.screen.color = 3;
        self.screen.print(&t.name_blank);
        self.screen.at(0x0E, 0x14);
        for b in &mut self.record[1..=14] {
            *b = 0;
        }
        self.phase = Phase::Name { len: 0 };
    }

    fn name_key(&mut self, t: &Texts, al: u8, len: u8) -> Outcome {
        match al {
            0x08 => self.begin_name(t),
            0x0D => self.satisfactory(),
            _ => {
                self.screen.put(al);
                self.record[len as usize] = al;
                if len + 1 < 12 {
                    self.phase = Phase::Name { len: len + 1 };
                } else {
                    self.satisfactory();
                }
            }
        }
        Outcome::Continue
    }

    fn satisfactory(&mut self) {
        self.screen.at(0x10, 0x1D);
        if self.typed {
            self.phase = Phase::Satisfactory;
        } else {
            self.paint_yes_no(0);
            self.paint_easy_hint(b"LEFT/RIGHT  Y/N or ENTER");
            self.phase = Phase::Easy(Easy::Satisfactory { sel: 0 });
        }
    }

    fn accept_creation(&mut self) -> Outcome {
        self.record[0x24] = 0x14;
        self.record[0x25] = 0x14;
        self.record[0x13] = 2;
        self.record[0x1B] = 4;
        self.record[0x1D] = 4;
        self.record[0x22] = 4;
        self.phase = Phase::Finished;
        Outcome::Created
    }

    fn begin_cursor(&mut self, t: &Texts) {
        self.paint_generation_form(t, 0x30);
        for i in 0..6 {
            self.record[STAT_BASE + i] = 0x10;
            self.easy_base[i] = 0x10;
            self.reprint_stat(i);
        }
        self.mark_stat(0, true);
        self.paint_easy_hint(b"UP/DN  LEFT/RIGHT  SPACE next");
        self.phase = Phase::Easy(Easy::Stat { index: 0 });
    }

    fn paint_easy_hint(&mut self, msg: &[u8]) {
        self.screen.at(23, 0);
        self.screen.color = 0;
        for _ in 0..40 {
            self.screen.put(b' ');
        }
        self.screen.at(23, 1);
        self.screen.color = 1;
        self.screen.print(msg);
    }

    fn mark_stat(&mut self, index: u8, on: bool) {
        let row = 4 + index;
        self.screen.color = 6;
        self.screen.at(row, 9);
        self.screen.put(if on { b'>' } else { b' ' });
        self.screen.at(row, 0x1D);
        self.screen.put(if on { b'<' } else { b' ' });
    }

    fn reprint_points(&mut self) {
        self.screen.at(2, 0x21);
        self.screen.color = 7;
        self.screen.bcd(self.points);
    }

    fn adjust_stat(&mut self, index: u8, up: bool) {
        let i = index as usize;
        let v = self.record[STAT_BASE + i];
        if up {
            if self.points == 0 {
                return;
            }
            self.record[STAT_BASE + i] = add_daa(v, 1);
            self.points = sub_das(self.points, 1).0;
        } else if v > 0x10 {
            self.record[STAT_BASE + i] = sub_das(v, 1).0;
            self.points = add_daa(self.points, 1);
        } else {
            return;
        }
        self.easy_base[i] = self.record[STAT_BASE + i];
        self.reprint_stat(i);
        self.reprint_points();
    }

    fn fill_row(&mut self, row: u8, col: u8, n: u8) {
        self.screen.at(row, col);
        self.screen.color = 0;
        for _ in 0..n {
            self.screen.put(b' ');
        }
    }

    fn paint_sex_choices(&mut self, t: &Texts, sel: u8) {
        self.fill_row(0x0B, 0x14, 14);
        self.screen.at(0x0B, 0x14);
        self.screen.color = if sel == 0 { 5 } else { 0 };
        self.screen.print(&t.male);
        self.screen.print(b"  ");
        self.screen.color = if sel == 1 { 5 } else { 0 };
        self.screen.print(&t.female);
    }

    fn paint_yes_no(&mut self, sel: u8) {
        self.fill_row(0x10, 0x1D, 10);
        self.screen.at(0x10, 0x1D);
        self.screen.color = if sel == 0 { 5 } else { 0 };
        self.screen.print(b"Yes");
        self.screen.print(b"  ");
        self.screen.color = if sel == 1 { 5 } else { 0 };
        self.screen.print(b"No");
    }

    fn paint_named_list(&mut self, names: &[Vec<u8>; 4], col: u8, sel: u8, active: bool) {
        for i in 0..4u8 {
            self.screen.at(19 + i, col);
            self.screen.color = if active && i == sel { 5 } else { 0 };
            self.screen.put(b'1' + i);
            self.screen.put(b'-');
            self.screen.print(&names[i as usize]);
        }
    }

    fn paint_race_type(&mut self, t: &Texts, race: Option<u8>, typ: Option<u8>) {
        self.paint_named_list(&t.races, 9, race.unwrap_or(0), race.is_some());
        self.paint_named_list(&t.types, 24, typ.unwrap_or(0), typ.is_some());
    }

    fn reprint_all_stats(&mut self) {
        for i in 0..6 {
            self.reprint_stat(i);
        }
    }

    fn apply_easy_bonuses(&mut self, sex: Option<u8>, race: Option<u8>, typ: Option<u8>) {
        for i in 0..6 {
            self.record[STAT_BASE + i] = self.easy_base[i];
        }
        if let Some(s) = sex {
            if s == 0 {
                self.record[STAT_BASE] = add_daa(self.record[STAT_BASE], 0x05);
            } else {
                self.record[STAT_BASE + 3] = add_daa(self.record[STAT_BASE + 3], 0x10);
            }
        }
        if let Some(r) = race {
            // Human INT, Elf AGI, Dwarf STR, Hobbit WIS — same as the original.
            let (stat, add) = match r {
                0 => (5, 0x05),
                1 => (1, 0x05),
                2 => (0, 0x05),
                _ => (4, 0x10),
            };
            self.record[STAT_BASE + stat] = add_daa(self.record[STAT_BASE + stat], add);
        }
        if let Some(c) = typ {
            // Fighter STR, Cleric WIS, Wizard INT, Thief AGI — same as the original.
            let (stat, add) = match c {
                0 => (0, 0x15),
                1 => (4, 0x10),
                2 => (5, 0x10),
                _ => (1, 0x10),
            };
            self.record[STAT_BASE + stat] = add_daa(self.record[STAT_BASE + stat], add);
        }
        self.reprint_all_stats();
    }

    fn confirm_easy_sex(&mut self, t: &Texts, sel: u8) {
        let (text, al) = if sel == 0 { (&t.male, b'M') } else { (&t.female, b'F') };
        self.record[0x10] = al;
        self.fill_row(0x0B, 0x14, 14);
        self.screen.at(0x0B, 0x14);
        self.screen.color = 3;
        self.screen.print(text);
        self.apply_easy_bonuses(Some(sel), None, None);
        self.paint_race_type(t, Some(0), None);
        self.paint_easy_hint(b"LEFT/RIGHT  ENTER to choose  ESC back");
        self.phase = Phase::Easy(Easy::Race { sel: 0 });
    }

    fn confirm_easy_race(&mut self, t: &Texts, sel: u8) {
        self.record[0x12] = sel;
        self.fill_row(0x0C, 0x14, 14);
        self.screen.at(0x0C, 0x14);
        self.screen.color = 3;
        self.screen.print(&t.races[sel as usize]);
        self.apply_easy_bonuses(Some(if self.record[0x10] == b'M' { 0 } else { 1 }), Some(sel), None);
        self.paint_race_type(t, None, Some(0));
        self.paint_easy_hint(b"LEFT/RIGHT  ENTER to choose  ESC back");
        self.phase = Phase::Easy(Easy::Type { sel: 0 });
    }

    fn confirm_easy_type(&mut self, t: &Texts, sel: u8) {
        self.record[0x11] = sel;
        self.fill_row(0x0D, 0x14, 14);
        self.screen.at(0x0D, 0x14);
        self.screen.color = 3;
        self.screen.print(&t.types[sel as usize]);
        let sex = if self.record[0x10] == b'M' { 0 } else { 1 };
        self.apply_easy_bonuses(Some(sex), Some(self.record[0x12]), Some(sel));
        self.paint_race_type(t, None, None);
        self.begin_name(t);
    }

    fn easy_key(&mut self, t: &Texts, k: Key) -> Outcome {
        let al = k.ascii.to_ascii_uppercase();
        let arrow = k.ascii == 0;
        match self.phase {
            Phase::Easy(Easy::Stat { index }) => {
                if arrow && k.scan == 0x48 {
                    self.mark_stat(index, false);
                    let n = if index == 0 { 5 } else { index - 1 };
                    self.mark_stat(n, true);
                    self.phase = Phase::Easy(Easy::Stat { index: n });
                } else if arrow && k.scan == 0x50 {
                    self.mark_stat(index, false);
                    let n = if index == 5 { 0 } else { index + 1 };
                    self.mark_stat(n, true);
                    self.phase = Phase::Easy(Easy::Stat { index: n });
                } else if arrow && k.scan == 0x4D {
                    self.adjust_stat(index, true);
                } else if arrow && k.scan == 0x4B {
                    self.adjust_stat(index, false);
                } else if al == b' ' || al == 0x0D {
                    for i in 0..6 {
                        self.easy_base[i] = self.record[STAT_BASE + i];
                    }
                    self.mark_stat(index, false);
                    self.paint_sex_choices(t, 0);
                    self.paint_easy_hint(b"LEFT/RIGHT  ENTER to choose  ESC back");
                    self.phase = Phase::Easy(Easy::Sex { sel: 0 });
                } else {
                    // ignored (Tab no longer switches to typed entry)
                }
            }
            Phase::Easy(Easy::Sex { sel }) => {
                if al == 0x1B {
                    self.fill_row(0x0B, 0x14, 14);
                    self.screen.at(0x0B, 0x14);
                    self.mark_stat(0, true);
                    self.paint_easy_hint(b"UP/DN  LEFT/RIGHT  SPACE next");
                    self.phase = Phase::Easy(Easy::Stat { index: 0 });
                } else if (arrow && (k.scan == 0x4B || k.scan == 0x4D || k.scan == 0x48 || k.scan == 0x50)) || al == b' ' {
                    if al != b' ' {
                        let n = 1 - sel;
                        self.paint_sex_choices(t, n);
                        self.phase = Phase::Easy(Easy::Sex { sel: n });
                    }
                    if al == b' ' {
                        self.confirm_easy_sex(t, sel);
                    }
                } else if al == 0x0D {
                    self.confirm_easy_sex(t, sel);
                } else if al == b'M' {
                    self.confirm_easy_sex(t, 0);
                } else if al == b'F' {
                    self.confirm_easy_sex(t, 1);
                }
            }
            Phase::Easy(Easy::Race { sel }) => {
                if al == 0x1B {
                    let sex = if self.record[0x10] == b'M' { 0 } else { 1 };
                    self.apply_easy_bonuses(None, None, None);
                    self.paint_race_type(t, None, None);
                    self.paint_sex_choices(t, sex);
                    self.paint_easy_hint(b"LEFT/RIGHT  ENTER to choose  ESC back");
                    self.phase = Phase::Easy(Easy::Sex { sel: sex });
                } else if arrow && (k.scan == 0x4B || k.scan == 0x48) {
                    let n = if sel == 0 { 3 } else { sel - 1 };
                    self.paint_race_type(t, Some(n), None);
                    self.phase = Phase::Easy(Easy::Race { sel: n });
                } else if arrow && (k.scan == 0x4D || k.scan == 0x50) {
                    let n = if sel == 3 { 0 } else { sel + 1 };
                    self.paint_race_type(t, Some(n), None);
                    self.phase = Phase::Easy(Easy::Race { sel: n });
                } else if al == 0x0D || al == b' ' {
                    self.confirm_easy_race(t, sel);
                } else if (b'1'..=b'4').contains(&al) {
                    self.confirm_easy_race(t, al - b'1');
                }
            }
            Phase::Easy(Easy::Type { sel }) => {
                if al == 0x1B {
                    let sex = if self.record[0x10] == b'M' { 0 } else { 1 };
                    let race = self.record[0x12];
                    self.apply_easy_bonuses(Some(sex), Some(race), None);
                    self.fill_row(0x0D, 0x14, 14);
                    self.paint_race_type(t, Some(race), None);
                    self.paint_easy_hint(b"LEFT/RIGHT  ENTER to choose  ESC back");
                    self.phase = Phase::Easy(Easy::Race { sel: race });
                } else if arrow && (k.scan == 0x4B || k.scan == 0x48) {
                    let n = if sel == 0 { 3 } else { sel - 1 };
                    self.paint_race_type(t, None, Some(n));
                    self.phase = Phase::Easy(Easy::Type { sel: n });
                } else if arrow && (k.scan == 0x4D || k.scan == 0x50) {
                    let n = if sel == 3 { 0 } else { sel + 1 };
                    self.paint_race_type(t, None, Some(n));
                    self.phase = Phase::Easy(Easy::Type { sel: n });
                } else if al == 0x0D || al == b' ' {
                    self.confirm_easy_type(t, sel);
                } else if (b'1'..=b'4').contains(&al) {
                    self.confirm_easy_type(t, al - b'1');
                }
            }
            Phase::Easy(Easy::Satisfactory { sel }) => {
                if al == b'Y' || (sel == 0 && (al == 0x0D || al == b' ')) {
                    return self.accept_creation();
                }
                if al == b'N' || (sel == 1 && (al == 0x0D || al == b' ')) {
                    self.begin_generation(t);
                    return Outcome::Continue;
                }
                if arrow && (k.scan == 0x4B || k.scan == 0x4D || k.scan == 0x48 || k.scan == 0x50) {
                    let n = 1 - sel;
                    self.paint_yes_no(n);
                    self.phase = Phase::Easy(Easy::Satisfactory { sel: n });
                }
            }
            _ => {}
        }
        Outcome::Continue
    }
}

/// What the original does on death (0x0E62): hits, food (with hundredths),
/// experience and gold are zeroed. The program then reads keys forever; only
/// the Alt hot keys leave.
pub fn apply_death(record: &mut [u8]) {
    for b in &mut record[0x1B..=0x23] {
        *b = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> Vec<u8> {
        // Synthetic layout: every inline string is a call operand.
        let mut e = vec![0u8; 0x8200];
        let mut put = |o: usize, s: &[u8]| {
            e[o - 3] = 0xE8;
            e[o..o + s.len()].copy_from_slice(s);
            e[o + s.len()] = 0;
        };
        put(off::CHAR_EXISTS, b"Exists");
        put(off::HEADER, b"HDR");
        put(off::POINTS_LABEL, b"\r\nPts : ");
        put(off::BODY, b"\r\nS\rA\rT\rC\rW\rI");
        put(off::MALE, b"M!");
        put(off::FEMALE, b"F!");
        for (i, o) in off::RACES.iter().enumerate() {
            put(*o, &[b'r', b'0' + i as u8]);
        }
        for (i, o) in off::TYPES.iter().enumerate() {
            put(*o, &[b't', b'0' + i as u8]);
        }
        put(off::NAME_BLANK, b"      ");
        put(off::BEEP, b"\x07\x07\x07");
        put(off::NO_CHARACTER, b"None");
        put(off::CREATE_Q, b"Create?");
        put(off::REPLACE_Q, b"Replace?");
        put(off::DEAD_PREFIX, b"\x8d\x8d");
        put(off::DEAD, b" is dead!\x8d");
        put(off::TITLE_TYPE, b"Type");
        for o in off::TITLE_CHOICES {
            put(o, b"choice");
        }
        put(off::TITLE_PROMPT, b"Choice:");
        put(off::TITLE_ULTIMA, b"Ultima");
        put(off::TITLE_REVENGE, b"Revenge");
        put(off::TITLE_OF_THE, b"of  the");
        put(off::TITLE_ENCHANTRESS, b"Enchantress");
        put(off::TITLE_COPYRIGHT, b"(C)");
        put(off::TITLE_AND_ORIGIN, b"and Origin");
        e[off::KEY_TABLE..off::KEY_TABLE + 8].copy_from_slice(&[0x48, 0x0E, 0x50, 0x19, 0x4D, 0x05, 0x4B, 0x17]);
        e
    }

    fn keys(s: &str) -> Vec<Key> {
        s.bytes().map(|b| Key::new(b, 0)).collect()
    }

    fn feed(f: &mut FrontEnd, t: &Texts, s: &str) -> Outcome {
        let mut last = Outcome::Continue;
        for k in keys(s) {
            last = f.key(t, k);
        }
        last
    }

    #[test]
    fn bcd_helpers_match_x86() {
        assert_eq!(add_daa(0x90, 0x10), 0x00);
        assert_eq!(add_daa(0x95, 0x15), 0x10);
        assert_eq!(add_daa(0x15, 0x05), 0x20);
        assert_eq!(sub_das(0x90, 0x15), (0x75, false));
        assert_eq!(sub_das(0x10, 0x15), (0x95, true));
        assert_eq!(sub_das(0x15, 0x15), (0x00, false));
    }

    #[test]
    fn generation_applies_bonuses_and_start_record() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut f = FrontEnd::create(&t, &[0; 256], &[0; 256]);
        easy_allocate(&mut f, &t, [0x15, 0x15, 0x15, 0x15, 0x15, 0x15]);
        assert_eq!(feed(&mut f, &t, "m11Tali\ry"), Outcome::Created);
        let expected = apply_creation_rules(&[0; 256], [0x15, 0x15, 0x15, 0x15, 0x15, 0x15], b'M', 0, 0, b"Tali");
        assert_eq!(f.record, expected, "cursor path must match the original rules");
        let r = f.record;
        assert_eq!(&r[0..4], b"Tali");
        assert_eq!(r[0x10], b'M');
        assert_eq!((r[0x11], r[0x12]), (0, 0));
        assert_eq!(&r[0x15..0x1B], &[0x35, 0x15, 0x15, 0x15, 0x15, 0x20]);
        assert_eq!((r[0x13], r[0x1B], r[0x1D], r[0x22], r[0x24], r[0x25]), (2, 4, 4, 4, 0x14, 0x14));
    }

    #[test]
    fn invalid_type_keys_corrupt_race_and_stats_wrap() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut f = FrontEnd::reference_create(&t, &[0; 256], &[0; 256]);
        feed(&mut f, &t, "909");
        // 90 then '9' starts the second stat: 90 used, any further stat beeps.
        assert_eq!(feed(&mut f, &t, "0"), Outcome::Continue);
        assert_eq!(f.points, 0x90, "over-spend restarts generation");
        feed(&mut f, &t, "801010");
        assert_eq!(f.phase, Phase::Stat { index: 0, first: None }, "third stat over-spends and restarts");
        feed(&mut f, &t, "401010101010f3x1");
        assert_eq!(f.record[0x12], 0x02u8.wrapping_sub(0x31), "one invalid type key subtracts again");
        assert_eq!(f.record[0x11], 0);
        assert_eq!(f.record[0x15], add_daa(add_daa(0x40, 0x05), 0x15));
    }

    #[test]
    fn name_backspace_restarts_but_keeps_first_byte() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut f = FrontEnd::create(&t, &[0; 256], &[0; 256]);
        easy_allocate(&mut f, &t, [0x15, 0x15, 0x15, 0x15, 0x15, 0x15]);
        feed(&mut f, &t, "m11ab\x08\r");
        assert_eq!(&f.record[0..2], b"a\0");
        assert_eq!(feed(&mut f, &t, "n"), Outcome::Continue);
        easy_allocate(&mut f, &t, [0x15, 0x15, 0x15, 0x15, 0x15, 0x15]);
        feed(&mut f, &t, "f24abcdefghijklm");
        assert_eq!(&f.record[0..13], b"abcdefghijkl\0");
        assert!(matches!(f.phase, Phase::Easy(Easy::Satisfactory { .. })), "twelve characters end the name");
    }

    #[test]
    fn existing_character_replace_and_hot_keys() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut saved = [0u8; 256];
        saved[..3].copy_from_slice(b"Old");
        let mut template = [0u8; 256];
        template[0x40] = 7;
        let mut f = FrontEnd::create(&t, &saved, &template);
        assert!(f.screen.lines()[9].contains("Exists"));
        assert_eq!(feed(&mut f, &t, "y"), Outcome::Continue);
        assert_eq!(f.record[0x40], 7, "replacing reloads the root template");
        let mut f = FrontEnd::create(&t, &saved, &template);
        assert_eq!(feed(&mut f, &t, "qn"), Outcome::Restart);
        assert!(FrontEnd::play_check(&t, &saved, &template).is_none());
        let mut f = FrontEnd::play_check(&t, &[0; 256], &template).unwrap();
        assert_eq!(f.key(&t, Key::new(0, 0x2D)), Outcome::Exit);
        assert_eq!(f.key(&t, Key::new(0x13, 0x1F)), Outcome::Continue, "Ctrl-S is consumed");
        assert_eq!(f.key(&t, Key::new(0, 0x13)), Outcome::Play);
        let mut title = FrontEnd::title(&t, &saved, &template);
        assert!(title.screen.lines()[1].contains("Ultima"));
        assert!(title.screen.lines()[3].contains("Revenge"));
        assert_eq!(title.screen.cells[1][15].1, 1);
        assert_eq!(title.key(&t, Key::new(b'p', 0x19)), Outcome::Play);
        assert_eq!(title.key(&t, Key::new(b'x', 0)), Outcome::Continue, "any other key redraws the title");
        assert!(title.screen.lines()[1].contains("Ultima"));
        let mut dead = saved;
        dead[0x1B..0x24].fill(0x99);
        apply_death(&mut dead);
        assert!(dead[0x1B..0x24].iter().all(|&b| b == 0));
        assert_eq!(t.death_message("Tali"), "Tali is dead!");
    }

    fn arrow(scan: u8) -> Key {
        Key::new(0, scan)
    }

    fn feed_keys(f: &mut FrontEnd, t: &Texts, keys: &[Key]) -> Outcome {
        let mut last = Outcome::Continue;
        for &k in keys {
            last = f.key(t, k);
        }
        last
    }

    fn easy_allocate(f: &mut FrontEnd, t: &Texts, stats: [u8; 6]) {
        for i in 0..6 {
            if i > 0 {
                f.key(t, arrow(0x50));
            }
            while f.record[STAT_BASE + i] < stats[i] {
                f.key(t, arrow(0x4D));
            }
            while f.record[STAT_BASE + i] > stats[i] {
                f.key(t, arrow(0x4B));
            }
        }
        f.key(t, Key::new(b' ', 0x39));
    }

    #[test]
    fn creator_matches_original_rules() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut template = [0u8; 256];
        template[0x3E] = 0xFF;
        template[0x40] = 7;
        template[0x7F] = 0xAB;

        let mut f = FrontEnd::create(&t, &[0; 256], &template);
        assert!(matches!(f.phase, Phase::Easy(Easy::Stat { index: 0 })));
        assert_eq!(f.points, 0x30);
        assert_eq!(&f.record[STAT_BASE..STAT_BASE + 6], &[0x10, 0x10, 0x10, 0x10, 0x10, 0x10]);
        easy_allocate(&mut f, &t, [0x20, 0x15, 0x15, 0x15, 0x10, 0x10]);
        // Female, Elf, Cleric, name, Yes.
        assert_eq!(feed_keys(&mut f, &t, &[Key::new(b'f', 0x21), Key::new(b'2', 3), Key::new(b'2', 3)]), Outcome::Continue);
        assert_eq!(feed(&mut f, &t, "Tali\ry"), Outcome::Created);
        let expected = apply_creation_rules(&[0; 256], [0x20, 0x15, 0x15, 0x15, 0x10, 0x10], b'F', 1, 1, b"Tali");
        assert_eq!(f.record, expected, "the cursor screen must write the same PLAYER.U2 as the original rules");

        // Replacing an existing character starts from the root template, so
        // bytes the original never touches must still match.
        let mut saved = [0u8; 256];
        saved[0] = b'X';
        let mut f = FrontEnd::create(&t, &saved, &template);
        assert_eq!(f.key(&t, Key::new(b'y', 0x15)), Outcome::Continue);
        easy_allocate(&mut f, &t, [0x20, 0x15, 0x15, 0x15, 0x10, 0x10]);
        assert_eq!(feed_keys(&mut f, &t, &[Key::new(b'f', 0x21), Key::new(b'2', 3), Key::new(b'2', 3)]), Outcome::Continue);
        assert_eq!(feed(&mut f, &t, "Tali\ry"), Outcome::Created);
        let expected = apply_creation_rules(&template, [0x20, 0x15, 0x15, 0x15, 0x10, 0x10], b'F', 1, 1, b"Tali");
        assert_eq!(f.record, expected, "replace path must also match, including template bytes");
        assert_eq!(f.record[0x3E], 0xFF);
        assert_eq!(f.record[0x40], 7);

        // Leftover points and the male/human/fighter bonuses.
        let mut f = FrontEnd::create(&t, &[0; 256], &template);
        easy_allocate(&mut f, &t, [0x10, 0x10, 0x10, 0x10, 0x10, 0x10]);
        assert_eq!(feed(&mut f, &t, "m11Hero\ry"), Outcome::Created);
        assert_eq!(f.record, apply_creation_rules(&[0; 256], [0x10, 0x10, 0x10, 0x10, 0x10, 0x10], b'M', 0, 0, b"Hero"));

        // Highlight + Enter (not letters) still matches the same rules.
        let mut f = FrontEnd::create(&t, &[0; 256], &template);
        easy_allocate(&mut f, &t, [0x40, 0x10, 0x10, 0x10, 0x10, 0x10]);
        // Sex starts on Male; Enter confirms. Race: Down, Down to Dwarf, Enter. Type starts on Fighter; Enter.
        assert_eq!(feed_keys(&mut f, &t, &[Key::new(0x0D, 0x1C), arrow(0x50), arrow(0x50), Key::new(0x0D, 0x1C), Key::new(0x0D, 0x1C),],), Outcome::Continue);
        assert_eq!(feed(&mut f, &t, "Ulf\ry"), Outcome::Created);
        assert_eq!(f.record, apply_creation_rules(&[0; 256], [0x40, 0x10, 0x10, 0x10, 0x10, 0x10], b'M', 2, 0, b"Ulf"));
    }

    #[test]
    fn creator_enforces_min_max_and_pool() {
        let t = Texts::from_exe_bytes(&exe()).unwrap();
        let mut f = FrontEnd::create(&t, &[0; 256], &[0; 256]);
        f.key(&t, arrow(0x4B));
        assert_eq!(f.record[STAT_BASE], 0x10, "cannot go below 10");
        assert_eq!(f.points, 0x30);
        // 30 points into Strength → 40, pool empty; further rights do nothing.
        for _ in 0..30 {
            f.key(&t, arrow(0x4D));
        }
        assert_eq!(f.record[STAT_BASE], 0x40);
        assert_eq!(f.points, 0);
        f.key(&t, arrow(0x4D));
        assert_eq!(f.record[STAT_BASE], 0x40);
        assert_eq!(f.points, 0);
        // Other stats stay at the minimum; leftover-zero is a legal finished pool.
        f.key(&t, Key::new(b' ', 0x39));
        assert!(matches!(f.phase, Phase::Easy(Easy::Sex { .. })));
    }
}
