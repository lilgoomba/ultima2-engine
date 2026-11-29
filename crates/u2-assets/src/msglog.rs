//! The engine message log (PgUp). Keeps the last [`CAP`] lines of the
//! play message window; nothing here is written to PLAYER.

use crate::text::{TextOp, TextWriter};

/// How many lines are kept.
pub const CAP: usize = 500;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MsgLog {
    lines: Vec<String>,
    /// Top line shown when the viewer is open.
    pub scroll: usize,
}

impl MsgLog {
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Append one line, trimming trailing blanks and dropping it if empty.
    pub fn push(&mut self, line: impl Into<String>) {
        let s = line.into();
        let s = s.trim_end();
        if s.is_empty() {
            return;
        }
        if self.lines.last().is_some_and(|l| l == s) {
            return;
        }
        self.lines.push(s.to_string());
        if self.lines.len() > CAP {
            let extra = self.lines.len() - CAP;
            self.lines.drain(..extra);
            self.scroll = self.scroll.saturating_sub(extra);
        }
    }

    /// Pull newly printed message-window rows out of a [`TextWriter`].
    pub fn ingest(&mut self, text: &TextWriter) {
        for line in visible_lines(&text.ops) {
            self.push(line);
        }
    }

    /// Shown page: up to 18 lines, from `scroll`.
    pub fn page(&self) -> &[String] {
        let n = self.lines.len();
        if n == 0 {
            return &[];
        }
        let start = self.scroll.min(n.saturating_sub(1));
        let end = (start + 18).min(n);
        &self.lines[start..end]
    }

    pub fn page_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(18);
    }

    pub fn page_down(&mut self) {
        let max = self.lines.len().saturating_sub(18);
        self.scroll = (self.scroll + 18).min(max);
    }

    pub fn home(&mut self) {
        self.scroll = 0;
    }

    pub fn end(&mut self) {
        self.scroll = self.lines.len().saturating_sub(18);
    }

    /// One line toward older messages (Ultima I's Up).
    pub fn line_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(1);
    }

    /// One line toward newer messages (Ultima I's Down).
    pub fn line_down(&mut self) {
        let max = self.lines.len().saturating_sub(18);
        self.scroll = (self.scroll + 1).min(max);
    }

    /// The log as a 40×25 text screen (the same style as Z)tats and F1).
    pub fn draw(&self) -> Vec<TextOp> {
        use crate::text::TextWriter;
        let mut w = TextWriter::new();
        w.right = 0x27;
        let at = |w: &mut TextWriter, col: u8, row: u8, s: &str, attr: u8| {
            w.at(col, row);
            w.attr = attr;
            w.text(s.as_bytes());
        };
        at(&mut w, 2, 1, "Message log  (the game is paused)", 2);
        if self.lines.is_empty() {
            at(&mut w, 2, 4, "No messages yet.", 0);
        } else {
            for (i, line) in self.page().iter().enumerate() {
                let shown = if line.len() > 36 { &line[..36] } else { line };
                at(&mut w, 2, 3 + i as u8, shown, 0);
            }
        }
        let pos = if self.lines.is_empty() { "0 / 0".into() } else { format!("{}-{} / {}", self.scroll + 1, (self.scroll + 18).min(self.lines.len()), self.lines.len()) };
        at(&mut w, 2, 22, &pos, 6);
        at(&mut w, 2, 23, "PgUp/PgDn  Up/Down  Home/End  Esc", 2);
        w.ops
    }
}

fn visible_lines(ops: &[TextOp]) -> Vec<String> {
    let mut rows = vec![vec![b' '; 40]; 4];
    for op in ops {
        if let TextOp::Put { col, row, ch, .. } = *op {
            if (20..24).contains(&row) && (col as usize) < 40 {
                rows[(row - 20) as usize][col as usize] = ch;
            }
        }
    }
    rows.into_iter().map(|r| String::from_utf8_lossy(&r).trim_end().to_string()).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_and_scrolls() {
        let mut log = MsgLog::default();
        for i in 0..600 {
            log.push(format!("line {i}"));
        }
        assert_eq!(log.len(), CAP);
        assert_eq!(log.lines[0], "line 100");
        log.end();
        assert_eq!(log.page().last().unwrap(), "line 599");
        log.page_up();
        assert_eq!(log.scroll, CAP - 36);
        log.home();
        assert_eq!(log.page()[0], "line 100");
        log.line_down();
        assert_eq!(log.scroll, 1);
        log.line_up();
        assert_eq!(log.scroll, 0);
        log.push("line 100"); // duplicate of last? last is 599, this is new
        log.push("line 599"); // not last after the extra push
        let n = log.len();
        log.push(log.lines.last().unwrap().clone());
        assert_eq!(log.len(), n, "identical consecutive lines are dropped");
    }

    #[test]
    fn draw_fits_the_screen() {
        let mut log = MsgLog::default();
        log.push("Attacked a orc!");
        let ops = log.draw();
        assert!(ops.iter().all(|o| matches!(o, TextOp::Put { col, row, .. } if *col < 40 && *row < 25)));
    }
}
