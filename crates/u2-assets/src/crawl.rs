//! First-person dungeon and tower turns (SPEC §25), independently restated
//! from the owned Upgrade study of the loop at 0x29C0, the dungeon phase at
//! 0x135F, K/D/A below ground and the first-person view at 0x6200. No game
//! data is embedded: perspective tables are read from the user's EXE and
//! the monster picture from the user's MONSTERS file and driver at runtime.
use crate::battle::CombatRng;
use crate::items::Out;

/// Inline string offsets (file offsets of the text after `call 0x51DF`).
pub mod msg {
    pub const CMD_SLEEP: u16 = 0x29CB;
    pub const Z: u16 = 0x29D9;
    pub const CMD: u16 = 0x29F5;
    pub const PASS_IDLE: u16 = 0x2A2A;
    pub const ADVANCE: u16 = 0x2A65;
    pub const BLOCKED: u16 = 0x2A77;
    pub const TRAP: u16 = 0x2ABD;
    pub const ESCAPED: u16 = 0x2AE9;
    pub const TURN_LEFT: u16 = 0x2B16;
    pub const TURN_RIGHT: u16 = 0x2B48;
    pub const RETREAT: u16 = 0x2B7B;
    pub const RETREAT_BLOCKED: u16 = 0x2B8D;
    pub const PASS: u16 = 0x2BBF;
    pub const DARK: u16 = 0x149F;
    pub const BURNED_OUT: u16 = 0x14B7;
    pub const TORCH_BLOWN: u16 = 0x15B5;
    pub const GREMLIN: u16 = 0x15DD;
    pub const MAGIC: u16 = 0x1614;
    pub const ATTACK: u16 = 0x2D92;
    pub const HIT: u16 = 0x3091;
    pub const KILLED: u16 = 0x3105;
    pub const EXP: u16 = 0x3139;
    pub const MISS: u16 = 0x3167;
    pub const DESCEND: u16 = 0x3550;
    pub const DESCEND_WHAT: u16 = 0x3566;
    pub const KLIMB: u16 = 0x39F4;
    pub const KLIMB_WHAT: u16 = 0x3A08;
    pub const TO_LEVEL: u16 = 0x3A2D;
    pub const ILLEGAL: u16 = 0x2478;
    pub const CAST: u16 = 0x330E;
    pub const NEED_WAND: u16 = 0x336A;
    pub const NO_SPELL: u16 = 0x339F;
    pub const FAILED: u16 = 0x33D3;
}

/// Offsets of the parallel 32-slot monster arrays in the MON buffer.
mod mon {
    pub const X: usize = 0;
    pub const Y: usize = 32;
    pub const HITS: usize = 64;
    pub const TYPE: usize = 96;
    pub const LEVEL: usize = 128;
    pub const NEW_X: usize = 192;
    pub const NEW_Y: usize = 224;
}

/// PLAYER offsets used here.
mod p {
    pub const STR: usize = 0x15;
    pub const AGI: usize = 0x16;
    pub const HITS: usize = 0x1B;
    pub const FOOD: usize = 0x1D;
    pub const EXP: usize = 0x20;
    pub const GOLD: usize = 0x22;
    pub const WEAPON: usize = 0x2B;
    pub const ARMOUR: usize = 0x2C;
    pub const TOOLS: usize = 0x30;
    pub const SPELL: usize = 0x2D;
    pub const SPELLS: usize = 0x80;
    pub const WAND: usize = 0xA1;
    pub const STAFF: usize = 0xA2;
}

/// Driver function codes (BP for 0x7EE4) the dungeon turn issues, apart
/// from text and pixels.
pub mod drv {
    pub const SOUND: u8 = 0x12;
    /// Invert a 0x80-wide block (0x543E, around the hit sound).
    pub const INVERT: u8 = 0x1E;
    pub const CLEAR_VIEW: u8 = 0x15;
    pub const MONSTER: u8 = 0x24;
    pub const SHOW: u8 = 0x39;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Up arrow (DS:0x26E).
    Advance,
    /// Down arrow.
    Retreat,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Space.
    Pass,
    /// No key for the whole input wait (0x2A27).
    Idle,
}

/// How the turn left the original code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Back at 0x0A6F, ready for the next command.
    Turn,
    /// 0x0E62.
    Death,
    /// 0x3A44: climbed out above level 0 (tower: below level 0).
    Surface,
}

/// Original data-segment state below ground.
#[derive(Debug, Clone)]
pub struct Crawl {
    /// DS:[0x472]: sixteen 16×16 levels.
    pub cells: Vec<u8>,
    /// DS:0x137: the eight 32-slot arrays.
    pub mons: Vec<u8>,
    /// DS:0/1.
    pub x: u8,
    pub y: u8,
    /// DS:2/3, facing.
    pub dx: u8,
    pub dy: u8,
    /// DS:0x25.
    pub level: u8,
    /// DS:0x26: torch turns left.
    pub light: u8,
    /// DS:0x4A: 4 tower, 5 dungeon.
    pub map_type: u8,
    /// DS:0x14/0x15/0x16: cell under, ahead and behind, as of the last view.
    pub view: [u8; 3],
    /// DS:0x23/0x24: the last square the code looked up. The ladder spells
    /// test this left-over square, so it is part of the state.
    pub scratch: [u8; 2],
    /// Engine options for the next turns (not original state; the default
    /// is the original game). Set by `PlayState` before each turn.
    pub opts: CrawlOpts,
}

/// The engine options a dungeon turn honours (docs/ENHANCEMENTS.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrawlOpts {
    /// God mode: monster blows and traps never hurt or kill, starvation
    /// leaves the larder empty instead of killing, a landed blow kills.
    pub god: bool,
    /// The food a dungeon turn costs, in packed-BCD hundredths: 0x10 is the
    /// original 0.10; food use Half makes it 0x05 and Off 0x00.
    pub food_cost: u8,
    /// Overhead thieves and dungeon gremlins take items or food. On (the
    /// default) is the original.
    pub thief_steal: bool,
}

impl Default for CrawlOpts {
    fn default() -> Self {
        CrawlOpts { god: false, food_cost: 0x10, thief_steal: true }
    }
}

/// How the C)ast handler (0x330B) left: through 0x0C33 or to the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastEnd {
    Turn,
    Surface,
}

/// The shared start of C)ast, overhead and below ground: the spell name,
/// the wand/staff test, the count and its BCD decrement, and "-Failed!"
/// above ground. Returns the spell when the dungeon part runs.
pub fn cast_prefix(player: &mut [u8], map_type: u8, out: &mut Vec<Out>, names: &[u16; 256]) -> Option<u8> {
    out.push(Out::Msg(msg::CAST));
    let spell = player[p::SPELL];
    out.push(Out::Msg(names[spell.wrapping_add(0x24) as usize]));
    if player[p::WAND].wrapping_add(player[p::STAFF]) == 0 {
        out.push(Out::Msg(msg::NEED_WAND));
        return None;
    }
    if spell == 0 {
        return None;
    }
    let i = p::SPELLS + spell as usize;
    let count = player.get(i).copied().unwrap_or(0);
    if count == 0 {
        out.push(Out::Msg(msg::NO_SPELL));
        return None;
    }
    player[i] = sbb_das(count, 1, false).0;
    if map_type < 4 {
        out.push(Out::Msg(msg::FAILED));
        return None;
    }
    Some(spell)
}

/// File offsets of the strings 0x528C prints: the string after the n-th NUL
/// from CS 0x4C60 (file 0x4E60).
pub fn table_names(exe: &[u8]) -> [u16; 256] {
    let mut names = [0u16; 256];
    let base = 0x4E60usize;
    let mut nul_ends = Vec::with_capacity(256);
    let mut i = base;
    while nul_ends.len() < 256 && i < exe.len() {
        if exe[i] == 0 {
            nul_ends.push(i + 1);
        }
        i += 1;
    }
    for n in 1..256 {
        names[n] = nul_ends.get(n - 1).map(|&o| o.min(0xFFFF) as u16).unwrap_or(0);
    }
    names
}

