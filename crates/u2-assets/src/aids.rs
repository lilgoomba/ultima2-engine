//! Engine-only screens: help (F3), the combined Ztats character sheet
//! (Z or F6, when Character is on), the dungeon automap and the overworld
//! mini-map (Tab), the save-slot picker (F2), and the key-rebinding list.
//! All are drawn as the original's 40×25 text screen (or, for the mini-map,
//! as a 320×200 RGB frame).

use crate::bindings::{Action, Bindings, KeyName};
use crate::crawl::Crawl;
use crate::gamedir::GameDir;
use crate::map::{MapGroup, MapId, MapKind, WorldMap};
use crate::save::PlayerRecord;
use crate::save::{self};
use crate::slots::{self, Slot};
use crate::text::{TextOp, TextWriter};
use std::collections::{HashMap, HashSet};

const HEAD: u8 = 2;
const LABEL: u8 = 0;
const NOTE: u8 = 6;

fn writer() -> TextWriter {
    let mut w = TextWriter::new();
    w.right = 0x27;
    w
}

fn at(w: &mut TextWriter, col: u8, row: u8, s: &str, attr: u8) {
    w.at(col, row);
    w.attr = attr;
    w.text(s.as_bytes());
}

fn center(w: &mut TextWriter, row: u8, s: &str, attr: u8) {
    let col = 2 + (36usize.saturating_sub(s.len()) / 2) as u8;
    at(w, col, row, s, attr);
}

/// F3 command reference.
pub fn help_screen() -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, "Commands  (the game is paused)", HEAD);
    let lines = [
        "Arrows/N/S move   E enter/leave",
        "B board   X X-it   P pass (free)",
        "Space wait (0.10 food)   Q save",
        "A then direction: attack",
        "T then direction: talk/shop",
        "O then direction: offer gold",
        "R/W/M then digit: ready/wear/spell",
        "C cast   F fire (ship)   G get",
        "K climb   D descend   L launch",
        "Z Ztats   Ctrl-S sound   Esc quit",
        "",
        "Engine keys (not the original's):",
        "F1 options   F4 turbo   Alt+Enter",
        "F2 slots   F5/F9 quicksave/load",
        "F3 this help   Z ztats+sheet",
        "F12 screenshot   PgUp message log",
        "Tab dungeon/world map (when on)",
        "Alt-R reload   Alt-M title   Alt-X",
        "F1 Sound: Original/Enhanced/Mute",
        "Mute: effects only, not the music",
    ];
    for (i, l) in lines.iter().enumerate() {
        at(&mut w, 2, 3 + i as u8, l, if *l == "Engine keys (not the original's):" { HEAD } else { LABEL });
    }
    center(&mut w, 23, "Esc or F3: resume", HEAD);
    w.ops
}

fn show_enum<T: std::fmt::Debug>(v: Option<T>) -> String {
    v.map(|x| format!("{x:?}")).unwrap_or_else(|| "-".into())
}

/// What the combined Ztats needs besides the PLAYER record and name table.
#[derive(Debug, Clone, Default)]
pub struct ZtatsPlace {
    pub location: String,
    pub transport: String,
}

/// Pages of a Ztats view (one page when Character is off).
#[derive(Debug, Clone)]
pub struct ZtatsView {
    pub pages: Vec<Vec<TextOp>>,
    pub page: usize,
}

impl ZtatsView {
    pub fn new(pages: Vec<Vec<TextOp>>) -> Option<Self> {
        if pages.is_empty() {
            None
        } else {
            Some(ZtatsView { pages, page: 0 })
        }
    }

    pub fn ops(&self) -> &[TextOp] {
        &self.pages[self.page]
    }

    /// Advance to the next page. `true` if this was the last page (close it).
    pub fn advance(&mut self) -> bool {
        if self.page + 1 < self.pages.len() {
            self.page += 1;
            false
        } else {
            true
        }
    }
}

/// Original Ztats, or the combined sheet when `enhanced` is set.
pub fn ztats_pages(enhanced: bool, p: &PlayerRecord, names: &[Vec<u8>], place: &ZtatsPlace) -> Vec<Vec<TextOp>> {
    if enhanced {
        enhanced_ztats(p, names, place)
    } else {
        vec![crate::text::ztats(p, names)]
    }
}

/// Unique settlement, castle, dungeon or tower name for a map, when one
/// is known from the original maps and published geography (SPEC §28).
/// The executable only has the generic -Village / -Town / -Castle words.
pub fn place_name(map: MapId) -> Option<&'static str> {
    match (map.group, map.tens(), map.ones()) {
        (MapGroup::X, 0, 3) => Some("Shadow Guard"),
        (MapGroup::X, 1, 1) => Some("Baradin's Town"),
        (MapGroup::X, 1, 5) => Some("Greenland Dungeon"),
        (MapGroup::X, 2, 1) => Some("Le Jester"),
        (MapGroup::X, 2, 2) => Some("Towne Linda"),
        (MapGroup::X, 2, 3) => Some("Lord British's Castle"),
        (MapGroup::X, 2, 4) => Some("South America Tower"),
        (MapGroup::X, 2, 5) => Some("Greenland Dungeon"),
        (MapGroup::X, 3, 1) => Some("Port Bonifice"),
        (MapGroup::X, 3, 2) => Some("New San Antonio"),
        (MapGroup::X, 3, 3) => Some("Lord British's Castle"),
        (MapGroup::X, 3, 4) => Some("Egypt Tower"),
        (MapGroup::X, 3, 5) => Some("Greenland Dungeon"),
        (MapGroup::X, 4, 1) => Some("Pirates Harbour"),
        (MapGroup::X, 4, 5) => Some("Greenland Dungeon"),
        (MapGroup::G, 1, 5) => Some("Mercury Dungeon"),
        (MapGroup::G, 3, 2) => Some("Towne Mary"),
        (MapGroup::G, 4, 1) => Some("Village of the Preppies"),
        (MapGroup::G, 4, 4) => Some("Jupiter Tower"),
        (MapGroup::G, 4, 5) => Some("Jupiter Dungeon"),
        (MapGroup::G, 6, 1) => Some("New Jester"),
        (MapGroup::G, 7, 1) => Some("Computer Camp"),
        (MapGroup::G, 8, 1) => Some("Tommersville"),
        (MapGroup::G, 8, 2) => Some("Towne Makler"),
        (MapGroup::G, 8, 5) => Some("Pluto Dungeon"),
        (MapGroup::G, 9, 2) => Some("Towne Basko"),
        (MapGroup::G, 9, 3) => Some("Castle Barataria"),
        _ => None,
    }
}

