#![allow(clippy::format_collect)]
//! Opt-in comparison with original executions of one dungeon/tower turn
//! (SPEC §25). Fixtures stay outside the repository: set U2_GAME_DIR and
//! U2_DUNGEON_REFERENCE.
use u2_assets::battle::CombatRng;
use u2_assets::crawl::{Crawl, End, Key, Tables};
use u2_assets::items::Out;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn fnv(bs: impl Iterator<Item = u8>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bs {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[test]
fn dungeon_turns_match_original_executions() {
    let (Ok(game), Ok(path)) = (std::env::var("U2_GAME_DIR"), std::env::var("U2_DUNGEON_REFERENCE")) else {
        eprintln!("skipped: set U2_GAME_DIR and U2_DUNGEON_REFERENCE");
        return;
    };
    let game = std::path::Path::new(&game);
    let exe = std::fs::read(game.join("ULTIMAII.EXE")).unwrap();
    let tables = Tables::from_exe(&exe).unwrap();
    let mut count = 0;
    let mut failures = Vec::new();
    for line in std::fs::read_to_string(&path).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let mut cells = std::fs::read(game.join(f[1])).unwrap()[..4096].to_vec();
        if f[2] != "-" {
            for kv in f[2].split(',') {
                let (a, v) = kv.split_once(':').unwrap();
                cells[a.parse::<usize>().unwrap()] = v.parse().unwrap();
            }
        }
        let original = cells.clone();
        let n = |i: usize| f[i].parse::<u8>().unwrap();
        let map_type = f[1].as_bytes()[5] - b'0';
        let mut c = Crawl { cells, mons: hex(f[12]), x: n(4), y: n(5), dx: n(6), dy: n(7), level: n(3), light: n(8), map_type, view: [0; 3], scratch: [0; 2], opts: Default::default() };
        let sc = hex(f[31]);
        c.scratch = [sc[0], sc[1]];
        c.view = [c.cell(c.level, c.x, c.y), c.cell(c.level, c.x.wrapping_add(c.dx), c.y.wrapping_add(c.dy)), c.cell(c.level, c.x.wrapping_sub(c.dx), c.y.wrapping_sub(c.dy))];
        let mut player = hex(f[11]);
        // The harness writes the saved surface position (DS 0x5A/0x5B,
        // PLAYER 0x24/0x25) after taking the input snapshot.
        player[0x24..0x26].copy_from_slice(&hex(f[24]));
        let mut rng = CombatRng { state: hex(f[13]).try_into().unwrap() };
        let mut sleep = n(9);
        let mut freeze = 0u8;
        let key = f[10].split(':').next().unwrap_or("");
        let scan = f[10].split(':').nth(1).unwrap_or("");
        let (end, out) = if sleep != 0 {
            c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &tables)
        } else {
            match (key, scan) {
                ("0", "72") => c.key(&mut player, &mut rng, &mut sleep, Key::Advance, &tables),
                ("0", "80") => c.key(&mut player, &mut rng, &mut sleep, Key::Retreat, &tables),
                ("0", "75") => c.key(&mut player, &mut rng, &mut sleep, Key::Left, &tables),
                ("0", "77") => c.key(&mut player, &mut rng, &mut sleep, Key::Right, &tables),
                ("32", _) => c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &tables),
                ("75", _) => c.ladder(&mut player, &mut rng, &mut sleep, true, &tables),
                ("68", _) => c.ladder(&mut player, &mut rng, &mut sleep, false, &tables),
                ("65", _) => c.attack(&mut player, &mut rng, &mut sleep, &tables),
                ("71", _) => c.item(&mut player, &mut rng, &mut sleep, &mut freeze, &tables, |s| s.get()),
                ("67", _) => c.cast(&mut player, &mut rng, &mut sleep, &tables),
                ("73", _) => c.item(&mut player, &mut rng, &mut sleep, &mut freeze, &tables, |s| s.ignite()),
                other => panic!("{}: key {other:?}", f[0]),
            }
        };
        let boundary = match end {
            End::Turn => "0xa6f",
            End::Death => "0xe62",
            End::Surface => "0x3a44",
        };
        let mut printed = Vec::new();
        for o in &out.out {
            match *o {
                Out::Msg(m) => printed.extend(exe[m as usize..].iter().take_while(|&&b| b != 0)),
                Out::Char(ch) => printed.push(ch),
            }
        }
        let changed: Vec<String> = (0..4096).filter(|&a| c.cells[a] != original[a]).map(|a| format!("{a}:{}", c.cells[a])).collect();
        let lines: Vec<String> = out.lines.iter().map(|l| l.iter().map(|b| format!("{b:02x}")).collect()).collect();
        let plot_hash = fnv(out.plots.iter().flat_map(|&(x, y)| [x, 0, y, 0]));
        let draws: Vec<String> = out.driver.iter().filter(|d| d.0 == 0x24).map(|d| format!("{}:{}", d.1, d.2)).collect();
        let bps: Vec<String> = out.driver.iter().map(|d| format!("{:x}", d.0)).collect();
        let printed_hex: String = printed.iter().map(|b| format!("{b:02x}")).collect();
        let mut mism = Vec::new();
        let mut chk = |name: &str, got: String, want: &str| {
            let want = if want == "-" { "" } else { want };
            if got != want {
                let at = got.bytes().zip(want.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
                let lo = at.saturating_sub(8);
                mism.push(format!("{name}@{at}: got {} want {}", &got[lo..got.len().min(at + 40)], &want[lo..want.len().min(at + 40)]));
            }
        };
        chk("boundary", boundary.into(), f[14]);
        if end != End::Surface {
            chk("player", player.iter().map(|b| format!("{b:02x}")).collect(), f[15]);
        }
        chk("mons", c.mons.iter().map(|b| format!("{b:02x}")).collect(), f[16]);
        chk("rng", rng.state.iter().map(|b| format!("{b:02x}")).collect(), f[17]);
        chk("cells", changed.join(","), f[18]);
        chk("pos", format!("{:02x}{:02x}{:02x}{:02x}", c.x, c.y, c.dx, c.dy), f[19]);
        chk("level", c.level.to_string(), f[20]);
        if end == End::Turn {
            chk("light", c.light.to_string(), f[21]);
            chk("view", c.view.iter().map(|b| format!("{b:02x}")).collect(), f[23]);
        }
        chk("sleep", sleep.to_string(), f[22]);
        chk("printed", printed_hex, f[25]);
        chk("lines", lines.join(","), f[26]);
        chk("plots", format!("{plot_hash:x}"), f[27]);
        chk("plot count", out.plots.len().to_string(), f[28]);
        chk("draws", draws.join(","), f[29]);
        chk("driver", bps.join(","), f[30]);
        chk("scratch", format!("{:02x}{:02x}", c.scratch[0], c.scratch[1]), f[32]);
        if !mism.is_empty() {
            failures.push(format!("{} ({} {}): {}", f[0], f[1], f[10], mism.join("; ")));
        }
        count += 1;
    }
    assert!(count > 0);
    assert!(failures.is_empty(), "{} of {count} differ:\n{}", failures.len(), failures.iter().take(15).cloned().collect::<Vec<_>>().join("\n"));
}
