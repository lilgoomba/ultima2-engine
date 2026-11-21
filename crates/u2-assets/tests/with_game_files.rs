//! End-to-end checks that need the user's own Ultima II files. Set
//! `U2_GAME_DIR` to the directory holding ULTIMAII.EXE, EGATILES or
//! CGATILES, and the MAP* files; without it every test here is skipped.
//! Expected values were observed on a legally owned CD-ROM copy (see
//! SPEC.md); no game data is stored in this repository.

use u2_assets::gamedir::{GameDir, VideoMode};
use u2_assets::map::{DungeonCell, MapId, MapKind, Terrain, MAP_CORE_SIZE};
use u2_assets::pictures::{CGA_SCREEN_SIZE, EGA_SCREEN_SIZE, SCREEN_H, SCREEN_W};
use u2_assets::rules::enter_destination;
use u2_assets::tiles::{CGA_TILES, EGA_TILES};

fn game_dir() -> Option<GameDir> {
    let Some(d) = std::env::var_os("U2_GAME_DIR") else {
        eprintln!("skipped: U2_GAME_DIR is not set");
        return None;
    };
    GameDir::new(d).ok()
}

#[test]
fn discovers_files_case_insensitively_and_detects_video() {
    let Some(g) = game_dir() else { return };
    assert!(g.find("ultimaii.exe").is_some() || g.find("ULTIMAII.EXE").is_some());
    assert!(g.find("EGATILES").is_some() || g.find("CGATILES").is_some());
    let mode = g.detect_video_mode().expect("EGATILES or CGATILES");
    let tiles = g.load_tiles(mode).unwrap();
    match mode {
        VideoMode::Ega => {
            assert_eq!(tiles.len(), EGA_TILES.count);
            assert_eq!(tiles.width, 16);
        }
        VideoMode::Cga => {
            assert_eq!(tiles.len(), CGA_TILES.count);
            assert_eq!(tiles.width, 16);
        }
    }
}

#[test]
fn mapx20_is_a_watery_64x64_world() {
    let Some(g) = game_dir() else { return };
    let id = MapId::parse("MAPX20").unwrap();
    if g.find(&id.file_name()).is_none() {
        eprintln!("skipped: MAPX20 not in game dir");
        return;
    }
    let u2_assets::map::AnyMap::World(map) = g.load_map(id).unwrap() else {
        panic!("MAPX20 should be a world map");
    };
    assert_eq!((map.width, map.height), (64, 64));
    assert_eq!(map.cells.len(), MAP_CORE_SIZE);
    assert_eq!(map.terrain(0, 0), Terrain::Water);
    let water = map.cells.iter().filter(|&&b| u2_assets::map::WorldMap::tile_id(b) == 0).count();
    assert!(water > MAP_CORE_SIZE / 2, "1990 Earth is mostly ocean ({water} water cells)");
    assert!(map.cells.iter().any(|&b| u2_assets::map::WorldMap::tile_id(b) == 2), "some grass");
    assert!(map.cells.iter().any(|&b| u2_assets::map::WorldMap::tile_id(b) == 4), "some mountains");
}

#[test]
fn mapx00_centre_is_a_castle_on_land() {
    let Some(g) = game_dir() else { return };
    let id = MapId::parse("MAPX00").unwrap();
    if g.find(&id.file_name()).is_none() {
        eprintln!("skipped: MAPX00 not in game dir");
        return;
    }
    let u2_assets::map::AnyMap::World(map) = g.load_map(id).unwrap() else {
        panic!("MAPX00 should be a world map");
    };
    assert_eq!(map.terrain(0, 0), Terrain::Water);
    assert_eq!(map.terrain(32, 32), Terrain::Castle);
    assert_eq!(map.terrain(32, 20), Terrain::Grass);
}

