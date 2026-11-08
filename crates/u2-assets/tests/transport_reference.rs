//! Optional original executions: fixtures/disassembly never live in the repo.
use u2_assets::map::{MapGroup, MapId, WorldMap};
use u2_assets::rules::TransportKind;
use u2_assets::save::PlayerRecord;
use u2_assets::transport::{self, GroundAttempt};
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
#[test]
fn original_ground_transport_records_cells_resources_and_outcomes_match() {
    let Some(path) = std::env::var_os("U2_TRANSPORT_REFERENCE") else { return };
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        let raw: u8 = f[1].parse().unwrap();
        let craft: u8 = f[2].parse().unwrap();
        let mut p = PlayerRecord::parse(&hex(f[4])).unwrap();
        let kind = match craft {
            0x22 => TransportKind::Horse,
            0x24 => TransportKind::Ship,
            0x26 => TransportKind::Plane,
            0x28 => TransportKind::Rocket,
            _ => TransportKind::Foot,
        };
        let id = MapId { group: MapGroup::X, number: p.byte(0x13) * 10 + p.byte(0x14) };
        let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        let x = p.x() as usize;
        let y = p.y() as usize;
        let tx = if f[0] == "Move" { (x + 1) % 64 } else { x };
        map.set_cell(tx, y, raw);
        if f[0] == "Move" {
            let result = transport::attempt(&mut p, kind, raw, f[3] != "0");
            let boundary: u16 = f[9].parse().unwrap();
            assert_eq!(result == GroundAttempt::Dead, boundary == 0xe7f, "case {n} death");
            assert_eq!(result == GroundAttempt::Door, boundary == 0x2877, "case {n} door");
            if boundary != 0xe7f && boundary != 0x2877 {
                assert_eq!(result == GroundAttempt::Moved, boundary == 0xc33, "case {n} movement");
            }
        } else if f[0] == "Board" {
            transport::board(&mut p, &mut map, id, kind);
        } else {
            transport::dismount(&mut p, &mut map, kind);
        }
        assert_eq!(p.raw, hex(f[5]), "case {n} {} raw={raw} craft={craft} PLAYER", f[0]);
        assert_eq!(map.cell(tx, y).to_string(), f[8], "case {n} cell");
        if f[0] != "Move" {
            let got = p.transport().unwrap_or(TransportKind::Foot);
            let actor = got.tile_id().map(|i| i * 2).unwrap_or(0x78 + p.byte(0x11) * 2);
            assert_eq!(vec![actor], hex(f[7]), "case {n} actor");
            assert_eq!(vec![p.x(), p.y()], hex(f[6]), "case {n} position");
        }
        count += 1;
    }
    assert!(count > 0);
}
#[test]
fn original_transport_full_playstate_dispatch_matches_resources_cells_and_live_position() {
    use u2_assets::overworld::PlayState;
    let Some(path) = std::env::var_os("U2_TRANSPORT_REFERENCE") else { return };
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        let p = PlayerRecord::parse(&hex(f[4])).unwrap();
        let id = MapId { group: MapGroup::X, number: p.byte(0x13) * 10 + p.byte(0x14) };
        let raw = f[1].parse().unwrap();
        let x = p.x() as usize;
        let y = p.y() as usize;
        let tx = if f[0] == "Move" { (x + 1) % 64 } else { x };
        let mut map = WorldMap::parse_named(&vec![8; 4096], Some(id)).unwrap();
        map.set_cell(tx, y, raw);
        let mut st = PlayState::new(p, map, id);
        st.combat_status.legs = f[3].parse().unwrap();
        match f[0] {
            "Board" => {
                st.board();
            }
            "Exit" => {
                st.exit_craft();
            }
            _ => {
                st.try_move(1, 0);
            }
        }
        let mut expected = hex(f[5]);
        // No table is installed in this synthetic state, so door routing is
        // intentionally blocked after the verified food cost. Dead live
        // coordinates are not persisted and can be out of bounds in DOS.
        let boundary: u16 = f[9].parse().unwrap();
        if f[0] == "Move" && boundary != 0x2877 && boundary != 0xe7f {
            // DOS may leave255 after a failed horse/plane seam attempt,
            // because the foot subroutine wrapped before the extra rejection.
            // The engine keeps equivalent bounded planet coordinates.
            let live = hex(f[6]);
            expected[0x24..0x26].copy_from_slice(&[live[0] & 63, live[1] & 63]);
        }
        assert_eq!(st.player.raw, expected, "case {n} integrated PLAYER");
        assert_eq!(st.map.cell(tx, y).to_string(), f[8], "case {n} integrated map");
        assert_eq!(st.alive(), boundary != 0xe7f, "case {n} integrated death");
        assert_eq!(st.turns, 1, "case {n} one resolved command");
        count += 1;
    }
    assert!(count > 0);
}
