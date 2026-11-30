//! Map files (`MAPXnn`, `MAPGnn`). See docs/SPEC.md §4 and §5.
//!
//! Planet and town maps are a 64x64 grid, one byte per cell. Each stored
//! byte is the tile id multiplied by 4, so the tile index is `byte / 4`.
//! Files are 4096 bytes, or 4224 with a 128-byte DOS EOF trailer that is
//! not part of the map (CONFLICT with a public 64x66 claim; see SPEC).
//!
//! Dungeon and tower maps (names ending in 4 or 5) use the same file size
//! but a different cell encoding: sixteen 16x16 levels packed back to back.

use crate::error::Result;
use crate::split_core_trailer;

pub const MAP_WIDTH: usize = 64;
pub const MAP_HEIGHT: usize = 64;
pub const MAP_CORE_SIZE: usize = MAP_WIDTH * MAP_HEIGHT; // 4096
pub const DUNGEON_LEVELS: usize = 16;
pub const DUNGEON_SIDE: usize = 16;
pub const DUNGEON_LEVEL_SIZE: usize = DUNGEON_SIDE * DUNGEON_SIDE; // 256

/// Which floppy-era set a map file belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MapGroup {
    /// `MAPXnn` (the "X" set; Earth and its locations on the copy we checked).
    X,
    /// `MAPGnn` (the "G" set; the other worlds / "Galactic" disk).
    G,
}

/// Kind of place a two-digit map id refers to, from the last digit
/// (ModdingWiki; verified against cell encodings on the CD-ROM copy).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    /// Last digit 0: a planet / wilderness overworld.
    Planet,
    /// Last digit 1, 2 or 3: a town or castle.
    Town,
    /// Last digit 4: a tower (first-person, stored as dungeon levels).
    Tower,
    /// Last digit 5: a dungeon.
    Dungeon,
}

impl MapKind {
    pub fn from_last_digit(d: u8) -> Option<MapKind> {
        match d {
            0 => Some(MapKind::Planet),
            1..=3 => Some(MapKind::Town),
            4 => Some(MapKind::Tower),
            5 => Some(MapKind::Dungeon),
            _ => None,
        }
    }

    pub fn is_dungeon_levels(self) -> bool {
        matches!(self, MapKind::Tower | MapKind::Dungeon)
    }
}

/// A map file identity: `MAPX20`, `MAPG15`, ...
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MapId {
    pub group: MapGroup,
    pub number: u8,
}

impl MapId {
    /// Parse a name such as `MAPX20` or `mapg15` (the `MAP` prefix is optional
    /// if the remainder is `X20` / `G15`).
    pub fn parse(name: &str) -> Option<MapId> {
        let n = name.trim();
        let rest = if n.len() >= 5 && n[..3].eq_ignore_ascii_case("MAP") { &n[3..] } else { n };
        if rest.len() != 3 {
            return None;
        }
        let group = match rest.as_bytes()[0].to_ascii_uppercase() {
            b'X' => MapGroup::X,
            b'G' => MapGroup::G,
            _ => return None,
        };
        let number = rest[1..].parse().ok()?;
        Some(MapId { group, number })
    }

    pub fn kind(self) -> Option<MapKind> {
        MapKind::from_last_digit(self.number % 10)
    }

    pub fn file_name(self) -> String {
        let g = match self.group {
            MapGroup::X => 'X',
            MapGroup::G => 'G',
        };
        format!("MAP{g}{:02}", self.number)
    }

    pub fn mon_name(self) -> String {
        let g = match self.group {
            MapGroup::X => 'X',
            MapGroup::G => 'G',
        };
        format!("MON{g}{:02}", self.number)
    }

    pub fn tlk_name(self) -> String {
        let g = match self.group {
            MapGroup::X => 'X',
            MapGroup::G => 'G',
        };
        format!("TLK{g}{:02}", self.number)
    }

    pub fn tens(self) -> u8 {
        self.number / 10
    }

    pub fn ones(self) -> u8 {
        self.number % 10
    }

    pub fn with_ones(self, ones: u8) -> MapId {
        MapId { group: self.group, number: self.tens() * 10 + ones }
    }

