//! Optional enhanced tiles (`Tiles: Enhanced` on the F1 Video page): a
//! CC-BY-SA pack of 32×32 PNG pictures replaces the original 16×16 tiles
//! at 2×. The game itself still draws the original 320×200 screen;
//! [`compose`] scales that up and paints pack art over every listed tile.
//! Anything the pack lacks (letters, empty cells, text) stays the original
//! picture, scaled nearest-neighbour. `--screenshot` never uses the pack.
//!
//! A pack is a directory with `manifest.toml`:
//!
//! ```toml
//! name = "u2-enhanced 16-bit"
//! tile_size = 32
//! license = "CC-BY-SA-4.0"
//!
//! [tile.0]
//! frames = ["world/water0.png", "world/water1.png"]
//! scroll = true
//!
//! [tile.2]
//! variants = ["world/grass0.png", "world/grass1.png"]
//!
//! [tile.17]
//! file = "world/veh_horse.png"
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// An RGBA picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Rgba {
    pub fn decode_png(data: &[u8]) -> Result<Rgba, String> {
        let dec = png::Decoder::new(std::io::Cursor::new(data));
        let mut reader = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(info.buffer_size());
        let (w, h) = (info.width as usize, info.height as usize);
        let px = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::Rgb => {
                let mut out = vec![0; w * h * 4];
                for i in 0..w * h {
                    out[i * 4..i * 4 + 3].copy_from_slice(&buf[i * 3..i * 3 + 3]);
                    out[i * 4 + 3] = 255;
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = vec![0; w * h * 4];
                for i in 0..w * h {
                    let v = buf[i];
                    out[i * 4..i * 4 + 3].copy_from_slice(&[v, v, v]);
                    out[i * 4 + 3] = 255;
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = vec![0; w * h * 4];
                for i in 0..w * h {
                    let v = buf[i * 2];
                    out[i * 4..i * 4 + 3].copy_from_slice(&[v, v, v]);
                    out[i * 4 + 3] = buf[i * 2 + 1];
                }
                out
            }
            other => return Err(format!("unsupported PNG colour type {other:?}")),
        };
        Ok(Rgba { w, h, px })
    }

    pub fn load(path: &Path) -> Result<Rgba, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::decode_png(&data).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Which of `n` variants a map cell shows: a fixed hash of the cell.
pub fn variant_index(pos: (u16, u16), n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let mut h = u32::from(pos.0).wrapping_mul(0x9E37_79B1) ^ u32::from(pos.1).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h % n as u32) as usize
}

/// One pack entry for a tile id.
#[derive(Debug, Clone)]
pub struct Entry {
    pub frames: Vec<Rgba>,
    pub variants: Vec<Rgba>,
    pub scroll: bool,
}

impl Entry {
    /// The picture for this cell at this water/anim phase.
    pub fn pick(&self, pos: (u16, u16), phase: u8) -> &Rgba {
        if !self.variants.is_empty() {
            &self.variants[variant_index(pos, self.variants.len())]
        } else if self.frames.len() > 1 {
            &self.frames[(phase as usize) % self.frames.len()]
        } else {
            &self.frames[0]
        }
    }
}

/// A loaded enhanced-tile pack.
#[derive(Debug, Clone)]
pub struct Pack {
    pub name: String,
    pub license: String,
    pub tile_size: usize,
    pub entries: BTreeMap<u8, Entry>,
    pub warnings: Vec<String>,
    pub dir: PathBuf,
}

impl Pack {
    pub fn empty(tile_size: usize) -> Pack {
        Pack { name: "none".into(), license: String::new(), tile_size, entries: BTreeMap::new(), warnings: Vec::new(), dir: PathBuf::new() }
    }

    pub fn scale(&self) -> usize {
        (self.tile_size / 16).max(1)
    }

    /// Load `dir/manifest.toml` and its PNG files. Missing pictures are
    /// skipped (a warning is recorded); the rest of the pack still loads.
    pub fn load(dir: &Path) -> Result<Pack, String> {
        let text = std::fs::read_to_string(dir.join("manifest.toml")).map_err(|e| format!("{}: {e}", dir.display()))?;
        Self::parse(&text, dir)
    }

