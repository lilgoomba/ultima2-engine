//! u2: engine front-end for Ultima II. With your own game files and a
//! saved character this binary plays outdoor and town maps, shops, boarding,
//! combat and dungeon crawling. `--preview` is the scrollable map viewer.

use sdl2::event::Event;
use sdl2::keyboard::{Keycode, Mod};
use sdl2::pixels::PixelFormatEnum;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use u2_assets::gamedir::{self, GameDir, VideoMode};
use u2_assets::map::{AnyMap, MapId, MapKind};
use u2_assets::monsters::MapMonsters;
use u2_assets::overworld::{PlayState, TurnResult};
use u2_assets::palette::{cga_as_16, CGA_PALETTE_1_LOW, EGA_PALETTE};
use u2_assets::render::{overlay_tile, render_dungeon_atlas, render_dungeon_level, render_world};
use u2_assets::save::PlayerRecord;
use u2_assets::shops::ShopKind;

struct Args {
    game_dir: Option<PathBuf>,
    mode: Option<VideoMode>,
    scale: u32,
    cols: usize,
    rows: usize,
    start: Option<(isize, isize)>,
    screenshot: Option<PathBuf>,
    map: Option<String>,
    preview: bool,
}

const USAGE: &str = "\
u2 - Ultima II engine (independent re-implementation)

USAGE:
    u2 [--game-dir <path>] [options]

The game files are located automatically (see PLAYING.md) unless --game-dir
is given. With a saved character this build walks outdoor and town maps,
enters villages/towns/castles, talks (T), shops, boards transports (B/X),
fights (A or walk into a creature), and crawls dungeons/towers (K/D, G).
Q writes PLAYER.U2 (outdoors only). Resume uses the saved world and craft.
Combat, talk, shops and dungeon rules still include unverified stand-ins;
see SPEC. Time doors, space, creation and the endgame are not implemented.
--preview opens the scrollable map viewer. For a demo without game files:
    cargo run -p u2view -- --demo

OPTIONS:
    --game-dir <path>     Folder of your legally owned Ultima II (DOS) install
    --map <name>          Explicit map override (play defaults to PLAYER location)
    --preview             Force the map viewer instead of outdoor play
    --mode <ega|cga>      Tile set to use (default: best available)
    --scale <n>           Pixel scale factor (default 3)
    --cols <n>            Visible columns (default 20)
    --rows <n>            Visible rows (default 10)
    --start <x,y>         Initial top-left cell
    --screenshot <file>   Render one frame to a PNG and exit
    -h, --help            Show this help

KEYS (play): arrows or N/S/W and keypad move (E is Enter, not East).
    Space waits (0.10 food), P passes (no food overhead), E enter/leave,
    B board, X X-it, T transact, A attack,
    K climb, D descend, G get, Q save (outdoors), Esc quits.
    KEYS (preview): arrows scroll, [ ] prev/next map, Home recentres, Esc quits.";

fn parse_args() -> Result<Args, String> {
    let mut a = Args { game_dir: None, mode: None, scale: 3, cols: 20, rows: 10, start: None, screenshot: None, map: None, preview: false };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--game-dir" => a.game_dir = Some(val("--game-dir")?.into()),
            "--mode" => {
                let v = val("--mode")?;
                a.mode = Some(VideoMode::parse(&v).ok_or(format!("unknown mode {v}"))?)
            }
            "--scale" => a.scale = val("--scale")?.parse().map_err(|e| format!("--scale: {e}"))?,
            "--cols" => a.cols = val("--cols")?.parse().map_err(|e| format!("--cols: {e}"))?,
            "--rows" => a.rows = val("--rows")?.parse().map_err(|e| format!("--rows: {e}"))?,
            "--start" => {
                let v = val("--start")?;
                let (x, y) = v.split_once(',').ok_or("--start expects X,Y")?;
                a.start = Some((x.trim().parse().map_err(|_| "bad X")?, y.trim().parse().map_err(|_| "bad Y")?));
            }
            "--screenshot" => a.screenshot = Some(val("--screenshot")?.into()),
            "--map" => a.map = Some(val("--map")?),
            "--preview" => a.preview = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}\n\n{USAGE}")),
        }
    }
    if a.scale == 0 || a.cols == 0 || a.rows == 0 {
        return Err("--scale/--cols/--rows must be positive".into());
    }
    Ok(a)
}

