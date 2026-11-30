//! The original text window (0x5203) and the Z)tats screen (0x4768),
//! independently implemented from docs/SPEC.md §28.
use crate::save::PlayerRecord;

/// One driver call made by the text system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOp {
    /// Driver 0x30: draw `ch` at (col, row) with attribute `attr`.
    Put { col: u8, row: u8, ch: u8, attr: u8 },
    /// Driver 0x33: scroll rows 20..=23, columns 0..=right, up one line.
    Scroll { right: u8 },
}

/// The text cursor and window registers (DS 0x2E col, 0x2F row, 0x31 right
/// margin, 0x54F left margin, 0x23E attribute).
#[derive(Debug, Clone)]
pub struct TextWriter {
    pub col: u8,
    pub row: u8,
    pub right: u8,
    pub left: u8,
    pub attr: u8,
    pub ops: Vec<TextOp>,
}

impl TextWriter {
    pub fn new() -> Self {
        TextWriter { col: 0, row: 0, right: 0x28, left: 0, attr: 0, ops: Vec::new() }
    }
    fn newline(&mut self) {
        self.row = self.row.wrapping_add(1);
        if self.row == 0x18 {
            self.ops.push(TextOp::Scroll { right: self.right });
            self.row -= 1;
        }
    }
    /// 0x5203: CR returns to the left margin and advances; LF advances;
    /// anything else is drawn and wraps past the right margin.
    pub fn put(&mut self, ch: u8) {
        match ch & 0x7F {
            0x0D => {
                self.col = self.left;
                self.newline();
            }
            0x0A => self.newline(),
            c => {
                self.ops.push(TextOp::Put { col: self.col, row: self.row, ch: c, attr: self.attr });
                self.col = self.col.wrapping_add(1);
                if self.right < self.col {
                    self.col = self.left;
                    self.newline();
                }
            }
        }
    }
    pub fn text(&mut self, s: &[u8]) {
        for &c in s {
            self.put(c);
        }
    }
    /// 0x55B5: two BCD digits.
    pub fn bcd(&mut self, v: u8) {
        self.put((v >> 4) | 0x30);
        self.put((v & 15) | 0x30);
    }
    /// 0x53EB: move the cursor.
    pub fn at(&mut self, col: u8, row: u8) {
        self.col = col;
        self.row = row;
    }
    /// Bytes currently on this row, columns 0..col, from the ops list.
    pub fn current_line(&self) -> Vec<u8> {
        let mut line = vec![b' '; self.col as usize];
        for op in &self.ops {
            if let TextOp::Put { col, row, ch, .. } = *op {
                if row == self.row && (col as usize) < line.len() {
                    line[col as usize] = ch;
                }
            }
        }
        line
    }
}

impl Default for TextWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl TextWriter {
    /// Play-screen message window (0x52F9 / 0x0A7E): rows 20..=23, attribute
    /// 0, right margin 0x1D so the status column at 30 is not overwritten.
    /// After a status redraw the cursor is (0, 23).
    pub fn message_area() -> Self {
        TextWriter { col: 0, row: 23, right: PLAY_RIGHT, left: 0, attr: 0, ops: Vec::new() }
    }
    /// Drop every put/scroll and return to a fresh play message window
    /// (row 23, column 0, attribute 0, right margin 0x1D). The space view
    /// does this before "Hyperwarp engaged!" so the launch headings, which
    /// were printed on the overhead screen, do not remain under the starfield.
    pub fn clear_message_window(&mut self) {
        *self = Self::message_area();
    }
    /// Ending text (SPEC §27) uses the same four rows and the full width
    /// (right margin 0x28). It does not change the attribute: a mid-game
    /// command cursor is already attribute 0 (cyan on the EGA table).
    /// Isolated ending references start at row 0 only because their DS is
    /// the EXE default, not a mid-game cursor.
    pub fn ensure_message_window(&mut self) {
        if self.row < 20 {
            self.row = 23;
            self.col = self.left;
        }
        self.right = 0x28;
    }
    /// Replay puts and scrolls into a short ops list of the visible 4-line
    /// window so a long session does not re-blit thousands of commands.
    pub fn compact(&mut self) {
        if self.ops.len() < 400 {
            return;
        }
        let mut cells = [[(b' ', 0u8); 40]; 25];
        for op in &self.ops {
            match *op {
                TextOp::Put { col, row, ch, attr } if (row as usize) < 25 && (col as usize) < 40 => {
                    cells[row as usize][col as usize] = (ch, attr);
                }
                TextOp::Scroll { right } => {
                    let rgt = (right as usize).min(39);
                    for r in 20..23 {
                        let src = cells[r + 1][..=rgt].to_vec();
                        cells[r][..=rgt].copy_from_slice(&src);
                    }
                    for c in 0..=rgt {
                        cells[23][c] = (b' ', 0);
                    }
                }
                _ => {}
            }
        }
        self.ops.clear();
        for row in 20..24u8 {
            for col in 0..40u8 {
                let (ch, attr) = cells[row as usize][col as usize];
                if ch != b' ' || attr != 0 {
                    self.ops.push(TextOp::Put { col, row, ch, attr });
                }
            }
        }
    }
}