/// Everything the turn emits, in order.
#[derive(Debug, Clone, Default)]
pub struct TurnOut {
    pub out: Vec<Out>,
    /// Driver calls other than text/pixels, with (distance, type) for monsters.
    pub driver: Vec<(u8, u16, u8)>,
    /// Line requests at 0x69B3: x1, y1, x2, y2.
    pub lines: Vec<[u8; 4]>,
    /// Pixels plotted through driver 0x18, in view coordinates.
    pub plots: Vec<(u8, u8)>,
    /// CS:1354 / CS:136B: 0x60AC on a same-level attack, 0x60F2 when it hits.
    pub sounds: Vec<crate::speaker::Effect>,
    /// The same picture as surfaces and objects, for the Enhanced view only
    /// (not original state; the lines and plots above are the original).
    pub scene: crate::dscene::Scene,
}

impl TurnOut {
    fn say(&mut self, m: u16) {
        self.out.push(Out::Msg(m));
    }
    fn char(&mut self, c: u8) {
        self.out.push(Out::Char(c));
    }
    fn bcd(&mut self, v: u8) {
        self.char(0x30 | (v >> 4));
        self.char(0x30 | (v & 15));
    }
    fn drv(&mut self, code: u8) {
        self.driver.push((code, 0, 0));
    }
}

/// x86 SBB then DAS with a borrow in; returns the result and the borrow out.
pub(crate) fn sbb_das(a: u8, b: u8, cin: bool) -> (u8, bool) {
    let wide = a as i16 - b as i16 - cin as i16;
    let r = wide as u8;
    let cf = wide < 0;
    let af = ((a & 15) as i16) - ((b & 15) as i16) - (cin as i16) < 0;
    let mut al = r;
    let mut carry = false;
    if (r & 15) > 9 || af {
        let (v, borrow) = al.overflowing_sub(6);
        al = v;
        carry = cf || borrow;
    }
    if r > 0x99 || cf {
        al = al.wrapping_sub(0x60);
        carry = true;
    }
    (al, carry)
}

/// x86 ADC then DAA with a carry in.
fn adc_daa(a: u8, b: u8, cin: bool) -> (u8, bool) {
    let sum = a as u16 + b as u16 + cin as u16;
    let af = (a & 15) + (b & 15) + cin as u8 > 15;
    let al = sum as u8;
    let cf = sum > 255;
    let mut r = al;
    if (al & 15) > 9 || af {
        r = r.wrapping_add(6);
    }
    if al > 0x99 || cf {
        (r.wrapping_add(0x60), true)
    } else {
        (r, false)
    }
}

/// Subtract `n` from a two-byte BCD value (high first) the original way;
/// true when it borrowed (the caller's death branch).
fn sub2(pl: &mut [u8], hi: usize, n: u8) -> bool {
    let (lo, b) = sbb_das(pl[hi + 1], n, false);
    let (h, b) = sbb_das(pl[hi], 0, b);
    pl[hi + 1] = lo;
    pl[hi] = h;
    b
}

fn add2(pl: &mut [u8], hi: usize, n: u8) {
    let (lo, c) = adc_daa(pl[hi + 1], n, false);
    let (h, _) = adc_daa(pl[hi], 0, c);
    pl[hi + 1] = lo;
    pl[hi] = h;
}

/// 0x6AC0/0x164C: level·256 + the low byte of y·16 + x (bit 4 of y carries in).
pub fn index(level: u8, x: u8, y: u8) -> usize {
    let low = (((y << 4) as u16) + x as u16 + ((y >> 4) & 1) as u16) as u8;
    level as usize * 256 + low as usize
}

fn push_bcd(out: &mut Vec<Out>, v: u8) {
    out.push(Out::Char(0x30 | (v >> 4)));
    out.push(Out::Char(0x30 | (v & 15)));
}

fn sign(v: u8) -> u8 {
    match v {
        0 => 0,
        1..=0x7F => 1,
        _ => 0xFF,
    }
}

impl Crawl {
    /// E)nter (0x3707/0x3695): level 0, facing east, at (5,5). DS:0x26 was
    /// cleared by the letter dispatch.
    pub fn enter(cells: Vec<u8>, mons: Vec<u8>, map_type: u8) -> Self {
        let mut c = Crawl { cells, mons, x: 5, y: 5, dx: 1, dy: 0, level: 0, light: 0, map_type, view: [0; 3], scratch: [0; 2], opts: CrawlOpts::default() };
        c.view_bytes();
        c
    }

    pub fn cell(&self, level: u8, x: u8, y: u8) -> u8 {
        self.cells.get(index(level, x, y)).copied().unwrap_or(0)
    }

    fn set_cell(&mut self, level: u8, x: u8, y: u8, v: u8) {
        if let Some(c) = self.cells.get_mut(index(level, x, y)) {
            *c = v;
        }
    }

    fn m(&self, array: usize, slot: u8) -> u8 {
        self.mons.get(array + slot as usize).copied().unwrap_or(0)
    }

    fn set_m(&mut self, array: usize, slot: u8, v: u8) {
        if let Some(c) = self.mons.get_mut(array + slot as usize) {
            *c = v;
        }
    }

    /// The loop at 0x29C0 for one of its own keys, then the dungeon phase.
    pub fn key(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, key: Key, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        if *sleep != 0 {
            return self.sleeping(player, rng, sleep, t);
        }
        o.say(msg::CMD);
        let beep = match key {
            Key::Idle => {
                o.say(msg::PASS_IDLE);
                false
            }
            Key::Pass => {
                o.say(msg::PASS);
                false
            }
            Key::Left => {
                o.say(msg::TURN_LEFT);
                if self.dy != 0 {
                    self.dx = self.dy;
                    self.dy = 0;
                } else {
                    self.dy = 0u8.wrapping_sub(self.dx);
                    self.dx = 0;
                }
                false
            }
            Key::Right => {
                o.say(msg::TURN_RIGHT);
                if self.dx != 0 {
                    self.dy = self.dx;
                    self.dx = 0;
                } else {
                    self.dx = 0u8.wrapping_sub(self.dy);
                    self.dy = 0;
                }
                false
            }
            Key::Retreat => {
                o.say(msg::RETREAT);
                if self.view[2] & 0x8F != 0 {
                    o.say(msg::RETREAT_BLOCKED);
                    true
                } else {
                    self.x = self.x.wrapping_sub(self.dx) & 0x3F;
                    self.y = self.y.wrapping_sub(self.dy) & 0x3F;
                    false
                }
            }
            Key::Advance => {
                o.say(msg::ADVANCE);
                let ahead = self.view[1];
                if ahead & 0x0F != 0 || ahead == 0x80 {
                    o.say(msg::BLOCKED);
                    true
                } else {
                    self.x = self.x.wrapping_add(self.dx) & 0x3F;
                    self.y = self.y.wrapping_add(self.dy) & 0x3F;
                    if rng.byte() < self.level {
                        o.drv(drv::CLEAR_VIEW);
                        self.light = 0;
                        o.say(msg::TRAP);
                        if player[p::TOOLS] == 0 {
                            if !self.opts.god {
                                return (End::Death, o);
                            }
                        } else {
                            o.say(msg::ESCAPED);
                            player[p::TOOLS] = sbb_das(player[p::TOOLS], 1, false).0;
                        }
                    }
                    false
                }
            }
        };
        let end = self.finish(player, rng, sleep, beep, &mut o, t);
        (end, o)
    }

    /// 0x29C1: asleep, twenty Z's and no key.
    fn sleeping(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        o.say(msg::CMD_SLEEP);
        for _ in 0..20 {
            o.say(msg::Z);
        }
        *sleep -= 1;
        let end = self.finish(player, rng, sleep, false, &mut o, t);
        (end, o)
    }

    /// 0x0C30/0x0C33: optional beep, CR, then the dungeon phase.
    pub fn finish(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, _beep: bool, o: &mut TurnOut, t: &Tables) -> End {
        o.char(0x0D);
        self.phase(player, rng, sleep, o, t)
    }

    /// Start of a letter command below ground: "Cmd: " is already printed by
    /// the loop. Callers print the command's own text after this.
    pub fn letter_prefix(o: &mut TurnOut) {
        o.say(msg::CMD);
    }

