//! Optional original-execution fixtures are kept outside the repository.
use u2_assets::battle::CombatRng;
use u2_assets::gamedir::GameDir;
use u2_assets::map::{MapGroup, MapId};
use u2_assets::save::PlayerRecord;
use u2_assets::services::{ServiceKind, ServiceOutcome, ServiceSession};
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
#[test]
fn original_service_player_rng_input_completion_and_reply_match() {
    let Some(path) = std::env::var_os("U2_SERVICE_REFERENCE") else { return };
    let game = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("owned EXE required")).unwrap();
    let exe = game.load_exe().unwrap();
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        let behavior = f[1].parse().unwrap();
        let kind = match f[0] {
            "Pub" => ServiceKind::Pub,
            "Oracle" => ServiceKind::Oracle,
            "King" => ServiceKind::Npc { cell: 0x6c, behavior: 0 },
            "Offer" => ServiceKind::Offer { behavior },
            _ => panic!("bad kind"),
        };
        let mut p = PlayerRecord::parse(&hex(f[5])).unwrap();
        let mut rng = CombatRng { state: hex(f[3]).try_into().unwrap() };
        let rules = exe.service_rules(f[2] == "1").unwrap();
        let p_id = p.byte(0x13) * 10 + p.byte(0x14);
        let mut consumed = 0;
        let outcome = match ServiceSession::new(kind, &mut p, MapId { group: MapGroup::X, number: p_id }, rules, None) {
            Err(outcome) => Some(outcome),
            Ok(mut session) => {
                let mut result = None;
                for key in hex(f[4]) {
                    consumed += 1;
                    result = session.input(&mut p, key, &mut rng);
                    if result.is_some() {
                        break;
                    }
                }
                result
            }
        };
        assert_eq!(p.raw, hex(f[6]), "case {n} {} PLAYER", f[0]);
        assert_eq!(outcome.is_some(), f[7] == "1", "case {n} completion");
        assert_eq!(consumed.to_string(), f[8], "case {n} keys");
        assert_eq!(rng.state.to_vec(), hex(f[9]), "case {n} RNG");
        let reply = match outcome {
            Some(ServiceOutcome::PubHint(i) | ServiceOutcome::OracleClue(i)) => i as u16,
            Some(ServiceOutcome::ThankYou) => 100,
            Some(ServiceOutcome::Sword) => 101,
            Some(ServiceOutcome::EarnRing) => 102,
            Some(ServiceOutcome::Ring) => 103,
            Some(ServiceOutcome::WeaponGift) => 104,
            Some(ServiceOutcome::Training) => 105,
            Some(ServiceOutcome::Tribute(_)) => 106,
            _ => 0,
        };
        assert_eq!(reply.to_string(), f[10], "case {n} reply");
        count += 1;
    }
    assert!(count > 0);
}
#[test]
fn original_owned_npc_dialogue_and_quest_gating_match() {
    use u2_assets::talk::TalkFile;
    let Some(path) = std::env::var_os("U2_NPC_REFERENCE") else { return };
    let game = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("owned EXE required")).unwrap();
    let exe = game.load_exe().unwrap();
    let rules = exe.service_rules(false).unwrap();
    let cases = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for (n, line) in cases.lines().enumerate() {
        let f: Vec<_> = line.split('\t').collect();
        let kind = ServiceKind::Npc { cell: f[0].parse().unwrap(), behavior: f[1].parse().unwrap() };
        let talk = TalkFile::parse(&hex(f[2])).unwrap();
        let mut p = PlayerRecord::parse(&hex(f[3])).unwrap();
        let p_id = p.byte(0x13) * 10 + p.byte(0x14);
        let outcome = ServiceSession::new(kind, &mut p, MapId { group: MapGroup::X, number: p_id }, rules, Some(&talk)).unwrap_err();
        assert_eq!(p.raw, hex(f[4]), "case {n} NPC PLAYER");
        // Compare actual text characters, not our caption wrapping/pacing. King
        // text includes runtime digits/name; its independently tested outcome
        // is checked by PLAYER and the full retail/king fixture above.
        if !matches!(outcome, ServiceOutcome::Tribute(_)) {
            let text: String = hex(f[5]).iter().map(|b| (b & 127) as char).collect();
            let compact = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            assert_eq!(compact(&outcome.message(&exe)), compact(&text), "case {n} NPC text");
        }
        count += 1;
    }
    assert!(count > 0);
}