    fn parse(text: &str, dir: &Path) -> Result<Pack, String> {
        let mut pack = Pack::empty(32);
        pack.dir = dir.to_path_buf();
        let mut section: Option<String> = None;
        let mut file: Option<String> = None;
        let mut frames: Vec<String> = Vec::new();
        let mut variants: Vec<String> = Vec::new();
        let mut scroll = false;

        let flush = |pack: &mut Pack, section: &Option<String>, file: &Option<String>, frames: &[String], variants: &[String], scroll: bool| {
            let Some(sec) = section.as_ref() else { return };
            let Some(rest) = sec.strip_prefix("tile.") else { return };
            let id = if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) { u8::from_str_radix(h, 16).ok() } else { rest.parse().ok() };
            let Some(id) = id else {
                pack.warnings.push(format!("[{sec}] is not a tile id"));
                return;
            };
            let paths: Vec<String> = if !variants.is_empty() {
                variants.to_vec()
            } else if !frames.is_empty() {
                frames.to_vec()
            } else if let Some(f) = file {
                vec![f.clone()]
            } else {
                pack.warnings.push(format!("[{sec}] has no file"));
                return;
            };
            let mut pics = Vec::new();
            for p in &paths {
                match Rgba::load(&dir.join(p)) {
                    Ok(pic) => pics.push(pic),
                    Err(e) => pack.warnings.push(e),
                }
            }
            if pics.is_empty() {
                return;
            }
            let (frames_v, variants_v) = if !variants.is_empty() { (vec![pics[0].clone()], pics) } else { (pics, Vec::new()) };
            pack.entries.insert(id, Entry { frames: frames_v, variants: variants_v, scroll });
        };

