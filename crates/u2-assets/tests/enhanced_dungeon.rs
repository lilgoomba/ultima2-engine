//! The Enhanced first-person view (SPEC §25) over real dungeon and tower
//! levels. With U2_GAME_DIR it checks every level file: walking each level,
//! the scene and the original line list agree and the Enhanced picture
//! fills the view. With U2_ENH_DUNGEON_DIR as well it writes EGA vs
//! Enhanced pictures for the evidence sheet (outside the repository).
use u2_assets::crawl::{Crawl, Tables, TurnOut};
use u2_assets::dscene::{Part, Piece};
use u2_assets::enhanced::{dungeon_view, scale_nn, Pack};
use u2_assets::palette::EGA_PALETTE;

const FILES: [(&str, u8); 10] = [("MAPG15", 5), ("MAPG45", 5), ("MAPG85", 5), ("MAPX15", 5), ("MAPX25", 5), ("MAPX35", 5), ("MAPX45", 5), ("MAPG44", 4), ("MAPX24", 4), ("MAPX34", 4)];

fn pack() -> Pack {
    Pack::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/enhanced")).unwrap()
}

/// The original picture as crawl_frame draws it: plots in colour 15 at
/// (16,16), the creature as 4×4 blocks, in the 320×160 band.
fn ega(o: &TurnOut, t: &Tables) -> Vec<u8> {
    let mut f = vec![0u8; 320 * 160];
    let mut put = |x: usize, y: usize, c: u8| {
        if x < 320 && y < 160 {
            f[y * 320 + x] = c;
        }
    };
    for &(x, y) in &o.plots {
        put(16 + x as usize, 16 + y as usize, 15);
    }
    for &(code, di, _) in &o.driver {
        if code != u2_assets::crawl::drv::MONSTER {
            continue;
        }
        for &(x, y, c) in t.monster.get(di as usize).map(Vec::as_slice).unwrap_or(&[]) {
            for by in 0..4 {
                for bx in 0..4 {
                    put(16 + 4 * x as usize + bx, 16 + 4 * y as usize + by, t.monster_colours[c as usize & 7]);
                }
            }
        }
    }
    let mut rgb = vec![0u8; 320 * 160 * 3];
    for (i, &c) in f.iter().enumerate() {
        rgb[i * 3..i * 3 + 3].copy_from_slice(&EGA_PALETTE[c as usize & 15]);
    }
    rgb
}

fn view(c: &mut Crawl, t: &Tables) -> TurnOut {
    let mut o = TurnOut::default();
    c.light = 0x96;
    c.render(&mut o, t);
    o
}

fn enhanced(orig: &[u8], o: &TurnOut, p: &Pack) -> Vec<u8> {
    let mut out = scale_nn(orig, 320, 160, 2);
    dungeon_view(&mut out, 640, 2, &o.scene, p);
    out
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}

const FACINGS: [(u8, u8); 4] = [(1, 0), (0, 1), (0xFF, 0), (0, 0xFF)];

