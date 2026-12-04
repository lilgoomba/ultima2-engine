//! Overlay choice lists for Ready, Wear, Magic-ready, shops, and short
//! service menus. The original printed a single run-on line in the four-row
//! message window, which wrapped mid-word and scrolled the first items off
//! the screen. These lists sit over the map, one owned (or offered) item
//! per line. Digit keys (and Esc) still finish the command exactly as they
//! did; arrows and Enter only move a highlight. When the list is longer
//! than the window it scrolls and shows "^ more" / "v more".
//! `--screenshot` never opens this overlay.

use crate::equipment::{can_use, use_requirement, EquipmentKind, UseRequirement};
use crate::exe::Exe;
use crate::save::PlayerRecord;
use crate::services::ServiceSession;
use crate::shops::ShopSession;
use crate::text::{TextOp, TextWriter};

const COLS: u8 = 40;
const MAP_ROWS: u8 = 20;
const PAGE: usize = 12;
const HEAD: u8 = 2;
const LABEL: u8 = 0;
const SELECTED: u8 = 4;
/// Dimmer than LABEL (colour 9 vs 11) so unusable rows read as weaker in EGA
/// and Enhanced; CGA also gets the `*` marker, which survives the 4-colour fold.
const DIM: u8 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceRow {
    pub key: u8,
    pub label: String,
    pub price: Option<u16>,
    pub requirement: Option<UseRequirement>,
    pub usable: bool,
}

impl ChoiceRow {
    pub fn new(key: u8, label: impl Into<String>) -> Self {
        Self { key, label: label.into(), price: None, requirement: None, usable: true }
    }

    pub fn priced(key: u8, label: impl Into<String>, gold: u16) -> Self {
        Self { key, label: label.into(), price: Some(gold), requirement: None, usable: true }
    }

    /// Attach the Ready/Wear requirement (and whether this character meets it).
    pub fn with_use(mut self, kind: EquipmentKind, index: u8, player: &PlayerRecord) -> Self {
        self.requirement = use_requirement(kind, index);
        self.usable = can_use(player, kind, index);
        self
    }
}

/// Compact gold amount used in vendor lists, e.g. `123g`.
pub fn gold_label(gold: u16) -> String {
    format!("{gold}g")
}

fn req_label(req: UseRequirement) -> String {
    req.label()
}

fn row_suffix_width(row: &ChoiceRow) -> usize {
    let mut n = 0;
    if let Some(req) = row.requirement {
        n += 2 + req_label(req).len();
    }
    if let Some(gold) = row.price {
        n += 2 + gold_label(gold).len();
    }
    n
}

