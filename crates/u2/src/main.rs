//! u2: engine front-end for Ultima II. With your own game files it shows the
//! title menu, generates characters and plays outdoor and town maps, shops,
//! boarding, combat and dungeon crawling. `--preview` is the map viewer.

// The Windows portable build opens no console window; errors still show in
// a message box (see `main`). Other builds are unchanged.
#![cfg_attr(all(windows, feature = "windows-gui"), windows_subsystem = "windows")]

mod audio;
mod enh;

use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::{Keycode, Mod};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use u2_assets::aids;
use u2_assets::bindings::Bindings;
use u2_assets::choice::{ChoiceKey, ChoiceMenu};
use u2_assets::config::{self, Config};
use u2_assets::enhanced::{self, Pack};
use u2_assets::equipment::{EquipmentKind, Selection};
use u2_assets::exe::Exe;
use u2_assets::gamedir::{self, GameDir, VideoMode};
use u2_assets::map::{AnyMap, MapId, MapKind};
use u2_assets::msglog::MsgLog;
use u2_assets::music::{self, Track};
use u2_assets::options::{MenuKey, OptionsMenu};
use u2_assets::overworld::{PlayState, TurnResult};
use u2_assets::palette::{cga_as_16, CGA_PALETTE_1_LOW, EGA_PALETTE};
use u2_assets::portable::Portable;
use u2_assets::qol::SoundMode;
use u2_assets::qol::{self, Qol, Smoothing, Tileset, VideoChoice, Wait};
use u2_assets::render::{render_dungeon_atlas, render_world};
use u2_assets::save::PlayerRecord;
use u2_assets::services::{ServiceKind, ServiceOutcome, ServiceRules, ServiceSession};
use u2_assets::shops::{Outcome as ShopOutcome, ShopRules, ShopSession};
use u2_assets::slots::{self, Slot};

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
    /// `--god`: God mode for this run (as the Ultima I engine's `--god`).
    god: bool,
    /// `--fullscreen`: on for this run (also Alt+Enter and F1 → Video).
    fullscreen: bool,
    /// `--smoothing`: how the enlarged picture is smoothed (F1 → Video).
    smoothing: Smoothing,
    /// `--crt`: CRT scanlines for this run (F1 → Video).
    crt: bool,
    /// `--sound` / `--mute` for this run (F1 → Sound). `None` leaves the file.
    sound: Option<SoundMode>,
    /// Portable mode (`portable.txt` beside the program, or `--portable`).
    portable: Option<Portable>,
    /// `--tiles original|enhanced` for this run (F1 → Video). `None` leaves the file.
    tiles: Option<Tileset>,
    /// `--pack`: directory of an enhanced-tile pack (manifest.toml).
    pack: Option<PathBuf>,
    /// `--music`: enable the engine's area music for this run (F1 → Sound).
    music: bool,
    /// `--music-demo <path>`: write each track (and a short medley) as WAV and exit.
    music_demo: Option<PathBuf>,
    /// `--sound-demo <dir>`: write every enhanced sound and a review reel, then exit.
    sound_demo: Option<PathBuf>,
}

const USAGE: &str = "\
u2 - Ultima II engine (independent re-implementation)

USAGE:
    u2 [--game-dir <path>] [options]

The game files are located automatically (see PLAYING.md) unless --game-dir
is given. With a saved character this build walks outdoor and town maps,
enters villages/towns/castles, talks (T), shops, boards transports (B/X),
fights on overhead maps (A then direction), and crawls dungeons/towers in the
first-person view (arrows advance/turn/retreat, A attacks ahead, K/D ladders).
Q writes PLAYER.U2 (outdoors only). Resume uses the saved world and craft.
Overhead combat, shops, NPC/services and dungeon turns are trace-verified.
T then direction transacts across a counter; digit selects stock, Y confirms.
Pub/oracle/king services work. O + direction offers gold; hotel may ask attribute.
R readies a weapon, W wears armour, M readies a spell; then choose a digit.
C casts the ready spell; F fires a ship's cannons. Slaying Minax (MAPX03)
runs the original ending (SPEC §27). Z shows the Z)tats screen. See SPEC.
F1 opens the engine options (Video, Sound, Gameplay, Controls, Interface;
none of them original behaviour and every default the original game). F4
toggles turbo; Alt+Enter toggles fullscreen. F2/F5/F9 are save slots when
enabled; F3 help, F12 screenshot, PgUp the message log, Tab
the maps. They are kept in ~/.config/ultima2-engine/config.toml (or next to
the AppImage with --portable, or in the Windows portable ZIP), never in PLAYER (see ENHANCEMENTS.md).
Earth time doors support era travel; L launches a boarded rocket
(arrows view, H hyperwarp + 3 digits, L land, any key sets down). Start-up
shows the intro and the title menu: P plays the saved game, C generates a
character, D runs the demonstration. Alt-R restarts from the save, Alt-M returns
to the title, Alt-X quits. Step into a door;
P waits without food cost.
--preview opens the scrollable map viewer. For a demo without game files:
    cargo run -p u2view -- --demo

OPTIONS:
    --game-dir <path>     Folder of your legally owned Ultima II (DOS) install
    --map <name>          Explicit map override (play defaults to PLAYER location)
    --preview             Force the map viewer instead of outdoor play
    --mode <ega|cga|enhanced>   Display: EGA (default), CGA, or the enhanced pack over EGA
    --video <ega|cga|enhanced>  Same as --mode (as Ultima I)
    --scale <n>           Window size multiplier (default 3)
    --fullscreen          Fullscreen for this run (also Alt+Enter)
    --smoothing <mode>    off (default), linear, or pixel-art (also F1 → Video)
    --crt                 CRT scanlines for this run (also F1 → Video)
    --tiles <set>         Alias for --video original|enhanced
    --enhanced            Same as --video enhanced
    --pack <dir>          Enhanced-tile pack (directory with manifest.toml)
    --sound <mode>        Sound effects: original (default), enhanced or mute (also F1 → Sound).
                          Mute silences the effects only; the music is its own setting (--music)
    --sfx <mode>          Same as --sound
    --mute                Same as --sound mute
    --sound-demo <dir>    Write every enhanced sound and a review reel (WAV) and exit
    --music               Enable the engine's area music for this run (also F1 → Sound)
    --music-demo <path>   Write each track and a short medley as WAV and exit
    --portable            Portable mode (as with portable.txt beside the program): config.toml,
                          screenshots/ and assets/enhanced beside the program; game files
                          looked for only there (or in its ULTIMA2 folder), unless --game-dir
                          or $U2_GAME_DIR
    --version, -V         Print the version and exit
    --cols <n>            Visible columns (default 20)
    --rows <n>            Visible rows (default 10)
    --start <x,y>         Initial top-left cell
    --screenshot <file>   Render one frame to a PNG and exit (ignores the config)
    --god                 God mode for this run (testing cheat; F1 > Controls)
    -h, --help            Show this help

KEYS (play): arrows or N/S and keypad move (E is Enter; W is Wear).
R/W/M then digit ready weapon / wear armour / ready spell (0 selects; Esc ignored).
    Space waits (0.10 food), P passes (no food overhead), E enter/leave,
    B board, X X-it, T then direction transact (stock digit, then Y), A attack,
    K climb, D descend, G get, C cast the ready spell, F fire (ship), Z stats, Q save (outdoors), Esc or Alt-X quits.
    KEYS (preview): arrows scroll, [ ] prev/next map, Home recentres, Esc quits.";

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        game_dir: None,
        mode: None,
        scale: 3,
        cols: 20,
        rows: 10,
        start: None,
        screenshot: None,
        map: None,
        preview: false,
        god: false,
        fullscreen: false,
        smoothing: Smoothing::Off,
        crt: false,
        sound: None,
        portable: None,
        tiles: None,
        pack: None,
        music: false,
        music_demo: None,
        sound_demo: None,
    };
    let mut forced_portable = false;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--game-dir" => a.game_dir = Some(val("--game-dir")?.into()),
            "--mode" | "--video" => {
                let v = val(&arg)?;
                let c = VideoChoice::parse(&v).ok_or(format!("unknown mode {v}"))?;
                a.mode = Some(c.mode());
                a.tiles = Some(c.tileset());
            }
            "--fullscreen" => a.fullscreen = true,
            "--smoothing" => {
                let v = val("--smoothing")?;
                a.smoothing = Smoothing::parse(&v).ok_or("--smoothing wants off, linear or pixel-art")?;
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
            "--god" => a.god = true,
            "--crt" => a.crt = true,
            "--mute" => a.sound = Some(SoundMode::Mute),
            "--sound" | "--sfx" => {
                let v = val(arg.as_str())?;
                a.sound = Some(SoundMode::parse(&v).ok_or("--sound wants original, enhanced or mute")?);
            }
            "--sound-demo" => a.sound_demo = Some(val("--sound-demo")?.into()),
            "--portable" => forced_portable = true,
            "--enhanced" => a.tiles = Some(Tileset::Enhanced),
            "--tiles" => {
                let v = val("--tiles")?;
                a.tiles = Some(Tileset::parse(&v).ok_or("--tiles wants original or enhanced")?);
            }
            "--pack" => a.pack = Some(val("--pack")?.into()),
            "--music" => a.music = true,
            "--music-demo" => a.music_demo = Some(val("--music-demo")?.into()),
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
    a.portable = Portable::for_this_program(forced_portable);
    Ok(a)
}

/// The pack folder to try first: `--pack`, else the portable copy's own.
fn pack_hint(a: &Args) -> Option<PathBuf> {
    a.pack.clone().or_else(|| a.portable.as_ref().map(Portable::pack_dir))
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
    let candidates = match &a.portable {
        // Portable: only the program's own folder (and U2_GAME_DIR), never the
        // current folder or the per-user data folder.
        Some(p) => {
            let env_dir = std::env::var_os("U2_GAME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from);
            a.game_dir.clone().into_iter().chain(p.game_dir_candidates(env_dir)).collect()
        }
        None => gamedir::game_dir_candidates(a.game_dir.clone(), exe_dir()),
    };
    let root = gamedir::locate(&candidates)?;
    let g = GameDir::new(&root).map_err(|e| e.to_string())?;
    if !a.preview && g.find("PLAYER").is_some() {
        return run_game(&g, &a);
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
    let title = "ultima2-engine (preview -- gameplay not yet implemented)";
    let mut wb = video.window(title, fb_w * a.scale, fb_h * a.scale);
    wb.position_centered().resizable();
    let window = wb.build().map_err(|e| e.to_string())?;
    let mut canvas = match window.into_canvas().accelerated().present_vsync().build() {
        Ok(c) => c,
        Err(_) => {
            let mut wb = video.window(title, fb_w * a.scale, fb_h * a.scale);
            wb.position_centered().resizable();
            wb.build().map_err(|e| e.to_string())?.into_canvas().software().build().map_err(|e| e.to_string())?
        }
    };
    if a.fullscreen {
        let _ = canvas.window_mut().set_fullscreen(sdl2::video::FullscreenType::Desktop);
    }
    let tc = canvas.texture_creator();
    let mut tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, fb_w, fb_h).map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;

    loop {
        map = &maps[idx];
        let fb = render(map, vx, vy);
        tex.update(None, &fb, fb_w as usize * 3).map_err(|e| e.to_string())?;
        copy_fitted(&mut canvas, &tex, fb_w, fb_h, &Qol::default())?;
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

/// One SDL window shared by the title, generation and play screens.
struct Ui {
    _sdl: sdl2::Sdl,
    /// Kept so controller events are delivered when Gamepad is on.
    _gc: Option<sdl2::GameControllerSubsystem>,
    _pad: Option<sdl2::controller::GameController>,
    canvas: sdl2::render::Canvas<sdl2::video::Window>,
    events: sdl2::EventPump,
    speaker: audio::Speaker,
    /// Logical framebuffer the window was opened at (unused after readable
    /// frames present at 640×400; kept so the window size stays consistent).
    #[allow(dead_code)]
    fb_w: u32,
    #[allow(dead_code)]
    fb_h: u32,
}

fn open_ui(fb_w: u32, fb_h: u32, scale: u32, settings: &Settings) -> Result<Ui, String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let title = "ultima2-engine";
    let (ww, wh) = settings.window.map_or((fb_w * scale, fb_h * scale), |(_, _, w, h)| (w.max(1), h.max(1)));
    let mut wb = video.window(title, ww, wh);
    match settings.window {
        Some((x, y, _, _)) => {
            wb.position(x, y);
        }
        None => {
            wb.position_centered();
        }
    };
    wb.resizable();
    let window = wb.build().map_err(|e| e.to_string())?;
    let mut canvas = match window.into_canvas().accelerated().present_vsync().build() {
        Ok(c) => c,
        Err(_) => {
            let mut wb = video.window(title, ww, wh);
            match settings.window {
                Some((x, y, _, _)) => {
                    wb.position(x, y);
                }
                None => {
                    wb.position_centered();
                }
            };
            wb.resizable();
            wb.build().map_err(|e| e.to_string())?.into_canvas().software().build().map_err(|e| e.to_string())?
        }
    };
    if settings.qol.fullscreen {
        if let Err(e) = canvas.window_mut().set_fullscreen(sdl2::video::FullscreenType::Desktop) {
            eprintln!("fullscreen: {e}");
        }
    }
    let events = sdl.event_pump()?;
    let speaker = audio::Speaker::open(&sdl);
    let (gc, pad) = match sdl.game_controller() {
        Ok(gc) => {
            let n = gc.num_joysticks().unwrap_or(0);
            let pad = (0..n).find_map(|i| gc.open(i).ok());
            (Some(gc), pad)
        }
        Err(_) => (None, None),
    };
    Ok(Ui { _sdl: sdl, _gc: gc, _pad: pad, canvas, events, speaker, fb_w, fb_h })
}

/// Centre the 320×200 (or current) framebuffer in the window, letterboxed
/// unless Scaling::Stretch, with optional 4:3 aspect correction. The dest
/// size is always the unsmoothed picture (as Ultima I), even when Pixel art
/// has already enlarged the texture.
fn copy_fitted<T: sdl2::render::RenderTarget>(canvas: &mut sdl2::render::Canvas<T>, tex: &sdl2::render::Texture, fb_w: u32, fb_h: u32, qol: &Qol) -> Result<(), String> {
    let (ww, wh) = canvas.output_size()?;
    let (pw, ph) = qol::art_size(fb_w, fb_h, qol.aspect_4_3);
    let (x, y, dw, dh) = qol::fit(ww, wh, pw, ph, qol.scaling);
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.clear();
    canvas.copy(tex, None, Rect::new(x, y, dw, dh))?;
    Ok(())
}

fn scale_hint(s: Smoothing) {
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", if s == Smoothing::Off { "0" } else { "1" });
}

type PresentSlot<'a> = Option<(u32, u32, bool, sdl2::render::Texture<'a>)>;

/// Upload `rgb` (`src_w`×`src_h`) with the current smoothing, then letterbox
/// it using the unsmoothed picture size. Linear and Pixel art set SDL's
/// bilinear hint; Pixel art runs Scale2x/EPX first until the picture is at
/// least 1280 wide.
fn blit_smoothed<'a>(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    slot: &mut PresentSlot<'a>,
    rgb: &[u8],
    src_w: u32,
    src_h: u32,
    qol: &Qol,
) -> Result<(), String> {
    let linear = qol.smoothing != Smoothing::Off;
    let (mut tw, mut th, mut owned) = if qol.smoothing == Smoothing::PixelArt {
        let (w, h, v) = qol::pixel_art(rgb, src_w as usize, src_h as usize);
        (w as u32, h as u32, Some(v))
    } else {
        (src_w, src_h, None)
    };
    if qol.crt {
        let (w, h) = (tw as usize, th as usize);
        let src = owned.as_deref().unwrap_or(rgb);
        let k = qol::crt_factor(w);
        owned = Some(qol::crt(src, w, h, k));
        tw = (w * k) as u32;
        th = (h * k) as u32;
    }
    let data = owned.as_deref().unwrap_or(rgb);
    let need = slot.as_ref().map_or(true, |(w, h, lin, _)| *w != tw || *h != th || *lin != linear);
    if need {
        scale_hint(qol.smoothing);
        let tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, tw, th).map_err(|e| e.to_string())?;
        *slot = Some((tw, th, linear, tex));
    }
    let tex = &mut slot.as_mut().expect("just created").3;
    tex.update(None, data, tw as usize * 3).map_err(|e| e.to_string())?;
    copy_fitted(canvas, tex, src_w, src_h, qol)
}

fn palette_for(mode: VideoMode) -> [[u8; 3]; 16] {
    if mode == VideoMode::Cga {
        cga_as_16(&CGA_PALETTE_1_LOW)
    } else {
        EGA_PALETTE
    }
}

fn alt_enter(k: Keycode, keymod: Mod) -> bool {
    matches!(k, Keycode::Return | Keycode::KpEnter) && keymod.intersects(Mod::LALTMOD | Mod::RALTMOD)
}

fn is_window_change(ev: &Event) -> bool {
    matches!(ev, Event::Window { win_event: WindowEvent::Resized(..) | WindowEvent::SizeChanged(..) | WindowEvent::Moved(..) | WindowEvent::Exposed | WindowEvent::Restored, .. })
}

/// PC set-1 scan codes of the letter keys (for Alt/Ctrl combinations).
fn letter_scan(c: u8) -> u8 {
    const ROWS: [(&[u8], u8); 3] = [(b"qwertyuiop", 0x10), (b"asdfghjkl", 0x1E), (b"zxcvbnm", 0x2C)];
    ROWS.iter().find_map(|(row, base)| row.iter().position(|&x| x == c).map(|i| base + i as u8)).unwrap_or(0)
}

fn ctrl_s(spk: &mut audio::Speaker, key: u2_assets::generation::Key) -> bool {
    if key.ascii == 0x13 {
        spk.toggle();
        return true;
    }
    false
}

/// The BIOS keystroke (ASCII, scan code) a US keyboard produces for an SDL key.
fn bios_key(k: Keycode, m: Mod) -> Option<u2_assets::generation::Key> {
    use u2_assets::generation::Key;
    let shift = m.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
    let ctrl = m.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
    let alt = m.intersects(Mod::LALTMOD | Mod::RALTMOD);
    let special = match k {
        Keycode::Up => Some(Key::new(0, 0x48)),
        Keycode::Down => Some(Key::new(0, 0x50)),
        Keycode::Left => Some(Key::new(0, if ctrl { 0x73 } else { 0x4B })),
        Keycode::Right => Some(Key::new(0, if ctrl { 0x74 } else { 0x4D })),
        Keycode::Return | Keycode::KpEnter => Some(Key::new(0x0D, 0x1C)),
        Keycode::Backspace => Some(Key::new(0x08, 0x0E)),
        Keycode::Escape => Some(Key::new(0x1B, 0x01)),
        Keycode::Tab => Some(Key::new(0x09, 0x0F)),
        _ => None,
    };
    if special.is_some() {
        return special;
    }
    let code = k.into_i32();
    let kp = [Keycode::Kp0, Keycode::Kp1, Keycode::Kp2, Keycode::Kp3, Keycode::Kp4, Keycode::Kp5, Keycode::Kp6, Keycode::Kp7, Keycode::Kp8, Keycode::Kp9];
    if let Some(d) = kp.iter().position(|&x| x == k) {
        // Number-lock keypad digits keep their keypad scan codes.
        const KP_SCAN: [u8; 10] = [0x52, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49];
        return Some(Key::new(b'0' + d as u8, KP_SCAN[d]));
    }
    let c = if (0x20..0x7F).contains(&code) { code as u8 } else { return None };
    if c.is_ascii_lowercase() {
        let scan = letter_scan(c);
        return Some(if alt {
            Key::new(0, scan)
        } else if ctrl {
            Key::new(c & 0x1F, scan)
        } else {
            Key::new(if shift { c.to_ascii_uppercase() } else { c }, scan)
        });
    }
    let scan = match c {
        b'1'..=b'9' => c - b'0' + 1,
        b'0' => 0x0B,
        b' ' => 0x39,
        _ => 0,
    };
    let shifted = |c: u8| match c {
        b'1' => b'!',
        b'2' => b'@',
        b'3' => b'#',
        b'4' => b'$',
        b'5' => b'%',
        b'6' => b'^',
        b'7' => b'&',
        b'8' => b'*',
        b'9' => b'(',
        b'0' => b')',
        b'-' => b'_',
        b'=' => b'+',
        b'[' => b'{',
        b']' => b'}',
        b';' => b':',
        b'\'' => b'"',
        b',' => b'<',
        b'.' => b'>',
        b'/' => b'?',
        b'`' => b'~',
        b'\\' => b'|',
        other => other,
    };
    Some(if alt && scan != 0 { Key::new(0, scan + 0x76) } else { Key::new(if shift { shifted(c) } else { c }, scan) })
}

enum PlayEnd {
    Quit,
    Reload,
    Title,
}

/// The engine options of this run (docs/ENHANCEMENTS.md) and the config
/// file they are kept in. Screenshot runs never read or write the file, so a
/// rendered frame is always the original's.
struct Settings {
    qol: Qol,
    path: Option<PathBuf>,
    video: VideoMode,
    /// The folder's default (EGA if present), used so a default EGA choice
    /// is not written to the file.
    detected: VideoMode,
    window: Option<(i32, i32, u32, u32)>,
    geom_moved: bool,
    avail: [bool; 2],
    bindings: Bindings,
    /// The optional enhanced-tile pack; `None` if missing or during --screenshot.
    pack: Option<Pack>,
    /// `--screenshot` stays on the original 8×8 glyphs for reference comparison.
    screenshot: bool,
    /// Portable mode: where F12 pictures go (`None`: the user's Pictures folder).
    shots_dir: Option<PathBuf>,
}

impl Settings {
    fn load(a: &Args, g: &GameDir) -> Result<Self, String> {
        let path = if a.screenshot.is_some() {
            None
        } else if let Some(p) = &a.portable {
            Some(p.config_path())
        } else {
            config::default_path()
        };
        let cfg = path.as_deref().map(Config::load).unwrap_or_default();
        for w in &cfg.warnings {
            eprintln!("config: {w}");
        }
        // Screenshot runs stay at the original defaults (and ignore the file).
        let mut qol = if a.screenshot.is_some() { Qol::default() } else { cfg.qol };
        if a.god {
            qol.god_mode = true;
        }
        if a.fullscreen {
            qol.fullscreen = true;
        }
        // Screenshot runs stay unsmoothed even if --smoothing is given.
        if a.screenshot.is_none() && a.smoothing != Smoothing::Off {
            qol.smoothing = a.smoothing;
        }
        if a.screenshot.is_none() && a.crt {
            qol.crt = true;
        }
        if a.screenshot.is_none() {
            if let Some(s) = a.sound {
                qol.sound = s;
            }
            if let Some(ts) = a.tiles {
                qol.tileset = ts;
            }
            if a.music {
                qol.music = true;
            }
        }
        let detected = g.detect_video_mode().ok_or("no EGATILES / CGATILES found")?;
        // Config `video = "enhanced"` requests the pack when the CLI did not choose.
        if a.screenshot.is_none() && a.tiles.is_none() {
            if let Some(VideoChoice::Enhanced) = cfg.video {
                qol.tileset = Tileset::Enhanced;
            }
        }
        let mode_from_cfg = cfg.video.map(|c| c.mode());
        let chosen = if a.screenshot.is_some() { a.mode } else { a.mode.or(mode_from_cfg) };
        let mut video = match chosen {
            Some(m) if g.has_video(m) => m,
            Some(m) => {
                eprintln!("no {} files in the game directory; using {}", m.label(), detected.label());
                detected
            }
            None => detected,
        };
        if a.screenshot.is_none() && qol.tileset == Tileset::Enhanced {
            // The pack is drawn over the EGA base, even if the file also had CGA.
            if g.has_video(VideoMode::Ega) {
                video = VideoMode::Ega;
            }
        }
        let window = if a.screenshot.is_some() { None } else { cfg.window };
        Ok(Settings {
            qol,
            path,
            video,
            detected,
            window,
            geom_moved: false,
            avail: VideoMode::ALL.map(|m| g.has_video(m)),
            bindings: if a.screenshot.is_some() { Bindings::default() } else { cfg.bindings },
            pack: if a.screenshot.is_some() { None } else { load_pack(pack_hint(a).as_deref()) },
            shots_dir: a.portable.as_ref().map(Portable::screenshots_dir),
            screenshot: a.screenshot.is_some(),
        })
    }

    /// Rewrite our keys in the file, keeping every other line it has.
    fn save(&self) {
        let Some(p) = &self.path else { return };
        if p.exists() && std::fs::read_to_string(p).is_err() {
            eprintln!("{}: not saved (the file cannot be read)", p.display());
            return;
        }
        let mut c = Config::load(p);
        c.qol = self.qol;
        c.bindings = self.bindings.clone();
        c.video = if self.qol.tileset == Tileset::Enhanced { Some(VideoChoice::Enhanced) } else { (self.video != self.detected).then_some(VideoChoice::from_parts(false, self.video)) };
        if let Some(w) = self.window {
            c.window = Some(w);
        }
        c.warnings.clear();
        if let Err(e) = c.save(p) {
            eprintln!("{}: {e}", p.display());
        }
    }

