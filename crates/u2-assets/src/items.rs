//! Overhead item commands G)et, S)teal, V)iew, I)gnite, N)egate, H)yper,
//! J)ump and Y)ell, written from the owned Upgrade's letter dispatch
//! (docs/SPEC.md §24). Every handler ends at the shared end-of-command
//! (0x0C33, a normal turn) or its beeping variant (0x0C30).
//!
//! The state mirrors the original data segment: the 256-byte PLAYER record,
//! the 4,096-byte map buffer (a 64×64 overhead map, or sixteen 16×16
//! dungeon levels), the 256-byte monster arrays and the six-byte random
//! generator. Text is reported as inline EXE string offsets so the host can
//! print the user's own strings.

use crate::battle::CombatRng;

/// Inline string offsets in `ULTIMAII.EXE` (each follows a call to 0x51DF).
pub mod msg {
    pub const GET: u16 = 0x383E;
    pub const WHAT_LOWER: u16 = 0x385B;
    pub const WEAPON: u16 = 0x3868;
    pub const EMPTY: u16 = 0x3890;
    pub const ARMOUR: u16 = 0x389E;
    pub const WHAT_UPPER: u16 = 0x38CE;
    pub const CHEST: u16 = 0x38DC;
    pub const GOLD: u16 = 0x391C;
    pub const A: u16 = 0x3954;
    pub const TRILITHIUM: u16 = 0x395D;
    pub const HYPER: u16 = 0x3985;
    pub const IGNITE: u16 = 0x3997;
    pub const NONE_OWNED: u16 = 0x39B8;
    pub const JUMP: u16 = 0x39DF;
    pub const NEGATE: u16 = 0x3DD1;
    pub const NOT_EINSTEIN: u16 = 0x3DE7;
    pub const RUB_COIN: u16 = 0x3E13;
    pub const STEAL: u16 = 0x4128;
    pub const NO_LUCK: u16 = 0x4181;
    pub const STEAL_FOOD: u16 = 0x41E0;
    pub const STEAL_ARMOUR: u16 = 0x41FD;
    pub const STEAL_WEAPONS: u16 = 0x4228;
    pub const VIEW_WHAT: u16 = 0x4588;
    pub const VIEW_HELM: u16 = 0x45A0;
    pub const YELL: u16 = 0x4745;
    pub const UNLOCK: u16 = 0x44F4;
    pub const NO_DOOR: u16 = 0x4513;
    pub const NO_KEYS: u16 = 0x4548;
    /// Direction prompt words (0x2562).
    pub const NORTH: u16 = 0x25B3;
    pub const SOUTH: u16 = 0x25C1;
    pub const EAST: u16 = 0x25CF;
    pub const WEST: u16 = 0x25DC;
    pub const ALL: [u16; 32] = [
        UNLOCK,
        NO_DOOR,
        NO_KEYS,
        GET,
        WHAT_LOWER,
        WEAPON,
        EMPTY,
        ARMOUR,
        WHAT_UPPER,
        CHEST,
        GOLD,
        A,
        TRILITHIUM,
        HYPER,
        IGNITE,
        NONE_OWNED,
        JUMP,
        NEGATE,
        NOT_EINSTEIN,
        RUB_COIN,
        STEAL,
        NO_LUCK,
        STEAL_FOOD,
        STEAL_ARMOUR,
        STEAL_WEAPONS,
        VIEW_WHAT,
        VIEW_HELM,
        YELL,
        NORTH,
        SOUTH,
        EAST,
        WEST,
    ];
}

/// PLAYER offsets used here (DS:0x36 + offset in the original).
mod p {
    pub const CLASS: usize = 0x11;
    pub const MAP_ONES: usize = 0x14;
    pub const FOOD_HIGH: usize = 0x1D;
    pub const GOLD_HIGH: usize = 0x22;
    pub const GOLD_LOW: usize = 0x23;
    pub const TORCHES: usize = 0x2E;
    /// Weapon n is at 0x40 + n.
    pub const WEAPON_BASE: usize = 0x40;
    /// Armour n is at 0x60 + n.
    pub const ARMOUR_BASE: usize = 0x60;
    pub const KEYS: usize = 0x2F;
    pub const HELM: usize = 0xA5;
    pub const COIN: usize = 0xAD;
    pub const TRILITHIUM: usize = 0xAF;
}