#[test]
fn enhanced_view_covers_every_dungeon_and_tower_level() {
    let Ok(game) = std::env::var("U2_GAME_DIR") else {
        eprintln!("skipped: set U2_GAME_DIR");
        return;
    };
    let game = std::path::Path::new(&game);
    let exe = std::fs::read(game.join("ULTIMAII.EXE")).unwrap();
    let t = Tables::from_exe(&exe).unwrap().with_monster(&std::fs::read(game.join("MONSTERS")).unwrap(), &std::fs::read(game.join("ega.drv")).unwrap());
    let p = pack();
    let mut seen = std::collections::BTreeSet::new();
    let mut views = 0;
    for (name, kind) in FILES {
        let Ok(bytes) = std::fs::read(game.join(name)) else { continue };
        let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], kind);
        for level in 0..16u8 {
            for y in 0..16u8 {
                for x in 0..16u8 {
                    if c.cell(level, x, y) & 0x80 != 0 {
                        continue;
                    }
                    for (dx, dy) in FACINGS {
                        (c.level, c.x, c.y, c.dx, c.dy) = (level, x, y, dx, dy);
                        let o = view(&mut c, &t);
                        assert!(o.scene.drawn);
                        assert_eq!(o.scene.tower, kind == 4);
                        // Every piece lies inside the 256×128 view.
                        for (_, piece) in &o.scene.pieces {
                            let (x0, x1) = match piece {
                                Piece::Face { x0, x1, .. } | Piece::Box { x0, x1, .. } => (*x0, *x1),
                                Piece::Quad { quad, .. } => (quad[0].0.min(quad[3].0), quad[1].0.max(quad[2].0)),
                            };
                            assert!((0..=255).contains(&x0) && (0..=255).contains(&x1) && x0 <= x1 + 1, "{name} {piece:?}");
                            seen.insert(match piece.part() {
                                Part::Monster(_) => Part::Monster(0),
                                q => q,
                            });
                        }
                        views += 1;
                        if views % 97 == 0 {
                            let e = enhanced(&ega(&o, &t), &o, &p);
                            // The view is filled: almost no black left in it.
                            let mut black = 0;
                            for vy in 32..288 {
                                for vx in 32..544 {
                                    let i = (vy * 640 + vx) * 3;
                                    if e[i..i + 3] == [0, 0, 0] {
                                        black += 1;
                                    }
                                }
                            }
                            assert!(black < 512 * 256 / 10, "{name} L{level} ({x},{y}) {black} black pixels");
                        }
                    }
                }
            }
        }
    }
    eprintln!("{views} views; parts seen {seen:?}");
    for part in [Part::Wall, Part::Door, Part::Ladder, Part::HoleUp, Part::HoleDown, Part::Chest] {
        assert!(seen.contains(&part), "no {part:?} in any level");
    }
    if let Ok(dir) = std::env::var("U2_ENH_DUNGEON_DIR") {
        evidence(std::path::Path::new(&dir), game, &t, &p);
    }
}

/// Find a view of `want` (and optionally a creature `mon` placed ahead).
fn find(c: &mut Crawl, t: &Tables, want: Part, mon: u8, ahead: u8) -> Option<TurnOut> {
    for level in 0..16u8 {
        for y in 1..15u8 {
            for x in 1..15u8 {
                if c.cell(level, x, y) & 0x80 != 0 {
                    continue;
                }
                for (dx, dy) in FACINGS {
                    (c.level, c.x, c.y, c.dx, c.dy) = (level, x, y, dx, dy);
                    let o = view(c, t);
                    // The feature close by (within two steps), seen down a corridor.
                    let near = o.scene.pieces.iter().any(|(k, piece)| piece.part() == want && *k <= 2.5 && (want == Part::Wall || *k >= 0.5));
                    let depth = o.scene.pieces.iter().map(|p| p.0).fold(0.0f32, f32::max);
                    if near && depth >= 2.0 {
                        if mon != 0 {
                            let (ax, ay) = (x.wrapping_add(dx.wrapping_mul(ahead)) & 15, y.wrapping_add(dy.wrapping_mul(ahead)) & 15);
                            let i = u2_assets::crawl::index(level, ax, ay);
                            if c.cells[i] & 0xF0 != 0 || c.cell(level, x.wrapping_add(dx) & 15, y.wrapping_add(dy) & 15) & 0x80 != 0 {
                                continue;
                            }
                            let keep = c.cells[i];
                            c.cells[i] = mon;
                            let o = view(c, t);
                            c.cells[i] = keep;
                            return Some(o);
                        }
                        return Some(o);
                    }
                }
            }
        }
    }
    None
}