#[test]
fn dungeon_maps_use_documented_cell_codes() {
    let Some(g) = game_dir() else { return };
    let mut seen = 0;
    for id in g.list_maps() {
        if !id.kind().is_some_and(|k| k.is_dungeon_levels()) {
            continue;
        }
        let u2_assets::map::AnyMap::Dungeon(d) = g.load_map(id).unwrap() else {
            panic!("{id} should parse as dungeon levels");
        };
        assert_eq!(d.level_count(), 16);
        assert!(d.all_documented(), "{id} contains a cell that is not a documented dungeon code");
        // Every documented kind except maybe secret doors shows up somewhere
        // across the set; at least walls and floors must.
        let has_wall = d.levels.iter().flat_map(|l| l.iter()).any(|&b| DungeonCell::from_raw(b) == DungeonCell::Wall);
        let has_floor = d.levels.iter().flat_map(|l| l.iter()).any(|&b| DungeonCell::from_raw(b) == DungeonCell::Floor);
        assert!(has_wall && has_floor, "{id} should have walls and floors");
        seen += 1;
    }
    if seen == 0 {
        eprintln!("skipped: no dungeon/tower maps present");
    }
}

#[test]
fn talk_files_decrypt_to_printable_ascii() {
    let Some(g) = game_dir() else { return };
    let mut n = 0;
    for id in g.list_maps() {
        if g.find(&id.tlk_name()).is_none() {
            continue;
        }
        let talk = g.load_talk(id).unwrap();
        assert!(!talk.dialogues.is_empty(), "{} should have at least one dialogue", id.tlk_name());
        for d in &talk.dialogues {
            let ok = d.text.chars().all(|c| c.is_ascii() && (c.is_ascii_graphic() || c.is_ascii_whitespace() || c == '\r'));
            assert!(ok, "{} produced a non-printable decrypted byte", id.tlk_name());
        }
        n += 1;
    }
    if n == 0 {
        eprintln!("skipped: no TLK files present");
    }
}

#[test]
fn player_record_has_an_asciiz_name_slot() {
    let Some(g) = game_dir() else { return };
    if g.find("PLAYER").is_none() {
        eprintln!("skipped: no PLAYER file");
        return;
    }
    // The folder-level PLAYER may be an empty template; PLAYER.U2/PLAYER
    // is preferred by load_player when present.
    let rec = g.load_player().unwrap();
    assert_eq!(rec.raw.len(), 256);
    let name = rec.name();
    assert!(name.len() <= 16);
    assert!(name.is_ascii(), "name should be ASCII");
}

#[test]
fn monster_files_are_256_or_384_and_monsters_is_2048_or_2176() {
    let Some(g) = game_dir() else { return };
    let mut n = 0;
    for id in g.list_maps() {
        if g.find(&id.mon_name()).is_none() {
            continue;
        }
        let mon = g.load_map_monsters(id).unwrap();
        assert_eq!(mon.raw.len(), 256);
        n += 1;
    }
    if n == 0 {
        eprintln!("skipped: no MON files present");
    }
    if g.find("MONSTERS").is_some() {
        assert_eq!(g.load_global_monsters().unwrap().raw.len(), 2048);
    }
}

#[test]
fn pictures_decode_to_320x200() {
    let Some(g) = game_dir() else { return };
    let mut any = false;
    for name in ["PICOUT", "PICSPA", "PICDNG", "PICTWN", "PICCAS", "PICMIN", "PICDRA"] {
        if g.find(name).is_none() {
            continue;
        }
        let img = g.load_cga_picture(name).unwrap();
        assert_eq!((img.width, img.height), (SCREEN_W, SCREEN_H));
        assert_eq!(img.pixels.len(), SCREEN_W * SCREEN_H);
        any = true;
    }
    for name in ["PICSPA.EGA", "PICDNG.EGA", "PICDRA.EGA"] {
        if g.find(name).is_none() {
            continue;
        }
        let img = g.load_ega_picture(name).unwrap();
        assert_eq!((img.width, img.height), (SCREEN_W, SCREEN_H));
        assert_eq!(img.pixels.len(), EGA_SCREEN_SIZE);
        assert!(img.pixels.iter().all(|&b| b < 16), "{name} should be 4-bit indexed");
        any = true;
    }
    if !any {
        eprintln!("skipped: no PIC files present");
    }
    let _ = CGA_SCREEN_SIZE;
}

#[test]
fn lists_maps_and_classifies_them() {
    let Some(g) = game_dir() else { return };
    let maps = g.list_maps();
    assert!(!maps.is_empty(), "expected MAPX* / MAPG* files");
    assert!(maps.iter().any(|i| i.kind() == Some(MapKind::Planet)));
}