    /// A)ttack below ground (0x3016): the cell ahead.
    pub fn attack(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        o.say(msg::CMD);
        o.say(msg::ATTACK);
        let tx = self.x.wrapping_add(self.dx);
        let ty = self.y.wrapping_add(self.dy);
        self.scratch = [tx, ty];
        let mut target = None;
        if self.cell(self.level, tx, ty) & 7 != 0 {
            let mut slot: u8 = 0x1F;
            loop {
                let mut al = self.m(mon::X, slot);
                if al == tx {
                    al = self.m(mon::Y, slot);
                    if al == ty {
                        al = self.m(mon::LEVEL, slot);
                        if al == self.level {
                            target = Some(slot);
                            break;
                        }
                    }
                }
                slot = slot.wrapping_sub(1);
                if al == 0 {
                    break;
                }
            }
        }
        match target {
            Some(slot) if (rng.byte() >> 1) < player[p::AGI] => {
                o.say(msg::HIT);
                o.drv(drv::INVERT);
                o.drv(drv::INVERT);
                let damage = ((player[p::WEAPON].wrapping_mul(8) as u16 + player[p::STR] as u16) as u8) >> 2;
                let hits = self.m(mon::HITS, slot);
                if damage <= hits && !self.opts.god {
                    self.set_m(mon::HITS, slot, hits - damage);
                } else {
                    self.kill(slot, player, rng, &mut o.out);
                }
            }
            _ => o.say(msg::MISS),
        }
        let end = self.finish(player, rng, sleep, false, &mut o, t);
        (end, o)
    }

    /// 0x30D1: the creature in `slot` dies; gold and experience.
    fn kill(&mut self, slot: u8, player: &mut [u8], rng: &mut CombatRng, out: &mut Vec<Out>) {
        self.set_m(mon::HITS, slot, 0);
        self.set_m(mon::TYPE, slot, 0);
        self.set_m(mon::LEVEL, slot, 0);
        let (mx, my) = (self.m(mon::X, slot), self.m(mon::Y, slot));
        self.scratch = [mx, my];
        let c = self.cell(self.level, mx, my);
        self.set_cell(self.level, mx, my, c & 0xF0);
        out.push(Out::Msg(msg::KILLED));
        let gold = (rng.byte() & 0x17) | 1;
        push_bcd(out, gold);
        add2(player, p::GOLD, gold);
        out.push(Out::Msg(msg::EXP));
        let exp = rng.byte() & 7;
        push_bcd(out, exp);
        add2(player, p::EXP, exp);
    }

    /// 0x350C: the creature directly ahead on this level (slots 31..1).
    fn ahead(&self) -> Option<u8> {
        let tx = self.x.wrapping_add(self.dx);
        let ty = self.y.wrapping_add(self.dy);
        (1..=31u8).rev().find(|&s| self.m(mon::TYPE, s) != 0 && self.m(mon::LEVEL, s) == self.level && self.m(mon::X, s) == tx && self.m(mon::Y, s) == ty)
    }

    /// The below-ground part of C)ast (0x33E2..0x3509) after [`cast_prefix`].
    pub fn cast_spell(&mut self, spell: u8, player: &mut [u8], rng: &mut CombatRng, out: &mut Vec<Out>) -> CastEnd {
        let failed = |out: &mut Vec<Out>| {
            out.push(Out::Msg(msg::FAILED));
            CastEnd::Turn
        };
        let tower = self.map_type == 4;
        match spell {
            // Light.
            1 => {
                self.light = 0x96;
                CastEnd::Turn
            }
            // Ladder down (dungeon) / up (tower), and its mirror: the cell
            // tested is the left-over DS:0x23/0x24 square on the next level.
            2 | 3 if (spell == 2) != tower => {
                if self.level >= 0x0F || self.cell(self.level + 1, self.scratch[0], self.scratch[1]) != 0 {
                    return failed(out);
                }
                self.level += 1;
                self.to_level(out);
                CastEnd::Turn
            }
            2 | 3 => {
                if self.level == 0 {
                    return CastEnd::Surface;
                }
                if self.cell(self.level - 1, self.scratch[0], self.scratch[1]) != 0 {
                    return failed(out);
                }
                self.level -= 1;
                self.to_level(out);
                CastEnd::Turn
            }
            // Passwall: the square ahead, both coordinates masked to 0..15.
            4 => {
                let x = self.x.wrapping_add(self.dx) & 0x0F;
                if x == 0 {
                    return failed(out);
                }
                self.scratch[0] = x;
                let y = self.y.wrapping_add(self.dy) & 0x0F;
                if y == 0 {
                    return failed(out);
                }
                self.scratch[1] = y;
                if self.cell(self.level, x, y) & 0x80 == 0 {
                    return failed(out);
                }
                self.set_cell(self.level, x, y, 0);
                CastEnd::Turn
            }
            // Surface.
            5 => CastEnd::Surface,
            // Prayer: half the time, a kill.
            6 => {
                if rng.byte() & 0x80 != 0 {
                    return failed(out);
                }
                self.cast_kill(player, rng, out)
            }
            // Magic missile.
            7 => {
                let Some(slot) = self.ahead() else { return failed(out) };
                let e = player[p::EXP];
                let (twice, c1) = e.overflowing_add(e);
                let wide = twice as u16 + 0x1E + c1 as u16;
                let damage = wide as u8;
                let borrow_in = wide <= 0xFF;
                let hits = self.m(mon::HITS, slot);
                let need = damage as u16 + borrow_in as u16;
                self.set_m(mon::HITS, slot, (hits as u16).wrapping_sub(need) as u8);
                if (hits as u16) < need {
                    self.kill(slot, player, rng, out);
                }
                CastEnd::Turn
            }
            // Blink: a random odd square on this level, if empty.
            8 => {
                let x = (rng.byte() & 0x0F) | 1;
                self.scratch[0] = x;
                let y = (rng.byte() & 0x0F) | 1;
                self.scratch[1] = y;
                if self.cell(self.level, x, y) != 0 {
                    return failed(out);
                }
                self.x = x;
                self.y = y;
                CastEnd::Turn
            }
            // Kill (9) and every other value.
            _ => self.cast_kill(player, rng, out),
        }
    }

    fn cast_kill(&mut self, player: &mut [u8], rng: &mut CombatRng, out: &mut Vec<Out>) -> CastEnd {
        match self.ahead() {
            Some(slot) => self.kill(slot, player, rng, out),
            None => out.push(Out::Msg(msg::FAILED)),
        }
        CastEnd::Turn
    }

    fn to_level(&self, out: &mut Vec<Out>) {
        out.push(Out::Msg(msg::TO_LEVEL));
        push_bcd(out, adc_daa(self.level, 0, false).0);
    }

    /// C)ast below ground: the handler, then 0x0C33 and the dungeon phase.
    pub fn cast(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        o.say(msg::CMD);
        if let Some(spell) = cast_prefix(player, self.map_type, &mut o.out, &t.names) {
            if self.cast_spell(spell, player, rng, &mut o.out) == CastEnd::Surface {
                return (End::Surface, o);
            }
        }
        let end = self.finish(player, rng, sleep, false, &mut o, t);
        (end, o)
    }