/// Cell bytes the handlers test.
const SHIELD_VIEW: u8 = 0x2A;
const SWORD_VIEW: u8 = 0x2C;
const DUNGEON_CHEST: u8 = 0x40;
const GRASS: u8 = 0x08;
const COUNTER: u8 = 0x7C;
const SHOPKEEPER: u8 = 0x68;
const LOCKED_DOOR: u8 = 0xA0;

/// True when every offset is an inline string after `call 0x51DF`.
pub fn strings_present(exe: &[u8]) -> bool {
    msg::ALL.iter().all(|&o| {
        let o = o as usize;
        o >= 3 && o < exe.len() && exe[o - 3] == 0xE8 && {
            let rel = u16::from_le_bytes([exe[o - 2], exe[o - 1]]);
            // Call target, in file offsets: next instruction + displacement.
            (o as u16).wrapping_add(rel) == 0x51DF
        }
    })
}

/// What the original prints: inline strings and single characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Msg(u16),
    Char(u8),
}

/// How a command left the shared end-of-command code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// 0x0C33: a normal command turn.
    Turn,
    /// 0x0C30: beep first, then the same turn.
    Beep,
}

/// The original data-segment state the item commands touch.
#[derive(Debug, Clone)]
pub struct ItemState {
    pub player: Vec<u8>,
    /// DS:[0x472] buffer: 64×64 overhead cells, or sixteen 16×16 levels.
    pub cells: Vec<u8>,
    /// DS:0x137, eight parallel 32-slot arrays.
    pub mons: Vec<u8>,
    pub rng: CombatRng,
    pub x: u8,
    pub y: u8,
    /// DS:0x14: the view byte under the party ((cell >> 1) & 0xFE
    /// overhead; the raw cell in a dungeon).
    pub tile: u8,
    /// DS:0x25: the dungeon level.
    pub level: u8,
    /// DS:0x26A: the Negate Time counter.
    pub freeze: u8,
    /// DS:0x26: cleared by every letter command; I)gnite sets 0x96 below.
    pub light: u8,
    pub out: Vec<Out>,
}

/// x86 ADC returning (result, carry, auxiliary carry).
fn adc(a: u8, b: u8, c: bool) -> (u8, bool, bool) {
    let sum = a as u16 + b as u16 + c as u16;
    let af = (a & 0x0F) + (b & 0x0F) + c as u8 > 0x0F;
    (sum as u8, sum > 0xFF, af)
}

/// x86 DAA after an addition.
fn daa(al: u8, cf: bool, af: bool) -> (u8, bool) {
    let mut r = al;
    if (al & 0x0F) > 9 || af {
        r = r.wrapping_add(6);
    }
    if al > 0x99 || cf {
        (r.wrapping_add(0x60), true)
    } else {
        (r, false)
    }
}

/// `clc; adc al, n; daa` with a binary n below 10 (a carry out is lost).
pub fn bcd_add(v: u8, n: u8) -> u8 {
    let (r, c, a) = adc(v, n, false);
    daa(r, c, a).0
}

/// `add al, n; daa; jnc; mov al, 0x99` (file 0x4BEB): saturating BCD add.
pub fn bcd_add_saturating(v: u8, n: u8) -> u8 {
    let (r, c, a) = adc(v, n, false);
    let (r, c) = daa(r, c, a);
    if c {
        0x99
    } else {
        r
    }
}

/// `clc; adc al, 1; daa` (BCD increment; a carry out is lost).
pub fn bcd_inc(v: u8) -> u8 {
    let (r, c, a) = adc(v, 1, false);
    daa(r, c, a).0
}

/// `stc; cmc; sbb al, 1; das` (BCD decrement).
pub fn bcd_dec(v: u8) -> u8 {
    crate::generation::sub_das(v, 1).0
}

impl ItemState {
    /// DS:0x4A is PLAYER 0x14 (the map number's ones digit): 0 planet,
    /// 1 village, 2 town, 3 castle, 4 tower, 5 dungeon.
    pub fn map_type(&self) -> u8 {
        self.player[p::MAP_ONES]
    }

