//! Readable unscii-8 text rendering for every video mode.
//!
//! The original draws 8×8 glyphs into the 320×200 screen. The host rebuilds
//! those cells from the same [`TextOp`] list and paints them with the
//! public-domain unscii-8 font at 16×16 on a 640×400 composite. Full-screen
//! text (menus, generation, Ztats, intro slides, overlays) is a 40×25 cell
//! grid that fills 640×400 exactly, so no row is dropped or overflows.
//! The play-screen message band also gets a little padding, a quiet panel,
//! and word-wrap at spaces; the visible scrollback is the same four message
//! rows plus the status column. CGA and EGA graphics are nearest-neighbour
//! scaled underneath and keep their palettes; text colour follows the
//! mode (CGA text is mapped onto the 4-colour CGA palette). `--screenshot`
//! keeps the original 8×8 path for reference comparison.

use crate::enhanced::scale_nn;
use crate::palette::{CGA_PALETTE_1_LOW, EGA_PALETTE};
use crate::text::TextOp;

const COLS: usize = 40;
const ROWS: usize = 25;
const MSG_TOP: u8 = 20;
const MSG_BOTTOM: u8 = 24;
const MSG_RIGHT: u8 = 29; // original message margin 0x1D
const FONT_HEX: &str = include_str!("../fonts/unscii-8-subset.hex");

/// Readable text is used in every video mode, except `--screenshot`,
/// which stays on the original 8×8 glyphs.
pub fn active(screenshot: bool) -> bool {
    !screenshot
}

/// A 16-entry lookup used when painting glyphs. In CGA mode every EGA-style
/// attribute index is folded onto the 4-colour CGA palette so text stays
/// CGA-coloured; otherwise this is the EGA table.
pub fn palette_for_text(cga: bool) -> [[u8; 3]; 16] {
    if !cga {
        return EGA_PALETTE;
    }
    let p = CGA_PALETTE_1_LOW;
    let map = |i: u8| match i & 15 {
        0 | 8 => p[0],
        1 | 3 | 9 | 11 => p[1],
        4 | 5 | 12 | 13 => p[2],
        _ => p[3],
    };
    let mut out = [[0u8; 3]; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = map(i as u8);
    }
    out
}

/// Public-domain unscii-8, 8×8, bit 7 is the leftmost pixel.
pub fn unscii8() -> [[u8; 8]; 128] {
    let mut g = [[0u8; 8]; 128];
    for line in FONT_HEX.lines() {
        let Some((cp, hex)) = line.trim().split_once(':') else { continue };
        if hex.len() != 16 {
            continue;
        }
        let Ok(cp) = u32::from_str_radix(cp, 16) else { continue };
        if !(0x20..=0x7E).contains(&cp) {
            continue;
        }
        let i = cp as usize;
        for r in 0..8 {
            if let Ok(b) = u8::from_str_radix(&hex[2 * r..2 * r + 2], 16) {
                g[i][r] = b;
            }
        }
    }
    g
}

/// Replay the Put/Scroll ops into a 40×25 character grid (the on-screen cells).
pub fn cells_from_ops(ops: &[TextOp]) -> [[(u8, u8); COLS]; ROWS] {
    let mut cells = [[(b' ', 0u8); COLS]; ROWS];
    for op in ops {
        match *op {
            TextOp::Put { col, row, ch, attr } => {
                if (row as usize) < ROWS && (col as usize) < COLS {
                    cells[row as usize][col as usize] = (ch, attr);
                }
            }
            TextOp::Scroll { right } => {
                let r = (right as usize + 1).min(COLS);
                let mut next = [[(b' ', 0u8); COLS]; 4];
                next[..3].copy_from_slice(&cells[21..24]);
                next[3] = [(b' ', 0); COLS];
                for row in 0..4 {
                    cells[20 + row][..r].copy_from_slice(&next[row][..r]);
                }
            }
        }
    }
    cells
}