    /// A letter handled by the shared item code (G, I, U, ...) below ground,
    /// then the end-of-command path and the dungeon phase. DS:0x26 is not
    /// cleared: the dungeon loop dispatches past 0x0BF4.
    pub fn item(
        &mut self,
        player: &mut Vec<u8>,
        rng: &mut CombatRng,
        sleep: &mut u8,
        freeze: &mut u8,
        t: &Tables,
        f: impl FnOnce(&mut crate::items::ItemState) -> crate::items::End,
    ) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        o.say(msg::CMD);
        let mut s = crate::items::ItemState {
            player: std::mem::take(player),
            cells: std::mem::take(&mut self.cells),
            mons: std::mem::take(&mut self.mons),
            rng: rng.clone(),
            x: self.x,
            y: self.y,
            tile: self.view[0],
            level: self.level,
            freeze: *freeze,
            light: self.light,
            out: Vec::new(),
        };
        let e = f(&mut s);
        *player = s.player;
        self.cells = s.cells;
        self.mons = s.mons;
        *rng = s.rng;
        *freeze = s.freeze;
        self.light = s.light;
        o.out.extend(s.out);
        let end = self.finish(player, rng, sleep, e == crate::items::End::Beep, &mut o, t);
        (end, o)
    }

    /// K)limb (0x39F1) and D)escend (0x354D). `up` is K.
    pub fn ladder(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, up: bool, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        o.say(msg::CMD);
        o.say(if up { msg::KLIMB } else { msg::DESCEND });
        let bit = if up { 0x10 } else { 0x20 };
        if self.view[0] & bit == 0 {
            o.say(if up { msg::KLIMB_WHAT } else { msg::DESCEND_WHAT });
            let end = self.finish(player, rng, sleep, !up, &mut o, t);
            return (end, o);
        }
        // Map type 4 is a tower, counted from the ground: K adds a level.
        // Map type 5 is a dungeon: K subtracts one, and below 0 is outside.
        let deeper = up == (self.map_type == 4);
        if deeper {
            self.level = self.level.wrapping_add(1);
        } else {
            self.level = self.level.wrapping_sub(1);
            if self.level & 0x80 != 0 {
                return (End::Surface, o);
            }
        }
        o.say(msg::TO_LEVEL);
        let (v, c) = adc_daa(self.level, 0, false);
        let _ = c;
        o.bcd(v);
        let end = self.finish(player, rng, sleep, false, &mut o, t);
        (end, o)
    }

    /// 0x167F: every free slot 31..1 tries to place a creature on its level.
    fn spawn(&mut self, rng: &mut CombatRng) {
        for slot in (1..=31u8).rev() {
            if self.m(mon::TYPE, slot) != 0 {
                continue;
            }
            let x = ((rng.byte() & 7) << 1) | 1;
            self.set_m(mon::X, slot, x);
            self.scratch[0] = x;
            let y = ((rng.byte() & 7) << 1) | 1;
            self.set_m(mon::Y, slot, y);
            self.scratch[1] = y;
            let level = slot >> 1;
            self.set_m(mon::LEVEL, slot, level);
            if self.cell(level, x, y) != 0 {
                continue;
            }
            let a = rng.byte() & 7;
            if a == 7 || a * 2 > level {
                continue;
            }
            let kind = a + 1;
            self.set_m(mon::TYPE, slot, kind);
            let hits = ((kind * 2).wrapping_add(level)).wrapping_mul(8) | 0x10;
            self.set_m(mon::HITS, slot, hits);
            let c = self.cell(level, x, y);
            self.set_cell(level, x, y, c | kind);
        }
    }

    /// 0x163C: the cell a monster would enter, or None (0xFF) off its level.
    fn probe(&self, slot: u8, x: u8, y: u8) -> Option<u8> {
        let level = self.m(mon::LEVEL, slot);
        if level != self.level {
            return None;
        }
        Some(self.cell(level, x, y))
    }

    /// 0x135F..0x14D8: spawn, monsters, torch, view, food.
    fn phase(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, o: &mut TurnOut, t: &Tables) -> End {
        self.spawn(rng);
        for slot in (1..=31u8).rev() {
            let kind = self.m(mon::TYPE, slot);
            if kind == 0 {
                continue;
            }
            let (mx, my) = (self.m(mon::X, slot), self.m(mon::Y, slot));
            let mut sx = sign(self.x.wrapping_sub(mx));
            let mut sy = sign(self.y.wrapping_sub(my));
            if self.m(mon::HITS, slot) < 0x0F {
                sx = 0u8.wrapping_sub(sx);
                sy = 0u8.wrapping_sub(sy);
            }
            let mut dest = None;
            for (nx, ny, d) in [(mx.wrapping_add(sx), my, sx), (mx, my.wrapping_add(sy), sy)] {
                if d == 0 {
                    continue;
                }
                self.scratch = [nx, ny];
                if (nx, ny) == (self.x, self.y) {
                    dest = Some(Err(()));
                    break;
                }
                match self.probe(slot, nx, ny) {
                    None => continue,
                    Some(c) if c == 0 || (c != 0xFF && c & 0x7F != 0) => {
                        dest = Some(Ok((nx, ny)));
                        break;
                    }
                    Some(_) => continue,
                }
            }
            match dest {
                Some(Err(())) => {
                    if self.monster_attack(player, rng, sleep, slot, o) {
                        return End::Death;
                    }
                }
                Some(Ok((nx, ny))) => {
                    let level = self.m(mon::LEVEL, slot);
                    if self.cell(level, nx, ny) & 7 != 0 {
                        continue;
                    }
                    self.set_m(mon::NEW_X, slot, nx);
                    self.set_m(mon::NEW_Y, slot, ny);
                    let c = self.cell(level, mx, my);
                    self.set_cell(level, mx, my, c & 0xF0);
                    self.set_m(mon::X, slot, nx);
                    self.set_m(mon::Y, slot, ny);
                    let c = self.cell(level, nx, ny);
                    self.set_cell(level, nx, ny, c | kind);
                }
                None => {}
            }
        }
        if self.light == 0 {
            o.drv(drv::CLEAR_VIEW);
            o.say(msg::DARK);
        } else {
            self.light -= 1;
            if self.light == 0 {
                o.say(msg::BURNED_OUT);
            }
        }
        self.render(o, t);
        o.drv(drv::SHOW);
        let (f, b) = sbb_das(player[p::FOOD + 2], self.opts.food_cost, false);
        player[p::FOOD + 2] = f;
        let (f, b) = sbb_das(player[p::FOOD + 1], 0, b);
        player[p::FOOD + 1] = f;
        let (f, b) = sbb_das(player[p::FOOD], 0, b);
        player[p::FOOD] = f;
        if b {
            if !self.opts.god {
                return End::Death;
            }
            player[p::FOOD..p::FOOD + 3].fill(0);
        }
        End::Turn
    }

    /// 0x1508. True when the party dies.
    fn monster_attack(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, slot: u8, o: &mut TurnOut) -> bool {
        let same = self.m(mon::LEVEL, slot) == self.level;
        if rng.byte() < 0x40 {
            if !same {
                return false;
            }
            match self.m(mon::TYPE, slot) {
                2 => {
                    if self.light != 0 {
                        o.say(msg::TORCH_BLOWN);
                        self.light = 0;
                    }
                    return false;
                }
                5 => {
                    if !self.opts.thief_steal {
                        return false;
                    }
                    o.say(msg::GREMLIN);
                    let (f, b) = sbb_das(player[p::FOOD], 1, false);
                    player[p::FOOD] = f;
                    if b && self.opts.god {
                        player[p::FOOD..p::FOOD + 3].fill(0);
                        return false;
                    }
                    return b;
                }
                7 => {
                    o.say(msg::MAGIC);
                    *sleep = rng.byte() & 7;
                    return false;
                }
                _ => {}
            }
        }
        if !same {
            return false;
        }
        // CS:1354: 0x60AC before the armour roll, even when it parries.
        o.sounds.push(crate::speaker::Effect::Sweep60ac);
        let r = rng.byte();
        if r & 0x80 != 0 || (r & 7) < player[p::ARMOUR] {
            return false;
        }
        o.drv(drv::SOUND);
        o.sounds.push(crate::speaker::Effect::Protect);
        o.drv(drv::SOUND);
        let damage = (self.level.wrapping_mul(4) & 0x77).wrapping_add(rng.byte() & 0x77);
        if self.opts.god {
            return false;
        }
        sub2(player, p::HITS, damage)
    }

    /// The 0x135F phase alone, used on dungeon entry after "Enter-Dungeon".
    pub fn entry_phase(&mut self, player: &mut [u8], rng: &mut CombatRng, sleep: &mut u8, t: &Tables) -> (End, TurnOut) {
        let mut o = TurnOut::default();
        let end = self.phase(player, rng, sleep, &mut o, t);
        (end, o)
    }

    /// 0x6200: the view bytes, and with a lit torch the picture.
    pub fn render(&mut self, o: &mut TurnOut, t: &Tables) {
        if self.light != 0 {
            let rows = self.gather();
            draw(&rows, o, t);
            o.scene = scene(&rows, t, self.map_type == 4);
        }
        self.view_bytes();
    }

    pub fn view_bytes(&mut self) {
        let l = self.level;
        self.view = [self.cell(l, self.x, self.y), self.cell(l, self.x.wrapping_add(self.dx), self.y.wrapping_add(self.dy)), self.cell(l, self.x.wrapping_sub(self.dx), self.y.wrapping_sub(self.dy))];
        // 0x6220..0x6274 leave DS:0x23/0x24 on the square behind.
        self.scratch = [self.x.wrapping_sub(self.dx), self.y.wrapping_sub(self.dy)];
    }

    /// 0x6278: eight rows of left/centre/right cells and the centre monsters.
    pub fn gather(&self) -> Rows {
        let (dx, dy, l) = (self.dx, self.dy, self.level);
        let mut lp = (self.x.wrapping_add(dy), self.y.wrapping_sub(dx));
        let mut cp = (self.x, self.y);
        let mut rp = (self.x.wrapping_sub(dy), self.y.wrapping_add(dx));
        let mut r = Rows::default();
        for d in 0..8 {
            let (x, y) = (lp.0 & 0x3F, lp.1 & 0x3F);
            lp = (x.wrapping_add(dx), y.wrapping_add(dy));
            r.left[d] = self.cell(l, x, y) & 0xF0;
            let (x, y) = (cp.0 & 0x3F, cp.1 & 0x3F);
            cp = (x.wrapping_add(dx), y.wrapping_add(dy));
            let c = self.cell(l, x, y);
            r.centre[d] = c & 0xF0;
            r.monster[d] = c & 7;
            let (x, y) = (rp.0 & 0x3F, rp.1 & 0x3F);
            rp = (x.wrapping_add(dx), y.wrapping_add(dy));
            r.right[d] = self.cell(l, x, y) & 0xF0;
        }
        r
    }
}

