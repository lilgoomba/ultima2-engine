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
        (left.clamp(0, (map_w as isize - cols as isize).max(0)), top.clamp(0, (map_h as isize - rows as isize).max(0)))
    }
}

/// Render a `cols` x `rows` cell window whose top-left cell is
/// (`left`, `top`) into an RGB24 buffer of
/// `(cols * tiles.width) x (rows * tiles.height)` pixels.
/// Cells outside the map are drawn black unless `wrap` is set.
/// `water_scroll` is a vertical pixel offset applied to tile 0 (water).
pub fn render_world(map: &WorldMap, tiles: &TileSet, palette: &[Rgb; 16], left: isize, top: isize, cols: usize, rows: usize) -> Vec<u8> {
    render_world_ex(map, tiles, palette, left, top, cols, rows, false, 0)
}

pub fn render_world_ex(map: &WorldMap, tiles: &TileSet, palette: &[Rgb; 16], left: isize, top: isize, cols: usize, rows: usize, wrap: bool, water_scroll: u8) -> Vec<u8> {
    let (tw, th) = (tiles.width, tiles.height);
    let pitch = cols * tw * 3;
    let mut out = vec![0u8; pitch * rows * th];
    for cy in 0..rows {
        for cx in 0..cols {
            let mut mx = left + cx as isize;
            let mut my = top + cy as isize;
            if wrap {
                if map.width == 0 || map.height == 0 {
                    continue;
                }
                mx = mx.rem_euclid(map.width as isize);
                my = my.rem_euclid(map.height as isize);
            } else if mx < 0 || my < 0 || mx as usize >= map.width || my as usize >= map.height {
                continue;
            }
            let t = map.tile_at(mx as usize, my as usize) as usize;
            if t >= tiles.len() {
                continue;
            }
            let scroll = if t == 0 { water_scroll as usize } else { 0 };
            blit_tile(&mut out, pitch, cx * tw, cy * th, cols * tw, &tiles.tiles[t], tw, th, palette, scroll);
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
pub fn overlay_tile(out: &mut [u8], map_w: usize, map_h: usize, tiles: &TileSet, palette: &[Rgb; 16], left: isize, top: isize, cols: usize, rows: usize, mx: isize, my: isize, tile_id: usize) {
    if mx < 0 || my < 0 || mx as usize >= map_w || my as usize >= map_h {
        return;
    }
    let cx = mx - left;
    let cy = my - top;
    if cx < 0 || cy < 0 || cx as usize >= cols || cy as usize >= rows {
        return;
    }
    if tile_id >= tiles.len() {
        return;
    }
    let (tw, th) = (tiles.width, tiles.height);
    let pitch = cols * tw * 3;
    blit_tile(out, pitch, cx as usize * tw, cy as usize * th, cols * tw, &tiles.tiles[tile_id], tw, th, palette, 0);
}

fn blit_tile(out: &mut [u8], pitch: usize, dx: usize, dy: usize, _dst_w: usize, tile: &[u8], tw: usize, th: usize, palette: &[Rgb; 16], scroll_y: usize) {
    for py in 0..th {
        let src_y = (py + scroll_y) % th;
        let row = (dy + py) * pitch + dx * 3;
        for px in 0..tw {
            let c = palette[(tile[src_y * tw + px] & 0x0F) as usize];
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
        assert_eq!(play_view_origin(0, 0, 20, 10, false, 64, 64), (0, 0));
        // Ending flyover recentres on (32, 32) with the same subtract.
        assert_eq!(play_view_origin(32, 32, 20, 10, true, 64, 64), (23, 27));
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
        let fb = render_world_ex(&map, &tiles, &EGA_PALETTE, 0, 0, 1, 1, false, 8);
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
}
