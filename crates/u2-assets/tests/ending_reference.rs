//! Optional comparison of the ending (0x74A0) up to the first flyover frame
//! against locally generated original executions (U2_ENDING_REFERENCE). Each
//! row: RNG, MAP in, MAP after destruction, RNG out, live x/y, DS 0x12/0x13,
//! DS 0x31 and the printed bytes. No game data is stored here.
use u2_assets::battle::CombatRng;
use u2_assets::ending::{Ending, Stage, ACTOR, ROUNDS};
use u2_assets::map::WorldMap;
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
#[test]
fn independently_executed_original_ending() {
    let Some(path) = std::env::var_os("U2_ENDING_REFERENCE") else { return };
    let mut count = 0;
    for (n, line) in std::fs::read_to_string(path).unwrap().lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 8, "case {n}");
        let mut rng = CombatRng { state: hex(f[0]).try_into().unwrap() };
        let mut map = WorldMap::parse_named(&hex(f[1]), None).unwrap();
        let mut e = Ending::start();
        for _ in 0..ROUNDS {
            e.frame(&mut map, &mut rng);
        }
        assert_eq!(map.cells, hex(f[2]), "case {n} MAP");
        assert_eq!(rng.state.to_vec(), hex(f[3]), "case {n} RNG");
        e.loaded();
        e.frame(&mut map, &mut rng);
        let Stage::Flyover { x, y } = e.stage else { panic!() };
        assert_eq!(vec![x, y], hex(f[4]), "case {n} live");
        assert_eq!(vec![0xff, ACTOR], hex(f[5]), "case {n} view");
        assert_eq!(f[6], "28", "case {n} margin");
        let printed: String = hex(f[7]).iter().map(|b| (b & 0x7f) as char).collect();
        assert_eq!(e.text, printed, "case {n} text");
        count += 1;
    }
    assert!(count > 0);
}