#[derive(Debug, Clone, Default)]
pub struct Rows {
    pub left: [u8; 8],
    pub centre: [u8; 8],
    pub right: [u8; 8],
    pub monster: [u8; 8],
}

/// The perspective tables read from the owned EXE (CS 0x620D..0x6290,
/// file 0x640D..) and the monster picture (MONSTERS + driver offsets).
#[derive(Debug, Clone)]
pub struct Tables {
    raw: Vec<u8>,
    /// Point streams per distance 1..7: (x, y, colour index 0..7).
    pub monster: Vec<Vec<(u8, u8, u8)>>,
    /// Driver colour table for those indices.
    pub monster_colours: [u8; 8],
    /// Strings printed by 0x528C (spell names for C)ast).
    pub names: [u16; 256],
    /// The same strings' bytes (for Z)tats, SPEC §28).
    pub name_strings: Vec<Vec<u8>>,
}

pub const TABLE_CS: u16 = 0x620D;
pub const TABLE_LEN: usize = 0x90;

impl Tables {
    pub fn from_exe(exe: &[u8]) -> Option<Self> {
        let start = TABLE_CS as usize + 0x200;
        let raw = exe.get(start..start + TABLE_LEN)?.to_vec();
        Some(Tables { raw, monster: vec![Vec::new(); 8], monster_colours: [15, 2, 4, 12, 9, 0, 0, 0], names: table_names(exe), name_strings: crate::text::name_strings(exe) })
    }

    /// Driver 0x24 (owned `ega.drv`): distance 1 starts at MONSTERS offset 0,
    /// others at the driver byte table at 0xD6 + distance; each point is
    /// x (0 ends), then colour<<5 | y, drawn as a 4×4 block at (4x, 4y).
    pub fn with_monster(mut self, monsters: &[u8], driver: &[u8]) -> Self {
        for d in 1..8usize {
            let start = if d == 1 { 0 } else { driver.get(0xD6 + d).copied().unwrap_or(0) as usize };
            let mut pts = Vec::new();
            let mut i = start;
            while let Some(&x) = monsters.get(i) {
                if x == 0 {
                    break;
                }
                let b = monsters.get(i + 1).copied().unwrap_or(0);
                pts.push((x, b & 0x1F, b >> 5));
                i += 2;
            }
            self.monster[d] = pts;
        }
        if let Some(c) = driver.get(0xF1..0xF9) {
            self.monster_colours.copy_from_slice(c);
        }
        self
    }

    fn at(&self, cs: u16, d: u8) -> u8 {
        self.raw.get((cs - TABLE_CS) as usize + d as usize).copied().unwrap_or(0)
    }
}

/// The 0x69B3 pen: start (x1,y1) = DS:0x479/0x47A, end = 0x47B/0x47C.
struct Pen<'a> {
    x1: u8,
    y1: u8,
    x2: u8,
    y2: u8,
    o: &'a mut TurnOut,
}

impl Pen<'_> {
    /// 0x69B3: the original stepping line. The start pixel is not plotted;
    /// the pen ends on the last plotted pixel.
    fn line(&mut self) {
        self.o.lines.push([self.x1, self.y1, self.x2, self.y2]);
        if self.x2 == self.x1 && self.y2 == self.y1 {
            return;
        }
        let (adx, sx) = if self.x2 >= self.x1 { (self.x2 - self.x1, 1u8) } else { (self.x1 - self.x2, 0xFF) };
        let (ady, sy) = if self.y2 >= self.y1 { (self.y2 - self.y1, 1u8) } else { (self.y1 - self.y2, 0xFF) };
        let (major, minor, xmajor) = if adx >= ady { (adx, ady, true) } else { (ady, adx, false) };
        let mut count = major;
        let mut err = major >> 1;
        loop {
            err = err.wrapping_add(minor);
            if err >= major {
                err -= major;
                if xmajor {
                    self.y1 = self.y1.wrapping_add(sy);
                } else {
                    self.x1 = self.x1.wrapping_add(sx);
                }
            }
            if xmajor {
                self.x1 = self.x1.wrapping_add(sx);
            } else {
                self.y1 = self.y1.wrapping_add(sy);
            }
            self.o.plots.push((self.x1, self.y1));
            count = count.wrapping_sub(1);
            if count == 0 {
                break;
            }
        }
    }
}

/// 0x6344 and 0x6AED.
fn draw(r: &Rows, o: &mut TurnOut, t: &Tables) {
    o.drv(drv::CLEAR_VIEW);
    let mut pen = Pen { x1: 0, y1: 0, x2: 0, y2: 0, o };
    let mut d: u8 = 0;
    front(&mut pen, t, d);
    'rows: loop {
        let c = r.centre[d as usize];
        if c & 0x80 != 0 {
            front(&mut pen, t, d);
            if c & 0x40 == 0 || c & 0x20 != 0 {
                break 'rows;
            }
            door_front(&mut pen, t, d);
            if d != 0 {
                break 'rows;
            }
            d += 1;
            if d >= 8 {
                break 'rows;
            }
            continue;
        }
        if c & 0x20 != 0 {
            ladder_down(&mut pen, t, d);
        }
        if c & 0x10 != 0 {
            ladder_up(&mut pen, t, d);
        } else if c & 0x40 != 0 {
            chest(&mut pen, t, d);
        }
        let l = r.left[d as usize];
        if l & 0x80 == 0 {
            left_open(&mut pen, t, d);
        } else {
            left_wall(&mut pen, t, d);
            if l & 0x40 != 0 && l & 0x20 == 0 {
                left_door(&mut pen, t, d);
            }
        }
        let rr = r.right[d as usize];
        if rr & 0x80 == 0 {
            right_open(&mut pen, t, d);
        } else {
            right_wall(&mut pen, t, d);
            if rr & 0x40 != 0 && rr & 0x20 == 0 {
                right_door(&mut pen, t, d);
            }
        }
        d += 1;
        if d >= 7 {
            break;
        }
    }
    // 0x6AED: the nearest monster in front, distance 1 up to the last row drawn.
    let limit = d.wrapping_add(1);
    for di in 1..limit {
        let kind = r.monster.get(di as usize).copied().unwrap_or(0);
        if kind != 0 {
            pen.o.driver.push((drv::MONSTER, di as u16, kind));
            break;
        }
    }
}

