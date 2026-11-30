//! Optional comparisons with locally generated original-routine executions.
//! No executable bytes, tables or reference outputs are stored here. Generate
//! reference cases outside this repository and opt in via U2_COMBAT_REFERENCE;
//! each TSV row has kind/map/craft/horse-phase/dx/dy, input RNG/status/PLAYER/
//! MAP/MON hex, then expected PLAYER/MAP/MON/RNG/status hex and death flag.
use u2_assets::battle::{attack, monsters_turn, Battlefield, CombatRng, CombatStatus};
use u2_assets::gamedir::GameDir;
use u2_assets::map::{MapGroup, MapId, WorldMap};
use u2_assets::monsters::MapMonsters;
use u2_assets::rules::TransportKind;
use u2_assets::save::PlayerRecord;
fn hex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
#[test]
fn independently_executed_original_overhead_routines() {
    let Some(path) = std::env::var_os("U2_COMBAT_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let rules = g.load_exe().unwrap().overhead_combat().unwrap();
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 17, "case {n}");
        let id = MapId { group: MapGroup::X, number: f[1].parse().unwrap() };
        let transport = match f[2] {
            "0" => TransportKind::Foot,
            "34" => TransportKind::Horse,
            "36" => TransportKind::Ship,
            "38" => TransportKind::Plane,
            "40" => TransportKind::Rocket,
            _ => panic!("craft"),
        };
        let mut rng = CombatRng { state: hex(f[6]).try_into().unwrap() };
        let raw = hex(f[7]);
        let mut status = CombatStatus { freeze: raw[0], legs: raw[1], arms: raw[2], sleep: raw[3] };
        let mut p = PlayerRecord::parse(&hex(f[8])).unwrap();
        let mut map = WorldMap::parse_named(&hex(f[9]), Some(id)).unwrap();
        let mut mon = MapMonsters::parse(&hex(f[10])).unwrap();
        let died = if f[0] == "A" {
            let x = p.x() as i32 + f[4].parse::<i32>().unwrap();
            let y = p.y() as i32 + f[5].parse::<i32>().unwrap();
            attack(&mut Battlefield { player: &mut p, map: &mut map, monsters: &mut mon, id }, x, y, &mut rng);
            false
        } else {
            monsters_turn(&mut Battlefield { player: &mut p, map: &mut map, monsters: &mut mon, id }, transport, f[3] == "1", &mut status, &rules, &mut rng, true).died
        };
        for (name, got, want) in [
            ("PLAYER", p.raw.clone(), hex(f[11])),
            ("MAP", map.cells, hex(f[12])),
            ("MON", mon.raw, hex(f[13])),
            ("RNG", rng.state.to_vec(), hex(f[14])),
            ("status", vec![status.freeze, status.legs, status.arms, status.sleep], hex(f[15])),
        ] {
            if got != want {
                let diff: Vec<_> = got.iter().zip(&want).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("{i:#x}: engine={a:#x} original={b:#x}")).collect();
                panic!("case {n} {} {name}: {}", f[0], diff.join(", "));
            }
        }
        assert_eq!(died, f[16] == "1", "case {n} death");
        count += 1;
    }
    assert!(count > 0);
}