    fn say(&mut self, m: u16) {
        self.out.push(Out::Msg(m));
    }

    /// 0x52B3: the byte at DS:[0x472] + y·64 + x (16-bit, no wrap to the
    /// map). Bytes past the 4,096-byte buffer are other program data in the
    /// original; they read as zero here (SPEC §24, provisional).
    fn overhead_cell(&self, x: u8, y: u8) -> u8 {
        let i = (y as usize) * 64 + x as usize;
        self.cells.get(i).copied().unwrap_or(0)
    }

    fn set_overhead_cell(&mut self, x: u8, y: u8, v: u8) {
        let i = (y as usize) * 64 + x as usize;
        if let Some(c) = self.cells.get_mut(i) {
            *c = v;
        }
    }

    /// 0x1651: the dungeon cell at level·256 + low byte of (y·16 + x).
    fn dungeon_index(&self) -> usize {
        let shifted = (self.y as u16) << 4;
        let carry = (shifted >> 8) & 1;
        let low = ((shifted as u8) as u16 + self.x as u16 + carry) as u8;
        (self.level as usize) * 256 + low as usize
    }

    fn rnd(&mut self) -> u8 {
        self.rng.byte()
    }

    fn inc(&mut self, o: usize) {
        self.player[o] = bcd_inc(self.player[o]);
    }

    /// 0x381C: overhead only, the picked-up item becomes grass.
    fn clear_item(&mut self) {
        if self.map_type() < 4 {
            self.set_overhead_cell(self.x, self.y, GRASS);
        }
    }

    fn get_weapon(&mut self) -> End {
        self.say(msg::WEAPON);
        self.clear_item();
        let n = self.rnd() & 7;
        if n == 0 {
            self.say(msg::EMPTY);
        } else {
            self.inc(p::WEAPON_BASE + n as usize);
        }
        End::Turn
    }

    fn get_armour(&mut self) -> End {
        self.say(msg::ARMOUR);
        self.clear_item();
        let n = self.rnd() & 3;
        if n == 0 {
            self.say(msg::EMPTY);
        } else {
            self.inc(p::ARMOUR_BASE + n as usize);
        }
        End::Turn
    }

    /// G (0x383B).
    pub fn get(&mut self) -> End {
        self.say(msg::GET);
        if self.map_type() < 4 {
            return match self.tile {
                SHIELD_VIEW => self.get_armour(),
                SWORD_VIEW => self.get_weapon(),
                _ => {
                    self.say(msg::WHAT_LOWER);
                    End::Turn
                }
            };
        }
        if self.tile != DUNGEON_CHEST {
            self.say(msg::WHAT_UPPER);
            return End::Turn;
        }
        self.say(msg::CHEST);
        let i = self.dungeon_index();
        if let Some(c) = self.cells.get_mut(i) {
            *c = 0;
        }
        let level = self.level;
        if level == 0x0F {
            self.say(msg::TRILITHIUM);
            self.inc(p::TRILITHIUM);
            return End::Turn;
        }
        if self.rnd() >= 0x40 {
            self.say(msg::GOLD);
            let r = self.rnd() & 0x1F;
            let (a, c, _) = adc(r, level, false);
            let (a, _, _) = adc(a, level, c);
            let a = a & 0x77;
            let (lo, c, af) = adc(a, self.player[p::GOLD_LOW], false);
            let (lo, c) = daa(lo, c, af);
            self.player[p::GOLD_LOW] = lo;
            let (hi, c2, af) = adc(self.player[p::GOLD_HIGH], 0, c);
            self.player[p::GOLD_HIGH] = daa(hi, c2, af).0;
            return End::Turn;
        }
        if level & 1 == 1 {
            self.get_armour()
        } else {
            self.say(msg::A);
            self.get_weapon()
        }
    }

    /// S (0x4125): the prompt, before the direction key.
    pub fn steal_prompt(&mut self) {
        self.say(msg::STEAL);
    }

