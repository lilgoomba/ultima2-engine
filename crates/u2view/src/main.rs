//! u2view: scrollable map viewer for the u2 engine.
//!
//! Usage:
//!   u2view --game-dir <path> [--map MAPX20] [--mode ega|cga]
//!   u2view --demo [--seed N]
//! Common options: --scale N, --cols N, --rows N, --start X,Y,
//!   --screenshot <file.png>, --full-map <file.png>, --list-maps, --level N

use sdl2::event::Event;
use sdl2::keyboard::{Keycode, Mod};
use sdl2::pixels::PixelFormatEnum;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use u2_assets::demo;
use u2_assets::gamedir::{GameDir, VideoMode};
use u2_assets::map::{AnyMap, DungeonMap, MapId, WorldMap, DUNGEON_SIDE};
use u2_assets::palette::{cga_as_16, Rgb, CGA_PALETTE_1_LOW, EGA_PALETTE};
use u2_assets::render::{render_dungeon_atlas, render_dungeon_level, render_world};
use u2_assets::tiles::{TileSet, EGA_TILES};

struct Args {
    game_dir: Option<PathBuf>,
    demo: bool,
    mode: Option<VideoMode>,
    seed: u32,
    scale: u32,
    cols: usize,
    rows: usize,
    start: Option<(isize, isize)>,
    screenshot: Option<PathBuf>,
    full_map: Option<PathBuf>,
    map: Option<String>,
    list_maps: bool,
    level: Option<usize>,
}

const USAGE: &str = "\
u2view - Ultima II map viewer (independent engine)

USAGE:
    u2view --game-dir <path> [options]
    u2view --demo [options]

OPTIONS:
    --game-dir <path>     Folder of your legally owned Ultima II (DOS) install
    --demo                Use procedurally generated placeholder assets
    --map <name>          Map to open (default: MAPX00, or the first found)
    --mode <ega|cga>      Tile set to use (default: best available)
    --seed <n>            Demo map seed (default 1)
    --scale <n>           Pixel scale factor (default 3)
    --cols <n>            Visible columns (default 20)
    --rows <n>            Visible rows (default 10)
    --start <x,y>         Initial top-left cell
    --screenshot <file>   Render one frame to a PNG and exit
    --full-map <file>     Render the whole map to a PNG and exit (no SDL window)
    --list-maps           Print the maps in --game-dir and exit
    --level <n>           Dungeon/tower level to show (0-15); default is an atlas of all 16
    -h, --help            Show this help

KEYS: arrows scroll (Shift = 8 cells), Home recentres, [ ] prev/next map,
      - + dungeon level, A atlas of all dungeon levels, Esc quits.";

fn parse_args() -> Result<Args, String> {
    let mut a = Args { game_dir: None, demo: false, mode: None, seed: 1, scale: 3, cols: 20, rows: 10, start: None, screenshot: None, full_map: None, map: None, list_maps: false, level: None };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--game-dir" => a.game_dir = Some(val("--game-dir")?.into()),
            "--demo" => a.demo = true,
            "--mode" => {
                let v = val("--mode")?;
                a.mode = Some(VideoMode::parse(&v).ok_or(format!("unknown mode {v}"))?)
            }
            "--seed" => a.seed = val("--seed")?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--scale" => a.scale = val("--scale")?.parse().map_err(|e| format!("--scale: {e}"))?,
            "--cols" => a.cols = val("--cols")?.parse().map_err(|e| format!("--cols: {e}"))?,
            "--rows" => a.rows = val("--rows")?.parse().map_err(|e| format!("--rows: {e}"))?,
            "--start" => {
                let v = val("--start")?;
                let (x, y) = v.split_once(',').ok_or("--start expects X,Y")?;
                a.start = Some((x.trim().parse().map_err(|_| "bad X")?, y.trim().parse().map_err(|_| "bad Y")?));
            }
            "--screenshot" => a.screenshot = Some(val("--screenshot")?.into()),
            "--full-map" => a.full_map = Some(val("--full-map")?.into()),
            "--map" => a.map = Some(val("--map")?),
            "--list-maps" => a.list_maps = true,
            "--level" => {
                let n: usize = val("--level")?.parse().map_err(|e| format!("--level: {e}"))?;
                if n > 15 {
                    return Err("--level must be 0..=15".into());
                }
                a.level = Some(n);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}\n\n{USAGE}")),
        }
    }
    if a.list_maps {
        if a.game_dir.is_none() {
            return Err(format!("--list-maps needs --game-dir\n\n{USAGE}"));
        }
        return Ok(a);
    }
    if a.demo == a.game_dir.is_some() {
        return Err(format!("specify exactly one of --game-dir or --demo\n\n{USAGE}"));
    }
    if a.scale == 0 || a.cols == 0 || a.rows == 0 {
        return Err("--scale/--cols/--rows must be positive".into());
    }
    Ok(a)
}

