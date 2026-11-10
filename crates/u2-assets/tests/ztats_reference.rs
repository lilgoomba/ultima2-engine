//! Optional comparison of Z)tats (0x4768) against locally generated original
//! executions (U2_ZTATS_REFERENCE): each row is the PLAYER hex and the drawn
//! characters/scrolls. No game data is stored here.
use u2_assets::gamedir::GameDir;
use u2_assets::save::PlayerRecord;
use u2_assets::text::{ztats, TextOp};
#[test]
fn independently_executed_original_ztats() {
    let Some(path) = std::env::var_os("U2_ZTATS_REFERENCE") else { return };
    let g = GameDir::new(std::env::var_os("U2_GAME_DIR").expect("reference comparison requires owned EXE")).unwrap();
    let exe = g.load_exe().unwrap();
    let names = u2_assets::text::name_strings(exe.raw());
    let mut count = 0;
    for (n, line) in std::fs::read_to_string(path).unwrap().lines().enumerate() {
        let (p, ops) = line.split_once('\t').unwrap();
        let raw: Vec<u8> = (0..p.len()).step_by(2).map(|i| u8::from_str_radix(&p[i..i + 2], 16).unwrap()).collect();
        let player = PlayerRecord::parse(&raw).unwrap();
        let h = |s: &str| u8::from_str_radix(s, 16).unwrap();
        let want: Vec<TextOp> = ops
            .split(' ')
            .map(|o| match &o[..1] {
                "P" => TextOp::Put { col: h(&o[1..3]), row: h(&o[3..5]), ch: h(&o[5..7]), attr: h(&o[7..9]) },
                _ => TextOp::Scroll { right: h(&o[5..7]) },
            })
            .collect();
        let got = ztats(&player, &names);
        if got != want {
            let i = got.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
            panic!("case {n}: first difference at op {i}: engine {:?} original {:?} (lengths {} {})", got.get(i), want.get(i), got.len(), want.len());
        }
        count += 1;
    }
    assert!(count > 0);
}