    /// 0x2562's direction word.
    pub fn say_direction(&mut self, dx: i8, dy: i8) {
        self.say(match (dx, dy) {
            (0, -1) => msg::NORTH,
            (0, 1) => msg::SOUTH,
            (1, 0) => msg::EAST,
            _ => msg::WEST,
        });
    }

    fn no_luck(&mut self) -> End {
        self.say(msg::NO_LUCK);
        if self.rnd() & 7 == 0 && self.map_type() != 0 {
            // 0x133A: slots 0–7 turn hostile (and the prompt-cleared slot 0).
            for i in 0..8 {
                self.mons[0xA0 + i] = 1;
            }
        }
        End::Turn
    }

    /// S after the direction (one of the four unit steps).
    pub fn steal(&mut self, dx: i8, dy: i8) -> End {
        self.say_direction(dx, dy);
        self.out.push(Out::Char(0x8D));
        let x1 = self.x.wrapping_add(dx as u8);
        let y1 = self.y.wrapping_add(dy as u8);
        let first = self.overhead_cell(x1, y1);
        if !(first >= 0x80 || first == COUNTER) {
            return self.no_luck();
        }
        let x2 = x1.wrapping_add(dx as u8);
        let y2 = y1.wrapping_add(dy as u8);
        if self.overhead_cell(x2, y2) != SHOPKEEPER {
            return self.no_luck();
        }
        if self.player[p::CLASS] != 3 && self.rnd() >= 0x80 {
            return self.no_luck();
        }
        if self.rnd() >= 0x80 || self.mons[0xA0] == 1 {
            return self.no_luck();
        }
        if !matches!(self.map_type(), 1 | 2) || self.y >= 0x20 {
            return self.no_luck();
        }
        match (self.map_type(), self.x >= 0x20) {
            (1, true) => {
                self.say(msg::STEAL_FOOD);
                self.inc(p::FOOD_HIGH);
            }
            (1, false) => return self.no_luck(),
            (_, true) => {
                self.say(msg::STEAL_ARMOUR);
                let n = (self.rnd() & 3) + 1;
                self.inc(p::ARMOUR_BASE + n as usize);
            }
            (_, false) => {
                self.say(msg::STEAL_WEAPONS);
                let n = (self.rnd() & 7) + 1;
                self.inc(p::WEAPON_BASE + n as usize);
            }
        }
        End::Turn
    }

    /// U (0x44F1): the prompt, before the direction key.
    pub fn unlock_prompt(&mut self) {
        self.say(msg::UNLOCK);
    }

    /// U after the direction. Only east/west can unlock; the door cell
    /// (y·64 + x + dx, also below ground) must be 0xA0 and a key is used;
    /// the door becomes twice the view byte under the party.
    pub fn unlock(&mut self, dx: i8, dy: i8) -> End {
        self.say_direction(dx, dy);
        if dx == 0 {
            self.say(msg::NO_DOOR);
            return End::Beep;
        }
        let x1 = self.x.wrapping_add(dx as u8);
        if self.overhead_cell(x1, self.y) != LOCKED_DOOR {
            self.say(msg::NO_DOOR);
            return End::Beep;
        }
        if self.player[p::KEYS] == 0 {
            self.say(msg::NO_KEYS);
            return End::Beep;
        }
        self.player[p::KEYS] = bcd_dec(self.player[p::KEYS]);
        let v = self.tile.wrapping_add(self.tile);
        self.set_overhead_cell(x1, self.y, v);
        End::Turn
    }

    /// V (0x457E). `Some(plots)` means the helm view is on screen and the
    /// command finishes after the next key; each plot is (x, y, cell).
    pub fn view(&mut self) -> Result<Vec<(u8, u8, u8)>, End> {
        if self.player[p::HELM] == 0 || self.map_type() >= 4 {
            self.say(msg::VIEW_WHAT);
            return Err(End::Turn);
        }
        self.say(msg::VIEW_HELM);
        self.player[p::HELM] = bcd_dec(self.player[p::HELM]);
        let mut plots = Vec::with_capacity(4096);
        for y in 0..64u8 {
            for x in 0..64u8 {
                plots.push((x, y, self.overhead_cell(x, y)));
            }
        }
        Ok(plots)
    }

