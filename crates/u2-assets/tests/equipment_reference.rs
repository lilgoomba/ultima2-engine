//! Optional original-execution comparisons. Fixtures remain outside the repo.
use u2_assets::equipment::{select, EquipmentKind};
use u2_assets::save::PlayerRecord;
fn hex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
#[test]
fn independently_executed_original_equipment_commands() {
    let Some(path) = std::env::var_os("U2_EQUIPMENT_REFERENCE") else {
        return;
    };
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 6);
        let kind = match fields[0] {
            "R" => EquipmentKind::Weapon,
            "W" => EquipmentKind::Armor,
            "M" => EquipmentKind::Spell,
            _ => panic!("kind"),
        };
        let mut p = PlayerRecord::parse(&hex(fields[2])).unwrap();
        let mut completed = false;
        let mut consumed = 0;
        for key in hex(fields[1]) {
            consumed += 1;
            if select(&mut p, kind, key).is_some() {
                completed = true;
                break;
            }
        }
        assert_eq!(p.raw, hex(fields[3]), "case {n} PLAYER");
        assert_eq!(completed, fields[4] == "1", "case {n} completion");
        assert_eq!(consumed.to_string(), fields[5], "case {n} input consumption");
        count += 1;
    }
    assert!(count > 0);
}