    pub fn planet(self) -> MapId {
        self.with_ones(0)
    }
}

impl std::fmt::Display for MapId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.file_name())
    }
}

/// Terrain / object class of an overworld or town tile id, per ModdingWiki.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Water,
    Swamp,
    Grass,
    Forest,
    Mountain,
    /// Tile 5: a village (the smallest settlement; last map digit 1).
    Village,
    Town,
    Tower,
    Castle,
    DungeonEntrance,
    Signpost,
    SeaMonster,
    Orc,
    Daemon,
    Devil,
    Balron,
    Minax,
    Horse,
    Ship,
    Airplane,
    Rocket,
    Shield,
    Sword,
    Forcefield,
    Guard,
    Jester,
    Shopkeep,
    /// Tile 27: a king (Lord British and the other castle rulers).
    King,
    Road,
    Empty,
    Wall,
    EmptyCounter,
    /// Letter tiles 32..=39 = A..=H, 41..=47 = J..=P, 49..=57 = R..=Z.
    Letter(char),
    /// Tile 40 is both the letter I and a door.
    DoorOrI,
    /// Tile 48, the time door / moongate.
    Moongate,
    CounterEndRight,
    CounterEndLeft,
    Fighter,
    Cleric,
    Mage,
    Thief,
    Other(u8),
}

impl Terrain {
    pub fn from_tile_id(id: u8) -> Terrain {
        match id {
            0 => Terrain::Water,
            1 => Terrain::Swamp,
            2 => Terrain::Grass,
            3 => Terrain::Forest,
            4 => Terrain::Mountain,
            5 => Terrain::Village,
            6 => Terrain::Town,
            7 => Terrain::Tower,
            8 => Terrain::Castle,
            9 => Terrain::DungeonEntrance,
            10 => Terrain::Signpost,
            11 => Terrain::SeaMonster,
            12 => Terrain::Orc,
            13 => Terrain::Daemon,
            14 => Terrain::Devil,
            15 => Terrain::Balron,
            16 => Terrain::Minax,
            17 => Terrain::Horse,
            18 => Terrain::Ship,
            19 => Terrain::Airplane,
            20 => Terrain::Rocket,
            21 => Terrain::Shield,
            22 => Terrain::Sword,
            23 => Terrain::Forcefield,
            24 => Terrain::Guard,
            25 => Terrain::Jester,
            26 => Terrain::Shopkeep,
            27 => Terrain::King,
            28 => Terrain::Road,
            29 => Terrain::Empty,
            30 => Terrain::Wall,
            31 => Terrain::EmptyCounter,
            32..=39 => Terrain::Letter((b'A' + (id - 32)) as char),
            40 => Terrain::DoorOrI,
            41..=47 => Terrain::Letter((b'J' + (id - 41)) as char),
            48 => Terrain::Moongate,
            49..=57 => Terrain::Letter((b'R' + (id - 49)) as char),
            58 => Terrain::CounterEndRight,
            59 => Terrain::CounterEndLeft,
            60 => Terrain::Fighter,
            61 => Terrain::Cleric,
            62 => Terrain::Mage,
            63 => Terrain::Thief,
            n => Terrain::Other(n),
        }
    }
}

/// A decoded planet or town map: one raw byte per cell, row-major, 64x64.
/// Call [`WorldMap::tile_id`] to get the graphic index (`byte / 4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldMap {
    pub id: Option<MapId>,
    pub width: usize,
    pub height: usize,
    pub cells: Vec<u8>,
}

