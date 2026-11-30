#![allow(clippy::format_collect)]
//! Optional comparison with executions of the original title/creation code.
//! Creation rows use [`FrontEnd::reference_create`] (the original typed
//! routine); the game itself only offers the cursor-key creator.
//! Fixtures live outside the repository (U2_GENERATION_REFERENCE, with
//! U2_GAME_DIR for the owned EXE). Each row: id, entry (create/play), saved
//! and template PLAYER hex, keystrokes (ascii:scan), outcome, screen
//! fingerprints before each read plus the final one, final PLAYER hex,
//! written PLAYER hex (or -), and the original's file/world operations.
use u2_assets::gamedir::GameDir;
use u2_assets::generation::{FrontEnd, Key, Outcome, Texts};

fn dump(fe: &FrontEnd) -> String {
    let mut out = String::new();
    for (r, row) in fe.screen.cells.iter().enumerate() {
        let txt: String = row.iter().map(|&(c, _)| if (32..127).contains(&c) { c as char } else { '?' }).collect();
        if !txt.trim().is_empty() {
            let cols: String = row.iter().map(|&(_, a)| format!("{:x}", a.min(15))).collect();
            out += &format!("{r:2} {txt}|\n   {cols}\n");
        }
    }
    out
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn generation_matches_original_executions() {
    let Some(path) = std::env::var_os("U2_GENERATION_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let t = Texts::from_exe_bytes(&g.read("ULTIMAII.EXE").unwrap()).unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for row in rows.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = row.split('\t').collect();
        let (id, entry, saved, template) = (f[0], f[1], hex(f[2]), hex(f[3]));
        let keys: Vec<Key> = f[4]
            .split(',')
            .filter(|k| !k.is_empty())
            .map(|k| {
                let (a, s) = k.split_once(':').unwrap();
                Key::new(a.parse().unwrap(), s.parse().unwrap())
            })
            .collect();
        let screens: Vec<u64> = f[6].split(',').map(|h| u64::from_str_radix(h, 16).unwrap()).collect();
        let mut fe = match entry {
            "create" => FrontEnd::reference_create(&t, &saved, &template),
            _ => FrontEnd::reference_play_check(&t, &saved, &template).unwrap_or_else(|| panic!("{id}: character unexpectedly exists")),
        };
        let mut outcome = Outcome::Continue;
        for (i, &k) in keys.iter().enumerate() {
            assert_eq!(fe.screen.fingerprint(), screens[i], "{id}: screen before read {i}\n{}", dump(&fe));
            outcome = fe.key(&t, k);
            if outcome != Outcome::Continue {
                assert_eq!(i + 1, keys.len(), "{id}: stopped early at read {i}");
            }
        }
        assert_eq!(fe.screen.fingerprint(), *screens.last().unwrap(), "{id}: final screen\n{}", dump(&fe));
        let expected = match f[5] {
            "play" => Outcome::Created,
            "reload" => Outcome::Play,
            "restart" => Outcome::Restart,
            "exit" => Outcome::Exit,
            "waiting" => Outcome::Continue,
            other => panic!("{id}: unknown outcome {other}"),
        };
        assert_eq!(outcome, expected, "{id}: outcome");
        assert_eq!(fe.record.to_vec(), hex(f[7]), "{id}: PLAYER record");
        if outcome == Outcome::Created {
            assert_eq!(hex(f[8]), fe.record.to_vec(), "{id}: written PLAYER");
            assert!(f[9].ends_with("write:PLAYER.U2/PLAYER;delete-worlds;load-worlds;save-worlds"), "{id}: {}", f[9]);
        } else {
            assert_eq!(f[8], "-", "{id}: unexpected write");
        }
        count += 1;
    }
    assert!(count > 0);
}

/// Death routine rows: id, PLAYER before, keystrokes, outcome, bytes the
/// original printed, PLAYER after (U2_DEATH_REFERENCE).
#[test]
fn death_matches_original_executions() {
    use u2_assets::generation::{apply_death, hotkey, Hotkey};
    let Some(path) = std::env::var_os("U2_DEATH_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let t = Texts::from_exe_bytes(&g.read("ULTIMAII.EXE").unwrap()).unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for row in rows.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = row.split('\t').collect();
        let mut record = hex(f[1]);
        let name: Vec<u8> = record.iter().copied().take_while(|&b| b != 0).collect();
        apply_death(&mut record);
        assert_eq!(record, hex(f[5]), "{}: PLAYER after death", f[0]);
        let printed: Vec<u8> = name.iter().map(|b| b & 0x7F).chain(t.dead.iter().map(|b| b & 0x7F).filter(|&b| b != 0x0D && b != 0x0A)).collect();
        assert_eq!(printed, hex(f[4]), "{}: printed text", f[0]);
        let outcome = f[2]
            .split(',')
            .filter(|k| !k.is_empty())
            .map(|k| {
                let (a, s) = k.split_once(':').unwrap();
                Key::new(a.parse().unwrap(), s.parse().unwrap())
            })
            .find_map(hotkey);
        let expected = match f[3] {
            "exit" => Some(Hotkey::Exit),
            "reload" => Some(Hotkey::Reload),
            "restart" => Some(Hotkey::Restart),
            _ => None,
        };
        assert_eq!(outcome, expected, "{}: hot key", f[0]);
        count += 1;
    }
    assert!(count > 0);
}