enum View {
    World { map: WorldMap, tiles: TileSet, palette: [Rgb; 16] },
    Dungeon { map: DungeonMap, level: Option<usize>, tw: usize, th: usize },
}

impl View {
    fn label(&self) -> String {
        match self {
            View::World { map, .. } => map.id.map(|i| i.to_string()).unwrap_or_else(|| "map".into()),
            View::Dungeon { map, level, .. } => {
                let name = map.id.map(|i| i.to_string()).unwrap_or_else(|| "dungeon".into());
                match level {
                    Some(n) => format!("{name} level {n}"),
                    None => format!("{name} (all levels)"),
                }
            }
        }
    }

    fn dims(&self) -> (usize, usize) {
        match self {
            View::World { map, .. } => (map.width, map.height),
            View::Dungeon { map: _, level: Some(_), .. } => (DUNGEON_SIDE, DUNGEON_SIDE),
            View::Dungeon { level: None, .. } => (64, 64),
        }
    }

    fn tile_size(&self) -> (usize, usize) {
        match self {
            View::World { tiles, .. } => (tiles.width, tiles.height),
            View::Dungeon { tw, th, .. } => (*tw, *th),
        }
    }

    fn render_window(&self, left: isize, top: isize, cols: usize, rows: usize) -> Vec<u8> {
        match self {
            View::World { map, tiles, palette } => render_world(map, tiles, palette, left, top, cols, rows),
            View::Dungeon { map, level, tw, th } => {
                let full = match level {
                    Some(n) => render_dungeon_level(map, *n, *tw, *th),
                    None => render_dungeon_atlas(map, *tw, *th),
                };
                let (mw, mh) = self.dims();
                crop_rgb(&full, mw * tw, mh * th, left, top, cols, rows, *tw, *th)
            }
        }
    }

    fn render_full(&self) -> (usize, usize, Vec<u8>) {
        let (mw, mh) = self.dims();
        let (tw, th) = self.tile_size();
        let fb = self.render_window(0, 0, mw, mh);
        (mw * tw, mh * th, fb)
    }
}

fn crop_rgb(src: &[u8], sw: usize, sh: usize, left: isize, top: isize, cols: usize, rows: usize, tw: usize, th: usize) -> Vec<u8> {
    let dw = cols * tw;
    let dh = rows * th;
    let pitch = dw * 3;
    let mut out = vec![0u8; pitch * dh];
    let src_pitch = sw * 3;
    for y in 0..dh {
        let sy = top * th as isize + y as isize;
        if sy < 0 || sy as usize >= sh {
            continue;
        }
        for x in 0..dw {
            let sx = left * tw as isize + x as isize;
            if sx < 0 || sx as usize >= sw {
                continue;
            }
            let si = (sy as usize) * src_pitch + (sx as usize) * 3;
            let di = y * pitch + x * 3;
            out[di..di + 3].copy_from_slice(&src[si..si + 3]);
        }
    }
    out
}

struct WorldSet {
    maps: Vec<AnyMap>,
    tiles: TileSet,
    palette: [Rgb; 16],
    label: String,
}