        for (lineno, raw) in text.lines().enumerate() {
            let mut line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // Trailing comments after a section or a value (not inside quotes).
            if let Some(i) = line.find('#') {
                let before = &line[..i];
                if before.matches('"').count() % 2 == 0 {
                    line = before.trim();
                    if line.is_empty() {
                        continue;
                    }
                }
            }
            if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                flush(&mut pack, &section, &file, &frames, &variants, scroll);
                section = Some(s.trim().to_string());
                file = None;
                frames.clear();
                variants.clear();
                scroll = false;
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                pack.warnings.push(format!("line {}: not a key = value", lineno + 1));
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "name" => pack.name = unquote(v),
                "license" => pack.license = unquote(v),
                "tile_size" => {
                    if let Ok(n) = v.parse::<usize>() {
                        if n >= 16 && n % 16 == 0 && n <= 128 {
                            pack.tile_size = n;
                        } else {
                            return Err(format!("tile_size {n}: must be 16, 32, 48 ... 128"));
                        }
                    }
                }
                "file" => file = Some(unquote(v)),
                "scroll" => scroll = matches!(v, "true" | "yes" | "1"),
                "frames" => frames = parse_list(v),
                "variants" => variants = parse_list(v),
                "ega" | "cga" => {}
                _ => {}
            }
        }
        flush(&mut pack, &section, &file, &frames, &variants, scroll);
        Ok(pack)
    }

    pub fn get(&self, id: u8) -> Option<&Entry> {
        self.entries.get(&id)
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn parse_list(v: &str) -> Vec<String> {
    let v = v.trim();
    let inner = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(v);
    inner.split(',').map(unquote).filter(|s| !s.is_empty()).collect()
}

/// Nearest-neighbour enlarge of an RGB24 picture by `k`.
pub fn scale_nn(rgb: &[u8], w: usize, h: usize, k: usize) -> Vec<u8> {
    let k = k.max(1);
    let mut out = vec![0u8; w * k * h * k * 3];
    let dw = w * k;
    for y in 0..h {
        for x in 0..w {
            let s = (y * w + x) * 3;
            let px = [rgb[s], rgb[s + 1], rgb[s + 2]];
            for sy in 0..k {
                let row = ((y * k + sy) * dw + x * k) * 3;
                for sx in 0..k {
                    out[row + sx * 3..row + sx * 3 + 3].copy_from_slice(&px);
                }
            }
        }
    }
    out
}

/// Blit an RGBA picture onto an RGB24 buffer, skipping transparent pixels.
fn blit_rgba(out: &mut [u8], dw: usize, dh: usize, dx: isize, dy: isize, pic: &Rgba, scroll_y: usize) {
    if pic.w == 0 || pic.h == 0 {
        return;
    }
    for py in 0..pic.h {
        let sy = (py + scroll_y) % pic.h;
        let oy = dy + py as isize;
        if oy < 0 || oy as usize >= dh {
            continue;
        }
        for px in 0..pic.w {
            let ox = dx + px as isize;
            if ox < 0 || ox as usize >= dw {
                continue;
            }
            let i = (sy * pic.w + px) * 4;
            let a = pic.px[i + 3];
            if a == 0 {
                continue;
            }
            let o = ((oy as usize) * dw + ox as usize) * 3;
            if a == 255 {
                out[o..o + 3].copy_from_slice(&pic.px[i..i + 3]);
            } else {
                let a = u16::from(a);
                let ia = 255 - a;
                for c in 0..3 {
                    out[o + c] = ((u16::from(pic.px[i + c]) * a + u16::from(out[o + c]) * ia) / 255) as u8;
                }
            }
        }
    }
}

/// Arguments for painting pack tiles over a 2× play frame.
pub struct Compose<'a> {
    pub pack: &'a Pack,
    pub orig: &'a [u8],
    pub orig_w: usize,
    pub orig_h: usize,
    pub map: &'a crate::map::WorldMap,
    pub left: isize,
    pub top: isize,
    pub cols: usize,
    pub rows: usize,
    pub wrap: bool,
    pub fill: Option<u8>,
    pub water_scroll: u8,
    /// Map cell of the party, if it should be redrawn from the pack.
    pub actor: Option<(u8, u8, u8)>,
    /// Known terrain under a sprite (MON `terrain/4`, or an active time
    /// door's saved under-tile), as `(x, y, tile_id)`. Ships and sea
    /// monsters still force water even if a stale save stored grass.
    pub under: &'a [(u8, u8, u8)],
}

fn view_cell(left: isize, top: isize, x: u8, y: u8, cols: usize, rows: usize, wrap: bool, map_w: usize, map_h: usize) -> Option<(usize, usize)> {
    for cy in 0..rows {
        for cx in 0..cols {
            let mut mx = left + cx as isize;
            let mut my = top + cy as isize;
            if wrap && map_w > 0 && map_h > 0 {
                mx = mx.rem_euclid(map_w as isize);
                my = my.rem_euclid(map_h as isize);
            }
            if mx == x as isize && my == y as isize {
                return Some((cx, cy));
            }
        }
    }
    None
}

fn fill_or_none(fill: Option<u8>) -> u8 {
    fill.unwrap_or(255)
}

fn picture_has_transparency(pic: &Rgba) -> bool {
    pic.px.chunks(4).any(|c| c[3] < 255)
}

/// Frigate and sea monster always sit on water. A stale save may store
/// grass (or nothing) under a coastal craft; the sprite still belongs at sea.
const WATER_SPRITES: [u8; 2] = [11, 18];
const GROUND: [u8; 9] = [0, 1, 2, 3, 4, 28, 29, 30, 31];
/// Neighbour votes skip walls and counters so a town NPC on a floor next
/// to a wall is not painted over brickwork or limestone.
const OPEN_GROUND: [u8; 7] = [0, 1, 2, 3, 4, 28, 29];

fn known_under(under: &[(u8, u8, u8)], mx: isize, my: isize) -> Option<u8> {
    under.iter().find(|(x, y, _)| *x as isize == mx && *y as isize == my).map(|(_, _, t)| *t)
}