fn row_inner_width(row: &ChoiceRow) -> usize {
    row.label.len() + row_suffix_width(row)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKey {
    Digit(u8),
    Up,
    Down,
    PageUp,
    PageDown,
    Confirm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceMenu {
    pub title: String,
    pub hint: String,
    pub rows: Vec<ChoiceRow>,
    pub selected: usize,
    /// Index of the first visible row (a sliding window, not a page jump).
    pub scroll: usize,
}

impl ChoiceMenu {
    pub fn new(title: impl Into<String>, hint: impl Into<String>, rows: Vec<ChoiceRow>, current: Option<u8>) -> Self {
        let selected = current.and_then(|k| rows.iter().position(|r| r.key == k)).unwrap_or(0);
        let mut m = ChoiceMenu { title: title.into(), hint: hint.into(), rows, selected, scroll: 0 };
        m.reveal();
        m
    }

    /// Ready weapon / Wear armour / Magic-ready: 0 and every owned slot.
    /// Unowned digits are omitted from the list but still work if typed.
    pub fn equipment(kind: EquipmentKind, exe: &Exe, player: &PlayerRecord) -> Self {
        let last = if kind == EquipmentKind::Armor { 6 } else { 9 };
        let mut rows = Vec::new();
        for i in 0..=last {
            if i == 0 || owned(kind, player, i) {
                let name = kind.name(exe, i);
                rows.push(ChoiceRow::new(b'0' + i, format!("{i}  {name}")).with_use(kind, i, player));
            }
        }
        let current = match kind {
            EquipmentKind::Weapon => player.ready_weapon(),
            EquipmentKind::Armor => player.ready_armor(),
            EquipmentKind::Spell => player.ready_spell(),
        };
        let hint = "Digit or Enter. Esc ignored.";
        Self::new(kind.label(), hint, rows, Some(b'0' + current))
    }

    /// Shop catalog (Weapons, Armour, spells). Food / horse go straight to Y/N.
    pub fn shop(session: &ShopSession, exe: &Exe, player: &PlayerRecord) -> Option<Self> {
        session.choice_menu(exe, player)
    }

    /// Pub and hotel attribute menus. Amount prompts stay in the message band.
    pub fn service(session: &ServiceSession) -> Option<Self> {
        session.choice_menu()
    }

    pub fn current_key(&self) -> Option<u8> {
        self.rows.get(self.selected).map(|r| r.key)
    }

    /// Digit / Enter yield the key to feed the original selector. Movement
    /// keys only change the highlight. Anything else is ignored (including Esc).
    pub fn input(&mut self, key: ChoiceKey) -> Option<u8> {
        if self.rows.is_empty() {
            return match key {
                ChoiceKey::Digit(d) => Some(d),
                _ => None,
            };
        }
        match key {
            ChoiceKey::Digit(d) => Some(d),
            ChoiceKey::Confirm => self.current_key(),
            ChoiceKey::Up => {
                if self.selected > 0 {
                    self.selected -= 1;
                    self.reveal();
                }
                None
            }
            ChoiceKey::Down => {
                if self.selected + 1 < self.rows.len() {
                    self.selected += 1;
                    self.reveal();
                }
                None
            }
            ChoiceKey::PageUp => {
                self.selected = self.selected.saturating_sub(PAGE);
                self.reveal();
                None
            }
            ChoiceKey::PageDown => {
                self.selected = (self.selected + PAGE).min(self.rows.len() - 1);
                self.reveal();
                None
            }
        }
    }

    fn reveal(&mut self) {
        if self.rows.is_empty() {
            self.scroll = 0;
            return;
        }
        let vis = PAGE.min(self.rows.len());
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + vis {
            self.scroll = self.selected + 1 - vis;
        }
        let max_scroll = self.rows.len().saturating_sub(vis);
        self.scroll = self.scroll.min(max_scroll);
    }

    fn window(&self) -> &[ChoiceRow] {
        let end = (self.scroll + PAGE).min(self.rows.len());
        &self.rows[self.scroll..end]
    }

    fn more_above(&self) -> bool {
        self.scroll > 0
    }

    fn more_below(&self) -> bool {
        self.scroll + self.window().len() < self.rows.len()
    }

    /// A compact panel of text ops over the map (rows 0..20). The message
    /// band is left alone.
    pub fn draw(&self) -> Vec<TextOp> {
        let more_up = self.more_above();
        let more_down = self.more_below();
        let hint = if more_up || more_down { format!("{}  PgUp/PgDn.", self.hint) } else { self.hint.clone() };
        let inner = self.rows.iter().map(row_inner_width).chain([self.title.len(), hint.len(), 7]).max().unwrap_or(0).clamp(22, 36);
        let width = (inner + 4).min(COLS as usize);
        let text_w = width.saturating_sub(4);
        let selected = self.rows.get(self.selected);
        let detail = selected.and_then(|row| {
            if row_inner_width(row) <= text_w {
                return None;
            }
            let mut parts = Vec::new();
            if let Some(r) = row.requirement {
                parts.push(r.label());
                parts.push(if row.usable { "ok".into() } else { "can't use".into() });
            }
            if let Some(gold) = row.price {
                parts.push(gold_label(gold));
            }
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("  ") + ".")
            }
        });
        let visible = self.window().len();
        let height = (1 + usize::from(more_up) + visible + usize::from(more_down) + usize::from(detail.is_some()) + 1).min(MAP_ROWS as usize);
        let left = ((COLS as usize).saturating_sub(width) / 2) as u8;
        let top = ((MAP_ROWS as usize).saturating_sub(height) / 2).max(1) as u8;
        let mut w = TextWriter::new();
        w.right = 0x27;
        let right = left.saturating_add(width as u8);
        let put = |w: &mut TextWriter, col: u8, row: u8, s: &str, attr: u8| {
            if row >= MAP_ROWS {
                return;
            }
            w.at(col, row);
            w.attr = attr;
            let max = (right.min(COLS).saturating_sub(col)) as usize;
            let bytes = if s.len() > max { s.as_bytes()[..max].to_vec() } else { s.as_bytes().to_vec() };
            w.text(&bytes);
        };
        // Solid panel so the map does not show through.
        for r in 0..height {
            put(&mut w, left, top + r as u8, &" ".repeat(width), LABEL);
        }
        let text_col = left + 2;
        let price_w = self.rows.iter().filter_map(|r| r.price.map(gold_label)).map(|s| s.len()).max().unwrap_or(0);
        put(&mut w, text_col, top, &self.title, HEAD);
        let mut y = top + 1;
        if more_up {
            put(&mut w, text_col, y, "^ more", HEAD);
            y = y.saturating_add(1);
        }
        for (i, row) in self.window().iter().enumerate() {
            if y >= MAP_ROWS {
                break;
            }
            let sel = self.scroll + i == self.selected;
            let unusable = row.requirement.is_some() && !row.usable;
            let attr = if unusable {
                DIM
            } else if sel {
                SELECTED
            } else {
                LABEL
            };
            if sel && unusable {
                put(&mut w, left, y, ">", SELECTED);
                put(&mut w, left + 1, y, "*", SELECTED);
            } else if sel {
                put(&mut w, left + 1, y, ">", SELECTED);
            } else if unusable {
                put(&mut w, left + 1, y, "*", DIM);
            }
            put(&mut w, text_col, y, &row.label, attr);
            if row_inner_width(row) <= text_w {
                if let Some(gold) = row.price {
                    let tag = gold_label(gold);
                    let col = right.saturating_sub(2 + tag.len() as u8);
                    if col > text_col + row.label.len() as u8 {
                        put(&mut w, col, y, &tag, attr);
                    }
                }
                if let Some(req) = row.requirement {
                    let tag = req_label(req);
                    let req_end = if price_w > 0 { right.saturating_sub(2 + price_w as u8 + 2) } else { right.saturating_sub(2) };
                    let col = req_end.saturating_sub(tag.len() as u8);
                    if col > text_col + row.label.len() as u8 {
                        put(&mut w, col, y, &tag, attr);
                    }
                }
            }
            y = y.saturating_add(1);
        }
        if more_down && y < MAP_ROWS {
            put(&mut w, text_col, y, "v more", HEAD);
            y = y.saturating_add(1);
        }
        if let Some(text) = detail.as_ref() {
            if y < MAP_ROWS {
                put(&mut w, text_col, y, text, HEAD);
                y = y.saturating_add(1);
            }
        }
        if y < MAP_ROWS {
            put(&mut w, text_col, y, &hint, HEAD);
        }
        w.ops
    }
}

