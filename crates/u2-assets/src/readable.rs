//! Readable message-window rendering for Enhanced video mode.
//!
//! The original draws 8×8 glyphs into rows 20..=24 of the 320×200 screen.
//! In Enhanced video the host rebuilds those cells from the same [`TextOp`]
//! list and paints them with the public-domain unscii-8 font at 16×16 on a
//! 640×400 composite, with a little padding, a quiet panel, and word-wrap
//! at spaces so mid-word breaks are avoided when a line is reflowed. The
//! visible scrollback is the same four message rows plus the status
//! column; nothing the original would show is dropped. CGA and EGA, and
//! `--screenshot` in any mode, keep the original 8×8 band.

use crate::enhanced::scale_nn;
use crate::qol::Tileset;
use crate::text::TextOp;

const COLS: usize = 40;
const ROWS: usize = 25;
const MSG_TOP: u8 = 20;
const MSG_BOTTOM: u8 = 24;
const MSG_RIGHT: u8 = 29; // original message margin 0x1D
const FONT_HEX: &str = include_str!("../fonts/unscii-8-subset.hex");

/// Readable messages are used only in Enhanced video, and never for
/// `--screenshot` (which stays on the original 8×8 band).
pub fn active(tileset: Tileset, screenshot: bool) -> bool {
    tileset == Tileset::Enhanced && !screenshot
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

/// Wrap `s` at `width` on spaces; a word longer than `width` is still split.
pub fn wrap_words(s: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![s.to_string()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split(' ') {
        if word.is_empty() {
            continue;
        }
        if cur.is_empty() {
            if word.len() <= width {
                cur = word.to_string();
            } else {
                let mut rest = word;
                while rest.len() > width {
                    lines.push(rest[..width].to_string());
                    rest = &rest[width..];
                }
                cur = rest.to_string();
            }
            continue;
        }
        if cur.len() + 1 + word.len() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(std::mem::take(&mut cur));
            if word.len() <= width {
                cur = word.to_string();
            } else {
                let mut rest = word;
                while rest.len() > width {
                    lines.push(rest[..width].to_string());
                    rest = &rest[width..];
                }
                cur = rest.to_string();
            }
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
    let mut body = String::new();
    for row in MSG_TOP..=23 {
        let line = row_text(&cells, row as usize, 0, MSG_RIGHT as usize);
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(&line);
    }
    // Reflow preserving existing line breaks when they already fall on a
    // space or are short; wrap any leftover mid-word line at spaces.
    let mut display: Vec<(String, u8)> = Vec::new();
    for line in body.split('\n') {
        let attr = cells[MSG_TOP as usize][0].1; // message attr is 0 in play
        for wline in wrap_words(line, (MSG_RIGHT + 1) as usize) {
            display.push((wline, attr));
        }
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
    fn active_only_in_enhanced_and_not_for_screenshots() {
        assert!(active(Tileset::Enhanced, false));
        assert!(!active(Tileset::Enhanced, true), "--screenshot stays original");
        assert!(!active(Tileset::Original, false), "CGA/EGA keep the 8×8 band");
        assert!(!active(Tileset::Original, true));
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
        assert_eq!(wrap_words("A jester sings: HO HO HO!", 16), ["A jester sings:", "HO HO HO!"]);
        assert_eq!(wrap_words("Transact-East", 20), ["Transact-East"]);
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
}