fn neighbour_vote(map: &crate::map::WorldMap, mx: isize, my: isize, wrap: bool, fill: Option<u8>, allowed: &[u8], default: u8) -> Option<u8> {
    let mut counts = [0u32; 65];
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let mut x = mx + dx;
            let mut y = my + dy;
            let t = if wrap && map.width > 0 && map.height > 0 {
                x = x.rem_euclid(map.width as isize);
                y = y.rem_euclid(map.height as isize);
                map.tile_at(x as usize, y as usize)
            } else if x < 0 || y < 0 || x as usize >= map.width || y as usize >= map.height {
                match fill {
                    Some(tile) => tile,
                    None => continue,
                }
            } else {
                map.tile_at(x as usize, y as usize)
            };
            if (t as usize) < counts.len() && allowed.contains(&t) {
                counts[t as usize] += 1;
            }
        }
    }
    let (mut best, mut n) = (default, 0u32);
    for (id, c) in counts.iter().enumerate() {
        if *c > n {
            best = id as u8;
            n = *c;
        }
    }
    (n > 0).then_some(best)
}

/// Terrain painted under a transparent pack sprite.
///
/// Order: ships and sea monsters always water (old and new saves); a known
/// MON or time-door under-tile when it is ground; otherwise the most common
/// open neighbouring ground tile, falling back to any ground and then grass.
fn map_tile(map: &crate::map::WorldMap, mx: isize, my: isize, wrap: bool, fill: Option<u8>) -> Option<u8> {
    if wrap && map.width > 0 && map.height > 0 {
        let x = mx.rem_euclid(map.width as isize) as usize;
        let y = my.rem_euclid(map.height as isize) as usize;
        return Some(map.tile_at(x, y));
    }
    if mx < 0 || my < 0 || mx as usize >= map.width || my as usize >= map.height {
        return fill;
    }
    Some(map.tile_at(mx as usize, my as usize))
}

fn backdrop_id(map: &crate::map::WorldMap, mx: isize, my: isize, wrap: bool, fill: Option<u8>, sprite: u8, under: &[(u8, u8, u8)]) -> u8 {
    // A ship (or sea monster) forces water, including when the party is
    // standing on that tile and the sprite being drawn is the player.
    if WATER_SPRITES.contains(&sprite) || map_tile(map, mx, my, wrap, fill).is_some_and(|t| WATER_SPRITES.contains(&t)) {
        return 0;
    }
    if let Some(u) = known_under(under, mx, my) {
        if GROUND.contains(&u) {
            return u;
        }
    }
    let default = fill.unwrap_or(2);
    if let Some(id) = neighbour_vote(map, mx, my, wrap, fill, &OPEN_GROUND, default) {
        return id;
    }
    neighbour_vote(map, mx, my, wrap, fill, &GROUND, default).unwrap_or(default)
}

