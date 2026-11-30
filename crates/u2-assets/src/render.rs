//! Software renderer: composes an RGB24 frame from a map and a tile set.
//! Kept free of SDL so it can be unit-tested and used for screenshots.

use crate::map::{DungeonCell, DungeonMap, WorldMap, DUNGEON_SIDE};
use crate::palette::Rgb;
use crate::tiles::TileSet;

/// Original overworld origin (0x5AB1): `sbb` player X by 9 and Y by 5 for
/// a 20×10 window (`x - cols/2 + 1`, `y - rows/2`). Planet maps (DS:0x12 =
/// 0xFF) then `and` 0x3F; other maps do not wrap.
pub fn play_view_origin(x: u8, y: u8, cols: usize, rows: usize, wrap: bool, map_w: usize, map_h: usize) -> (isize, isize) {
    let left = x as isize - (cols as isize / 2 - 1);
    let top = y as isize - rows as isize / 2;
    if wrap && map_w > 0 && map_h > 0 {
        (left.rem_euclid(map_w as isize), top.rem_euclid(map_h as isize))
    } else {
        // Non-planet maps do not clamp: cells with a coordinate ≥ 64 (including
        // an underflowed negative) use the fill byte at DS:0x12 (0x5AE9).
        (left, top)
    }
}

/// Render a `cols` x `rows` cell window whose top-left cell is
/// (`left`, `top`) into an RGB24 buffer of
/// `(cols * tiles.width) x (rows * tiles.height)` pixels.
/// Cells outside the map are drawn black unless `wrap` is set, or `fill`
/// is used for non-wrapping maps (DS:0x12, view byte 4 = grass tile 2).
/// `water_scroll` is a vertical pixel offset applied to tile 0 (water).
pub fn render_world(map: &WorldMap, tiles: &TileSet, palette: &[Rgb; 16], left: isize, top: isize, cols: usize, rows: usize) -> Vec<u8> {
    render_world_ex(map, tiles, palette, left, top, cols, rows, false, 0, None, None)
}

/// View-buffer encoding of DS:0x12 = 4 on village/town/castle: grass (tile 2).
pub const TOWN_FILL_TILE: u8 = 2;

pub fn render_world_ex(
    map: &WorldMap,
    tiles: &TileSet,
    palette: &[Rgb; 16],
    left: isize,
    top: isize,
    cols: usize,
    rows: usize,
    wrap: bool,
    water_scroll: u8,
    fill: Option<u8>,
    cell_water: Option<&[u8]>,
) -> Vec<u8> {
    let (tw, th) = (tiles.width, tiles.height);
    let pitch = cols * tw * 3;
    let mut out = vec![0u8; pitch * rows * th];
    for cy in 0..rows {
        for cx in 0..cols {
            let mut mx = left + cx as isize;
            let mut my = top + cy as isize;
            let t = if wrap {
                if map.width == 0 || map.height == 0 {
                    continue;
                }
                mx = mx.rem_euclid(map.width as isize);
                my = my.rem_euclid(map.height as isize);
                map.tile_at(mx as usize, my as usize) as usize
            } else if mx < 0 || my < 0 || mx as usize >= map.width || my as usize >= map.height {
                match fill {
                    Some(tile) => tile as usize,
                    None => continue,
                }
            } else {
                map.tile_at(mx as usize, my as usize) as usize
            };
            if t >= tiles.len() {
                continue;
            }
            let scroll = if t == 0 { cell_water.and_then(|p| p.get(cy * cols + cx).copied()).unwrap_or(water_scroll) as usize } else { 0 };
            blit_tile(&mut out, pitch, cx * tw, cy * th, cols * tw, &tiles.tiles[t], tw, th, palette, scroll, false);
        }
    }
    out
}

/// Colours used when drawing a dungeon/tower level without a dedicated
/// dungeon tileset (the overworld tiles do not apply: cell values are
/// feature codes, not tile-id x 4).
pub fn dungeon_colour(cell: DungeonCell) -> Rgb {
    match cell {
        DungeonCell::Floor => [0x20, 0x20, 0x20],
        DungeonCell::LadderUp => [0xE8, 0xD0, 0x40],
        DungeonCell::LadderDown => [0xC8, 0xA0, 0x20],
        DungeonCell::LadderBoth => [0xF0, 0xF0, 0x80],
        DungeonCell::Chest => [0x40, 0xC0, 0x40],
        DungeonCell::Wall => [0x70, 0x70, 0x78],
        DungeonCell::Door => [0xA0, 0x60, 0x20],
        DungeonCell::SecretDoor => [0x40, 0x60, 0xA0],
        DungeonCell::Other(_) => [0x80, 0x20, 0x20],
    }
}

