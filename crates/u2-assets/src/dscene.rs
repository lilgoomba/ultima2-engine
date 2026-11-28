//! What the first-person dungeon / tower picture (SPEC §25) showed, as
//! surfaces and objects in view coordinates, for the Enhanced renderer.
//!
//! The crawl's line routines (0x6344, 0x6AED) record a piece next to each
//! group of lines they draw, using the same perspective table bytes, so the
//! Enhanced view keeps the original geometry exactly and only fills it in.
//! None of this changes the original wireframe or its line list.

/// The view is 256×128 at (16,16) in the 320×160 map band.
pub const VIEW_X: i32 = 16;
pub const VIEW_Y: i32 = 16;
pub const VIEW_W: i32 = 256;
pub const VIEW_H: i32 = 128;

/// What a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Wall,
    Door,
    Ladder,
    HoleUp,
    HoleDown,
    Chest,
    /// A creature of cell type 1..7.
    Monster(u8),
}

impl Part {
    /// The pack section suffix (`dungeon.NAME` / `tower.NAME`).
    pub fn name(self) -> &'static str {
        match self {
            Part::Wall => "wall",
            Part::Door => "door",
            Part::Ladder => "ladder",
            Part::HoleUp => "hole_up",
            Part::HoleDown => "hole_down",
            Part::Chest => "chest",
            Part::Monster(_) => "monster",
        }
    }
}

/// One piece of the view (view coordinates, edges inclusive).
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// A surface between the vertical edges `x0` and `x1`; the top edge runs
    /// from `top.0` at `x0` to `top.1` at `x1`, the bottom likewise. `plane`
    /// is the depth (0 = the screen) at each edge.
    Face { part: Part, x0: i32, x1: i32, top: (i32, i32), bot: (i32, i32), plane: (f32, f32) },
    /// A hole in the ceiling or floor: corners top-left, top-right,
    /// bottom-right, bottom-left (level top and bottom edges).
    Quad { part: Part, quad: [(i32, i32); 4], plane: f32 },
    /// An object standing in the box (bottom is the floor line).
    Box { part: Part, x0: i32, y0: i32, x1: i32, y1: i32, plane: f32 },
}

impl Piece {
    pub fn part(&self) -> Part {
        match self {
            Piece::Face { part, .. } | Piece::Quad { part, .. } | Piece::Box { part, .. } => *part,
        }
    }
}

/// The picture as pieces with a painter's key (larger is farther, drawn
/// first), and the corridor tables that place the floor and ceiling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    /// True when the picture was drawn (a lit torch).
    pub drawn: bool,
    /// Tower (map type 4) rather than dungeon (5).
    pub tower: bool,
    pub pieces: Vec<(f32, Piece)>,
    /// Left x, right x, top y and bottom y of each depth plane 0..7.
    pub x: [i32; 8],
    pub r: [i32; 8],
    pub yt: [i32; 8],
    pub yb: [i32; 8],
}

impl Scene {
    /// The pieces, farthest first (stable for equal keys).
    pub fn ordered(&self) -> Vec<&Piece> {
        let mut v: Vec<&(f32, Piece)> = self.pieces.iter().collect();
        v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        v.into_iter().map(|p| &p.1).collect()
    }

    pub fn push(&mut self, key: f32, p: Piece) {
        self.pieces.push((key, p));
    }

    pub fn parts(&self) -> Vec<Part> {
        self.pieces.iter().map(|p| p.1.part()).collect()
    }
}