fn evidence(dir: &std::path::Path, game: &std::path::Path, t: &Tables, p: &Pack) {
    std::fs::create_dir_all(dir.join("pairs")).unwrap();
    let mut index = String::new();
    let shots: [(&str, u8, &str, Part, u8); 18] = [
        ("MAPX15", 5, "corridor", Part::Wall, 0),
        ("MAPX15", 5, "door", Part::Door, 0),
        ("MAPX15", 5, "ladder-up", Part::HoleUp, 0),
        ("MAPX15", 5, "ladder-down", Part::HoleDown, 0),
        ("MAPX15", 5, "chest", Part::Chest, 0),
        ("MAPX15", 5, "orc", Part::Wall, 1),
        ("MAPX15", 5, "ghost", Part::Wall, 2),
        ("MAPG45", 5, "carrion-creeper", Part::Wall, 3),
        ("MAPG45", 5, "viper", Part::Wall, 4),
        ("MAPG45", 5, "gremlin", Part::Wall, 5),
        ("MAPG45", 5, "daemon", Part::Wall, 6),
        ("MAPG45", 5, "balron", Part::Wall, 7),
        ("MAPX24", 4, "tower-corridor", Part::Wall, 0),
        ("MAPX24", 4, "tower-door", Part::Door, 0),
        ("MAPX24", 4, "tower-ladder", Part::HoleDown, 0),
        ("MAPX24", 4, "tower-orc", Part::Wall, 1),
        ("MAPX34", 4, "tower-chest", Part::Chest, 0),
        ("MAPX34", 4, "tower-ladder-up", Part::HoleUp, 0),
    ];
    for (file, kind, label, want, mon) in shots {
        let bytes = std::fs::read(game.join(file)).unwrap();
        let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], kind);
        // Creatures two steps ahead (the original leaves one step empty).
        // The d=1 close-ups confirm Enhanced now matches that emptiness.
        let Some(o) = find(&mut c, t, want, mon, 2) else {
            index.push_str(&format!("{file}\t{label}\tnot found\n"));
            continue;
        };
        let orig = ega(&o, t);
        write_png(&dir.join("pairs").join(format!("{file}-{label}-ega.png")), 320, 160, &orig);
        write_png(&dir.join("pairs").join(format!("{file}-{label}-enhanced.png")), 640, 320, &enhanced(&orig, &o, p));
        index.push_str(&format!("{file}\t{label}\tL{} ({},{}) d=({},{})\n", c.level, c.x, c.y, c.dx as i8, c.dy as i8));
    }
    for (file, kind, label, mon) in [("MAPX15", 5, "ghost-close", 2u8), ("MAPX24", 4, "tower-orc-close", 1)] {
        let bytes = std::fs::read(game.join(file)).unwrap();
        let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], kind);
        let o = find(&mut c, t, Part::Wall, mon, 1).unwrap();
        let orig = ega(&o, t);
        write_png(&dir.join("pairs").join(format!("{file}-{label}-ega.png")), 320, 160, &orig);
        write_png(&dir.join("pairs").join(format!("{file}-{label}-enhanced.png")), 640, 320, &enhanced(&orig, &o, p));
    }
    // A corridor walk: the longest straight run on MAPX15 level 0.
    let bytes = std::fs::read(game.join("MAPX15")).unwrap();
    let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], 5);
    let mut best = (0, 0u8, 0u8, 0u8, 0u8, 0u8);
    for level in 0..4u8 {
        for y in 0..16u8 {
            for x in 0..16u8 {
                for (dx, dy) in FACINGS {
                    let mut n = 0;
                    let (mut px, mut py) = (x, y);
                    while n < 12 && c.cell(level, px, py) & 0x80 == 0 {
                        px = px.wrapping_add(dx) & 15;
                        py = py.wrapping_add(dy) & 15;
                        n += 1;
                    }
                    if n > best.0 {
                        best = (n, level, x, y, dx, dy);
                    }
                }
            }
        }
    }
    let (n, level, x, y, dx, dy) = best;
    std::fs::create_dir_all(dir.join("walk")).unwrap();
    (c.level, c.x, c.y, c.dx, c.dy) = (level, x, y, dx, dy);
    for i in 0..n.max(1) {
        let o = view(&mut c, t);
        let orig = ega(&o, t);
        write_png(&dir.join("walk").join(format!("{i:02}-ega.png")), 320, 160, &orig);
        write_png(&dir.join("walk").join(format!("{i:02}-enhanced.png")), 640, 320, &enhanced(&orig, &o, p));
        c.x = c.x.wrapping_add(dx) & 15;
        c.y = c.y.wrapping_add(dy) & 15;
    }
    index.push_str(&format!("walk\tMAPX15 L{level} ({x},{y}) d=({},{}) {n} steps\n", dx as i8, dy as i8));
    std::fs::write(dir.join("index.tsv"), index).unwrap();
}