fn owned(kind: EquipmentKind, player: &PlayerRecord, index: u8) -> bool {
    if index == 0 {
        return true;
    }
    match kind {
        EquipmentKind::Weapon => player.weapon(index as usize - 1) != 0,
        EquipmentKind::Armor => index < 7 && player.armor(index as usize - 1) != 0,
        EquipmentKind::Spell => player.spell(index as usize - 1) != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::off;

    fn player() -> PlayerRecord {
        let mut p = PlayerRecord::parse(&[0; 256]).unwrap();
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p
    }

    fn keys(m: &ChoiceMenu) -> Vec<u8> {
        m.rows.iter().map(|r| r.key).collect()
    }

    fn screen(ops: &[TextOp]) -> Vec<String> {
        let mut rows = vec![vec![b' '; 40]; 25];
        for op in ops {
            if let TextOp::Put { col, row, ch, .. } = *op {
                if (row as usize) < 25 && (col as usize) < 40 {
                    rows[row as usize][col as usize] = ch;
                }
            }
        }
        rows.into_iter().map(|r| String::from_utf8(r).unwrap().trim_end().to_string()).collect()
    }

    #[test]
    fn equipment_lists_zero_and_only_owned_items() {
        let exe = Exe::unchecked(vec![]);
        let mut p = player();
        p.set_weapon(0, 1); // dagger
        p.set_weapon(4, 1); // sword
        p.set_ready_weapon(1);
        let m = ChoiceMenu::equipment(EquipmentKind::Weapon, &exe, &p);
        assert_eq!(keys(&m), vec![b'0', b'1', b'5']);
        assert_eq!(m.current_key(), Some(b'1'), "highlight starts on the ready weapon");
        assert!(m.rows.iter().all(|r| !r.label.contains("Mace") || r.key == b'2'));
        assert!(!keys(&m).contains(&b'2'));
    }

    #[test]
    fn armour_and_spell_lists_follow_ownership() {
        let exe = Exe::unchecked(vec![]);
        let mut p = player();
        p.set_armor(0, 1);
        p.set_ready_armor(1);
        let a = ChoiceMenu::equipment(EquipmentKind::Armor, &exe, &p);
        assert_eq!(keys(&a), vec![b'0', b'1']);
        // spell(0) is Light, ready index 1.
        p.set_byte(off::SPELLS, 0x01);
        p.set_ready_spell(1);
        let s = ChoiceMenu::equipment(EquipmentKind::Spell, &exe, &p);
        assert_eq!(s.rows[0].key, b'0');
        assert!(keys(&s).contains(&b'1'));
        assert!(!keys(&s).contains(&b'9'));
    }

    #[test]
    fn digits_and_enter_return_the_original_selector_key() {
        let mut m = ChoiceMenu::new("Ready weapon", "Digit?", vec![ChoiceRow::new(b'0', "0  Hands"), ChoiceRow::new(b'5', "5  Sword")], Some(b'5'));
        assert_eq!(m.input(ChoiceKey::Digit(b'9')), Some(b'9'), "unowned digits still finish the command");
        assert_eq!(m.input(ChoiceKey::Confirm), Some(b'5'));
        assert_eq!(m.input(ChoiceKey::Up), None);
        assert_eq!(m.current_key(), Some(b'0'));
        assert_eq!(m.input(ChoiceKey::Confirm), Some(b'0'));
        assert_eq!(m.input(ChoiceKey::Down), None);
        assert_eq!(m.current_key(), Some(b'5'));
    }

    #[test]
    fn draw_puts_every_row_on_its_own_line_inside_the_map() {
        let rows: Vec<_> = (0..=9).map(|i| ChoiceRow::new(b'0' + i, format!("{i}  Weapon{i}"))).collect();
        let m = ChoiceMenu::new("Ready weapon", "Digit or Enter. Esc ignored.", rows, Some(b'0'));
        let lines = screen(&m.draw());
        assert!(lines.iter().any(|l| l.contains("Ready weapon")));
        for i in 0..=9 {
            let hits: Vec<_> = lines.iter().filter(|l| l.contains(&format!("{i}  Weapon{i}"))).collect();
            assert_eq!(hits.len(), 1, "item {i} must appear on exactly one line: {lines:?}");
        }
        assert!(lines.iter().any(|l| l.contains("Digit or Enter. Esc ignored.")), "{lines:?}");
        assert!(lines[20..].iter().all(|l| l.is_empty()), "the message band must stay free");
        // Compact: the panel is narrower than the 40-column screen.
        let painted: Vec<&String> = lines[..20].iter().filter(|l| !l.is_empty()).collect();
        assert!(painted.iter().all(|l| l.len() < 40), "panel must leave a map margin: {painted:?}");
    }

    #[test]
    fn paging_keeps_the_highlight_visible() {
        let rows: Vec<_> = (0..20).map(|i| ChoiceRow::new(b'a' + i as u8, format!("item{i}"))).collect();
        let mut m = ChoiceMenu::new("Many", "hint", rows, None);
        assert_eq!(m.scroll, 0);
        assert!(!m.more_above());
        assert!(m.more_below(), "20 rows do not fit in one window");
        let first = screen(&m.draw());
        assert!(first.iter().any(|l| l.contains("v more")), "{first:?}");
        assert!(first.iter().all(|l| !l.contains("^ more")), "{first:?}");
        for _ in 0..12 {
            m.input(ChoiceKey::Down);
        }
        assert_eq!(m.selected, 12);
        assert!(m.scroll > 0, "the window must follow the highlight");
        let lines = screen(&m.draw());
        assert!(lines.iter().any(|l| l.contains("item12")), "{lines:?}");
        assert!(lines.iter().all(|l| !l.contains("item0")), "scrolled-off rows must leave the window: {lines:?}");
        assert!(lines.iter().any(|l| l.contains("^ more")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("v more")), "{lines:?}");
        m.input(ChoiceKey::PageUp);
        assert_eq!(m.selected, 0);
        assert_eq!(m.scroll, 0);
        let back = screen(&m.draw());
        assert!(back.iter().any(|l| l.contains("item0")), "{back:?}");
        assert!(back.iter().any(|l| l.contains("v more")), "{back:?}");
    }

    #[test]
    fn vendor_prices_are_right_aligned_on_the_same_line() {
        let rows = vec![ChoiceRow::new(b'0', "0  Leave"), ChoiceRow::priced(b'1', "1  Dagger", 91), ChoiceRow::priced(b'6', "6  Great Sword", 1234)];
        let m = ChoiceMenu::new("Weapons", "Digit or Enter. 0 leaves.", rows, Some(b'0'));
        let lines = screen(&m.draw());
        let dagger = lines.iter().find(|l| l.contains("1  Dagger")).unwrap_or_else(|| panic!("{lines:?}"));
        let sword = lines.iter().find(|l| l.contains("6  Great Sword")).unwrap_or_else(|| panic!("{lines:?}"));
        assert!(dagger.contains("91g"), "{dagger:?}");
        assert!(sword.contains("1234g"), "{sword:?}");
        assert!(dagger.trim_end().ends_with("91g"), "price should sit on the right: {dagger:?}");
        assert!(sword.trim_end().ends_with("1234g"), "price should sit on the right: {sword:?}");
        let d_at = dagger.rfind("91g").unwrap();
        let s_at = sword.rfind("1234g").unwrap();
        assert_eq!(d_at + "91g".len(), s_at + "1234g".len(), "prices must share a right edge: {dagger:?} / {sword:?}");
        assert!(lines.iter().all(|l| l.len() <= 40), "{lines:?}");
        assert!(lines[..20].iter().filter(|l| !l.is_empty()).all(|l| l.len() < 40), "{lines:?}");
    }

    #[test]
    fn requirements_and_star_match_ready_wear_usability() {
        let exe = Exe::unchecked(vec![]);
        let mut p = player();
        p.set_byte(off::AGI, 0x20); // displayed 20: axe (19) works, bow (21) does not
        p.set_weapon(0, 1);
        p.set_weapon(2, 1);
        p.set_weapon(3, 1);
        p.set_ready_weapon(1);
        let m = ChoiceMenu::equipment(EquipmentKind::Weapon, &exe, &p);
        let dagger = m.rows.iter().find(|r| r.key == b'1').unwrap();
        let axe = m.rows.iter().find(|r| r.key == b'3').unwrap();
        let bow = m.rows.iter().find(|r| r.key == b'4').unwrap();
        assert_eq!(dagger.requirement.unwrap().label(), "Agi 9");
        assert!(dagger.usable);
        assert_eq!(axe.requirement.unwrap().label(), "Agi 19");
        assert!(axe.usable);
        assert_eq!(bow.requirement.unwrap().label(), "Agi 21");
        assert!(!bow.usable);
        let lines = screen(&m.draw());
        let bow_line = lines.iter().find(|l| l.contains(&bow.label)).unwrap_or_else(|| panic!("{lines:?}"));
        let axe_line = lines.iter().find(|l| l.contains(&axe.label)).unwrap_or_else(|| panic!("{lines:?}"));
        assert!(bow_line.contains('*'), "unusable bow must be starred: {bow_line:?}");
        assert!(bow_line.contains("Agi 21"), "{bow_line:?}");
        assert!(!axe_line.contains('*'), "usable axe must not be starred: {axe_line:?}");
        assert!(axe_line.contains("Agi 19"), "{axe_line:?}");
        assert!(lines.iter().all(|l| l.len() <= 40), "{lines:?}");
    }

    #[test]
    fn tight_rows_put_the_highlighted_requirement_on_a_detail_line() {
        let req = crate::equipment::use_requirement(EquipmentKind::Weapon, 5).unwrap();
        let rows = vec![ChoiceRow { key: b'5', label: "5  A Very Extremely Long Sword Name".into(), price: Some(1234), requirement: Some(req), usable: false }];
        let m = ChoiceMenu::new("Weapons", "Digit or Enter. 0 leaves.", rows, Some(b'5'));
        let lines = screen(&m.draw());
        assert!(lines.iter().any(|l| l.contains("A Very Extremely Long Sword Name")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("1234g")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("Agi 29") && l.contains("can't use")), "{lines:?}");
        assert!(lines.iter().all(|l| l.len() <= 40), "{lines:?}");
    }
}