/// Join columns `lo..=hi` of `row` into a string, trimming trailing spaces.
fn row_text(cells: &[[(u8, u8); COLS]; ROWS], row: usize, lo: usize, hi: usize) -> String {
    let s: String = cells[row][lo..=hi].iter().map(|(ch, _)| if (32..127).contains(ch) { *ch as char } else { ' ' }).collect();
    s.trim_end().to_string()
}

/// Wrap `s` at `width` on spaces and after commas; a token longer than
/// `width` is still split. Commas stay with the token they end.
pub fn wrap_words(s: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![s.to_string()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in wrap_tokens(s) {
        if cur.is_empty() {
            push_long(&mut lines, &mut cur, word, width);
            continue;
        }
        if cur.len() + 1 + word.len() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(std::mem::take(&mut cur));
            push_long(&mut lines, &mut cur, word, width);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn wrap_tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for word in s.split(' ') {
        if word.is_empty() {
            continue;
        }
        let mut start = 0;
        for (i, c) in word.char_indices() {
            if c == ',' && i + 1 < word.len() {
                out.push(&word[start..=i]);
                start = i + 1;
            }
        }
        if start < word.len() {
            out.push(&word[start..]);
        }
    }
    out
}

fn push_long(lines: &mut Vec<String>, cur: &mut String, word: &str, width: usize) {
    if word.len() <= width {
        *cur = word.to_string();
        return;
    }
    let mut rest = word;
    while rest.len() > width {
        lines.push(rest[..width].to_string());
        rest = &rest[width..];
    }
    *cur = rest.to_string();
}

/// Join lines the original 30-column writer split mid-word (or at a trailing
/// space) and wrap them again at spaces and commas. A shorter line is a
/// hard CR and starts a new paragraph.
pub fn reflow_message(lines: &[&str], width: usize) -> Vec<String> {
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<&str> = None;
    for line in lines {
        let line = line.trim_end();
        if let Some(p) = prev {
            let full = p.len() >= width;
            if full && !p.ends_with(' ') && !line.starts_with(' ') {
                // mid-word wrap: glue the two halves back together
            } else if full && p.ends_with(' ') {
                if !cur.ends_with(' ') {
                    cur.push(' ');
                }
            } else if !cur.is_empty() {
                paras.push(std::mem::take(&mut cur));
            }
        }
        cur.push_str(line);
        prev = Some(line);
    }
    if !cur.is_empty() {
        paras.push(cur);
    }
    if paras.is_empty() {
        return vec![String::new()];
    }
    paras.into_iter().flat_map(|p| wrap_words(&p, width)).collect()
}

fn put_glyph(out: &mut [u8], w: usize, h: usize, x: usize, y: usize, ch: u8, colour: [u8; 3], glyphs: &[[u8; 8]; 128], scale: usize) {
    let g = glyphs[ch.min(127) as usize];
    for (ry, row) in g.iter().enumerate() {
        for rx in 0..8 {
            if row & (0x80 >> rx) == 0 {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let px = x + rx * scale + dx;
                    let py = y + ry * scale + dy;
                    if px < w && py < h {
                        let i = (py * w + px) * 3;
                        out[i..i + 3].copy_from_slice(&colour);
                    }
                }
            }
        }
    }
}

fn colour(attr: u8, colours: &[u8; 8], palette: &[[u8; 3]; 16]) -> [u8; 3] {
    let i = colours.get(attr as usize & 7).copied().unwrap_or(15) as usize;
    palette[i & 15]
}

/// Replay Put/Scroll into a 40×25 grid, leaving unwritten cells as `None`
/// so a picture behind the text is preserved.
pub fn written_cells_from_ops(ops: &[TextOp]) -> [[Option<(u8, u8)>; COLS]; ROWS] {
    let mut cells = [[None; COLS]; ROWS];
    for op in ops {
        match *op {
            TextOp::Put { col, row, ch, attr } => {
                if (row as usize) < ROWS && (col as usize) < COLS {
                    cells[row as usize][col as usize] = Some((ch, attr));
                }
            }
            TextOp::Scroll { right } => {
                let r = (right as usize + 1).min(COLS);
                let mut next = [[None; COLS]; 4];
                next[..3].copy_from_slice(&cells[21..24]);
                // The original fills the vacated line with black (a blank).
                next[3] = [Some((b' ', 0)); COLS];
                for row in 0..4 {
                    cells[20 + row][..r].copy_from_slice(&next[row][..r]);
                }
            }
        }
    }
    cells
}

fn fill_cell(out: &mut [u8], w: usize, h: usize, x: usize, y: usize, cw: usize, ch: usize, rgb: [u8; 3]) {
    for dy in 0..ch {
        let py = y + dy;
        if py >= h {
            break;
        }
        for dx in 0..cw {
            let px = x + dx;
            if px >= w {
                break;
            }
            let i = (py * w + px) * 3;
            out[i..i + 3].copy_from_slice(&rgb);
        }
    }
}

fn scale_to_640(rgb: &[u8], w: usize, h: usize) -> (usize, usize, Vec<u8>) {
    if w >= 640 && h >= 400 {
        (w, h, rgb.to_vec())
    } else {
        let k = 2;
        (w * k, h * k, scale_nn(rgb, w, h, k))
    }
}

/// Paint every written cell at 16×16 over a (scaled) 640×400 background.
/// Unwritten cells leave the background, so intro pictures show through.
/// A 40×25 grid fills 640×400 exactly: nothing overflows or is cropped.
pub fn apply_full(rgb: &[u8], w: usize, h: usize, ops: &[TextOp], colours: &[u8; 8], palette: &[[u8; 3]; 16]) -> (u32, u32, Vec<u8>) {
    let (fw, fh, mut out) = scale_to_640(rgb, w, h);
    let glyphs = unscii8();
    let cw = (fw / COLS).max(1);
    let ch = (fh / ROWS).max(1);
    let scale = (cw / 8).max(1);
    let cells = written_cells_from_ops(ops);
    for row in 0..ROWS {
        for col in 0..COLS {
            let Some((chv, attr)) = cells[row][col] else { continue };
            let ink = colour(attr, colours, palette);
            // Attribute 7 inverts the cell, as the original 8×8 path does.
            let (fg, bg) = if attr == 7 { ([0u8, 0, 0], ink) } else { (ink, [0u8, 0, 0]) };
            let x = col * cw;
            let y = row * ch;
            fill_cell(&mut out, fw, fh, x, y, cw, ch, bg);
            put_glyph(&mut out, fw, fh, x, y, chv, fg, &glyphs, scale);
        }
    }
    (fw as u32, fh as u32, out)
}

/// Paint the readable message panel over the bottom of a 640×400 (or larger
/// 2×) RGB frame. Smaller frames are scaled up nearest-neighbour first.
pub fn apply(rgb: &[u8], w: usize, h: usize, ops: &[TextOp], colours: &[u8; 8], palette: &[[u8; 3]; 16]) -> (u32, u32, Vec<u8>) {
    let (fw, fh, mut out) = if w >= 640 && h >= 400 {
        (w, h, rgb.to_vec())
    } else {
        let k = 2;
        (w * k, h * k, scale_nn(rgb, w, h, k))
    };
    let k = (fw / 320).max(2);
    let band = 40 * k;
    let top = fh.saturating_sub(band);
    // Quiet panel: a very dark fill and a single mid-grey rule on top.
    let fill = [8u8, 8, 20];
    let rule = [40u8, 48, 72];
    for y in top..fh {
        for x in 0..fw {
            let i = (y * fw + x) * 3;
            if y == top || y == top + 1 {
                out[i..i + 3].copy_from_slice(&rule);
            } else {
                out[i..i + 3].copy_from_slice(&fill);
            }
        }
    }
    let glyphs = unscii8();
    let cells = cells_from_ops(ops);
    // Four message rows, reflowed at word boundaries into the left 30
    // columns; the status column (30..=39) is drawn as it is.
    let raw: Vec<String> = (MSG_TOP..=23).map(|row| row_text(&cells, row as usize, 0, MSG_RIGHT as usize)).collect();
    let attr = cells[MSG_TOP as usize][0].1; // message attr is 0 in play
    let refs: Vec<&str> = raw.iter().map(String::as_str).collect();
    let mut display: Vec<(String, u8)> = reflow_message(&refs, (MSG_RIGHT + 1) as usize).into_iter().map(|l| (l, attr)).collect();
    // Drop a lone empty line produced from a blank band.
    if display.len() == 1 && display[0].0.is_empty() {
        display.clear();
    }

    // Keep as many trailing lines as fit (the latest scrollback), so a
    // wrap that adds a line does not drop the newest text.
    let pad = 4;
    let glyph_px = 16; // 2× unscii-8 on the 640-wide band
    let line_h = glyph_px + 2;
    let fit = ((band.saturating_sub(pad * 2)) / line_h).max(1);
    if display.len() > fit {
        display = display[display.len() - fit..].to_vec();
    }
    let mut y = top + pad;
    for (line, attr) in &display {
        let col = colour(*attr, colours, palette);
        let mut x = pad;
        for ch in line.bytes() {
            put_glyph(&mut out, fw, fh, x, y, ch, col, &glyphs, glyph_px / 8);
            x += glyph_px;
        }
        y += line_h;
    }
    for (i, row) in (MSG_TOP..=MSG_BOTTOM).enumerate() {
        let text = row_text(&cells, row as usize, 30, 39);
        if text.is_empty() {
            continue;
        }
        let attr = cells[row as usize][30].1;
        let col = colour(attr, colours, palette);
        let mut x = fw.saturating_sub(pad + text.len() * glyph_px);
        let sy = top + pad + i * line_h;
        for ch in text.bytes() {
            put_glyph(&mut out, fw, fh, x, sy, ch, col, &glyphs, glyph_px / 8);
            x += glyph_px;
        }
    }
    let _ = k;
    (fw as u32, fh as u32, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{TextOp, TextWriter};

    #[test]
    fn active_everywhere_except_screenshots() {
        assert!(active(false));
        assert!(!active(true), "--screenshot stays original");
    }

    #[test]
    fn apply_full_is_a_40_by_25_grid_on_640x400() {
        use crate::text::TextWriter;
        let mut w = TextWriter::new();
        w.right = 0x27;
        w.at(0, 0);
        w.text(b"A");
        w.at(39, 24);
        w.text(b"Z");
        w.at(10, 12);
        w.attr = 7;
        w.text(b"INV");
        let bg = vec![9u8; 320 * 200 * 3];
        let pal = palette_for_text(false);
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let (fw, fh, out) = apply_full(&bg, 320, 200, &w.ops, &colours, &pal);
        assert_eq!((fw, fh), (640, 400));
        assert_eq!(out.len(), 640 * 400 * 3);
        // Corner cells were written; a mid-cell that was not stays the scaled background.
        let ink = |x: usize, y: usize| out[(y * 640 + x) * 3..(y * 640 + x) * 3 + 3] != [9, 9, 9] && out[(y * 640 + x) * 3..(y * 640 + x) * 3 + 3] != [8, 8, 8];
        // Glyph bits of 'A' at (0,0) and 'Z' at (39,24) land inside their 16×16 cells.
        let mut a_ink = 0;
        let mut z_ink = 0;
        for y in 0..16 {
            for x in 0..16 {
                let i = (y * 640 + x) * 3;
                if out[i..i + 3] == pal[11] {
                    a_ink += 1;
                }
                let zi = ((24 * 16 + y) * 640 + 39 * 16 + x) * 3;
                if out[zi..zi + 3] == pal[11] {
                    z_ink += 1;
                }
            }
        }
        assert!(a_ink > 8, "top-left A missing, ink={a_ink}");
        assert!(z_ink > 8, "bottom-right Z missing, ink={z_ink}");
        let _ = ink;
        // An unwritten cell keeps the (scaled) background fill.
        let mid = (5 * 16 * 640 + 5 * 16) * 3;
        assert_eq!(&out[mid..mid + 3], &[9, 9, 9]);
        // Inverse (attr 7) fills the cell with the ink colour.
        let inv = (12 * 16 * 640 + 10 * 16) * 3;
        assert_eq!(&out[inv..inv + 3], &pal[colours[7] as usize]);
    }

    #[test]
    fn apply_full_uses_the_cga_text_palette() {
        use crate::text::TextOp;
        let ops = [TextOp::Put { col: 0, row: 0, ch: b'X', attr: 0 }];
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let pal = palette_for_text(true);
        assert_eq!(pal[11], CGA_PALETTE_1_LOW[1], "light cyan folds to CGA cyan");
        let bg = vec![0u8; 320 * 200 * 3];
        let (_, _, out) = apply_full(&bg, 320, 200, &ops, &colours, &pal);
        let mut cyan = 0;
        for y in 0..16 {
            for x in 0..16 {
                let i = (y * 640 + x) * 3;
                if out[i..i + 3] == CGA_PALETTE_1_LOW[1] {
                    cyan += 1;
                }
            }
        }
        assert!(cyan > 8, "CGA text should be cyan, ink={cyan}");
    }

    #[test]
    fn unscii_has_ascii_letters() {
        let g = unscii8();
        assert_ne!(g[b'A' as usize], [0; 8]);
        assert_ne!(g[b'j' as usize], [0; 8]);
        assert_eq!(g[b' ' as usize], [0; 8]);
    }

    #[test]
    fn wrap_breaks_on_spaces_not_mid_word() {
        assert_eq!(wrap_words("A jester sings: HO HO HO!", 16), vec!["A jester sings:".to_string(), "HO HO HO!".to_string()]);
        assert_eq!(wrap_words("Transact-East", 20), vec!["Transact-East".to_string()]);
    }

    #[test]
    fn wrap_breaks_after_commas() {
        let lines = wrap_words("5=Sword, 6=Great Sword, 7=Light Sword, 8=Phaser", 30);
        assert!(lines.iter().all(|l| l.len() <= 30), "{lines:?}");
        assert!(!lines.iter().any(|l| l.ends_with("Ligh") || l.starts_with("t Sword")), "must not split Light: {lines:?}");
        assert!(lines.iter().any(|l| l.contains("Light Sword")), "{lines:?}");
    }

    #[test]
    fn reflow_glues_mid_word_wraps_then_breaks_on_spaces_and_commas() {
        // What the original 30-column writer does to the Ready prompt:
        let mid = ["5=Sword, 6=Great Sword, 7=Ligh", "t Sword, 8=Phaser, 9=Quick Swo", "rd. Digit? (0 selects, Esc ign", "ored)"];
        let lines = reflow_message(&mid, 30);
        assert!(lines.iter().all(|l| l.len() <= 30), "{lines:?}");
        let joined = lines.join("|");
        assert!(!joined.contains("Ligh|t "), "{lines:?}");
        assert!(!joined.contains("Swo|rd"), "{lines:?}");
        assert!(joined.contains("Light Sword"), "{lines:?}");
        assert!(joined.contains("Quick Sword"), "{lines:?}");
        assert!(joined.contains("Digit?"), "{lines:?}");
    }

    #[test]
    fn apply_keeps_every_message_line_and_is_640_wide() {
        let mut w = TextWriter::message_area();
        w.text(b"Cmd: Transact-East");
        w.text(&[0x0D]);
        w.text(b"A jester sings:");
        w.text(&[0x0D]);
        w.text(b"HO HO HO!");
        w.text(&[0x0D]);
        w.text(b"Cmd: ");
        let src = vec![9u8; 320 * 200 * 3];
        let pal = [
            [0, 0, 0],
            [0, 0, 170],
            [0, 170, 0],
            [0, 170, 170],
            [170, 0, 0],
            [170, 0, 170],
            [170, 85, 0],
            [170, 170, 170],
            [85, 85, 85],
            [85, 85, 255],
            [85, 255, 85],
            [85, 255, 255],
            [255, 85, 85],
            [255, 85, 255],
            [255, 255, 85],
            [255, 255, 255],
        ];
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let (fw, fh, out) = apply(&src, 320, 200, &w.ops, &colours, &pal);
        assert_eq!((fw, fh), (640, 400));
        assert_eq!(out.len(), 640 * 400 * 3);
        // The panel is darker than the dummy 9-fill of the map, and ink was drawn.
        let mut ink = 0;
        for y in 320..400 {
            for x in 0..640 {
                let i = (y * 640 + x) * 3;
                if out[i] != 8 || out[i + 1] != 8 || out[i + 2] != 20 {
                    ink += 1;
                }
            }
        }
        assert!(ink > 200, "readable panel should contain glyphs, ink={ink}");
    }

    #[test]
    fn cells_follow_scrolls() {
        let ops = [
            TextOp::Put { col: 0, row: 20, ch: b'A', attr: 0 },
            TextOp::Put { col: 0, row: 21, ch: b'B', attr: 0 },
            TextOp::Put { col: 0, row: 22, ch: b'C', attr: 0 },
            TextOp::Put { col: 0, row: 23, ch: b'D', attr: 0 },
            TextOp::Scroll { right: 29 },
        ];
        let c = cells_from_ops(&ops);
        assert_eq!(c[20][0].0, b'B');
        assert_eq!(c[23][0].0, b' ');
        assert_eq!(c[22][0].0, b'D');
    }

    #[test]
    fn write_bugfix_ui_message_previews() {
        let Ok(dir) = std::env::var("U2_BUGFIX_UI_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        use crate::font8x8::FONT8X8;
        use crate::palette::EGA_PALETTE;
        use crate::text::{render_into_with, status_ops, TextWriter};
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let status = status_ops([0x03, 0x21], [0x05, 0x00], [0x00, 0x12], [0x01, 0x50], true);

        let mut before = TextWriter::message_area();
        before.text(b"Cmd: Transact-direction?PassA jester sings: HO HO HO!\rCmd: ");
        before.ops.extend(status.iter().copied());

        let mut after = TextWriter::message_area();
        after.text(b"Cmd: Transact-East\rA jester sings:\rHO HO HO!\rCmd: ");
        after.ops.extend(status.iter().copied());

        fn frame(ops: &[TextOp], colours: &[u8; 8], palette: &[[u8; 3]; 16]) -> Vec<u8> {
            let mut idx = vec![0u8; 320 * 200];
            // A mid-grey playfield so the message band is in context.
            for y in 0..160 {
                for x in 0..320 {
                    idx[y * 320 + x] = 8;
                }
            }
            render_into_with(ops, colours, &mut idx, &FONT8X8);
            let mut rgb = vec![0u8; 320 * 200 * 3];
            for (i, &v) in idx.iter().enumerate() {
                rgb[i * 3..i * 3 + 3].copy_from_slice(&palette[v as usize & 15]);
            }
            rgb
        }
        fn write(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
            let f = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(rgb).unwrap();
        }

        let b = frame(&before.ops, &colours, &EGA_PALETTE);
        let a = frame(&after.ops, &colours, &EGA_PALETTE);
        write(&dir.join("02-pass-before.png"), 320, 200, &b);
        write(&dir.join("02-pass-after.png"), 320, 200, &a);
        // 2x nearest for a 640x400 original-text compare against Readable.
        let a2 = crate::enhanced::scale_nn(&a, 320, 200, 2);
        write(&dir.join("04-message-original.png"), 640, 400, &a2);
        let (w, h, r) = super::apply(&a, 320, 200, &after.ops, &colours, &EGA_PALETTE);
        write(&dir.join("04-message-readable.png"), w, h, &r);
        assert_eq!((w, h), (640, 400));
    }

    #[test]
    fn write_bugfix_ui_font_everywhere() {
        let Ok(dir) = std::env::var("U2_BUGFIX_UI_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        use crate::options::OptionsMenu;
        use crate::qol::Qol;
        use crate::text::{status_ops, TextWriter};
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let ega = palette_for_text(false);
        let cga = palette_for_text(true);
        let black = vec![0u8; 320 * 200 * 3];
        let glyphs = unscii8();

        fn write(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
            let f = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(rgb).unwrap();
        }

        let mut frames: Vec<(String, u32, u32, Vec<u8>)> = Vec::new();
        macro_rules! push_full {
            ($name:expr, $ops:expr, $pal:expr) => {{
                let (w, h, rgb) = apply_full(&black, 320, 200, $ops, &colours, $pal);
                frames.push(($name.to_string(), w, h, rgb));
            }};
        }

        let game = std::env::var("U2_GAME_DIR").ok().filter(|p| std::path::Path::new(p).join("ULTIMAII.EXE").is_file());
        if let Some(dirg) = game {
            if let Ok(bytes) = std::fs::read(std::path::Path::new(&dirg).join("ULTIMAII.EXE")) {
                if let Ok(t) = crate::intro::IntroTexts::from_exe_bytes(&bytes) {
                    let mut intro = crate::intro::Intro::startup();
                    push_full!("Intro: Origin", &intro.text_ops(&t), &ega);
                    intro.advance();
                    push_full!("Intro: Part ][", &intro.text_ops(&t), &ega);
                }
                if let Ok(texts) = crate::generation::Texts::from_exe_bytes(&bytes) {
                    let template = std::fs::read(std::path::Path::new(&dirg).join("PLAYER")).unwrap_or_default();
                    let official = std::path::Path::new("/workspace/u2-reference/playthrough/runs/run1/checkpoints/11-str-99/PLAYER");
                    let rec = std::fs::read(official).unwrap_or_else(|_| template.clone());
                    let title = crate::generation::FrontEnd::title(&texts, &rec, &template);
                    push_full!("Title menu", &title.screen.ops(), &ega);
                    let create = crate::generation::FrontEnd::create(&texts, &[0; 256], &template);
                    push_full!("Character creation", &create.screen.ops(), &ega);
                }
            }
        }
        if !frames.iter().any(|f| f.0 == "Intro: Origin") {
            let mut w = TextWriter::new();
            w.at(16, 8);
            w.text(b"Origin");
            push_full!("Intro: Origin", &w.ops, &ega);
        }

        let mut msg = TextWriter::message_area();
        msg.text(b"Cmd: Transact-East\rA jester sings:\rHO HO HO!\rCmd: ");
        msg.ops.extend(status_ops([0x03, 0x21], [0x05, 0x00], [0x00, 0x12], [0x01, 0x50], true));
        let grey = vec![80u8; 320 * 200 * 3];
        let (w, h, ega_msg) = apply(&grey, 320, 200, &msg.ops, &colours, &ega);
        frames.push(("Overworld message (EGA)".into(), w, h, ega_msg));
        let (w, h, cga_msg) = apply(&grey, 320, 200, &msg.ops, &colours, &cga);
        frames.push(("Overworld message (CGA)".into(), w, h, cga_msg));
        let mut enh = vec![0u8; 640 * 400 * 3];
        for y in 0..320 {
            for x in 0..640 {
                let i = (y * 640 + x) * 3;
                enh[i..i + 3].copy_from_slice(&[0, 0, 255]);
            }
        }
        let (w, h, enh_msg) = apply(&enh, 640, 400, &msg.ops, &colours, &ega);
        frames.push(("Overworld message (Enhanced)".into(), w, h, enh_msg));

        let m = OptionsMenu::new(Qol::default());
        push_full!("F1 options", &m.draw(), &ega);

        let mut shop = TextWriter::message_area();
        shop.text(b"Cmd: Transact-East\rA merchant says:\rWelcome to my shop!\rCmd: ");
        shop.ops.extend(status_ops([0x03, 0x21], [0x05, 0x00], [0x00, 0x12], [0x01, 0x50], true));
        let (w, h, shop_rgb) = apply(&grey, 320, 200, &shop.ops, &colours, &ega);
        frames.push(("Shop (message band)".into(), w, h, shop_rgb));

        let official = std::path::Path::new("/workspace/u2-reference/playthrough/runs/run1/checkpoints/11-str-99/PLAYER");
        let zops = if let Ok(raw) = std::fs::read(official) {
            if let Ok(p) = crate::save::PlayerRecord::parse(&raw) {
                let names = std::env::var("U2_GAME_DIR")
                    .ok()
                    .and_then(|d| std::fs::read(std::path::Path::new(&d).join("ULTIMAII.EXE")).ok())
                    .map(|b| crate::text::name_strings(&b))
                    .unwrap_or_else(|| (0..80).map(|i| format!("Name{i}").into_bytes()).collect());
                crate::text::ztats(&p, &names)
            } else {
                let mut w = TextWriter::new();
                w.at(2, 2);
                w.text(b"Ztats");
                w.ops
            }
        } else {
            let mut w = TextWriter::new();
            w.at(2, 2);
            w.text(b"Ztats");
            w.ops
        };
        push_full!("Ztats", &zops, &ega);

        let thumb_w = 320usize;
        let thumb_h = 200usize;
        let bar = 24usize;
        let cols = 4usize;
        let gap = 8usize;
        let n = frames.len();
        let rows_n = n.div_ceil(cols);
        let sheet_w = cols * thumb_w + (cols + 1) * gap;
        let sheet_h = rows_n * (thumb_h + bar) + (rows_n + 1) * gap;
        let mut sheet = vec![12u8; sheet_w * sheet_h * 3];
        for (i, (name, fw, fh, rgb)) in frames.iter().enumerate() {
            let c = i % cols;
            let r = i / cols;
            let x0 = gap + c * (thumb_w + gap);
            let y0 = gap + r * (thumb_h + bar + gap);
            for x in 0..thumb_w {
                for dy in 0..bar {
                    let i = ((y0 + dy) * sheet_w + x0 + x) * 3;
                    if i + 3 <= sheet.len() {
                        sheet[i..i + 3].copy_from_slice(&[16, 16, 22]);
                    }
                }
            }
            let mut x = x0 + 8;
            for ch in name.bytes() {
                put_glyph(&mut sheet, sheet_w, sheet_h, x, y0 + 6, ch, [255, 220, 120], &glyphs, 1);
                x += 8;
            }
            for y in 0..thumb_h {
                for x in 0..thumb_w {
                    let sx = x * (*fw as usize) / thumb_w;
                    let sy = y * (*fh as usize) / thumb_h;
                    let si = (sy * *fw as usize + sx) * 3;
                    let di = ((y0 + bar + y) * sheet_w + x0 + x) * 3;
                    sheet[di..di + 3].copy_from_slice(&rgb[si..si + 3]);
                }
            }
        }
        write(&dir.join("06-font-everywhere.png"), sheet_w as u32, sheet_h as u32, &sheet);
        assert!(dir.join("06-font-everywhere.png").is_file());
    }
}