/// A plain-words location, two lines: the unique place name (or a generic
/// kind if the map has no name of its own), then the era or planet, a
/// dungeon or tower level, and the coordinates. Joined with a newline so
/// the combined Ztats sheet can draw each line in 40 columns.
/// Example: "Greenland Dungeon\n2112 A.D. L0 at 5,5".
pub fn format_location(map: MapId, x: u8, y: u8, level: Option<u8>, in_space: bool, era: &str, planet: &str) -> String {
    if in_space {
        return if planet.is_empty() { "In space\n".into() } else { format!("In space\norbiting {planet}") };
    }
    let place = place_name(map).unwrap_or(match map.kind() {
        Some(MapKind::Planet) => "Wilderness",
        Some(MapKind::Town) => match map.ones() {
            1 => "Village",
            3 => "Castle",
            _ => "Town",
        },
        Some(MapKind::Tower) => "Tower",
        Some(MapKind::Dungeon) => "Dungeon",
        None => "Map",
    });
    let where_ = if map.group == MapGroup::X { era.trim() } else { planet.trim() };
    let mut second = String::new();
    if !where_.is_empty() {
        second.push_str(where_);
    }
    if let Some(n) = level {
        if !second.is_empty() {
            second.push(' ');
        }
        second.push_str(&format!("L{n}"));
    }
    if second.is_empty() {
        second = format!("at {x},{y}");
    } else {
        second.push_str(&format!(" at {x},{y}"));
    }
    format!("{place}\n{second}")
}

fn nm(names: &[Vec<u8>], n: u8) -> &[u8] {
    names.get(n as usize).map(Vec::as_slice).unwrap_or(b"")
}

fn bcd_u8(v: u8) -> String {
    // Same two-nibble print as TextWriter::bcd (the original Ztats).
    format!("{}{}", char::from((v >> 4) | 0x30), char::from((v & 15) | 0x30))
}

fn trim_ascii(s: &[u8]) -> String {
    String::from_utf8_lossy(s).trim().to_string()
}

/// Combined, paged Ztats (Character option on). Keeps every original field
/// in order and adds hits, food, gold, experience, craft and a plain-words
/// location. Lines wrap between items, never mid-word; 40 columns.
pub fn enhanced_ztats(p: &PlayerRecord, names: &[Vec<u8>], place: &ZtatsPlace) -> Vec<Vec<TextOp>> {
    let lines = inventory_lines(p, names);
    let n = lines.len().div_ceil(LIST_ROWS).max(1);
    (0..n).map(|page| draw_enhanced_page(p, names, place, &lines, page, n)).collect()
}

/// Rows 14..=21 hold the inventory lists; more spill onto further pages.
const LIST_ROWS: usize = 8;
const LIST_TOP: u8 = 14;
const RIGHT: usize = 39; // last column written (0..=39)

fn draw_enhanced_page(p: &PlayerRecord, names: &[Vec<u8>], place: &ZtatsPlace, lines: &[Vec<(u8, String, u8)>], page: usize, pages: usize) -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, "Ztats - character", HEAD);
    let name = p.name();
    center(&mut w, 2, if name.is_empty() { "(no name)" } else { name }, 2);
    // The original identity line, kept verbatim in content.
    let level = bcd_u8(p.byte(save::off::EXP));
    let sex = if p.byte(save::off::SEX) == b'M' { "Male" } else { "Female" };
    let race = trim_ascii(nm(names, p.byte(save::off::RACE).wrapping_add(0x44)));
    let class = trim_ascii(nm(names, p.byte(save::off::CLASS).wrapping_add(0x48)));
    put_fit(&mut w, 1, 3, &format!("A Level {level} {sex} {race} {class}"), 2);
    put_fit(&mut w, 1, 4, &format!("Hits {}  Food {}  Gold {}", p.hits(), p.food(), p.gold()), LABEL);
    let craft = if place.transport.is_empty() { "Foot" } else { place.transport.as_str() };
    put_fit(&mut w, 1, 5, &format!("Experience {}     Craft {craft}", p.experience()), LABEL);
    // Two lines so a long unique name plus the era and coordinates stay
    // inside 40 columns. Ready items then start on row 8; attributes use
    // the previously blank row 13.
    let mut loc_row = 6u8;
    for line in place.location.lines().take(2) {
        if !line.is_empty() {
            put_fit(&mut w, 1, loc_row, line, LABEL);
        }
        loc_row = loc_row.saturating_add(1);
    }
    ready_line(&mut w, 8, "  WEAPON-", nm(names, p.ready_weapon().wrapping_add(0x13)), "Torches-", p.byte(save::off::TORCHES));
    ready_line(&mut w, 9, "  ARMOUR-", nm(names, p.ready_armor().wrapping_add(0x1D)), "Keys-", p.byte(save::off::KEYS));
    ready_line(&mut w, 10, "  SPELL-", nm(names, p.ready_spell().wrapping_add(0x24)), "Tools-", p.byte(save::off::TOOLS));
    // Attributes in two columns, original names and BCD values.
    for (i, (idx, off)) in [(0x3Eu8, 0x15usize), (0x3F, 0x16), (0x40, 0x17), (0x41, 0x18), (0x42, 0x19), (0x43, 0x1A)].into_iter().enumerate() {
        let (col, row) = (1u8 + 19 * (i as u8 % 2), 11 + (i as u8 / 2));
        let s = format!("{}-{}", trim_ascii(nm(names, idx)), bcd_u8(p.byte(off)));
        put_fit(&mut w, col, row, &s, LABEL);
    }
    for (r, line) in lines.iter().skip(page * LIST_ROWS).take(LIST_ROWS).enumerate() {
        for (col, s, attr) in line {
            put_fit(&mut w, *col, LIST_TOP + r as u8, s, *attr);
        }
    }
    if lists_mark_ready(lines) {
        put_fit(&mut w, 1, 22, "* ready", 2);
    }
    let foot = if page + 1 < pages { format!("Page {} of {pages}: any key for more", page + 1) } else { "Any key: back".into() };
    center(&mut w, 23, &foot, HEAD);
    w.ops
}