/// Right margin of play-screen messages after 0x52F9 restores DS 0x31.
pub const PLAY_RIGHT: u8 = 0x1D;
/// Column of the H.P./Food/Exp./Gold labels (DS 0x2E = 0x1E).
pub const STATUS_COL: u8 = 0x1E;

/// 0x52F9: stamp the four status fields at column 30 of rows 20..=23.
/// Hits and Food use attribute 7 on EGA (4 on CGA) when the high BCD byte
/// is 0; labels, Exp., Gold and the reset afterwards use attribute 0.
/// Four packed-BCD digits are always printed, including leading zeros
/// (0x53A5 / 0x55B5).
pub fn status_ops(hits: [u8; 2], food: [u8; 2], exp: [u8; 2], gold: [u8; 2], ega: bool) -> Vec<TextOp> {
    let mut w = TextWriter { col: STATUS_COL, row: 20, right: 0x28, left: 0, attr: 0, ops: Vec::new() };
    let warn = if ega { 7 } else { 4 };
    let mut pair = |row: u8, label: &[u8], bytes: [u8; 2], tint: bool| {
        w.at(STATUS_COL, row);
        w.attr = 0;
        w.text(label);
        w.attr = if tint && bytes[0] == 0 { warn } else { 0 };
        w.bcd(bytes[0]);
        w.bcd(bytes[1]);
        w.attr = 0;
    };
    pair(20, b"H.P.=", hits, true);
    pair(21, b"Food=", food, true);
    pair(22, b"Exp.=", exp, false);
    pair(23, b"Gold=", gold, false);
    w.ops
}

/// Space status column (file 0x6BB0 path): the cursor is set to column 30
/// (0x1E) of rows 20..=23 and each label is printed with two leading spaces
/// ("  Fuel=" …), so the visible text occupies columns 32..=38. Two BCD
/// digits follow, all in attribute 0. This replaces the H.P./Food/Exp./Gold
/// block for the whole space session (launch, warp, orbit and prompts).
pub fn space_status_ops(fuel: u8, coords: [u8; 3]) -> Vec<TextOp> {
    let mut w = TextWriter { col: STATUS_COL, row: 20, right: 0x28, left: 0, attr: 0, ops: Vec::new() };
    let mut pair = |row: u8, label: &[u8], value: u8| {
        w.at(STATUS_COL, row);
        w.attr = 0;
        w.text(label);
        w.bcd(value);
    };
    pair(20, b"  Fuel=", fuel);
    pair(21, b"  Xeno=", coords[0]);
    pair(22, b"  Yako=", coords[1]);
    pair(23, b"  Zabo=", coords[2]);
    w.ops
}

/// The 256 strings printed by 0x528C (index n: the text after the n-th NUL
/// from file offset 0x4E60; index 0 is left empty).
pub fn name_strings(exe: &[u8]) -> Vec<Vec<u8>> {
    let names = crate::crawl::table_names(exe);
    names
        .iter()
        .map(|&o| {
            let start = o as usize;
            if start == 0 || start >= exe.len() {
                return Vec::new();
            }
            let end = exe[start..].iter().position(|&b| b == 0).map_or(exe.len(), |e| start + e);
            exe[start..end].to_vec()
        })
        .collect()
}