/// The pieces [`draw`] outlines, in the same order and from the same table
/// bytes (SPEC §25), for the Enhanced renderer (`crate::dscene`).
pub fn scene(r: &Rows, t: &Tables, tower: bool) -> crate::dscene::Scene {
    use crate::dscene::{Part, Piece, Scene};
    let a = |cs: u16, d: u8| i32::from(t.at(cs, d));
    let mut s = Scene { drawn: true, tower, ..Scene::default() };
    for i in 0..8u8 {
        s.x[i as usize] = a(0x620D, i);
        s.r[i as usize] = a(0x6217, i);
        s.yt[i as usize] = a(0x6221, i);
        s.yb[i as usize] = a(0x6229, i);
    }
    let (x, rx, yt, yb) = (|d| a(0x620D, d), |d| a(0x6217, d), |d| a(0x6221, d), |d| a(0x6229, d));
    // Depth of a point on a side wall of cell d from its x.
    let side_plane = |d: u8, px: i32, left: bool| {
        let (n, f) = if left { (x(d), x(d + 1)) } else { (rx(d), rx(d + 1)) };
        let t = if f == n { 0.0 } else { ((px - n) as f32 / (f - n) as f32).clamp(0.0, 1.0) };
        f32::from(d) + t
    };
    let front_wall = |s: &mut Scene, d: u8| {
        let p = f32::from(d);
        s.push(p, Piece::Face { part: Part::Wall, x0: x(d), x1: rx(d), top: (yt(d), yt(d)), bot: (yb(d), yb(d)), plane: (p, p) });
    };
    let mut d: u8 = 0;
    loop {
        let c = r.centre[d as usize];
        if c & 0x80 != 0 {
            let door = c & 0x40 != 0 && c & 0x20 == 0;
            let p = f32::from(d);
            if door && d == 0 {
                // Standing in a doorway: the wall around the opening is the
                // nearest thing in the view.
                let (l, rr, top, bot) = (x(1), rx(1), yt(1), yb(0));
                for (x0, x1, t0, b0) in [(x(0), l - 1, yt(0), yb(0)), (rr + 1, rx(0), yt(0), yb(0)), (l, rr, yt(0), top - 1)] {
                    if x1 >= x0 && b0 >= t0 {
                        s.push(-0.5, Piece::Face { part: Part::Wall, x0, x1, top: (t0, t0), bot: (b0, b0), plane: (0.0, 0.0) });
                    }
                }
                let _ = bot;
                d += 1;
                if d >= 8 {
                    break;
                }
                continue;
            }
            front_wall(&mut s, d);
            if door {
                s.push(p - 0.01, Piece::Face { part: Part::Door, x0: x(d + 1), x1: rx(d + 1), top: (yt(d + 1), yt(d + 1)), bot: (yb(d), yb(d)), plane: (p, p) });
            }
            break;
        }
        let p = f32::from(d);
        let lx = |cs: u16| a(cs, d + 1);
        if c & 0x20 != 0 {
            let (t0, t1) = (a(0x6279, d), a(0x6281, d));
            s.push(p + 0.45, Piece::Quad { part: Part::HoleDown, quad: [(lx(0x6239), t1), (lx(0x6249), t1), (lx(0x6241), t0), (lx(0x6231), t0)], plane: p + 0.5 });
            let floor = (t0 + t1) / 2;
            let ceil = (a(0x6269, d) + a(0x6271, d)) / 2;
            s.push(p + 0.4, Piece::Box { part: Part::Ladder, x0: 127, y0: floor - (floor - ceil) * 2 / 5, x1: 128, y1: floor, plane: p + 0.5 });
        }
        if c & 0x10 != 0 {
            let (t0, t1) = (a(0x6269, d), a(0x6271, d));
            s.push(p + 0.45, Piece::Quad { part: Part::HoleUp, quad: [(lx(0x6231), t0), (lx(0x6241), t0), (lx(0x6249), t1), (lx(0x6239), t1)], plane: p + 0.5 });
            let floor = (a(0x6279, d) + a(0x6281, d)) / 2;
            s.push(p + 0.4, Piece::Box { part: Part::Ladder, x0: 127, y0: (t0 + t1) / 2, x1: 128, y1: floor, plane: p + 0.5 });
        } else if c & 0x40 != 0 {
            // 0x68CB's outline: x 0x620F..0x621A, y 0x6259..0x6289.
            let xs = [a(0x620F, d), a(0x621A, d), a(0x6210, d), a(0x6219, d)];
            let ys = [a(0x6289, d), a(0x6251, d), a(0x6259, d)];
            let (x0, x1) = (*xs.iter().min().unwrap_or(&0), *xs.iter().max().unwrap_or(&0));
            let (y0, y1) = (*ys.iter().min().unwrap_or(&0), *ys.iter().max().unwrap_or(&0));
            s.push(p + 0.35, Piece::Box { part: Part::Chest, x0, y0, x1, y1, plane: p + 0.5 });
        }
        let l = r.left[d as usize];
        if l & 0x80 == 0 {
            let q = p + 1.0;
            s.push(q, Piece::Face { part: Part::Wall, x0: x(d), x1: x(d + 1), top: (yt(d + 1), yt(d + 1)), bot: (yb(d + 1), yb(d + 1)), plane: (q, q) });
        } else {
            s.push(p + 0.5, Piece::Face { part: Part::Wall, x0: x(d), x1: x(d + 1), top: (yt(d), yt(d + 1)), bot: (yb(d), yb(d + 1)), plane: (p, p + 1.0) });
            if l & 0x40 != 0 && l & 0x20 == 0 {
                let (x0, x1) = (a(0x6231, d), a(0x6239, d));
                s.push(
                    p + 0.49,
                    Piece::Face { part: Part::Door, x0, x1, top: (yt(d + 1), a(0x6261, d)), bot: (a(0x6251, d), a(0x6259, d)), plane: (side_plane(d, x0, true), side_plane(d, x1, true)) },
                );
            }
        }
        let rr = r.right[d as usize];
        if rr & 0x80 == 0 {
            let q = p + 1.0;
            s.push(q, Piece::Face { part: Part::Wall, x0: rx(d + 1), x1: rx(d), top: (yt(d + 1), yt(d + 1)), bot: (yb(d + 1), yb(d + 1)), plane: (q, q) });
        } else {
            s.push(p + 0.5, Piece::Face { part: Part::Wall, x0: rx(d + 1), x1: rx(d), top: (yt(d + 1), yt(d)), bot: (yb(d + 1), yb(d)), plane: (p + 1.0, p) });
            if rr & 0x40 != 0 && rr & 0x20 == 0 {
                let (x0, x1) = (a(0x6249, d), a(0x6241, d));
                s.push(
                    p + 0.49,
                    Piece::Face { part: Part::Door, x0, x1, top: (a(0x6261, d), yt(d + 1)), bot: (a(0x6259, d), a(0x6251, d)), plane: (side_plane(d, x0, false), side_plane(d, x1, false)) },
                );
            }
        }
        d += 1;
        if d >= 7 {
            break;
        }
    }
    // 0x6AED: the nearest creature ahead, distance 1 up to the last row drawn.
    // The original's distance-1 picture is empty (MONSTERS stream at 0), so
    // Enhanced starts at distance 2, matching what the wireframe shows.
    for di in 2..d.wrapping_add(1).min(8) {
        let kind = r.monster.get(di as usize).copied().unwrap_or(0);
        if kind != 0 {
            let (top, bot) = (yt(di), yb(di));
            let h = (bot - top) * 17 / 20;
            s.push(f32::from(di) + 0.3, Piece::Box { part: Part::Monster(kind), x0: 128 - h / 2, y0: bot - h, x1: 128 + h / 2, y1: bot, plane: f32::from(di) });
            break;
        }
    }
    s
}