fn put_fit(w: &mut TextWriter, col: u8, row: u8, s: &str, attr: u8) {
    let max = RIGHT.saturating_sub(col as usize) + 1;
    let s: String = s.chars().take(max).collect();
    at(w, col, row, &s, attr);
}

/// Ready item on the left, torch/key/tool count on the right, never overlapping.
fn ready_line(w: &mut TextWriter, row: u8, label: &str, name: &[u8], count_label: &str, count: u8) {
    let left = format!("{label}{}", trim_ascii(name));
    let right = format!("{}{}", count_label, bcd_u8(count));
    let right_col = (RIGHT + 1).saturating_sub(right.len()).max(left.len() + 2);
    put_fit(w, 1, row, &left, LABEL);
    // The item name uses attribute 5, as the original WEAPON-/ARMOUR-/SPELL- line.
    let name_s = trim_ascii(name);
    if !name_s.is_empty() {
        put_fit(w, (1 + label.len()) as u8, row, &name_s, 5);
    }
    put_fit(w, right_col as u8, row, &right, LABEL);
    // Recount in attribute 6, after the label.
    put_fit(w, (right_col + count_label.len()) as u8, row, &bcd_u8(count), 6);
}

fn inventory_lines(p: &PlayerRecord, names: &[Vec<u8>]) -> Vec<Vec<(u8, String, u8)>> {
    let lists = [
        ("Weapons: ", 0x40usize, 1u8..10, 0x13u8, b"s-" as &[u8], p.ready_weapon()),
        ("Armour: ", 0x60, 1..7, 0x1D, b"-", p.ready_armor()),
        ("Spells: ", 0x80, 1..10, 0x24, b"s-", p.ready_spell()),
        ("Items: ", 0xA0, 0..16, 0x2E, b"", 0xFF), // suffix per item 3 is special
    ];
    let mut out = Vec::new();
    for (head, base, range, offset, suffix, ready) in lists {
        let mut entries = Vec::new();
        for i in range {
            let v = p.byte(base + i as usize);
            if v == 0 {
                continue;
            }
            let suf: &[u8] = if head.starts_with("Items") {
                if i == 3 {
                    b"-"
                } else {
                    b"s-"
                }
            } else {
                suffix
            };
            let mut s = trim_ascii(nm(names, i.wrapping_add(offset)));
            s.push_str(&String::from_utf8_lossy(suf));
            s.push_str(&bcd_u8(v));
            if i == ready {
                s.push('*');
            }
            entries.push((s, i == ready));
        }
        out.extend(flow_list(head, &entries));
    }
    out
}

fn lists_mark_ready(lines: &[Vec<(u8, String, u8)>]) -> bool {
    lines.iter().flatten().any(|(_, s, _)| s.contains('*'))
}

fn flow_list(head: &str, entries: &[(String, bool)]) -> Vec<Vec<(u8, String, u8)>> {
    let mut rows = Vec::new();
    let mut line: Vec<(u8, String, u8)> = vec![(1, head.to_string(), 3)];
    let mut col = 1 + head.len();
    if entries.is_empty() {
        line.push((col as u8, "none".into(), LABEL));
        rows.push(line);
        return rows;
    }
    for (i, (s, hi)) in entries.iter().enumerate() {
        let last = i + 1 == entries.len();
        let piece = if last { s.clone() } else { format!("{s} ") };
        if col > 1 + head.len() && col + piece.len() - 1 > RIGHT {
            rows.push(std::mem::take(&mut line));
            col = 1;
        }
        line.push((col as u8, piece.clone(), if *hi { 2 } else { LABEL }));
        col += piece.len();
    }
    rows.push(line);
    rows
}