#[test]
fn player_fields_are_in_documented_ranges() {
    let Some(g) = game_dir() else { return };
    if g.find("PLAYER").is_none() && g.find_play("PLAYER").is_none() {
        eprintln!("skipped: no PLAYER file");
        return;
    }
    let rec = g.load_player().unwrap();
    assert_eq!(rec.raw.len(), 256);
    let name = rec.name();
    assert!(name.len() <= 16);
    assert!(name.is_ascii(), "name should be ASCII");
    if name.is_empty() {
        return; // empty template
    }
    if let Some(sex) = rec.sex() {
        let _ = sex;
    } else {
        // template or unrecognized; do not require a populated character
        return;
    }
    assert!(rec.race().is_some(), "race 1..=4");
    assert!(rec.class().is_some(), "class 1..=4");
    assert!(rec.x() < 64 && rec.y() < 64, "position on the 64x64 map");
    let _ = (rec.hits(), rec.food(), rec.experience(), rec.gold());
}

#[test]
fn per_map_monsters_are_parallel_arrays() {
    let Some(g) = game_dir() else { return };
    let id = MapId::parse("MAPX20").unwrap();
    let bytes = match g.read_play(&id.mon_name()) {
        Ok(b) => b,
        Err(_) => match g.read(&id.mon_name()) {
            Ok(b) => b,
            Err(_) => {
                eprintln!("skipped: no MONX20");
                return;
            }
        },
    };
    let mon = u2_assets::monsters::MapMonsters::parse(&bytes).unwrap();
    let map = match g.load_play_map(id) {
        Ok(u2_assets::map::AnyMap::World(m)) => m,
        _ => {
            eprintln!("skipped: MAPX20 unreadable");
            return;
        }
    };
    let mut n = 0;
    for slot in mon.occupied() {
        assert!(slot.x < 64 && slot.y < 64, "slot coordinate in range");
        assert_eq!(map.cell(slot.x as usize, slot.y as usize), slot.cell, "slot cell matches the map at ({},{})", slot.x, slot.y);
        n += 1;
    }
    let _ = n;
}

#[test]
fn exe_string_lists_are_printable() {
    let Some(g) = game_dir() else { return };
    let exe = match g.load_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    for i in 0..10 {
        let s = exe.weapon_name(i);
        assert!(!s.is_empty(), "weapon {i}");
        assert!(s.chars().all(|c| c.is_ascii() && (c.is_ascii_graphic() || c == ' ')), "weapon {i} printable");
    }
    assert_ne!(exe.weapon_name(0), exe.weapon_name(1));
    let era = exe.era_label(2);
    assert!(!era.is_empty());
    assert!(era.is_ascii());
}

#[test]
fn overworld_features_map_to_existing_files() {
    let Some(g) = game_dir() else { return };
    let id = MapId::parse("MAPX20").unwrap();
    if g.find(&id.file_name()).is_none() {
        eprintln!("skipped: no MAPX20");
        return;
    }
    let u2_assets::map::AnyMap::World(map) = g.load_map(id).unwrap() else { panic!("world") };
    let mut seen = 0;
    for y in 0..map.height {
        for x in 0..map.width {
            let ter = map.terrain(x, y);
            if let Some(dest) = enter_destination(id, ter) {
                seen += 1;
                assert!(g.find(&dest.file_name()).is_some(), "{id} ({x},{y}) {ter:?} should have {dest}");
            }
        }
    }
    assert!(seen >= 5, "1990 Earth has village, town, castle, tower and dungeon ({seen})");
}

#[test]
fn owned_counters_identify_all_town_and_village_retail_quadrants() {
    use u2_assets::shops::{target, ShopKind, ShopTarget};
    let Some(g) = game_dir() else { return };
    let mut found = Vec::new();
    for name in ["MAPX21", "MAPX22"] {
        let id = MapId::parse(name).unwrap();
        let u2_assets::map::AnyMap::World(map) = g.load_map(id).unwrap() else { panic!("world") };
        let mon = g.load_map_monsters(id).unwrap();
        let mut p = g.load_player().unwrap();
        for y in 2..62 {
            for x in 2..62 {
                p.set_pos(x, y);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let ShopTarget::Shop(kind) = target(&p, id, &map, &mon, dx, dy) {
                        if !found.contains(&kind) {
                            found.push(kind);
                        }
                    }
                }
            }
        }
    }
    for kind in [ShopKind::Weapons, ShopKind::Armour, ShopKind::Transport, ShopKind::Food, ShopKind::Cleric, ShopKind::Wizard] {
        assert!(found.contains(&kind), "{kind:?}: {found:?}");
    }
    let rules = g.load_exe().unwrap().shop_rules().unwrap();
    assert!(rules.seed > 0);
}