fn load(a: &Args) -> Result<WorldSet, String> {
    if a.demo {
        let tiles = TileSet::decode_spec(&demo::demo_egatiles(), &EGA_TILES).map_err(|e| e.to_string())?;
        let map = WorldMap::parse(&demo::demo_map(a.seed)).map_err(|e| e.to_string())?;
        return Ok(WorldSet { maps: vec![AnyMap::World(map)], tiles, palette: EGA_PALETTE, label: "DEMO (placeholder assets)".into() });
    }
    let dir = a.game_dir.as_ref().expect("checked");
    let g = GameDir::new(dir).map_err(|e| e.to_string())?;
    let mode = a.mode.or_else(|| g.detect_video_mode()).ok_or("no EGATILES / CGATILES found in game directory")?;
    let tiles = g.load_tiles(mode).map_err(|e| e.to_string())?;
    let ids = g.list_maps();
    if ids.is_empty() {
        return Err("no MAPXnn / MAPGnn files found".into());
    }
    let mut maps = Vec::new();
    for id in &ids {
        match g.load_map(*id) {
            Ok(m) => maps.push(m),
            Err(e) => eprintln!("warning: skipping {id}: {e}"),
        }
    }
    if maps.is_empty() {
        return Err("no maps could be loaded".into());
    }
    let palette = if mode == VideoMode::Cga { cga_as_16(&CGA_PALETTE_1_LOW) } else { EGA_PALETTE };
    Ok(WorldSet { maps, tiles, palette, label: format!("{mode:?}") })
}

fn pick_index(set: &WorldSet, want: Option<&str>) -> usize {
    if let Some(name) = want {
        if let Some(id) = MapId::parse(name) {
            if let Some(i) = set.maps.iter().position(|m| m.id() == Some(id)) {
                return i;
            }
        }
        eprintln!("warning: map {name} not found, using the first");
    }
    set.maps.iter().position(|m| m.id().map(|i| i.to_string()) == Some("MAPX00".into())).unwrap_or(0)
}

fn view_of(set: &WorldSet, idx: usize, level: Option<usize>) -> View {
    match &set.maps[idx] {
        AnyMap::World(m) => View::World { map: m.clone(), tiles: set.tiles.clone(), palette: set.palette },
        AnyMap::Dungeon(m) => View::Dungeon { map: m.clone(), level, tw: set.tiles.width, th: set.tiles.height },
    }
}

fn write_png(path: &PathBuf, w: u32, h: u32, rgb: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgb).map_err(|e| e.to_string())
}

fn print_maps(dir: &PathBuf) -> Result<(), String> {
    let g = GameDir::new(dir).map_err(|e| e.to_string())?;
    let maps = g.list_maps();
    if maps.is_empty() {
        return Err("no maps found".into());
    }
    for id in maps {
        let kind = id.kind().map(|k| format!("{k:?}")).unwrap_or_else(|| "?".into());
        let tlk = if g.find(&id.tlk_name()).is_some() { " tlk" } else { "" };
        let mon = if g.find(&id.mon_name()).is_some() { " mon" } else { "" };
        println!("{id}  {kind}{tlk}{mon}");
    }
    Ok(())
}