/// Render one dungeon level as `side`x`side` cells of `tw`x`th` pixels.
pub fn render_dungeon_level(map: &DungeonMap, level: usize, tw: usize, th: usize) -> Vec<u8> {
    let pitch = DUNGEON_SIDE * tw * 3;
    let mut out = vec![0u8; pitch * DUNGEON_SIDE * th];
    if level >= map.level_count() {
        return out;
    }
    for y in 0..DUNGEON_SIDE {
        for x in 0..DUNGEON_SIDE {
            let c = dungeon_colour(map.kind_at(level, x, y));
            fill_rect(&mut out, pitch, x * tw, y * th, tw, th, c);
        }
    }
    out
}

/// Render every level into a 4x4 grid (64x64 cells, matching a world map).
pub fn render_dungeon_atlas(map: &DungeonMap, tw: usize, th: usize) -> Vec<u8> {
    let cols = 4;
    let cell = DUNGEON_SIDE;
    let width = cols * cell * tw;
    let height = cols * cell * th;
    let pitch = width * 3;
    let mut out = vec![0u8; pitch * height];
    for lv in 0..map.level_count().min(16) {
        let gx = lv % cols;
        let gy = lv / cols;
        let level = render_dungeon_level(map, lv, tw, th);
        let lw = cell * tw;
        let lh = cell * th;
        let lp = lw * 3;
        for y in 0..lh {
            let src = y * lp;
            let dst = (gy * lh + y) * pitch + gx * lw * 3;
            out[dst..dst + lp].copy_from_slice(&level[src..src + lp]);
        }
    }
    out
}

/// Draw `tile_id` at map cell (`mx`, `my`) inside a window whose top-left
/// cell is (`left`, `top`). Used to overlay the party on the overworld.
/// When `wrap` is set, a party on the torus edge is drawn in the wrapped cell.
pub fn overlay_tile(out: &mut [u8], map_w: usize, map_h: usize, tiles: &TileSet, palette: &[Rgb; 16], left: isize, top: isize, cols: usize, rows: usize, mx: isize, my: isize, tile_id: usize) {
    overlay_tile_ex(out, map_w, map_h, tiles, palette, left, top, cols, rows, mx, my, tile_id, false)
}

pub fn overlay_tile_ex(
    out: &mut [u8],
    map_w: usize,
    map_h: usize,
    tiles: &TileSet,
    palette: &[Rgb; 16],
    left: isize,
    top: isize,
    cols: usize,
    rows: usize,
    mx: isize,
    my: isize,
    tile_id: usize,
    wrap: bool,
) {
    let (cx, cy) = if wrap && map_w > 0 && map_h > 0 {
        let mx = mx.rem_euclid(map_w as isize);
        let my = my.rem_euclid(map_h as isize);
        ((mx - left).rem_euclid(map_w as isize), (my - top).rem_euclid(map_h as isize))
    } else {
        if mx < 0 || my < 0 || mx as usize >= map_w || my as usize >= map_h {
            return;
        }
        (mx - left, my - top)
    };
    if cx < 0 || cy < 0 || cx as usize >= cols || cy as usize >= rows {
        return;
    }
    if tile_id >= tiles.len() {
        return;
    }
    let (tw, th) = (tiles.width, tiles.height);
    let pitch = cols * tw * 3;
    blit_tile(out, pitch, cx as usize * tw, cy as usize * th, cols * tw, &tiles.tiles[tile_id], tw, th, palette, 0, false);
}