macro_rules! seq {
    ($pen:ident, $t:ident, $d:ident; $($f:ident = $cs:expr),* ) => {{
        $( $pen.$f = $t.at($cs, $d); )*
    }};
}

/// 0x6625: rectangle at depth d.
fn front(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x620D, y1 = 0x6221, y2 = 0x6221, x2 = 0x6217);
    pen.line();
    seq!(pen, t, d; y2 = 0x6229);
    pen.line();
    seq!(pen, t, d; x2 = 0x620D);
    pen.line();
    seq!(pen, t, d; y2 = 0x6221);
    pen.line();
}
/// 0x668D.
fn door_front(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x620E, x2 = 0x620E, y1 = 0x6229, y2 = 0x6222);
    pen.line();
    seq!(pen, t, d; x2 = 0x6218);
    pen.line();
    seq!(pen, t, d; y2 = 0x6229);
    pen.line();
}
/// 0x6491.
fn left_open(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x620D, x2 = 0x620D, y1 = 0x6221, y2 = 0x6229);
    pen.line();
    seq!(pen, t, d; y1 = 0x6222, y2 = 0x6222, x2 = 0x620E);
    pen.line();
    seq!(pen, t, d; y2 = 0x622A);
    pen.line();
    seq!(pen, t, d; x2 = 0x620D);
    pen.line();
}
/// 0x6504.
fn right_open(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6217, x2 = 0x6217, y1 = 0x6221, y2 = 0x6229);
    pen.line();
    seq!(pen, t, d; y1 = 0x6222, y2 = 0x6222, x2 = 0x6218);
    pen.line();
    seq!(pen, t, d; y2 = 0x622A);
    pen.line();
    seq!(pen, t, d; x2 = 0x6217);
    pen.line();
}
/// 0x6577.
fn left_wall(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x620D, x2 = 0x620E, y1 = 0x6221, y2 = 0x6222);
    pen.line();
    seq!(pen, t, d; x2 = 0x620D, y2 = 0x6229, y1 = 0x622A);
    pen.line();
}
/// 0x65CE.
fn right_wall(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6217, x2 = 0x6218, y1 = 0x6221, y2 = 0x6222);
    pen.line();
    seq!(pen, t, d; x2 = 0x6217, y2 = 0x6229, y1 = 0x622A);
    pen.line();
}
/// 0x66E2.
fn left_door(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6231, x2 = 0x6231, y1 = 0x6251, y2 = 0x6222);
    pen.line();
    seq!(pen, t, d; x2 = 0x6239, y2 = 0x6261);
    pen.line();
    seq!(pen, t, d; y2 = 0x6259);
    pen.line();
}
/// 0x673F.
fn right_door(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6241, x2 = 0x6241, y1 = 0x6251, y2 = 0x6222);
    pen.line();
    seq!(pen, t, d; x2 = 0x6249, y2 = 0x6261);
    pen.line();
    seq!(pen, t, d; y2 = 0x6259);
    pen.line();
}
/// 0x6794.
fn ladder_down(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6232, x2 = 0x623A, y1 = 0x6279, y2 = 0x6281);
    pen.line();
    seq!(pen, t, d; x2 = 0x624A);
    pen.line();
    seq!(pen, t, d; x2 = 0x6242, y2 = 0x6279);
    pen.line();
    seq!(pen, t, d; x2 = 0x6232);
    pen.line();
    rails(pen, t, d);
}
/// 0x680C.
fn ladder_up(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x6232, x2 = 0x623A, y1 = 0x6269, y2 = 0x6271);
    pen.line();
    seq!(pen, t, d; x2 = 0x624A);
    pen.line();
    seq!(pen, t, d; x2 = 0x6242, y2 = 0x6269);
    pen.line();
    seq!(pen, t, d; x2 = 0x6232);
    pen.line();
    rails(pen, t, d);
}
/// 0x6884: the two vertical rails at x 0x7F and 0x80.
fn rails(pen: &mut Pen, t: &Tables, d: u8) {
    for x in [0x7F, 0x80] {
        pen.x1 = x;
        pen.x2 = x;
        seq!(pen, t, d; y1 = 0x6269, y2 = 0x6279);
        pen.line();
    }
}
/// 0x68CB.
fn chest(pen: &mut Pen, t: &Tables, d: u8) {
    seq!(pen, t, d; x1 = 0x620F, y1 = 0x6289, y2 = 0x6289, x2 = 0x621A);
    pen.line();
    seq!(pen, t, d; y2 = 0x6251);
    pen.line();
    seq!(pen, t, d; x2 = 0x620F);
    pen.line();
    seq!(pen, t, d; y2 = 0x6289);
    pen.line();
    seq!(pen, t, d; x2 = 0x6210, y2 = 0x6259);
    pen.line();
    seq!(pen, t, d; x2 = 0x6219);
    pen.line();
    seq!(pen, t, d; y2 = 0x6289);
    pen.line();
    seq!(pen, t, d; x2 = 0x621A, y2 = 0x6251);
    pen.line();
    seq!(pen, t, d; x1 = 0x621A, y1 = 0x6289, x2 = 0x6219, y2 = 0x6259);
    pen.line();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> (Crawl, Vec<u8>, CombatRng, Tables) {
        let t = Tables::from_exe(&vec![0; TABLE_CS as usize + 0x200 + TABLE_LEN]).unwrap();
        // Level 0 open floor, no monsters, a full larder.
        let mut player = vec![0u8; 0x100];
        player[p::FOOD] = 0x99;
        (Crawl::enter(vec![0; 4096], vec![0; 256], 5), player, CombatRng { state: [0; 6] }, t)
    }

    fn scene_with(cell_ahead: u8, at: u8, tower: bool) -> crate::dscene::Scene {
        let (_, _, _, t) = quiet();
        let mut c = Crawl::enter(vec![0; 4096], vec![0; 256], if tower { 4 } else { 5 });
        c.cells[index(0, 5 + at, 5)] = cell_ahead;
        c.light = 0x96;
        let mut o = TurnOut::default();
        c.render(&mut o, &t);
        o.scene
    }

    #[test]
    fn scene_names_what_the_wireframe_draws() {
        use crate::dscene::Part;
        let s = scene_with(0x80, 1, false);
        assert!(s.drawn && !s.tower && s.parts().contains(&Part::Wall));
        assert!(scene_with(0x80, 1, true).tower);
        assert!(scene_with(0xC0, 2, false).parts().contains(&Part::Door));
        assert!(scene_with(0x40, 1, false).parts().contains(&Part::Chest));
        let up = scene_with(0x10, 1, false).parts();
        assert!(up.contains(&Part::HoleUp) && up.contains(&Part::Ladder));
        let down = scene_with(0x20, 1, false).parts();
        assert!(down.contains(&Part::HoleDown) && down.contains(&Part::Ladder));
        assert!(scene_with(0x03, 2, false).parts().contains(&Part::Monster(3)));
        assert!(!scene_with(0x03, 1, false).parts().iter().any(|p| matches!(p, Part::Monster(_))), "distance 1 is empty in the original picture");
        // Dark: nothing drawn, no scene.
        let (mut c, ..) = quiet();
        c.light = 0;
        let mut o = TurnOut::default();
        c.render(&mut o, &quiet().3);
        assert!(!o.scene.drawn && o.scene.pieces.is_empty());
    }

    #[test]
    fn enter_faces_east_at_five_five() {
        let (c, ..) = quiet();
        assert_eq!((c.x, c.y, c.dx, c.dy, c.level), (5, 5, 1, 0, 0));
    }

    #[test]
    fn turns_rotate_the_facing() {
        let (mut c, mut player, mut rng, t) = quiet();
        let mut sleep = 0;
        c.key(&mut player, &mut rng, &mut sleep, Key::Left, &t);
        assert_eq!((c.dx, c.dy), (0, 0xFF));
        c.key(&mut player, &mut rng, &mut sleep, Key::Right, &t);
        assert_eq!((c.dx, c.dy), (1, 0));
        c.key(&mut player, &mut rng, &mut sleep, Key::Right, &t);
        assert_eq!((c.dx, c.dy), (0, 1));
    }

    #[test]
    fn cast_light_needs_wand_and_uses_a_spell() {
        let (mut c, mut player, mut rng, _) = quiet();
        let names = [0u16; 256];
        player[p::SPELL] = 1;
        player[p::SPELLS + 1] = 0x10;
        let mut out = Vec::new();
        assert_eq!(cast_prefix(&mut player, 5, &mut out, &names), None);
        assert!(out.contains(&Out::Msg(msg::NEED_WAND)));
        player[p::WAND] = 1;
        let spell = cast_prefix(&mut player, 5, &mut out, &names).unwrap();
        assert_eq!(player[p::SPELLS + 1], 0x09);
        assert_eq!(c.cast_spell(spell, &mut player, &mut rng, &mut out), CastEnd::Turn);
        assert_eq!(c.light, 0x96);
        // Above ground the spell is used up and fails.
        assert_eq!(cast_prefix(&mut player, 0, &mut out, &names), None);
        assert_eq!(player[p::SPELLS + 1], 0x08);
        assert_eq!(out.last(), Some(&Out::Msg(msg::FAILED)));
    }

    #[test]
    fn food_use_and_god_mode_options_below_ground() {
        // Full (default) costs 0.10 a turn, Half 0.05, Off nothing.
        for (cost, after) in [(0x10u8, [0x00, 0x00, 0x90]), (0x05, [0x00, 0x00, 0x95]), (0x00, [0x00, 0x01, 0x00])] {
            let (mut c, mut player, mut rng, t) = quiet();
            player[p::FOOD..p::FOOD + 3].copy_from_slice(&[0x00, 0x01, 0x00]);
            c.opts.food_cost = cost;
            let mut sleep = 0;
            assert_eq!(c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &t).0, End::Turn);
            assert_eq!(player[p::FOOD..p::FOOD + 3], after);
        }
        // Starving: death by default; God mode empties the larder instead.
        let (mut c, mut player, mut rng, t) = quiet();
        player[p::FOOD..p::FOOD + 3].copy_from_slice(&[0, 0, 0x05]);
        let mut sleep = 0;
        let mut god = c.clone();
        let (mut gp, mut grng) = (player.clone(), rng.clone());
        assert_eq!(c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &t).0, End::Death);
        god.opts.god = true;
        assert_eq!(god.key(&mut gp, &mut grng, &mut sleep, Key::Pass, &t).0, End::Turn);
        assert_eq!(gp[p::FOOD..p::FOOD + 3], [0, 0, 0]);
        assert_eq!(grng.state, rng.state, "same random draws");
    }

    /// Occupy every spawn slot so the 0x167F pass draws no random bytes.
    fn occupy_slots(c: &mut Crawl) {
        for slot in 1..=31u8 {
            c.set_m(mon::TYPE, slot, 1);
            c.set_m(mon::LEVEL, slot, 1);
        }
    }

    fn gremlin_on_the_party(c: &mut Crawl) {
        occupy_slots(c);
        c.set_m(mon::TYPE, 31, 5);
        c.set_m(mon::LEVEL, 31, 0);
        c.set_m(mon::X, 31, 6);
        c.set_m(mon::Y, 31, 5);
        c.set_m(mon::HITS, 31, 0x20);
    }

    #[test]
    fn gremlin_eats_a_hundred_food_when_thief_steal_is_on() {
        let (mut c, mut player, mut rng, t) = quiet();
        gremlin_on_the_party(&mut c);
        player[p::FOOD..p::FOOD + 3].copy_from_slice(&[0x99, 0x00, 0x10]);
        let mut sleep = 0;
        let (end, out) = c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &t);
        assert_eq!(end, End::Turn);
        assert!(out.out.contains(&crate::items::Out::Msg(msg::GREMLIN)));
        assert_eq!(&player[p::FOOD..p::FOOD + 3], &[0x98, 0x00, 0x00], "gremlin takes 100; the turn still costs 0.10");
    }

    #[test]
    fn gremlin_takes_no_food_when_thief_steal_is_off() {
        let (mut c, mut player, mut rng, t) = quiet();
        c.opts.thief_steal = false;
        gremlin_on_the_party(&mut c);
        player[p::FOOD..p::FOOD + 3].copy_from_slice(&[0x99, 0x00, 0x10]);
        let mut sleep = 0;
        let (end, out) = c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &t);
        assert_eq!(end, End::Turn);
        assert!(!out.out.contains(&crate::items::Out::Msg(msg::GREMLIN)), "no steal message");
        assert_eq!(&player[p::FOOD..p::FOOD + 3], &[0x99, 0x00, 0x00], "only the turn's 0.10 is eaten");
        // The 1/4 special still replaces the normal blow, so hits are untouched.
        assert_eq!(player[p::HITS], 0);
    }

    #[test]
    fn gremlin_food_death_is_skipped_when_thief_steal_is_off() {
        let (mut c, mut player, mut rng, t) = quiet();
        gremlin_on_the_party(&mut c);
        player[p::FOOD..p::FOOD + 3].copy_from_slice(&[0, 0, 0x10]);
        let mut sleep = 0;
        let mut off = c.clone();
        let (mut op, mut orng) = (player.clone(), rng.clone());
        assert_eq!(c.key(&mut player, &mut rng, &mut sleep, Key::Pass, &t).0, End::Death);
        off.opts.thief_steal = false;
        let (end, out) = off.key(&mut op, &mut orng, &mut sleep, Key::Pass, &t);
        assert_eq!(end, End::Turn);
        assert!(!out.out.contains(&crate::items::Out::Msg(msg::GREMLIN)));
        assert_eq!(op[p::FOOD..p::FOOD + 3], [0, 0, 0], "only the turn's 0.10 is eaten");
        assert_eq!(orng.state, rng.state, "same random draws");
    }

    #[test]
    fn klimb_from_level_zero_leaves_the_dungeon() {
        let (mut c, mut player, mut rng, t) = quiet();
        let i = index(0, 5, 5);
        c.cells[i] = 0x10;
        c.view_bytes();
        let mut sleep = 0;
        let (end, _) = c.ladder(&mut player, &mut rng, &mut sleep, true, &t);
        assert_eq!(end, End::Surface);
    }

    #[test]
    fn monster_picture_emits_driver_plots_and_a_distance_draw() {
        let Some(root) = std::env::var_os("U2_GAME_DIR") else { return };
        let exe = std::fs::read(std::path::Path::new(&root).join("ULTIMAII.EXE")).unwrap();
        let monsters = std::fs::read(std::path::Path::new(&root).join("MONSTERS")).unwrap();
        let driver = std::fs::read(std::path::Path::new(&root).join("ega.drv")).unwrap();
        let t = Tables::from_exe(&exe).unwrap().with_monster(&monsters, &driver);
        assert!(!t.monster[1].is_empty() || !t.monster[2].is_empty(), "MONSTERS should provide a stream at some distance");
        let mut rows = Rows::default();
        for i in 0..8 {
            rows.left[i] = 0x80;
            rows.right[i] = 0x80;
        }
        rows.monster[2] = 1;
        let mut o = TurnOut::default();
        draw(&rows, &mut o, &t);
        assert!(!o.plots.is_empty(), "an open corridor with walls should plot the perspective lines");
        assert!(!o.lines.is_empty());
        assert!(o.driver.iter().any(|&(fn_, dist, kind)| fn_ == drv::MONSTER && dist == 2 && kind == 1), "nearest centre-column creature at distance 2: {:?}", o.driver);
        // Same rows must draw the same picture (regression fixture).
        let mut o2 = TurnOut::default();
        draw(&rows, &mut o2, &t);
        assert_eq!(o.plots, o2.plots);
        assert_eq!(o.lines, o2.lines);
        assert_eq!(o.driver, o2.driver);
        // Without a creature there is no monster draw.
        rows.monster[2] = 0;
        let mut o3 = TurnOut::default();
        draw(&rows, &mut o3, &t);
        assert!(!o3.driver.iter().any(|&(fn_, ..)| fn_ == drv::MONSTER));
        assert_eq!(o.plots, o3.plots, "walls are independent of the monster overlay");
    }
}