fn run(a: Args) -> Result<(), String> {
    if a.list_maps {
        return print_maps(a.game_dir.as_ref().expect("checked"));
    }
    let set = load(&a)?;
    let mut idx = pick_index(&set, a.map.as_deref());
    let mut level = a.level;
    let mut view = view_of(&set, idx, level);

    if let Some(path) = &a.full_map {
        let (w, h, fb) = view.render_full();
        write_png(path, w as u32, h as u32, &fb)?;
        println!("saved full map ({}x{} cells) to {}", view.dims().0, view.dims().1, path.display());
        return Ok(());
    }

    let (tw, th) = view.tile_size();
    let (fb_w, fb_h) = ((a.cols * tw) as u32, (a.rows * th) as u32);
    let clamp_to = |view: &View, x: isize, y: isize| {
        let (mw, mh) = view.dims();
        let max_x = mw as isize - a.cols as isize;
        let max_y = mh as isize - a.rows as isize;
        (x.clamp(0, max_x.max(0)), y.clamp(0, max_y.max(0)))
    };
    let centre_of = |view: &View| {
        let (mw, mh) = view.dims();
        clamp_to(view, mw as isize / 2 - a.cols as isize / 2, mh as isize / 2 - a.rows as isize / 2)
    };
    let mut centre = centre_of(&view);
    let (mut vx, mut vy) = a.start.map(|(x, y)| clamp_to(&view, x, y)).unwrap_or(centre);

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video.window("u2view", fb_w * a.scale, fb_h * a.scale).position_centered().build().map_err(|e| e.to_string())?;
    let mut canvas = match window.into_canvas().accelerated().present_vsync().build() {
        Ok(c) => c,
        Err(_) => video.window("u2view", fb_w * a.scale, fb_h * a.scale).build().map_err(|e| e.to_string())?.into_canvas().software().build().map_err(|e| e.to_string())?,
    };
    let tc = canvas.texture_creator();
    let mut tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, fb_w, fb_h).map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;

    loop {
        let fb = view.render_window(vx, vy, a.cols, a.rows);
        tex.update(None, &fb, fb_w as usize * 3).map_err(|e| e.to_string())?;
        canvas.clear();
        canvas.copy(&tex, None, None)?;
        if let Some(path) = &a.screenshot {
            let (w, h) = canvas.output_size()?;
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGB24).unwrap_or_else(|_| Vec::new());
            if pixels.len() == (w * h * 3) as usize {
                write_png(path, w, h, &pixels)?;
            } else {
                eprintln!("read_pixels unavailable, saving unscaled framebuffer");
                write_png(path, fb_w, fb_h, &fb)?;
            }
            println!("saved screenshot to {}", path.display());
            return Ok(());
        }
        canvas.present();
        canvas.window_mut().set_title(&format!("u2view [{} / {}] - view ({vx},{vy}) - arrows scroll, [ ] maps, Esc quits", view.label(), set.label)).map_err(|e| e.to_string())?;

        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Ok(()),
                Event::KeyDown { keycode: Some(k), keymod, .. } => {
                    let step = if keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) { 8 } else { 1 };
                    let mut swapped = false;
                    match k {
                        Keycode::Left => (vx, vy) = clamp_to(&view, vx - step, vy),
                        Keycode::Right => (vx, vy) = clamp_to(&view, vx + step, vy),
                        Keycode::Up => (vx, vy) = clamp_to(&view, vx, vy - step),
                        Keycode::Down => (vx, vy) = clamp_to(&view, vx, vy + step),
                        Keycode::Home => (vx, vy) = centre,
                        Keycode::LeftBracket | Keycode::PageUp => {
                            idx = (idx + set.maps.len() - 1) % set.maps.len();
                            level = a.level;
                            view = view_of(&set, idx, level);
                            swapped = true;
                        }
                        Keycode::RightBracket | Keycode::PageDown => {
                            idx = (idx + 1) % set.maps.len();
                            level = a.level;
                            view = view_of(&set, idx, level);
                            swapped = true;
                        }
                        Keycode::Minus | Keycode::KpMinus => {
                            let next = match level {
                                None => Some(0),
                                Some(0) => Some(0),
                                Some(n) => Some(n - 1),
                            };
                            if matches!(&set.maps[idx], AnyMap::Dungeon(_)) {
                                level = next;
                                view = view_of(&set, idx, level);
                                swapped = true;
                            }
                        }
                        Keycode::Equals | Keycode::KpPlus => {
                            let next = match level {
                                None => Some(0),
                                Some(n) => Some((n + 1).min(15)),
                            };
                            if matches!(&set.maps[idx], AnyMap::Dungeon(_)) {
                                level = next;
                                view = view_of(&set, idx, level);
                                swapped = true;
                            }
                        }
                        Keycode::A => {
                            if matches!(&set.maps[idx], AnyMap::Dungeon(_)) {
                                level = None;
                                view = view_of(&set, idx, level);
                                swapped = true;
                            }
                        }
                        _ => {}
                    }
                    if swapped {
                        centre = centre_of(&view);
                        (vx, vy) = centre;
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