/// Like [`overlay_tile_ex`], optionally mirroring the tile left to right.
pub fn overlay_tile_flip(
    out: &mut [u8],
    map_w: usize,
    map_h: usize,
    tiles: &TileSet,
    palette: &[Rgb; 16],
    left: isize,
    top: isize,
    cols: usize,
    rows: usize,
    mx: isize,
    my: isize,
    tile_id: usize,
    wrap: bool,
    flip: bool,
) {
    let (cx, cy) = if wrap && map_w > 0 && map_h > 0 {
        let mx = mx.rem_euclid(map_w as isize);
        let my = my.rem_euclid(map_h as isize);
        ((mx - left).rem_euclid(map_w as isize), (my - top).rem_euclid(map_h as isize))
    } else {
        if mx < 0 || my < 0 || mx as usize >= map_w || my as usize >= map_h {
            return;
        }
        (mx - left, my - top)
    };
    if cx < 0 || cy < 0 || cx as usize >= cols || cy as usize >= rows {
        return;
    }
    if tile_id >= tiles.len() {
        return;
    }
    let (tw, th) = (tiles.width, tiles.height);
    let pitch = cols * tw * 3;
    blit_tile(out, pitch, cx as usize * tw, cy as usize * th, cols * tw, &tiles.tiles[tile_id], tw, th, palette, 0, flip);
}

fn blit_tile(out: &mut [u8], pitch: usize, dx: usize, dy: usize, _dst_w: usize, tile: &[u8], tw: usize, th: usize, palette: &[Rgb; 16], scroll_y: usize, flip: bool) {
    for py in 0..th {
        let src_y = (py + scroll_y) % th;
        let row = (dy + py) * pitch + dx * 3;
        for px in 0..tw {
            let sx = if flip { tw - 1 - px } else { px };
            let c = palette[(tile[src_y * tw + sx] & 0x0F) as usize];
            out[row + px * 3..row + px * 3 + 3].copy_from_slice(&c);
        }
    }
}