    /// I (0x3994).
    pub fn ignite(&mut self) -> End {
        self.say(msg::IGNITE);
        if self.map_type() < 4 {
            return End::Turn;
        }
        if self.player[p::TORCHES] == 0 {
            self.say(msg::NONE_OWNED);
            return End::Beep;
        }
        self.player[p::TORCHES] = bcd_dec(self.player[p::TORCHES]);
        self.light = 0x96;
        End::Turn
    }

    /// N (0x3DCE): the coin freezes monsters for twenty turns.
    pub fn negate(&mut self) -> End {
        self.say(msg::NEGATE);
        if self.player[p::COIN] == 0 {
            self.say(msg::NOT_EINSTEIN);
            return End::Turn;
        }
        self.player[p::COIN] = bcd_dec(self.player[p::COIN]);
        self.say(msg::RUB_COIN);
        self.freeze = 0x14;
        End::Turn
    }

    /// H (0x3982).
    pub fn hyper(&mut self) -> End {
        self.say(msg::HYPER);
        End::Turn
    }

    /// J (0x39DC).
    pub fn jump(&mut self) -> End {
        self.say(msg::JUMP);
        End::Turn
    }

    /// Y (0x4742): the prompt; then [`ItemState::yell_key`] per raw key.
    pub fn yell_prompt(&mut self) {
        self.say(msg::YELL);
    }

    /// One raw keystroke (no translation); echoed. True at Return.
    pub fn yell_key(&mut self, ascii: u8) -> bool {
        self.out.push(Out::Char(ascii));
        ascii == 0x0D
    }
}

/// EGA driver function 0x21 (owned `ega.drv`): a cell byte's colour class,
/// an index into the driver's colour table at file offset 0x105.
pub fn view_class(cell: u8) -> usize {
    // The driver tests exact bytes first, then upper bounds in order.
    #[allow(clippy::match_overlapping_arm)]
    match cell {
        0x00 => 0,
        0x04 => 1,
        0x08 => 2,
        0x0C => 3,
        0x10 => 4,
        0x5C => 5,
        0x70 => 6,
        0xC0 => 7,
        0..=0x28 => 8,
        0..=0x6C => 9,
        0..=0xEC => 10,
        _ => 9,
    }
}

/// Offset of the eleven-colour table in `ega.drv`.
pub const EGA_VIEW_COLOURS: usize = 0x105;
/// The view is drawn at (16, 16): each cell is a 4×2-pixel block.
pub const VIEW_ORIGIN: (usize, usize) = (16, 16);
/// Driver function 0x15 clears 320×160 one-byte pixels before the plots.
pub const VIEW_WIDTH: usize = 320;
pub const VIEW_HEIGHT: usize = 160;

/// The driver's eleven colour indices, read from the owned `ega.drv`.
pub fn view_colours(driver: &[u8]) -> Option<[u8; 11]> {
    driver.get(EGA_VIEW_COLOURS..EGA_VIEW_COLOURS + 11)?.try_into().ok()
}

/// Pixel writes (y·320 + x, colour) of one plot, in the driver's order.
pub fn view_plot(colours: &[u8; 11], x: u8, y: u8, cell: u8) -> Vec<(usize, u8)> {
    let colour = colours[view_class(cell)];
    let mut w = Vec::with_capacity(8);
    for dx in (0..4).rev() {
        for dy in (0..2).rev() {
            let px = VIEW_ORIGIN.0 + x as usize * 4 + dx;
            let py = VIEW_ORIGIN.1 + y as usize * 2 + dy;
            w.push((py * VIEW_WIDTH + px, colour));
        }
    }
    w
}