/// The former one-page F6 sheet, kept so evidence can show the overflow it had.
pub fn legacy_character_screen(p: &PlayerRecord, map: MapId, transport: &str) -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, "Character  (the game is paused)", HEAD);
    at(&mut w, 2, 3, &format!("Name: {}", p.name()), LABEL);
    at(&mut w, 2, 4, &format!("Sex: {}   Race: {}   Class: {}", show_enum(p.sex()), show_enum(p.race()), show_enum(p.class())), LABEL);
    at(&mut w, 2, 6, &format!("STR {:02}  AGI {:02}  STA {:02}", p.strength(), p.agility(), p.stamina()), LABEL);
    at(&mut w, 2, 7, &format!("CHA {:02}  WIS {:02}  INT {:02}", p.charisma(), p.wisdom(), p.intelligence()), LABEL);
    at(&mut w, 2, 9, &format!("Hits {}   Food {}   Gold {}", p.hits(), p.food(), p.gold()), LABEL);
    at(&mut w, 2, 10, &format!("Experience {}", p.experience()), LABEL);
    at(&mut w, 2, 11, &format!("Torches {}  Keys {}  Tools {}", p.torches(), p.keys(), p.tools()), LABEL);
    at(&mut w, 2, 13, &format!("Map {}   At {},{}", map, p.x(), p.y()), LABEL);
    at(&mut w, 2, 14, &format!("Craft {transport}"), LABEL);
    at(&mut w, 2, 16, &format!("Ready W/A/S  {} / {} / {}", p.ready_weapon(), p.ready_armor(), p.ready_spell()), LABEL);
    center(&mut w, 23, "Esc or F6: resume", HEAD);
    w.ops
}

// ----- seen tiles (session + optional sidecar; never in PLAYER) -----

/// Seen cells of one 64×64 world (or 16×16×16 dungeon).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenSet {
    cells: HashSet<(u8, u8, u8)>,
}

impl SeenSet {
    pub fn mark(&mut self, level: u8, x: u8, y: u8) {
        self.cells.insert((level, x, y));
    }
    pub fn has(&self, level: u8, x: u8, y: u8) -> bool {
        self.cells.contains(&(level, x, y))
    }
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

/// Seen cells per map, keyed by the map file name (`MAPX30`, `MAPD00`, ...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenMaps {
    pub maps: HashMap<String, SeenSet>,
}

impl SeenMaps {
    pub fn of(&mut self, id: MapId) -> &mut SeenSet {
        self.maps.entry(id.to_string()).or_default()
    }
    pub fn get(&self, id: MapId) -> Option<&SeenSet> {
        self.maps.get(&id.to_string())
    }
    pub fn mark_world_view(&mut self, id: MapId, left: u8, top: u8, cols: u8, rows: u8) {
        let set = self.of(id);
        for dy in 0..rows {
            for dx in 0..cols {
                set.mark(0, left.wrapping_add(dx), top.wrapping_add(dy));
            }
        }
    }
    pub fn mark_dungeon(&mut self, id: MapId, crawl: &Crawl) {
        self.of(id).mark(crawl.level, crawl.x, crawl.y);
    }
}

/// 16×16 cells of the current dungeon level, plus a level list.
pub fn automap(crawl: &Crawl, seen: &SeenSet) -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, &format!("Dungeon map  level {}  (paused)", crawl.level), HEAD);
    // 16×16 at columns 12..27, rows 3..18.
    for y in 0..16u8 {
        for x in 0..16u8 {
            let ch = if x == crawl.x && y == crawl.y {
                b'@'
            } else if !seen.has(crawl.level, x, y) {
                b' '
            } else {
                let c = crawl.cell(crawl.level, x, y);
                match c & 0x0F {
                    0 => b'.',
                    _ if c & 0x80 != 0 => b'+', // ladder / special high bit
                    _ => b'#',
                }
            };
            at(&mut w, 12 + x, 3 + y, std::str::from_utf8(&[ch]).unwrap_or("."), if ch == b'@' { 4 } else { LABEL });
        }
    }
    at(&mut w, 2, 21, "@ you   . floor   # wall   + special", NOTE);
    at(&mut w, 2, 22, "Only tiles you have walked are shown.", NOTE);
    center(&mut w, 23, "Esc or Tab: resume", HEAD);
    w.ops
}

