#![allow(clippy::format_collect)]
//! Optional comparison with executions of the original G/S/V/I/N/H/J/Y
//! handlers, from the letter dispatch to the shared end-of-command. Fixtures
//! live outside the repository (U2_ITEMS_REFERENCE, with U2_GAME_DIR for the
//! owned EXE). Each row: letter, PLAYER in, map type, x, y, view byte,
//! level, generator in, monster arrays in, map fill, cell overrides, pattern
//! seed, keystrokes; then the end address, printed bytes, PLAYER out, cell
//! changes, monster arrays out, generator out, freeze, light, key reads,
//! driver call count and fingerprint.
use u2_assets::battle::CombatRng;
use u2_assets::gamedir::GameDir;
use u2_assets::generation::{speed_key, Key, Read, Texts};
use u2_assets::items::{self, End, ItemState, Out};

fn hex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn pairs(s: &str) -> Vec<(usize, u8)> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',')
        .map(|p| {
            let (a, b) = p.split_once(':').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .collect()
}

#[test]
fn item_commands_match_original_executions() {
    let Some(path) = std::env::var_os("U2_ITEMS_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let exe = g.read("ULTIMAII.EXE").unwrap();
    assert!(items::strings_present(&exe), "item strings not at the studied offsets");
    let texts = Texts::from_exe_bytes(&exe).unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, row) in rows.lines().filter(|l| !l.is_empty()).enumerate() {
        let f: Vec<&str> = row.split('\t').collect();
        let letter = f[0];
        let seed: i64 = f[11].parse().unwrap();
        let mut cells = if seed >= 0 { (0..4096u32).map(|i| ((i.wrapping_mul(40503) + seed as u32 * 977) >> 3) as u8).collect::<Vec<u8>>() } else { vec![f[9].parse::<u8>().unwrap(); 4096] };
        for (i, v) in pairs(f[10]) {
            cells[i] = v;
        }
        let before = cells.clone();
        let rng = hex(f[7]);
        let mut player = hex(f[1]);
        player[0x14] = f[2].parse().unwrap();
        let mut s = ItemState {
            player,
            cells,
            mons: hex(f[8]),
            rng: CombatRng { state: rng.try_into().unwrap() },
            x: f[3].parse().unwrap(),
            y: f[4].parse().unwrap(),
            tile: f[5].parse().unwrap(),
            level: f[6].parse().unwrap(),
            freeze: 0,
            light: 0,
            out: Vec::new(),
        };
        let keys: Vec<Key> = pairs(f[12]).into_iter().map(|(a, sc)| Key::new(a as u8, sc)).collect();
        let mut reads = 0;
        let mut plots: Vec<u8> = Vec::new();
        let mut end: Option<End> = None;
        match letter {
            "G" => end = Some(s.get()),
            "I" => end = Some(s.ignite()),
            "N" => end = Some(s.negate()),
            "H" => end = Some(s.hyper()),
            "J" => end = Some(s.jump()),
            "S" | "U" => {
                if letter == "S" {
                    s.steal_prompt();
                } else {
                    s.unlock_prompt();
                }
                for &k in &keys {
                    reads += 1;
                    speed_key(k, &mut s.player);
                    let dir = match texts.read_key(k) {
                        Read::Key(0x0E) => Some((0, -1)),
                        Read::Key(0x19) => Some((0, 1)),
                        Read::Key(0x05) => Some((1, 0)),
                        Read::Key(0x17) => Some((-1, 0)),
                        _ => None,
                    };
                    if let Some((dx, dy)) = dir {
                        end = Some(if letter == "S" { s.steal(dx, dy) } else { s.unlock(dx, dy) });
                        break;
                    }
                }
            }
            "V" => match s.view() {
                Err(e) => end = Some(e),
                Ok(list) => {
                    plots.extend([0x15, 0, 0, 0]);
                    for (x, y, c) in list {
                        plots.extend([0x21, x, y, c]);
                    }
                    plots.extend([0x39, 0, 0, 0]);
                    for &k in &keys {
                        reads += 1;
                        speed_key(k, &mut s.player);
                        if let Read::Key(_) = texts.read_key(k) {
                            end = Some(End::Turn);
                            break;
                        }
                    }
                }
            },
            "Y" => {
                s.yell_prompt();
                for &k in &keys {
                    reads += 1;
                    if s.yell_key(k.ascii) {
                        end = Some(End::Turn);
                        break;
                    }
                }
            }
            other => panic!("unknown letter {other}"),
        }
        let id = format!("row {n} ({letter})");
        let boundary = match end {
            Some(End::Turn) => "3123",
            Some(End::Beep) => "3120",
            None => "waiting",
        };
        assert_eq!(boundary, f[13], "{id}: end");
        let mut printed = Vec::new();
        for o in &s.out {
            match *o {
                Out::Msg(m) => printed.extend(exe[m as usize..].iter().take_while(|&&b| b != 0)),
                Out::Char(c) => printed.push(c),
            }
        }
        assert_eq!(printed, hex(f[14]), "{id}: printed {:?}", String::from_utf8_lossy(&printed));
        assert_eq!(s.player, hex(f[15]), "{id}: PLAYER");
        let changes: Vec<(usize, u8)> = before.iter().zip(&s.cells).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (_, &b))| (i, b)).collect();
        assert_eq!(changes, pairs(f[16]), "{id}: cells");
        assert_eq!(s.mons, hex(f[17]), "{id}: monsters");
        assert_eq!(s.rng.state.to_vec(), hex(f[18]), "{id}: generator");
        assert_eq!(s.freeze.to_string(), f[19], "{id}: freeze");
        assert_eq!(s.light.to_string(), f[20], "{id}: light");
        assert_eq!(reads.to_string(), f[21], "{id}: key reads");
        assert_eq!((plots.len() / 4).to_string(), f[22], "{id}: driver calls");
        assert_eq!(format!("{:016x}", fnv(&plots)), f[23], "{id}: driver fingerprint");
        count += 1;
    }
    assert!(count > 0);
    eprintln!("compared {count} original item-command executions");
}

/// Owned `ega.drv` function 0x21 executions (U2_VIEW_DRIVER_REFERENCE):
/// cell, x, y and the sorted pixel writes (offset:colour).
#[test]
fn helm_view_plots_match_driver_executions() {
    let Some(path) = std::env::var_os("U2_VIEW_DRIVER_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("requires owned ega.drv")).unwrap();
    let colours = items::view_colours(&g.read("ega.drv").unwrap()).unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for row in rows.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = row.split('\t').collect();
        let (cell, x, y): (u8, u8, u8) = (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap());
        let mut got = items::view_plot(&colours, x, y, cell);
        got.sort();
        let want: Vec<(usize, u8)> = pairs(f[3]);
        assert_eq!(got, want, "cell {cell} at ({x},{y})");
        count += 1;
    }
    assert!(count > 0);
    eprintln!("compared {count} driver plots");
}