impl WorldMap {
    /// Parse a map file, accepting 4096 bytes or 4096 plus a 128-byte trailer.
    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::parse_named(data, None)
    }

    pub fn parse_named(data: &[u8], id: Option<MapId>) -> Result<Self> {
        let (core, _) = split_core_trailer(data, MAP_CORE_SIZE)?;
        Ok(WorldMap { id, width: MAP_WIDTH, height: MAP_HEIGHT, cells: core.to_vec() })
    }

    pub fn tile_id(raw: u8) -> u8 {
        raw / 4
    }

    pub fn cell(&self, x: usize, y: usize) -> u8 {
        self.cells[y * self.width + x]
    }

    pub fn tile_at(&self, x: usize, y: usize) -> u8 {
        Self::tile_id(self.cell(x, y))
    }

    pub fn terrain(&self, x: usize, y: usize) -> Terrain {
        Terrain::from_tile_id(self.tile_at(x, y))
    }

    /// Re-pack into the on-disk core (no trailer).
    pub fn to_bytes(&self) -> Vec<u8> {
        self.cells.clone()
    }

    pub fn set_cell(&mut self, x: usize, y: usize, v: u8) {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x] = v;
        }
    }
}

/// A cell in a dungeon or tower level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DungeonCell {
    Floor,
    LadderUp,
    LadderDown,
    LadderBoth,
    Chest,
    Wall,
    Door,
    SecretDoor,
    Other(u8),
}

impl DungeonCell {
    pub fn from_raw(v: u8) -> DungeonCell {
        match v {
            0x00 => DungeonCell::Floor,
            0x10 => DungeonCell::LadderUp,
            0x20 => DungeonCell::LadderDown,
            0x30 => DungeonCell::LadderBoth,
            0x40 => DungeonCell::Chest,
            0x80 => DungeonCell::Wall,
            0xC0 => DungeonCell::Door,
            0xE0 => DungeonCell::SecretDoor,
            n => DungeonCell::Other(n),
        }
    }

    /// True for the eight codes documented for dungeon/tower floors.
    pub fn is_documented(self) -> bool {
        !matches!(self, DungeonCell::Other(_))
    }
}

/// Sixteen 16x16 dungeon or tower levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DungeonMap {
    pub id: Option<MapId>,
    pub levels: Vec<Vec<u8>>,
}

impl DungeonMap {
    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::parse_named(data, None)
    }

    pub fn parse_named(data: &[u8], id: Option<MapId>) -> Result<Self> {
        let (core, _) = split_core_trailer(data, MAP_CORE_SIZE)?;
        let levels = core.chunks_exact(DUNGEON_LEVEL_SIZE).map(|c| c.to_vec()).collect();
        Ok(DungeonMap { id, levels })
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    pub fn cell(&self, level: usize, x: usize, y: usize) -> u8 {
        self.levels[level][y * DUNGEON_SIDE + x]
    }

    pub fn kind_at(&self, level: usize, x: usize, y: usize) -> DungeonCell {
        DungeonCell::from_raw(self.cell(level, x, y))
    }

    /// True if every cell of every level is a documented dungeon code.
    pub fn all_documented(&self) -> bool {
        self.levels.iter().flat_map(|l| l.iter()).all(|&b| DungeonCell::from_raw(b).is_documented())
    }

    pub fn set_cell(&mut self, level: usize, x: usize, y: usize, v: u8) {
        if level < self.levels.len() && x < DUNGEON_SIDE && y < DUNGEON_SIDE {
            self.levels[level][y * DUNGEON_SIDE + x] = v;
        }
    }

    /// First cell of `level` matching `want`, scanning row-major.
    pub fn find_cell(&self, level: usize, want: DungeonCell) -> Option<(u8, u8)> {
        if level >= self.levels.len() {
            return None;
        }
        for y in 0..DUNGEON_SIDE {
            for x in 0..DUNGEON_SIDE {
                if DungeonCell::from_raw(self.levels[level][y * DUNGEON_SIDE + x]) == want {
                    return Some((x as u8, y as u8));
                }
            }
        }
        None
    }
}

/// Decide how to read a file from its id: dungeon/tower levels, or a 64x64 world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnyMap {
    World(WorldMap),
    Dungeon(DungeonMap),
}

impl AnyMap {
    pub fn parse(data: &[u8], id: Option<MapId>) -> Result<Self> {
        if id.and_then(|i| i.kind()).is_some_and(|k| k.is_dungeon_levels()) {
            Ok(AnyMap::Dungeon(DungeonMap::parse_named(data, id)?))
        } else {
            Ok(AnyMap::World(WorldMap::parse_named(data, id)?))
        }
    }

