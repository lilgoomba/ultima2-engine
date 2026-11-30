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
    /// First-person dungeon and tower art (`[dungeon.wall]`, `[tower.wall]`,
    /// `[dmon.3]` ...), keyed by section name; pictures of any size.
    pub dungeon: BTreeMap<String, Rgba>,
    pub warnings: Vec<String>,
    pub dir: PathBuf,
}

impl Pack {
    pub fn empty(tile_size: usize) -> Pack {
        Pack { name: "none".into(), license: String::new(), tile_size, entries: BTreeMap::new(), dungeon: BTreeMap::new(), warnings: Vec::new(), dir: PathBuf::new() }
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
            if sec.starts_with("dungeon.") || sec.starts_with("tower.") || sec.starts_with("dmon.") {
                let Some(f) = file.as_ref().or(frames.first()) else {
                    pack.warnings.push(format!("[{sec}] has no file"));
                    return;
                };
                match Rgba::load(&dir.join(f)) {
                    Ok(pic) => {
                        pack.dungeon.insert(sec.clone(), pic);
                    }
                    Err(e) => pack.warnings.push(e),
                }
                return;
            }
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

    /// Dungeon art for a view piece: `[tower.NAME]` in a tower when the pack
    /// has one, else `[dungeon.NAME]`; creatures are `[dmon.N]`.
    pub fn dungeon_art(&self, part: crate::dscene::Part, tower: bool) -> Option<&Rgba> {
        if let crate::dscene::Part::Monster(k) = part {
            return self.dungeon.get(&format!("dmon.{k}"));
        }
        let n = part.name();
        if tower {
            if let Some(p) = self.dungeon.get(&format!("tower.{n}")) {
                return Some(p);
            }
        }
        self.dungeon.get(&format!("dungeon.{n}"))
    }

    /// True when the pack can redraw the first-person view (it has walls).
    pub fn has_dungeon(&self) -> bool {
        self.dungeon.contains_key("dungeon.wall")
    }
}

/// Light at depth `p` (0 = the screen plane) below ground.
fn light(p: f32) -> f32 {
    0.95 * 0.78f32.powf(p.max(0.0))
}

/// The pixel of `img` at texture coordinates `u`, `v` (wrapping).
fn texel(img: &Rgba, u: f32, v: f32) -> [u8; 4] {
    let x = ((u.rem_euclid(1.0) * img.w as f32) as usize).min(img.w - 1);
    let y = ((v.rem_euclid(1.0) * img.h as f32) as usize).min(img.h - 1);
    let i = (y * img.w + x) * 4;
    [img.px[i], img.px[i + 1], img.px[i + 2], img.px[i + 3]]
}

/// Blend `c` (alpha in `c[3]`) darkened by `k` into pixel `(x, y)`.
fn blend(out: &mut [u8], ow: usize, x: usize, y: usize, c: [u8; 4], k: f32) {
    let a = f32::from(c[3]) / 255.0;
    if a <= 0.0 {
        return;
    }
    let d = (y * ow + x) * 3;
    for i in 0..3 {
        let v = f32::from(c[i]) * k;
        out[d + i] = (v * a + f32::from(out[d + i]) * (1.0 - a)).clamp(0.0, 255.0) as u8;
    }
}

/// Redraw the first-person dungeon or tower view (SPEC §25) in `out` (an
/// RGB24 frame `ow` wide at `s`× the 320×160 band, already holding the
/// original scaled up) from the recorded scene, with the pack's textures
/// and sprites over the original geometry, darkened with depth (the
/// ultima1-engine method). A piece the pack has no picture for keeps the
/// original's lit pixels. Nothing changes unless the scene was drawn and
/// the pack has dungeon walls.
pub fn dungeon_view(out: &mut [u8], ow: usize, s: usize, scene: &crate::dscene::Scene, pack: &Pack) {
    use crate::dscene::{Part, Piece, VIEW_H, VIEW_W, VIEW_X, VIEW_Y};
    if !scene.drawn || !pack.has_dungeon() || s == 0 {
        return;
    }
    let oh = out.len() / 3 / ow.max(1);
    let orig = out.to_vec();
    let sf = s as f32;
    let (cx0, cy0) = ((VIEW_X as usize) * s, (VIEW_Y as usize) * s);
    let (cx1, cy1) = (((VIEW_X + VIEW_W) as usize * s).min(ow), ((VIEW_Y + VIEW_H) as usize * s).min(oh));
    let tower = scene.tower;
    let art = |p: Part| pack.dungeon_art(p, tower);
    // Screen pixel centre -> view coordinates.
    let vx = |ox: usize| (ox as f32 + 0.5) / sf - VIEW_X as f32;
    let vy = |oy: usize| (oy as f32 + 0.5) / sf - VIEW_Y as f32;
    let (xs, rs, ts, bs) = (scene.x.map(|v| v as f32), scene.r.map(|v| v as f32 + 1.0), scene.yt.map(|v| v as f32), scene.yb.map(|v| v as f32 + 1.0));
    let mid = (ts[7] + bs[7]) / 2.0;
    // Floor and ceiling: one picture per cell, placed by the corridor tables
    // and fading toward the far end.
    let (fl, ce) = (art_named(pack, "floor", tower), art_named(pack, "ceiling", tower));
    for oy in cy0..cy1 {
        let fy = vy(oy);
        let floor = fy > mid;
        let img = if floor { fl } else { ce };
        let row = &mut out[(oy * ow + cx0) * 3..(oy * ow + cx1) * 3];
        row.fill(0);
        let Some(img) = img else { continue };
        let edge = |i: usize| if floor { bs[i] } else { ts[i] };
        let dist = |e: f32| (e - mid).abs();
        let dy = (fy - mid).abs();
        let mut p = 8.0;
        for i in 0..7 {
            let (a, b) = (dist(edge(i)), dist(edge(i + 1)));
            if dy >= b || (i == 0 && dy > a) {
                p = i as f32 + (a - dy) / (a - b).max(0.01);
                break;
            }
        }
        if p >= 8.0 {
            let b = dist(edge(7));
            p = 7.0 + (b - dy) / b.max(0.01) * 3.0;
        }
        let pi = (p.floor() as usize).min(6);
        let f = (p - pi as f32).clamp(0.0, 1.0);
        let l = xs[pi] + (xs[pi + 1] - xs[pi]) * f;
        let r = rs[pi] + (rs[pi + 1] - rs[pi]) * f;
        let k = light(p) * if p > 7.0 { (1.0 - (p - 7.0) / 3.0).max(0.0) } else { 1.0 };
        for ox in cx0..cx1 {
            let u = (vx(ox) - l) / (r - l).max(0.5);
            blend(out, ow, ox, oy, texel(img, u, if floor { -p } else { p }), k);
        }
    }
    let copy = |out: &mut [u8], x0: f32, y0: f32, x1: f32, y1: f32| {
        let to = |v: f32, o: i32| ((v + o as f32) * sf).max(0.0) as usize;
        let (a, b) = (to(x0, VIEW_X).max(cx0), to(x1, VIEW_X).min(cx1));
        let (c, d) = (to(y0, VIEW_Y).max(cy0), to(y1, VIEW_Y).min(cy1));
        for y in c..d {
            for x in a..b {
                let i = (y * ow + x) * 3;
                if orig[i..i + 3] != [0, 0, 0] {
                    out[i..i + 3].copy_from_slice(&orig[i..i + 3]);
                }
            }
        }
    };
    let span = |v0: f32, v1: f32, o: i32, lo: usize, hi: usize| ((((v0 + o as f32) * sf).max(0.0) as usize).max(lo), (((v1 + o as f32) * sf).max(0.0) as usize).min(hi));
    for piece in scene.ordered() {
        match piece {
            Piece::Face { part, x0, x1, top, bot, plane } => {
                let (fx0, fx1) = (*x0 as f32, *x1 as f32 + 1.0);
                let Some(img) = art(*part) else {
                    copy(out, fx0, top.0.min(top.1) as f32, fx1, bot.0.max(bot.1) as f32 + 1.0);
                    continue;
                };
                let h0 = (bot.0 - top.0 + 1).max(1) as f32;
                let h1 = (bot.1 - top.1 + 1).max(1) as f32;
                let (a, b) = span(fx0, fx1, VIEW_X, cx0, cx1);
                let rim = s.max(2) / 2;
                for ox in a..b {
                    let t = ((vx(ox) - fx0) / (fx1 - fx0)).clamp(0.0, 1.0);
                    // Perspective-correct across a slanted side wall.
                    let u = (t * h1 / ((1.0 - t) * h0 + t * h1)).clamp(0.0, 1.0);
                    let yt = top.0 as f32 + t * (top.1 - top.0) as f32;
                    let yb = bot.0 as f32 + t * (bot.1 - bot.0) as f32 + 1.0;
                    let k = light(plane.0 + u * (plane.1 - plane.0));
                    let edge_x = ox < a + rim || ox + rim >= b;
                    let (c, d) = span(yt, yb, VIEW_Y, cy0, cy1);
                    for oy in c..d {
                        let v = (vy(oy) - yt) / (yb - yt).max(0.5);
                        let edge = edge_x || oy < c + rim || oy + rim >= d;
                        blend(out, ow, ox, oy, texel(img, u, v), if edge { k * 0.55 } else { k });
                    }
                }
            }
            Piece::Quad { part, quad, plane } => {
                let [tl, tr, br, bl] = *quad;
                let Some(img) = art(*part) else {
                    copy(out, tl.0.min(bl.0) as f32 - 1.0, tl.1 as f32 - 1.0, tr.0.max(br.0) as f32 + 2.0, br.1 as f32 + 2.0);
                    continue;
                };
                let k = light(*plane * 0.7);
                let (ty, by) = (tl.1 as f32, br.1 as f32 + 1.0);
                let (c, d) = span(ty, by, VIEW_Y, cy0, cy1);
                for oy in c..d {
                    let v = ((vy(oy) - ty) / (by - ty).max(0.5)).clamp(0.0, 0.999);
                    let xl = tl.0 as f32 + v * (bl.0 - tl.0) as f32;
                    let xr = tr.0 as f32 + 1.0 + v * (br.0 - tr.0) as f32;
                    let (a, b) = span(xl, xr, VIEW_X, cx0, cx1);
                    for ox in a..b {
                        let u = ((vx(ox) - xl) / (xr - xl).max(0.5)).clamp(0.0, 0.999);
                        blend(out, ow, ox, oy, texel(img, u, v), k);
                    }
                }
            }
            Piece::Box { part, x0, y0, x1, y1, plane } => {
                let (bx0, by0, bx1, by1) = (*x0 as f32, *y0 as f32, *x1 as f32 + 1.0, *y1 as f32 + 1.0);
                let Some(img) = art(*part) else {
                    copy(out, bx0 - 1.0, by0 - 1.0, bx1 + 1.0, by1 + 1.0);
                    continue;
                };
                let (bw, bh) = (bx1 - bx0, by1 - by0);
                // Ladders keep their width to height; creatures stand on the
                // box's bottom, fitted inside it; chests fill the original's
                // low wide outline and may rise to twice its height, but not
                // so far as to cover a farther object's box (the wireframe
                // shows every chest in a row).
                let (w, h, l, t) = match part {
                    Part::Ladder => {
                        let w = (bh * img.w as f32 / img.h as f32).max(2.0);
                        (w, bh, (bx0 + bx1) / 2.0 - w / 2.0, by0)
                    }
                    Part::Chest => {
                        let z = (bw / img.w as f32).min(2.0 * bh / img.h as f32);
                        let (w, mut h) = (img.w as f32 * z, img.h as f32 * z);
                        let mut top = by1 - h;
                        // Farther pieces have a larger depth key; they sit
                        // higher in the view. Don't paint over their boxes.
                        for (key, other) in &scene.pieces {
                            if *key <= *plane {
                                continue;
                            }
                            let (ox0, _oy0, ox1, oy1) = match other {
                                Piece::Box { x0, y0, x1, y1, .. } => (*x0 as f32, *y0 as f32, *x1 as f32 + 1.0, *y1 as f32 + 1.0),
                                Piece::Quad { quad, .. } => {
                                    let xs = [quad[0].0, quad[1].0, quad[2].0, quad[3].0];
                                    let ys = [quad[0].1, quad[1].1, quad[2].1, quad[3].1];
                                    (*xs.iter().min().unwrap() as f32, *ys.iter().min().unwrap() as f32, *xs.iter().max().unwrap() as f32 + 1.0, *ys.iter().max().unwrap() as f32 + 1.0)
                                }
                                _ => continue,
                            };
                            if ox1 <= bx0 || ox0 >= bx1 {
                                continue;
                            }
                            if oy1 <= by1 {
                                top = top.max(oy1);
                            }
                        }
                        h = (by1 - top).max(bh);
                        (w, h, bx0 + (bw - w) / 2.0, by1 - h)
                    }
                    _ => {
                        let z = (bh / img.h as f32).min(bh * 1.3 / img.w as f32);
                        let (w, h) = (img.w as f32 * z, img.h as f32 * z);
                        (w, h, (bx0 + bx1) / 2.0 - w / 2.0, by1 - h)
                    }
                };
                let k = light(*plane * 0.7);
                let (a, b) = span(l, l + w, VIEW_X, cx0, cx1);
                let (c, d) = span(t, t + h, VIEW_Y, cy0, cy1);
                for oy in c..d {
                    let v = ((vy(oy) - t) / h).clamp(0.0, 0.999);
                    for ox in a..b {
                        let u = ((vx(ox) - l) / w).clamp(0.0, 0.999);
                        blend(out, ow, ox, oy, texel(img, u, v), k);
                    }
                }
            }
        }
    }
}

fn art_named<'a>(pack: &'a Pack, name: &str, tower: bool) -> Option<&'a Rgba> {
    if tower {
        if let Some(p) = pack.dungeon.get(&format!("tower.{name}")) {
            return Some(p);
        }
    }
    pack.dungeon.get(&format!("dungeon.{name}"))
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
fn blit_rgba(out: &mut [u8], dw: usize, dh: usize, dx: isize, dy: isize, pic: &Rgba, scroll_y: usize, flip: bool) {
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
            let src_x = if flip { pic.w - 1 - px } else { px };
            let ox = dx + px as isize;
            if ox < 0 || ox as usize >= dw {
                continue;
            }
            let i = (sy * pic.w + src_x) * 4;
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
#[derive(Clone, Copy)]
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
    /// Mirror the party vehicle left to right.
    pub actor_flip: bool,
    /// Parked craft on this map that face left, as `(x, y)`.
    pub parked_left: &'a [(u8, u8)],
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

fn picture_has_transparency(pic: &Rgba) -> bool {
    pic.px.chunks(4).any(|c| c[3] < 255)
}

/// Frigate and sea monster always sit on water. A stale save may store
/// grass (or nothing) under a coastal craft; the sprite still belongs at sea.
const WATER_SPRITES: [u8; 2] = [11, 18];
/// Swamp, grass, forest, mountain, road, and open floor. Water is not land:
/// a coastal horse or a land feature must not inherit the sea from its neighbours.
const OPEN_LAND: [u8; 6] = [1, 2, 3, 4, 28, 29];
/// Open land plus walls and counters (used only after OPEN_LAND finds nothing).
const LAND: [u8; 8] = [1, 2, 3, 4, 28, 29, 30, 31];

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
/// MON or time-door under-tile when it is land; otherwise the most common
/// open neighbouring land tile, falling back to any land and then grass.
/// Water is never chosen by the neighbour vote, so a horse X-ited on a
/// coastal grass strip stays on grass.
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
        if LAND.contains(&u) {
            return u;
        }
    }
    // Grass, not the off-map fill: a world view's fill is unused, and a
    // settlement fill must not put water or a wall under a land sprite.
    let default = 2;
    if let Some(id) = neighbour_vote(map, mx, my, wrap, fill, &OPEN_LAND, default) {
        return id;
    }
    neighbour_vote(map, mx, my, wrap, fill, &LAND, default).unwrap_or(default)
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
                    blit_rgba(&mut out, dw, dh, dx, dy, upic, uscroll, false);
                }
            }
            let scroll = if t == 0 && e.scroll && e.frames.len() <= 1 { (c.water_scroll as usize) * k } else { 0 };
            let flip = c.parked_left.iter().any(|&(x, y)| x as isize == mx && y as isize == my) && crate::facing::vehicle_flip(t, true, true);
            blit_rgba(&mut out, dw, dh, dx, dy, pic, scroll, flip);
        }
    }
    if let Some((x, y, tile)) = c.actor {
        if let Some(e) = c.pack.get(tile) {
            let pic = e.pick((x as u16, y as u16), phase);
            if let Some((vx, vy)) = view_cell(c.left, c.top, x, y, c.cols, c.rows, c.wrap, c.map.width, c.map.height) {
                let dx = (vx * tw) as isize;
                let dy = (vy * tw) as isize;
                // The first pass already painted this cell (and any backdrop
                // the map tile needs). Do not cover a town, castle, signpost,
                // or parked horse with a neighbour-voted fill — that painted
                // sea under a coastal party and hid the feature.
                blit_rgba(&mut out, dw, dh, dx, dy, pic, 0, c.actor_flip);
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
    use crate::dscene::Part;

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
    fn bundled_pack_has_dungeon_and_tower_art_for_every_creature() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced");
        if !dir.join("manifest.toml").is_file() {
            return;
        }
        let p = Pack::load(&dir).expect("pack loads");
        assert!(p.has_dungeon());
        for part in [Part::Wall, Part::Door, Part::Ladder, Part::HoleUp, Part::HoleDown, Part::Chest] {
            assert!(p.dungeon_art(part, false).is_some() && p.dungeon_art(part, true).is_some(), "{part:?}");
        }
        for m in 1..8u8 {
            assert!(p.dungeon_art(Part::Monster(m), false).is_some(), "creature {m}");
        }
        // Towers have their own walls, floor, ceiling and door; the rest falls back.
        for name in ["wall", "door", "floor", "ceiling"] {
            assert!(!std::ptr::eq(art_named(&p, name, true).unwrap(), art_named(&p, name, false).unwrap()), "{name}");
        }
        assert!(std::ptr::eq(p.dungeon_art(Part::Chest, true).unwrap(), p.dungeon_art(Part::Chest, false).unwrap()));
    }

    #[test]
    fn dungeon_sections_parse_and_tower_falls_back() {
        let dir = std::env::temp_dir().join(format!("u2-enh-dun-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = std::fs::File::create(dir.join("w.png")).unwrap();
        let mut e = png::Encoder::new(f, 2, 2);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&[200u8; 16]).unwrap();
        std::fs::write(dir.join("manifest.toml"), "tile_size = 32\n[dungeon.wall]\nfile = \"w.png\"\n[dmon.3]\nfile = \"w.png\"\n").unwrap();
        let p = Pack::load(&dir).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert!(p.has_dungeon() && p.warnings.is_empty(), "{:?}", p.warnings);
        assert!(p.dungeon_art(Part::Wall, true).is_some());
        assert!(p.dungeon_art(Part::Monster(3), false).is_some() && p.dungeon_art(Part::Monster(4), false).is_none());
        assert!(p.dungeon_art(Part::Door, false).is_none());
    }

    fn corridor_scene() -> crate::dscene::Scene {
        // The front-wall rows of the perspective table (SPEC §25); the rest zero.
        let mut exe = vec![0; crate::crawl::TABLE_CS as usize + 0x200 + crate::crawl::TABLE_LEN];
        let at = crate::crawl::TABLE_CS as usize + 0x200;
        let rows: [&[u8]; 4] =
            [&[0, 64, 96, 112, 120, 124, 126, 127, 127, 127], &[255, 191, 159, 143, 135, 131, 129, 128, 128, 128], &[0, 32, 48, 56, 60, 62, 63, 63], &[127, 95, 79, 71, 67, 65, 64, 64]];
        for (off, r) in [0usize, 10, 20, 28].into_iter().zip(rows) {
            exe[at + off..at + off + r.len()].copy_from_slice(r);
        }
        let t = crate::crawl::Tables::from_exe(&exe).unwrap();
        let mut c = crate::crawl::Crawl::enter(vec![0; 4096], vec![0; 256], 5);
        c.light = 0x96;
        let mut o = crate::crawl::TurnOut::default();
        c.render(&mut o, &t);
        o.scene
    }

    #[test]
    fn dungeon_view_leaves_the_frame_when_dark_or_without_walls() {
        let orig: Vec<u8> = (0..640 * 320 * 3).map(|i| (i % 251) as u8).collect();
        let scene = corridor_scene();
        assert!(scene.drawn && !scene.pieces.is_empty());
        // A pack without dungeon walls: the original stays.
        let mut out = orig.clone();
        dungeon_view(&mut out, 640, 2, &scene, &Pack::empty(32));
        assert_eq!(out, orig);
        // Torch out: nothing drawn, the original (black) view stays.
        let mut dark = scene.clone();
        dark.drawn = false;
        let mut pack = Pack::empty(32);
        pack.dungeon.insert("dungeon.wall".into(), solid([90, 90, 90], 255));
        let mut out = orig.clone();
        dungeon_view(&mut out, 640, 2, &dark, &pack);
        assert_eq!(out, orig);
        // With walls: the view changes, the text band below does not.
        let mut out = orig.clone();
        dungeon_view(&mut out, 640, 2, &scene, &pack);
        assert_ne!(out[..288 * 640 * 3], orig[..288 * 640 * 3]);
        assert_eq!(out[288 * 640 * 3..], orig[288 * 640 * 3..]);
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
        let out = compose(Compose {
            pack: &pack,
            orig: &orig,
            orig_w: 16,
            orig_h: 16,
            map: &map,
            left: 0,
            top: 0,
            cols: 1,
            rows: 1,
            wrap: false,
            fill: None,
            water_scroll: 0,
            actor: None,
            under: &[],
            actor_flip: false,
            parked_left: &[],
        });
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
        pack.entries.insert(5, entry(solid([200, 80, 40], 255))); // village
        pack.entries.insert(6, entry(solid([200, 40, 40], 255))); // town (opaque, like the pack)
        pack.entries.insert(7, entry(solid([120, 80, 40], 255))); // tower
        pack.entries.insert(8, entry(solid([100, 100, 140], 255))); // castle
        pack.entries.insert(9, entry(solid([80, 40, 20], 255))); // dungeon
        pack.entries.insert(10, entry(solid([180, 160, 60], 255))); // signpost
        pack.entries.insert(11, entry(sprite_with_clear_corner([0, 40, 80])));
        pack.entries.insert(17, entry(sprite_with_clear_corner([160, 80, 20]))); // horse
        pack.entries.insert(18, entry(sprite_with_clear_corner([200, 160, 80])));
        pack.entries.insert(19, entry(sprite_with_clear_corner([180, 180, 200]))); // plane
        pack.entries.insert(20, entry(sprite_with_clear_corner([200, 200, 220]))); // rocket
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
        compose(Compose {
            pack,
            orig: &orig,
            orig_w: 16,
            orig_h: 16,
            map,
            left: 1,
            top: 1,
            cols: 1,
            rows: 1,
            wrap: false,
            fill: None,
            water_scroll: scroll,
            actor: None,
            under,
            actor_flip: false,
            parked_left: &[],
        })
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
            actor_flip: false,
            parked_left: &[],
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

    fn coastal_vehicle_map(id: u8) -> crate::map::WorldMap {
        // Five water neighbours, three grass: the old vote picked water.
        map_with(&[(1, 1, id), (0, 0, 0), (1, 0, 0), (2, 0, 0), (0, 1, 0), (0, 2, 0)])
    }

    fn compose_actor_on(pack: &Pack, map: &crate::map::WorldMap, tile: u8) -> Vec<u8> {
        let orig = vec![9u8; 16 * 16 * 3];
        compose(Compose {
            pack,
            orig: &orig,
            orig_w: 16,
            orig_h: 16,
            map,
            left: 1,
            top: 1,
            cols: 1,
            rows: 1,
            wrap: false,
            fill: None,
            water_scroll: 0,
            actor: Some((1, 1, tile)),
            under: &[],
            actor_flip: false,
            parked_left: &[],
        })
    }

    #[test]
    fn coastal_horse_uses_land_not_neighbour_water() {
        let pack = test_pack();
        let out = compose_at(&pack, &coastal_vehicle_map(17), &[], 0);
        assert_eq!(corner(&out), [0, 200, 0], "a coastal horse must sit on grass, not water");
    }

    #[test]
    fn coastal_plane_and_rocket_use_land_not_neighbour_water() {
        let pack = test_pack();
        for id in [19u8, 20] {
            let out = compose_at(&pack, &coastal_vehicle_map(id), &[], 0);
            assert_eq!(corner(&out), [0, 200, 0], "tile {id} must sit on grass, not water");
        }
    }

    #[test]
    fn player_on_a_coastal_town_keeps_the_town() {
        let pack = test_pack();
        let mut bytes = vec![0u8; 4096];
        bytes[1 * 64 + 1] = 6 * 4;
        let map = crate::map::WorldMap::parse(&bytes).unwrap();
        let out = compose_actor_on(&pack, &map, 62);
        // The wizard's top-left is clear; overpainting the town with water
        // made this corner sea. The opaque town must remain.
        assert_eq!(corner(&out), [200, 40, 40], "standing on a town must not cover it with water");
    }

    #[test]
    fn player_on_feature_cells_keeps_the_feature() {
        let pack = test_pack();
        // Village, town, tower, castle, dungeon, signpost — the pack art is opaque.
        let want =
            [(5u8, [200, 80, 40], "village"), (6, [200, 40, 40], "town"), (7, [120, 80, 40], "tower"), (8, [100, 100, 140], "castle"), (9, [80, 40, 20], "dungeon"), (10, [180, 160, 60], "signpost")];
        for (id, rgb, name) in want {
            let mut bytes = vec![0u8; 4096];
            bytes[1 * 64 + 1] = id * 4;
            let map = crate::map::WorldMap::parse(&bytes).unwrap();
            let out = compose_actor_on(&pack, &map, 62);
            assert_eq!(corner(&out), rgb, "standing on a {name} must keep the {name}, not paint water");
        }
    }

    #[test]
    fn player_on_a_parked_coastal_horse_sees_grass_not_water() {
        let pack = test_pack();
        let out = compose_actor_on(&pack, &coastal_vehicle_map(17), 62);
        // First pass already put grass under the horse; the actor must not
        // replace that (or the horse) with a water fill.
        assert_eq!(corner(&out), [0, 200, 0], "standing on a parked coastal horse must show grass, not water");
    }

    #[test]
    fn compose_mirrors_a_flipped_actor() {
        let mut pack = Pack::empty(32);
        let mut px = vec![0u8; 32 * 32 * 4];
        // Opaque red on the left 16 columns, green on the right.
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) * 4;
                if x < 16 {
                    px[i..i + 4].copy_from_slice(&[200, 0, 0, 255]);
                } else {
                    px[i..i + 4].copy_from_slice(&[0, 200, 0, 255]);
                }
            }
        }
        pack.entries.insert(17, Entry { frames: vec![Rgba { w: 32, h: 32, px }], variants: vec![], scroll: false });
        let map = map_with(&[(1, 1, 2)]);
        let orig = vec![9u8; 16 * 16 * 3];
        let base = Compose {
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
            actor: Some((1, 1, 17)),
            under: &[],
            actor_flip: false,
            parked_left: &[],
        };
        let right = compose(Compose { actor_flip: false, ..base });
        let left = compose(Compose { actor_flip: true, ..base });
        assert_eq!(&right[0..3], &[200, 0, 0], "stock horse: left is red");
        assert_eq!(&right[16 * 3..16 * 3 + 3], &[0, 200, 0], "stock horse: mid-right is green");
        assert_eq!(&left[0..3], &[0, 200, 0], "mirrored: left is green");
        assert_eq!(&left[16 * 3..16 * 3 + 3], &[200, 0, 0], "mirrored: mid-right is red");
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
            actor_flip: false,
            parked_left: &[],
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
            actor_flip: false,
            parked_left: &[],
        });
        let grass = pack.get(2).unwrap().frames[0].clone();
        let wizard = pack.get(62).unwrap().frames[0].clone();
        // Actor cell is view (3-1, 2-1) = (2,1) of a 5x5, 32px tiles.
        let dx = 2 * 32;
        let dy = 1 * 32;
        blit_rgba(&mut before, 5 * 32, 5 * 32, dx as isize, dy as isize, &grass, 0, false);
        blit_rgba(&mut before, 5 * 32, 5 * 32, dx as isize, dy as isize, &wizard, 0, false);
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
            actor_flip: false,
            parked_left: &[],
        });
        write(&dir.join("03-timedoor-on-grass.png"), 32, 32, &door);
    }
}