    /// F4 (a key the original never reads): turbo on or off, saved at once.
    fn toggle_turbo(&mut self) -> &'static str {
        self.qol.turbo ^= true;
        self.save();
        if self.qol.turbo {
            "Turbo on (F4)"
        } else {
            "Turbo off (F4)"
        }
    }

    /// Alt+Enter or F1 → Video → Fullscreen: borderless desktop, saved at once.
    fn toggle_fullscreen(&mut self, ui: &mut Ui) {
        self.toggle_fullscreen_on(&mut ui.canvas);
    }

    fn toggle_fullscreen_on(&mut self, canvas: &mut sdl2::render::Canvas<sdl2::video::Window>) {
        self.note_window_on(canvas.window());
        self.qol.fullscreen ^= true;
        let want = if self.qol.fullscreen { sdl2::video::FullscreenType::Desktop } else { sdl2::video::FullscreenType::Off };
        if let Err(e) = canvas.window_mut().set_fullscreen(want) {
            eprintln!("fullscreen: {e}");
        }
        self.save();
    }

    fn apply_window(&mut self, ui: &mut Ui) {
        self.apply_window_on(&mut ui.canvas);
    }

    fn apply_window_on(&mut self, canvas: &mut sdl2::render::Canvas<sdl2::video::Window>) {
        let want = if self.qol.fullscreen { sdl2::video::FullscreenType::Desktop } else { sdl2::video::FullscreenType::Off };
        if canvas.window().fullscreen_state() != want {
            if let Err(e) = canvas.window_mut().set_fullscreen(want) {
                eprintln!("fullscreen: {e}");
            }
        }
    }

    /// Remember the window's place and size outside fullscreen.
    fn note_window(&mut self, ui: &Ui) {
        self.note_window_on(ui.canvas.window());
    }

    fn note_window_on(&mut self, w: &sdl2::video::Window) {
        if self.qol.fullscreen {
            return;
        }
        if w.fullscreen_state() != sdl2::video::FullscreenType::Off {
            return;
        }
        let (x, y) = w.position();
        let (sw, sh) = w.size();
        if self.window != Some((x, y, sw, sh)) {
            self.window = Some((x, y, sw, sh));
            self.geom_moved = true;
        }
    }

    fn keep_window(&mut self, ui: &Ui) {
        self.keep_window_on(ui.canvas.window());
    }

    fn keep_window_on(&mut self, w: &sdl2::video::Window) {
        self.note_window_on(w);
        if self.geom_moved {
            self.save();
            self.geom_moved = false;
        }
    }

    fn open_menu(&self) -> OptionsMenu {
        OptionsMenu::with_display(self.qol, self.video, self.avail, self.pack.is_some())
    }
}

/// An SDL key as the options menu reads it.
fn menu_key(k: Keycode) -> Option<u8> {
    use u2_assets::options::keys;
    Some(match k {
        Keycode::Up | Keycode::Kp8 => keys::UP,
        Keycode::Down | Keycode::Kp2 => keys::DOWN,
        Keycode::Left | Keycode::Kp4 => keys::LEFT,
        Keycode::Right | Keycode::Kp6 => keys::RIGHT,
        Keycode::PageUp => keys::PGUP,
        Keycode::PageDown => keys::PGDN,
        Keycode::Tab => keys::TAB,
        Keycode::Return | Keycode::KpEnter => keys::ENTER,
        Keycode::Escape => keys::ESC,
        _ => {
            let c = k.into_i32();
            if (0x20..0x7F).contains(&c) {
                c as u8
            } else {
                return None;
            }
        }
    })
}

/// One key while the options menu is open: false when it closes (F1, Enter
/// or Esc). Every change is applied and saved at once, as in Ultima I.
fn menu_event(menu: &mut OptionsMenu, settings: &mut Settings, k: Keycode) -> MenuFlow {
    if k == Keycode::F1 {
        return MenuFlow::Close;
    }
    let Some(key) = menu_key(k) else { return MenuFlow::Stay };
    match menu.key(key) {
        MenuKey::Changed => {
            settings.qol = menu.qol;
            settings.video = menu.video;
            settings.save();
            MenuFlow::Stay
        }
        MenuKey::Close => MenuFlow::Close,
        MenuKey::Rebind => MenuFlow::Rebind,
        MenuKey::Stay => MenuFlow::Stay,
    }
}

/// How the options menu ended one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuFlow {
    Stay,
    Close,
    Rebind,
}

/// Title menu / generation screen loop. The text screen is shown in the
/// Composite a 320×200 RGB frame: optional full-screen picture (EGA preferred,
/// otherwise CGA) with text ops drawn on top. Text uses the EGA palette and the
/// driver's attribute table; pixels the text did not touch keep the picture.
fn pad_keycode(button: sdl2::controller::Button) -> Option<Keycode> {
    use sdl2::controller::Button;
    Some(match button {
        Button::DPadUp => Keycode::Up,
        Button::DPadDown => Keycode::Down,
        Button::DPadLeft => Keycode::Left,
        Button::DPadRight => Keycode::Right,
        Button::A => Keycode::Return,
        Button::B => Keycode::Escape,
        Button::Start | Button::Guide => Keycode::F1,
        Button::Back => Keycode::Escape,
        Button::X => Keycode::Space,
        Button::Y => Keycode::Z,
        _ => return None,
    })
}

fn apply_sound(speaker: &mut audio::Speaker, qol: &Qol) {
    // Mute and volume go through gain only, so Ctrl-S (`enabled`) still
    // works when Sound is Original and is not stuck off after leaving Mute.
    // Mute is the effects only: the music has its own setting.
    speaker.set_sound(qol);
}

/// The enhanced sounds folder: `<pack>/sounds` of `--pack`, else the bundled one.
fn find_sounds_dir(explicit: Option<&Path>) -> Option<PathBuf> {
    let exe = exe_dir();
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let has = |d: &Path| d.join("sounds").is_dir().then(|| u2_assets::sfx::sounds_dir(d));
    explicit.and_then(has).or_else(|| enhanced::find_pack_dir(None, exe.as_deref(), appdir.as_deref()).and_then(|d| has(&d)))
}

fn play_track(st: &PlayState) -> Option<Track> {
    if !st.alive() {
        return Some(Track::Death);
    }
    if st.ending.is_some() {
        return Some(Track::Ending);
    }
    let in_space = st.space.is_some() || st.helm_view.is_some();
    Some(Track::for_play(st.map_id, in_space, st.in_dungeon()))
}

fn pulse_music(speaker: &mut audio::Speaker, qol: &Qol, want: Option<Track>, paused: bool) {
    speaker.set_area(want);
    speaker.sync_music(qol, paused);
}

fn write_music_demo(path: &Path) -> Result<(), String> {
    const RATE: u32 = 44_100;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let dir = if ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("ogg") || ext.eq_ignore_ascii_case("mp3") {
        path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
    } else {
        path
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for t in Track::ALL {
        let s = music::render(t, RATE);
        let f = dir.join(format!("{}.wav", t.name()));
        std::fs::write(&f, music::encode_wav(RATE, &s)).map_err(|e| format!("{}: {e}", f.display()))?;
        let secs = s.len() as f32 / RATE as f32;
        println!("wrote {} — {} ({secs:.1}s) {}", t.name(), t.title(), f.display());
    }
    let medley = music::render_medley(RATE, 8.0, 0.4);
    let mpath = if ext.eq_ignore_ascii_case("wav") { path.to_path_buf() } else { dir.join("medley.wav") };
    std::fs::write(&mpath, music::encode_wav(RATE, &medley)).map_err(|e| format!("{}: {e}", mpath.display()))?;
    let secs = medley.len() as f32 / RATE as f32;
    println!("wrote medley ({secs:.1}s) {}", mpath.display());
    Ok(())
}

/// `--sound-demo <dir>`: each enhanced sound as `<event>.wav`, the original's
/// beeps as `original-<effect>.wav`, a review reel `sfx-demo.wav` (every event:
/// original, then enhanced) and `sfx-demo.txt` listing it.
fn write_sound_demo(dir: &Path, pack: Option<&Path>) -> Result<(), String> {
    use u2_assets::sfx::{self, Sfx, SoundPack};
    const RATE: u32 = 44_100;
    let src = find_sounds_dir(pack).ok_or("no enhanced sounds folder found (assets/enhanced/sounds)")?;
    let p = SoundPack::load(&src, RATE);
    for w in &p.warnings {
        eprintln!("enhanced sounds: {w}");
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let put = |name: String, s: &[i16]| -> Result<(), String> {
        let f = dir.join(name);
        std::fs::write(&f, sfx::encode_wav(RATE, s)).map_err(|e| format!("{}: {e}", f.display()))
    };
    for s in Sfx::ALL {
        match p.get(s) {
            Some(c) => {
                put(format!("{}.wav", s.name()), c)?;
                println!("wrote {}.wav — {}", s.name(), s.describe());
            }
            None => println!("missing {}.wav — {}", s.name(), s.describe()),
        }
    }
    for e in u2_assets::speaker::Effect::ALL {
        put(format!("original-{e:?}.wav").to_lowercase(), &u2_assets::speaker::render(&e.tones(), RATE, sfx::BEEP_AMP))?;
    }
    let (reel, lines) = sfx::demo_reel(&p);
    put("sfx-demo.wav".into(), &reel)?;
    let list = lines.join("\n") + "\n";
    std::fs::write(dir.join("sfx-demo.txt"), &list).map_err(|e| format!("sfx-demo.txt: {e}"))?;
    print!("{list}");
    println!("wrote sfx-demo.wav ({:.1}s) in {}", reel.len() as f32 / RATE as f32, dir.display());
    Ok(())
}

fn credit_pause(opened: std::time::Instant, next_flight: &mut std::time::Instant, next_space: &mut std::time::Instant, next_water: &mut std::time::Instant) {
    let paused = opened.elapsed();
    *next_flight += paused;
    *next_space += paused;
    *next_water += paused;
}

fn engine_screenshot(canvas: &mut sdl2::render::Canvas<sdl2::video::Window>, fallback_w: u32, fallback_h: u32, fallback: &[u8], dir: Option<&Path>) -> Result<PathBuf, String> {
    let path = enh::next_screenshot_path(dir);
    let (w, h) = canvas.output_size()?;
    let pixels = canvas.read_pixels(None, PixelFormatEnum::RGB24).unwrap_or_else(|_| Vec::new());
    if pixels.len() == (w * h * 3) as usize {
        write_png(&path, w, h, &pixels)?;
    } else {
        write_png(&path, fallback_w, fallback_h, fallback)?;
    }
    Ok(path)
}

fn load_pack(explicit: Option<&Path>) -> Option<Pack> {
    let exe = exe_dir();
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let dir = enhanced::find_pack_dir(explicit, exe.as_deref(), appdir.as_deref())?;
    match Pack::load(&dir) {
        Ok(p) => {
            for w in &p.warnings {
                eprintln!("enhanced pack: {w}");
            }
            Some(p)
        }
        Err(e) => {
            eprintln!("enhanced pack: {e}");
            None
        }
    }
}

/// 2× (or pack scale) the frame when Tiles is Enhanced so menus and play share a size.
fn enhance_rgb(qol: &Qol, pack: Option<&Pack>, rgb: &[u8], w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    if qol.tileset != Tileset::Enhanced {
        return (w, h, rgb.to_vec());
    }
    let k = pack.map(|p| p.scale()).unwrap_or(2).max(1);
    (w * k as u32, h * k as u32, enhanced::scale_nn(rgb, w as usize, h as usize, k))
}

fn enhance_play_frame(pack: &Pack, fb: &[u8], fb_w: usize, fb_h: usize, st: &PlayState, cols: usize, rows: usize, left: isize, top: isize) -> Vec<u8> {
    // Helm and space stay the original picture, 2×.
    if st.helm_view.is_some() || st.space.is_some() {
        return enhanced::scale_nn(fb, fb_w, fb_h, pack.scale());
    }
    // The first-person dungeon / tower view: the pack's textures and
    // sprites over the original geometry (SPEC §25); the text band and
    // anything the pack lacks stay the original, 2×.
    if st.in_dungeon() {
        let mut out = enhanced::scale_nn(fb, fb_w, fb_h, pack.scale());
        if let Some(view) = st.crawl_view.as_ref() {
            enhanced::dungeon_view(&mut out, fb_w * pack.scale(), pack.scale(), &view.scene, pack);
        }
        return out;
    }
    let wrap = st.map_id.number % 10 == 0 || matches!(st.ending.as_ref().map(|e| &e.stage), Some(u2_assets::ending::Stage::Flyover { .. }));
    let fill = if wrap { None } else { Some(u2_assets::render::TOWN_FILL_TILE) };
    let (map, actor, left, top, under) = if let Some(u2_assets::ending::Stage::Flyover { x, y }) = st.ending.as_ref().map(|e| e.stage.clone()) {
        let mut view = st.map.clone();
        for ry in 0..64usize {
            for rx in 0..64usize {
                view.cells[ry * 64 + rx] = st.map.cells[((ry + y as usize + 32) & 63) * 64 + ((rx + x as usize + 32) & 63)];
            }
        }
        let (left, top) = u2_assets::render::play_view_origin(32, 32, cols, rows, true, view.width, view.height);
        (view, Some((32u8, 32u8, u2_assets::ending::ACTOR / 2)), left, top, Vec::new())
    } else {
        let map = st.map.clone();
        let under = sprite_unders(st, &map);
        (map, Some((st.player.x(), st.player.y(), st.actor_tile())), left, top, under)
    };
    let flyover = matches!(st.ending.as_ref().map(|e| &e.stage), Some(u2_assets::ending::Stage::Flyover { .. }));
    let parked = if flyover { Vec::new() } else { st.parked_on_this_map() };
    let actor_flip = !flyover && actor.is_some_and(|(x, y, tile)| st.craft_flip(tile, x, y, true, true));
    enhanced::compose(enhanced::Compose {
        pack,
        orig: fb,
        orig_w: fb_w,
        orig_h: fb_h,
        map: &map,
        left,
        top,
        cols,
        rows,
        wrap,
        fill,
        water_scroll: st.water_scroll,
        actor,
        under: &under,
        actor_flip,
        parked_left: &parked,
    })
}

/// MON under-tiles and an active time door's saved terrain, as tile ids.
/// Ships and sea monsters still force water in compose even if a stale
/// save stored grass here.
fn sprite_unders(st: &PlayState, map: &u2_assets::map::WorldMap) -> Vec<(u8, u8, u8)> {
    let mut v = Vec::new();
    for s in st.monsters.occupied() {
        v.push((s.x, s.y, s.terrain / 4));
    }
    if let Some(table) = st.time_doors.as_ref() {
        if let Some((x, y)) = table.position(st.map_id, st.player.byte(u2_assets::save::off::DOOR_INDEX) / 2) {
            if map.cell(x as usize, y as usize) == u2_assets::time_doors::DOOR_CELL {
                v.push((x, y, st.player.byte(u2_assets::save::off::DOOR_TERRAIN) / 4));
            }
        }
    }
    v
}

fn present_enhanced<'a>(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    slot: &mut PresentSlot<'a>,
    rgb: &[u8],
    w: u32,
    h: u32,
    qol: &Qol,
    pack: Option<&Pack>,
) -> Result<(), String> {
    if qol.tileset == Tileset::Enhanced {
        let (fw, fh, frame) = enhance_rgb(qol, pack, rgb, w, h);
        blit_smoothed(canvas, tc, slot, &frame, fw, fh, qol)
    } else {
        blit_smoothed(canvas, tc, slot, rgb, w, h, qol)
    }
}

fn picture_rgb(picture: Option<&(u2_assets::pictures::IndexedImage, VideoMode)>) -> Vec<u8> {
    let mut rgb = vec![0u8; 320 * 200 * 3];
    if let Some((img, mode)) = picture {
        let pal = palette_for(*mode);
        for (i, &px) in img.pixels.iter().enumerate() {
            if i >= 320 * 200 {
                break;
            }
            rgb[i * 3..i * 3 + 3].copy_from_slice(&pal[px as usize & 15]);
        }
    }
    rgb
}

/// Present a full 40×25 text screen (and optional 320×200 picture). Readable
/// unscii-8 at 640×400, unless `--screenshot` which stays on the original 8×8 path.
fn present_text_ops<'a>(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    slot: &mut PresentSlot<'a>,
    ops: &[u2_assets::text::TextOp],
    colours: &[u8; 8],
    palette: &[[u8; 3]; 16],
    font: &u2_assets::font8x8::Font,
    picture: Option<&[u8]>,
    screenshot: bool,
    qol: &Qol,
    pack: Option<&Pack>,
) -> Result<(), String> {
    if u2_assets::readable::active(screenshot) {
        let black = vec![0u8; 320 * 200 * 3];
        let bg = picture.unwrap_or(&black);
        let (w, h, rgb) = u2_assets::readable::apply_full(bg, 320, 200, ops, colours, palette);
        blit_smoothed(canvas, tc, slot, &rgb, w, h, qol)
    } else if let Some(pic) = picture {
        let mut idx = vec![0xffu8; 320 * 200];
        u2_assets::text::render_into_with(ops, colours, &mut idx, font);
        let mut rgb = pic.to_vec();
        for (i, &v) in idx.iter().enumerate() {
            if v != 0xff {
                rgb[i * 3..i * 3 + 3].copy_from_slice(&palette[v as usize & 15]);
            }
        }
        present_enhanced(canvas, tc, slot, &rgb, 320, 200, qol, pack)
    } else {
        present_enhanced(canvas, tc, slot, &text_frame(ops, colours, font, palette, 320, 200), 320, 200, qol, pack)
    }
}

fn present_text_ops_ui<'a>(
    ui: &mut Ui,
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    slot: &mut PresentSlot<'a>,
    ops: &[u2_assets::text::TextOp],
    colours: &[u8; 8],
    palette: &[[u8; 3]; 16],
    font: &u2_assets::font8x8::Font,
    picture: Option<&[u8]>,
    status: &str,
    screenshot: bool,
    qol: &Qol,
    pack: Option<&Pack>,
) -> Result<(), String> {
    present_text_ops(&mut ui.canvas, tc, slot, ops, colours, palette, font, picture, screenshot, qol, pack)?;
    ui.canvas.present();
    ui.canvas.window_mut().set_title(status).map_err(|e| e.to_string())?;
    Ok(())
}

fn load_intro_pictures(g: &GameDir, mode: VideoMode) -> HashMap<String, (u2_assets::pictures::IndexedImage, VideoMode)> {
    let mut pictures = HashMap::new();
    for stem in u2_assets::intro::DEMO_STEMS.iter().copied().chain(std::iter::once(u2_assets::intro::DRAGON_STEM)) {
        if let Ok(img) = g.load_screen_picture_in(stem, mode) {
            pictures.insert(stem.to_string(), img);
        }
    }
    pictures
}