    pub fn id(&self) -> Option<MapId> {
        match self {
            AnyMap::World(m) => m.id,
            AnyMap::Dungeon(m) => m.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_id_parse_and_names() {
        let id = MapId::parse("MAPX20").unwrap();
        assert_eq!(id, MapId { group: MapGroup::X, number: 20 });
        assert_eq!(id.kind(), Some(MapKind::Planet));
        assert_eq!(id.file_name(), "MAPX20");
        assert_eq!(id.mon_name(), "MONX20");
        assert_eq!(id.tlk_name(), "TLKX20");
        assert_eq!(MapId::parse("mapg15").unwrap().kind(), Some(MapKind::Dungeon));
        assert_eq!(MapId::parse("MAPX24").unwrap().kind(), Some(MapKind::Tower));
        assert_eq!(MapId::parse("MAPX11").unwrap().kind(), Some(MapKind::Town));
        assert!(MapId::parse("MAPZ00").is_none());
        assert!(MapId::parse("NOPE").is_none());
    }

    #[test]
    fn tile_id_is_byte_div_4() {
        assert_eq!(WorldMap::tile_id(0x00), 0);
        assert_eq!(WorldMap::tile_id(0x10), 4); // mountain stored as 16
        assert_eq!(WorldMap::tile_id(0x08), 2);
        assert_eq!(Terrain::from_tile_id(4), Terrain::Mountain);
        assert_eq!(Terrain::from_tile_id(32), Terrain::Letter('A'));
        assert_eq!(Terrain::from_tile_id(40), Terrain::DoorOrI);
        assert_eq!(Terrain::from_tile_id(48), Terrain::Moongate);
        assert_eq!(Terrain::from_tile_id(57), Terrain::Letter('Z'));
    }

    #[test]
    fn world_parse_core_and_trailer() {
        let mut data = vec![0u8; MAP_CORE_SIZE];
        data[0] = 8; // grass * 4
        data[64] = 16; // mountain at (0, 1)
        let m = WorldMap::parse(&data).unwrap();
        assert_eq!((m.width, m.height), (64, 64));
        assert_eq!(m.terrain(0, 0), Terrain::Grass);
        assert_eq!(m.terrain(0, 1), Terrain::Mountain);
        assert_eq!(m.to_bytes(), data);

        let mut with_tail = data.clone();
        with_tail.push(0x1A);
        with_tail.extend_from_slice(&data[data.len() - 127..]);
        let m2 = WorldMap::parse(&with_tail).unwrap();
        assert_eq!(m2.cells, data);
        assert!(WorldMap::parse(&[0u8; 100]).is_err());
    }

    #[test]
    fn dungeon_parse_sixteen_levels() {
        let mut data = vec![0u8; MAP_CORE_SIZE];
        data[0] = 0x80; // wall at level 0, (0,0)
        data[1] = 0x10; // ladder up
        data[256 + 2] = 0xC0; // door at level 1, (2,0)
        let d = DungeonMap::parse(&data).unwrap();
        assert_eq!(d.level_count(), 16);
        assert_eq!(d.kind_at(0, 0, 0), DungeonCell::Wall);
        assert_eq!(d.kind_at(0, 1, 0), DungeonCell::LadderUp);
        assert_eq!(d.kind_at(1, 2, 0), DungeonCell::Door);
        assert!(d.all_documented());
        data[10] = 0x07;
        let d2 = DungeonMap::parse(&data).unwrap();
        assert!(!d2.all_documented());
        assert_eq!(d2.kind_at(0, 10, 0), DungeonCell::Other(0x07));
    }

    #[test]
    fn any_map_uses_name_to_pick_encoding() {
        let data = vec![0u8; MAP_CORE_SIZE];
        match AnyMap::parse(&data, MapId::parse("MAPX00")).unwrap() {
            AnyMap::World(_) => {}
            other => panic!("{other:?}"),
        }
        match AnyMap::parse(&data, MapId::parse("MAPX24")).unwrap() {
            AnyMap::Dungeon(_) => {}
            other => panic!("{other:?}"),
        }
    }
}