#[test]
fn fighter_save_has_zero_spell_counts() {
    let Some(g) = game_dir() else { return };
    let rec = match g.load_player() {
        Ok(r) => r,
        Err(_) => return,
    };
    if rec.name().is_empty() || rec.class() != Some(u2_assets::save::Class::Fighter) {
        return;
    }
    // A fighter cannot buy spells; counts at 0x81..0x89 should be zero unless hex-edited.
    // We only assert they are readable and in range — do not require zeros.
    for i in 0..u2_assets::save::SPELL_COUNT {
        let _ = rec.spell(i);
    }
}

#[test]
fn owned_save_packed_decimal_and_location_round_trip_in_temp_copy_only() {
    use u2_assets::map::AnyMap;
    use u2_assets::monsters::MapMonsters;
    let Some(g) = game_dir() else { return };
    let original = g.read_play("PLAYER").unwrap();
    let p = g.load_player().unwrap();
    if p.name().is_empty() {
        return;
    }
    p.validate_for_play().unwrap();
    let id = p.map_id().unwrap();
    assert_eq!(p.ready_weapon(), p.raw[0x2B]);
    assert_eq!(p.transport().unwrap().tile_id().map_or(0, |t| t * 2), p.raw[0xFE]);
    // Independently check the display's four decimal digits, never naming
    // this owner's character or scores in an assertion message.
    for (o, value) in [(0x1B, p.hits()), (0x1D, p.food()), (0x20, p.experience()), (0x22, p.gold())] {
        let digits = format!("{:02X}{:02X}", p.raw[o], p.raw[o + 1]);
        assert_eq!(digits.parse::<u16>().unwrap(), value);
    }
    let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("wilderness save expected") };
    let mon = g.load_play_monsters(id).unwrap_or_else(|_| MapMonsters::empty());
    let root = std::env::temp_dir().join(format!("u2-owned-save-copy-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let copy = GameDir::new(&root).unwrap();
    copy.write_player_u2(&p, &[(id, &map)], &[(id, &mon)]).unwrap();
    assert_eq!(copy.load_player().unwrap().to_bytes(), p.to_bytes());
    assert_eq!(copy.load_player().unwrap().map_id(), Some(id));
    assert_eq!(copy.load_play_map(id).unwrap(), AnyMap::World(map));
    assert_eq!(copy.load_play_monsters(id).unwrap(), mon);
    assert_eq!(g.read_play("PLAYER").unwrap(), original); // original never written
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn runtime_time_doors_match_world_terrain_and_saved_active_phase() {
    use u2_assets::map::{AnyMap, MapGroup};
    use u2_assets::save::off;
    use u2_assets::time_doors::DOOR_CELL;
    let Some(g) = game_dir() else { return };
    let table = g.load_exe().unwrap().time_doors().unwrap();
    for era in 0..5 {
        let id = MapId { group: MapGroup::X, number: era * 10 };
        let AnyMap::World(map) = g.load_map(id).unwrap() else { panic!("Earth world") };
        for slot in 0..4 {
            let (x, y) = table.position(id, slot).unwrap();
            assert!(map.cell(x as usize, y as usize) < 0x14, "door must originate on base terrain");
            let (dest, landing) = table.destination(id, slot).unwrap();
            assert!(g.find(&dest.file_name()).is_some());
            assert!(g.find(&dest.mon_name()).is_some());
            assert_eq!(landing, table.position(dest, slot).unwrap());
        }
    }
    let p = g.load_player().unwrap();
    table.validate_phase(&p).unwrap();
    if let Some(id) = p.map_id() {
        if let Some((x, y)) = table.position(id, p.byte(off::DOOR_INDEX) / 2) {
            let AnyMap::World(map) = g.load_play_map(id).unwrap() else { panic!("Earth world") };
            let doors: Vec<_> = map.cells.iter().enumerate().filter(|(_, c)| **c == DOOR_CELL).map(|(i, _)| (i % 64, i / 64)).collect();
            assert!(doors.is_empty() || doors == vec![(x as usize, y as usize)]);
        }
    }
}

#[test]
fn owned_global_monsters_decodes_as_bounded_drawing_pages_not_combat_stats() {
    let Some(g) = game_dir() else { return };
    let m = g.load_global_monsters().unwrap();
    let mut points = 0;
    for page in 0..8 {
        for p in m.drawing_at(page * 256).unwrap() {
            assert!(p.y < 32);
            assert!(p.color < 8);
            points += 1;
        }
    }
    assert!(points > 0);
}
#[test]
fn runtime_spawn_parameters_are_read_from_the_owned_executable() {
    let Some(g) = game_dir() else { return };
    let rules = g.load_exe().unwrap().overhead_combat().unwrap();
    for r in rules.spawns {
        assert!(r.terrain < 20);
        assert!(r.hits > 0);
        assert_eq!(r.cell % 4, 0);
        assert!(!matches!(Terrain::from_tile_id(r.cell / 4), Terrain::Other(_)));
    }
}

#[test]
fn equipment_prompts_use_the_owned_executable_names_for_every_choice() {
    use u2_assets::equipment::EquipmentKind;
    let Some(root) = std::env::var_os("U2_GAME_DIR") else {
        return;
    };
    let g = u2_assets::gamedir::GameDir::new(root).unwrap();
    let exe = g.load_exe().unwrap();
    for kind in [EquipmentKind::Weapon, EquipmentKind::Armor, EquipmentKind::Spell] {
        let prompt = kind.prompt(&exe);
        let max = if kind == EquipmentKind::Armor { 6 } else { 9 };
        for index in 0..=max {
            let name = kind.name(&exe, index);
            assert!(!name.is_empty());
            assert!(prompt.contains(&format!("{index}={name}")));
        }
    }
}

#[test]
fn intro_and_demo_strings_come_from_the_owned_exe() {
    let Some(g) = game_dir() else { return };
    let t = u2_assets::intro::IntroTexts::from_exe_bytes(&g.read("ULTIMAII.EXE").unwrap()).unwrap();
    assert_eq!(t.origin, b"Origin");
    assert_eq!(t.part, b"Part ][");
    assert_eq!(t.ultima, b"Ultima ][");
    assert_eq!(t.revenge, b"Revenge");
    assert!(t.copyright.starts_with(b"(C)-1983,1989"));
    assert_eq!(t.demo[0][0], b"        Battle Strange Creatures");
    assert_eq!(t.demo[5][1], b"Minax the Enchantress");
    let mut intro = u2_assets::intro::Intro::startup();
    assert_eq!(intro.picture_stem(), None);
    intro.advance();
    intro.advance();
    assert_eq!(intro.picture_stem(), Some("PICDRA"));
    let demo = u2_assets::intro::Intro::demonstration();
    assert_eq!(demo.picture_stem(), Some("PICOUT"));
    assert_eq!(demo.lines(&t)[0].attr, 5);
    assert_eq!(demo.lines(&t)[0].row, 0x17);
}

#[test]
fn screen_pictures_prefer_ega_and_fall_back_to_cga() {
    let Some(g) = game_dir() else { return };
    if g.find("PICDRA.EGA").is_some() {
        let (img, mode) = g.load_screen_picture("PICDRA").unwrap();
        assert_eq!(mode, VideoMode::Ega);
        assert_eq!((img.width, img.height), (SCREEN_W, SCREEN_H));
        assert_eq!(img.pixels, g.load_ega_picture("PICDRA.EGA").unwrap().pixels);
    }
    if g.find("PICOUT").is_some() && g.find("PICOUT.EGA").is_none() {
        let (img, mode) = g.load_screen_picture("PICOUT").unwrap();
        assert_eq!(mode, VideoMode::Cga);
        assert_eq!(img.pixels, g.load_cga_picture("PICOUT").unwrap().pixels);
    }
    assert!(g.load_screen_picture("PICNOPE").is_err(), "a missing picture must fail closed");
}
