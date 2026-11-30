#![allow(clippy::format_collect)]
//! Optional comparisons with locally generated original-routine executions of
//! F)ire (0x37C1), A)ttack on Minax and the castle monster phase with Minax.
//! No executable bytes, tables or reference outputs are stored here. Opt in
//! via U2_FIRE_REFERENCE; each row is the combat row (17 columns) plus the
//! boundary (0xc30/0xc33/0x74a0/0xe33/0xe7f) and the printed bytes.
use u2_assets::battle::{attack, fire, monsters_turn, AttackOutcome, Battlefield, CombatRng, CombatStatus};
use u2_assets::gamedir::GameDir;
use u2_assets::map::{MapGroup, MapId, WorldMap};
use u2_assets::monsters::MapMonsters;
use u2_assets::rules::TransportKind;
use u2_assets::save::PlayerRecord;
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn dir(dx: i32, dy: i32) -> &'static str {
    match (dx, dy) {
        (0, -1) => "North",
        (0, 1) => "South",
        (1, 0) => "East",
        _ => "West",
    }
}
#[test]
fn independently_executed_original_fire_and_minax() {
    let Some(path) = std::env::var_os("U2_FIRE_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let rules = g.load_exe().unwrap().overhead_combat().unwrap();
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 19, "case {n}");
        let id = MapId { group: MapGroup::X, number: f[1].parse().unwrap() };
        let mut rng = CombatRng { state: hex(f[6]).try_into().unwrap() };
        let mut status = CombatStatus::default();
        let mut p = PlayerRecord::parse(&hex(f[8])).unwrap();
        let mut map = WorldMap::parse_named(&hex(f[9]), Some(id)).unwrap();
        let mut mon = MapMonsters::parse(&hex(f[10])).unwrap();
        let (dx, dy): (i32, i32) = (f[4].parse().unwrap(), f[5].parse().unwrap());
        let (x, y) = (p.x() as i32 + dx, p.y() as i32 + dy);
        let mut field = Battlefield { player: &mut p, map: &mut map, monsters: &mut mon, id };
        let (text, boundary, died) = match f[0] {
            "F" if f[2] != "36" => ("Fire what?".to_string(), "0xc30", false),
            "F" => {
                let o = fire(&mut field, x, y, &mut rng);
                (format!("Fire Direct-{}{}", dir(dx, dy), o.text()), if o == AttackOutcome::MinaxSlain { "0x74a0" } else { "0xc33" }, false)
            }
            "A" => {
                let o = attack(&mut field, x, y, &mut rng);
                let hit = if matches!(o, AttackOutcome::Miss) { "" } else { "--HIT!!!" };
                (format!("Attack--{}{hit}{}", dir(dx, dy), o.text()), if o == AttackOutcome::MinaxSlain { "0x74a0" } else { "0xc33" }, false)
            }
            _ => {
                let t = monsters_turn(&mut field, TransportKind::Foot, false, &mut status, &rules, &mut rng, true);
                let cries: String = t.events.iter().filter(|e| e.starts_with("Minax")).map(|e| format!("{e}\r")).collect();
                (cries, if t.died { "0xe7f" } else { "0xe33" }, t.died)
            }
        };
        for (name, got, want) in [("PLAYER", p.raw.clone(), hex(f[11])), ("MAP", map.cells, hex(f[12])), ("MON", mon.raw, hex(f[13])), ("RNG", rng.state.to_vec(), hex(f[14]))] {
            if got != want {
                let diff: Vec<_> = got.iter().zip(&want).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("{i:#x}: engine={a:#x} original={b:#x}")).collect();
                panic!("case {n} {} {name}: {}", f[0], diff.join(", "));
            }
        }
        assert_eq!(boundary, f[17], "case {n} boundary");
        assert_eq!(died, f[16] == "1", "case {n} death");
        let printed: String = if f[18] == "-" { String::new() } else { hex(f[18]).iter().map(|b| (b & 0x7f) as char).collect() };
        // Other creatures' attack lines are not part of this comparison.
        let printed = if f[0] == "T" { printed.split_inclusive('\r').filter(|l| l.starts_with("Minax")).collect() } else { printed };
        assert_eq!(text, printed, "case {n} text");
        count += 1;
    }
    assert!(count > 0);
}