/// Scale the original 320×200 (or current) frame to the pack's tile size
/// and paint every listed map tile (and the party sprite) over it.
pub fn compose(c: Compose<'_>) -> Vec<u8> {
    let k = c.pack.scale();
    let mut out = scale_nn(c.orig, c.orig_w, c.orig_h, k);
    let (dw, dh) = (c.orig_w * k, c.orig_h * k);
    let tw = c.pack.tile_size;
    let phase = c.water_scroll / 4;
    for cy in 0..c.rows {
        for cx in 0..c.cols {
            let mut mx = c.left + cx as isize;
            let mut my = c.top + cy as isize;
            let t = if c.wrap {
                if c.map.width == 0 || c.map.height == 0 {
                    continue;
                }
                mx = mx.rem_euclid(c.map.width as isize);
                my = my.rem_euclid(c.map.height as isize);
                c.map.tile_at(mx as usize, my as usize)
            } else if mx < 0 || my < 0 || mx as usize >= c.map.width || my as usize >= c.map.height {
                match c.fill {
                    Some(tile) => tile,
                    None => continue,
                }
            } else {
                c.map.tile_at(mx as usize, my as usize)
            };
            let Some(e) = c.pack.get(t) else { continue };
            let pos = (mx.max(0) as u16, my.max(0) as u16);
            let pic = e.pick(pos, phase);
            let dx = (cx * tw) as isize;
            let dy = (cy * tw) as isize;
            if picture_has_transparency(pic) {
                let under = backdrop_id(c.map, mx, my, c.wrap, c.fill, t, c.under);
                if let Some(ue) = c.pack.get(under) {
                    let upic = ue.pick(pos, phase);
                    let uscroll = if under == 0 && ue.scroll && ue.frames.len() <= 1 { (c.water_scroll as usize) * k } else { 0 };
                    blit_rgba(&mut out, dw, dh, dx, dy, upic, uscroll);
                }
            }
            let scroll = if t == 0 && e.scroll && e.frames.len() <= 1 { (c.water_scroll as usize) * k } else { 0 };
            blit_rgba(&mut out, dw, dh, dx, dy, pic, scroll);
        }
    }
    if let Some((x, y, tile)) = c.actor {
        if let Some(e) = c.pack.get(tile) {
            let pic = e.pick((x as u16, y as u16), phase);
            if let Some((vx, vy)) = view_cell(c.left, c.top, x, y, c.cols, c.rows, c.wrap, c.map.width, c.map.height) {
                let dx = (vx * tw) as isize;
                let dy = (vy * tw) as isize;
                // The first pass already painted the cell. Paint a backdrop
                // only when the party sprite itself is transparent and the
                // map cell is not already ground (a boarded ship leaves water).
                let cell = if (x as usize) < c.map.width && (y as usize) < c.map.height { c.map.tile_at(x as usize, y as usize) } else { fill_or_none(c.fill) };
                if picture_has_transparency(pic) && !GROUND.contains(&cell) {
                    let under = backdrop_id(c.map, x as isize, y as isize, c.wrap, c.fill, tile, c.under);
                    if let Some(ue) = c.pack.get(under) {
                        let upic = ue.pick((x as u16, y as u16), phase);
                        let uscroll = if under == 0 && ue.scroll && ue.frames.len() <= 1 { (c.water_scroll as usize) * k } else { 0 };
                        blit_rgba(&mut out, dw, dh, dx, dy, upic, uscroll);
                    }
                }
                blit_rgba(&mut out, dw, dh, dx, dy, pic, 0);
            }
        }
    }
    out
}