/// Z)tats: every driver character/scroll of the screen, from the clear
/// (0x4C1C) to the key wait. The caller restores the view afterwards.
pub fn ztats(p: &PlayerRecord, names: &[Vec<u8>]) -> Vec<TextOp> {
    let b = |o: usize| p.byte(o);
    let mut w = TextWriter::new();
    let nm = |w: &mut TextWriter, n: u8| {
        let s = names.get(n as usize).cloned().unwrap_or_default();
        w.text(&s);
    };
    w.left = 1;
    w.col = 1;
    w.right = 0x26;
    // Name (attribute 2), then the level line in the same attribute.
    w.attr = 2;
    let n = p.raw.iter().position(|&c| c == 0).unwrap_or(p.raw.len());
    let own = p.raw[..n].to_vec();
    w.text(&own);
    w.text(b"\rA Level ");
    w.bcd(b(0x20));
    w.put(b' ');
    w.text(if b(0x10) == b'M' { b"Male" } else { b"Female" });
    w.put(b' ');
    nm(&mut w, b(0x12).wrapping_add(0x44));
    w.put(b' ');
    nm(&mut w, b(0x11).wrapping_add(0x48));
    w.text(b"\r\r");
    // Labelled fields: label in attribute 0, a name in 5 or a count in 6,
    // then the cursor moves to the next field's position.
    let label = |w: &mut TextWriter, s: &[u8]| {
        w.attr = 0;
        w.text(s);
    };
    let count = |w: &mut TextWriter, v: u8| {
        w.attr = 6;
        w.bcd(v);
    };
    label(&mut w, b"  WEAPON-");
    w.attr = 5;
    nm(&mut w, b(0x2B).wrapping_add(0x13));
    w.at(0x1D, 3);
    label(&mut w, b"Torches-");
    count(&mut w, b(0x2E));
    w.at(1, 4);
    label(&mut w, b"  ARMOUR-");
    w.attr = 5;
    nm(&mut w, b(0x2C).wrapping_add(0x1D));
    w.at(0x20, 4);
    label(&mut w, b"Keys-");
    count(&mut w, b(0x2F));
    w.at(4, 5);
    label(&mut w, b"SPELL-");
    w.attr = 5;
    nm(&mut w, b(0x2D).wrapping_add(0x24));
    w.at(0x1F, 5);
    label(&mut w, b"Tools-");
    count(&mut w, b(0x30));
    // Attributes: name (attribute 0), '-', BCD value, then the next position.
    for (index, value, col, row) in [(0x3E, 0x15, 2, 7), (0x3F, 0x16, 0x10, 6), (0x40, 0x17, 0x0F, 7), (0x41, 0x18, 0x1E, 6), (0x42, 0x19, 0x1D, 7), (0x43, 0x1A, 1, 9)] {
        if index == 0x3E {
            w.at(1, 6);
        }
        w.attr = 0;
        nm(&mut w, index);
        w.put(b'-');
        count(&mut w, b(value));
        w.at(col, row);
    }
    // Owned lists in attribute 3 headings.
    let list = |w: &mut TextWriter, head: &[u8], base: usize, range: std::ops::Range<u8>, offset: u8, suffix: &dyn Fn(u8) -> &'static [u8]| {
        w.attr = 3;
        w.text(head);
        for i in range {
            let v = b(base + i as usize);
            if v == 0 {
                continue;
            }
            w.attr = 0;
            nm(w, i.wrapping_add(offset));
            w.text(suffix(i));
            count(w, v);
            w.put(b' ');
        }
    };
    list(&mut w, b"Weapons: ", 0x40, 1..10, 0x13, &|_| b"s-");
    w.at(1, 0x0C);
    list(&mut w, b"Armour: ", 0x60, 1..7, 0x1D, &|_| b"-");
    w.at(1, 0x0E);
    list(&mut w, b"Spells: ", 0x80, 1..10, 0x24, &|_| b"s-");
    w.at(1, 0x12);
    list(&mut w, b"Items: ", 0xA0, 0..16, 0x2E, &|i| if i == 3 { b"-" } else { b"s-" });
    w.ops
}

