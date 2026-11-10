//! Optional reference fixtures generated outside the repo by executing owned DOS routines.
use u2_assets::{
    flight::{self, FlightInput, Heading, Launch, PlaneFlight, Poll},
    map::WorldMap,
    rules::TransportKind,
    save::PlayerRecord,
};
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn heading(raw: &[u8]) -> Heading {
    match raw {
        [0, 255] => Heading::North,
        [0, 1] => Heading::South,
        [1, 0] => Heading::East,
        [255, 0] => Heading::West,
        _ => panic!("invalid heading"),
    }
}
#[test]
fn original_plane_launch_and_every_input_and_landing_byte_match() {
    let Some(path) = std::env::var_os("U2_FLIGHT_REFERENCE") else { return };
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, row) in rows.lines().enumerate() {
        let f: Vec<_> = row.split('\t').collect();
        let mut p = PlayerRecord::parse(&hex(f[1])).unwrap();
        let boundary: u16 = f[9].parse().unwrap();
        let mut expected = hex(f[6]);
        if f[0] == "Launch" {
            let actor: u8 = f[2].parse().unwrap();
            let kind = match actor {
                0x22 => TransportKind::Horse,
                0x24 => TransportKind::Ship,
                0x26 => TransportKind::Plane,
                _ => TransportKind::Foot,
            };
            let r = flight::launch(&p, kind);
            assert_eq!(matches!(r, Launch::Started(_)), boundary == 0x3c50, "case {n} launch");
            if let Launch::Started(state) = r {
                let (dx, dy) = state.heading.delta();
                assert_eq!(vec![dx as u8, dy as u8], hex(f[8]));
            }
            assert_eq!(p.raw, expected, "case {n} PLAYER");
        } else {
            let raw: u8 = f[4].parse().unwrap();
            let key: i16 = f[5].parse().unwrap();
            let input = match key {
                78 => FlightInput::Heading(Heading::North),
                83 => FlightInput::Heading(Heading::South),
                69 => FlightInput::Heading(Heading::East),
                87 => FlightInput::Heading(Heading::West),
                76 => FlightInput::Land,
                _ => FlightInput::Continue,
            };
            let mut map = WorldMap::parse(&vec![8; 4096]).unwrap();
            map.set_cell(p.x() as usize, p.y() as usize, raw);
            let mut state = PlaneFlight { heading: heading(&hex(f[3])) };
            let interior = p.byte(0x14) != 0;
            let outcome = state.poll(&mut p, &map, interior, input);
            assert_eq!(outcome == Poll::Landed, boundary == 0xc33, "case {n} land");
            assert_eq!(outcome == Poll::ExitInterior, boundary == 0x263e, "case {n} exit");
            expected[0x24..0x26].copy_from_slice(&hex(f[7]));
            assert_eq!(p.raw, expected, "case {n} PLAYER");
            let (dx, dy) = state.heading.delta();
            assert_eq!(vec![dx as u8, dy as u8], hex(f[8]), "case {n} heading");
        }
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn original_horizontal_unlock_costs_inventory_and_replacement_terrain_match() {
    let Some(path) = std::env::var_os("U2_UNLOCK_REFERENCE") else { return };
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, row) in rows.lines().enumerate() {
        let f: Vec<_> = row.split('\t').collect();
        let raw: u8 = f[0].parse().unwrap();
        let target: u8 = f[1].parse().unwrap();
        let dx: i32 = f[3].parse().unwrap();
        let dy: i32 = f[4].parse().unwrap();
        let mut p = PlayerRecord::parse(&hex(f[5])).unwrap();
        let mut map = WorldMap::parse(&vec![8; 4096]).unwrap();
        map.set_cell(10, 10, raw);
        let (x, y) = ((10 + dx) as usize, (10 + dy) as usize);
        map.set_cell(x, y, target);
        let result = u2_assets::doors::unlock(&mut p, &mut map, dx, dy);
        let boundary: u16 = f[8].parse().unwrap();
        assert_eq!(result == u2_assets::doors::Unlock::Opened, boundary == 0xc33, "case {n} outcome");
        assert_eq!(p.raw, hex(f[6]), "case {n} PLAYER");
        assert_eq!(map.cell(x, y).to_string(), f[7], "case {n} map");
        count += 1;
    }
    assert!(count > 0);
}

fn render(exe: &[u8], out: &[u2_assets::items::Out]) -> Vec<u8> {
    let mut printed = Vec::new();
    for o in out {
        match *o {
            u2_assets::items::Out::Msg(m) => printed.extend(exe[m as usize..].iter().take_while(|&&b| b != 0)),
            u2_assets::items::Out::Char(c) => printed.push(c),
        }
    }
    printed
}

/// L (0x3AB0) and the flight modal (0x3C5F) print the original strings. A
/// started flight continues past 0x3C50 into "\rCmd: "; 0x0C30/0x0C33 print CR.
#[test]
fn original_launch_and_flight_print_the_same_text() {
    use u2_assets::map::{MapGroup, MapId};
    use u2_assets::overworld::PlayState;
    let Some(path) = std::env::var_os("U2_FLIGHT_REFERENCE") else { return };
    let dir = std::env::var_os("U2_GAME_DIR").expect("printed text comparison requires U2_GAME_DIR");
    let exe = u2_assets::gamedir::GameDir::new(dir).unwrap().read("ULTIMAII.EXE").unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, row) in rows.lines().enumerate() {
        let f: Vec<_> = row.split('\t').collect();
        let p = PlayerRecord::parse(&hex(f[1])).unwrap();
        let boundary: u16 = f[9].parse().unwrap();
        let id = MapId { group: MapGroup::X, number: p.byte(0x13) * 10 + p.byte(0x14) };
        let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        let mut expected = hex(f[10]);
        let mut st;
        if f[0] == "Launch" {
            st = PlayState::new(p, map, id);
            st.transport = match f[2].parse::<u8>().unwrap() {
                0x22 => TransportKind::Horse,
                0x24 => TransportKind::Ship,
                0x26 => TransportKind::Plane,
                _ => TransportKind::Foot,
            };
            st.launch();
            if boundary == 0x3c50 {
                expected.extend(b"\rCmd: ");
            }
        } else {
            let raw: u8 = f[4].parse().unwrap();
            map.set_cell(p.x() as usize, p.y() as usize, raw);
            let input = match f[5].parse::<i16>().unwrap() {
                78 => FlightInput::Heading(Heading::North),
                83 => FlightInput::Heading(Heading::South),
                69 => FlightInput::Heading(Heading::East),
                87 => FlightInput::Heading(Heading::West),
                76 => FlightInput::Land,
                _ => FlightInput::Continue,
            };
            st = PlayState::new(p, map, id);
            st.transport = TransportKind::Plane;
            st.flight = Some(PlaneFlight { heading: heading(&hex(f[3])) });
            st.flight_poll(input);
        }
        if boundary == 0xc30 || boundary == 0xc33 {
            expected.push(0x0D);
        }
        let got = render(&exe, &st.printed);
        assert_eq!(got, expected, "case {n} {} printed {:?}", f[0], String::from_utf8_lossy(&got));
        count += 1;
    }
    assert!(count > 0);
}