/// Where to look for the bundled pack (current dir, AppImage share, source tree).
pub fn find_pack_dir(explicit: Option<&Path>, exe_dir: Option<&Path>, appdir: Option<&Path>) -> Option<PathBuf> {
    let mut c = Vec::new();
    if let Some(d) = explicit {
        c.push(d.to_path_buf());
    }
    c.push(PathBuf::from("assets/enhanced"));
    if let Some(dir) = exe_dir {
        c.push(dir.join("../share/ultima2-engine/enhanced"));
    }
    if let Some(d) = appdir {
        c.push(d.join("usr/share/ultima2-engine/enhanced"));
    }
    c.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced"));
    c.into_iter().find(|d| d.join("manifest.toml").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_index_is_stable_and_varies() {
        assert_eq!(variant_index((5, 7), 4), variant_index((5, 7), 4));
        assert!((0..8u16).map(|x| variant_index((x, 3), 4)).collect::<std::collections::HashSet<_>>().len() > 1);
    }

    #[test]
    fn scale_nn_doubles() {
        let src = [10u8, 20, 30, 40, 50, 60];
        let out = scale_nn(&src, 2, 1, 2);
        assert_eq!(out.len(), 2 * 2 * 1 * 2 * 3);
        assert_eq!(&out[0..3], &[10, 20, 30]);
        assert_eq!(&out[3..6], &[10, 20, 30]);
        assert_eq!(&out[6..9], &[40, 50, 60]);
    }

    #[test]
    fn bundled_pack_loads_and_covers_the_feature_tiles() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced");
        if !dir.join("manifest.toml").is_file() {
            return;
        }
        let p = Pack::load(&dir).expect("pack loads");
        assert_eq!(p.tile_size, 32);
        assert!(p.get(0).is_some() && p.get(0).unwrap().scroll);
        assert!(p.get(0).unwrap().frames.len() == 4);
        assert!(p.get(2).unwrap().variants.len() == 4);
        for id in [1u8, 3, 5, 7, 11, 16, 19, 20, 23, 24, 28, 48, 60, 63] {
            assert!(p.get(id).is_some(), "tile {id} missing");
        }
        // Letters stay original: no pack entry.
        assert!(p.get(32).is_none() && p.get(40).is_none() && p.get(29).is_none());
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    #[test]
    fn compose_paints_a_pack_tile_over_the_2x_frame() {
        let mut pic = vec![0u8; 32 * 32 * 4];
        for i in 0..32 * 32 {
            pic[i * 4..i * 4 + 4].copy_from_slice(&[0, 200, 0, 255]);
        }
        let entry = Entry { frames: vec![Rgba { w: 32, h: 32, px: pic }], variants: vec![], scroll: false };
        let mut pack = Pack::empty(32);
        pack.entries.insert(2, entry);
        let mut map_bytes = vec![0u8; 4096];
        map_bytes[0] = 8; // tile id 2
        let map = crate::map::WorldMap::parse(&map_bytes).unwrap();
        let orig = vec![9u8; 16 * 16 * 3]; // one cell, all grey
        let out =
            compose(Compose { pack: &pack, orig: &orig, orig_w: 16, orig_h: 16, map: &map, left: 0, top: 0, cols: 1, rows: 1, wrap: false, fill: None, water_scroll: 0, actor: None, under: &[] });
        assert_eq!(out.len(), 32 * 32 * 3);
        assert_eq!(&out[0..3], &[0, 200, 0]);
    }

    fn solid(rgb: [u8; 3], a: u8) -> Rgba {
        let mut px = vec![0u8; 32 * 32 * 4];
        for i in 0..32 * 32 {
            px[i * 4..i * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
        }
        Rgba { w: 32, h: 32, px }
    }

    fn sprite_with_clear_corner(rgb: [u8; 3]) -> Rgba {
        let mut pic = solid(rgb, 255);
        // Transparent top-left 4x4, used as the probe.
        for y in 0..4 {
            for x in 0..4 {
                let i = (y * 32 + x) * 4;
                pic.px[i + 3] = 0;
            }
        }
        pic
    }

    fn entry(pic: Rgba) -> Entry {
        Entry { frames: vec![pic], variants: vec![], scroll: false }
    }

    fn water_frames() -> Entry {
        // Distinct colours per phase so water_scroll/4 selects visibly.
        let frames = [[0, 0, 255], [0, 0, 220], [0, 0, 180], [0, 0, 140]].into_iter().map(|c| solid(c, 255)).collect();
        Entry { frames, variants: vec![], scroll: false }
    }

    fn test_pack() -> Pack {
        let mut pack = Pack::empty(32);
        pack.entries.insert(0, water_frames());
        pack.entries.insert(2, entry(solid([0, 200, 0], 255)));
        pack.entries.insert(3, entry(solid([0, 80, 0], 255)));
        pack.entries.insert(29, entry(solid([180, 140, 80], 255)));
        pack.entries.insert(30, entry(solid([160, 160, 160], 255)));
        pack.entries.insert(11, entry(sprite_with_clear_corner([0, 40, 80])));
        pack.entries.insert(18, entry(sprite_with_clear_corner([200, 160, 80])));
        pack.entries.insert(12, entry(sprite_with_clear_corner([200, 0, 0])));
        pack.entries.insert(26, entry(sprite_with_clear_corner([80, 40, 20])));
        pack.entries.insert(48, entry(sprite_with_clear_corner([180, 0, 180]))); // time door
        pack.entries.insert(62, entry(sprite_with_clear_corner([220, 220, 40]))); // wizard
        pack
    }

    fn map_with(cells: &[(usize, usize, u8)]) -> crate::map::WorldMap {
        let mut bytes = vec![2 * 4u8; 4096]; // grass
        for &(x, y, id) in cells {
            bytes[y * 64 + x] = id * 4;
        }
        crate::map::WorldMap::parse(&bytes).unwrap()
    }

    fn corner(out: &[u8]) -> [u8; 3] {
        out[0..3].try_into().unwrap()
    }

    fn compose_at(pack: &Pack, map: &crate::map::WorldMap, under: &[(u8, u8, u8)], scroll: u8) -> Vec<u8> {
        let orig = vec![9u8; 16 * 16 * 3];
        compose(Compose { pack, orig: &orig, orig_w: 16, orig_h: 16, map, left: 1, top: 1, cols: 1, rows: 1, wrap: false, fill: None, water_scroll: scroll, actor: None, under })
    }

    #[test]
    fn coastal_ship_uses_water_not_neighbour_grass() {
        let pack = test_pack();
        // Ship at (1,1): five grass neighbours, three water — the old vote picked grass.
        let map = map_with(&[(1, 1, 18), (2, 1, 0), (2, 2, 0), (1, 2, 0)]);
        let out = compose_at(&pack, &map, &[], 0);
        assert_eq!(corner(&out), [0, 0, 255], "transparent ship corner must be water, not grass");
    }

    #[test]
    fn water_backdrop_uses_the_scroll_phase() {
        let pack = test_pack();
        let map = map_with(&[(1, 1, 18)]);
        // water_scroll 8 -> phase 2 -> [0,0,180]
        let out = compose_at(&pack, &map, &[], 8);
        assert_eq!(corner(&out), [0, 0, 180]);
    }

    #[test]
    fn ship_ignores_stale_grass_under_from_an_old_save() {
        let pack = test_pack();
        let map = map_with(&[(1, 1, 18)]);
        let out = compose_at(&pack, &map, &[(1, 1, 2)], 0);
        assert_eq!(corner(&out), [0, 0, 255], "a frigate must sit on water even if MON stored grass");
    }

    #[test]
    fn player_on_an_unboarded_coastal_ship_still_gets_water() {
        let pack = test_pack();
        // Frigate at (1,1) with five grass neighbours — the bug painted grass
        // under the wizard because backdrop_id looked at the player, not the ship.
        let map = map_with(&[(1, 1, 11), (2, 1, 2), (2, 2, 2), (1, 2, 2), (0, 1, 2), (0, 2, 2)]);
        let orig = vec![9u8; 16 * 16 * 3];
        let out = compose(Compose {
            pack: &pack,
            orig: &orig,
            orig_w: 16,
            orig_h: 16,
            map: &map,
            left: 1,
            top: 1,
            cols: 1,
            rows: 1,
            wrap: false,
            fill: None,
            water_scroll: 0,
            actor: Some((1, 1, 62)),
            under: &[],
        });
        assert_eq!(corner(&out), [0, 0, 255], "standing on a ship must not show neighbour grass");
    }

    #[test]
    fn time_door_keeps_its_saved_under_tile() {
        let pack = test_pack();
        // Time-door tile 48 at (1,1) with a recorded grass under, water neighbours.
        let map = map_with(&[(1, 1, 48), (2, 1, 0), (1, 2, 0), (2, 2, 0)]);
        let out = compose_at(&pack, &map, &[(1, 1, 2)], 0);
        assert_eq!(corner(&out), [0, 200, 0], "a time door on grass should sit on grass, not neighbour water");
    }

    #[test]
    fn land_monster_uses_the_known_under_tile() {
        let pack = test_pack();
        // Orc at (1,1) with forest under, grass neighbours.
        let map = map_with(&[(1, 1, 12)]);
        let out = compose_at(&pack, &map, &[(1, 1, 3)], 0);
        assert_eq!(corner(&out), [0, 80, 0], "orc should sit on recorded forest, not neighbour grass");
    }

    #[test]
    fn town_npc_backdrop_prefers_floor_over_walls() {
        let pack = test_pack();
        // Shopkeep at (1,1), mostly walls, one floor (29) neighbour.
        let mut bytes = vec![30 * 4u8; 4096];
        bytes[1 * 64 + 1] = 26 * 4;
        bytes[1 * 64 + 2] = 29 * 4;
        let map = crate::map::WorldMap::parse(&bytes).unwrap();
        let out = compose_at(&pack, &map, &[], 0);
        assert_eq!(corner(&out), [180, 140, 80], "NPC next to a wall should sit on the floor, not the wall");
    }

    #[test]
    fn write_bugfix_ui_ship_previews() {
        let Ok(dir) = std::env::var("U2_BUGFIX_UI_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut pack = test_pack();
        // Castle stand-in (tile 16) for the "castle to the right" scene.
        pack.entries.insert(16, entry(solid([180, 40, 40], 255)));
        // For the preview, use a ship hull in the lower half and a wizard
        // figure in the centre so the backdrop (grass vs water) is obvious.
        fn figure(rgb: [u8; 3], y0: usize, y1: usize, x0: usize, x1: usize) -> Rgba {
            let mut pic = solid(rgb, 0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * 32 + x) * 4;
                    pic.px[i + 3] = 255;
                }
            }
            pic
        }
        pack.entries.insert(11, entry(figure([0, 40, 80], 18, 30, 4, 28)));
        pack.entries.insert(62, entry(figure([220, 220, 40], 6, 26, 10, 22)));
        // Coastal peninsula: ship at (3,2) with grass to the south and a
        // castle to the east, water on the other sides, a time door on the
        // grass immediately below the ship.
        let mut bytes = vec![0u8; 4096]; // water
        for &(x, y, id) in &[(3, 2, 11u8), (2, 3, 2), (3, 3, 48), (4, 3, 2), (2, 4, 2), (3, 4, 2), (4, 4, 2), (5, 3, 16), (5, 4, 16)] {
            bytes[y * 64 + x] = id * 4;
        }
        let map = crate::map::WorldMap::parse(&bytes).unwrap();
        let orig = vec![9u8; 80 * 80 * 3];
        let after = compose(Compose {
            pack: &pack,
            orig: &orig,
            orig_w: 80,
            orig_h: 80,
            map: &map,
            left: 1,
            top: 1,
            cols: 5,
            rows: 5,
            wrap: false,
            fill: Some(0),
            water_scroll: 0,
            actor: Some((3, 2, 62)),
            under: &[(3, 3, 2)],
        });
        // The bug: the actor pass voted grass from neighbours and painted it
        // over the water+ship cell before drawing the wizard.
        let mut before = compose(Compose {
            pack: &pack,
            orig: &orig,
            orig_w: 80,
            orig_h: 80,
            map: &map,
            left: 1,
            top: 1,
            cols: 5,
            rows: 5,
            wrap: false,
            fill: Some(0),
            water_scroll: 0,
            actor: None,
            under: &[(3, 3, 2)],
        });
        let grass = pack.get(2).unwrap().frames[0].clone();
        let wizard = pack.get(62).unwrap().frames[0].clone();
        // Actor cell is view (3-1, 2-1) = (2,1) of a 5x5, 32px tiles.
        let dx = 2 * 32;
        let dy = 1 * 32;
        blit_rgba(&mut before, 5 * 32, 5 * 32, dx as isize, dy as isize, &grass, 0);
        blit_rgba(&mut before, 5 * 32, 5 * 32, dx as isize, dy as isize, &wizard, 0);
        fn write(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
            let f = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(rgb).unwrap();
        }
        write(&dir.join("03-ship-before.png"), 160, 160, &before);
        write(&dir.join("03-ship-after.png"), 160, 160, &after);
        // Time door alone keeps the saved grass under, not neighbour water.
        let orig1 = vec![9u8; 16 * 16 * 3];
        let door = compose(Compose {
            pack: &pack,
            orig: &orig1,
            orig_w: 16,
            orig_h: 16,
            map: &map,
            left: 3,
            top: 3,
            cols: 1,
            rows: 1,
            wrap: false,
            fill: Some(0),
            water_scroll: 0,
            actor: None,
            under: &[(3, 3, 2)],
        });
        write(&dir.join("03-timedoor-on-grass.png"), 32, 32, &door);
    }
}