/// Before/after views for the drawing-quirk polish: a creature one step
/// ahead, and a row of chests. Written when U2_POLISH_DIR is set.
#[test]
fn polish_dungeon_quirk_views() {
    let Ok(dir) = std::env::var("U2_POLISH_DIR") else { return };
    let Ok(game) = std::env::var("U2_GAME_DIR") else { return };
    let tag = std::env::var("U2_POLISH_TAG").unwrap_or_else(|_| "shot".into());
    let game = std::path::Path::new(&game);
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let exe = std::fs::read(game.join("ULTIMAII.EXE")).unwrap();
    let t = Tables::from_exe(&exe).unwrap().with_monster(&std::fs::read(game.join("MONSTERS")).unwrap(), &std::fs::read(game.join("ega.drv")).unwrap());
    let p = pack();
    let write = |stem: &str, o: &TurnOut| {
        let orig = ega(o, &t);
        write_png(&dir.join(format!("{tag}-{stem}-ega.png")), 320, 160, &orig);
        write_png(&dir.join(format!("{tag}-{stem}-enhanced.png")), 640, 320, &enhanced(&orig, o, &p));
    };
    // Row of chests: MAPX34 L4 (11,1) facing east, known from earlier work.
    let bytes = std::fs::read(game.join("MAPX34")).unwrap();
    let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], 4);
    (c.level, c.x, c.y, c.dx, c.dy) = (4, 11, 1, 1, 0);
    write("chests", &view(&mut c, &t));
    // Creature one step ahead, and the same corridor with it two steps ahead.
    let bytes = std::fs::read(game.join("MAPX15")).unwrap();
    let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], 5);
    let o1 = find(&mut c, &t, Part::Wall, 2, 1).expect("d=1 ghost");
    write("monster-d1", &o1);
    let o2 = find(&mut c, &t, Part::Wall, 2, 2).expect("d=2 ghost");
    write("monster-d2", &o2);
    let parts1: Vec<_> = o1.scene.parts();
    let parts2: Vec<_> = o2.scene.parts();
    eprintln!("{tag} d1 parts {parts1:?}");
    eprintln!("{tag} d2 parts {parts2:?}");
    eprintln!(
        "{tag} chests pieces {:?}",
        view(
            &mut {
                let mut c = Crawl::enter(std::fs::read(game.join("MAPX34")).unwrap()[..4096].to_vec(), vec![0; 256], 4);
                (c.level, c.x, c.y, c.dx, c.dy) = (4, 11, 1, 1, 0);
                c
            },
            &t
        )
        .scene
        .parts()
    );
}

/// Enhanced starts the monster picture at distance 2, like the original empty
/// distance-1 picture, and a row of chests stays visible in every outline box.
#[test]
fn enhanced_matches_original_object_visibility() {
    let Ok(game) = std::env::var("U2_GAME_DIR") else {
        eprintln!("skipped: set U2_GAME_DIR");
        return;
    };
    let game = std::path::Path::new(&game);
    let exe = std::fs::read(game.join("ULTIMAII.EXE")).unwrap();
    let t = Tables::from_exe(&exe).unwrap().with_monster(&std::fs::read(game.join("MONSTERS")).unwrap(), &std::fs::read(game.join("ega.drv")).unwrap());
    let p = pack();
    let bytes = std::fs::read(game.join("MAPX15")).unwrap();
    let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], 5);
    let o1 = find(&mut c, &t, Part::Wall, 2, 1).expect("d=1 ghost cell");
    let o2 = find(&mut c, &t, Part::Wall, 2, 2).expect("d=2 ghost cell");
    assert!(!o1.scene.parts().iter().any(|part| matches!(part, Part::Monster(_))), "distance 1 must stay empty");
    assert!(o2.scene.parts().iter().any(|part| matches!(part, Part::Monster(_))), "distance 2 must still show the creature");
    let bytes = std::fs::read(game.join("MAPX34")).unwrap();
    let mut c = Crawl::enter(bytes[..4096].to_vec(), vec![0; 256], 4);
    (c.level, c.x, c.y, c.dx, c.dy) = (4, 11, 1, 1, 0);
    let o = view(&mut c, &t);
    let chests: Vec<_> = o
        .scene
        .pieces
        .iter()
        .filter_map(|(_, piece)| match piece {
            Piece::Box { part: Part::Chest, x0, y0, x1, y1, .. } => Some((*x0, *y0, *x1, *y1)),
            _ => None,
        })
        .collect();
    assert_eq!(chests.len(), 5, "the corridor has five chests");
    let img = enhanced(&ega(&o, &t), &o, &p);
    // The farthest outline is one pixel tall; the four in front of it must
    // keep a textured chest inside the original box.
    for (i, &(x0, y0, x1, y1)) in chests.iter().take(4).enumerate() {
        let mut colours = std::collections::HashSet::new();
        for y in (16 + y0 as usize) * 2..(16 + y1 as usize + 1) * 2 {
            for x in (16 + x0 as usize) * 2..(16 + x1 as usize + 1) * 2 {
                let i0 = (y * 640 + x) * 3;
                colours.insert((img[i0], img[i0 + 1], img[i0 + 2]));
            }
        }
        assert!(colours.len() >= 8, "chest {i} should stay visible in its outline box, got {} colours", colours.len());
    }
}
