#![allow(clippy::format_collect)]
//! Optional fixtures generated outside the repo by executing the owned Upgrade
//! rocket/space routines end to end (launch, frames, keys, landing scan).
use u2_assets::{
    gamedir::GameDir,
    map::AnyMap,
    rocket::{self, LandingScan, ScanResult, Space, SpaceEvent, SpaceKey},
    save::PlayerRecord,
};
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
/// Original key bytes after its own keyboard translation; direction codes are
/// read from the user's EXE data segment, not embedded.
fn key(k: i32, dirs: &[u8]) -> Option<SpaceKey> {
    if k < 0 {
        return None;
    }
    let k = k as u8;
    Some(if k == dirs[3] {
        SpaceKey::Left
    } else if k == dirs[2] {
        SpaceKey::Right
    } else if k == dirs[0] {
        SpaceKey::Climb
    } else if k == dirs[1] {
        SpaceKey::Dive
    } else if k == b'H' {
        SpaceKey::Hyperwarp
    } else if k == b'L' {
        SpaceKey::Land
    } else if k.is_ascii_digit() {
        SpaceKey::Digit(k - b'0')
    } else {
        SpaceKey::Other
    })
}

#[test]
fn original_rocket_trips_match_end_to_end() {
    let Some(path) = std::env::var_os("U2_SPACE_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("U2_GAME_DIR with the owned files")).unwrap();
    let exe_bytes = std::fs::read(g.find("ULTIMAII.EXE").unwrap()).unwrap();
    let dirs = exe_bytes[0x7610 + 0x26E..0x7610 + 0x272].to_vec();
    let rules = g.load_exe().unwrap().space_rules().unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    let mut outcomes = std::collections::BTreeMap::new();
    for row in rows.lines() {
        let f: Vec<_> = row.split('\t').collect();
        let name = f[0];
        let mut p = PlayerRecord::parse(&hex(f[1])).unwrap();
        let live = hex(f[2]);
        p.set_pos(live[0], live[1]);
        let reads: Vec<i32> = if f[6].is_empty() { vec![] } else { f[6].split(',').map(|v| v.parse().unwrap()).collect() };
        let boundary = f[7];
        let msgs: Vec<u16> = if f[8].is_empty() { vec![] } else { f[8].split(',').map(|v| u16::from_str_radix(&v[2..], 16).unwrap()).collect() };
        let mut expected = hex(f[9]);
        let mut got_msgs = vec![rocket::msg::LAUNCH_ROCKET];
        let mut idx = 0;
        let mut space: Option<Space> = None;
        let outcome = match rocket::launch(&mut p, &rules, (live[0], live[1])) {
            rocket::Launch::Incapable => {
                got_msgs.push(rocket::msg::INCAPABLE);
                "0xc33"
            }
            rocket::Launch::Started(s) => {
                let mut s = *s;
                got_msgs.clear();
                let out = loop {
                    let k = if s.reads_key() {
                        if idx == reads.len() {
                            // The comparison stops inside the keyboard read,
                            // after that iteration's frame.
                            s.stars.step(&rules);
                            break "limit";
                        }
                        idx += 1;
                        key(reads[idx - 1], &dirs)
                    } else {
                        None
                    };
                    match s.poll(&mut p, &rules, k) {
                        SpaceEvent::Continue => {}
                        SpaceEvent::Aborted => break "0x4939",
                        SpaceEvent::Land(dest) => {
                            got_msgs.append(&mut s.messages);
                            got_msgs.push(rocket::msg::PRESS_ANY_KEY);
                            p.set_map_id(dest).unwrap();
                            let AnyMap::World(world) = g.load_play_map(dest).unwrap() else { panic!("{dest}") };
                            let mut scan = LandingScan::new();
                            break loop {
                                scan.advance();
                                p.set_pos(scan.x, scan.y);
                                if idx == reads.len() {
                                    break "limit";
                                }
                                idx += 1;
                                if reads[idx - 1] >= 0 {
                                    break match scan.land(&mut p, &world) {
                                        ScanResult::Landed => "0xc33",
                                        _ => "0xe62",
                                    };
                                }
                            };
                        }
                    }
                };
                got_msgs.append(&mut s.messages);
                space = Some(s);
                out
            }
        };
        assert_eq!(outcome, boundary, "{name}: outcome");
        assert_eq!(idx, reads.len(), "{name}: keyboard reads");
        // Fuel/Xeno/Yako/Zabo are stamped in the column-30 status block, not
        // the message window (SPEC §21). The original-trace fixture records
        // those four string IDs at launch because it hooked every print;
        // compare the message-window sequence only.
        let window = |ids: Vec<u16>| ids.into_iter().filter(|m| !matches!(*m, rocket::msg::FUEL | rocket::msg::XENO | rocket::msg::YAKO | rocket::msg::ZABO)).collect::<Vec<_>>();
        assert_eq!(window(got_msgs), window(msgs), "{name}: messages");
        if boundary == "0xe62" {
            // The comparison stops on entry to the death routine, which then
            // zeroes hits, food (with fraction), experience and gold.
            expected[0x1B..=0x23].fill(0);
        }
        let mut got = p.to_bytes();
        let got_live = [got[0x24], got[0x25]];
        for o in [0x24, 0x25] {
            got[o] = 0;
            expected[o] = 0;
        }
        assert_eq!(hex(&got.iter().map(|b| format!("{b:02x}")).collect::<String>()), expected, "{name}: PLAYER");
        assert_eq!(got_live.to_vec(), hex(f[10]), "{name}: live position");
        if let Some(s) = space {
            assert_eq!(s.coords.to_vec(), hex(f[11]), "{name}: coordinates");
            assert_eq!(s.stars.seed.to_vec(), hex(f[12]), "{name}: star generator");
            let stars = hex(f[13]);
            assert_eq!((&s.stars.x[..], &s.stars.y[..]), (&stars[..64], &stars[64..]), "{name}: starfield");
            assert_eq!([s.stars.ship.0, s.stars.ship.1].to_vec(), hex(f[14]), "{name}: ship anchor");
        }
        *outcomes.entry(boundary.to_string()).or_insert(0) += 1;
        count += 1;
    }
    eprintln!("compared {count} original rocket trips: {outcomes:?}");
    assert!(count > 0);
}
