//! Optional independently executed original cases, stored outside the repo.
use u2_assets::gamedir::GameDir;
use u2_assets::save::PlayerRecord;
use u2_assets::shops::{Outcome, ShopKind, ShopSession, ShopTarget};
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn kind(s: &str) -> ShopKind {
    match s {
        "Food" => ShopKind::Food,
        "Weapons" => ShopKind::Weapons,
        "Armour" => ShopKind::Armour,
        "Cleric" => ShopKind::Cleric,
        "Wizard" => ShopKind::Wizard,
        "Transport" => ShopKind::Transport,
        "Pub" => ShopKind::Pub,
        "Oracle" => ShopKind::Oracle,
        "Hotel" => ShopKind::Hotel,
        _ => panic!("kind {s}"),
    }
}
fn word(n: u16) -> Vec<u8> {
    let bcd = |n: u16| ((n / 10) * 16 + n % 10) as u8;
    vec![bcd(n / 100), bcd(n % 100)]
}
#[test]
fn original_retail_routines_match_full_player_quotes_input_and_craft() {
    let Some(path) = std::env::var_os("U2_SHOP_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("owned EXE required")).unwrap();
    let rules = g.load_exe().unwrap().shop_rules().unwrap();
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 8);
        let mut p = PlayerRecord::parse(&hex(f[2])).unwrap();
        let mut consumed = 0;
        let mut quotes = Vec::new();
        let mut craft = 0x78;
        let outcome = match ShopSession::new(kind(f[0]), &p, rules) {
            Err(outcome) => Some(outcome),
            Ok(mut session) => {
                if let Some(q) = session.quote {
                    quotes.extend(word(q.cost));
                }
                let mut outcome = None;
                for key in hex(f[1]) {
                    consumed += 1;
                    let old = session.quote;
                    outcome = session.input(&mut p, key);
                    if old.is_none() {
                        if let Some(q) = session.quote {
                            quotes.extend(word(q.cost));
                        }
                    }
                    if outcome.is_some() {
                        break;
                    }
                }
                outcome
            }
        };
        if let Some(Outcome::Bought(q)) = outcome {
            if q.kind == ShopKind::Transport {
                craft = 0x22;
            }
        }
        assert_eq!(p.raw, hex(f[3]), "case {n} {} PLAYER", f[0]);
        assert_eq!(outcome.is_some(), f[4] == "1", "case {n} completion");
        assert_eq!(consumed.to_string(), f[5], "case {n} keys");
        assert_eq!(vec![craft], hex(f[6]), "case {n} craft");
        assert_eq!(quotes, hex(f[7]), "case {n} quote");
        count += 1;
    }
    assert!(count > 0);
}
#[test]
fn original_counter_and_party_quadrant_dispatch_matches() {
    use u2_assets::map::{MapGroup, MapId, WorldMap};
    use u2_assets::monsters::MapMonsters;
    let Some(path) = std::env::var_os("U2_SHOP_DISPATCH") else { return };
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        let p = PlayerRecord::parse(&hex(f[2])).unwrap();
        let id = MapId { group: MapGroup::X, number: p.byte(0x13) * 10 + p.byte(0x14) };
        let map = WorldMap::parse_named(&hex(f[3]), Some(id)).unwrap();
        let mon = MapMonsters::parse(&hex(f[4])).unwrap();
        let got = u2_assets::shops::target(&p, id, &map, &mon, f[0].parse().unwrap(), f[1].parse().unwrap());
        let got = match got {
            ShopTarget::None => "None".into(),
            ShopTarget::Npc(_) => "Npc".into(),
            ShopTarget::Shop(k) => format!("{k:?}"),
        };
        assert_eq!(got, f[5], "case {n}");
        count += 1;
    }
    assert!(count > 0);
}
