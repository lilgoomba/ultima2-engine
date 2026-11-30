#![allow(clippy::format_collect)]
//! Opt-in comparison with original C)ast handler executions (0x330B, SPEC §26):
//! overhead from the letter dispatch and below ground from the dungeon loop's
//! dispatch, to 0x0C30/0x0C33 or the surface exit. Set U2_GAME_DIR and
//! U2_CAST_REFERENCE; fixtures stay outside the repository.
use u2_assets::battle::CombatRng;
use u2_assets::crawl::{cast_prefix, CastEnd, Crawl, Tables};
use u2_assets::items::Out;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn h(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

#[test]
fn cast_matches_original_executions() {
    let (Ok(game), Ok(path)) = (std::env::var("U2_GAME_DIR"), std::env::var("U2_CAST_REFERENCE")) else {
        eprintln!("skipped: set U2_GAME_DIR and U2_CAST_REFERENCE");
        return;
    };
    let game = std::path::Path::new(&game);
    let exe = std::fs::read(game.join("ULTIMAII.EXE")).unwrap();
    let t = Tables::from_exe(&exe).unwrap();
    let (mut count, mut failures) = (0, Vec::new());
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
        let mt = n(3);
        let sc = hex(f[10]);
        let mut c = Crawl { cells, mons: hex(f[12]), x: n(5), y: n(6), dx: n(7), dy: n(8), level: n(4), light: n(9), map_type: mt, view: [0; 3], scratch: [sc[0], sc[1]], opts: Default::default() };
        if mt < 4 {
            // The overhead letter dispatch (0x0BF4) clears DS:0x26 first.
            c.light = 0;
        }
        let mut player = hex(f[11]);
        let mut rng = CombatRng { state: hex(f[13]).try_into().unwrap() };
        let mut out = Vec::new();
        let mut end = CastEnd::Turn;
        if let Some(spell) = cast_prefix(&mut player, mt, &mut out, &t.names) {
            end = c.cast_spell(spell, &mut player, &mut rng, &mut out);
        }
        let mut printed = Vec::new();
        for o in &out {
            match *o {
                Out::Msg(m) => printed.extend(exe[m as usize..].iter().take_while(|&&b| b != 0)),
                Out::Char(ch) => printed.push(ch),
            }
        }
        let changed: Vec<String> = (0..4096).filter(|&a| c.cells[a] != original[a]).map(|a| format!("{a}:{}", c.cells[a])).collect();
        let mut mism = Vec::new();
        let mut chk = |name: &str, got: String, want: &str| {
            let want = if want == "-" { "" } else { want };
            if got != want {
                mism.push(format!("{name}: got {got} want {want}"));
            }
        };
        chk("boundary", if end == CastEnd::Surface { "0x3a44".into() } else { "0xc33".into() }, f[14]);
        chk("player", h(&player), f[15]);
        chk("mons", h(&c.mons), f[16]);
        chk("rng", h(&rng.state), f[17]);
        chk("cells", changed.join(","), f[18]);
        chk("pos", h(&[c.x, c.y, c.dx, c.dy]), f[19]);
        chk("level", c.level.to_string(), f[20]);
        chk("light", c.light.to_string(), f[21]);
        chk("scratch", h(&c.scratch), f[22]);
        chk("printed", h(&printed), f[23]);
        if !mism.is_empty() {
            failures.push(format!("{} spell {:02x} mt {mt}: {}", f[0], hex(f[11])[0x2d], mism.join("; ")));
        }
        count += 1;
    }
    assert!(count > 0);
    assert!(failures.is_empty(), "{} of {count} differ:\n{}", failures.len(), failures.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}