fn exe_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("APPIMAGE") {
        if let Some(d) = Path::new(&p).parent() {
            return Some(d.to_path_buf());
        }
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

fn write_png(path: &PathBuf, w: u32, h: u32, rgb: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgb).map_err(|e| e.to_string())
}

fn run(a: Args) -> Result<(), String> {
    let candidates = gamedir::game_dir_candidates(a.game_dir.clone(), exe_dir());
    let root = gamedir::locate(&candidates)?;
    let g = GameDir::new(&root).map_err(|e| e.to_string())?;
    if !a.preview && g.find_play("PLAYER").is_some() {
        let player = g.load_player().map_err(|e| e.to_string())?;
        if !player.name().is_empty() {
            player.validate_for_play().map_err(|e| e.to_string())?;
            if player.hits() > 0 {
                return run_outdoor(&g, &a, player);
            }
        }
    }
    let mode = a.mode.or_else(|| g.detect_video_mode()).ok_or("no EGATILES / CGATILES found")?;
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
    let mut idx = 0;
    if let Some(name) = &a.map {
        if let Some(id) = MapId::parse(name) {
            if let Some(i) = maps.iter().position(|m| m.id() == Some(id)) {
                idx = i;
            } else {
                eprintln!("warning: map {name} not found, using the first");
            }
        }
    } else if let Some(i) = maps.iter().position(|m| m.id().map(|x| x.to_string()) == Some("MAPX00".into())) {
        idx = i;
    }

    let (tw, th) = (tiles.width, tiles.height);
    let (fb_w, fb_h) = ((a.cols * tw) as u32, (a.rows * th) as u32);
    let dims = |m: &AnyMap| match m {
        AnyMap::World(w) => (w.width, w.height),
        AnyMap::Dungeon(_) => (64, 64),
    };
    let clamp = |m: &AnyMap, x: isize, y: isize| {
        let (mw, mh) = dims(m);
        (x.clamp(0, (mw as isize - a.cols as isize).max(0)), y.clamp(0, (mh as isize - a.rows as isize).max(0)))
    };
    let centre = |m: &AnyMap| {
        let (mw, mh) = dims(m);
        clamp(m, mw as isize / 2 - a.cols as isize / 2, mh as isize / 2 - a.rows as isize / 2)
    };
    let render = |m: &AnyMap, left: isize, top: isize| match m {
        AnyMap::World(w) => render_world(w, &tiles, &palette, left, top, a.cols, a.rows),
        AnyMap::Dungeon(d) => {
            let full = render_dungeon_atlas(d, tw, th);
            // Crop a window out of the 64x64-cell atlas.
            let sw = 64 * tw;
            let sh = 64 * th;
            let dw = a.cols * tw;
            let dh = a.rows * th;
            let mut out = vec![0u8; dw * dh * 3];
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
                    let si = (sy as usize) * sw * 3 + (sx as usize) * 3;
                    let di = y * dw * 3 + x * 3;
                    out[di..di + 3].copy_from_slice(&full[si..si + 3]);
                }
            }
            out
        }
    };

    let mut map = &maps[idx];
    let (mut vx, mut vy) = a.start.map(|(x, y)| clamp(map, x, y)).unwrap_or_else(|| centre(map));

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let title = "ultima2-engine (preview — gameplay not yet implemented)";
    let window = video.window(title, fb_w * a.scale, fb_h * a.scale).position_centered().build().map_err(|e| e.to_string())?;
    let mut canvas = match window.into_canvas().accelerated().present_vsync().build() {
        Ok(c) => c,
        Err(_) => video.window(title, fb_w * a.scale, fb_h * a.scale).build().map_err(|e| e.to_string())?.into_canvas().software().build().map_err(|e| e.to_string())?,
    };
    let tc = canvas.texture_creator();
    let mut tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, fb_w, fb_h).map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;

    loop {
        map = &maps[idx];
        let fb = render(map, vx, vy);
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
        let name = map.id().map(|i| i.to_string()).unwrap_or_else(|| "map".into());
        canvas.window_mut().set_title(&format!("{title} [{name}] ({vx},{vy})")).map_err(|e| e.to_string())?;

        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Ok(()),
                Event::KeyDown { keycode: Some(k), keymod, .. } => {
                    let step = if keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) { 8 } else { 1 };
                    match k {
                        Keycode::Left => (vx, vy) = clamp(map, vx - step, vy),
                        Keycode::Right => (vx, vy) = clamp(map, vx + step, vy),
                        Keycode::Up => (vx, vy) = clamp(map, vx, vy - step),
                        Keycode::Down => (vx, vy) = clamp(map, vx, vy + step),
                        Keycode::Home => (vx, vy) = centre(map),
                        Keycode::LeftBracket | Keycode::PageUp => {
                            idx = (idx + maps.len() - 1) % maps.len();
                            map = &maps[idx];
                            (vx, vy) = centre(map);
                        }
                        Keycode::RightBracket | Keycode::PageDown => {
                            idx = (idx + 1) % maps.len();
                            map = &maps[idx];
                            (vx, vy) = centre(map);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn pick_planet(g: &GameDir, wanted: Option<&str>, player: &PlayerRecord) -> Result<MapId, String> {
    player.validate_for_play().map_err(|e| e.to_string())?;
    let id = if let Some(name) = wanted { MapId::parse(name).ok_or_else(|| format!("not a map name: {name}"))? } else { player.map_id().ok_or("PLAYER map is invalid")? };
    // Q only saves wilderness in the reference. Do not pretend an interior
    // record contains enough transient state to resume there.
    if id.kind() != Some(MapKind::Planet) {
        return Err(format!("{id}: resuming an interior save is unsupported; original Q saves outdoors only"));
    }
    if g.find_play(&id.file_name()).is_none() {
        return Err(format!("saved map {id} is missing; refusing to substitute another world"));
    }
    Ok(id)
}

fn load_place(g: &GameDir, st: &mut PlayState, dest: MapId) {
    match dest.kind() {
        Some(MapKind::Dungeon) | Some(MapKind::Tower) => match g.load_play_map(dest) {
            Ok(AnyMap::Dungeon(d)) => st.arrive_dungeon(dest, d),
            Ok(_) => st.message = format!("{dest} is not a dungeon map"),
            Err(e) => st.message = format!("{dest}: {e}"),
        },
        _ => match g.load_play_map(dest) {
            Ok(AnyMap::World(w)) => {
                let mon = g.load_play_monsters(dest).unwrap_or_else(|_| MapMonsters::empty());
                let talk = g.load_play_talk(dest).ok();
                st.arrive(dest, w, mon, talk);
            }
            Ok(_) => st.message = format!("{dest} is not a town map"),
            Err(e) => st.message = format!("{dest}: {e}"),
        },
    }
}

fn save_game(g: &GameDir, st: &mut PlayState) {
    if !st.outdoors() {
        st.message = "Only outdoors!".into();
        return;
    }
    let maps = vec![(st.map_id, &st.map)];
    let mons = vec![(st.map_id, &st.monsters)];
    let mut player = st.player.clone();
    if let Err(e) = player.set_map_id(st.map_id) {
        st.message = format!("Save failed: {e}");
        return;
    }
    player.set_transport(st.transport);
    match g.write_player_u2(&player, &maps, &mons) {
        Ok(dir) => st.message = format!("Saved to {}", dir.display()),
        Err(e) => st.message = format!("Save failed: {e}"),
    }
}

fn apply_result(g: &GameDir, st: &mut PlayState, r: TurnResult) {
    if let TurnResult::NeedPlace { dest } = r {
        load_place(g, st, dest);
    }
}

fn run_outdoor(g: &GameDir, a: &Args, player: PlayerRecord) -> Result<(), String> {
    let mode = a.mode.or_else(|| g.detect_video_mode()).ok_or("no EGATILES / CGATILES found")?;
    let tiles = g.load_tiles(mode).map_err(|e| e.to_string())?;
    let exe = g.load_exe().ok();
    let map_id = pick_planet(g, a.map.as_deref(), &player)?;
    let AnyMap::World(world) = g.load_play_map(map_id).map_err(|e| e.to_string())? else {
        return Err(format!("{map_id} is not a planet map"));
    };
    let mon = g.load_play_monsters(map_id).unwrap_or_else(|_| MapMonsters::empty());
    let mut st = PlayState::new(player, world, map_id);
    st.monsters = mon;
    if let Some((x, y)) = a.start {
        st.player.set_pos(x.clamp(0, 63) as u8, y.clamp(0, 63) as u8);
    }
    let palette = if mode == VideoMode::Cga { cga_as_16(&CGA_PALETTE_1_LOW) } else { EGA_PALETTE };
    let (tw, th) = (tiles.width, tiles.height);
    let (fb_w, fb_h) = ((a.cols * tw) as u32, (a.rows * th) as u32);

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let title = "ultima2-engine";
    let window = video.window(title, fb_w * a.scale, fb_h * a.scale).position_centered().build().map_err(|e| e.to_string())?;
    let mut canvas = match window.into_canvas().accelerated().present_vsync().build() {
        Ok(c) => c,
        Err(_) => video.window(title, fb_w * a.scale, fb_h * a.scale).build().map_err(|e| e.to_string())?.into_canvas().software().build().map_err(|e| e.to_string())?,
    };
    let tc = canvas.texture_creator();
    let mut tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, fb_w, fb_h).map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;
    let mut shop: Option<ShopKind> = None;

    loop {
        let (fb_left, fb_top, fb) = if let Some(d) = st.dungeon.as_ref() {
            let full = render_dungeon_level(d, st.dungeon_level as usize, tw, th);
            let side = 16isize;
            let left = (st.player.x() as isize - a.cols as isize / 2).clamp(0, (side - a.cols as isize).max(0));
            let top = (st.player.y() as isize - a.rows as isize / 2).clamp(0, (side - a.rows as isize).max(0));
            let sw = 16 * tw;
            let dw = a.cols * tw;
            let dh = a.rows * th;
            let mut out = vec![0u8; dw * dh * 3];
            for y in 0..dh {
                let sy = top * th as isize + y as isize;
                if sy < 0 || sy as usize >= 16 * th {
                    continue;
                }
                for x in 0..dw {
                    let sx = left * tw as isize + x as isize;
                    if sx < 0 || sx as usize >= sw {
                        continue;
                    }
                    let si = (sy as usize) * sw * 3 + (sx as usize) * 3;
                    let di = y * dw * 3 + x * 3;
                    out[di..di + 3].copy_from_slice(&full[si..si + 3]);
                }
            }
            overlay_tile(&mut out, 16, 16, &tiles, &palette, left, top, a.cols, a.rows, st.player.x() as isize, st.player.y() as isize, st.actor_tile() as usize);
            (left, top, out)
        } else {
            let left = (st.player.x() as isize - a.cols as isize / 2).clamp(0, (st.map.width as isize - a.cols as isize).max(0));
            let top = (st.player.y() as isize - a.rows as isize / 2).clamp(0, (st.map.height as isize - a.rows as isize).max(0));
            let mut fb = render_world(&st.map, &tiles, &palette, left, top, a.cols, a.rows);
            overlay_tile(&mut fb, st.map.width, st.map.height, &tiles, &palette, left, top, a.cols, a.rows, st.player.x() as isize, st.player.y() as isize, st.actor_tile() as usize);
            (left, top, fb)
        };
        let _ = (fb_left, fb_top);
        tex.update(None, &fb, fb_w as usize * 3).map_err(|e| e.to_string())?;
        canvas.clear();
        canvas.copy(&tex, None, None)?;
        if let Some(path) = &a.screenshot {
            let (w, h) = canvas.output_size()?;
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGB24).unwrap_or_else(|_| Vec::new());
            if pixels.len() == (w * h * 3) as usize {
                write_png(path, w, h, &pixels)?;
            } else {
                write_png(path, fb_w, fb_h, &fb)?;
            }
            println!("saved screenshot to {}", path.display());
            return Ok(());
        }
        canvas.present();
        let era = exe.as_ref().map(|e| e.era_label(st.map_id.tens())).unwrap_or_default();
        let status = format!(
            "{title}  {}  Hits:{} Food:{} Gold:{}  {} ({},{})  {}  {}",
            st.player.name(),
            st.player.hits(),
            st.player.food(),
            st.player.gold(),
            st.map_id,
            st.player.x(),
            st.player.y(),
            era,
            st.message
        );
        canvas.window_mut().set_title(&status).map_err(|e| e.to_string())?;

        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                    if shop.take().is_some() {
                        st.message.clear();
                    } else {
                        return Ok(());
                    }
                }
                Event::KeyDown { keycode: Some(k), .. } => {
                    if let Some(kind) = shop {
                        let choice = match k {
                            Keycode::Num1 | Keycode::Kp1 => Some(1),
                            Keycode::Num2 | Keycode::Kp2 => Some(2),
                            Keycode::Num3 | Keycode::Kp3 => Some(3),
                            Keycode::Num4 | Keycode::Kp4 => Some(4),
                            Keycode::Num5 | Keycode::Kp5 => Some(5),
                            Keycode::Num6 | Keycode::Kp6 => Some(6),
                            Keycode::Num7 | Keycode::Kp7 => Some(7),
                            Keycode::Num8 | Keycode::Kp8 => Some(8),
                            Keycode::Num9 | Keycode::Kp9 => Some(9),
                            _ => None,
                        };
                        if let Some(c) = choice {
                            let r = st.buy(kind, c);
                            if !matches!(r, TurnResult::Bought { .. }) {
                                // keep the menu open on a failed buy (not enough gold)
                            } else {
                                shop = None;
                            }
                        } else {
                            shop = None;
                            st.message.clear();
                        }
                        continue;
                    }
                    let pending = st.pending.is_some();
                    let dir = match k {
                        Keycode::Left | Keycode::Num4 | Keycode::Kp4 => Some((-1, 0)),
                        Keycode::Right | Keycode::Num6 | Keycode::Kp6 => Some((1, 0)),
                        Keycode::Up | Keycode::Num8 | Keycode::Kp8 => Some((0, -1)),
                        Keycode::Down | Keycode::Num2 | Keycode::Kp2 => Some((0, 1)),
                        Keycode::N => Some((0, -1)),
                        Keycode::S => Some((0, 1)),
                        Keycode::W => Some((-1, 0)),
                        Keycode::E if pending => Some((1, 0)),
                        _ => None,
                    };
                    if let Some((dx, dy)) = dir {
                        {
                            let r = st.direction(dx, dy);
                            apply_result(g, &mut st, r);
                        };
                        continue;
                    }
                    match k {
                        Keycode::P => {
                            {
                                let r = st.pass();
                                apply_result(g, &mut st, r);
                            };
                        }
                        Keycode::Space | Keycode::Period => {
                            let r = st.wait();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::E => {
                            let r = st.enter();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::B => {
                            let r = st.board();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::X => {
                            let r = st.exit_craft();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::T => {
                            let r = st.transact();
                            if let TurnResult::Shop { kind } = r {
                                shop = Some(kind);
                            } else {
                                apply_result(g, &mut st, r);
                            }
                        }
                        Keycode::A => {
                            {
                                let r = st.start_attack();
                                apply_result(g, &mut st, r);
                            };
                        }
                        Keycode::K => {
                            let r = st.climb();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::D => {
                            let r = st.descend();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::G => {
                            let r = st.get_chest();
                            apply_result(g, &mut st, r);
                        }
                        Keycode::Q => save_game(g, &mut st),
                        _ => {}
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
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_uses_saved_map_and_errors_instead_of_substituting_earth() {
        let dir = std::env::temp_dir().join(format!("u2-resume-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("MAPX20"), []).unwrap();
        std::fs::write(dir.join("MAPX30"), []).unwrap();
        std::fs::write(dir.join("MAPG70"), []).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let mut p = PlayerRecord::empty();
        for name in ["MAPX30", "MAPG70"] {
            let id = MapId::parse(name).unwrap();
            p.set_map_id(id).unwrap();
            assert_eq!(pick_planet(&g, None, &p).unwrap(), id);
        }
        assert_eq!(pick_planet(&g, Some("MAPX20"), &p).unwrap(), MapId::parse("MAPX20").unwrap());
        p.set_map_id(MapId::parse("MAPX10").unwrap()).unwrap();
        assert!(pick_planet(&g, None, &p).unwrap_err().contains("missing"));
        p.set_map_id(MapId::parse("MAPX23").unwrap()).unwrap();
        assert!(pick_planet(&g, None, &p).unwrap_err().contains("interior"));
        p.raw[u2_assets::save::off::MAP_GROUP] = 2;
        assert!(pick_planet(&g, None, &p).unwrap_err().contains("invalid"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn save_command_records_actual_world_craft_and_fraction_without_touching_master() {
        use u2_assets::map::{WorldMap, MAP_CORE_SIZE};
        use u2_assets::rules::TransportKind;
        let dir = std::env::temp_dir().join(format!("u2-save-command-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let id = MapId::parse("MAPG70").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_name("Synthetic");
        p.set_hits(1234);
        p.set_food_hundredths(9950);
        p.set_pos(10, 20);
        p.set_map_id(MapId::parse("MAPX20").unwrap()).unwrap(); // stale in-memory record, command must synchronize
        let bytes = vec![8u8; MAP_CORE_SIZE];
        std::fs::write(dir.join(id.file_name()), &bytes).unwrap();
        let map = WorldMap::parse_named(&bytes, Some(id)).unwrap();
        let mut st = PlayState::new(p, map, id);
        st.transport = TransportKind::Ship;
        save_game(&g, &mut st);
        assert!(st.message.starts_with("Saved"));
        let loaded = g.load_player().unwrap();
        assert_eq!(loaded.map_id(), Some(id));
        assert_eq!(loaded.transport(), Some(TransportKind::Ship));
        assert_eq!(loaded.food_hundredths(), 9950);
        assert_eq!(pick_planet(&g, None, &loaded).unwrap(), id);
        assert_eq!(PlayState::new(loaded, st.map.clone(), id).transport, TransportKind::Ship);
        assert_eq!(std::fs::read(dir.join(id.file_name())).unwrap(), bytes);
        let before = std::fs::read(dir.join("PLAYER.U2/PLAYER")).unwrap();
        st.map_id = MapId::parse("MAPG72").unwrap();
        save_game(&g, &mut st);
        assert_eq!(st.message, "Only outdoors!");
        assert_eq!(std::fs::read(dir.join("PLAYER.U2/PLAYER")).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