/// The driver's attribute-to-colour table for text (EGA driver offset 0xF9).
pub fn text_colours(driver: &[u8]) -> Option<[u8; 8]> {
    driver.get(0xF9..0x101).map(|c| c.try_into().unwrap())
}

/// Text screen pixels (320×200 palette indices): the ops applied in order to
/// a cleared screen; scrolls move rows 20..=23 up within columns 0..=right.
pub fn render(ops: &[TextOp], colours: &[u8; 8]) -> Vec<u8> {
    render_with(ops, colours, &crate::font8x8::FONT8X8)
}

/// Like [`render`], with a caller-supplied 8×8 font (user dump or fallback).
pub fn render_with(ops: &[TextOp], colours: &[u8; 8], font: &crate::font8x8::Font) -> Vec<u8> {
    let mut px = vec![0u8; 320 * 200];
    render_into_with(ops, colours, &mut px, font);
    px
}

/// Draw `ops` into an existing 320×200 index buffer (for captions over a picture).
pub fn render_into(ops: &[TextOp], colours: &[u8; 8], px: &mut [u8]) {
    render_into_with(ops, colours, px, &crate::font8x8::FONT8X8);
}

/// Like [`render_into`], with a caller-supplied 8×8 font.
pub fn render_into_with(ops: &[TextOp], colours: &[u8; 8], px: &mut [u8], font: &crate::font8x8::Font) {
    const W: usize = 320;
    for op in ops {
        match *op {
            TextOp::Put { col, row, ch, attr } => {
                let (x0, y0) = (col as usize * 8, row as usize * 8);
                if x0 + 8 > W || y0 + 8 > 200 {
                    continue;
                }
                let glyph = font[(ch & 0x7F) as usize];
                let c = colours[attr as usize & 7];
                // Attribute 7 inverts the cell (SPEC §28). Attribute 15 (the
                // message window) also maps to table index 7 but is not described
                // as inverse, so only the exact attribute byte 7 is inverted.
                let invert = attr == 7;
                let (fg, bg) = if invert { (0, c) } else { (c, 0) };
                for (dy, bits) in glyph.iter().enumerate() {
                    for dx in 0..8 {
                        px[(y0 + dy) * W + x0 + dx] = if (bits >> dx) & 1 != 0 { fg } else { bg };
                    }
                }
            }
            TextOp::Scroll { right } => {
                let x1 = ((right as usize + 1) * 8).min(W);
                for y in 160..184 {
                    px.copy_within((y + 8) * W..(y + 8) * W + x1, y * W);
                }
                for y in 184..192 {
                    px[y * W..y * W + x1].fill(0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writer_wraps_at_the_right_margin_and_scrolls_the_bottom_window() {
        let mut w = TextWriter::new();
        w.left = 1;
        w.right = 3;
        w.at(1, 0x17);
        w.text(b"abcd");
        assert_eq!(w.ops[3], TextOp::Scroll { right: 3 });
        assert_eq!(w.ops[4], TextOp::Put { col: 1, row: 0x17, ch: b'd', attr: 0 });
        assert!(w.ops.contains(&TextOp::Scroll { right: 3 }));
        assert_eq!((w.col, w.row), (2, 0x17));
        let px = render(&w.ops, &[15; 8]);
        assert!(px.contains(&15));
    }

    #[test]
    fn clear_message_window_drops_prior_puts_and_resets_the_cursor() {
        let mut w = TextWriter::message_area();
        w.text(b"Launch--Rocket");
        w.text(&[0x0D]);
        w.text(b"Prepare for launch!");
        assert!(w.ops.iter().any(|o| matches!(o, TextOp::Put { ch: b'P', .. })));
        w.clear_message_window();
        assert!(w.ops.is_empty());
        assert_eq!((w.col, w.row, w.attr, w.right, w.left), (0, 23, 0, PLAY_RIGHT, 0));
        w.text(b"Hyperwarp engaged!");
        let line: String = w
            .ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { ch, .. } => Some(ch as char),
                _ => None,
            })
            .collect();
        assert_eq!(line, "Hyperwarp engaged!");
        assert!(!line.contains("Prepare"));
    }

    #[test]
    fn ending_poem_scrolls_in_the_message_window_in_attribute_0() {
        // Mid-game slay path: "Attack--East--HIT!!!" has just been drawn on
        // row 22; DEAD begins with two CRs, then 64 destruction frames, then
        // FORCE and SAVED (owned Upgrade study, SPEC §27).
        let mut w = TextWriter::message_area();
        w.ensure_message_window();
        w.at(20, 22);
        w.text(b"Attack--East--HIT!!!");
        w.text(crate::ending::DEAD.as_bytes());
        let after_dead: Vec<_> = w
            .ops
            .iter()
            .rev()
            .filter_map(|o| match *o {
                TextOp::Put { row, ch, attr, .. } => Some((row, ch, attr)),
                _ => None,
            })
            .take(24)
            .collect();
        assert!(after_dead.iter().all(|(_, _, a)| *a == 0));
        assert!(after_dead.iter().all(|(r, _, _)| *r == 23), "{after_dead:?}");
        assert_eq!(w.row, 23);
        w.text(crate::ending::FORCE.as_bytes());
        w.text(crate::ending::SAVED.as_bytes());
        let last: Vec<u8> = w
            .ops
            .iter()
            .rev()
            .filter_map(|o| match *o {
                TextOp::Put { row: 23, ch, .. } => Some(ch),
                TextOp::Scroll { .. } => None,
                TextOp::Put { .. } => None,
            })
            .take(29)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        assert_eq!(std::str::from_utf8(&last).unwrap(), "Found in Ultima ]I[-D ]II[-P!");
        assert_eq!((w.col, w.row, w.attr, w.right), (29, 23, 0, 0x28));
        let nscroll = w.ops.iter().filter(|o| matches!(o, TextOp::Scroll { right: 0x28 })).count();
        assert_eq!(nscroll, 9, "two CRs in DEAD plus trailing, then FORCE/SAVED");
    }

    #[test]
    fn attribute_7_inverts_the_cell_but_attribute_15_stays_white_on_black() {
        let colours = [1, 2, 3, 4, 5, 6, 7, 15];
        let inv = render(&[TextOp::Put { col: 0, row: 0, ch: b'A', attr: 7 }], &colours);
        let ink = render(&[TextOp::Put { col: 0, row: 0, ch: b'A', attr: 15 }], &colours);
        let glyph = crate::font8x8::FONT8X8[b'A' as usize];
        // Pick a pixel that is on in 'A' and one that is off.
        let mut on = None;
        let mut off = None;
        for (dy, bits) in glyph.iter().enumerate() {
            for dx in 0..8 {
                if (bits >> dx) & 1 != 0 {
                    on = Some(dy * 320 + dx);
                } else {
                    off = Some(dy * 320 + dx);
                }
            }
        }
        let on = on.expect("glyph A has ink");
        let off = off.expect("glyph A has a background pixel");
        assert_eq!((inv[on], inv[off]), (0, 15), "attr 7: black ink on colour-table white");
        assert_eq!((ink[on], ink[off]), (15, 0), "attr 15: white ink on black");
    }

    #[test]
    fn render_into_writes_over_an_existing_picture() {
        let mut px = vec![9u8; 320 * 200];
        render_into(&[TextOp::Put { col: 0, row: 0, ch: b' ', attr: 5 }], &[11, 13, 15, 13, 12, 12, 9, 15], &mut px);
        assert_eq!(px[0], 0, "a space blanks the 8×8 cell over the picture");
        assert_eq!(px[8], 9, "pixels outside the cell are left alone");
    }

    #[test]
    fn message_area_pixels_stay_in_rows_20_to_23() {
        let mut w = TextWriter::message_area();
        for line in [b"Cmd: Attack--East--" as &[u8], b"HIT!!!", b"It is the end of the beginning,", b"and the beginning of the end.", b"You have saved the universe."] {
            w.newline();
            w.text(line);
        }
        let px = render(&w.ops, &[15; 8]);
        assert_eq!(px.len(), 320 * 200);
        let mut ink_rows = vec![0u32; 25];
        for (i, &pix) in px.iter().enumerate() {
            if pix != 0 {
                ink_rows[i / 320 / 8] += 1;
            }
        }
        assert!(ink_rows[20..24].iter().any(|&n| n > 0), "the band should have glyphs");
        assert!(ink_rows[..20].iter().all(|&n| n == 0), "rows 0-19 must stay clear: {ink_rows:?}");
        assert_eq!(ink_rows[24], 0, "row 24 is not in the message window");
        assert!(w.ops.iter().any(|o| matches!(o, TextOp::Scroll { right: PLAY_RIGHT })));
        assert!(w.ops.iter().all(|o| match o {
            TextOp::Put { row, attr, .. } => (20..=23).contains(row) && *attr == 0,
            TextOp::Scroll { right } => *right == PLAY_RIGHT,
        }));
    }

    #[test]
    fn wrap_at_play_margin_uses_columns_0_through_29() {
        // 0x5203: after inc col, cmp right,col / jb CR. Right 0x1D therefore
        // draws columns 0..=29 and wraps on the increment to 30, flush with
        // the status labels at column 30.
        let mut w = TextWriter::message_area();
        w.at(0, 23);
        w.text(b"012345678901234567890123456789X");
        let cols: Vec<u8> = w
            .ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { row: 23, col, ch: b'X', .. } => Some(col),
                _ => None,
            })
            .collect();
        assert!(w.ops.iter().any(|o| matches!(o, TextOp::Scroll { right: PLAY_RIGHT })));
        assert_eq!(cols, vec![0], "the 31st character wraps to column 0 of the next message row, never column 30");
        assert!(cols.iter().all(|&c| c < 30));
        let last_on_23: Option<u8> = w
            .ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { row: 23, col, ch, .. } if ch != b'X' => Some(col),
                _ => None,
            })
            .max();
        assert_eq!(last_on_23, Some(29));
        let xcol: Vec<(u8, u8)> = w
            .ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { row, col, ch: b'X', .. } => Some((row, col)),
                _ => None,
            })
            .collect();
        assert_eq!(xcol, vec![(23, 0)]);
    }

    #[test]
    fn status_ops_puts_labels_and_four_bcd_digits() {
        let ops = status_ops([0x04, 0x00], [0x00, 0x14], [0x00, 0x00], [0x12, 0x34], true);
        let line = |row: u8| -> String {
            ops.iter()
                .filter_map(|o| match *o {
                    TextOp::Put { row: r, ch, col, .. } if r == row && col >= STATUS_COL => Some(ch as char),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(line(20), "H.P.=0400");
        assert_eq!(line(21), "Food=0014");
        assert_eq!(line(22), "Exp.=0000");
        assert_eq!(line(23), "Gold=1234");
        // Food high byte is 0: the four digits are attribute 7 on EGA.
        let food_digits: Vec<u8> = ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { row: 21, col, attr, .. } if col >= STATUS_COL + 5 => Some(attr),
                _ => None,
            })
            .collect();
        assert_eq!(food_digits, vec![7, 7, 7, 7]);
        // Hits high byte is 0x04: attribute 0.
        let hit_digits: Vec<u8> = ops
            .iter()
            .filter_map(|o| match *o {
                TextOp::Put { row: 20, col, attr, .. } if col >= STATUS_COL + 5 => Some(attr),
                _ => None,
            })
            .collect();
        assert_eq!(hit_digits, vec![0, 0, 0, 0]);
    }

    #[test]
    fn space_status_ops_stamps_two_space_labels_and_two_bcd_digits() {
        let ops = space_status_ops(0x11, [6, 2, 3]);
        let line = |row: u8| -> String {
            ops.iter()
                .filter_map(|o| match *o {
                    TextOp::Put { row: r, ch, col, .. } if r == row && col >= STATUS_COL => Some(ch as char),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(line(20), "  Fuel=11");
        assert_eq!(line(21), "  Xeno=06");
        assert_eq!(line(22), "  Yako=02");
        assert_eq!(line(23), "  Zabo=03");
        // Visible label starts at column 32; columns 30-31 are the two spaces.
        let first = ops.iter().find_map(|o| match *o {
            TextOp::Put { row: 20, col, ch: b'F', .. } => Some(col),
            _ => None,
        });
        assert_eq!(first, Some(STATUS_COL + 2));
    }
}