fn fill_rect(out: &mut [u8], pitch: usize, dx: usize, dy: usize, w: usize, h: usize, c: Rgb) {
    for py in 0..h {
        let row = (dy + py) * pitch + dx * 3;
        for px in 0..w {
            out[row + px * 3..row + px * 3 + 3].copy_from_slice(&c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::EGA_PALETTE;

    #[test]
    fn renders_expected_colours() {
        let tiles = TileSet { width: 2, height: 2, tiles: (0..10).map(|i| vec![i as u8; 4]).collect() };
        let mut bytes = vec![0u8; 4096];
        bytes[0] = 12; // tile id 3 (forest)
        bytes[1] = 8; // tile id 2 (grass)
        let map = WorldMap::parse(&bytes).unwrap();
        let fb = render_world(&map, &tiles, &EGA_PALETTE, 0, 0, 3, 1);
        assert_eq!(fb.len(), 3 * 2 * 3 * 2);
        assert_eq!(&fb[0..3], &EGA_PALETTE[3]);
        assert_eq!(&fb[6..9], &EGA_PALETTE[2]);
        let fb = render_world(&map, &tiles, &EGA_PALETTE, -1, 0, 1, 1);
        assert!(fb.iter().all(|&b| b == 0));
    }

    #[test]
    fn play_view_origin_is_x_minus_nine_and_y_minus_five_on_a_20x10_window() {
        // 0x5AB1: sbb al, 9 / sbb al, 5. Player (15, 25) → left 6, top 20.
        assert_eq!(play_view_origin(15, 25, 20, 10, true, 64, 64), (6, 20));
        assert_eq!(play_view_origin(0, 0, 20, 10, true, 64, 64), (55, 59));
        // Towns do not clamp: entry (31, 62) leaves three rows past the south edge.
        assert_eq!(play_view_origin(0, 0, 20, 10, false, 64, 64), (-9, -5));
        assert_eq!(play_view_origin(31, 62, 20, 10, false, 64, 64), (22, 57));
        // Ending flyover recentres on (32, 32) with the same subtract.
        assert_eq!(play_view_origin(32, 32, 20, 10, true, 64, 64), (23, 27));
    }

    #[test]
    fn town_fill_is_grass_for_coordinates_past_the_map_edge() {
        let mut tiles_data = vec![vec![0u8; 256]; 4];
        tiles_data[2][0] = 2; // grass pixel (0,0)
        let tiles = TileSet { width: 16, height: 16, tiles: tiles_data };
        let map = WorldMap::parse(&vec![0u8; 4096]).unwrap();
        let fb = render_world_ex(&map, &tiles, &EGA_PALETTE, 0, 57, 1, 10, false, 0, Some(TOWN_FILL_TILE), None);
        // rows 0..6 are in-map (y=57..63); 7..9 are fill (y=64..66)
        let in_map = 6 * 16 * 16 * 3; // last in-map row starts at row 6 of the 10
                                      // y=63 is row 6; y=64 is row 7 — fill grass colour index 2
        let at = 7 * 16 * 16 * 3;
        assert_eq!(&fb[at..at + 3], &EGA_PALETTE[2]);
        // in-map water stays tile 0 (black in this fixture)
        assert_eq!(&fb[0..3], &EGA_PALETTE[0]);
        let _ = in_map;
    }

    #[test]
    fn overlay_wraps_the_party_sprite_at_the_torus_edge() {
        let mut tiles_data = vec![vec![0u8; 256]; 61];
        tiles_data[60][0] = 15; // party pixel (0,0)
        let tiles = TileSet { width: 16, height: 16, tiles: tiles_data };
        let mut fb = vec![0u8; 20 * 10 * 16 * 16 * 3];
        // Player (0,0), origin (55, 59): the sprite belongs in screen column 9, row 5.
        overlay_tile_ex(&mut fb, 64, 64, &tiles, &EGA_PALETTE, 55, 59, 20, 10, 0, 0, 60, true);
        let x = 9 * 16;
        let y = 5 * 16;
        let pitch = 20 * 16 * 3;
        let at = y * pitch + x * 3;
        assert_eq!(&fb[at..at + 3], &EGA_PALETTE[15]);
    }

    #[test]
    fn water_scroll_rotates_tile_zero_rows() {
        let mut tile0 = vec![0u8; 256];
        for y in 0..16 {
            tile0[y * 16] = if y < 8 { 9 } else { 0 };
        }
        let tiles = TileSet { width: 16, height: 16, tiles: vec![tile0] };
        let bytes = vec![0u8; 4096]; // all water
        let map = WorldMap::parse(&bytes).unwrap();
        let fb = render_world_ex(&map, &tiles, &EGA_PALETTE, 0, 0, 1, 1, false, 8, None, None);
        // source row 8 (was colour 0) lands at destination row 0
        assert_eq!(&fb[0..3], &EGA_PALETTE[0]);
        // source row 0 (colour 9) lands at destination row 8
        let at = 8 * 16 * 3;
        assert_eq!(&fb[at..at + 3], &EGA_PALETTE[9]);
    }

    #[test]
    fn dungeon_atlas_is_sixty_four_by_sixty_four_cells() {
        let data = vec![0x80u8; 4096];
        let d = DungeonMap::parse(&data).unwrap();
        let fb = render_dungeon_atlas(&d, 2, 2);
        assert_eq!(fb.len(), 64 * 2 * 64 * 2 * 3);
        assert_eq!(&fb[0..3], &dungeon_colour(DungeonCell::Wall));
    }

    #[test]
    fn overlay_can_mirror_a_tile_left_to_right() {
        let tiles = TileSet { width: 2, height: 1, tiles: vec![vec![0; 2]; 20] };
        let mut set = tiles;
        set.tiles[17] = vec![1u8, 2];
        let mut pal = EGA_PALETTE;
        pal[1] = [10, 0, 0];
        pal[2] = [0, 10, 0];
        let map = WorldMap::parse(&vec![8u8; 4096]).unwrap();
        let mut out = render_world(&map, &set, &pal, 0, 0, 1, 1);
        overlay_tile_flip(&mut out, 64, 64, &set, &pal, 0, 0, 1, 1, 0, 0, 17, false, false);
        assert_eq!(&out[0..3], &[10, 0, 0], "left pixel is colour 1");
        assert_eq!(&out[3..6], &[0, 10, 0], "right pixel is colour 2");
        overlay_tile_flip(&mut out, 64, 64, &set, &pal, 0, 0, 1, 1, 0, 0, 17, false, true);
        assert_eq!(&out[0..3], &[0, 10, 0], "mirrored: left is colour 2");
        assert_eq!(&out[3..6], &[10, 0, 0], "mirrored: right is colour 1");
    }
}