/// Intro and D)emonstration (SPEC §10, §23). Escape returns to the title;
/// any other key ends the current wait. F1/F4 remain engine keys.
fn show_intro(
    ui: &mut Ui,
    intro: &mut u2_assets::intro::Intro,
    texts: &u2_assets::intro::IntroTexts,
    g: &GameDir,
    pictures: &mut HashMap<String, (u2_assets::pictures::IndexedImage, VideoMode)>,
    colours: &[u8; 8],
    font: &u2_assets::font8x8::Font,
    settings: &mut Settings,
) -> Result<u2_assets::generation::Outcome, String> {
    use u2_assets::generation::Outcome;
    use u2_assets::intro::Step;
    let tc = ui.canvas.texture_creator();
    let mut slot: PresentSlot = None;
    let mut menu: Option<OptionsMenu> = None;
    loop {
        let ops = intro.text_ops(texts);
        let picture = intro.picture_stem().and_then(|s| pictures.get(s));
        let pic = picture_rgb(picture);
        let text_pal = if settings.screenshot { EGA_PALETTE } else { u2_assets::readable::palette_for_text(settings.video == VideoMode::Cga) };
        let labels: Vec<String> = intro.lines(texts).into_iter().map(|l| String::from_utf8_lossy(&l.text).trim().to_string()).filter(|s| !s.is_empty()).collect();
        pulse_music(&mut ui.speaker, &settings.qol, Some(Track::Title), menu.is_some());
        let shown = if menu.is_some() { "Options (F1)".to_string() } else { labels.join(" | ") };
        let wait = settings.qol.scaled(u2_assets::intro::TICK * intro.wait_ticks(), Wait::Message);
        let deadline = std::time::Instant::now() + wait;
        loop {
            if let Some(m) = menu.as_ref() {
                present_text_ops_ui(ui, &tc, &mut slot, &m.draw(), colours, &text_pal, font, None, "ultima2-engine  Options (F1)", settings.screenshot, &settings.qol, settings.pack.as_ref())?;
            } else {
                present_text_ops_ui(ui, &tc, &mut slot, &ops, colours, &text_pal, font, Some(&pic), &format!("ultima2-engine  {shown}"), settings.screenshot, &settings.qol, settings.pack.as_ref())?;
            }
            let mut skip = false;
            let mut to_title = false;
            let mut exit = false;
            for ev in ui.events.poll_iter().collect::<Vec<_>>() {
                if is_window_change(&ev) {
                    settings.note_window(ui);
                    continue;
                }
                match ev {
                    Event::Quit { .. } => exit = true,
                    Event::KeyDown { keycode: Some(k), keymod, .. } if alt_enter(k, keymod) => settings.toggle_fullscreen(ui),
                    Event::KeyDown { keycode: Some(k), .. } if menu.is_some() => {
                        let old = settings.video;
                        if menu_event(menu.as_mut().expect("open"), settings, k) == MenuFlow::Close {
                            menu = None;
                        }
                        if settings.video != old {
                            *pictures = load_intro_pictures(g, settings.video);
                        }
                        settings.apply_window(ui);
                    }
                    Event::KeyDown { keycode: Some(Keycode::F1), .. } => menu = Some(settings.open_menu()),
                    Event::KeyDown { keycode: Some(Keycode::F4), .. } => {
                        settings.toggle_turbo();
                    }
                    Event::KeyDown { keycode: Some(k), keymod, .. } => {
                        let Some(key) = bios_key(k, keymod) else { continue };
                        if ctrl_s(&mut ui.speaker, key) {
                            continue;
                        }
                        match u2_assets::generation::hotkey(key) {
                            Some(u2_assets::generation::Hotkey::Exit) => exit = true,
                            Some(u2_assets::generation::Hotkey::Restart) => to_title = true,
                            Some(u2_assets::generation::Hotkey::Reload) => { /* consumed; intro does not play */ }
                            None if key.ascii == 0x1B => to_title = true,
                            None => skip = true,
                        }
                    }
                    _ => {}
                }
            }
            if exit {
                settings.keep_window(ui);
                return Ok(Outcome::Exit);
            }
            if to_title {
                settings.keep_window(ui);
                return Ok(Outcome::Restart);
            }
            if menu.is_none() && (skip || std::time::Instant::now() >= deadline) {
                break;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        match intro.advance() {
            Step::Show => {}
            Step::Title => return Ok(Outcome::Restart),
        }
    }
}

/// Title menu and generation, drawn in the 320×200 window (SPEC §23).
fn front_end(
    ui: &mut Ui,
    t: &u2_assets::generation::Texts,
    fe: &mut u2_assets::generation::FrontEnd,
    settings: &mut Settings,
    colours: &[u8; 8],
    font: &u2_assets::font8x8::Font,
) -> Result<u2_assets::generation::Outcome, String> {
    use u2_assets::generation::Outcome;
    let tc = ui.canvas.texture_creator();
    let mut slot: PresentSlot = None;
    let mut menu: Option<OptionsMenu> = None;
    loop {
        let text: Vec<String> = fe.screen.lines().into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        pulse_music(&mut ui.speaker, &settings.qol, Some(Track::Title), menu.is_some());
        let shown = if menu.is_some() { "Options (F1)".to_string() } else { text.join(" | ") };
        let text_pal = if settings.screenshot { EGA_PALETTE } else { u2_assets::readable::palette_for_text(settings.video == VideoMode::Cga) };
        if let Some(m) = menu.as_ref() {
            present_text_ops_ui(ui, &tc, &mut slot, &m.draw(), colours, &text_pal, font, None, &format!("ultima2-engine  {shown}"), settings.screenshot, &settings.qol, settings.pack.as_ref())?;
        } else {
            present_text_ops_ui(ui, &tc, &mut slot, &fe.screen.ops(), colours, &text_pal, font, None, &format!("ultima2-engine  {shown}"), settings.screenshot, &settings.qol, settings.pack.as_ref())?;
        }
        for ev in ui.events.poll_iter().collect::<Vec<_>>() {
            if is_window_change(&ev) {
                settings.note_window(ui);
                continue;
            }
            match ev {
                Event::Quit { .. } => {
                    settings.keep_window(ui);
                    return Ok(Outcome::Exit);
                }
                Event::KeyDown { keycode: Some(k), keymod, .. } if alt_enter(k, keymod) => settings.toggle_fullscreen(ui),
                Event::KeyDown { keycode: Some(k), .. } if menu.is_some() => {
                    if menu_event(menu.as_mut().expect("open"), settings, k) == MenuFlow::Close {
                        menu = None;
                    }
                    settings.apply_window(ui);
                }
                // The engine's own keys, which the original never reads.
                Event::KeyDown { keycode: Some(Keycode::F1), .. } => menu = Some(settings.open_menu()),
                Event::KeyDown { keycode: Some(Keycode::F4), .. } => {
                    settings.toggle_turbo();
                }
                Event::KeyDown { keycode: Some(k), keymod, .. } => {
                    let Some(key) = bios_key(k, keymod) else { continue };
                    let _ = ctrl_s(&mut ui.speaker, key);
                    let out = fe.key(t, key);
                    if out != Outcome::Continue {
                        settings.keep_window(ui);
                        return Ok(out);
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// Original start-up flow (SPEC §23): intro, title menu, P plays the saved
/// game, C generates a character, D runs the demonstration; no saved character
/// asks to create one.
fn run_game(g: &GameDir, a: &Args) -> Result<(), String> {
    use u2_assets::generation::{FrontEnd, Outcome, Texts};
    let mut settings = Settings::load(a, g)?;
    let tiles = g.load_tiles(settings.video).map_err(|e| e.to_string())?;
    let exe = g.read("ULTIMAII.EXE").map_err(|e| e.to_string())?;
    let texts = Texts::from_exe_bytes(&exe).map_err(|e| e.to_string())?;
    let intro_texts = u2_assets::intro::IntroTexts::from_exe_bytes(&exe).map_err(|e| e.to_string())?;
    let mut pictures;
    let colours = g.display_driver().ok().and_then(|d| u2_assets::text::text_colours(&d)).unwrap_or(DEFAULT_TEXT_COLOURS);
    let font = g.load_user_font().map_err(|e| e.to_string())?.unwrap_or(u2_assets::font8x8::FONT8X8);
    // Original layout (SPEC §27): 20×10 tiles = 320×160 viewport plus the
    // 40-pixel (rows 20..=24) text window, making a 320×200 screen.
    let mut ui = open_ui((a.cols * tiles.width) as u32, (a.rows * tiles.height) as u32 + 40, a.scale, &settings)?;
    ui.speaker.set_interactive(a.screenshot.is_none());
    // --screenshot never plays anything, and ignores the sound setting.
    ui.speaker.set_sounds_dir(if a.screenshot.is_none() { find_sounds_dir(pack_hint(a).as_deref()) } else { None });
    apply_sound(&mut ui.speaker, &settings.qol);
    // Testing overrides (--map, --start, --screenshot) go straight to play.
    let mut play = a.map.is_some() || a.start.is_some() || a.screenshot.is_some();
    let mut show_startup_intro = !play;
    loop {
        let (saved, template) = g.player_records().map_err(|e| e.to_string())?;
        pictures = load_intro_pictures(g, settings.video);
        if show_startup_intro {
            show_startup_intro = false;
            if show_intro(&mut ui, &mut u2_assets::intro::Intro::startup(), &intro_texts, g, &mut pictures, &colours, &font, &mut settings)? == Outcome::Exit {
                return Ok(());
            }
        }
        let mut fe = if play {
            match FrontEnd::play_check(&texts, &saved, &template) {
                Some(fe) => fe,
                None => {
                    let player = PlayerRecord::parse(&saved).map_err(|e| e.to_string())?;
                    player.validate_for_play().map_err(|e| e.to_string())?;
                    match run_outdoor(g, a, player, &mut ui, &mut settings)? {
                        PlayEnd::Quit => return Ok(()),
                        PlayEnd::Reload => continue,
                        PlayEnd::Title => {
                            play = false;
                            continue;
                        }
                    }
                }
            }
        } else {
            FrontEnd::title(&texts, &saved, &template)
        };
        match front_end(&mut ui, &texts, &mut fe, &mut settings, &colours, &font)? {
            Outcome::Exit => return Ok(()),
            Outcome::Created => {
                g.write_new_character(&fe.record).map_err(|e| e.to_string())?;
                play = true;
            }
            Outcome::Play => play = true,
            Outcome::Demo => match show_intro(&mut ui, &mut u2_assets::intro::Intro::demonstration(), &intro_texts, g, &mut pictures, &colours, &font, &mut settings)? {
                Outcome::Exit => return Ok(()),
                _ => play = false,
            },
            Outcome::Restart | Outcome::Continue => play = false,
        }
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

/// One ending frame (SPEC §27): destruction on the current map, then the
/// Earth of 2112 (MAPX30) replaces the map cells, then the endless flyover.
fn ending_frame(g: &GameDir, st: &mut PlayState) {
    let Some(mut e) = st.ending.take() else { return };
    e.frame(&mut st.map, &mut st.combat_rng);
    let before = e.text.len();
    if e.stage == u2_assets::ending::Stage::NeedEarth {
        let earth = MapId { group: u2_assets::map::MapGroup::X, number: 30 };
        match g.load_play_map(earth) {
            Ok(AnyMap::World(w)) => {
                st.map.cells = w.cells;
                e.loaded();
            }
            Ok(_) => st.message = format!("{earth} is not a world map"),
            Err(err) => st.message = format!("{earth}: {err}"),
        }
    }
    if e.text.len() > before {
        st.text.text(&e.text.as_bytes()[before..]);
    }
    // Title still carries the lines for automation; the text window is on screen.
    st.message = e.last_lines(5).join(" | ");
    st.ending = Some(e);
}

fn load_place(g: &GameDir, st: &mut PlayState, dest: MapId) {
    match dest.kind() {
        Some(MapKind::Dungeon) | Some(MapKind::Tower) => match g.load_play_map(dest) {
            Ok(AnyMap::Dungeon(d)) => match g.load_play_monsters(dest) {
                Ok(mon) => st.arrive_dungeon(dest, d, mon),
                Err(e) => st.message = format!("{dest}: {e}"),
            },
            Ok(_) => st.message = format!("{dest} is not a dungeon map"),
            Err(e) => st.message = format!("{dest}: {e}"),
        },
        _ => match g.load_play_map(dest) {
            Ok(AnyMap::World(w)) => {
                let mon = match g.load_play_monsters(dest) {
                    Ok(mon) => mon,
                    Err(e) => {
                        st.message = format!("{dest}: {e}");
                        return;
                    }
                };
                let talk = g.load_play_talk(dest).ok();
                st.arrive(dest, w, mon, talk);
            }
            Ok(_) => st.message = format!("{dest} is not a town map"),
            Err(e) => st.message = format!("{dest}: {e}"),
        },
    }
}

/// Q (0x3FC7): "Quit or save game.", then "Only outdoors!" below ground or
/// in a town, else "One moment please!" and the save (0x7D4E). Both paths
/// end the turn (0xC30/0xC33). The 0x401A "Only on foot!" test is dead code
/// (0x4017 jumps over it), so any craft can be saved.
const MSG_QUIT: u16 = 0x3FCA;
const MSG_ONLY_OUTDOORS: u16 = 0x3FE7;
const MSG_ONE_MOMENT: u16 = 0x4036;

/// Write the current outdoor snapshot into `dir` without touching any other
/// folder. Q's official save uses `PLAYER.U2`; F5 / F2 / auto-save use their
/// own slot directories so the live Q file is not overwritten by surprise.
fn write_snapshot(g: &GameDir, st: &PlayState, dir: &std::path::Path) -> Result<(), String> {
    if st.modal_active() {
        return Err("Land before saving; flight/space state is transient, not a PLAYER byte.".into());
    }
    if !st.alive() {
        return Err("Cannot save after death.".into());
    }
    if !st.outdoors() {
        return Err("Only outdoors!".into());
    }
    let mut maps: Vec<_> = st.visited_worlds.iter().map(|(id, map, _)| (*id, map)).collect();
    let mut mons: Vec<_> = st.visited_worlds.iter().map(|(id, _, mon)| (*id, mon)).collect();
    maps.push((st.map_id, &st.map));
    mons.push((st.map_id, &st.monsters));
    let mut player = st.player.clone();
    player.set_map_id(st.map_id).map_err(|e| format!("Save failed: {e}"))?;
    player.set_transport(st.transport);
    g.write_player_to(dir, &player, &maps, &mons).map_err(|e| format!("Save failed: {e}"))?;
    u2_assets::facing::write_to(dir, &st.facing()).map_err(|e| format!("Save failed: {e}"))
}

fn save_game(g: &GameDir, st: &mut PlayState) {
    use u2_assets::items::Out;
    st.printed.push(Out::Msg(MSG_QUIT));
    if !st.outdoors() {
        st.printed.push(Out::Msg(MSG_ONLY_OUTDOORS));
        st.printed.push(Out::Char(0x8D)); // 0xC33 ends the line
        return;
    }
    if st.modal_active() {
        st.message = "Land before saving; flight/space state is transient, not a PLAYER byte.".into();
        return;
    }
    if !st.alive() {
        st.message = "Cannot save after death.".into();
        return;
    }
    st.printed.push(Out::Msg(MSG_ONE_MOMENT));
    st.printed.push(Out::Char(0x8D));
    if let Err(e) = write_snapshot(g, st, &g.player_u2_dir()) {
        st.message = e;
    }
}

fn save_to_slot(g: &GameDir, st: &mut PlayState, slot: Slot) {
    match write_snapshot(g, st, &slots::slot_dir(g, slot)) {
        Ok(()) => st.message = format!("Saved {}", slot.label()),
        Err(e) => st.message = e,
    }
}

fn flush_autosave(g: &GameDir, st: &mut PlayState, enabled: bool) {
    if !st.want_autosave {
        return;
    }
    st.want_autosave = false;
    if !enabled {
        return;
    }
    if write_snapshot(g, st, &slots::slot_dir(g, Slot::Auto)).is_ok() && st.message.is_empty() {
        st.message = "Auto-saved".into();
    }
}

fn travel_era(g: &GameDir, st: &mut PlayState, dest: MapId, landing: (u8, u8)) -> Result<(), String> {
    // Load before modifying the source or charging food. A missing map/MON
    // must not destroy the active door, change phase or discard the cache.
    let (world, monsters) = if let Some((_, map, mon)) = st.visited_worlds.iter().find(|(id, _, _)| *id == dest) {
        (map.clone(), mon.clone())
    } else {
        let AnyMap::World(world) = g.load_play_map(dest).map_err(|e| e.to_string())? else {
            return Err(format!("{dest} is not a planet map"));
        };
        (world, g.load_play_monsters(dest).map_err(|e| e.to_string())?)
    };
    if st.pay_door_food() != TurnResult::Starved {
        st.arrive_era(dest, landing, world, monsters);
        st.want_autosave = true;
    }
    Ok(())
}

/// Landing destinations come from the departure/visited world cache first,
/// then from the files. A failed file load fails closed at the launch spot.
fn land(g: &GameDir, st: &mut PlayState, dest: MapId) -> Result<(), String> {
    let fresh = if st.has_cached_world(dest) {
        None
    } else {
        let AnyMap::World(world) = g.load_play_map(dest).map_err(|e| e.to_string())? else {
            return Err(format!("{dest} is not a planet map"));
        };
        Some((world, g.load_play_monsters(dest).map_err(|e| e.to_string())?))
    };
    st.arrive_space(dest, fresh);
    st.landing_step();
    st.want_autosave = true;
    Ok(())
}

fn apply_result(g: &GameDir, st: &mut PlayState, r: TurnResult) {
    match r {
        TurnResult::NeedLanding { dest } => {
            if let Err(e) = land(g, st, dest) {
                st.abort_landing(e);
                st.finish_turn();
            }
            return;
        }
        TurnResult::NeedPlace { dest } => {
            load_place(g, st, dest);
            st.finish_turn_with_water(false);
            return;
        }
        TurnResult::NeedEra { dest, landing } => {
            if let Err(e) = travel_era(g, st, dest, landing) {
                st.show(format!("Time door failed: {e}"));
                return;
            }
        }
        TurnResult::NeedDirection
        | TurnResult::HelmView
        | TurnResult::Shop { .. }
        | TurnResult::Service { .. }
        | TurnResult::FlightStarted
        | TurnResult::FlightContinuing
        | TurnResult::SpaceStarted
        | TurnResult::SpaceContinuing
        | TurnResult::Won
        | TurnResult::Unsupported => return,
        _ => {}
    }
    st.finish_turn();
}

fn apply_play(spk: &mut audio::Speaker, g: &GameDir, st: &mut PlayState, r: TurnResult) {
    let hit = match r {
        TurnResult::Combat { .. } => Some(true),
        _ => None,
    };
    let era = matches!(r, TurnResult::NeedEra { .. });
    let won = r == TurnResult::Won;
    let before = st.map_id;
    // A direction prompt (F, A, T, U, S, O) waits in 0x2562 silently; its
    // sound plays with the result once the direction is read.
    if r != TurnResult::NeedDirection {
        spk.play_turn(&st.message, hit);
    }
    apply_result(g, st, r);
    if era && st.map_id != before {
        let dest = Track::for_play(st.map_id, st.space.is_some() || st.helm_view.is_some(), st.in_dungeon());
        spk.play_sting(Track::TimeDoor, Some(dest));
    }
    if won {
        spk.play_sting(Track::Victory, Some(Track::Ending));
        spk.play_sfx(u2_assets::sfx::Sfx::Victory);
    }
    for e in st.pending_effects.drain(..) {
        spk.play(e);
    }
}

/// The modal selector gets first refusal on keys, before movement/quit/shop
/// dispatch. Escape is ignored here, as in the original numeric input loop.
fn equipment_digit(key: Keycode) -> Option<u8> {
    match key {
        Keycode::Num0 | Keycode::Kp0 => Some(b'0'),
        Keycode::Num1 | Keycode::Kp1 => Some(b'1'),
        Keycode::Num2 | Keycode::Kp2 => Some(b'2'),
        Keycode::Num3 | Keycode::Kp3 => Some(b'3'),
        Keycode::Num4 | Keycode::Kp4 => Some(b'4'),
        Keycode::Num5 | Keycode::Kp5 => Some(b'5'),
        Keycode::Num6 | Keycode::Kp6 => Some(b'6'),
        Keycode::Num7 | Keycode::Kp7 => Some(b'7'),
        Keycode::Num8 | Keycode::Kp8 => Some(b'8'),
        Keycode::Num9 | Keycode::Kp9 => Some(b'9'),
        _ => None,
    }
}
fn choice_key(k: Keycode) -> Option<ChoiceKey> {
    if let Some(d) = equipment_digit(k) {
        return Some(ChoiceKey::Digit(d));
    }
    match k {
        Keycode::Up => Some(ChoiceKey::Up),
        Keycode::Down => Some(ChoiceKey::Down),
        Keycode::PageUp => Some(ChoiceKey::PageUp),
        Keycode::PageDown => Some(ChoiceKey::PageDown),
        Keycode::Return | Keycode::KpEnter => Some(ChoiceKey::Confirm),
        _ => None,
    }
}

fn complete_equipment(st: &mut PlayState, exe: &Exe, kind: EquipmentKind, key: u8) -> bool {
    let Some(selection) = st.select_equipment(kind, key) else {
        return false;
    };
    let (index, result) = match selection {
        Selection::Equipped(i) => (i, "Ready."),
        Selection::NotOwned(i) => (i, "Not owned!"),
        Selection::AttributeTooLow(i) => (i, if kind == EquipmentKind::Weapon { "Not agile enough to wield!" } else { "Not strong enough to wear!" }),
    };
    st.show(format!("{}: {} -- {result}", kind.label(), kind.name(exe, index)));
    st.finish_turn();
    true
}

fn finish_shop(st: &mut PlayState, exe: &Exe, outcome: ShopOutcome) {
    // Verified retail interactions are overhead commands; they spend no food.
    let _ = st.end_command();
    if let ShopOutcome::Bought(q) = outcome {
        if q.kind == u2_assets::shops::ShopKind::Transport {
            st.transport = u2_assets::rules::TransportKind::Horse;
        }
    }
    st.show(outcome.message(exe));
    st.finish_turn();
}
fn open_shop(st: &mut PlayState, exe: &Exe, rules: ShopRules, kind: u2_assets::shops::ShopKind) -> Option<ShopSession> {
    match ShopSession::new(kind, &st.player, rules) {
        Ok(session) => {
            st.show(session.prompt(exe));
            Some(session)
        }
        Err(outcome) => {
            finish_shop(st, exe, outcome);
            None
        }
    }
}
fn finish_service(st: &mut PlayState, exe: &Exe, outcome: ServiceOutcome) {
    let _ = st.end_command();
    st.show(outcome.message_for_window(exe));
    st.finish_turn();
}
fn open_service(st: &mut PlayState, exe: &Exe, rules: ServiceRules, kind: ServiceKind) -> Option<ServiceSession> {
    match ServiceSession::new(kind, &mut st.player, st.map_id, rules, st.talk.as_ref()) {
        Ok(session) => {
            st.show(session.prompt());
            Some(session)
        }
        Err(outcome) => {
            finish_service(st, exe, outcome);
            None
        }
    }
}

fn direction_key(k: Keycode, _pending: bool) -> Option<(i32, i32)> {
    match k {
        Keycode::Left | Keycode::Num4 | Keycode::Kp4 => Some((-1, 0)),
        Keycode::Right | Keycode::Num6 | Keycode::Kp6 => Some((1, 0)),
        Keycode::Up | Keycode::Num8 | Keycode::Kp8 => Some((0, -1)),
        Keycode::Down | Keycode::Num2 | Keycode::Kp2 => Some((0, 1)),
        _ => None,
    }
}
fn shop_key(key: Keycode) -> u8 {
    equipment_digit(key).unwrap_or(if key == Keycode::Y { b'Y' } else { 0 })
}

/// Flight is modal; only headings and L affect it. All other keys become the
/// original ignored-key poll, which still moves along the previous heading.
fn flight_input(k: Keycode) -> u2_assets::flight::FlightInput {
    use u2_assets::flight::{FlightInput, Heading};
    if k == Keycode::L {
        return FlightInput::Land;
    }
    match direction_key(k, false) {
        Some((0, -1)) => FlightInput::Heading(Heading::North),
        Some((0, 1)) => FlightInput::Heading(Heading::South),
        Some((1, 0)) => FlightInput::Heading(Heading::East),
        Some((-1, 0)) => FlightInput::Heading(Heading::West),
        _ => FlightInput::Continue,
    }
}

/// Space keys after the original's own translation: arrow keys only change
/// the view; letters are case-insensitive; keypad digits count as digits.
fn space_key(k: Keycode) -> u2_assets::rocket::SpaceKey {
    use u2_assets::rocket::SpaceKey;
    match k {
        Keycode::Left => SpaceKey::Left,
        Keycode::Right => SpaceKey::Right,
        Keycode::Up => SpaceKey::Climb,
        Keycode::Down => SpaceKey::Dive,
        Keycode::H => SpaceKey::Hyperwarp,
        Keycode::L => SpaceKey::Land,
        _ => equipment_digit(k).map_or(SpaceKey::Other, |d| SpaceKey::Digit(d - b'0')),
    }
}

/// Starfield (SPEC §21): 256×128 field at (16,16) in the 320×160 play window,
/// one-pixel stars in the driver's four colours, ship plus in the ship colour.
fn render_space(space: &u2_assets::rocket::Space, colours: ([u8; 4], u8), palette: &[[u8; 3]; 16], w: usize, h: usize) -> Vec<u8> {
    let frame = u2_assets::rocket::render_starfield(&space.stars, &colours.0, colours.1);
    let mut out = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let v = frame[(y * 160 / h) * 320 + x * 320 / w] as usize;
            out[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&palette[v & 15]);
        }
    }
    out
}

/// Display text for drained inline EXE messages; the death line follows the
/// character name as in the original.
/// The helm view (SPEC §24): 320×160 driver pixels, scaled to the frame.
/// The dungeon window (SPEC §25): the driver's plots at (16,16) in colour
/// 15 and the monster picture as 4x4 blocks, on the 320x200 screen.
fn crawl_frame(view: Option<&u2_assets::crawl::TurnOut>, tables: Option<&u2_assets::crawl::Tables>, palette: &[[u8; 3]; 16], w: usize, h: usize) -> Vec<u8> {
    // Lines are plotted at (16,16) in the 320×160 map band (SPEC §25), not
    // in a 320×200 buffer that is then squashed into 160 rows.
    const SW: usize = 320;
    const SH: usize = 160;
    let mut frame = vec![0u8; SW * SH];
    let mut put = |x: usize, y: usize, c: u8| {
        if x < SW && y < SH {
            frame[y * SW + x] = c;
        }
    };
    if let Some(view) = view {
        for &(x, y) in &view.plots {
            put(16 + x as usize, 16 + y as usize, 15);
        }
        if let Some(t) = tables {
            for &(code, di, _) in &view.driver {
                if code != u2_assets::crawl::drv::MONSTER {
                    continue;
                }
                for &(x, y, c) in t.monster.get(di as usize).map(Vec::as_slice).unwrap_or(&[]) {
                    let colour = t.monster_colours[c as usize & 7];
                    for by in 0..4 {
                        for bx in 0..4 {
                            put(16 + 4 * x as usize + bx, 16 + 4 * y as usize + by, colour);
                        }
                    }
                }
            }
        }
    }
    let mut out = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let v = frame[(y * SH / h) * SW + x * SW / w] as usize;
            out[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&palette[v & 15]);
        }
    }
    out
}

/// The Z)tats text screen (SPEC §28) as RGB at w×h (320×200 is exact).
/// The text attributes' colours when the driver table is not at hand.
const DEFAULT_TEXT_COLOURS: [u8; 8] = [11, 13, 15, 13, 12, 12, 9, 15];

fn text_frame(ops: &[u2_assets::text::TextOp], colours: &[u8; 8], font: &u2_assets::font8x8::Font, palette: &[[u8; 3]; 16], w: usize, h: usize) -> Vec<u8> {
    let frame = u2_assets::text::render_with(ops, colours, font);
    let mut out = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let v = frame[(y * 200 / h) * 320 + x * 320 / w] as usize;
            out[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&palette[v & 15]);
        }
    }
    out
}

/// Place the 320×160 (or current) map in the top of a 320×200 framebuffer
/// and blit the original text window (rows 20..=24) into the bottom 40 pixels.
fn with_text_band(
    map_rgb: &[u8],
    map_w: usize,
    map_h: usize,
    fb_w: usize,
    fb_h: usize,
    ops: &[u2_assets::text::TextOp],
    colours: &[u8; 8],
    font: &u2_assets::font8x8::Font,
    palette: &[[u8; 3]; 16],
) -> Vec<u8> {
    let mut out = vec![0u8; fb_w * fb_h * 3];
    let copy_h = map_h.min(fb_h);
    let copy_w = map_w.min(fb_w);
    for y in 0..copy_h {
        let s = y * map_w * 3;
        let d = y * fb_w * 3;
        out[d..d + copy_w * 3].copy_from_slice(&map_rgb[s..s + copy_w * 3]);
    }
    if !ops.is_empty() && fb_w == 320 && fb_h >= 200 {
        let text = text_frame(ops, colours, font, palette, 320, 200);
        let band = 40;
        let src = 160 * 320 * 3;
        let dst = (fb_h - band) * fb_w * 3;
        out[dst..dst + band * 320 * 3].copy_from_slice(&text[src..src + band * 320 * 3]);
    }
    out
}

fn helm_view_frame(plots: &[(u8, u8, u8)], colours: Option<&[u8; 11]>, palette: &[[u8; 3]; 16], w: usize, h: usize) -> Vec<u8> {
    use u2_assets::items::{view_frame, VIEW_HEIGHT, VIEW_WIDTH};
    let frame = colours.map(|c| view_frame(c, plots)).unwrap_or_else(|| vec![0; VIEW_WIDTH * VIEW_HEIGHT]);
    let mut out = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let v = frame[(y * VIEW_HEIGHT / h) * VIEW_WIDTH + x * VIEW_WIDTH / w] as usize;
            out[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&palette[v & 15]);
        }
    }
    out
}

/// Item-command output (SPEC §24) is one printed stream: strings and
/// echoed characters run together; CR (0x0D/0x8D) ends the line.
fn drain_printed(st: &mut PlayState, exe: &Exe, log: &mut std::collections::VecDeque<String>, open: &mut bool) {
    if st.printed.is_empty() {
        return;
    }
    let mut bytes = Vec::new();
    for o in std::mem::take(&mut st.printed) {
        match o {
            u2_assets::items::Out::Msg(m) => bytes.extend(exe.bytes_at(m as usize)),
            u2_assets::items::Out::Char(c) => bytes.push(c),
        }
    }
    // Dungeon letters (and the 0x29C0 loop) emit "Cmd: " in the printed
    // stream; the host already drew that prompt while idle. Skip a leading
    // duplicate so the line does not read "Cmd: Cmd: Ignite Torch".
    let bytes = if bytes.starts_with(b"Cmd: ") && st.text.current_line() == b"Cmd: " { bytes[5..].to_vec() } else { bytes };
    if !bytes.is_empty() {
        st.text.text(&bytes);
    }
    for b in bytes {
        match b & 0x7F {
            0x0D => *open = false,
            0x08 => {
                if *open {
                    if let Some(l) = log.back_mut() {
                        l.pop();
                    }
                }
            }
            c @ 0x20..=0x7E => {
                if !*open || log.is_empty() {
                    log.push_back(String::new());
                    *open = true;
                }
                if let Some(l) = log.back_mut() {
                    l.push(c as char);
                }
            }
            _ => {}
        }
    }
    while log.len() > 4 {
        log.pop_front();
    }
    st.message = log.iter().cloned().collect::<Vec<_>>().join(" | ");
}

fn drain_exe_messages(st: &mut PlayState, exe: &Exe, log: &mut std::collections::VecDeque<String>, open: &mut bool) {
    drain_printed(st, exe, log, open);
    if st.exe_messages.is_empty() {
        return;
    }
    *open = false;
    let mut previous = None;
    for m in std::mem::take(&mut st.exe_messages) {
        let text = exe.inline_message(m);
        let text = if m == u2_assets::rocket::msg::IS_DEAD { format!("{}{}", st.player.name(), exe.s(m as usize).trim_end()) } else { text };
        // The starfield starts with a fresh message window. Launch headings
        // ("Launch--Rocket", "Prepare for launch!") were printed on the
        // overhead view; DOSBox-X warp/orbit screens show "Hyperwarp
        // engaged!" as the first line (2026-11-20 pixel-diff).
        if m == u2_assets::rocket::msg::ENGAGED {
            st.text.clear_message_window();
            log.clear();
            *open = false;
        }
        // The orbit line and its planet name are one printed sentence.
        if previous == Some(u2_assets::rocket::msg::ORBITING) {
            if let Some(last) = log.back_mut() {
                last.push(' ');
                last.push_str(&text);
            }
            if !text.is_empty() {
                st.text.text(b" ");
                st.text.text(text.as_bytes());
            }
        } else if !text.is_empty() {
            log.push_back(text.clone());
            if st.text.col != st.text.left {
                st.text.text(&[0x0D]);
            }
            st.text.text(text.as_bytes());
        }
        previous = Some(m);
    }
    while log.len() > 4 {
        log.pop_front();
    }
    st.message = log.iter().cloned().collect::<Vec<_>>().join(" | ");
}

/// Opt-in observation for automated play (U2_OBSERVE=<file>): the state the
/// screen shows, written as one JSON object whenever it changes. Read-only:
/// it never alters play and adds no command.
struct Observer {
    path: Option<std::path::PathBuf>,
    last: u64,
    seq: u64,
}
impl Observer {
    fn from_env() -> Self {
        Observer { path: std::env::var_os("U2_OBSERVE").map(Into::into), last: 0, seq: 0 }
    }
    fn write(&mut self, st: &PlayState, modal: &str) {
        let Some(path) = self.path.as_ref() else { return };
        use std::fmt::Write as _;
        use std::hash::{Hash, Hasher};
        let hex = |b: &[u8]| {
            b.iter().fold(String::with_capacity(b.len() * 2), |mut s, x| {
                let _ = write!(s, "{x:02x}");
                s
            })
        };
        let crawl = match st.crawl.as_ref() {
            Some(c) => format!(
                "{{\"x\":{},\"y\":{},\"dx\":{},\"dy\":{},\"level\":{},\"light\":{},\"map_type\":{},\"cells\":\"{}\",\"mons\":\"{}\"}}",
                c.x,
                c.y,
                c.dx,
                c.dy,
                c.level,
                c.light,
                c.map_type,
                hex(&c.cells),
                hex(&c.mons)
            ),
            None => "null".into(),
        };
        let ending = match st.ending.as_ref().map(|e| &e.stage) {
            Some(u2_assets::ending::Stage::Destroy { done }) => format!("\"destroy {done}\""),
            Some(u2_assets::ending::Stage::NeedEarth) => "\"earth\"".into(),
            Some(u2_assets::ending::Stage::Flyover { x, y }) => format!("\"flyover {x} {y}\""),
            None => "null".into(),
        };
        let status = &st.combat_status;
        let body = format!(
            "\"turns\":{},\"map\":\"{}\",\"transport\":\"{:?}\",\"alive\":{},\"pending\":{},\"modal\":\"{}\",\"message\":{:?},\"status\":[{},{},{},{}],\"player\":\"{}\",\"monsters\":\"{}\",\"cells\":\"{}\",\"crawl\":{},\"ending\":{}",
            st.turns,
            st.map_id,
            st.transport,
            st.alive(),
            st.pending.is_some(),
            modal,
            st.message,
            status.freeze,
            status.legs,
            status.arms,
            status.sleep,
            hex(&st.player.raw),
            hex(&st.monsters.raw),
            hex(&st.map.cells),
            crawl,
            ending
        );
        let mut h = std::collections::hash_map::DefaultHasher::new();
        body.hash(&mut h);
        let digest = h.finish();
        if digest == self.last {
            return;
        }
        self.last = digest;
        self.seq += 1;
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, format!("{{\"seq\":{},{body}}}\n", self.seq)).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// How a space frame's wait is classed for the speed options: steering
/// (it reads keys) is a poll, the launch and hyperwarp passages are
/// text-and-animation waits.
fn space_wait(st: &PlayState) -> Wait {
    if st.space.as_ref().is_some_and(|s| s.reads_key()) {
        Wait::Poll
    } else {
        Wait::Message
    }
}

/// The ending's destruction is a text-and-animation wait; the endless
/// flyover is paced like plane flight.
fn ending_wait(st: &PlayState) -> Wait {
    match st.ending.as_ref().map(|e| &e.stage) {
        Some(u2_assets::ending::Stage::Flyover { .. }) => Wait::Poll,
        _ => Wait::Message,
    }
}

/// Frames run back to back in one host pass when a wait is scaled to zero
/// (message delay None); with any non-zero period exactly one runs, as the
/// original pacing has it.
const ZERO_WAIT_BATCH: u32 = 32;

fn run_outdoor(g: &GameDir, a: &Args, mut player: PlayerRecord, ui: &mut Ui, settings: &mut Settings) -> Result<PlayEnd, String> {
    // Game start (0x09E6): a zero calibration word becomes 0x00FF.
    if player.byte(0x3E) == 0 && player.byte(0x3F) == 0 {
        player.set_byte(0x3E, 0xFF);
    }
    let mut mode = settings.video;
    let mut tiles = g.load_tiles(mode).map_err(|e| e.to_string())?;
    let exe = g.load_exe().map_err(|e| e.to_string())?;
    let door_table = exe.time_doors().map_err(|e| e.to_string())?;
    let combat_rules = exe.overhead_combat().map_err(|e| e.to_string())?;
    let shop_rules = exe.shop_rules().map_err(|e| e.to_string())?;
    let service_rules = exe.service_rules(g.hotel_selection().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let space_rules = exe.space_rules().map_err(|e| e.to_string())?;
    let cadence = g.cadence().map_err(|e| e.to_string())?;
    // V's map view is drawn by the owned display driver's function 0x21.
    let view_colours = g.display_driver().ok().and_then(|d| u2_assets::items::view_colours(&d));
    let map_id = pick_planet(g, a.map.as_deref(), &player)?;
    let AnyMap::World(world) = g.load_play_map(map_id).map_err(|e| e.to_string())? else {
        return Err(format!("{map_id} is not a planet map"));
    };
    let mon = g.load_play_monsters(map_id).map_err(|e| e.to_string())?;
    let mut st = PlayState::new(player, world, map_id);
    st.monsters = mon;
    st.apply_facing(u2_assets::facing::load_from(&g.player_u2_dir()));
    // First-person view: EXE perspective tables, MONSTERS and the owned
    // driver's monster offsets and colours (SPEC §25).
    st.crawl_tables = u2_assets::crawl::Tables::from_exe(exe.raw()).map(|t| match (g.read("MONSTERS"), g.display_driver()) {
        (Ok(m), Ok(d)) => t.with_monster(&m, &d),
        _ => t,
    });
    st.enable_time_doors(door_table).map_err(|e| e.to_string())?;
    st.combat_rules = Some(combat_rules);
    st.space_rules = Some(space_rules);
    if let Some((x, y)) = a.start {
        st.player.set_pos(x.clamp(0, 63) as u8, y.clamp(0, 63) as u8);
    }
    let mut palette = palette_for(mode);
    let (tw, th) = (tiles.width, tiles.height);
    let (map_w, map_h) = ((a.cols * tw) as u32, (a.rows * th) as u32);
    let (fb_w, fb_h) = (map_w, map_h + 40);

    let title = "ultima2-engine";
    let Ui { canvas, events, speaker, .. } = ui;
    let tc = canvas.texture_creator();
    let mut slot: PresentSlot = None;
    let mut shop: Option<ShopSession> = None;
    let mut service: Option<ServiceSession> = None;
    let mut equipment: Option<EquipmentKind> = None;
    let mut choice: Option<ChoiceMenu> = None;
    let mut yelling = false;
    let mut dir_deadline: Option<std::time::Instant> = None;
    let mut ztats_screen: Option<u2_assets::aids::ZtatsView> = None;
    let text_colours = g.display_driver().ok().and_then(|d| u2_assets::text::text_colours(&d)).unwrap_or(DEFAULT_TEXT_COLOURS);
    let space_colours = g.display_driver().ok().and_then(|d| u2_assets::rocket::space_colours(&d)).unwrap_or((u2_assets::rocket::DEFAULT_STAR_COLOURS, u2_assets::rocket::DEFAULT_SHIP_COLOUR));
    let font = g.load_user_font().map_err(|e| e.to_string())?.unwrap_or(u2_assets::font8x8::FONT8X8);

    let mut flight_keys = std::collections::VecDeque::new();
    let mut next_flight_poll = std::time::Instant::now();
    // Original pacing (SPEC §22): a plane poll renders then waits three BIOS
    // ticks unless a key is waiting; U2.CFG can disable the clock wait.
    let flight_pace = cadence.render_poll();
    let space_pace = cadence.space_frame();
    // Keys typed during space/landing stay in a 15-key BIOS-style buffer.
    let mut space_keys: std::collections::VecDeque<u2_assets::rocket::SpaceKey> = std::collections::VecDeque::new();
    let mut next_space_poll = std::time::Instant::now();
    // Water at the Cmd: prompt (and other 0x4B02 map frames) advances one
    // 4-row step per render wait (three BIOS ticks with clock sync).
    let mut next_water_poll = std::time::Instant::now() + settings.qol.scaled(flight_pace.period, Wait::Poll);
    let mut was_landing = false;
    let mut log = std::collections::VecDeque::new();
    let mut line_open = false;
    let mut cmd_prompted = false;
    let mut last_plane_tick = std::time::Instant::now();
    let mut observer = Observer::from_env();
    // The options menu (F1): open over the game, which waits meanwhile.
    let mut menu: Option<OptionsMenu> = None;
    let mut menu_opened = std::time::Instant::now();
    let mut aid: Option<enh::Aid> = None;
    let mut msg_log = MsgLog::default();
    let mut seen = u2_assets::aids::SeenMaps::default();
    let mut held_dir: Option<enh::RepeatState> = None;
    apply_sound(speaker, &settings.qol);
    speaker.set_interactive(a.screenshot.is_none());
    let mut sfx_snap: Option<u2_assets::sfx::Snap> = None;
    loop {
        let paused = menu.is_some() || aid.is_some();
        pulse_music(speaker, &settings.qol, play_track(&st), paused);
        // The engine options the game honours (docs/ENHANCEMENTS.md).
        let q = settings.qol;
        // Idle water (SPEC §3): while the overhead or town map is shown,
        // rotate tile 0 up four rows once per 0x4B02 wait. F1, Ztats, the
        // helm view, space and dungeons do not animate it. Turbo (Wait::Poll)
        // shortens the period; the default is the original three BIOS ticks.
        if !paused && ztats_screen.is_none() && st.helm_view.is_none() && st.space.is_none() && !st.in_dungeon() {
            let now = std::time::Instant::now();
            if now >= next_water_poll {
                st.advance_water();
                let period = q.scaled(flight_pace.period, Wait::Poll);
                next_water_poll = now + period;
            }
        }
        st.god_mode = q.god_mode;
        st.food.mode = q.food_use;
        st.thief_steal = q.thief_steal;
        st.vehicle_facing = q.vehicle_facing && a.screenshot.is_none();
        // The enhanced sounds for what the game did since the last look (the
        // original is silent for them; nothing here runs unless Sound is Enhanced).
        if q.sound == SoundMode::Enhanced {
            for m in &st.exe_messages {
                if let Some(s) = u2_assets::sfx::for_exe_message(*m) {
                    speaker.play_sfx(s);
                }
            }
            let now = u2_assets::sfx::Snap::of(&st);
            if let Some(prev) = &sfx_snap {
                for s in u2_assets::sfx::events(prev, &now, q.footsteps) {
                    speaker.play_sfx(s);
                }
            }
            sfx_snap = Some(now);
        } else {
            sfx_snap = None;
        }
        drain_exe_messages(&mut st, &exe, &mut log, &mut line_open);
        if st.play_line_done && st.pending.is_none() && st.ending.is_none() {
            if st.text.col != st.text.left {
                st.text.text(&[0x0D]);
            }
            st.play_line_done = false;
            cmd_prompted = false;
        }
        let play_idle = !paused
            && ztats_screen.is_none()
            && shop.is_none()
            && service.is_none()
            && equipment.is_none()
            && !yelling
            && st.helm_view.is_none()
            && st.flight.is_none()
            && st.space.is_none()
            && st.landing.is_none()
            && st.ending.is_none()
            && st.pending.is_none()
            && st.alive();
        if play_idle && !cmd_prompted {
            st.text.text(b"Cmd: ");
            // Do not clear st.message here: the window title (and the
            // playtest harness) still carries the finished command until
            // the next show(). try_move clears before a new direction echo.
            cmd_prompted = true;
        }
        // 0x0AE3: after 256 key polls in the command wait, a plane (DS:0x13 =
        // 0x26) plays 0x60C7 (phrase 0), then the frame render and the usual
        // delays. The host plays that tick once per render-poll period.
        if play_idle && st.transport == u2_assets::rules::TransportKind::Plane {
            let now = std::time::Instant::now();
            let period = q.scaled(flight_pace.period, Wait::Poll);
            if now >= last_plane_tick + period {
                speaker.play(u2_assets::speaker::Effect::Phrase0);
                last_plane_tick = now;
            }
        }
        st.text.compact();
        let modal = if menu.is_some() {
            "options"
        } else if aid.is_some() {
            "aid"
        } else if ztats_screen.is_some() {
            "ztats"
        } else if shop.is_some() {
            "shop"
        } else if service.is_some() {
            "service"
        } else if equipment.is_some() {
            "equipment"
        } else if yelling {
            "yell"
        } else if st.helm_view.is_some() {
            "view"
        } else if st.flight.is_some() {
            "flight"
        } else if st.space.is_some() {
            "space"
        } else if st.landing.is_some() {
            "landing"
        } else if st.ending.is_some() {
            "ending"
        } else {
            "none"
        };
        observer.write(&st, modal);
        let (fb_left, fb_top, fb) = if let Some(plots) = st.helm_view.as_ref() {
            (0, 0, helm_view_frame(plots, view_colours.as_ref(), &palette, map_w as usize, map_h as usize))
        } else if let Some(space) = st.space.as_ref() {
            (0, 0, render_space(space, space_colours, &palette, map_w as usize, map_h as usize))
        } else if st.in_dungeon() {
            (0, 0, crawl_frame(st.crawl_view.as_ref(), st.crawl_tables.as_ref(), &palette, map_w as usize, map_h as usize))
        } else if let Some(u2_assets::ending::Stage::Flyover { x, y }) = st.ending.as_ref().map(|e| e.stage.clone()) {
            // SPEC §27: the flyover renders MAPX30 as a wrapping world (DS 0x12 =
            // 0xFF) with the rocket (DS 0x13 = 0x28) at the centre.
            let mut view = st.map.clone();
            for ry in 0..64usize {
                for rx in 0..64usize {
                    view.cells[ry * 64 + rx] = st.map.cells[((ry + y as usize + 32) & 63) * 64 + ((rx + x as usize + 32) & 63)];
                }
            }
            let wrap = true;
            let (left, top) = u2_assets::render::play_view_origin(32, 32, a.cols, a.rows, wrap, view.width, view.height);
            let mut fb = u2_assets::render::render_world_ex(&view, &tiles, &palette, left, top, a.cols, a.rows, wrap, st.water_scroll, None, None);
            u2_assets::render::overlay_tile_ex(&mut fb, view.width, view.height, &tiles, &palette, left, top, a.cols, a.rows, 32, 32, (u2_assets::ending::ACTOR / 2) as usize, wrap);
            (left, top, fb)
        } else {
            // 0x5AB1 wraps only when DS:0x12 is 0xFF (planet maps, ones digit 0).
            let wrap = st.map_id.number % 10 == 0;
            let (left, top) = u2_assets::render::play_view_origin(st.player.x(), st.player.y(), a.cols, a.rows, wrap, st.map.width, st.map.height);
            let fill = if wrap { None } else { Some(u2_assets::render::TOWN_FILL_TILE) };
            let phases = st.prepare_water_phases(left, top, a.cols, a.rows, wrap, st.map.width, st.map.height);
            let mut fb = u2_assets::render::render_world_ex(&st.map, &tiles, &palette, left, top, a.cols, a.rows, wrap, st.water_scroll, fill, Some(&phases));
            u2_assets::render::overlay_tile_ex(
                &mut fb,
                st.map.width,
                st.map.height,
                &tiles,
                &palette,
                left,
                top,
                a.cols,
                a.rows,
                st.player.x() as isize,
                st.player.y() as isize,
                st.actor_tile() as usize,
                wrap,
            );
            if st.vehicle_facing {
                let at = st.actor_tile();
                if st.craft_flip(at, st.player.x(), st.player.y(), true, false) {
                    u2_assets::render::overlay_tile_flip(
                        &mut fb,
                        st.map.width,
                        st.map.height,
                        &tiles,
                        &palette,
                        left,
                        top,
                        a.cols,
                        a.rows,
                        st.player.x() as isize,
                        st.player.y() as isize,
                        at as usize,
                        wrap,
                        true,
                    );
                }
                for (x, y) in st.parked_on_this_map() {
                    let t = st.map.tile_at(x as usize, y as usize);
                    if st.craft_flip(t, x, y, false, false) {
                        u2_assets::render::overlay_tile_flip(&mut fb, st.map.width, st.map.height, &tiles, &palette, left, top, a.cols, a.rows, x as isize, y as isize, t as usize, wrap, true);
                    }
                }
            }
            (left, top, fb)
        };
        if !st.in_dungeon() && st.space.is_none() && st.helm_view.is_none() && st.ending.is_none() {
            seen.mark_world_view(st.map_id, fb_left as u8, fb_top as u8, a.cols as u8, a.rows as u8);
        }
        if let Some(c) = st.crawl.as_ref() {
            seen.mark_dungeon(st.map_id, c);
        }
        enh::ingest_log(&mut msg_log, settings.qol.log, &st.text);
        if settings.qol.hints {
            if let Some(h) = enh::hint_for(st.pending) {
                if !st.message.contains(h) && !st.message.is_empty() {
                    st.message.push_str(h);
                }
            }
        }
        let mut band_ops = st.text.ops.clone();
        if st.ending.is_none() && st.helm_view.is_none() && menu.is_none() && aid.is_none() && ztats_screen.is_none() {
            let p = &st.player;
            if let Some(space) = st.space.as_ref() {
                band_ops.extend(u2_assets::text::space_status_ops(p.byte(u2_assets::save::off::ITEMS + 15), space.coords));
            } else {
                let pair = |o| [p.byte(o), p.byte(o + 1)];
                band_ops.extend(u2_assets::text::status_ops(
                    pair(u2_assets::save::off::HITS),
                    pair(u2_assets::save::off::FOOD),
                    pair(u2_assets::save::off::EXP),
                    pair(u2_assets::save::off::GOLD),
                    mode != VideoMode::Cga,
                ));
            }
        }
        let original_text_pal = if mode == VideoMode::Cga { EGA_PALETTE } else { palette };
        let text_pal = if a.screenshot.is_some() { original_text_pal } else { u2_assets::readable::palette_for_text(mode == VideoMode::Cga) };
        let fb = with_text_band(&fb, map_w as usize, map_h as usize, fb_w as usize, fb_h as usize, &band_ops, &text_colours, &font, &original_text_pal);
        if let Some(m) = menu.as_ref() {
            present_text_ops(canvas, &tc, &mut slot, &m.draw(), &text_colours, &text_pal, &font, None, a.screenshot.is_some(), &settings.qol, settings.pack.as_ref())?;
        } else if let Some(kind) = aid.as_ref() {
            if u2_assets::readable::active(a.screenshot.is_some()) {
                present_aid_readable(canvas, &tc, &mut slot, kind, &st, g, &msg_log, &seen, &settings.bindings, &text_colours, &text_pal, &settings.qol)?;
            } else {
                let frame = aid_frame(kind, &st, g, &msg_log, &seen, &settings.bindings, &text_colours, &font);
                present_enhanced(canvas, &tc, &mut slot, &frame, 320, 200, &settings.qol, settings.pack.as_ref())?;
            }
        } else if let Some(view) = ztats_screen.as_ref() {
            present_text_ops(canvas, &tc, &mut slot, view.ops(), &text_colours, &text_pal, &font, None, a.screenshot.is_some(), &settings.qol, settings.pack.as_ref())?;
        } else {
            let (mut pw, mut ph, mut frame) = if settings.qol.tileset == Tileset::Enhanced {
                if let Some(pack) = settings.pack.as_ref() {
                    let k = pack.scale() as u32;
                    (fb_w * k, fb_h * k, enhance_play_frame(pack, &fb, fb_w as usize, fb_h as usize, &st, a.cols, a.rows, fb_left, fb_top))
                } else {
                    (fb_w, fb_h, fb.clone())
                }
            } else {
                (fb_w, fb_h, fb.clone())
            };
            // Readable unscii-8 on the message band in every video mode;
            // --screenshot keeps the original 8×8 band.
            if u2_assets::readable::active(a.screenshot.is_some()) {
                let (w, h, out) = u2_assets::readable::apply(&frame, pw as usize, ph as usize, &band_ops, &text_colours, &text_pal);
                pw = w;
                ph = h;
                frame = out;
                if let Some(menu) = choice.as_ref() {
                    let (_, _, out) = u2_assets::readable::apply_full(&frame, pw as usize, ph as usize, &menu.draw(), &text_colours, &text_pal);
                    frame = out;
                }
            }
            blit_smoothed(canvas, &tc, &mut slot, &frame, pw, ph, &settings.qol)?;
        }
        if let Some(path) = &a.screenshot {
            let (w, h) = canvas.output_size()?;
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGB24).unwrap_or_else(|_| Vec::new());
            if pixels.len() == (w * h * 3) as usize {
                write_png(path, w, h, &pixels)?;
            } else {
                write_png(path, fb_w, fb_h, &fb)?;
            }
            println!("saved screenshot to {}", path.display());
            settings.keep_window_on(canvas.window());
            return Ok(PlayEnd::Quit);
        }
        flush_autosave(g, &mut st, settings.qol.auto_save);
        canvas.present();
        let era = if let Some(space) = st.space.as_ref() {
            let fuel = st.player.item(15);
            format!("Fuel:{fuel} Xeno:{} Yako:{} Zabo:{}", space.coords[0], space.coords[1], space.coords[2])
        } else {
            exe.era_label(st.map_id.tens())
        };
        let place = match st.crawl.as_ref() {
            Some(c) => {
                let facing = match (c.dx, c.dy) {
                    (0, 0xFF) => "N",
                    (0, 1) => "S",
                    (1, 0) => "E",
                    _ => "W",
                };
                format!("{} L{} ({},{}) {facing} Torch:{}", st.map_id, c.level, c.x, c.y, c.light)
            }
            None => format!("{} ({},{})", st.map_id, st.player.x(), st.player.y()),
        };
        let status = format!("{title}  {}  Hits:{} Food:{} Gold:{}  {place}  {}  {}", st.player.name(), st.player.hits(), st.player.food(), st.player.gold(), era, st.message);
        // Packaged SDL/X11 builds were observed to keep a stale title when it
        // contains non-ASCII text, so the status line is kept ASCII.
        let status = if menu.is_some() {
            format!("{title}  Options (F1)  the game is paused")
        } else if aid.is_some() {
            format!("{title}  the game is paused")
        } else {
            status
        };
        let status: String = status.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
        canvas.window_mut().set_title(&status).map_err(|e| e.to_string())?;

        if !paused && st.in_dungeon() && st.alive() && st.combat_status.sleep != 0 {
            // 0x29C0: asleep below ground, each loop prints the Z line and
            // runs the dungeon phase without reading a key.
            std::thread::sleep(q.scaled(Duration::from_millis(16), Wait::Message));
            let r = st.crawl_key(u2_assets::crawl::Key::Pass);
            apply_play(speaker, g, &mut st, r);
            continue;
        }
        if !paused && !st.modal_active() && st.alive() && st.combat_status.sleep != 0 {
            st.pending = None;
            st.movement_phase = false;
            st.show("Asleep");
            st.finish_turn();
            continue;
        }
        if !paused && st.pending.is_some() && st.alive() && !st.modal_active() {
            let now = std::time::Instant::now();
            let deadline = *dir_deadline.get_or_insert(now + cadence.direction_timeout());
            if now >= deadline {
                let r = st.direction_timeout();
                apply_play(speaker, g, &mut st, r);
                dir_deadline = None;
            }
        } else if st.pending.is_none() {
            dir_deadline = None;
        }
        let mut evs: Vec<_> = events.poll_iter().collect();
        if settings.qol.gamepad {
            let mut more = Vec::new();
            for ev in &evs {
                if let Event::ControllerButtonDown { button, .. } = ev {
                    if let Some(k) = pad_keycode(*button) {
                        more.push(Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(k), scancode: None, keymod: Mod::NOMOD, repeat: false });
                    }
                }
            }
            evs.extend(more);
        }
        for ev in evs {
            if is_window_change(&ev) {
                settings.note_window_on(canvas.window());
                continue;
            }
            match ev {
                Event::Quit { .. } => {
                    if settings.qol.confirm_quit && !matches!(aid, Some(enh::Aid::ConfirmQuit)) {
                        aid = Some(enh::Aid::ConfirmQuit);
                        if menu.is_none() {
                            menu_opened = std::time::Instant::now();
                        }
                        continue;
                    }
                    settings.keep_window_on(canvas.window());
                    return Ok(PlayEnd::Quit);
                }
                Event::Window { win_event: WindowEvent::FocusLost, .. } => {
                    if aid.is_none() && menu.is_none() {
                        aid = Some(enh::Aid::FocusPause);
                        menu_opened = std::time::Instant::now();
                    }
                }
                Event::KeyUp { keycode: Some(k), .. } => {
                    if held_dir.as_ref().is_some_and(|h| h.key == k) {
                        held_dir = None;
                    }
                }
                Event::KeyDown { keycode: Some(k), keymod, .. } if alt_enter(k, keymod) => settings.toggle_fullscreen_on(canvas),
                Event::KeyDown { keycode: Some(k), .. } if menu.is_some() => {
                    let old = settings.video;
                    match menu_event(menu.as_mut().expect("open"), settings, k) {
                        MenuFlow::Close => {
                            menu = None;
                            // Timed waits resume with the time they had left.
                            let paused = menu_opened.elapsed();
                            next_flight_poll += paused;
                            next_space_poll += paused;
                            next_water_poll += paused;
                        }
                        MenuFlow::Rebind => {
                            menu = None;
                            aid = Some(enh::Aid::Rebind { cursor: 0, listening: false });
                            // Stay paused; timers are credited when the last overlay closes.
                        }
                        MenuFlow::Stay => {}
                    }
                    apply_sound(speaker, &settings.qol);
                    if settings.video != old {
                        if let Ok(set) = g.load_tiles(settings.video) {
                            tiles = set;
                            mode = settings.video;
                            palette = palette_for(mode);
                        }
                    }
                    settings.apply_window_on(canvas);
                }
                Event::KeyDown { keycode: Some(k), .. } if aid.is_some() => match handle_aid_key(&mut aid, k, &mut *settings, &mut st, g, &mut msg_log) {
                    AidResult::Open => {}
                    AidResult::Closed => credit_pause(menu_opened, &mut next_flight_poll, &mut next_space_poll, &mut next_water_poll),
                    AidResult::Reload => {
                        settings.keep_window_on(canvas.window());
                        return Ok(PlayEnd::Reload);
                    }
                    AidResult::Quit => {
                        settings.keep_window_on(canvas.window());
                        return Ok(PlayEnd::Quit);
                    }
                },
                // F1, F4 and Alt+Enter are the engine's: the original never
                // reads a function key, so no game key or prompt is affected.
                Event::KeyDown { keycode: Some(Keycode::F1), .. } => {
                    menu = Some(settings.open_menu());
                    menu_opened = std::time::Instant::now();
                }
                Event::KeyDown { keycode: Some(Keycode::F4), .. } => st.message = settings.toggle_turbo().into(),
                Event::KeyDown { keycode: Some(Keycode::F2), .. } if settings.qol.slots => {
                    aid = Some(enh::Aid::Slots { chosen: 0 });
                    menu_opened = std::time::Instant::now();
                }
                Event::KeyDown { keycode: Some(Keycode::F3), .. } if settings.qol.help => {
                    aid = Some(enh::Aid::Help);
                    menu_opened = std::time::Instant::now();
                }
                Event::KeyDown { keycode: Some(Keycode::F5), .. } if settings.qol.slots => {
                    save_to_slot(g, &mut st, Slot::Quick);
                    if st.message == "Saved Quick" {
                        st.message = "Quicksaved (F5)".into();
                    }
                }
                Event::KeyDown { keycode: Some(Keycode::F6), .. } if settings.qol.charsheet => {
                    // Same combined sheet as Z. A second F6 turns the page or,
                    // on the last page, closes it the way Ztats does (0x0C33).
                    if let Some(view) = ztats_screen.as_mut() {
                        if view.advance() {
                            ztats_screen = None;
                            let r = st.end_ztats();
                            apply_play(speaker, g, &mut st, r);
                        }
                    } else {
                        match open_ztats_view(&st, true, &exe) {
                            Some(view) => ztats_screen = Some(view),
                            None => st.show("Z)tats needs the EXE name tables."),
                        }
                    }
                }
                Event::KeyDown { keycode: Some(Keycode::F9), .. } if settings.qol.slots => {
                    let src = slots::slot_dir(g, Slot::Quick);
                    if slots::occupied(&src) {
                        if let Err(e) = slots::copy_slot(&src, &slots::slot_dir(g, Slot::Number(1))) {
                            st.message = e;
                        } else {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Reload);
                        }
                    } else {
                        st.message = "No quicksave".into();
                    }
                }
                Event::KeyDown { keycode: Some(Keycode::F12), .. } => match engine_screenshot(canvas, 320, 200, &fb, settings.shots_dir.as_deref()) {
                    Ok(path) => st.message = format!("Saved {}", path.display()),
                    Err(e) => st.message = e,
                },
                Event::KeyDown { keycode: Some(Keycode::PageUp), .. } if settings.qol.log && !yelling => {
                    aid = Some(enh::Aid::Log);
                    menu_opened = std::time::Instant::now();
                }
                Event::KeyDown { keycode: Some(Keycode::Tab), .. } if tab_map_ok(&settings.qol, &st) => {
                    aid = Some(if st.in_dungeon() { enh::Aid::AutoMap } else { enh::Aid::MiniMap });
                    menu_opened = std::time::Instant::now();
                }
                Event::KeyDown { keycode: Some(k), keymod, .. } => {
                    let k = match enh::remap_key(k, &settings.bindings) {
                        Some(k) => k,
                        None => continue,
                    };
                    let bios = bios_key(k, keymod);
                    if bios.is_some_and(|key| ctrl_s(speaker, key)) {
                        continue;
                    }
                    // Y reads raw keys (0x7DE6): no hot keys, echoed until Return.
                    if yelling {
                        if let Some(key) = bios {
                            if st.yell_key(key.ascii) {
                                yelling = false;
                                let r = st.finish_yell();
                                apply_play(speaker, g, &mut st, r);
                            }
                        }
                        continue;
                    }
                    // Alt-X / Alt-R / Alt-M are honoured on every key read (SPEC §23).
                    match bios.and_then(u2_assets::generation::hotkey) {
                        Some(u2_assets::generation::Hotkey::Exit) => {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Quit);
                        }
                        Some(u2_assets::generation::Hotkey::Reload) => {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Reload);
                        }
                        Some(u2_assets::generation::Hotkey::Restart) => {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Title);
                        }
                        None => {}
                    }
                    if let Some(view) = ztats_screen.as_mut() {
                        // 0x4ABC waits for any key, then restores the view
                        // (or, with Character on, turns the page first).
                        if bios.is_some() && view.advance() {
                            ztats_screen = None;
                            let r = st.end_ztats();
                            apply_play(speaker, g, &mut st, r);
                        }
                        continue;
                    }
                    if st.ending.is_some() {
                        // The ending never returns to the command loop; only the
                        // hot keys (and the engine's Escape) still act.
                        if k == Keycode::Escape {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Quit);
                        }
                        continue;
                    }
                    if !st.alive() {
                        // After death the original only reads keys; the engine
                        // additionally keeps Escape as its quit key.
                        if k == Keycode::Escape {
                            settings.keep_window_on(canvas.window());
                            return Ok(PlayEnd::Quit);
                        }
                        continue;
                    }
                    if let Some(key) = bios.filter(|_| !st.modal_active() && equipment.is_none() && shop.is_none() && service.is_none()) {
                        let mut word = [0u8; 0x40];
                        word[0x3E] = st.player.byte(0x3E);
                        word[0x3F] = st.player.byte(0x3F);
                        if u2_assets::generation::speed_key(key, &mut word) {
                            st.player.set_byte(0x3E, word[0x3E]);
                            st.player.set_byte(0x3F, word[0x3F]);
                            continue;
                        }
                    }
                    if st.helm_view.is_some() {
                        // 0x514D: Ctrl-S and the speed keys return no key.
                        if bios.is_some_and(|key| key.ascii != 0x13) {
                            let r = st.close_helm_view();
                            apply_play(speaker, g, &mut st, r);
                        }
                        continue;
                    }
                    if st.flight.is_some() {
                        flight_keys.push_back(flight_input(k));
                        continue;
                    }
                    if st.space.is_some() || st.landing.is_some() {
                        if space_keys.len() < 15 {
                            space_keys.push_back(space_key(k));
                        }
                        continue;
                    }

                    if let Some(kind) = equipment {
                        if let Some(ck) = choice_key(k) {
                            let digit = match choice.as_mut() {
                                Some(menu) => menu.input(ck),
                                None => match ck {
                                    ChoiceKey::Digit(d) => Some(d),
                                    _ => None,
                                },
                            };
                            if let Some(digit) = digit {
                                if complete_equipment(&mut st, &exe, kind, digit) {
                                    equipment = None;
                                    choice = None;
                                }
                            }
                        }
                        continue;
                    }
                    if let Some(session) = service.as_mut() {
                        let key = if let Some(menu) = choice.as_mut() {
                            choice_key(k).and_then(|ck| menu.input(ck))
                        } else {
                            // Amount prompts, or digits when the overlay is off (--screenshot).
                            Some(equipment_digit(k).unwrap_or(0))
                        };
                        if let Some(key) = key {
                            if let Some(outcome) = session.input(&mut st.player, key, &mut st.combat_rng) {
                                service = None;
                                choice = None;
                                finish_service(&mut st, &exe, outcome);
                            } else {
                                st.show(session.prompt());
                                choice = session.choice_menu();
                            }
                        }
                        continue;
                    }
                    if let Some(session) = shop.as_mut() {
                        let key = if let Some(menu) = choice.as_mut() {
                            choice_key(k).and_then(|ck| menu.input(ck))
                        } else {
                            // Y/N confirm, or the original catalog keys when the overlay is off.
                            Some(shop_key(k))
                        };
                        if let Some(key) = key {
                            if let Some(outcome) = session.input(&mut st.player, key) {
                                shop = None;
                                choice = None;
                                finish_shop(&mut st, &exe, outcome);
                            } else {
                                st.show(session.prompt(&exe));
                                choice = session.choice_menu(&exe, &st.player);
                            }
                        }
                        continue;
                    }
                    if matches!(
                        st.pending,
                        Some(u2_assets::overworld::PendingCmd::Transact | u2_assets::overworld::PendingCmd::Offer | u2_assets::overworld::PendingCmd::Unlock | u2_assets::overworld::PendingCmd::Steal)
                    ) && direction_key(k, true).is_none()
                    {
                        continue;
                    }
                    if k == Keycode::Escape {
                        if settings.qol.confirm_quit {
                            aid = Some(enh::Aid::ConfirmQuit);
                            menu_opened = std::time::Instant::now();
                            continue;
                        }
                        settings.keep_window_on(canvas.window());
                        return Ok(PlayEnd::Quit);
                    }
                    let pending = st.pending.is_some();
                    let dir = direction_key(k, pending);
                    if let Some((dx, dy)) = dir {
                        if enh::is_direction_key(k) {
                            held_dir = Some(enh::RepeatState::start(k, std::time::Instant::now()));
                        }
                        {
                            let r = st.direction(dx, dy);
                            if let TurnResult::Shop { kind } = r {
                                match kind {
                                    u2_assets::shops::ShopKind::Pub => service = open_service(&mut st, &exe, service_rules, ServiceKind::Pub),
                                    u2_assets::shops::ShopKind::Oracle => service = open_service(&mut st, &exe, service_rules, ServiceKind::Oracle),
                                    _ => shop = open_shop(&mut st, &exe, shop_rules, kind),
                                }
                                if u2_assets::readable::active(a.screenshot.is_some()) {
                                    if let Some(s) = shop.as_ref() {
                                        choice = s.choice_menu(&exe, &st.player);
                                    } else if let Some(s) = service.as_ref() {
                                        choice = s.choice_menu();
                                    }
                                }
                            } else if let TurnResult::Service { kind } = r {
                                service = open_service(&mut st, &exe, service_rules, kind);
                                if u2_assets::readable::active(a.screenshot.is_some()) {
                                    choice = service.as_ref().and_then(|s| s.choice_menu());
                                }
                            } else {
                                apply_play(speaker, g, &mut st, r);
                            }
                        };
                        continue;
                    }
                    st.movement_phase = false;
                    match k {
                        Keycode::R | Keycode::W | Keycode::M => {
                            if st.alive() {
                                let kind = match k {
                                    Keycode::R => EquipmentKind::Weapon,
                                    Keycode::W => EquipmentKind::Armor,
                                    _ => EquipmentKind::Spell,
                                };
                                st.pending = None;
                                st.show(kind.prompt(&exe));
                                equipment = Some(kind);
                                if u2_assets::readable::active(a.screenshot.is_some()) {
                                    choice = Some(ChoiceMenu::equipment(kind, &exe, &st.player));
                                }
                            }
                        }
                        Keycode::P => {
                            {
                                let r = st.pass();
                                apply_play(speaker, g, &mut st, r);
                            };
                        }
                        Keycode::Space | Keycode::Period => {
                            let r = st.wait();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::E => {
                            let r = st.enter();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::U => {
                            let r = st.start_unlock();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::L => {
                            if settings.qol.auto_save && st.outdoors() && st.alive() && !st.modal_active() {
                                let _ = write_snapshot(g, &st, &slots::slot_dir(g, Slot::Auto));
                            }
                            let r = st.launch();
                            if r == TurnResult::FlightStarted {
                                flight_keys.clear();
                                next_flight_poll = std::time::Instant::now() + q.scaled(flight_pace.period, Wait::Poll);
                            }
                            if r == TurnResult::SpaceStarted {
                                space_keys.clear();
                                next_space_poll = std::time::Instant::now() + q.scaled_at(space_pace.period, space_wait(&st), true);
                            }
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::B => {
                            let r = st.board();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::X => {
                            let r = st.exit_craft();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::O => {
                            let r = st.offer();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::T => {
                            let r = st.transact();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::A => {
                            {
                                let r = st.start_attack();
                                apply_play(speaker, g, &mut st, r);
                            };
                        }
                        Keycode::K => {
                            let r = st.climb();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::D => {
                            let r = st.descend();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::G => {
                            let r = st.get();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::S => {
                            let r = st.start_steal();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::V => {
                            let r = st.view();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::Z => match open_ztats_view(&st, settings.qol.charsheet, &exe) {
                            Some(view) => ztats_screen = Some(view),
                            None => st.show("Z)tats needs the EXE name tables."),
                        },
                        Keycode::F => {
                            let r = st.fire();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::C => {
                            let r = st.cast();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::I => {
                            let r = st.ignite();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::N => {
                            let r = st.negate();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::H => {
                            let r = st.hyper();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::J => {
                            let r = st.jump();
                            apply_play(speaker, g, &mut st, r);
                        }
                        Keycode::Y => {
                            st.start_yell();
                            yelling = true;
                        }
                        Keycode::Q => {
                            save_game(g, &mut st);
                            st.finish_turn();
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if play_idle {
            if let Some(h) = held_dir.as_mut() {
                if let Some(k) = h.poll(std::time::Instant::now(), &settings.qol, flight_pace.period) {
                    if let Some((dx, dy)) = direction_key(k, false) {
                        let r = st.direction(dx, dy);
                        apply_play(speaker, g, &mut st, r);
                    }
                }
            }
        }
        if menu.is_some() || aid.is_some() {
            // Paused: no poll, frame or turn runs until the overlay closes.
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }
        let now = std::time::Instant::now();
        let mut batch = ZERO_WAIT_BATCH;
        while st.ending.is_some() && now >= next_flight_poll && batch > 0 {
            ending_frame(g, &mut st);
            let period = q.scaled(flight_pace.period, ending_wait(&st));
            next_flight_poll = now + period;
            batch -= 1;
            if !period.is_zero() {
                break;
            }
        }
        if st.flight.is_some() && (now >= next_flight_poll || (flight_pace.key_interrupts && !flight_keys.is_empty())) {
            let input = flight_keys.pop_front().unwrap_or(u2_assets::flight::FlightInput::Continue);
            let r = st.flight_poll(input);
            apply_play(speaker, g, &mut st, r);
            next_flight_poll = now + q.scaled(flight_pace.period, Wait::Poll);
            if st.flight.is_none() {
                flight_keys.clear();
            }
        }
        // Space frames are clock-paced and never hurried by keys; only
        // keyboard-reading iterations consume the buffer.
        // A late host frame is not caught up: the original waits for the next
        // clock change after each frame.
        let mut batch = ZERO_WAIT_BATCH;
        while st.space.is_some() && now >= next_space_poll && batch > 0 {
            let key = if st.space.as_ref().is_some_and(|s| s.reads_key()) { space_keys.pop_front() } else { None };
            let r = st.space_poll(key);
            // CS:6C4C / 726B: 0x5ED2 with CX=1 once per space frame.
            speaker.play(u2_assets::speaker::Effect::SpaceClick);
            apply_play(speaker, g, &mut st, r);
            let period = q.scaled_at(space_pace.period, space_wait(&st), true);
            next_space_poll += period;
            if next_space_poll <= now {
                next_space_poll = now + period;
            }
            batch -= 1;
            // With a non-zero period next_space_poll is now in the future and
            // the loop ends after one frame, as before.
        }
        if st.landing.is_some() {
            if !was_landing {
                next_space_poll = now + q.scaled(flight_pace.period, Wait::Poll);
            }
            if std::time::Instant::now() >= next_space_poll || (flight_pace.key_interrupts && !space_keys.is_empty()) {
                if space_keys.pop_front().is_some() {
                    let r = st.landing_key();
                    apply_play(speaker, g, &mut st, r);
                    space_keys.clear();
                } else {
                    st.landing_step();
                }
                next_space_poll = std::time::Instant::now() + q.scaled(flight_pace.period, Wait::Poll);
            }
        }
        was_landing = st.landing.is_some();
        if st.space.is_none() && st.landing.is_none() {
            space_keys.clear();
        }
        let base = if st.space.is_some() { 4 } else { 16 };
        // Faster settings shorten the host pass so scaled waits are kept.
        std::thread::sleep(Duration::from_millis(if q.faster() { base.min(4) } else { base }));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AidResult {
    Open,
    Closed,
    Reload,
    Quit,
}

fn open_ztats_view(st: &PlayState, enhanced: bool, exe: &u2_assets::exe::Exe) -> Option<u2_assets::aids::ZtatsView> {
    let names = &st.crawl_tables.as_ref()?.name_strings;
    let era = exe.era_name(st.map_id.tens());
    let planet = if st.map_id.group == u2_assets::map::MapGroup::X { exe.planet_name(0) } else { exe.planet_name(st.map_id.tens()) };
    let space_planet = exe.planet_name(st.player.byte(u2_assets::save::off::PLANET_STATE));
    let in_space = st.space.is_some();
    let (x, y, level) = if let Some(c) = st.crawl.as_ref() { (c.x, c.y, Some(c.level)) } else { (st.player.x(), st.player.y(), None) };
    let world = if in_space { space_planet.as_str() } else { planet.as_str() };
    let place = u2_assets::aids::ZtatsPlace { location: u2_assets::aids::format_location(st.map_id, x, y, level, in_space, &era, world), transport: format!("{:?}", st.transport) };
    u2_assets::aids::ZtatsView::new(u2_assets::aids::ztats_pages(enhanced, &st.player, names, &place))
}

fn tab_map_ok(qol: &Qol, st: &PlayState) -> bool {
    if st.in_dungeon() {
        qol.automap
    } else {
        qol.minimap && st.space.is_none() && st.flight.is_none() && st.landing.is_none() && st.ending.is_none()
    }
}

fn present_aid_readable<'a>(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    slot: &mut PresentSlot<'a>,
    kind: &enh::Aid,
    st: &PlayState,
    g: &GameDir,
    log: &MsgLog,
    seen: &u2_assets::aids::SeenMaps,
    bindings: &Bindings,
    colours: &[u8; 8],
    palette: &[[u8; 3]; 16],
    qol: &Qol,
) -> Result<(), String> {
    if let enh::Aid::MiniMap = kind {
        let seen = seen.get(st.map_id).cloned().unwrap_or_default();
        let rgb = aids::minimap_rgb(&st.map, &seen, st.player.x(), st.player.y());
        let cap = aids::minimap_caption();
        let (w, h, out) = u2_assets::readable::apply(&rgb, 320, 200, &cap, colours, palette);
        return blit_smoothed(canvas, tc, slot, &out, w, h, qol);
    }
    let ops = match kind {
        enh::Aid::Rebind { cursor, listening } => aids::rebind_screen(bindings, *cursor, *listening),
        enh::Aid::Slots { chosen } => aids::slot_screen(g, *chosen),
        enh::Aid::Log => log.draw(),
        enh::Aid::Help => aids::help_screen(),
        enh::Aid::AutoMap => {
            if let Some(c) = st.crawl.as_ref() {
                let seen = seen.get(st.map_id).cloned().unwrap_or_default();
                aids::automap(c, &seen)
            } else {
                aids::help_screen()
            }
        }
        enh::Aid::ConfirmQuit => confirm_quit_screen(),
        enh::Aid::FocusPause => focus_pause_screen(),
        enh::Aid::MiniMap => unreachable!("handled above"),
    };
    let black = vec![0u8; 320 * 200 * 3];
    let (w, h, out) = u2_assets::readable::apply_full(&black, 320, 200, &ops, colours, palette);
    blit_smoothed(canvas, tc, slot, &out, w, h, qol)
}

fn aid_frame(kind: &enh::Aid, st: &PlayState, g: &GameDir, log: &MsgLog, seen: &u2_assets::aids::SeenMaps, bindings: &Bindings, colours: &[u8; 8], font: &u2_assets::font8x8::Font) -> Vec<u8> {
    let text = |ops: Vec<u2_assets::text::TextOp>| text_frame(&ops, colours, font, &EGA_PALETTE, 320, 200);
    match kind {
        enh::Aid::Rebind { cursor, listening } => text(aids::rebind_screen(bindings, *cursor, *listening)),
        enh::Aid::Slots { chosen } => text(aids::slot_screen(g, *chosen)),
        enh::Aid::Log => text(log.draw()),
        enh::Aid::Help => text(aids::help_screen()),
        enh::Aid::AutoMap => {
            if let Some(c) = st.crawl.as_ref() {
                let seen = seen.get(st.map_id).cloned().unwrap_or_default();
                text(aids::automap(c, &seen))
            } else {
                text(aids::help_screen())
            }
        }
        enh::Aid::MiniMap => {
            let seen = seen.get(st.map_id).cloned().unwrap_or_default();
            let mut rgb = aids::minimap_rgb(&st.map, &seen, st.player.x(), st.player.y());
            // Caption in the message band.
            let cap = aids::minimap_caption();
            let band = text_frame(&cap, colours, font, &EGA_PALETTE, 320, 200);
            // Overlay non-black caption pixels (text lives in the lower band).
            for (i, px) in band.chunks(3).enumerate() {
                if px != [0, 0, 0] {
                    rgb[i * 3..i * 3 + 3].copy_from_slice(px);
                }
            }
            rgb
        }
        enh::Aid::ConfirmQuit => text(confirm_quit_screen()),
        enh::Aid::FocusPause => text(focus_pause_screen()),
    }
}

fn confirm_quit_screen() -> Vec<u2_assets::text::TextOp> {
    let mut w = u2_assets::text::TextWriter::new();
    w.right = 0x27;
    w.at(4, 10);
    w.attr = 2;
    w.text(b"Quit the game?  Y / N");
    w.at(6, 12);
    w.attr = 0;
    w.text(b"(Esc is No. The game is paused.)");
    w.ops
}

fn focus_pause_screen() -> Vec<u2_assets::text::TextOp> {
    let mut w = u2_assets::text::TextWriter::new();
    w.right = 0x27;
    w.at(5, 10);
    w.attr = 2;
    w.text(b"Paused (the window is unfocused)");
    w.at(8, 12);
    w.attr = 0;
    w.text(b"Click or press a key to resume");
    w.ops
}

fn handle_aid_key(aid: &mut Option<enh::Aid>, k: Keycode, settings: &mut Settings, st: &mut PlayState, g: &GameDir, msg_log: &mut MsgLog) -> AidResult {
    let some = aid.as_mut().expect("open");
    match some {
        enh::Aid::FocusPause => {
            *aid = None;
            AidResult::Closed
        }
        enh::Aid::ConfirmQuit => match k {
            Keycode::Y => AidResult::Quit,
            Keycode::N | Keycode::Escape => {
                *aid = None;
                AidResult::Closed
            }
            _ => AidResult::Open,
        },
        enh::Aid::Help => {
            if matches!(k, Keycode::Escape | Keycode::F3 | Keycode::Return) {
                *aid = None;
                return AidResult::Closed;
            }
            AidResult::Open
        }
        enh::Aid::AutoMap | enh::Aid::MiniMap => {
            if matches!(k, Keycode::Escape | Keycode::Tab | Keycode::Return) {
                *aid = None;
                return AidResult::Closed;
            }
            AidResult::Open
        }
        enh::Aid::Log => {
            match k {
                Keycode::PageUp => msg_log.page_up(),
                Keycode::PageDown => msg_log.page_down(),
                Keycode::Up => msg_log.line_up(),
                Keycode::Down => msg_log.line_down(),
                Keycode::Home => msg_log.home(),
                Keycode::End => msg_log.end(),
                Keycode::Escape | Keycode::Return => {
                    *aid = None;
                    return AidResult::Closed;
                }
                _ => {}
            }
            AidResult::Open
        }
        enh::Aid::Slots { chosen } => {
            match k {
                Keycode::Up => *chosen = (*chosen + aids::SLOT_COUNT - 1) % aids::SLOT_COUNT,
                Keycode::Down => *chosen = (*chosen + 1) % aids::SLOT_COUNT,
                Keycode::Escape | Keycode::F2 => {
                    *aid = None;
                    return AidResult::Closed;
                }
                Keycode::S => {
                    let slot = aids::slot_at(*chosen);
                    save_to_slot(g, st, slot);
                    if matches!(slot, Slot::Number(1)) && st.message == "Saved Slot 1" {
                        st.message = "Saved slot 1 (the live Q save)".into();
                    }
                }
                Keycode::D => {
                    let slot = aids::slot_at(*chosen);
                    match slots::delete_slot(g, slot) {
                        Ok(()) => st.message = format!("Deleted {}", slot.label()),
                        Err(e) => st.message = e,
                    }
                }
                Keycode::L | Keycode::Return => {
                    let slot = aids::slot_at(*chosen);
                    if matches!(slot, Slot::Number(1)) {
                        return AidResult::Reload;
                    }
                    let src = slots::slot_dir(g, slot);
                    if !slots::occupied(&src) {
                        st.message = "that slot is empty".into();
                        return AidResult::Open;
                    }
                    if let Err(e) = slots::copy_slot(&src, &slots::slot_dir(g, Slot::Number(1))) {
                        st.message = e;
                        return AidResult::Open;
                    }
                    return AidResult::Reload;
                }
                Keycode::Num1 => *chosen = 0,
                Keycode::Num2 => *chosen = 1,
                Keycode::Num3 => *chosen = 2,
                Keycode::Num4 => *chosen = 3,
                Keycode::Num5 => *chosen = 4,
                Keycode::Q => *chosen = 5,
                Keycode::A => *chosen = 6,
                _ => {}
            }
            AidResult::Open
        }
        enh::Aid::Rebind { cursor, listening } => {
            if *listening {
                if k == Keycode::Escape {
                    *listening = false;
                    return AidResult::Open;
                }
                if let Some(name) = enh::keycode_name(k) {
                    match aids::rebind_apply(&mut settings.bindings, u2_assets::bindings::Action::ALL[*cursor], &name) {
                        Ok(()) => {
                            settings.save();
                            *listening = false;
                        }
                        Err(e) => st.message = e.into(),
                    }
                }
                return AidResult::Open;
            }
            match k {
                Keycode::Up => *cursor = (*cursor + u2_assets::bindings::Action::ALL.len() - 1) % u2_assets::bindings::Action::ALL.len(),
                Keycode::Down => *cursor = (*cursor + 1) % u2_assets::bindings::Action::ALL.len(),
                Keycode::Return | Keycode::Space => *listening = true,
                Keycode::R => {
                    settings.bindings = Bindings::default();
                    settings.save();
                }
                Keycode::Escape | Keycode::F1 => {
                    *aid = None;
                    return AidResult::Closed;
                }
                _ => {}
            }
            AidResult::Open
        }
    }
}

fn main() -> ExitCode {
    if std::env::args().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("ultima2-engine {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    if let Some(dir) = &args.sound_demo {
        return match write_sound_demo(dir, pack_hint(&args).as_deref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(path) = &args.music_demo {
        return match write_music_demo(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let batch = args.screenshot.is_some();
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            // Started from a file manager (or the Windows portable build, which
            // has no console) there is no terminal to read the message in:
            // show it in a window too.
            use std::io::IsTerminal;
            if !std::io::stderr().is_terminal() && !batch {
                let _ = sdl2::messagebox::show_simple_message_box(sdl2::messagebox::MessageBoxFlag::ERROR, "Ultima II engine", &e, None);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Q's success path: "Quit or save game." then "One moment please!", no failure text.
    fn saved_ok(st: &PlayState) -> bool {
        use u2_assets::items::Out;
        st.printed.ends_with(&[Out::Msg(MSG_QUIT), Out::Msg(MSG_ONE_MOMENT), Out::Char(0x8D)]) && !st.message.starts_with("Save failed")
    }
    use u2_assets::monsters::MapMonsters;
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
        assert!(saved_ok(&st), "{}", st.message);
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
        assert!(st.printed.ends_with(&[u2_assets::items::Out::Msg(MSG_ONLY_OUTDOORS), u2_assets::items::Out::Char(0x8D)]));
        assert_eq!(std::fs::read(dir.join("PLAYER.U2/PLAYER")).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Runs the same binary command/load/save boundary with either wholly
    /// synthetic assets or temporary copies of the user's owned map/MON files.
    fn era_save_round_trip(owned: Option<&GameDir>, suffix: &str) {
        use u2_assets::exe::{Exe, ULTIMAII_EXE_SIZE};
        use u2_assets::map::{AnyMap, WorldMap};
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::rules::TransportKind;
        use u2_assets::save::off;
        use u2_assets::time_doors::{DOOR_CELL, TABLE_OFFSET};
        let dir = std::env::temp_dir().join(format!("u2-era-{suffix}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let table = if let Some(g) = owned {
            g.load_exe().unwrap().time_doors().unwrap()
        } else {
            let mut exe = vec![0; ULTIMAII_EXE_SIZE];
            for era in 0..5 {
                for slot in 0..4 {
                    exe[TABLE_OFFSET + era * 8 + slot * 2] = 10 + slot as u8 * 3;
                    exe[TABLE_OFFSET + era * 8 + slot * 2 + 1] = 10 + era as u8 * 3;
                }
            }
            Exe::new(exe).unwrap().time_doors().unwrap()
        };
        for era in 0..5 {
            let id = MapId::parse(&format!("MAPX{era}0")).unwrap();
            let (map, mon) = if let Some(g) = owned {
                let AnyMap::World(map) = g.load_map(id).unwrap() else { panic!("world") };
                (map, g.load_map_monsters(id).unwrap())
            } else {
                (WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap(), MapMonsters::empty())
            };
            std::fs::write(dir.join(id.file_name()), map.to_bytes()).unwrap();
            std::fs::write(dir.join(id.mon_name()), mon.raw).unwrap();
        }
        let g = GameDir::new(&dir).unwrap();
        let id = MapId::parse("MAPX20").unwrap();
        let AnyMap::World(mut map) = g.load_play_map(id).unwrap() else { panic!("world") };
        let mut p = owned.map(|g| g.load_player().unwrap()).unwrap_or_else(PlayerRecord::empty);
        p.set_map_id(id).unwrap();
        p.set_transport(TransportKind::Horse);
        p.set_hits(1234);
        p.set_food_hundredths(123456);
        p.set_byte(off::PLANET_STATE, 0);
        p.set_byte(off::DOOR_INDEX, 0);
        p.set_byte(off::DOOR_COUNTDOWN, 8);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_weapon(8, 1);
        p.set_armor(5, 1);
        let (x, y) = table.position(id, 0).unwrap();
        let underlying = map.cell(x as usize, y as usize);
        p.set_byte(off::DOOR_TERRAIN, underlying);
        p.set_pos(x.wrapping_sub(1) & 63, y);
        map.set_cell(x as usize, y as usize, DOOR_CELL);
        map.set_cell(1, 1, 20); // persistent mutation, not a permanent gate
        let mut st = PlayState::new(p, map, id);
        st.monsters = g.load_play_monsters(id).unwrap();
        st.monsters.set_slot(31, MonsterSlot { x: 1, y: 1, hits: 7, cell: 20, terrain: 8 });
        st.enable_time_doors(table.clone()).unwrap();
        let exe = owned.map(|g| g.load_exe().unwrap()).unwrap_or_else(|| Exe::unchecked(vec![]));
        for kind in [EquipmentKind::Weapon, EquipmentKind::Armor, EquipmentKind::Spell] {
            let key = if kind == EquipmentKind::Armor { b'6' } else { b'9' };
            assert!(complete_equipment(&mut st, &exe, kind, key));
        }
        assert_eq!(st.player.food_hundredths(), 123456);
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 5);
        let (dest, landing) = table.destination(id, 0).unwrap();
        let r = st.try_move(1, 0);
        assert_eq!(r, TurnResult::NeedEra { dest, landing });
        apply_result(&g, &mut st, r);
        assert_eq!(st.map_id, dest);
        assert_eq!((st.player.x(), st.player.y()), landing);
        assert_ne!(st.map.cell(landing.0 as usize, landing.1 as usize), DOOR_CELL);
        assert_eq!(st.player.food_hundredths(), 123418);
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 4);
        assert_eq!(st.visited_worlds[0].1.cell(x as usize, y as usize), underlying);
        save_game(&g, &mut st);
        assert!(saved_ok(&st), "{}", st.message);
        let p = g.load_player().unwrap();
        assert_eq!(pick_planet(&g, None, &p).unwrap(), dest);
        let AnyMap::World(map) = g.load_play_map(dest).unwrap() else { panic!("world") };
        let mut resumed = PlayState::new(p, map, dest);
        resumed.monsters = g.load_play_monsters(dest).unwrap();
        resumed.enable_time_doors(table.clone()).unwrap();
        assert_eq!(resumed.transport, TransportKind::Horse);
        assert_eq!((resumed.player.ready_weapon(), resumed.player.ready_armor(), resumed.player.ready_spell()), (9, 6, 9));
        for remaining in (1..=3).rev() {
            let r = resumed.pass();
            apply_result(&g, &mut resumed, r);
            assert_eq!(resumed.player.byte(off::DOOR_INDEX), 0);
            assert_eq!(resumed.player.byte(off::DOOR_COUNTDOWN), remaining);
        }
        let r = resumed.pass();
        apply_result(&g, &mut resumed, r);
        assert_eq!(resumed.player.byte(off::DOOR_INDEX), 2);
        assert_eq!(resumed.player.byte(off::DOOR_COUNTDOWN), 8);
        let (x, y) = table.position(dest, 1).unwrap();
        assert_eq!(resumed.map.cell(x as usize, y as usize), DOOR_CELL);
        // Saving with an open door must preserve both overlay and exact phase.
        save_game(&g, &mut resumed);
        let saved_player = g.load_player().unwrap();
        assert_eq!(saved_player.byte(off::DOOR_COUNTDOWN), 8);
        assert_eq!(saved_player.byte(off::DOOR_INDEX), 2);
        assert_eq!(saved_player.byte(off::DOOR_TERRAIN), resumed.player.byte(off::DOOR_TERRAIN));
        let AnyMap::World(open) = g.load_play_map(dest).unwrap() else { panic!("world") };
        assert_eq!(open.cell(x as usize, y as usize), DOOR_CELL);
        resumed.player.set_pos(x.wrapping_sub(1) & 63, y);
        resumed.map.set_cell(4, 4, 16);
        let r = resumed.try_move(1, 0);
        assert!(matches!(r, TurnResult::NeedEra { dest: d, .. } if d == id));
        apply_result(&g, &mut resumed, r);
        assert_eq!(resumed.map_id, id);
        assert_eq!(resumed.map.cell(1, 1), 20);
        assert_eq!(resumed.monsters.slot(31).hits, 7);
        assert_eq!(resumed.player.food_hundredths(), 123380);
        assert_eq!(resumed.player.byte(off::DOOR_COUNTDOWN), 7);
        save_game(&g, &mut resumed);
        assert!(saved_ok(&resumed), "{}", resumed.message);
        let AnyMap::World(saved) = g.load_play_map(dest).unwrap() else { panic!("world") };
        assert_eq!(saved.cell(4, 4), 16);
        assert_ne!(saved.cell(x as usize, y as usize), DOOR_CELL);
        // Master files were not overwritten by either save.
        for world_id in [id, dest] {
            let raw = std::fs::read(dir.join(world_id.file_name())).unwrap();
            if let Some(original) = owned {
                let AnyMap::World(master) = original.load_map(world_id).unwrap() else { panic!("world") };
                assert_eq!(raw, master.to_bytes());
            } else {
                assert_eq!(raw, vec![8; 4096]);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn synthetic_era_travel_and_save_resume_preserve_worlds_monsters_craft_and_phase() {
        era_save_round_trip(None, "synthetic");
    }

    #[test]
    fn owned_era_travel_and_save_resume_use_only_temporary_copies() {
        let Some(dir) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(dir).unwrap();
        era_save_round_trip(Some(&owned), "owned");
    }

    #[test]
    fn failed_era_load_is_non_destructive_and_pending_direction_does_not_tick() {
        use u2_assets::map::WorldMap;
        use u2_assets::save::off;
        use u2_assets::time_doors::TimeDoorTable;
        let dir = std::env::temp_dir().join(format!("u2-era-failure-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let id = MapId::parse("MAPX20").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_hits(10);
        p.set_food(100);
        p.set_byte(off::DOOR_COUNTDOWN, 1);
        let map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        let mut st = PlayState::new(p, map.clone(), id);
        let table = TimeDoorTable::parse(&(0..5).flat_map(|e| (0..4).flat_map(move |s| [10 + s, 10 + e])).collect::<Vec<_>>()).unwrap();
        st.enable_time_doors(table.clone()).unwrap();
        let before = st.player.clone();
        let (dest, landing) = table.destination(id, 0).unwrap();
        apply_result(&g, &mut st, TurnResult::NeedEra { dest, landing });
        assert!(st.message.starts_with("Time door failed"));
        assert_eq!(st.player, before);
        assert_eq!(st.map, map);
        assert_eq!(st.map_id, id);
        assert!(st.visited_worlds.is_empty());
        apply_result(&g, &mut st, TurnResult::NeedDirection);
        assert_eq!(st.player, before);
        apply_result(&g, &mut st, TurnResult::Blocked);
        assert_eq!(st.player.byte(off::DOOR_INDEX), 2);
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 8);
        // Revisiting a live cached world must work even with no files on disk.
        let (dest, landing) = table.destination(id, 1).unwrap();
        let mut cached = WorldMap::parse_named(&vec![8; 4096], Some(dest)).unwrap();
        cached.set_cell(1, 1, 20);
        st.visited_worlds.push((dest, cached, MapMonsters::empty()));
        let (x, y) = table.position(id, 1).unwrap();
        st.player.set_pos(x - 1, y);
        let r = st.try_move(1, 0);
        assert_eq!(r, TurnResult::NeedEra { dest, landing });
        let mut starving = st.clone();
        starving.player.set_food_hundredths(18);
        apply_result(&g, &mut starving, r.clone());
        assert_eq!(starving.player.hits(), 0);
        assert_eq!(starving.map_id, id);
        assert_eq!(starving.player.byte(off::DOOR_COUNTDOWN), 8);
        assert_eq!(starving.visited_worlds.len(), 1);
        apply_result(&g, &mut st, r);
        assert_eq!(st.map_id, dest);
        assert_eq!((st.player.x(), st.player.y()), landing);
        assert_eq!(st.map.cell(1, 1), 20);
        assert_eq!(st.player.food_hundredths(), 9981);
        assert_eq!(st.player.byte(off::DOOR_COUNTDOWN), 7);
        assert_eq!(st.visited_worlds.len(), 1);
        assert_eq!(st.visited_worlds[0].0, id);
        assert_eq!(st.visited_worlds[0].1.cell(x as usize, y as usize), 8);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn owned_combat_command_rewards_and_monsters_round_trip_in_temporary_save() {
        use u2_assets::battle::CombatRng;
        use u2_assets::map::{AnyMap, WorldMap};
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::save::off;
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let rules = owned.load_exe().unwrap().overhead_combat().unwrap();
        let dir = std::env::temp_dir().join(format!("u2-combat-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let id = MapId::parse("MAPX20").unwrap();
        let master = vec![8; 4096];
        std::fs::write(dir.join("MAPX20"), &master).unwrap();
        std::fs::write(dir.join("MONX20"), vec![0; 256]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_hits(4000);
        p.set_food(100);
        p.set_gold(9999);
        p.set_experience(9999);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_weapon(8, 1);
        assert_eq!(u2_assets::equipment::select(&mut p, EquipmentKind::Weapon, b'9'), Some(Selection::Equipped(9)));
        let mut st = PlayState::new(p, WorldMap::parse_named(&master, Some(id)).unwrap(), id);
        st.combat_rules = Some(rules);
        st.combat_rng = CombatRng::seeded(0);
        st.monsters.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 3, cell: 48, terrain: 8 });
        st.map.set_cell(11, 10, 48);
        assert_eq!(st.try_move(1, 0), TurnResult::Blocked);
        assert_eq!(st.start_attack(), TurnResult::NeedDirection);
        let r = st.direction(1, 0);
        assert_eq!(r, TurnResult::Combat { dealt: 56, killed: true });
        assert_eq!(st.map.cell(11, 10), 8);
        assert_eq!(st.monsters.slot(31).cell, 0);
        apply_result(&g, &mut st, r);
        assert_eq!(st.player.hits(), 4000);
        assert_eq!(st.player.food(), 100);
        assert!(st.player.gold() < 17);
        assert!(st.player.experience() < 4);
        save_game(&g, &mut st);
        assert!(saved_ok(&st), "{}", st.message);
        let saved = g.load_player().unwrap();
        assert_eq!(saved.gold(), st.player.gold());
        assert_eq!(saved.experience(), st.player.experience());
        assert_eq!(g.load_play_monsters(id).unwrap(), st.monsters);
        let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("world") };
        assert_eq!(map, st.map);
        assert_eq!(std::fs::read(dir.join("MAPX20")).unwrap(), master);
        assert_eq!(std::fs::read(dir.join("MONX20")).unwrap(), vec![0; 256]);
        st.game_over = true;
        save_game(&g, &mut st);
        assert_eq!(st.message, "Cannot save after death.");
        assert_eq!(g.load_player().unwrap(), saved);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn owned_minax_flees_then_falls_and_the_ending_reaches_the_flyover() {
        use u2_assets::battle::CombatRng;
        use u2_assets::ending::Stage;
        use u2_assets::map::AnyMap;
        use u2_assets::save::off;
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let g = GameDir::new(root).unwrap();
        let id = MapId::parse("MAPX03").unwrap();
        let AnyMap::World(castle) = g.load_play_map(id).unwrap() else { panic!("castle") };
        let mon = g.load_play_monsters(id).unwrap();
        let minax = mon.slot(31);
        assert_eq!((minax.cell, minax.x, minax.y, minax.hits), (0x40, 60, 3, 255));
        let mut p = g.load_player().unwrap();
        p.set_map_id(id).unwrap();
        p.set_pos(59, 3);
        p.set_hits(4000);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        let mut st = PlayState::new(p, castle, id);
        st.monsters = mon;
        st.combat_rules = Some(g.load_exe().unwrap().overhead_combat().unwrap());
        st.combat_rng = CombatRng::seeded(0);
        assert_eq!(st.fire(), TurnResult::Blocked);
        assert_eq!(st.message, "Fire what?");
        // A survived blow sends her to the transposed square.
        let mut tries = 0;
        while st.monsters.slot(31).x == 60 {
            assert_eq!(st.start_attack(), TurnResult::NeedDirection);
            let _ = st.direction(1, 0);
            tries += 1;
            assert!(tries < 50);
        }
        let fled = st.monsters.slot(31);
        assert_eq!((fled.x, fled.y, st.monsters.behavior(31)), (3, 60, 0x84));
        assert_eq!(st.map.cell(3, 60), 0x40);
        assert!(st.message.ends_with("She's gone!!!"), "{}", st.message);
        // Weakened and adjacent again, the next hit slays her.
        st.player.set_pos(4, 60);
        let mut weak = fled;
        weak.hits = 1;
        st.monsters.set_slot(31, weak);
        let r = loop {
            assert_eq!(st.start_attack(), TurnResult::NeedDirection);
            let r = st.direction(-1, 0);
            if r == TurnResult::Won {
                break r;
            }
        };
        apply_result(&g, &mut st, r);
        assert!(st.modal_active());
        assert_eq!(st.map.cell(3, 60), fled.terrain);
        for _ in 0..u2_assets::ending::ROUNDS {
            ending_frame(&g, &mut st);
        }
        let AnyMap::World(earth) = g.load_play_map(MapId::parse("MAPX30").unwrap()).unwrap() else { panic!("earth") };
        assert_eq!(st.map.cells, earth.cells);
        ending_frame(&g, &mut st);
        assert_eq!(st.ending.as_ref().unwrap().stage, Stage::Flyover { x: 0, y: 1 });
        assert!(st.message.contains("Found in Ultima ]I[-D ]II[-P!"));
        let puts: Vec<_> = st
            .text
            .ops
            .iter()
            .filter_map(|o| match *o {
                u2_assets::text::TextOp::Put { row, ch, attr, .. } => Some((row, ch, attr)),
                _ => None,
            })
            .collect();
        assert!(puts.iter().any(|&(r, c, a)| r == 23 && c == b'F' && a == 0), "closing line on row 23, attr 0: {puts:?}");
        assert!(puts.iter().all(|&(r, _, _)| (20..=23).contains(&r)));
        assert!(st.text.ops.iter().any(|o| matches!(o, u2_assets::text::TextOp::Scroll { right: 0x28 })));
        st.finish_turn();
        assert!(st.alive());
    }
    #[test]
    fn owned_ztats_screen_draws_the_saved_character_and_closing_takes_the_phase() {
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let g = GameDir::new(root).unwrap();
        let exe = g.load_exe().unwrap();
        let p = g.load_player().unwrap();
        let id = p.map_id().unwrap();
        let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("saved game below ground") };
        let mut st = PlayState::new(p, map, id);
        assert!(st.ztats().is_none());
        st.crawl_tables = u2_assets::crawl::Tables::from_exe(exe.raw());
        let ops = st.ztats().unwrap();
        let name: Vec<u8> =
            ops.iter().take_while(|o| matches!(o, u2_assets::text::TextOp::Put { row: 0, .. })).map(|o| if let u2_assets::text::TextOp::Put { ch, .. } = o { *ch } else { 0 }).collect();
        assert_eq!(String::from_utf8(name).unwrap(), st.player.name());
        let colours = u2_assets::text::text_colours(&g.read("ega.drv").unwrap()).unwrap();
        let fb = text_frame(
            &ops,
            &colours,
            &u2_assets::font8x8::FONT8X8,
            &[[0; 3], [1; 3], [2; 3], [3; 3], [4; 3], [5; 3], [6; 3], [7; 3], [8; 3], [9; 3], [10; 3], [11; 3], [12; 3], [13; 3], [14; 3], [15; 3]],
            320,
            200,
        );
        assert!(fb.chunks(3).any(|c| c[0] == colours[2]));
        let before = st.player.clone();
        let r = st.end_ztats();
        assert_ne!(r, TurnResult::Dead);
        assert_eq!(st.player.food(), before.food());
    }
    #[test]
    fn equipment_keys_are_modal_digits_not_directions_or_escape() {
        let row = [Keycode::Num0, Keycode::Num1, Keycode::Num2, Keycode::Num3, Keycode::Num4, Keycode::Num5, Keycode::Num6, Keycode::Num7, Keycode::Num8, Keycode::Num9];
        let pad = [Keycode::Kp0, Keycode::Kp1, Keycode::Kp2, Keycode::Kp3, Keycode::Kp4, Keycode::Kp5, Keycode::Kp6, Keycode::Kp7, Keycode::Kp8, Keycode::Kp9];
        for (i, (a, b)) in row.into_iter().zip(pad).enumerate() {
            assert_eq!(equipment_digit(a), Some(b'0' + i as u8));
            assert_eq!(equipment_digit(b), Some(b'0' + i as u8));
        }
        for key in [Keycode::Escape, Keycode::Left, Keycode::Right, Keycode::Q, Keycode::R, Keycode::W, Keycode::M, Keycode::Backspace] {
            assert_eq!(equipment_digit(key), None);
        }
    }
    #[test]
    fn equipment_ignored_keys_free_but_every_completed_result_advances_ai_once_without_food() {
        use u2_assets::battle::{CombatRng, OverheadRules, SpawnRule};
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::save::off;
        let id = MapId::parse("MAPX20").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_food_hundredths(123456);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_weapon(8, 1);
        let mut st = PlayState::new(p, WorldMap::parse_named(&vec![112; 4096], Some(id)).unwrap(), id);
        st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
        st.combat_rng = CombatRng::seeded(0);
        st.monsters.set_slot(31, MonsterSlot { x: 15, y: 10, hits: 16, cell: 48, terrain: 112 });
        st.map.set_cell(15, 10, 48);
        let exe = Exe::unchecked(vec![]);
        let before = st.player.clone();
        let rng = st.combat_rng.state;
        for key in [27, b'Q', b'W', b'/'] {
            assert!(!complete_equipment(&mut st, &exe, EquipmentKind::Weapon, key));
        }
        assert_eq!(st.player, before);
        assert_eq!(st.turns, 0);
        assert_eq!(st.combat_rng.state, rng);
        for (key, expected_x) in [(b'9', 14), (b'8', 13), (b'0', 12)] {
            if key == b'0' {
                st.player.set_byte(off::AGI, 0);
            }
            st.movement_phase = true;
            assert!(complete_equipment(&mut st, &exe, EquipmentKind::Weapon, key));
            assert_eq!(st.monsters.slot(31).x, expected_x);
            assert_eq!(st.player.food_hundredths(), 123456);
            assert!(!st.movement_phase);
            assert_eq!(st.player.ready_weapon(), 9);
        }
        assert_eq!(st.turns, 3);
        assert!(st.message.contains("Not agile"));
    }
    #[test]
    fn wear_selection_is_applied_before_same_turn_retaliation() {
        use u2_assets::battle::{CombatRng, OverheadRules, SpawnRule};
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::save::off;
        for seed in 0..=255 {
            let id = MapId::parse("MAPX20").unwrap();
            let mut p = PlayerRecord::empty();
            p.set_pos(10, 10);
            p.set_hits(9999);
            p.set_byte(off::STR, 0x99);
            p.set_armor(5, 1);
            let mut st = PlayState::new(p, WorldMap::parse_named(&vec![112; 4096], Some(id)).unwrap(), id);
            st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
            st.combat_rng = CombatRng::seeded(seed);
            st.monsters.set_slot(31, MonsterSlot { x: 11, y: 10, hits: 16, cell: 48, terrain: 112 });
            st.map.set_cell(11, 10, 48);
            let mut control = st.clone();
            control.player.set_ready_armor(6);
            control.finish_turn();
            assert!(complete_equipment(&mut st, &Exe::unchecked(vec![]), EquipmentKind::Armor, b'6'));
            assert_eq!(st.player.hits(), control.player.hits());
            assert_eq!(st.combat_rng.state, control.combat_rng.state);
            assert_eq!(st.monsters, control.monsters);
            assert_eq!(st.map, control.map);
        }
    }
    #[test]
    fn shop_direction_prompts_and_quotes_do_not_tick_but_failure_and_payment_each_tick_once() {
        use u2_assets::battle::{CombatRng, OverheadRules, SpawnRule};
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::save::off;
        use u2_assets::shops::{ShopKind, ShopRules};
        let id = MapId::parse("MAPX22").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_food_hundredths(123456);
        p.set_gold(21);
        p.set_byte(off::CHA, 0x99);
        let mut st = PlayState::new(p, WorldMap::parse_named(&vec![112; 4096], Some(id)).unwrap(), id);
        st.map.set_cell(11, 10, 128);
        st.map.set_cell(12, 10, 104);
        st.monsters.set_slot(31, MonsterSlot { x: 15, y: 10, hits: 16, cell: 48, terrain: 112 });
        st.monsters.set_behavior(31, 1);
        st.map.set_cell(15, 10, 48);
        st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
        st.combat_rng = CombatRng::seeded(0);
        let exe = Exe::unchecked(vec![]);
        let rules = ShopRules { seed: 7, rank_offset: 9, food_rank: 2, horse_rank: 5 };
        assert_eq!(st.transact(), TurnResult::NeedDirection);
        assert_eq!(st.turns, 0);
        assert_eq!(st.direction(1, 0), TurnResult::Shop { kind: ShopKind::Weapons });
        let mut session = open_shop(&mut st, &exe, rules, ShopKind::Weapons).unwrap();
        for key in [0, 27, b'W'] {
            assert_eq!(session.input(&mut st.player, key), None);
        }
        assert_eq!(st.turns, 0);
        assert_eq!(st.monsters.slot(31).x, 15);
        let outcome = session.input(&mut st.player, b'9').unwrap();
        finish_shop(&mut st, &exe, outcome);
        assert_eq!(st.turns, 1);
        assert_eq!(st.monsters.slot(31).x, 14);
        assert_eq!(st.player.gold(), 21);
        let mut session = open_shop(&mut st, &exe, rules, ShopKind::Weapons).unwrap();
        assert_eq!(session.input(&mut st.player, b'1'), None);
        assert_eq!(session.quote.unwrap().cost, 21);
        assert_eq!(st.turns, 1);
        let outcome = session.input(&mut st.player, b'Y').unwrap();
        finish_shop(&mut st, &exe, outcome);
        assert_eq!(st.turns, 2);
        assert_eq!(st.monsters.slot(31).x, 13);
        assert_eq!(st.player.gold(), 0);
        assert_eq!(st.player.weapon(0), 1);
        assert_eq!(st.player.food_hundredths(), 123456);
    }
    #[test]
    fn owned_retail_delivery_equipment_exit_and_save_resume_use_only_temporary_files() {
        use u2_assets::map::WorldMap;
        use u2_assets::save::off;
        use u2_assets::shops::ShopKind;
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let exe = owned.load_exe().unwrap();
        let rules = exe.shop_rules().unwrap();
        let dir = std::env::temp_dir().join(format!("u2-retail-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let world = MapId::parse("MAPX20").unwrap();
        let town = MapId::parse("MAPX22").unwrap();
        let raw = vec![8; 4096];
        std::fs::write(dir.join(world.file_name()), &raw).unwrap();
        std::fs::write(dir.join(world.mon_name()), vec![0; 256]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(world).unwrap();
        p.set_pos(10, 10);
        p.set_transport(u2_assets::rules::TransportKind::Foot);
        p.set_food_hundredths(123456);
        p.set_gold(9999);
        p.set_hits(9999);
        p.set_weapon(0, 0);
        p.set_armor(0, 0);
        p.set_spell(6, 0);
        p.set_byte(off::CHA, 0x99);
        p.set_byte(off::INT, 0x99);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        let mut st = PlayState::new(p, WorldMap::parse_named(&raw, Some(world)).unwrap(), world);
        st.map.set_cell(10, 10, 24);
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: town });
        st.arrive(town, WorldMap::parse_named(&raw, Some(town)).unwrap(), MapMonsters::empty(), None);
        let mut paid = 0;
        for (kind, choice) in [(ShopKind::Weapons, b'1'), (ShopKind::Armour, b'1'), (ShopKind::Wizard, b'4'), (ShopKind::Food, b'0'), (ShopKind::Transport, b'0')] {
            st.player.set_byte(off::CLASS, 2);
            let mut session = open_shop(&mut st, &exe, rules, kind).unwrap();
            if session.quote.is_none() {
                assert_eq!(session.input(&mut st.player, choice), None);
            }
            paid += session.quote.unwrap().cost;
            let outcome = session.input(&mut st.player, b'Y').unwrap();
            assert!(matches!(outcome, ShopOutcome::Bought(_)));
            finish_shop(&mut st, &exe, outcome);
        }
        st.arrive(world, WorldMap::parse_named(&raw, Some(world)).unwrap(), MapMonsters::empty(), None);
        for (kind, key) in [(EquipmentKind::Weapon, b'1'), (EquipmentKind::Armor, b'1'), (EquipmentKind::Spell, b'7')] {
            assert!(complete_equipment(&mut st, &exe, kind, key));
        }
        save_game(&g, &mut st);
        assert!(saved_ok(&st), "{}", st.message);
        let saved = g.load_player().unwrap();
        assert_eq!(saved.gold(), 9999 - paid);
        assert_eq!(saved.food_hundredths(), 133456);
        assert_eq!((saved.weapon(0), saved.armor(0), saved.spell(6)), (1, 1, 5));
        assert_eq!((saved.ready_weapon(), saved.ready_armor(), saved.ready_spell()), (1, 1, 7));
        assert_eq!(saved.transport().unwrap(), u2_assets::rules::TransportKind::Horse);
        assert_eq!(saved.class(), Some(u2_assets::save::Class::Wizard));
        assert_eq!(std::fs::read(dir.join(world.file_name())).unwrap(), raw);
        assert_eq!(std::fs::read(dir.join(world.mon_name())).unwrap(), vec![0; 256]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn services_are_modal_and_only_completion_runs_one_ai_phase_without_food() {
        use u2_assets::battle::{CombatRng, OverheadRules, SpawnRule};
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        let id = MapId::parse("MAPX32").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_food_hundredths(123456);
        p.set_gold(100);
        let mut st = PlayState::new(p, WorldMap::parse_named(&vec![112; 4096], Some(id)).unwrap(), id);
        st.monsters.set_slot(31, MonsterSlot { x: 15, y: 10, hits: 16, cell: 48, terrain: 112 });
        st.monsters.set_behavior(31, 1);
        st.map.set_cell(15, 10, 48);
        st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
        st.combat_rng = CombatRng::seeded(0);
        let exe = Exe::unchecked(vec![]);
        let rules = ServiceRules { drink_cost: 5, tribute_cost: 50, hotel_select: true };
        assert_eq!(st.offer(), TurnResult::NeedDirection);
        assert_eq!(st.turns, 0);
        assert_eq!(st.direction(1, 0), TurnResult::Blocked);
        apply_result(&GameDir::new(std::env::temp_dir()).unwrap(), &mut st, TurnResult::Blocked);
        assert_eq!(st.turns, 1);
        let mut session = open_service(&mut st, &exe, rules, ServiceKind::Offer { behavior: 0x84 }).unwrap();
        for key in [0, 27, b'Q'] {
            assert_eq!(session.input(&mut st.player, key, &mut st.combat_rng), None);
        }
        assert_eq!(st.turns, 1);
        assert_eq!(st.monsters.slot(31).x, 14);
        assert_eq!(session.input(&mut st.player, b'1', &mut st.combat_rng), None);
        assert_eq!(st.player.gold(), 0);
        assert_eq!(st.turns, 1);
        let outcome = session.input(&mut st.player, b'6', &mut st.combat_rng).unwrap();
        finish_service(&mut st, &exe, outcome);
        assert_eq!(st.turns, 2);
        assert_eq!(st.monsters.slot(31).x, 13);
        let mut session = open_service(&mut st, &exe, rules, ServiceKind::Oracle).unwrap();
        let outcome = session.input(&mut st.player, b'1', &mut st.combat_rng).unwrap();
        assert_eq!(outcome, ServiceOutcome::Unaffordable);
        finish_service(&mut st, &exe, outcome);
        assert_eq!(st.turns, 3);
        assert_eq!(st.monsters.slot(31).x, 12);
        assert_eq!(st.player.food_hundredths(), 123456);
    }
    #[test]
    fn owned_services_quest_equipment_and_temporary_save_resume_preserve_effects() {
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::save::off;
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let master = owned.read("PLAYER").unwrap();
        let exe = owned.load_exe().unwrap();
        let rules = exe.service_rules(owned.hotel_selection().unwrap()).unwrap();
        let world = MapId::parse("MAPX30").unwrap();
        let castle = MapId::parse("MAPX33").unwrap();
        let town = MapId::parse("MAPX32").unwrap();
        let raw = vec![8; 4096];
        let dir = std::env::temp_dir().join(format!("u2-service-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(world.file_name()), &raw).unwrap();
        std::fs::write(dir.join(world.mon_name()), vec![0; 256]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(world).unwrap();
        p.set_pos(10, 10);
        p.set_transport(u2_assets::rules::TransportKind::Foot);
        p.set_gold(9999);
        p.set_hits(4999);
        p.set_food_hundredths(123456);
        p.set_byte(off::PLANET_STATE, 9);
        p.set_byte(off::RING_QUEST, 0);
        p.set_item(0, 0);
        p.set_weapon(8, 0);
        p.set_byte(off::AGI, 0x99);
        let mut st = PlayState::new(p, WorldMap::parse_named(&raw, Some(world)).unwrap(), world);
        // Deliberately staged castle/planet state: tests the transaction, NOT
        // normal space progression, which remains a release blocker.
        st.map.set_cell(10, 10, 32);
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: castle });
        st.arrive(castle, WorldMap::parse_named(&raw, Some(castle)).unwrap(), MapMonsters::empty(), Some(owned.load_talk(castle).unwrap()));
        st.player.set_pos(31, 31);
        st.monsters.set_slot(31, MonsterSlot { x: 32, y: 31, hits: 99, cell: 108, terrain: 8 });
        st.monsters.set_behavior(31, 0x81);
        st.transact();
        let TurnResult::Service { kind } = st.direction(1, 0) else { panic!("NPC dispatch") };
        assert!(open_service(&mut st, &exe, rules, kind).is_none());
        assert_eq!(st.player.byte(off::RING_QUEST), 1);
        assert_eq!(st.player.gold(), 9999);
        st.player.set_pos(0, 0);
        let result = st.try_move(-1, 0);
        apply_result(&g, &mut st, result);
        st.map.set_cell(10, 10, 24);
        assert_eq!(st.enter(), TurnResult::NeedPlace { dest: town });
        st.arrive(town, WorldMap::parse_named(&raw, Some(town)).unwrap(), MapMonsters::empty(), Some(owned.load_talk(town).unwrap()));
        for (kind, keys) in [
            (ServiceKind::Npc { cell: 108, behavior: 0 }, &b""[..]),
            (ServiceKind::Pub, &b"1"[..]),
            (ServiceKind::Oracle, &b"1"[..]),
            (ServiceKind::Offer { behavior: 0x81 }, &b"5"[..]),
            (ServiceKind::Offer { behavior: 0x82 }, &b"5"[..]),
            (ServiceKind::Offer { behavior: 0x84 }, &b"16"[..]),
        ] {
            if let Some(mut session) = open_service(&mut st, &exe, rules, kind) {
                for &key in keys {
                    if let Some(outcome) = session.input(&mut st.player, key, &mut st.combat_rng) {
                        finish_service(&mut st, &exe, outcome);
                        break;
                    }
                }
            }
        }
        assert_eq!(st.player.weapon(8), 1);
        assert_eq!(st.player.item(0), 1);
        assert_eq!(st.player.hits(), 5299);
        assert_eq!(st.player.gold(), 9999 - rules.tribute_cost - rules.drink_cost - 1200);
        assert_eq!(st.player.food_hundredths(), 123456);
        st.player.set_pos(0, 0);
        let result = st.try_move(-1, 0);
        apply_result(&g, &mut st, result);
        assert!(complete_equipment(&mut st, &exe, EquipmentKind::Weapon, b'9'));
        save_game(&g, &mut st);
        assert!(saved_ok(&st), "{}", st.message);
        let saved = g.load_player().unwrap();
        assert_eq!(saved.raw, st.player.raw);
        assert_eq!(saved.byte(off::RING_QUEST), 1);
        assert_eq!(saved.item(0), 1);
        assert_eq!(saved.weapon(8), 1);
        assert_eq!(saved.ready_weapon(), 9);
        assert_eq!(owned.read("PLAYER").unwrap(), master);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn owned_ground_craft_save_resume_dismount_and_reboard_use_temporary_files() {
        use u2_assets::map::WorldMap;
        use u2_assets::rules::TransportKind;
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let master = owned.read("PLAYER").unwrap();
        let id = MapId::parse("MAPX20").unwrap();
        let dir = std::env::temp_dir().join(format!("u2-craft-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(id.file_name()), vec![8; 4096]).unwrap();
        std::fs::write(dir.join(id.mon_name()), vec![0; 256]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        for (kind, raw, ground, gate) in [(TransportKind::Horse, 68, 8, None), (TransportKind::Ship, 72, 0, Some(12)), (TransportKind::Plane, 76, 8, Some(9)), (TransportKind::Rocket, 80, 8, Some(7))]
        {
            let mut p = owned.load_player().unwrap();
            p.set_map_id(id).unwrap();
            p.set_pos(10, 10);
            p.set_transport(TransportKind::Foot);
            p.set_food_hundredths(123456);
            if let Some(index) = gate {
                p.set_item(index, 99);
            }
            let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
            map.set_cell(10, 10, raw);
            let mut st = PlayState::new(p, map, id);
            assert_eq!(st.board(), TurnResult::Boarded(kind));
            assert_eq!(st.map.cell(10, 10), ground);
            save_game(&g, &mut st);
            assert!(saved_ok(&st), "{}", st.message);
            let p = g.load_player().unwrap();
            assert_eq!(p.transport(), Some(kind));
            let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("world") };
            assert_eq!(map.cell(10, 10), ground);
            let mut resumed = PlayState::new(p, map, id);
            assert_eq!(resumed.transport, kind);
            assert_eq!(resumed.exit_craft(), TurnResult::Dismounted);
            assert_eq!(resumed.map.cell(10, 10), raw);
            assert_eq!((resumed.player.x(), resumed.player.y()), (10, 10));
            save_game(&g, &mut resumed);
            assert!(saved_ok(&resumed), "{}", resumed.message);
            assert_eq!(g.load_player().unwrap().transport(), Some(TransportKind::Foot));
            assert_eq!(resumed.board(), TurnResult::Boarded(kind));
            assert_eq!(resumed.map.cell(10, 10), ground);
            assert_eq!(resumed.player.food_hundredths(), 123456);
            if let Some(index) = gate {
                assert_eq!(resumed.player.item(index), 99);
            }
        }
        assert_eq!(owned.read("PLAYER").unwrap(), master);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn ground_board_and_exit_successes_and_rejections_tick_exactly_once_without_food() {
        use u2_assets::battle::{OverheadRules, SpawnRule};
        use u2_assets::map::WorldMap;
        use u2_assets::monsters::MonsterSlot;
        use u2_assets::rules::TransportKind;
        let dir = std::env::temp_dir().join(format!("u2-craft-phase-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let id = MapId::parse("MAPX22").unwrap();
        for (cell, kind, exit) in
            [(8, TransportKind::Foot, false), (72, TransportKind::Foot, false), (68, TransportKind::Foot, false), (112, TransportKind::Horse, true), (8, TransportKind::Horse, true)]
        {
            let mut p = PlayerRecord::empty();
            p.set_map_id(id).unwrap();
            p.set_pos(10, 10);
            p.set_hits(9999);
            p.set_food_hundredths(123456);
            p.set_transport(kind);
            let mut st = PlayState::new(p, WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap(), id);
            st.map.set_cell(10, 10, cell);
            st.monsters.set_slot(31, MonsterSlot { x: 15, y: 10, hits: 16, cell: 48, terrain: 8 });
            st.monsters.set_behavior(31, 1);
            st.map.set_cell(15, 10, 48);
            st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
            let r = if exit { st.exit_craft() } else { st.board() };
            apply_result(&g, &mut st, r);
            assert_eq!(st.turns, 1);
            assert_eq!(st.monsters.slot(31).x, 14);
            assert_eq!(st.player.food_hundredths(), 123456);
            assert_eq!((st.player.x(), st.player.y()), (10, 10));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn plane_modal_polls_freeze_ai_rng_status_and_food_until_one_landing_phase() {
        use u2_assets::{
            battle::{CombatRng, OverheadRules, SpawnRule},
            flight::{FlightInput, Heading},
            map::WorldMap,
            monsters::MonsterSlot,
            rules::TransportKind,
        };
        let id = MapId::parse("MAPX22").unwrap();
        let mut p = PlayerRecord::empty();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_hits(9999);
        p.set_food_hundredths(123456);
        p.set_transport(TransportKind::Plane);
        p.set_item(11, 1);
        let mut st = PlayState::new(p, WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap(), id);
        st.monsters.set_slot(31, MonsterSlot { x: 15, y: 10, hits: 16, cell: 48, terrain: 8 });
        st.monsters.set_behavior(31, 1);
        st.map.set_cell(15, 10, 48);
        st.combat_rules = Some(OverheadRules { spawns: [SpawnRule { terrain: 0, cell: 48, hits: 16 }; 9] });
        st.combat_rng = CombatRng::seeded(0);
        st.combat_status.legs = 4;
        let g = GameDir::new(std::env::temp_dir()).unwrap();
        let r = st.launch();
        assert_eq!(r, TurnResult::FlightStarted);
        apply_result(&g, &mut st, r);
        let rng = st.combat_rng.state;
        let mon = st.monsters.clone();
        for input in [FlightInput::Continue, flight_input(Keycode::Q), flight_input(Keycode::Escape), FlightInput::Heading(Heading::South)] {
            let r = st.flight_poll(input);
            assert_eq!(r, TurnResult::FlightContinuing);
            apply_result(&g, &mut st, r);
            assert_eq!(st.monsters, mon);
            assert_eq!(st.combat_rng.state, rng);
            assert_eq!(st.turns, 0);
            assert_eq!(st.player.food_hundredths(), 123456);
            assert_eq!(st.combat_status.legs, 4);
        }
        let r = st.flight_poll(FlightInput::Land);
        assert_eq!(r, TurnResult::Passed);
        apply_result(&g, &mut st, r);
        assert!(st.flight.is_none());
        assert_eq!(st.turns, 1);
        assert_eq!(st.combat_status.legs, 3);
        assert_eq!(st.monsters.slot(31).x, 14);
        assert_eq!(st.player.food_hundredths(), 123456);
        assert_eq!(st.transport, TransportKind::Plane);
    }
    #[test]
    fn owned_plane_board_fly_land_save_resume_and_dismount_use_only_temporary_files() {
        use u2_assets::{
            flight::{FlightInput, Heading},
            map::WorldMap,
            rules::TransportKind,
        };
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let master = owned.read("PLAYER").unwrap();
        let id = MapId::parse("MAPX40").unwrap();
        let dir = std::env::temp_dir().join(format!("u2-flight-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(id.file_name()), vec![8; 4096]).unwrap();
        std::fs::write(dir.join(id.mon_name()), vec![0; 256]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(id).unwrap();
        p.set_pos(10, 10);
        p.set_transport(TransportKind::Foot);
        p.set_item(9, 1);
        p.set_item(11, 1);
        p.set_food_hundredths(123456);
        let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        map.set_cell(10, 10, 76);
        map.set_cell(11, 10, 0);
        let mut st = PlayState::new(p, map, id);
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Plane));
        assert_eq!(st.launch(), TurnResult::FlightStarted);
        assert_eq!(st.flight_poll(FlightInput::Heading(Heading::East)), TurnResult::FlightContinuing);
        assert_eq!(st.flight_poll(FlightInput::Land), TurnResult::FlightContinuing);
        assert_eq!((st.player.x(), st.player.y()), (12, 10));
        save_game(&g, &mut st);
        assert!(st.message.starts_with("Land before saving"));
        assert!(!dir.join("PLAYER.U2").exists());
        assert_eq!(st.flight_poll(FlightInput::Land), TurnResult::Passed);
        save_game(&g, &mut st);
        let p = g.load_player().unwrap();
        assert_eq!(p.transport(), Some(TransportKind::Plane));
        assert_eq!((p.x(), p.y()), (12, 10));
        assert_eq!(p.food_hundredths(), 123456);
        assert_eq!((p.item(9), p.item(11)), (1, 1));
        let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("world") };
        assert_eq!(map.cell(10, 10), 8);
        let mut resumed = PlayState::new(p, map, id);
        assert!(resumed.flight.is_none());
        assert_eq!(resumed.exit_craft(), TurnResult::Dismounted);
        assert_eq!(resumed.map.cell(12, 10), 76);
        save_game(&g, &mut resumed);
        assert_eq!(g.load_player().unwrap().transport(), Some(TransportKind::Foot));
        assert_eq!(owned.read("PLAYER").unwrap(), master);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn owned_airport_plane_flight_exits_to_saved_planet_and_saves_grounded_craft() {
        use u2_assets::{flight::FlightInput, rules::TransportKind};
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let master = owned.read("PLAYER").unwrap();
        let world = MapId::parse("MAPX40").unwrap();
        let village = MapId::parse("MAPX41").unwrap();
        let dir = std::env::temp_dir().join(format!("u2-airport-flight-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for id in [world, village] {
            for name in [id.file_name(), id.mon_name()] {
                std::fs::write(dir.join(&name), owned.read(&name).unwrap()).unwrap();
            }
        }
        let g = GameDir::new(&dir).unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(world).unwrap();
        p.set_transport(TransportKind::Foot);
        p.set_item(9, 1);
        p.set_item(11, 1);
        p.set_food_hundredths(123456);
        let AnyMap::World(map) = g.load_play_map(world).unwrap() else { panic!("world") };
        let pos = (0..4096).find(|i| map.cell(i % 64, i / 64) / 4 == 5).unwrap();
        let home = ((pos % 64) as u8, (pos / 64) as u8);
        p.set_pos(home.0, home.1);
        let mut st = PlayState::new(p, map, world);
        let r = st.enter();
        assert_eq!(r, TurnResult::NeedPlace { dest: village });
        apply_result(&g, &mut st, r);
        assert_eq!(st.map_id, village);
        // Staged prerequisites, but no interior position/map edits: walk the
        // owned airport layout, defeat the blocking NPC and unlock its gate.
        st.player.set_keys(1);
        st.player.set_byte(u2_assets::save::off::STR, 0x99);
        st.player.set_byte(u2_assets::save::off::AGI, 0x99);
        st.player.set_ready_weapon(8);
        let start = (st.player.x() as usize, st.player.y() as usize);
        let mut queue = std::collections::VecDeque::from([start]);
        let mut previous = std::collections::HashMap::from([(start, None)]);
        let mut goal = None;
        while let Some((x, y)) = queue.pop_front() {
            if st.map.cell(x, y) == 76 {
                goal = Some((x, y));
                break;
            }
            for (dx, dy) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
                let (a, b) = (x as i32 + dx, y as i32 + dy);
                if !(1..63).contains(&a) || !(1..63).contains(&b) {
                    continue;
                }
                let pos = (a as usize, b as usize);
                let raw = st.map.cell(pos.0, pos.1);
                let allowed = u2_assets::rules::can_step(st.map.terrain(pos.0, pos.1), TransportKind::Foot) || raw == 100 || raw == 160;
                if allowed && !previous.contains_key(&pos) {
                    previous.insert(pos, Some((x, y)));
                    queue.push_back(pos);
                }
            }
        }
        let mut path = vec![];
        let mut at = goal.expect("Airport approach requires its NPC/Unlock gate, not a fabricated opening");
        while let Some(prev) = previous[&at] {
            path.push(at);
            at = prev;
        }
        path.reverse();
        let before_walk = st.player.food_hundredths();
        let step_count = path.len();
        let mut opened = 0;
        for (x, y) in path {
            let (dx, dy) = (x as i32 - st.player.x() as i32, y as i32 - st.player.y() as i32);
            if st.map.cell(x, y) == 100 {
                for _ in 0..8 {
                    assert_eq!(st.start_attack(), TurnResult::NeedDirection);
                    let r = st.direction(dx, dy);
                    assert!(matches!(r, TurnResult::Combat { .. }));
                    apply_result(&g, &mut st, r);
                    if st.map.cell(x, y) != 100 {
                        break;
                    }
                }
                assert_ne!(st.map.cell(x, y), 100);
            }
            if st.map.cell(x, y) == 160 {
                assert_eq!(st.start_unlock(), TurnResult::NeedDirection);
                let r = st.direction(dx, dy);
                apply_result(&g, &mut st, r);
                assert_ne!(st.map.cell(x, y), 160, "door unlocked");
                opened += 1;
            }
            let r = st.try_move(dx, dy);
            assert_eq!(r, TurnResult::Moved);
            apply_result(&g, &mut st, r);
        }
        assert_eq!(opened, 1);
        assert_eq!(st.player.keys(), 0);
        assert_eq!(st.player.food_hundredths(), before_walk - step_count as u32 * 19);
        let flight_food = st.player.food_hundredths();
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Plane));
        assert_eq!(st.launch(), TurnResult::FlightStarted);
        let mut exited = false;
        for _ in 0..64 {
            let r = st.flight_poll(FlightInput::Continue);
            if r == (TurnResult::NeedPlace { dest: world }) {
                apply_result(&g, &mut st, r);
                exited = true;
                break;
            }
            assert_eq!(r, TurnResult::FlightContinuing);
        }
        assert!(exited);
        assert_eq!(st.map_id, world);
        assert_eq!((st.player.x(), st.player.y()), home);
        assert!(st.flight.is_none());
        assert_eq!(st.transport, TransportKind::Plane);
        assert_eq!(st.player.food_hundredths(), flight_food);
        assert_eq!((st.player.item(9), st.player.item(11)), (1, 1));
        save_game(&g, &mut st);
        let resumed = g.load_player().unwrap();
        assert_eq!(resumed.transport(), Some(TransportKind::Plane));
        assert_eq!(resumed.map_id(), Some(world));
        assert_eq!((resumed.x(), resumed.y()), home);
        assert_eq!(owned.read("PLAYER").unwrap(), master);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Walk the owned airport from its entry to the first cell with `target`,
    /// defeating the blocking NPC and unlocking its gate (no position edits).
    fn walk_airport_to(g: &GameDir, st: &mut PlayState, target: u8) {
        use u2_assets::rules::TransportKind;
        let start = (st.player.x() as usize, st.player.y() as usize);
        let mut queue = std::collections::VecDeque::from([start]);
        let mut previous = std::collections::HashMap::from([(start, None)]);
        let mut goal = None;
        while let Some((x, y)) = queue.pop_front() {
            if st.map.cell(x, y) == target {
                goal = Some((x, y));
                break;
            }
            for (dx, dy) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
                let (a, b) = (x as i32 + dx, y as i32 + dy);
                if !(1..63).contains(&a) || !(1..63).contains(&b) {
                    continue;
                }
                let pos = (a as usize, b as usize);
                let raw = st.map.cell(pos.0, pos.1);
                let allowed = u2_assets::rules::can_step(st.map.terrain(pos.0, pos.1), TransportKind::Foot) || raw == 100 || raw == 160 || raw == target;
                if allowed && !previous.contains_key(&pos) {
                    previous.insert(pos, Some((x, y)));
                    queue.push_back(pos);
                }
            }
        }
        let mut path = vec![];
        let mut at = goal.expect("reachable airport craft");
        while let Some(prev) = previous[&at] {
            path.push(at);
            at = prev;
        }
        path.reverse();
        for (x, y) in path {
            let (dx, dy) = (x as i32 - st.player.x() as i32, y as i32 - st.player.y() as i32);
            if st.map.cell(x, y) == 100 {
                for _ in 0..8 {
                    assert_eq!(st.start_attack(), TurnResult::NeedDirection);
                    let r = st.direction(dx, dy);
                    apply_result(g, st, r);
                    if st.map.cell(x, y) != 100 {
                        break;
                    }
                }
            }
            if st.map.cell(x, y) == 160 {
                assert_eq!(st.start_unlock(), TurnResult::NeedDirection);
                let r = st.direction(dx, dy);
                apply_result(g, st, r);
            }
            let r = st.try_move(dx, dy);
            assert_eq!(r, TurnResult::Moved, "walk to {x},{y}");
            apply_result(g, st, r);
        }
    }

    /// Run non-interactive frames until the session reads the keyboard.
    fn space_until_prompt(g: &GameDir, st: &mut PlayState) -> usize {
        let mut frames = 0;
        while st.space.as_ref().is_some_and(|s| !s.reads_key()) {
            let r = st.space_poll(None);
            frames += 1;
            apply_result(g, st, r);
        }
        frames
    }
    fn space_keys(g: &GameDir, st: &mut PlayState, keys: &[u2_assets::rocket::SpaceKey]) -> TurnResult {
        let mut last = TurnResult::SpaceContinuing;
        for &k in keys {
            space_until_prompt(g, st);
            last = st.space_poll(Some(k));
            if matches!(last, TurnResult::NeedLanding { .. }) {
                return last;
            }
            apply_result(g, st, last.clone());
        }
        last
    }
    fn set_down_on_grass(g: &GameDir, st: &mut PlayState) {
        while st.map.cell(st.player.x() as usize, st.player.y() as usize) & 0x7F != 8 {
            st.landing_step();
        }
        let r = st.landing_key();
        assert_eq!(r, TurnResult::Passed);
        // 0x3B94: the original prints nothing for a grass landing; 0x0C33 ends the line.
        assert!(st.message.is_empty());
        assert_eq!(st.printed.last(), Some(&u2_assets::items::Out::Char(0x0D)));
        apply_result(g, st, r);
        assert!(st.landing.is_none() && st.alive());
    }

    #[test]
    fn owned_rocket_trip_to_a_planet_and_back_saves_resumes_and_keeps_worlds() {
        use u2_assets::{rocket::SpaceKey, rules::TransportKind, save::off};
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let master = owned.read("PLAYER").unwrap();
        let earth = MapId::parse("MAPX40").unwrap();
        let airport = MapId::parse("MAPX41").unwrap();
        let dir = std::env::temp_dir().join(format!("u2-rocket-trip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut ids = vec![earth, airport];
        ids.extend((1..10).map(|n| MapId { group: u2_assets::map::MapGroup::G, number: n * 10 }));
        for id in ids {
            for name in [id.file_name(), id.mon_name()] {
                std::fs::write(dir.join(&name), owned.read(&name).unwrap()).unwrap();
            }
        }
        std::fs::write(dir.join("ULTIMAII.EXE"), owned.read("ULTIMAII.EXE").unwrap()).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let exe = g.load_exe().unwrap();
        let rules = exe.space_rules().unwrap();
        let mut p = owned.load_player().unwrap();
        p.set_map_id(earth).unwrap();
        p.set_transport(TransportKind::Foot);
        // Staged prerequisites: Ankh to board, fuel, power armour, fighting stats.
        p.set_item(7, 1);
        p.set_item(15, 12);
        p.set_armor(5, 1);
        p.set_ready_armor(6);
        p.set_keys(1);
        p.set_byte(off::STR, 0x99);
        p.set_byte(off::AGI, 0x99);
        p.set_ready_weapon(8);
        p.set_food_hundredths(500000);
        p.set_byte(off::PLANET_STATE, 0);
        let AnyMap::World(map) = g.load_play_map(earth).unwrap() else { panic!("world") };
        let pos = (0..4096).find(|i| map.cell(i % 64, i / 64) / 4 == 5).unwrap();
        p.set_pos((pos % 64) as u8, (pos / 64) as u8);
        let earth_mon = g.load_play_monsters(earth).unwrap();
        let mut st = PlayState::new(p, map, earth);
        st.monsters = earth_mon;
        st.space_rules = Some(rules.clone());
        let r = st.enter();
        apply_result(&g, &mut st, r);
        assert_eq!(st.map_id, airport);
        walk_airport_to(&g, &mut st, 80);
        let pad = (st.player.x(), st.player.y());
        assert_eq!(st.board(), TurnResult::Boarded(TransportKind::Rocket));
        let food = st.player.food_hundredths();
        // Launch from the settlement: no departure point is recorded there.
        assert_eq!(st.launch(), TurnResult::SpaceStarted);
        assert_eq!(st.player.item(15), 11);
        assert_eq!(space_until_prompt(&g, &mut st), 256);
        assert_eq!(st.player.byte(off::PLANET_STATE), 0);
        let mars = rules.planet_coords(3);
        let mut keys = vec![SpaceKey::Left, SpaceKey::Climb, SpaceKey::Other, SpaceKey::Hyperwarp];
        keys.extend(mars.iter().map(|&d| SpaceKey::Digit(d)));
        space_keys(&g, &mut st, &keys);
        assert_eq!(space_until_prompt(&g, &mut st), 32 + 256);
        assert_eq!(st.player.item(15), 10);
        assert_eq!(st.player.byte(off::PLANET_STATE), 3);
        assert!(!st.has_cached_world(MapId::parse("MAPG30").unwrap()));
        let r = space_keys(&g, &mut st, &[SpaceKey::Land]);
        assert_eq!(r, TurnResult::NeedLanding { dest: MapId::parse("MAPG30").unwrap() });
        apply_result(&g, &mut st, r);
        assert!(st.landing.is_some() && st.space.is_none());
        set_down_on_grass(&g, &mut st);
        let mars_id = MapId::parse("MAPG30").unwrap();
        let landed = (st.player.x(), st.player.y());
        assert_eq!(st.map_id, mars_id);
        assert_eq!(st.transport, TransportKind::Rocket);
        assert_eq!(st.player.food_hundredths(), food, "space costs no food");
        assert_eq!([st.player.byte(off::ROCKET_FLAG), st.player.byte(off::ROCKET_X), st.player.byte(off::ROCKET_Y)], [1, landed.0, landed.1]);
        // Earth (with the airport's departure state) is cached, not discarded.
        assert!(st.visited_worlds.iter().any(|(id, _, _)| *id == earth));
        save_game(&g, &mut st);
        assert!(saved_ok(&st), "{}", st.message);
        let resumed = g.load_player().unwrap();
        assert_eq!(resumed.map_id(), Some(mars_id));
        assert_eq!(resumed.transport(), Some(TransportKind::Rocket));
        assert_eq!((resumed.x(), resumed.y(), resumed.byte(off::PLANET_STATE), resumed.item(15)), (landed.0, landed.1, 3, 10));
        assert_eq!(pick_planet(&g, None, &resumed).unwrap(), mars_id);
        // Resume on Mars, relaunch and return to the cached Earth.
        let AnyMap::World(mars_map) = g.load_play_map(mars_id).unwrap() else { panic!() };
        let mut st = PlayState::new(resumed, mars_map, mars_id);
        st.monsters = g.load_play_monsters(mars_id).unwrap();
        st.space_rules = Some(rules.clone());
        let AnyMap::World(saved_earth) = g.load_play_map(earth).unwrap() else { panic!() };
        st.visited_worlds.push((earth, saved_earth, g.load_play_monsters(earth).unwrap()));
        assert_eq!(st.launch(), TurnResult::SpaceStarted);
        space_until_prompt(&g, &mut st);
        assert_eq!(st.player.byte(off::PLANET_STATE), 3);
        let mut keys = vec![SpaceKey::Hyperwarp];
        keys.extend(rules.planet_coords(0).iter().map(|&d| SpaceKey::Digit(d)));
        space_keys(&g, &mut st, &keys);
        space_until_prompt(&g, &mut st);
        assert_eq!(st.player.byte(off::PLANET_STATE), 0);
        assert!(st.has_cached_world(earth));
        let r = space_keys(&g, &mut st, &[SpaceKey::Land]);
        assert_eq!(r, TurnResult::NeedLanding { dest: earth });
        apply_result(&g, &mut st, r);
        set_down_on_grass(&g, &mut st);
        assert_eq!(st.map_id, earth);
        assert_eq!(st.player.byte(off::ROCKET_FLAG), 0);
        assert!(st.visited_worlds.iter().any(|(id, _, _)| *id == mars_id));
        assert_eq!(st.player.item(15), 8);
        save_game(&g, &mut st);
        let back = g.load_player().unwrap();
        assert_eq!((back.map_id(), back.transport()), (Some(earth), Some(TransportKind::Rocket)));
        let _ = pad;
        assert_eq!(owned.read("PLAYER").unwrap(), master);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn owned_rocket_gates_fuel_explosion_and_crash_landing() {
        use u2_assets::{rocket::SpaceKey, rules::TransportKind, save::off};
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let g = GameDir::new(root).unwrap();
        let rules = g.load_exe().unwrap().space_rules().unwrap();
        let earth = MapId::parse("MAPX40").unwrap();
        let AnyMap::World(map) = g.load_play_map(earth).unwrap() else { panic!() };
        let mut p = g.load_player().unwrap();
        p.set_map_id(earth).unwrap();
        p.set_pos(10, 10);
        p.set_byte(off::PLANET_STATE, 0);
        p.set_transport(TransportKind::Rocket);
        p.set_item(15, 0);
        let mut st = PlayState::new(p, map.clone(), earth);
        st.space_rules = Some(rules.clone());
        assert_eq!(st.launch(), TurnResult::Passed);
        assert!(st.space.is_none());
        assert_eq!(st.exe_messages, vec![u2_assets::rocket::msg::LAUNCH_ROCKET, u2_assets::rocket::msg::INCAPABLE]);
        // Ready armour below Reflect explodes after the launch warp: the party
        // is back on the launch cell, aboard, with the fuel spent.
        st.player.set_item(15, 5);
        st.player.set_ready_armor(4);
        assert_eq!(st.launch(), TurnResult::SpaceStarted);
        let mut r = TurnResult::SpaceContinuing;
        for _ in 0..256 {
            r = st.space_poll(None);
        }
        assert_eq!(r, TurnResult::Passed);
        assert!(st.space.is_none() && st.alive());
        assert_eq!((st.map_id, st.player.x(), st.player.y(), st.transport, st.player.item(15)), (earth, 10, 10, TransportKind::Rocket, 4));
        assert_eq!(st.player.byte(off::ROCKET_FLAG), 1);
        // A key on a non-grass cell is a fatal landing.
        st.player.set_ready_armor(6);
        st.player.set_item(15, 5);
        assert_eq!(st.launch(), TurnResult::SpaceStarted);
        let r = space_keys(&g, &mut st, &[SpaceKey::Land]);
        assert_eq!(r, TurnResult::NeedLanding { dest: earth });
        apply_result(&g, &mut st, r);
        while st.map.cell(st.player.x() as usize, st.player.y() as usize) & 0x7F == 8 {
            st.landing_step();
        }
        assert_eq!(st.landing_key(), TurnResult::Dead);
        assert!(!st.alive());
        assert_eq!((st.player.hits(), st.player.food_hundredths(), st.player.gold(), st.player.experience()), (0, 0, 0, 0));
        // Owned directory is read-only here: no save attempt.
    }

    #[test]
    fn f1_menu_keys_change_options_and_save_only_the_config() {
        use u2_assets::qol::FoodUse;
        let dir = std::env::temp_dir().join(format!("u2-menu-test-{}", std::process::id()));
        let path = dir.join("ultima2-engine").join("config.toml");
        let mut s = Settings {
            qol: Qol::default(),
            path: Some(path.clone()),
            video: VideoMode::Ega,
            detected: VideoMode::Ega,
            window: None,
            geom_moved: false,
            avail: [true, true],
            bindings: Bindings::default(),
            pack: None,
            screenshot: false,
            shots_dir: None,
        };
        let mut m = s.open_menu();
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Num3), MenuFlow::Stay, "jump to Gameplay");
        assert_eq!(m.page(), u2_assets::options::Page::Gameplay);
        // Food is the last Gameplay row.
        for _ in 0..3 {
            assert_eq!(menu_event(&mut m, &mut s, Keycode::Down), MenuFlow::Stay);
        }
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Right), MenuFlow::Stay);
        assert_eq!(s.qol.food_use, FoodUse::Half);
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Num4), MenuFlow::Stay, "Controls");
        // God mode is the last Controls row.
        for _ in 0..5 {
            assert_eq!(menu_event(&mut m, &mut s, Keycode::Down), MenuFlow::Stay);
        }
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Space), MenuFlow::Stay);
        assert!(s.qol.god_mode);
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Num3), MenuFlow::Stay);
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Down), MenuFlow::Stay); // Msg delay
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Left), MenuFlow::Stay);
        assert_eq!(s.qol.message_delay, 0);
        assert_eq!(menu_event(&mut m, &mut s, Keycode::F1), MenuFlow::Close, "F1 closes");
        assert_eq!(menu_event(&mut m, &mut s, Keycode::Escape), MenuFlow::Close, "so does Esc");
        assert_eq!(s.toggle_turbo(), "Turbo on (F4)");
        let saved = Config::load(&path).qol;
        assert_eq!(saved, Qol { turbo: true, message_delay: 0, food_use: FoodUse::Half, god_mode: true, ..Qol::default() });
        // O puts the original back; the file then holds none of our keys.
        assert_eq!(menu_event(&mut m, &mut s, Keycode::O), MenuFlow::Stay);
        assert_eq!(s.qol, Qol::default());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.lines().any(|l| l.contains('=') && !l.starts_with('#')), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
        // A run without a config path (screenshots) never writes one.
        let mut none = Settings {
            qol: Qol::default(),
            path: None,
            video: VideoMode::Ega,
            detected: VideoMode::Ega,
            window: None,
            geom_moved: false,
            avail: [true, true],
            bindings: Bindings::default(),
            pack: None,
            screenshot: false,
            shots_dir: None,
        };
        none.toggle_turbo();
        assert!(none.qol.turbo);
    }

    #[test]
    fn bios_keys_follow_a_us_keyboard() {
        use u2_assets::generation::Key;
        assert_eq!(bios_key(Keycode::X, Mod::LALTMOD), Some(Key::new(0, 0x2D)));
        assert_eq!(bios_key(Keycode::R, Mod::RALTMOD), Some(Key::new(0, 0x13)));
        assert_eq!(bios_key(Keycode::M, Mod::LALTMOD), Some(Key::new(0, 0x32)));
        assert_eq!(bios_key(Keycode::Right, Mod::LCTRLMOD), Some(Key::new(0, 0x74)));
        assert_eq!(bios_key(Keycode::S, Mod::LCTRLMOD), Some(Key::new(0x13, 0x1F)));
        assert_eq!(bios_key(Keycode::A, Mod::LSHIFTMOD), Some(Key::new(b'A', 0x1E)));
        assert_eq!(bios_key(Keycode::Num1, Mod::LSHIFTMOD), Some(Key::new(b'!', 2)));
        assert_eq!(bios_key(Keycode::Kp7, Mod::NOMOD), Some(Key::new(b'7', 0x47)));
        assert_eq!(bios_key(Keycode::Return, Mod::NOMOD), Some(Key::new(0x0D, 0x1C)));
        assert_eq!(bios_key(Keycode::LShift, Mod::NOMOD), None);
    }

    #[test]
    fn owned_title_create_replaces_character_resets_worlds_plays_and_dies() {
        use u2_assets::generation::{FrontEnd, Key, Outcome, Texts};
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let owned = GameDir::new(root).unwrap();
        let dir = std::env::temp_dir().join(format!("u2-create-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("PLAYER.U2")).unwrap();
        let worlds: Vec<MapId> =
            (0..5).map(|t| MapId { group: u2_assets::map::MapGroup::X, number: t * 10 }).chain((1..10).map(|t| MapId { group: u2_assets::map::MapGroup::G, number: t * 10 })).collect();
        for id in &worlds {
            for name in [id.file_name(), id.mon_name()] {
                std::fs::write(dir.join(&name), owned.read(&name).unwrap()).unwrap();
            }
        }
        for name in ["ULTIMAII.EXE", "PLAYER", "EGATILES"] {
            std::fs::write(dir.join(name), owned.read(name).unwrap()).unwrap();
        }
        // A previous character with a modified saved world.
        let mut old = owned.read("PLAYER").unwrap();
        old.truncate(256);
        old[..3].copy_from_slice(b"Old");
        std::fs::write(dir.join("PLAYER.U2/PLAYER"), &old).unwrap();
        std::fs::write(dir.join("PLAYER.U2/MAPX20"), vec![1u8; 4096]).unwrap();
        let g = GameDir::new(&dir).unwrap();
        let t = Texts::from_exe_bytes(&g.read("ULTIMAII.EXE").unwrap()).unwrap();
        let (saved, template) = g.player_records().unwrap();
        assert!(FrontEnd::play_check(&t, &saved, &template).is_none(), "an existing character plays directly");
        let mut fe = FrontEnd::title(&t, &saved, &template);
        fe.key(&t, Key::new(b'c', 0));
        fe.key(&t, Key::new(b'y', 0));
        let mut out = Outcome::Continue;
        // Cursor creator: 15 in each statistic, then Female / Elf / Thief, Iolo, Y.
        for i in 0..6u8 {
            if i > 0 {
                fe.key(&t, Key::new(0, 0x50));
            }
            for _ in 0..5 {
                fe.key(&t, Key::new(0, 0x4D));
            }
        }
        fe.key(&t, Key::new(b' ', 0x39));
        for b in b"f24Iolo\ry" {
            out = fe.key(&t, Key::new(*b, 0));
        }
        assert_eq!(out, Outcome::Created);
        g.write_new_character(&fe.record).unwrap();
        assert_eq!(std::fs::read(dir.join("PLAYER.U2/PLAYER")).unwrap(), fe.record.to_vec());
        for id in &worlds {
            assert_eq!(std::fs::read(dir.join("PLAYER.U2").join(id.file_name())).unwrap(), owned.read(&id.file_name()).unwrap()[..4096].to_vec(), "{id} reset");
            assert_eq!(std::fs::read(dir.join("PLAYER.U2").join(id.mon_name())).unwrap().len(), 256);
        }
        let (saved, template) = g.player_records().unwrap();
        assert!(FrontEnd::play_check(&t, &saved, &template).is_none());
        let player = PlayerRecord::parse(&saved).unwrap();
        player.validate_for_play().unwrap();
        assert_eq!((player.name(), player.map_id(), player.x(), player.y()), ("Iolo", MapId::parse("MAPX20"), 20, 20));
        assert_eq!((player.hits(), player.food(), player.gold(), player.experience()), (400, 400, 400, 0));
        let id = player.map_id().unwrap();
        let AnyMap::World(world) = g.load_play_map(id).unwrap() else { panic!() };
        let mut st = PlayState::new(player, world, id);
        st.monsters = g.load_play_monsters(id).unwrap();
        st.player.set_food_hundredths(5);
        assert_eq!(st.wait(), TurnResult::Starved);
        assert!(!st.alive());
        assert_eq!(st.exe_messages, vec![u2_assets::rocket::msg::IS_DEAD]);
        assert_eq!((st.player.hits(), st.player.food(), st.player.gold(), st.player.experience()), (0, 0, 0, 0));
        save_game(&g, &mut st);
        assert_eq!(std::fs::read(dir.join("PLAYER.U2/PLAYER")).unwrap(), fe.record.to_vec(), "death is never saved");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