/// Colour for a world/town tile id (EGA RGB), used by the mini-map.
pub fn tile_color(tile: u8) -> [u8; 3] {
    // EGA palette indices chosen to read at 1 pixel per cell.
    const EGA: [[u8; 3]; 16] = [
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
    let i = match tile {
        0 => 1,     // water: blue
        1 => 2,     // swamp: green
        2 => 10,    // grass: light green
        3 => 2,     // forest: green
        4 => 6,     // mountain: brown
        5..=9 => 7, // settlements / terrain
        10 => 14,   // signpost: yellow
        11..=19 => 7,
        20..=31 => 4,  // craft / special
        32..=59 => 12, // NPCs / monsters (approx)
        60..=63 => 15, // party
        _ => 8,
    };
    EGA[i]
}

/// A 320×200 mini-map: 2×2 pixels per 64×64 cell, letterboxed in the
/// play window, with unseen cells black and the party as a white blink.
pub fn minimap_rgb(map: &WorldMap, seen: &SeenSet, px: u8, py: u8) -> Vec<u8> {
    let mut rgb = vec![0u8; 320 * 200 * 3];
    // 64×64 cells at 2×2, centred in the 320×160 map band (rows 0..160).
    let left = (320 - 128) / 2;
    let top = (160 - 128) / 2;
    let w = map.width.min(64) as u8;
    let h = map.height.min(64) as u8;
    for y in 0..h {
        for x in 0..w {
            let colour = if !seen.has(0, x, y) {
                [0, 0, 0]
            } else if x == px && y == py {
                [255, 255, 255]
            } else {
                tile_color(map.cell(x as usize, y as usize))
            };
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = left + x as usize * 2 + dx;
                    let sy = top + y as usize * 2 + dy;
                    let i = (sy * 320 + sx) * 3;
                    rgb[i..i + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    // Caption in the message band is left to the host (text ops on top).
    rgb
}

pub fn minimap_caption() -> Vec<TextOp> {
    let mut w = writer();
    at(&mut w, 2, 21, "World map  (seen tiles only)", NOTE);
    at(&mut w, 2, 22, "White square: you.", NOTE);
    center(&mut w, 23, "Esc or Tab: resume", HEAD);
    w.ops
}

/// F2 slot picker.
pub fn slot_screen(g: &GameDir, chosen: usize) -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, "Save slots  (the game is paused)", HEAD);
    at(&mut w, 2, 3, "Slot 1 is the live Q save (PLAYER.U2).", NOTE);
    let entries: Vec<(Slot, String)> = Slot::NUMBERS
        .into_iter()
        .map(|s| (s, slots::summary(&slots::slot_dir(g, s))))
        .chain([(Slot::Quick, slots::summary(&slots::slot_dir(g, Slot::Quick))), (Slot::Auto, slots::summary(&slots::slot_dir(g, Slot::Auto)))])
        .collect();
    for (i, (slot, sum)) in entries.iter().enumerate() {
        let sel = i == chosen;
        let mark = if sel { ">" } else { " " };
        let label = match slot {
            Slot::Number(n) => format!("{n}"),
            Slot::Quick => "Q".into(),
            Slot::Auto => "A".into(),
        };
        at(&mut w, 2, 5 + i as u8, &format!("{mark} {label}  {sum}"), if sel { 4 } else { LABEL });
    }
    at(&mut w, 2, 13, "S save   L load   D delete", HEAD);
    at(&mut w, 2, 14, "Enter loads   Esc resumes", HEAD);
    at(&mut w, 2, 16, "Slot 2-5, Q and A write only that folder.", LABEL);
    at(&mut w, 2, 17, "Q (the key) and slot 1 write PLAYER.U2.", LABEL);
    w.ops
}

pub fn slot_at(chosen: usize) -> Slot {
    match chosen {
        0..=4 => Slot::Number((chosen as u8) + 1),
        5 => Slot::Quick,
        _ => Slot::Auto,
    }
}

pub const SLOT_COUNT: usize = 7;

/// The rebinding list (Enter on F1 → Keys). `cursor` is the selected action;
/// `listening` is Some when the next key will be captured.
pub fn rebind_screen(b: &Bindings, cursor: usize, listening: bool) -> Vec<TextOp> {
    let mut w = writer();
    center(&mut w, 1, "Keys  (the game is paused)", HEAD);
    let start = if cursor >= 16 { cursor - 15 } else { 0 };
    for (i, a) in Action::ALL.iter().enumerate().skip(start).take(16) {
        let y = 3 + (i - start) as u8;
        let sel = i == cursor;
        let key = b.get(*a);
        let mark = if sel { ">" } else { " " };
        at(&mut w, 2, y, &format!("{mark} {:<14} {}", a.label(), key), if sel { 4 } else { LABEL });
    }
    if listening {
        at(&mut w, 2, 21, "Press the new key (Esc cancels).", HEAD);
    } else {
        at(&mut w, 2, 21, "Enter: rebind   R: reset all   Esc: back", HEAD);
    }
    at(&mut w, 2, 22, "F-keys, Esc, Tab and PgUp/PgDn are reserved.", NOTE);
    w.ops
}

pub fn rebind_apply(b: &mut Bindings, action: Action, name: &str) -> Result<(), &'static str> {
    let k = KeyName::parse(name).ok_or("that key is reserved or unknown")?;
    b.set(action, k);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{Class, Race, Sex};

    #[test]
    fn help_and_sheet_fit() {
        let ops = help_screen();
        assert!(ops.iter().all(|o| matches!(o, TextOp::Put { col, row, .. } if *col < 40 && *row < 25)));
        let mut p = PlayerRecord::empty();
        p.set_name("Avatar");
        let ops = legacy_character_screen(&p, MapId::parse("MAPX30").unwrap(), "Foot");
        assert!(ops.iter().any(|o| matches!(o, TextOp::Put { ch: b'A', .. })));
    }

    #[test]
    fn seen_and_minimap_size() {
        let mut seen = SeenSet::default();
        seen.mark(0, 3, 4);
        assert!(seen.has(0, 3, 4) && !seen.has(0, 0, 0));
        let map = WorldMap { id: MapId::parse("MAPX30"), width: 64, height: 64, cells: vec![2u8; 64 * 64] };
        let rgb = minimap_rgb(&map, &seen, 3, 4);
        assert_eq!(rgb.len(), 320 * 200 * 3);
        // The party cell is white; an unseen neighbour stays black.
    }

    #[test]
    fn rebind_rejects_reserved_keys() {
        let mut b = Bindings::default();
        assert!(rebind_apply(&mut b, Action::Attack, "f1").is_err());
        assert!(rebind_apply(&mut b, Action::Attack, "j").is_ok());
        assert_eq!(b.get(Action::Attack), "j");
    }

    /// Name table indices used by Ztats (SPEC §28), for tests that must not
    /// read the owned executable.
    fn test_names() -> Vec<Vec<u8>> {
        let mut n = vec![Vec::new(); 256];
        let put = |n: &mut [Vec<u8>], i: u8, s: &str| n[i as usize] = s.as_bytes().to_vec();
        for (i, s) in ["Hands", "Dagger", "Mace", "Axe", "Bow", "Sword", "Great Sword", "Light Sword", "Phaser", "Quick Sword"].into_iter().enumerate() {
            put(&mut n, 0x13 + i as u8, s);
        }
        for (i, s) in ["Skin", "Cloth", "Leather", "Chain", "Plate", "Reflect", "Power"].into_iter().enumerate() {
            put(&mut n, 0x1D + i as u8, s);
        }
        for (i, s) in ["None", "Light", "Down Ladder", "Up Ladder", "PassWall", "Surface", "Prayer", "Magic Missile", "Blink", "Kill"].into_iter().enumerate() {
            put(&mut n, 0x24 + i as u8, s);
        }
        for (i, s) in
            ["Ring", "Wand", "Staff", "Boots", "Cloak", "Helm", "Gem", "Ankh", "Red Gem", "Skull Key", "Green Gem", "Brass Button", "Blue Tassle", "Strange Coin", "Green Idol", "Tri-lithium"]
                .into_iter()
                .enumerate()
        {
            put(&mut n, 0x2E + i as u8, s);
        }
        for (i, s) in ["Strength", "Agility", "Stamina", "Charisma", "Wisdom", "Intell."].into_iter().enumerate() {
            put(&mut n, 0x3E + i as u8, s);
        }
        for (i, s) in ["Human", "Elf", "Dwarf", "Hobbit"].into_iter().enumerate() {
            put(&mut n, 0x44 + i as u8, s);
        }
        for (i, s) in ["Fighter", "Cleric", "Wizard", "Thief"].into_iter().enumerate() {
            put(&mut n, 0x48 + i as u8, s);
        }
        n
    }

    fn bcd(v: u8) -> u8 {
        ((v / 10) << 4) | (v % 10)
    }

    fn packed(v: u16) -> (u8, u8) {
        let v = v.min(9999);
        (bcd((v / 100) as u8), bcd((v % 100) as u8))
    }

    /// A character that stresses the 40-column layout: a 15-letter name,
    /// Female Hobbit Fighter, max counts, every item owned, a long location.
    fn maxed() -> PlayerRecord {
        let mut p = PlayerRecord::empty();
        p.set_name("MaximilianXXXXX"); // 15 characters (the record's cap)
        p.set_sex(Sex::Female);
        p.set_race(Race::Hobbit);
        p.set_class(Class::Fighter);
        let (h, l) = packed(9999);
        p.set_byte(save::off::HITS, h);
        p.set_byte(save::off::HITS + 1, l);
        p.set_byte(save::off::FOOD, h);
        p.set_byte(save::off::FOOD + 1, l);
        p.set_byte(save::off::GOLD, h);
        p.set_byte(save::off::GOLD + 1, l);
        p.set_byte(save::off::EXP, h);
        p.set_byte(save::off::EXP + 1, l);
        for o in [save::off::STR, save::off::AGI, save::off::STA, save::off::CHA, save::off::WIS, save::off::INT] {
            p.set_byte(o, bcd(99));
        }
        p.set_ready_weapon(9);
        p.set_ready_armor(6);
        p.set_ready_spell(7);
        p.set_torches(99);
        p.set_byte(save::off::KEYS, bcd(99));
        p.set_byte(save::off::TOOLS, bcd(99));
        for i in 0..save::WEAPON_COUNT {
            p.set_weapon(i, 99);
        }
        for i in 0..save::ARMOR_COUNT {
            p.set_armor(i, 99);
        }
        for i in 0..save::SPELL_COUNT {
            p.set_spell(i, 99);
        }
        for i in 0..save::ITEM_COUNT {
            p.set_item(i, 99);
        }
        p
    }

    fn place() -> ZtatsPlace {
        ZtatsPlace { location: format_location(MapId::parse("MAPX05").unwrap(), 15, 15, Some(15), false, "9,000,000 B.C.", "Earth"), transport: "Rocket".into() }
    }

    fn rows(ops: &[TextOp]) -> [String; 25] {
        let cells = crate::readable::written_cells_from_ops(ops);
        let mut out = [(); 25].map(|_| String::new());
        for r in 0..25 {
            let mut s = String::new();
            for c in 0..40 {
                s.push(cells[r][c].map(|(ch, _)| ch as char).unwrap_or(' '));
            }
            out[r] = s;
        }
        out
    }

    fn assert_fits(ops: &[TextOp], label: &str) {
        assert!(ops.iter().all(|o| matches!(o, TextOp::Put { col, row, .. } if (*col as usize) < 40 && (*row as usize) < 25)), "{label}: a cell is outside 40×25");
        let grid = rows(ops);
        for (r, line) in grid.iter().enumerate() {
            // Nothing is written in column 0 (the original Ztats left margin is 1).
            if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
                panic!("{label}: row {r} starts in column 0: {line:?}");
            }
            // Mid-word wrap: a letter at the start of this row continuing a
            // letter that filled the previous row to column 39.
            if r > 0 {
                let prev = &grid[r - 1];
                let first = line.chars().position(|c| !c.is_whitespace());
                if prev.ends_with(|c: char| c.is_ascii_alphanumeric()) && first == Some(0) && line.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
                    panic!(
                        "{label}: mid-word wrap between rows {} and {r}:
  {:?}
  {line:?}",
                        r - 1,
                        prev
                    );
                }
            }
        }
    }

    #[test]
    fn format_location_uses_plain_words() {
        assert_eq!(format_location(MapId::parse("MAPX35").unwrap(), 25, 5, Some(0), false, "2112 A.D.", "Earth"), "Greenland Dungeon\n2112 A.D. L0 at 25,5");
        assert_eq!(format_location(MapId::parse("MAPX22").unwrap(), 12, 8, None, false, "1990 A.D.", "Earth"), "Towne Linda\n1990 A.D. at 12,8");
        assert_eq!(format_location(MapId::parse("MAPG11").unwrap(), 3, 4, None, false, "", "Mercury"), "Village\nMercury at 3,4");
        assert_eq!(format_location(MapId::parse("MAPX40").unwrap(), 1, 2, None, false, "Legends!", "Earth"), "Wilderness\nLegends! at 1,2");
        assert_eq!(format_location(MapId::parse("MAPX00").unwrap(), 0, 0, None, true, "", "Earth"), "In space\norbiting Earth");
        assert_eq!(place_name(MapId::parse("MAPX32").unwrap()), Some("New San Antonio"));
        assert_eq!(place_name(MapId::parse("MAPX03").unwrap()), Some("Shadow Guard"));
        assert_eq!(place_name(MapId::parse("MAPG41").unwrap()), Some("Village of the Preppies"));
        assert_eq!(place_name(MapId::parse("MAPG93").unwrap()), Some("Castle Barataria"));
        assert_eq!(place_name(MapId::parse("MAPX00").unwrap()), None);
        // Each displayed line fits 40 columns, including the longest names.
        for (id, era, planet, level) in [
            ("MAPX35", "2112 A.D.", "Earth", Some(15u8)),
            ("MAPX05", "9,000,000 B.C.", "Earth", Some(15)),
            ("MAPG41", "", "Jupiter", None),
            ("MAPX23", "1990 A.D.", "Earth", None),
            ("MAPX33", "9,000,000 B.C.", "Earth", None),
        ] {
            let s = format_location(MapId::parse(id).unwrap(), 15, 15, level, false, era, planet);
            for line in s.lines() {
                assert!(line.len() <= 39, "{id}: {line} ({})", line.len());
            }
        }
    }

    #[test]
    fn character_off_is_exactly_the_original_ztats() {
        let p = maxed();
        let names = test_names();
        let orig = crate::text::ztats(&p, &names);
        let pages = ztats_pages(false, &p, &names, &place());
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0], orig);
    }

    #[test]
    fn combined_sheet_fits_and_covers_original_content_plus_f6_fields() {
        let p = maxed();
        let names = test_names();
        let pl = place();
        let pages = ztats_pages(true, &p, &names, &pl);
        assert!(pages.len() >= 2, "a full inventory should page");
        let mut all = String::new();
        for (i, ops) in pages.iter().enumerate() {
            assert_fits(ops, &format!("page {i}"));
            for line in rows(ops) {
                all.push_str(line.trim_end());
                all.push('\n');
            }
        }
        // Title and identity.
        assert!(all.contains("Ztats - character"));
        assert!(all.contains("MaximilianXXXXX"));
        assert!(all.contains("A Level 99 Female Hobbit Fighter"));
        // Added F6 fields, in words and not as raw indices.
        assert!(all.contains("Hits 9999") && all.contains("Food 9999") && all.contains("Gold 9999"));
        assert!(all.contains("Experience 9999") && all.contains("Craft Rocket"));
        assert!(all.contains("Dungeon") && all.contains("9,000,000 B.C. L15 at 15,15"));
        assert!(all.contains("WEAPON-") && all.contains("Quick Sword"));
        assert!(all.contains("ARMOUR-") && all.contains("Power"));
        assert!(all.contains("SPELL-") && all.contains("Magic Missile"));
        assert!(all.contains("Torches-99") && all.contains("Keys-99") && all.contains("Tools-99"));
        // Original lists, every kind of entry present.
        for want in ["Weapons:", "Armour:", "Spells:", "Items:", "Daggers-", "Great Swords-", "Reflect-", "PassWalls-", "Strange Coins-", "Tri-lithiums-", "Boots-", "* ready"] {
            assert!(
                all.contains(want),
                "missing {want}
{all}"
            );
        }
        // Attributes use the original names (including the abbreviated Intell.).
        for want in ["Strength-99", "Agility-99", "Stamina-99", "Charisma-99", "Wisdom-99", "Intell.-99"] {
            assert!(all.contains(want), "missing {want}");
        }
        // Paging footer on the first page, close prompt on the last.
        assert!(rows(&pages[0]).iter().any(|l| l.contains("Page 1 of")));
        assert!(rows(pages.last().unwrap()).iter().any(|l| l.contains("Any key: back")));
        // Advancing walks every page and then reports close.
        let mut v = ZtatsView::new(pages.clone()).unwrap();
        let n = pages.len();
        for _ in 0..n - 1 {
            assert!(!v.advance());
        }
        assert!(v.advance());
    }

    #[test]
    fn combined_sheet_shows_tali_the_wizard_without_wrapping() {
        // The overflow the old F6 sheet had: "Class: Wizar" / "d".
        let mut p = PlayerRecord::empty();
        p.set_name("Tali");
        p.set_sex(Sex::Female);
        p.set_race(Race::Elf);
        p.set_class(Class::Wizard);
        p.set_ready_weapon(5);
        p.set_ready_armor(1);
        let names = test_names();
        let pl = ZtatsPlace { location: format_location(MapId::parse("MAPX35").unwrap(), 25, 5, Some(0), false, "2112 A.D.", "Earth"), transport: "Foot".into() };
        let pages = enhanced_ztats(&p, &names, &pl);
        assert_eq!(pages.len(), 1);
        assert_fits(&pages[0], "tali");
        let text: String = rows(&pages[0]).iter().map(|l| l.trim_end().to_string() + "\n").collect();
        assert!(text.contains("Female Elf Wizard"));
        assert!(text.contains("Greenland Dungeon") && text.contains("2112 A.D. L0 at 25,5"));
        assert!(text.contains("WEAPON-") && text.contains("Sword"));
        assert!(text.contains("ARMOUR-") && text.contains("Cloth"));
        // The legacy sheet is what overflowed; the new one must not.
        let old = legacy_character_screen(&p, MapId::parse("MAPX35").unwrap(), "Foot");
        let old_rows = rows(&old);
        assert!(old_rows.iter().any(|l| l.starts_with('d')), "expected the known F6 overflow in the legacy sheet, got {old_rows:?}");
        assert!(old_rows.iter().any(|l| l.contains("Wizar")));
    }

    #[test]
    fn f6_and_z_share_the_combined_sheet_when_character_is_on() {
        // Host mapping: Character off → Z is original Ztats, F6 does nothing;
        // on → Z and F6 both open ztats_pages(true, ...).
        let p = PlayerRecord::empty();
        let names = test_names();
        let pl = place();
        let off = ztats_pages(false, &p, &names, &pl);
        let on = ztats_pages(true, &p, &names, &pl);
        assert_eq!(off, vec![crate::text::ztats(&p, &names)]);
        assert_ne!(on, off);
        assert!(rows(&on[0]).iter().any(|l| l.contains("Ztats - character")));
        assert!(!rows(&off[0]).iter().any(|l| l.contains("Ztats - character")));
    }

    #[test]
    fn write_ztats_evidence_when_asked() {
        let Ok(dir) = std::env::var("U2_ZTATS_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let names = if let Ok(game) = std::env::var("U2_GAME_DIR") {
            let exe = std::fs::read(std::path::Path::new(&game).join("ULTIMAII.EXE")).ok();
            exe.map(|b| crate::text::name_strings(&b)).unwrap_or_else(test_names)
        } else {
            test_names()
        };
        // The character from the overflow report: Tali, Female Elf Wizard, in a dungeon.
        let mut tali = PlayerRecord::empty();
        tali.set_name("Tali");
        tali.set_sex(Sex::Female);
        tali.set_race(Race::Elf);
        tali.set_class(Class::Wizard);
        tali.set_pos(25, 5);
        tali.set_hits(400);
        tali.set_food(400);
        tali.set_gold(400);
        tali.set_experience(0);
        tali.set_ready_weapon(5);
        tali.set_ready_armor(1);
        tali.set_ready_spell(1);
        tali.set_torches(5);
        let tali_place = ZtatsPlace { location: format_location(MapId::parse("MAPX35").unwrap(), 25, 5, Some(0), false, "2112 A.D.", "Earth"), transport: "Foot".into() };
        let official = std::path::Path::new("/workspace/u2-reference/playthrough/runs/run1/checkpoints/11-str-99/PLAYER");
        let (p, pl, tag) = if let Ok(raw) = std::fs::read(official) {
            if let Ok(p) = PlayerRecord::parse(&raw) {
                let map = p.map_id().unwrap_or_else(|| MapId::parse("MAPX30").unwrap());
                let era = match map.tens() {
                    0 => "9,000,000 B.C.",
                    1 => "1423 B.C.",
                    2 => "1990 A.D.",
                    3 => "2112 A.D.",
                    4 => "Legends!",
                    _ => "",
                };
                let planet = if map.group == MapGroup::X { "Earth" } else { "Mercury" };
                let level = if map.kind() == Some(MapKind::Dungeon) || map.kind() == Some(MapKind::Tower) { Some(0) } else { None };
                (p.clone(), ZtatsPlace { location: format_location(map, p.x(), p.y(), level, false, era, planet), transport: "Foot".into() }, "official")
            } else {
                (tali.clone(), tali_place.clone(), "tali")
            }
        } else {
            (tali.clone(), tali_place.clone(), "tali")
        };
        let colours = [11u8, 13, 15, 13, 12, 12, 9, 15];
        let old_f6 = legacy_character_screen(&tali, MapId::parse("MAPX35").unwrap(), "Foot");
        let old_z = crate::text::ztats(&p, &names);
        let new_pages = enhanced_ztats(&p, &names, &pl);
        let max_pages = enhanced_ztats(&maxed(), &names, &place());
        // Also the overflow case for the new sheet.
        let tali_new = enhanced_ztats(&tali, &names, &tali_place);
        write_modes(&dir, "old-f6", &old_f6, &colours);
        write_modes(&dir, "old-ztats", &old_z, &colours);
        for (i, ops) in new_pages.iter().enumerate() {
            write_modes(&dir, &format!("new-ztats-{tag}-p{}", i + 1), ops, &colours);
        }
        for (i, ops) in tali_new.iter().enumerate() {
            write_modes(&dir, &format!("new-ztats-tali-p{}", i + 1), ops, &colours);
        }
        for (i, ops) in max_pages.iter().enumerate() {
            write_modes(&dir, &format!("new-ztats-full-p{}", i + 1), ops, &colours);
        }
        for (stem, id, x, y, level, era, planet) in [
            ("loc-san-antonio", "MAPX32", 22, 63, None, "2112 A.D.", "Earth"),
            ("loc-towne-linda", "MAPX22", 12, 8, None, "1990 A.D.", "Earth"),
            ("loc-shadow-guard", "MAPX03", 32, 32, None, "9,000,000 B.C.", "Earth"),
            ("loc-preppies", "MAPG41", 8, 8, None, "", "Jupiter"),
            ("loc-greenland", "MAPX35", 25, 5, Some(0u8), "2112 A.D.", "Earth"),
        ] {
            let pl = ZtatsPlace { location: format_location(MapId::parse(id).unwrap(), x, y, level, false, era, planet), transport: "Foot".into() };
            write_modes(&dir, stem, &enhanced_ztats(&tali, &names, &pl)[0], &colours);
        }
        std::fs::write(dir.join("index.txt"), format!("tag={tag} official_pages={} tali_pages={} full_pages={}\n", new_pages.len(), tali_new.len(), max_pages.len())).unwrap();
    }

    fn write_modes(dir: &std::path::Path, stem: &str, ops: &[TextOp], colours: &[u8; 8]) {
        use crate::readable::{apply_full, palette_for_text};
        let black = vec![0u8; 320 * 200 * 3];
        for (mode, pal) in [("ega", palette_for_text(false)), ("cga", palette_for_text(true)), ("enhanced", palette_for_text(false))] {
            let (w, h, rgb) = apply_full(&black, 320, 200, ops, colours, &pal);
            let f = std::fs::File::create(dir.join(format!("{stem}-{mode}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
}