/// The whole helm view as 320×160 EGA colour indices.
pub fn view_frame(colours: &[u8; 11], plots: &[(u8, u8, u8)]) -> Vec<u8> {
    let mut frame = vec![0u8; VIEW_WIDTH * VIEW_HEIGHT];
    for &(x, y, c) in plots {
        for (a, v) in view_plot(colours, x, y, c) {
            if let Some(px) = frame.get_mut(a) {
                *px = v;
            }
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_bytes_keep_the_original_daa_results() {
        // Saved counts need not be valid BCD; the original adds raw bytes.
        assert_eq!(bcd_add(0x09, 2), 0x11);
        assert_eq!(bcd_add(0x99, 2), 0x01);
        assert_eq!(bcd_add(0x1f, 5), 0x2a);
        assert_eq!(bcd_add_saturating(0x97, 4), 0x99);
        assert_eq!(bcd_add_saturating(0x45, 4), 0x49);
        assert_eq!(bcd_add_saturating(0xa0, 1), 0x99);
    }

    fn state(map_type: u8) -> ItemState {
        let mut player = vec![0; 256];
        player[p::MAP_ONES] = map_type;
        ItemState { player, cells: vec![GRASS; 4096], mons: vec![0; 256], rng: CombatRng::seeded(7), x: 40, y: 10, tile: 0, level: 0, freeze: 0, light: 0, out: Vec::new() }
    }

    #[test]
    fn bcd_helpers_follow_x86() {
        assert_eq!(bcd_inc(0x09), 0x10);
        assert_eq!(bcd_inc(0x99), 0x00);
        assert_eq!(bcd_dec(0x10), 0x09);
        assert_eq!(bcd_dec(0x01), 0x00);
        assert_eq!(daa(0x0A, false, false), (0x10, false));
    }

    #[test]
    fn get_sword_clears_cell_and_reports_what_otherwise() {
        let mut s = state(0);
        s.tile = SWORD_VIEW;
        s.cells[10 * 64 + 40] = 22 * 4;
        assert_eq!(s.get(), End::Turn);
        assert_eq!(s.cells[10 * 64 + 40], GRASS);
        assert_eq!(s.out[..2], [Out::Msg(msg::GET), Out::Msg(msg::WEAPON)]);
        let mut s = state(2);
        assert_eq!(s.get(), End::Turn);
        assert_eq!(s.out, vec![Out::Msg(msg::GET), Out::Msg(msg::WHAT_LOWER)]);
    }

    #[test]
    fn chest_on_level_fifteen_is_trilithium() {
        let mut s = state(5);
        s.tile = DUNGEON_CHEST;
        s.level = 15;
        s.x = 3;
        s.y = 4;
        s.cells[15 * 256 + 4 * 16 + 3] = DUNGEON_CHEST;
        s.get();
        assert_eq!(s.player[p::TRILITHIUM], 1);
        assert_eq!(s.cells[15 * 256 + 4 * 16 + 3], 0);
    }

    #[test]
    fn steal_needs_counter_then_shopkeeper() {
        let mut s = state(2);
        assert_eq!(s.steal(1, 0), End::Turn);
        assert!(s.out.contains(&Out::Msg(msg::NO_LUCK)));
    }

    #[test]
    fn steal_on_a_planet_or_below_ground_is_no_luck() {
        // S is a shop crime (types 1–2). Types 0, 4 and 5 have no type 4/5
        // rows in the 7,600-row fixture, but the same handler exits through
        // "No luck!" before the stock tables (the map-type gate is 1 | 2).
        for typ in [0u8, 4, 5] {
            let mut s = state(typ);
            s.player[p::CLASS] = 3;
            let before = s.player.clone();
            assert_eq!(s.steal(1, 0), End::Turn);
            assert!(s.out.contains(&Out::Msg(msg::NO_LUCK)));
            assert_eq!(s.player, before);
        }
    }

    #[test]
    fn negate_and_ignite_use_bcd_counts() {
        let mut s = state(0);
        s.player[p::COIN] = 0x10;
        s.negate();
        assert_eq!((s.player[p::COIN], s.freeze), (0x09, 0x14));
        let mut s = state(4);
        assert_eq!(s.ignite(), End::Beep);
        s.player[p::TORCHES] = 2;
        assert_eq!(s.ignite(), End::Turn);
        assert_eq!((s.player[p::TORCHES], s.light), (1, 0x96));
    }

    #[test]
    fn view_classes() {
        assert_eq!(view_class(0x08), 2);
        assert_eq!(view_class(0x09), 8);
        assert_eq!(view_class(0x54), 9);
        assert_eq!(view_class(0xA0), 10);
        assert_eq!(view_class(0xF0), 9);
    }
}
