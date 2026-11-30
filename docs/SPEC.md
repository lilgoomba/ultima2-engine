# Ultima II (DOS) — data file & format specification

Status: **draft 0.4 (2026-11-07)**. Compiled from public community
documentation and checked against a legally owned original copy (the DOS
release from the *Ultima 1-3* CD-ROM, with the Exodus Project *Ultima II
Upgrade* files present in the same folder).

**How this spec is produced (spec-from-reference).** The original files are
used *only as a reference* on the developer's machine, outside this
repository. Findings are restated here in plain language: data layouts,
table contents described as facts, and algorithms in prose or pseudocode.
The engine is then written fresh in Rust from this text. This repository
contains no original game files, no disassembly or decompiled code, and no
screenshots of original art. Where the engine needs a table that lives in an
original executable, it reads it at run time from the user's own copy.

Legend used throughout:

* **VERIFIED (original data)**: checked against the original data files on
  the legally owned copy (sizes, encodings decoded and inspected, a few
  example coordinates). The method is named next to each marker.
* **CONFIRMED (docs)**: stated by at least one public source and consistent
  with the documented file sizes. Not yet independently re-derived.
* **CONFLICT**: public sources disagree with what the files show; both
  claims are recorded.
* **UNKNOWN**: not resolved yet.

Verification methods referenced below:

* **[M-size]**: file sizes and pairing (a `MAPXnn` with its `MONXnn`, and
  so on) on the CD-ROM copy.
* **[M-decode]**: decoded tiles and maps were inspected. The 64x64
  `MAPX20` render is recognisably the 1990 Earth continents; `MAPX00` is
  the Time of Legends supercontinent with a castle at its centre;
  decoded `EGATILES` / `CGATILES` show the documented alphabet (tiles
  32–57) and terrain icons.
* **[M-trailer]**: a 128-byte tail, when present, starts with `0x1A`
  (DOS EOF) and typically repeats the preceding 127 bytes of the core.
* **[M-talk]**: subtracting 128 from each non-zero byte yields printable
  ASCII, split on NUL as described by ModdingWiki.
* **[M-dungeon]**: every map whose name ends in 4 or 5 contains only the
  documented dungeon/tower cell codes.

Do not infer numeric encoding from x86 byte order. PLAYER resources are
packed decimal with the most significant digit pair first (§8). Coordinates,
indices and monster hit bytes use their separately documented encodings.

---

## 1. Target release

* Origin Systems' MS-DOS port of *Ultima II: The Revenge of the
  Enchantress* (Apple II original 1982; DOS port mid-1980s). Sold on the
  *Ultima 1-3* CD-ROM and by GOG.com in the *Ultima 1+2+3* bundle.
* The copy used for verification also contains the Exodus Project
  *Ultima II Upgrade* [S5]: `EGATILES` and `CGATILES` (tile graphics
  extracted from `ULTIMAII.EXE` so themes can replace them), `*.EGA`
  pictures, `EGATHEME.*` folders, `u2up*` / `u2-*.pat` patches, and
  `.drv` display drivers. The engine reads the extracted data files; it
  does not apply the patches itself.
* Video modes with shipped graphics: **CGA** (4-colour) and **EGA**
  (16-colour, Upgrade). There is no Tandy tile file in this copy (unlike
  Ultima I). UNKNOWN: whether a pre-Upgrade floppy-only copy lacks
  `EGATILES` and embeds CGA tiles only in `ULTIMAII.EXE`. The engine's F1
  Video option (docs/ENHANCEMENTS.md) can display either shipped set, or
  an optional enhanced pack drawn over EGA (not original behaviour); the
  default is EGA when `EGATILES` is present. Composite CGA (`cgacomp.drv`,
  `CGACOMP.PAL`) is not offered: there is no separate tile set, and the
  composite palette mapping has not been measured against the original.
  Tandy, VGA and Hercules are absent from this copy. CGA tiles and `PIC*`
  files are used when CGA is selected; the CGA driver's colour tables
  (text, helm view, stars) are not yet studied, so those still follow the
  measured `ega.drv` tables (SPEC §28, §24, §21). Engine window scaling,
  aspect correction, smoothing and an optional CRT scanline filter
  (docs/ENHANCEMENTS.md) leave the logical 320×200 framebuffer unchanged;
  the default is unsmoothed nearest-neighbour with the filter off.
  `--screenshot` ignores the config so a rendered frame stays original.
  Other engine options (sound, volumes, space speed, arrow repeat, gamepad,
  key remapping, save slots, the message log, maps, help, the character
  sheet, hints, confirm quit, a toggle that stops thieves and gremlins
  taking items or food, and vehicles facing east or west) are also
  documented there; they are not
  part of the original and, at their defaults, do not change screens,
  timing, random numbers or `PLAYER` bytes. Save slots add only F2 / F5 / F9
  (Q and P stay as specified below). Enhanced tiles (off by default; see
  docs/ENHANCEMENTS.md) never change this specification or a `--screenshot`
  frame. In normal play the host also replaces every 8×8 text screen
  (message band, menus, overlays, intro and title slides, character
  creation, Ztats, shops, ending text) with a readable unscii-8 panel
  at 16×16 on a 640×400 composite (same cells and text, not the original
  glyphs). CGA and EGA graphics stay on their palettes underneath; CGA
  text is folded onto the 4-colour CGA palette. `--screenshot` keeps the
  original 8×8 glyphs so a rendered frame stays original. Music is not offered yet.

The game is started, after the Upgrade, via `ultima2.com`; the main
program is `ULTIMAII.EXE`.

## 2. File inventory

Sizes below are from the verification copy [M-size]. Names are matched
case-insensitively.

| File | Size (bytes) | Contents | Status |
|---|---:|---|---|
| `ULTIMAII.EXE` | 37,344 | Main program. Pre-Upgrade, overworld tiles lived here (ModdingWiki: offset 0x7C43, 64 CGA tiles [S4]). | code; not read by the engine in this milestone |
| `ultima2.com` | 1,989 | Upgrade launcher | code; not read |
| `EGATILES` | 8,320 | 65 × 16×16 EGA tiles (§3) | VERIFIED (original data) [M-size][M-decode] |
| `CGATILES` | 4,160 | 65 × 16×16 CGA tiles (§3) | VERIFIED (original data) [M-size][M-decode] |
| `MAPXnn` / `MAPGnn` | 4,096 or 4,224 | Planet, town, dungeon and tower maps (§4, §5) | VERIFIED (original data) |
| `MONXnn` / `MONGnn` | 256 or 384 | Per-map monster table (§7) | parallel arrays VERIFIED |
| `TLKXnn` / `TLKGnn` | 256 or 384 | Per-map NPC dialogue (§6) | VERIFIED (original data) [M-talk] |
| `MONSTERS` | 2,176 | Global drawing data (§7) | size and bounded point encoding VERIFIED; named-stream mapping incomplete |
| `PLAYER` | 384 | Save template / last save (§8) | size VERIFIED; name field VERIFIED |
| `PLAYER.U2/PLAYER` | 256 | In-progress save (§8) | size VERIFIED; name field VERIFIED |
| `PLAYER.U2/MAP*` | 4,096 | Snapshots of maps the save has visited | VERIFIED (original data) [M-size]: always the 64×64 core, no trailer |
| `PLAYER.U2/MON*` | 256 | Snapshots of the matching monster tables | VERIFIED (original data) [M-size] |
| `PICCAS`, `PICDNG`, `PICMIN`, `PICOUT`, `PICSPA`, `PICTWN` | 16,384 | CGA full-screen pictures (§9) | VERIFIED (original data) |
| `PICDRA` | 16,512 | Same, plus a 128-byte trailer | VERIFIED (original data) [M-trailer] |
| `PICDNG.EGA`, `PICDRA.EGA`, `PICSPA.EGA` | 64,000 | Upgrade EGA pictures, 320×200 (§9) | VERIFIED (original data) |
| `PICCAS.IDX`, `PICMIN.IDX`, `PICOUT.IDX`, `PICTWN.IDX` | 200 | Companion index for some CGA pictures | size VERIFIED; layout UNKNOWN |
| `EGATHEME.* / EGATILES` | 8,320 | Alternate Upgrade tile sets | size VERIFIED; selected by `u2cfg`, not the EXE |
| `U2.CFG` | 11 | Upgrade config (ends with an ASCII theme name, e.g. `ALT`) | partly |
| `u2up*`, `u2-*.pat`, `*.drv` | various | Upgrade patcher, patches, display drivers | not read by the engine |

**X vs G.** `MAPXnn` and `MAPGnn` (and the matching `MON*` / `TLK*` files)
are complementary sets, not two encodings of the same map: the same
two-digit id can exist independently in both (for example `MAPX10` and
`MAPG10` are different places). The Upgrade's README mentions the old
floppy "Player" and "Galactic" disks [S5]; the `X` and `G` prefixes line
up with that split. CONFIRMED (docs) as a naming explanation;
VERIFIED (original data) that the two sets are distinct files.

**Last digit of the id** [S1][S2], VERIFIED (original data) [M-dungeon]:

* `0` — planet / wilderness overworld
* `1`, `2`, `3` — town or castle
* `4` — tower (first-person, stored as dungeon levels)
* `5` — dungeon

**The 128-byte tail.** Many files are `core + 128` bytes. The extra 128
bytes start with `0x1A` and typically copy the last 127 bytes of the
core [M-trailer]. This is a DOS EOF / leftover-buffer pattern, not extra
payload. The engine accepts either size and uses only the core.

No compression is used for any file above. Formats are raw and
headerless unless noted.

---

## 3. Tile graphics (`EGATILES`, `CGATILES`)

Tiles are 16×16 pixels [S1]. The original program stored 64 CGA tiles
inside `ULTIMAII.EXE` [S4]. The Upgrade extracted them to `CGATILES` and
added `EGATILES` so a theme can replace either file [S5].

**Count.** Each extracted file holds **65** tiles, not 64:
`EGATILES` is 65 × 128 = 8,320 bytes; `CGATILES` is 65 × 64 = 4,160
bytes. VERIFIED (original data) [M-size][M-decode]. The public table
names tiles 0–63 [S1]. The extra tile at index 64 is present in both
files; its purpose is UNKNOWN (Upgrade padding or an extra graphic).
The engine decodes all 65.

**CGA (`CGATILES`).** Linear 2-bit packing: four pixels per byte, bits
7–6 are the leftmost pixel, then 5–4, 3–2, 1–0. Values are 0..=3.
VERIFIED (original data) [M-decode]: the decoded sheet shows the
documented terrain icons and a readable A–Z at tiles 32–57.

**EGA (`EGATILES`).** Packed 4-bit: two pixels per byte, **high nibble
first**. Values are 0..=15 in the standard EGA/CGA RGBI palette [S6].
VERIFIED (original data) [M-decode]: the same icons and letters as the
CGA sheet, in colour. This is **not** the row-planar EGA packing used
by Ultima I; using that packing on `EGATILES` produces coloured noise.

**Tile id table** (overworld and towns) [S1], consistent with the
decoded sheets [M-decode]:

| Id | Meaning |
|---:|---|
| 0 | Water |
| 1 | Swamp |
| 2 | Grass |
| 3 | Forest |
| 4 | Mountain |
| 5 | Village (not named in [S1]; VERIFIED by pairing with `MAP*n1` files) |
| 6 | Town |
| 7 | Tower |
| 8 | Castle |
| 9 | Dungeon entrance |
| 10 | Signpost |
| 11 | Sea monster |
| 12 | Orc |
| 13 | Daemon |
| 14 | Devil |
| 15 | Balron |
| 16 | Minax |
| 17 | Horse |
| 18 | Ship |
| 19 | Airplane |
| 20 | Rocket |
| 21 | Shield |
| 22 | Sword |
| 23 | Force field |
| 24 | Guard |
| 25 | Jester |
| 26 | Shopkeep |
| 27 | King (castle ruler; one stands at Lord British's throne) |
| 28 | Road |
| 29 | Empty |
| 30 | Wall |
| 31 | Empty counter / space |
| 32–39 | Letters A–H |
| 40 | Letter I / door |
| 41–47 | Letters J–P |
| 48 | Time door / moongate |
| 49–57 | Letters R–Z |
| 58 | Counter end, right |
| 59 | Counter end, left |
| 60 | Fighter |
| 61 | Cleric |
| 62 | Mage |
| 63 | Thief |

The original viewport is 320×160 pixels, i.e. 20×10 tiles [S1]. CONFIRMED (docs).

The original viewport origin (0x5AB1) is player X minus 9 and Y minus 5
on the 20×10 play window (`sbb al, 9` / `sbb al, 5`). Planet maps
(DS:0x12 = 0xFF, ones digit 0) then wrap with `and 0x3F`; other maps
do not wrap, and a coordinate ≥ 64 (including an underflowed negative
after the same subtract) uses the fill byte at DS:0x12. Village, town
and castle entry all set DS:0x12 to 4, the view-buffer encoding of
grass (tile 2). The origin is not clamped. The party sprite is wrapped
with the same torus arithmetic on planet maps so it stays on screen
column 9, row 5 at the map edge.
A DOSBox-X pixel-diff of MAPX30 at (15, 25) confirmed left = 6, top = 20
(the party sits on screen column 9, row 5, not 10).

Water (tile 0) is drawn with a vertical wrap (`water_scroll`) of the
16-row tile: destination row `y` takes source row `(y + scroll) mod 16`,
so each step rotates the tile up. At the `Cmd: ` prompt the original
animates water while it waits for a key, on both the overworld and in
towns. A time series vs DOSBox-X 2025.02.01 (cycles=8000, U2.CFG byte
2 = 1, official CP11 on MAPX30 at 15,25, no keys) on 21 Nov 2026
(America/Los_Angeles) measured one step of **four rows** every **three
BIOS ticks** (mean 0.166 s / 3.02 ticks over 35 intervals; expected
3 × 54.9254 ms = 164.776 ms, the same 0x4B02 render wait as plane
flight and the ending). The phase visits 0, 4, 8, 12 and wraps. All
on-screen water cells move together (85 on that overworld window, 56
in the entered town). The same clock continues after Pass and after
East; earlier still-frame diffs that looked frozen or “4N after N
commands” were snapshots of this clock, not a command-only stepper.
The previous 91.6% town pixel gap was a one-step (4-row) phase offset
from capturing the two sides at different idle times.

The first paint after load is scroll 0; the first step appears one
wait later. Dungeons (first-person) and space (starfield) have no
overhead water tile and do not use this animation. EGA and CGA share
the same 16-row tile and the same command-loop clock; the engine
applies the same scroll to both. Function 6 (force-field tile, view
0x2E) is a separate one-shot rotate and is not this animation. The
engine steps water on that 0x4B02 period while the overhead or town
map is shown (F1 and Ztats pause it). Turbo (`Wait::Poll`) shortens
the period four times; the default is the original three-tick wait.
`--screenshot` exits after the first frame, so it stays at scroll 0.

---

## 4. Planet and town maps (`MAPXnn` / `MAPGnn` ending in 0–3)

**Layout.** 64 columns by 64 rows, one byte per cell, row-major
(left to right, top to bottom). File size 4,096 bytes, or 4,224 with
the 128-byte tail described in §2. VERIFIED (original data) [M-size][M-decode].

**CONFLICT** with ModdingWiki [S1], which describes planet and town maps
as 64×66 cells (4,224 bytes of tile data). On the verification copy:

* every 4,224-byte map is a 4,096-byte core plus a `0x1A` tail [M-trailer];
* `PLAYER.U2` writes 4,096-byte snapshots, never 4,224;
* rendering the first 4,096 bytes of `MAPX20` as 64×64 produces a
  recognisable 1990 Earth (Americas, Africa, Eurasia, Australia);
* `MAPX00` is a single round continent (Time of Legends) with a castle
  at cell (32, 32).

The extra 128 bytes are therefore not two extra map rows. The engine
treats the map as 64×64.

**Cell values.** Each stored byte is the tile id of §3 **multiplied by
4** [S1]. The graphic index is `byte / 4`. Almost every byte on the
verification copy is a multiple of 4 [M-decode]. (One wilderness map
had a single non-multiple; treat `byte / 4` with integer division.)
Example from the public table: a mountain (id 4) is stored as 16
(`0x10`).

**Example cells** (VERIFIED (original data) [M-decode], a few values
only):

* `MAPX00` (0, 0) = water (stored 0); (32, 20) = grass (stored 8);
  (32, 32) = castle (stored 32).
* `MAPX20` (0, 0) = water; more than half the cells are water.

The game rewrites map files as it runs, storing wandering creatures
directly in the map [S1]. CONFIRMED (docs); consistent with
`PLAYER.U2` snapshots that differ from the master `MAP*` in a handful
of cells on maps the save has visited [M-size].

Which town, castle, dungeon or sign a tile represents is not stored in
the map file [S1]. UNKNOWN in this draft: the lookup lives in the
executable and should later be read from the user's `ULTIMAII.EXE` at
run time.

---

## 5. Dungeon and tower maps (names ending in 4 or 5)

Towers end in `4`, dungeons in `5` [S2]. The file is still 4,096 bytes
(or 4,224 with a tail), but the encoding is sixteen floors of 16×16
cells, 256 bytes each, packed from level 0 (nearest the surface: the
top of a dungeon, the bottom of a tower) to level 15 (farthest from
the surface) [S2]. VERIFIED (original data) [M-dungeon][M-size].

Cell codes [S2], VERIFIED (original data) [M-dungeon] — every cell of
every `*4`/`*5` map on the verification copy is one of:

| Value | Meaning |
|---|---|
| `0x00` | Floor |
| `0x10` | Ladder up |
| `0x20` | Ladder down |
| `0x30` | Ladder up and down |
| `0x40` | Chest (or tri-lithium on the last level, implied by the engine [S2]) |
| `0x80` | Wall |
| `0xC0` | Door |
| `0xE0` | Secret door |

Implied features that are *not* stored in the file (an outer ring of
walls drawn as 17×17, tri-lithium substituted for chests on level 15)
are described by community code comments [S2] and are UNKNOWN pending
an independent restatement of those rules.

---

## 6. Talk files (`TLKXnn` / `TLKGnn`)

NPC dialogue for the matching map [S3]. Core size 256 bytes, optional
128-byte tail (so 256 or 384 on disk). VERIFIED (original data) [M-size].
ModdingWiki states every file is exactly 384 bytes [S3]; the
verification copy also has 256-byte files (core only). CONFLICT on the
exact on-disk size; the logical record is 256 bytes either way.

The file begins with a NUL, then NUL-terminated strings. Non-zero bytes
have bit 7 set: subtract 128 (equivalently XOR `0x80`) to recover
ASCII [S3]. VERIFIED (original data) [M-talk]: after this step the
strings are printable ASCII (letters, spaces, punctuation, and CR).

Each dialogue is at most three rows of 30 columns. A carriage return
(`0x0D`) ends a row; a row that reaches 30 characters wraps as if a CR
had been seen [S3]. CONFIRMED (docs); the wrap and CR rules are
implemented from that description. Public sources say there are four
dialogues per file and that anything after the fourth is leftover
buffer contents, sometimes including fragments of source [S3]. The
engine collects every non-empty decrypted string from the 256-byte
core and does not ship any of the original text.

---

## 7. Monster files (`MONxnn` / `MONgnn`, `MONSTERS`)

Per-map files pair with the map of the same id and group. Core size
256 bytes, optional 128-byte tail (256 or 384 on disk). The global
`MONSTERS` file is a 2,048-byte core plus a 128-byte tail (2,176
bytes). VERIFIED (original data) [M-size][M-trailer].

**Per-map layout** (`MONxnn` / `MONgnn`). Five parallel arrays of 32
slots, VERIFIED (original data) [M-save]: a freshly installed
wilderness file is all zeros; after play, every occupied slot's `(x, y)`
matches a cell the save's copy of the map changed, `cell` equals that
map byte (tile id × 4), and `terrain` equals the original map byte.

| Offset | Length | Field |
|---:|---:|---|
| 0x00 | 32 | X coordinate, one byte per slot |
| 0x20 | 32 | Y coordinate |
| 0x40 | 32 | Hits |
| 0x60 | 32 | Current map cell (tile id × 4) |
| 0x80 | 32 | Original terrain byte (restored when the creature leaves) |
| 0xA0 | 32 | Behavior mode (towns); see §15 |
| 0xC0 | 32 | Wander X delta (signed byte) |
| 0xE0 | 32 | Wander Y delta (signed byte) |

An empty slot has `cell == 0` and `hits == 0` (coordinates may be stale).
Town files use the same layout for NPCs (guards, shopkeepers, and so on).

**`MONSTERS` (global).** The 2,048-byte core is legacy first-person
**drawing data, not monster combat stats**. Its eight 256-byte addressable
pages contain variable-length point streams. A point has an X byte and a
second byte containing Y in its low five bits and colour in its top three;
an X byte of zero terminates a stream. First-page substreams can be selected
by an EXE offset. The original consumers at file 0x6B0F–0x6B79 pass these
points, scaled by four, to a drawing routine. This establishes grouping and
encoding, not the mapping of every stream to a named creature or the Upgrade
renderer. The decoder preserves the whole core, exposes bounded point reads,
and does not use this file as a source of guessed combat statistics.

---

## 8. Player save (`PLAYER`, `PLAYER.U2/`)

**Correction to drafts 0.1–0.3.** The old implementation incorrectly treated
resource numbers as little-endian binary, confused map tens with the readied
weapon, and confused *memory* return coordinates with *file* offsets. Those
were consistency guesses, not adequate verification. Do not use its written
saves as a known-good source. There is no reliable automatic migration: some
binary byte sequences also look like valid decimal digits.

### Reference evidence and mapping

The 37,344-byte owned Upgrade executable loads and writes a 256-byte buffer
starting at DS:0x36 (load routine at file 0x0996; write routine at 0x7BE0).
Thus a memory field at DS:n has PLAYER **file offset n − 0x36**, not n.
Reference disassembly stays outside this repository; only these findings
and offsets are recorded here. The public hex-cheat table [S7] corroborates
resource and inventory offsets, but did not establish byte order.

* Display at file 0x533C–0x5393 prints the high digit pair from DS:0x53,
  then the low pair from DS:0x54 (food), similarly DS:0x56/57 (experience)
  and DS:0x58/59 (gold). The digit renderer at 0x55B5 prints nibbles, not a
  binary-to-decimal conversion. Addition at 0x3121/0x314C uses decimal
  adjust and carries from the second byte to the first. **VERIFIED**:
  hits, food, experience and gold are two packed-BCD bytes, high pair first.
  Synthetic example: bytes `12 34` mean 1234, not 0x3412.
* Map filename construction at file 0x2490 reads DS:0x49 and DS:0x4A,
  adds ASCII zero to each, and substitutes the two map-number digits.
  The Upgrade resume path at 0x7D68 selects X/G from DS:0x135.
* Ready weapon stores the selected index at DS:0x61 (file 0x411C);
  Wear armour stores DS:0x62 (0x46CB); Magic-ready uses DS:0x63
  (0x3DAC). These are indices, not packed-decimal resource amounts.
* The writer at 0x7BE4 copies current DS:0/1 to DS:0x5A/5B before
  saving; the resume code at 0x0A26 restores them to DS:0/1. Town entry
  also uses DS:0x5A/5B as transient return coordinates. Their file offsets
  are **0x24/0x25**. File bytes 0x5A/0x5B are NOT these coordinates.
* Upgrade boarding at 0x7D92 stores DS:0x13 in DS:0x134; X-it at
  0x7D9B clears it. Resume at 0x7D80 uses that saved byte when nonzero.
  The craft codes are twice their tile ids: 0x22 horse, 0x24 ship,
  0x26 plane, 0x28 rocket; zero means on foot.
* Count operations use decimal adjustment (for example weapon/armour
  purchases near 0x2160/0x2040 and item decrement at 0x3E04). Counts
  are one packed-BCD byte. Attribute display uses digit pairs too, but
  original comparisons use the **encoded byte**. Attribute accessors
  intentionally retain that raw representation; counts return decimal.

### File layout (verified on this Upgrade build)

The logical record is 256 bytes. The master may add a 128-byte DOS trailer;
`PLAYER.U2/PLAYER` is a core without that trailer. The 16-byte name is ASCIIZ.
A zero-filled template is an uncreated character, not a playable record.

| File offset | Encoding | Field |
|---:|---|---|
| 0x00 | ASCIIZ[16] | Name |
| 0x10 | ASCII M/F | Sex |
| 0x11 | binary 0..3 | Class (Fighter, Cleric, Wizard, Thief); corrected in §17 |
| 0x12 | binary 0..3 | Race (Human, Elf, Dwarf, Hobbit); corrected in §17 |
| 0x13 | binary digit | Map tens (X: 0 Pangea, 1 B.C., 2 A.D., 3 Aftermath, 4 Legends) |
| 0x14 | binary digit | Map ones (0 wilderness, 1/2/3 village/town/castle, 4/5 tower/dungeon) |
| 0x15..0x1A | BCD display, raw-byte comparisons | STR, AGI, STA, CHA, WIS, INT |
| 0x1B..0x1C | BCD, high pair first | Hits |
| 0x1D..0x1E | BCD, high pair first | Whole food |
| 0x1F | BCD | Hundredths of food |
| 0x20..0x21 | BCD, high pair first | Experience |
| 0x22..0x23 | BCD, high pair first | Gold |
| 0x24..0x25 | binary | Saved outdoor X/Y (0..63) |
| 0x2B | binary index | Ready weapon (0 hands .. 9 quick sword) |
| 0x2C | binary index | Ready armour (0 skin .. 6 power) |
| 0x2D | binary index | Ready spell (0 none .. 9 kill) |
| 0x2E..0x30 | BCD | Torches, keys, tools |
| 0x41..0x49 | BCD[9] | Weapon counts (dagger .. quick sword) |
| 0x61..0x66 | BCD[6] | Armour counts (cloth .. power) |
| 0x81..0x89 | BCD[9] | Spell counts (Light .. Kill) |
| 0xA0..0xAF | BCD[16] | Special-item counts |
| 0xFE | binary code | Upgrade transport (0 or 0x22/24/26/28) |
| 0xFF | binary flag | Upgrade map group (0 X, 1 G) |

Other bytes are preserved, **not assumed unused or safe scratch storage**.
Remaining purposes are UNKNOWN. The spell list comes from the Ztats loop
at file 0x4A0C reading DS:[index+0xB6], with index starting at 1 and
buffer base DS:0x36: first file byte 0xB7 − 0x36 = 0x81.

### Engine resume and save behavior

A named live record is validated for decimal digits, location, transport and
coordinate bounds. Missing or invalid maps produce an error; the engine no
longer silently substitutes MAPX20. `--map` is an explicit testing override,
not automatic recovery. Interior resume is rejected because Q in the
reference permits only outdoor saves. A saved craft is restored, but its
flight/boarding mechanics still have limitations (§13).

Interior return coordinates now live separately in engine state: entering,
walking around and leaving an interior must not change unrelated PLAYER
bytes. Village/town/castle entry is (31,62), as set by each original Enter
handler (file 0x362A, 0x365F, 0x36CF), rather than a guessed door scan.

Q writes 256-byte PLAYER and outdoor map (4096-byte) / monster (256-byte)
cores under PLAYER.U2 next to the located install's EXE. Existing filename
case is preserved. Master files are untouched. Each file is written to a
new temporary sibling, flushed and renamed, with PLAYER replaced last.
This prevents per-file truncation but **is not a multi-file transaction**;
a crash between renames can still leave mixed snapshots. Tests use synthetic
folders and a temporary copy of the owned save; the owned original is never
written by tests.

**When PLAYER is written, and when it is not.** Mid-game writes go only
through Q. In the owned Upgrade EXE the save routine (0x7D4E) has a single
near-call, from the Q path (call at 0x404A), after the outdoors check and
the "One moment please!" text. The other write is accepting a new
character (Y): that path writes `PLAYER.U2/PLAYER` and resets the fourteen
outdoor world snapshots, and is a separate routine. Death does not write
(the death path clears hits, food, gold and experience in memory only; Q
after death is refused). Esc and Alt-X quit without writing. Entering or
leaving a settlement, dungeon or time door loads a map; it does not save.
The packaged AppImage matches this: on a temporary copy of the game dir,
walking leaves `PLAYER.U2/PLAYER` unchanged; Q updates it; SIGTERM, SIGKILL
and Escape-to-quit leave it unchanged. There is no process-exit or
signal-kill flush. A 14 Nov official-run overwrite at 15:39 PST was a Q
(`Quit or save game.` / `One moment please!`) issued by the playthrough
driver after a wipe, not an exit flush.

Setters currently saturate resources at 9999 and counts at 99; this is a
conservative engine policy, **not a verified universal original overflow
rule**. Per-command decimal carry/wrap behavior still needs tracing.
Neither loading this engine's output in DOS nor an end-to-end original-game
save/resume interchange has been tested yet.

---

## 9. Pictures (`PIC*`, `PIC*.EGA`, `PIC*.IDX`)

**CGA screens** (`PICCAS`, `PICDNG`, `PICDRA`, `PICMIN`, `PICOUT`,
`PICSPA`, `PICTWN`). 16,384 bytes, the size of a CGA graphics page
[S4]. Layout: bank 0 at offset 0 holds the even scanlines, bank 1 at
offset 8,192 the odd scanlines; 80 bytes per line; 2 bits per pixel,
leftmost pixel in bits 7–6; each bank is 8,000 bytes plus 192 bytes of
padding. This is the standard interlaced CGA memory map (the same
arrangement described for Ultima I's `CASTLE.4`). VERIFIED (original
data) [M-size]: decoding produces a structured 320×200 image (many
distinct scanlines, not noise). `PICDRA` is 16,512 = 16,384 plus a
`0x1A` tail [M-trailer].

**EGA screens** (`PICDNG.EGA`, `PICDRA.EGA`, `PICSPA.EGA`). 64,000 =
320×200 bytes, one byte per pixel, values 0..=15. VERIFIED (original
data) [M-size][M-decode]: every byte on the verification copy is in
0..=15, and the files have many distinct rows (a real image, not a
repeated fill).

**`PIC*.IDX`.** 200 bytes. The values are not a monotonic offset table.
Layout: **UNKNOWN**. The engine keeps the raw 200 bytes.

Which picture is shown when is described in §10.

---

## 10. Pictures (when they are shown)

See §9 for the pixel formats. Pictures are loaded at run time from the
user's game files and are never packaged with the engine. Driver function
0x2D (thunk 0x4E39, picture index in AL) is the loader; the engine prefers
a `STEM.EGA` file when one exists and otherwise uses the CGA `STEM` file.
The owned Upgrade copy has EGA files for `PICDRA`, `PICDNG` and `PICSPA`
only. How `EGATHEME.*` chooses an alternate picture is still UNKNOWN.
Which picture a town, dungeon, space or ending sequence shows during play
is still UNKNOWN.

**Start-up intro (file offsets 0x0330–0x0441).** After a clear that resets
the text attribute (DS 0x23E) to 0, the program shows two text slides and
then the dragon picture:

1. "Origin" at (column 16, row 10) and "proudly presents" at (11, 12).
2. "Part ][" at (16, 8), "of the #1 best selling" at (9, 10),
   "fantasy role-playing game" at (7, 12), "by Lord British" at (12, 14).
3. `PICDRA` (index 0).

Each text slide waits through 0x888 (96 iterations of 0x4B96 plus a key
poll): with U2.CFG byte 2 = 1 that is 96 BIOS ticks (≈5.273 s). Escape
(AX = 0xFF1B) goes to the title menu; any other key ends the wait early.
After `PICDRA` is drawn, the program calls the same 0x888 wait as the
text slides (96 iterations of 0x4B96, ≈5.273 s with U2.CFG byte 2 = 1;
Escape goes to the title, any other key ends the wait early). Then the
Upgrade's calibrated 0x0911 delay (index 8, five times) is zero (SPEC
§22) and the 5 × 0x2C00 busy loop is negligible. Wall-clock vs DOSBox-X
2025.02.01, cycles=8000, 2026-11-28 (America/Los_Angeles): Origin 5.275 s,
Part ][ 5.282 s, `PICDRA` (the Ultima II / dragon title picture) 5.258 s,
then the title menu. An earlier reading that treated only the 0x0911 and
busy-loop work as the dragon's wait was wrong: that would flash the
picture in a single host frame. The engine uses `BIOS_TICK * 96` for
all three scenes.

**Title menu (0x0442).** A clear, then the banner and the Type/Choice
block already modelled in §23: "Ultima ][" at (15, 1) in attribute 1;
"Revenge" at (16, 3), "of  the" at (16, 5) and "Enchantress" at (14, 7)
in attribute 2; "(C)-1983,1989 by Lord British" at (6, 22) and
"and Origin" at (15, 23) in attribute 2; then "Type -", the D/P/C lines
and "Choice:" in attribute 0. There is no title picture. Any key other
than D, P or C redraws the title.

**D)emonstration (0x05AF).** D sets DS 0x239 to 1 and shows six full-screen
pictures, each with two caption lines in attribute 5 (left from the title's
key echo at 0x4B2B), then waits 0x88F (160 iterations of 0x4B96, ≈8.788 s with byte 2 = 1). Escape
returns to the title; any other key skips the wait. After the wait, 0x558F
clears rows 23 and 24. The slides are:

| Index | File | Row 23 (column 0) | Row 24 column |
|---|---|---|---|
| 1 | `PICOUT` | Battle Strange Creatures | 0 |
| 2 | `PICTWN` | Search for Clues in Careless Words | 2 |
| 3 | `PICCAS` | Plead with Medieval Kings | 4 |
| 4 | `PICDNG` | Traverse Deep Dark Deadly Dungeons | 1 |
| 5 | `PICSPA` | Travel Throughout the Galaxy | 1 |
| 6 | `PICMIN` | And Conquer Time Itself to Battle | 8 |

(The second line of each pair is the companion caption at the column
above.) After `PICMIN` the program jumps back to the first intro slide
without clearing 0x239, so the intro and the six pictures loop until
Escape. Alt-M in the engine still returns to the title menu without
re-running the intro (existing restart behaviour).

**0x4B96 timing.** When interrupt 0x65 AH=1 returns AL=1 (the loader's
clock-sync option, U2.CFG byte 2), 0x4B96 waits for one change of the
DOS-time hundredths (int 21h AH=2C, DL) or a pending key. DOS hundredths
are updated from the 18.2 Hz BIOS timer, so one change is one BIOS tick
(≈54.925 ms), not 10 ms. Otherwise 0x4B96 is a no-op. Wall-clock vs
DOSBox-X 2025.02.01 with byte 2 = 1, at cycles=auto and cycles=8000:
intro text slides 5.250–5.275 s (96 ticks), demonstration pictures
8.746–8.750 s (160 ticks). The engine uses `BIOS_TICK` for these waits.
F4 turbo and the message-delay option scale them as `Wait::Message`.

---

## 11. Tables and strings in `ULTIMAII.EXE`

The Upgrade / CD-ROM executable used for verification is 37,344 bytes
(MZ). The engine never copies its strings or tables into the
repository; `u2-assets::exe::Exe` reads them at run time from the
user's file. Offsets below are **file offsets**. VERIFIED (original
data) by locating the NUL-terminated strings in the owned copy.

| File offset | Contents |
|---:|---|
| 0x4F53 | Weapon names, 10 strings: Hands, Dagger, Mace, Axe, Bow, Sword, Great Sword, Light Sword, Phaser, Quick Sword |
| 0x4F9E | Armour names, 7 strings: Skin, Cloth, Leather, Chain, Plate, Reflect, Power |
| 0x4FCB | Spell names, 10 strings: None, Light, Down Ladder, Up Ladder, PassWall, Surface, Prayer, Magic Missile, Blink, Kill |
| 0x501D | Special-item names, 16 strings: Ring … Tri-lithium (order matches save offset 0xA0) |
| 0x50D1 | Race names: Human, Elf, Dwarf, Hobbit |
| 0x50E8 | Class names: Fighter, Cleric, Wizard, Thief |
| 0x5269 / 0x5272 | `Male` / `Female` |
| 0x3752 | `Anos: 2112 A.D.` (map tens digit 3) |
| 0x3768 | `Anos: Legends!` (tens digit 4) |
| 0x377D | `Anos: 9,000,000 B.C.` (tens digit 0, Pangea) |
| 0x3798 | `Anos: 1423 B.C.` (tens digit 1) |
| 0x37AE | `Anos: 1990 A.D.` (tens digit 2) |
| 0x0C04 | `--Invalid move!` |
| 0x3612 … 0x36EF | `-Village`, `-Town`, `-Tower`, `-Castle`, `-Dungeon` |
| 0x1F20, 0x2052, 0x199B, 0x17E7 | Armour shoppe, weapons shoppe, food-cost prompt, pub welcome |

**Retail rules now verified:** §17 replaces the provisional public-price
formula and sign heuristic with original counter/quadrant dispatch, BCD
pricing, stock, class gates, confirmation, delivery and payment behavior.
Services and behavior-indexed NPC/quest transactions are now verified in §18.

**Overworld entry.** Walking onto a settlement tile does not look up
coordinates in the executable (those pairs are not stored as `x,y`
runs). Each planet map has at most one village (tile 5), town (6),
castle (8), tower (7) and dungeon (9). The destination is the same
group and tens digit with ones digit 1, 2, 3, 4 or 5 respectively.
VERIFIED (original data): `MAPX20` has one of each feature and the
files `MAPX21`…`MAPX25` exist; `MAPX00` has a castle and `MAPX03`
exists. Signposts (tile 10) stay on the planet map; time doors are
not stored in the static map files we checked (they appear at run
time). The time-door table and rules are now verified; see §14.

---

## 12. Food and movement (correction to the first milestone)

Food is six decimal digits: the two whole-food BCD bytes plus the fractional
byte at file 0x1F. Original arithmetic subtracts from DS:0x55 first, then
borrows through DS:0x54 and DS:0x53, applying decimal adjustment at each step.

| Action | Food | Evidence in owned EXE (file offsets) |
|---|---:|---|
| Walking | 0.19 | subtraction at 0x2799–0x27B8 |
| Horse movement | 0.38 | the 0.19 path plus second subtraction at 0x2826–0x2846 |
| Space / idle wait | 0.10 | 0x0B0C–0x0B2B |
| P on overhead map | 0 | P handler at 0x3FBC jumps to next turn without food subtraction |
| Dungeon movement / turning | 0.10 | 0x14DE–0x14FF |

Public [S10] corroborates these costs. Starvation branches on subtraction
borrow: a fraction can remain even when displayed whole food is zero;
exactly paying the balance leaves zero until the next positive cost.
The engine now retains that fraction across save/load, distinguishes P
from Space, and consumes 0.19/0.38 for implemented foot/horse steps.
Dungeon movement and ladder actions use 0.10. Automatic idle waiting is
not implemented. This does **not** verify every action or blocked-step cost:
blocked overhead moves now pay their original ground costs (§19), while chest commands
remain incomplete as itemized below.

Planet coordinates wrap via a 0x3F mask (file 0x2864–0x286F). Town edges
return outdoors rather than wrap. Ground passability is now traced/tested (§19); other directional
command systems remain incomplete (§13).

## 13. Fidelity audit and remaining work (2026-11-07)

This is **not a complete faithful game**, despite the breadth of controls
introduced in the preceding milestone. Passing synthetic tests of a guessed
rule does not verify it against the original. Current stand-ins include:

* Overhead combat has been independently traced and replaced as described
  in §15; dungeon combat in §25. Ship cannons, spellcasting and Minax
  progression are not implemented. The new overhead rules do not validate
  the old top-down dungeon stand-ins or complete the game.
* Conversations and services: §18 replaces the former slot-modulo dialogue,
  generic conversation and missing pub/oracle/king/offer paths. Named NPCs use
  their actual behavior selector, not their slot number. Hotel training and
  specific quest reward transactions are verified, but normal quest/space
  progression is not. Original text pacing/sound and unchecked invalid TLK
  pointer traversal are not reproduced.
* Retail purchases are independently verified in §17. The former sign
  heuristic, price guesses, saturating delivery, fixed king healing and
  instant-buy menu were removed. Stealing is still unsupported.

* Transports: former adjacency selection, missing item checks, craft duplication
  and unrestricted plane flight were removed. Ground B/X/gates/placement and
  movement are now verified (§19). Serialized type is correct; modal L flight,
  rocket fuel/launch and space travel remain unimplemented (§21).
* Dungeons and towers now use the first-person crawl compared with 4,000
  original turns (§25). Natural dungeon progression, the monster picture's
  exact output and below-ground letters other than G/I/K/D/A remain
  provisional.
* Character creation is not integrated. Time-door travel is implemented as
  described in §14; space travel is not. Minax and the winning
  sequence are not integrated or tested. Full start-to-finish playthrough
  has not been performed.
* Saturating resource/count setters are format-safe policy, not faithful
  per-command overflow behavior (§8). Ordinary stat getters are raw BCD
  bytes for original comparisons, not displayed decimal attributes.
* PC-speaker sound, theme selection and original display composition are
  not yet reproduced. No enhancements are being prioritized over gameplay.

Four local untracked drafts (`combat`, `creation`, `space`, `timedoors`) were
found during the Nov 7 audit. They are not exported, compiled, verified or
part of this milestone, and were preserved untouched. In particular a
candidate coordinate range is not proof of a time-door table or routing.

---

## 14. Earth time doors (2026-11-07 reference study)

Evidence: an independent local trace of the owned 37,344-byte Upgrade EXE,
not the untracked draft. No coordinate data, original instructions or
reference disassembly belongs in this repository. Offsets below identify
observations, not redistributed game content. [S10] independently corroborates
four doors, eight-turn changes, map-object suppression and allowed craft.
The reference study additionally executed the original scheduler in an isolated
16-bit CPU emulator for 500 reproducible state cases, all 20 routing/arrival
lookups, and all five transport branches (including decimal entry costs).
Audio/delay loops alone were bypassed for the transport check. These local
reference checks are not committed; repository tests use synthetic data or
opt-in owned-file reads/temporary copies. This is not a full DOS playthrough.

**Runtime table.** File 0x2998 contains 40 bytes: five rows of four binary
`(x,y)` pairs, eight bytes per era. Rows use the map tens digit: 0 Pangea,
1 1423 BC, 2 1990 AD, 3 Aftermath, 4 Legends. Both scheduler (0x291D/0x2962)
and travel (0x28DE) reference this same table. The MZ load image begins
512 bytes into this EXE; confusing code-segment with file offsets is wrong.
Only this known-size layout is supported; bounds/row uniqueness are checked,
with no coordinate-search fallback and no embedded original coordinates.

**Routing and action.** Walking onto the active door triggers travel, not E.
The movement path at 0x27C0–0x27C9 recognizes the door. A saved doubled door
index is divided by two, then increased by one if it is >= the source era
(0x28B7–0x28C6). This selects every other era exactly once. Arrival uses the
**same door index in the destination row**, not a guessed inverse route;
links are not necessarily reciprocal. Horse and plane movement reach this
path via 0x2826; ship and rocket paths do not. Door entry costs 0.19 food
on foot and 0.38 on horse or plane (two successive 0.19 subtractions). The
plane taxi/flight model outside this action remains incomplete (§13).

**Clock and overlay.** The outdoor end-of-command path 0x0E24–0x0E30 calls
0x4C15, which invokes scheduler 0x28F9. Interiors do not advance this clock;
non-Earth travel is gated by the original planet-state byte at DS:0x6D.
The scheduler decrements its binary byte with wraparound and returns unless
it became zero. On expiry it restores the previous location **only if its
map byte is still 0xC0**, resets the counter to 8, advances the doubled index
by 2 modulo 8, and attempts that next location. It opens only if the map byte
is <0x14 (base terrain tiles 0–4); objects/actors suppress it for that entire
eight-turn phase. A deeper combat-era trace establishes that the party is
composited into a view cache, not into MAP. The scheduler does **not** check
party coordinates or a MON record independently: a bare terrain byte can
open even under the party. The preceding milestone's extra party/MON
occupation guards followed [S10], not the original routine, and have now
been removed. This correction was verified by executing the original
scheduler with the party and a separate MON record on the candidate cell. It does not retry another door or
spawn all four permanently. A countdown of zero wraps to 255 on the next
turn; it is not silently initialized to 8. At most one Earth door is open.

The engine exposes an explicit end-of-command clock update, called once
by the SDL binary for completed supported commands (including blocked
moves), not for a direction prompt. P advances the clock without food;
Space advances it with 0.10 food. Unsupported commands and idle timeout
remain unimplemented. Q writes the current snapshot before its subsequent
clock update, matching the Q path at 0x404A. Load failures do not perform a
partial map transition or advance the clock.

**PLAYER fields** (binary, not BCD): file 0x37 = planet-state byte (DS:0x6D),
0x38 = doubled door index (DS:0x6E, 0/2/4/6), 0x39 = countdown (DS:0x6F),
0x3A = underlying map byte (DS:0x70). Existing bytes are retained; the last
three are updated along with the map, coordinates and saved craft. An active
door stays in the saved current map, with its underlying byte and remaining
clock, so it resumes at the same phase rather than respawning early.

**World lifetime.** At travel, source door terrain is restored before the
source map/MON snapshot (0x2889–0x28B4); cached destination map/MON is loaded
(0x28C9). The destination arrival square is not given a new door. Leaving
and revisiting an era retains map and monster mutations. Q writes all visited
outdoor worlds as well as the current world, not just the last era. Files
not visited in this process stay untouched. Existing per-file atomic writes
are not a multi-file transaction (§8). Arrival does not spawn a door under
the party at arrival: later phases inspect the actual map byte normally. No additional
invented grace-period or reciprocal-return gate is added.

## 15. Overhead combat and monster turns (2026-11-07)

Reference: local independent study of the owned Upgrade EXE, with findings
restated here and no original code/data copied into the repository. [S10]
corroborates broad formulas, but its threshold/bonus descriptions are not
always exact. Runtime numerical creature parameters come from the owned EXE;
`MONSTERS` is drawing data (§7), not an HP/reward table.

**A + cardinal direction, no bump attack.** Original target lookup at
0x25E6 searches occupied MON slots 31 down to 1, matching the adjacent
coordinate without a 64-cell wrap. Slot 0 cannot be targeted by this path;
a map icon without a matching record is not a free kill. A misses if no
record exists or `(random_byte >> 1) >= raw_agility` (0x2DD7). Raw attributes
are BCD-encoded bytes used as binary values. Hit damage at 0x2DFB is
`(raw_strength + 8 * ready_weapon) / 4` for valid weapon indices 0–9.
The equipped weapon is PLAYER 0x2B; no guessed weapon-damage table is needed.
A hit always triggers town hostility (0x133A): modes for slots 0–7 and the
struck slot become 1. Misses do not. A strict subtraction borrow kills:
**damage > current HP**, not >= (0x2E19–0x2E26). Exact damage leaves an active
zero-HP creature until a subsequent turn changes it. Corpses restore the
MON underlying terrain and clear the five position/HP/cell/terrain arrays;
behavior/direction bytes remain as in the original. No terrain guessing.
Minax's teleport/winning path is explicitly excluded, not awarded a fake kill.

**Rewards and inventory.** The common overhead kill path at 0x2FB4 gives
BCD gold `(random & 0x17) | 1` (decimal 1/3/5/7/11/13/15/17), then binary
experience `(random & 3) + 1`. Each is added in decimal with modulo-10,000
wrap, not based on damage. Counts wrap modulo 100 on these drop paths:
guards give two keys; thieves have a 1/4 chance of a tool and independently
select item 1–15 with a random low nibble (zero gives nothing); fighters
have a 1/4 chance of inventory item 5 plus 1–4 torches; wizards give item 1
or 2. These decisions and their random-call order are established at
0x2ED4–0x2F8C; no original item-name/table data is embedded.

**Normal monster turn and armor.** Every completed overhead command runs
the monster phase before the time-door clock, not just attacks. Outdoor
slots are processed 31 down to 1; towns process 31 down to 0. Empty cells
are inactive even if stale HP remains. Mode 0 and modes >=128 are stationary;
1 pursues/attacks, 2 follows without normal attacks, and 3–127 wanders.
On outdoor maps mode is ignored. Horse movement alternates a skipped turn
for most outdoor monsters, except sea monsters, frigates and balrons
(0x0C7C); non-movement commands reset that phase. A completed move toggles
it; a blocked step does not. This is transient, not a guessed PLAYER field.

The direction helper at 0x5111 takes the signed sign of an eight-bit
`(party_coord - monster_coord) * 4`; preserve its wrap quirks rather than
substituting a shortest-path planner. HP <15 reverses that direction (not
<=15). If the proposed position is the party, a normal attack is attempted;
otherwise HP <16 regenerates one point even on a blocked movement attempt.
Movement tries diagonal, then Y alone, then X alone. Coordinates wrap at 64.
Sea monsters/frigates require water. Other creatures avoid water, swamp and
mountains; base terrain below 0x14 and brick 0x70 are allowed, and cell 0x5C
is additionally allowed for creature cells below 0x78. The transient movement-freeze
counter at DS:0x26A blocks this movement path (not ordinary melee). Town movement additionally rejects zero
coordinates. Wandering uses the stored signed deltas, replacing them with
random signs with probability 1/4, stays within 4..59 on grass/brick and
rejects a candidate sharing either coordinate with the party (0x1286).

A normal blow connects only when the random byte's high bit is clear and
its low three bits are >= ready_armor (PLAYER 0x2C). Stamina does not enter
this code. Connected blows contribute `(current_monster_HP >> 2) + 1` to
an eight-bit **shared** accumulator; if the party is on forest, the whole
accumulator is doubled after that contribution (0x0D7D–0x0D9D). After all
monsters, one random byte is ANDed with the accumulator and 0x77, then one
is added; interpret that result as BCD damage. Town-map damage additionally
subtracts `map_ones * 100` (village 100, town 200, castle 300), not a universal
200 as [S10] suggests. A subtraction borrow causes death; exact balance zero
is not a borrow. The original combat death path clears hits, food, gold and
experience (0x0E62). The UI still lacks the original death/menu presentation.

**Special attacks.** Before ordinary movement/attack, creatures within two
cells on both axes get a 1/8 special-attack roll (0x0CB0). Daemons paralyze
legs, devils paralyze arms, balrons induce sleep, each for `random & 15`
turns. Inventory indices 3/4/14 respectively prevent the effect on a further
roll >=64. Wizards add 64 to the shared damage accumulator regardless of
armor. A thief reaching the normal-attack branch can steal one random item
with probability 1/4, even if armor later avoids its normal blow. Status
counters decrement at the end of the overhead phase; legs block moves,
arms block A, sleep prevents commands and passes monster turns instead.
Minax's attack/teleport/endgame, spells and ship cannons remain excluded.

**Runtime spawn parameters.** The outdoor spawn path 0x0E9C–0x106D tries
one highest free slot 31..1 after existing monsters act. X roll must be <63;
Y roll must have its high bit clear and is masked to 0..63. The saved binary
counter DS:0x60 = PLAYER 0x2A increments, chooses a creature by its lowest
set bit (all-zero is the final case), and rolls back if required terrain is
absent. Tentative X/Y/underlying-terrain writes to an empty slot persist even
when a later spawn check fails. The nine required-terrain/cell/initial-HP parameters are immediates
in the owned EXE, read at runtime from verified file offsets, not copied
into the engine as a creature table. Newly spawned creatures do not act
until the next turn. Dungeon spawn tables differ and are not integrated.

**Randomness.** The original byte generator at 0x5417 has six transient
bytes. Its recurrence adds state[1] + state[4] + 1, then state[5] with the
first addition's carry, and shifts the result into the front twice. Initial
state is derived from a clock byte, with the first two bytes incremented
(0x4B0C). The engine implements this recurrence with deterministic test
seeding and a host-clock seed in play. DOS input/timer timing and display
routines are not reproduced cycle-for-cycle; identical random outcomes
across reloads or emulator sessions are not promised. The state is not put
into unknown PLAYER bytes because the original does not save it there.

**Execution cross-check.** An external Unicorn harness executes the owned
original target/attack and overhead-monster routines on synthetic starting
states, bypassing only audio/video/text output. Fresh Rust results match
1,009 executions: 500 directed attacks, 500 monster turns, and all nine
spawn-counter/table branches. Comparisons cover all 256 PLAYER bytes,
4,096 MAP bytes, 256 MON bytes, six RNG bytes, four status bytes, and the
death flag. No reference executable, disassembly, extracted parameters or
comparison fixtures are committed. The optional `combat_reference` test
reads the outside-repo comparison path from `U2_COMBAT_REFERENCE` alongside
`U2_GAME_DIR`; ordinary synthetic tests need neither.

**Boundaries.** This verifies the overhead rules above, not complete combat
or a complete game. Minax's special path, dungeon combat, ship cannons,
spellcasting remain missing. Equipment selection is now verified and integrated
as described in §16. The original death menu,
messages, sound and sleep presentation timing are not reproduced. DOS clock
and input timing do not promise the same random sequence as a running DOS
session; original transient random/status state is not serialized. Existing
Ground transport and TLK bindings are now verified (§§18–19); top-down
dungeon stand-ins in §13 remain unverified.

## 16. Ready, Wear and Magic-ready commands (2026-11-07)

Independently studied the owned Upgrade command dispatch (0x0BF4–0x0C33),
numeric selector (0x2228–0x2251), Ready weapon (0x4050–0x4122), Wear armour
(0x45F3–0x46D1), and Magic-ready (0x3D92–0x3DCB). These are three direct
commands: **R** weapon, **W** armour, **M** spell, not a Ready submenu.
W is not a west-movement alias; arrows/keypad supply west in this engine.
Names continue to come from the user's EXE string lists, not copied tables.

The selector accepts a single digit 0–9. Other keys, including Escape,
letters, backspace and direction keys, are ignored while the prompt remains
open. There is **no cancel key** in this original selector. Zero is a real
selection (hands/skin/no spell), not cancellation. Armour digits 7–9 are
normalized to zero. Input after the first accepted digit belongs to the
next command. Waiting at the prompt, or typing ignored keys, does not enter
the monster/door phase or spend food. The DOS host timing/input polling is
not reproduced cycle-for-cycle.

Weapon indices 1–9 require a nonzero corresponding weapon count; zero is
exempt from ownership. Then **8 × index must be strictly less than the raw
packed-decimal agility byte** (not the decoded decimal attribute). Equality
fails. Skin/armour uses the same strict comparison against raw strength,
with owned armour counts for indices 1–6. Even zero needs a positive raw
attribute. On any rejection, the old selection is unchanged. Counts, gold,
food, XP and other inventory are neither spent nor moved by equipping.

Magic-ready simply writes the digit to PLAYER's ready-spell byte: there is
**no ownership, class, intelligence or wisdom check**. This is preparation,
not spellcasting, and consumes no spell. Casting checks/effects remain
outside this milestone.

A completed digit selection, successful or not, takes one command turn.
There is no direct food charge. The weapon-not-owned path goes through an
extra display/delay call before joining the same monster phase; this does
not make the command free. Equipment is changed before retaliation. The
normal overhead monster phase, Earth door clock and status decrement apply
once, and horse movement phase is reset. Dungeon commands reach the original
dungeon phase, but that engine subsystem remains a documented stand-in;
this milestone does not claim original dungeon simulation or timing.

Stored choices remain PLAYER 0x2B/0x2C/0x2D and use existing save/resume.
The already verified combat code reads weapon and armour choices directly.

**Reference validation.** Executed 4,101 original routine cases outside the
repository, covering all 100 valid packed-decimal agility/strength values,
all ten digits, owned/unowned equipment, all four character classes for
spell-ready, ignored keys/Escape, zero selection and first-digit completion.
The fresh implementation matches all PLAYER bytes, completion and consumed
input count. Audio/text display calls are bypassed; arithmetic, branching,
selection loop and stores execute in the original. An optional test reads
`U2_EQUIPMENT_REFERENCE`; no fixtures or original bytes are committed.
Synthetic tests additionally check non-digit bytes, raw thresholds, phase
ordering, unchanged food, and armour already applied during retaliation.
Both synthetic and owned-file era/save round trips now select equipment
through the new commands and verify it survives era travel and reload.
The UI uses the existing window caption rather than the original text panel;
original delays and keyboard scan-code timing are not reproduced.

## 17. Verified retail shops and PLAYER class correction (2026-11-08)

Studied owned Upgrade T dispatch 0x4250–0x42C8, quadrant router
0x1790–0x17E1, retail routines 0x1999–0x1CDE and 0x1F1D–0x2221,
pricing 0x22AB–0x2321, and payment 0x2252–0x22AA outside the repository.
Fresh implementation uses no extracted game-data fixtures or copied code.

T requires a cardinal direction. First look for an active MON slot 31 down
to 1 at the adjacent coordinate; NPC interaction takes precedence and slot
zero is ignored. With no such target, an interior shop requires the adjacent
MAP byte to have bit 7 set or equal 0x7C, and the next cell in that direction
to equal merchant 0x68. A directly adjacent merchant is not a shop. Outdoors
there is no shop response. Signs, nearby words and merchant identity do not
select stock: the **party's** X/Y halves and map ones digit do. In a town
(ones digit 2), NW/NE/SW/SE mean weapons/armour/pub/horse. In the other
verified overhead interiors they mean oracle/food/wizard spells/cleric
spells. NPC/TLK, king, pub, hotel and oracle transactions are covered in §18,
not this retail API. Uncovered paths must not invent payments/rewards.

Weapon stock is 1–8, one each (9 is not sold); armour 1–6, one each.
Clerics buy spell indices 1–6; wizards choose 1–6 which map to 1–3,7–9.
Each spell purchase gives five. These spell merchants check class before
opening the numeric menu. Food is a direct Y/N offer for 100 food, and the
transport shop directly sells a horse and changes current craft. Other
shops first take a digit, then quote and ask Y/N. Non-digits (including
Escape) are ignored at numeric menus; zero/out-of-stock digits finish with
no purchase. Only Y confirms; any other confirmation key declines. The
whole interaction is one command, including declined/unaffordable/invalid
choices. Prompts/quotes and ignored numeric input do not advance turns;
completion runs the normal overhead phase once, with no direct food cost.

Pricing is arithmetic, not an embedded stock-price table. It BCD-adds
charisma and intelligence, saturates their decimal sum at 99, and takes
bit-length of the **packed BCD byte**, with zero counting as one bit.
Starting from two equal seed values, it advances a two-term recurrence
(rank + runtime offset - bit-length) times; the current term is the price.
Weapon/spell rank is the selected original index, armour rank twice its
index. Food/horse ranks, recurrence seed and rank offset are read from
verified EXE instruction operands at runtime. Decimal arithmetic wraps at
10,000. This replaces the old two-threshold discount guess and wrong
armour/horse price formulas. Payment succeeds even at exact equality;
unaffordable offers restore gold and deliver nothing, then finish rather
than keeping the menu open. No arbitrary quantity input or stock limit is
present: inventory wraps modulo 100, food modulo 10,000, preserving its
hundredths. Buying does not auto-ready gear or consume other inventory.

The spell guards exposed an earlier PLAYER layout error. Independent
creation tracing at 0x59BC/0x5A79/0x5A91/0x5B53 establishes class at file
0x11 and race at 0x12, both **zero-based** (fighter/cleric/wizard/thief and
human/elf/dwarf/hobbit). The previous reversed one-based interpretation was
wrong; existing save bytes must not be migrated or rewritten to compensate.
Sex remains ASCII M/F (0x594E–0x598F). Actor selection at 0x0A0D agrees
with the corrected class. This correction is required for spell-shop gates.

Retail visits must also be escapable: original 0x2623–0x2677 checks an
out-of-range coordinate for every nonzero interior digit, restores the
outdoor return position/map, and joins the next phase **before** the food
subtraction. The engine's generic Town map kind already covers all three
interior digits; this path is now explicitly regression-tested for each.
Twelve original executions cover all four edges, bypassing file
I/O only; return position/map digit and unchanged food match. This does not
validate the remaining settlement entry/interaction stand-ins.

Retail evidence: 5,888 original purchase executions match all PLAYER bytes,
quoted packed-decimal prices, key consumption, completion and current craft.
Another 2,304 original T/counter/quadrant executions match dispatch, including
NPC precedence, slot zero, counter threshold and quadrant boundaries. These
fixtures/harnesses remain outside the repository; optional tests read
`U2_SHOP_REFERENCE` and `U2_SHOP_DISPATCH` with `U2_GAME_DIR`.
Original display calls are bypassed while preserving their pricing register
preconditions; pricing, payment, branch and delivery instructions run in the
owned executable. DOS direction timeout/input timing and text panels are not
reproduced. Dungeon/space commerce is not supported by this milestone.

## 18. Service and quest transactions (owned Upgrade study, 2026-11-08)

VERIFIED by independent tracing/execution of the owned executable. Reference
artifacts stay outside this repository. Fresh Rust is implemented from these
plain-language findings, not copied code. Scope: overhead T/O transactions;
space travel and Minax progression are still not established end-to-end.

* T uses the existing directional target priority. An NPC's **behavior** byte
  (sixth MON array) >=128 takes priority over its sprite: subtract128, use the
  result as the one-based TLK string selector. Invalid selectors fail closed
  rather than reproducing unchecked original memory traversal; no modulo or
  first-line fallback. Ordinary guards, jesters, merchants and the four
  classes use runtime EXE responses. King sprite raw0x6C charges tribute without
  a confirmation prompt; it is not a generic healer menu.
* King tribute deducts the runtime BCD operand (file0x4482). Only the high
  two digits of HP are changed: below50 add3, below75 add2, below99 add1,
  otherwise add0. Thus HP gains are300/200/100/0, retaining low digits; payment
  still occurs at the cap. Thresholds/gains are mechanics, not a copied table.
* Pub menu accepts one digit.1 immediately buys a drink at the runtime operand
  file0x181E, consumes one random byte, and always selects hint1 (an apparent
  original overwritten-random-result quirk).2 asks for a one-digit tip, pays
  that many gold, then adds the sign of one random byte (0/positive/negative),
  wrapping the byte; any resulting index>=10 selects0. Other menu digits end.
  Hint strings are a runtime EXE NUL list beginning at file0x18BC.
* Oracle accepts a digit, pays digit*100, and selects that index in the runtime
  EXE NUL list at file0x1D6A. Zero is a real free clue, not cancellation.
* O asks direction, chooses an active NPC slot31..1, then asks one digit and
  pays digit*100. Outdoors is not categorically excluded by O. No NPC means no
  payment. A normal NPC only thanks the player. Special rewards require the active map's tens digit to be3 and ones digit to be2
  (MAPX32, the Aftermath town) and an NPC behavior with its high bit set. The same
  high-bit clerks also stand in MAPX22 (Towne Linda, 1990 A.D.); an offer there only
  thanks the player and keeps the gold. That is original behavior, confirmed by
  replaying the official Hotel California keystrokes (O, direction, offer9, then
  attribute1 or2, selectable mode on) in both the original and the engine. 0x81 requires>=500 and
  sets weapon9 count to1;0x82 requires>=500 and the quest flag, then sets ring
  count1 (the payment is retained even if the quest is not yet earned).0x83
  consumes a random byte and increments weapon1..8 modulo100, including for
  a zero-gold offer. Other high-bit behaviors invoke hotel attribute training.
* Hotel training is an **O offer to an NPC**, not a counter, night stay, HP
  heal or price menu. Original random mode draws a byte &7:6/7 waste the offer;
  a selected capped attribute searches backward cyclically for one below99,
  or wastes it if all six are capped. The owned Upgrade's selectable-attribute
  option instead asks1..6;0/7..9 waste the paid offer. Add four times the offer
  digit in decimal BCD, saturating99. Upgrade loader INT65/AH7 supplies CFG
  byte5; bit0 chooses selectable mode. Read U2.CFG at runtime; absent means
  explicitly base/random mode, not inferred from the NPC or player class.
* Speaking to behavior0x81 in a castle (ones3) with planet-state9 sets the
  quest flag PLAYER0x36 to1; it is persistent. This milestone verifies that
  transaction, not the unimplemented journey needed to reach it normally.
* Numeric prompts ignore non-digits including Escape. Payment is immediate,
  equality succeeds, unaffordable ends without changing gold. Hotel selection
  occurs **after** payment. Completed T/O commands run one normal overhead
  phase without food; intermediate prompts and ignored keys run none. The active
  interior map, NOT the saved outdoor PLAYER map, determines these routes. Original
  DOS timeout, text pacing and sound are not emulated.

Evidence offsets (file offsets, not copied code): pub0x17E4–18BB;
oracle0x1CE0–1D69; NPC T0x42C0–44EE; O0x3E2E–3FC0;
hotel Upgrade0x8153–81AF; saturated addition/search0x4BEB–4C22;
loader config dispatch COM addresses0x5F9–680 and EXE0x7F3D–43.
PLAYER0x36 is DS0x6C minus buffer base0x36; NPC behavior is DS0x1D7+slot.


## Sources

* **[S1]** ModdingWiki, "Ultima II Map Format" (TheAlmightyGuru),
  <https://moddingwiki.shikadi.net/wiki/Ultima_II_Map_Format>
* **[S2]** ModdingWiki, "Ultima II Dungeon Format",
  <https://moddingwiki.shikadi.net/wiki/Ultima_II_Dungeon_Format>
* **[S3]** ModdingWiki, "Ultima II Talk Format",
  <https://moddingwiki.shikadi.net/wiki/Ultima_II_Talk_Format>
* **[S4]** ModdingWiki, "Ultima II: Revenge of the Enchantress",
  <https://moddingwiki.shikadi.net/wiki/Ultima_II:_Revenge_of_the_Enchantress>
* **[S5]** The Exodus Project, "Custom Tilesets & Themes" (2018) and the
  Upgrade `README.txt` shipped with the patch
  (<https://exodus.voyd.net/2018/06/02/custom-tilesets-themes/>)
* **[S6]** IBM EGA/CGA 16-colour RGBI default palette (public hardware
  documentation)
* **[S7]** RPGClassics, "Ultima 2: Revenge of the Enchantress - Cheats"
  (hex-cheat table of `PLAYER` offsets),
  <https://shrines.rpgclassics.com/pc/ultima2/cheats.shtml>
* **[S8]** *Ultima II* player manual (food dwindles each turn)
* **[S9]** Community price scale (Fibonacci rungs 20, 32, 52, … and the
  Charisma+Intelligence discount steps), consistent with the printed
  maxima for weapons, armour, spells and food
* **[S10]** Gamer Corner Guides, "Game Systems – Ultima II" (decimal
  attributes and fractional food consumption),
  <https://guides.gamercorner.net/ultimaii/game-systems/>

### §18 verification and release tracking

Local original-execution comparisons cover11,056 service cases (full PLAYER,
all six random-state bytes, input consumption, completion and reply selector),
including every random byte for pub tips, all high-HP tribute tiers, and both
hotel modes/attribute-cap paths. A further209 original executions cover the
selectable Hotel California path (including offer9 then attribute1 or2, and every
offer/attribute digit pair) on both MAPX22 and MAPX32, plus the official run's
pre-offer PLAYER loadout.576 further original executions cover actual
owned NPC records/text plus explicit quest-flag gates. Their text comparison
ignores whitespace/pacing; PLAYER comparison is exact. UI/delays are bypassed
without bypassing payment/reward/attribute logic. T's saved-target precondition
and pricing's SI precondition are restored in the reference harness. All
reference fixtures, tooling and disassembly remain outside the repository.
`service_reference.rs` consumes those optional external fixtures; synthetic
edge cases run without game data. The committed `tools/playtest_services.py`
reproduces staged SDL key dispatch, services, save/resume, exact food/payment,
owned-file preservation and configured hotel selection using temporary copies.
It is **not** an uncheated playthrough. See `RELEASE_READINESS.md` for release gates.

## 19. Ground transports and movement (owned Upgrade study, 2026-11-08)

Reference study remains outside this repo. These are independently restated
rules of the owned Upgrade executable, not copied code or data tables.

* B boards only the craft **under the party**, not an adjacent one, only when
  the active map ones digit<4 and not already riding. Horse needs no item;
  ship requires item12, plane item9, rocket item7 (names read from the EXE).
  Gates check nonzero, never consume the item. Successful boarding replaces
  the current map cell with grass8 for horse/plane/rocket, water0 for ship;
  no party movement or MON-record deletion. Upgrade hook0x7D92 immediately
  records the craft in PLAYER0xFE. Base game lacks that persistence hook.
* X does not move to adjacent land. It deposits the current craft **on the
  current cell**, then returns on foot. Every craft can exit on grass raw8;
  a ship can additionally exit on water. Road112 and settlements are not grass.
  No other terrain permits X. The same coordinate is retained and Upgrade
  hook0x7D9B clears PLAYER0xFE. No guessed replacement terrain/adjacent search.
* Completed B/X, failures included, run one normal overhead phase with no
  food. The existing Earth door phase/AI follows; no direction prompt.
* Ground movement is NOT launched flight. Foot attempts cost0.19 food, horse
  attempts0.38, **grounded plane attempts0.38**, ship/rocket0. These costs also
  occur on blocked ground attempts. Foot can enter swamp/grass/forest,
  settlement/tower/dungeon icons, signs, parked craft, armour/weapons, field,
  road and active doors. Horse additionally rejects swamp; grounded plane
  additionally rejects forest. Ship moves only on water, not another ship or
  sea creature. Rocket rejects all directional ground movement.
* Before transport/passability/paralysis, a swamp target subtracts5HP; a
  force-field target subtracts1000HP unless a ring is owned. No ring consumed.
  Exact0HP survives; subtraction borrow enters original death normalization
  (hits/food/fraction/experience/gold cleared). Thus even an ultimately blocked
  or paralyzed attempt can hurt on a hazard. Paralysis blocks before food;
  rocket cannot evade hazard damage merely because it cannot move.
* Normal blocked attempts retain effective location and do not toggle the successful
  movement/horse-AI phase. Successful planet movement wraps; interior edge
  exit restores the outdoor map before movement costs, as already verified.
  Time-door travel retains its existing routing/load-before-mutation behavior;
  its entry food is the craft's ground attempt cost, including plane0.38.
* L is a distinct original command: a plane needs item11 to launch into a
  modal, continuously moving flight loop, accepting headings and L to land
  only on grass; ordinary B alone is a ground taxi. A rocket needs item15
  for launch, followed by a separate space/navigation/landing system.
  These launch/space paths were NOT implemented by the ground-craft
  milestone; §20 now implements plane polls, while rocket/space remain missing. Existing unrestricted “plane flying” was a stand-in, not a rule.
  A boarded plane that has not launched cannot taxi onto water, forest,
  swamp or mountains (the same `can_step` used on the ground). Flight
  state is not saved: Q while airborne is ignored, and resume is always
  a grounded taxi, including from an old save. The enhanced-tile pack
  is display-only and does not change passability.
  Natural space/quest progression is still blocked; do not infer it from the
  correctly gated ability to board a rocket. No fake launch or landing added.

Evidence: B0x316F–3308; X0x46D4–473F; Upgrade craft hooks0x7D80–7DA0;
movement dispatch0x0B55–BF1 and0x2623–2864; death0x0E62–7E;
render-derived tile classification0x5CB1–5E6D (half raw cell, low bit cleared;
bit7 is display-cache metadata, not a new map terrain). Plane/rocket launch
study0x3AB0–3D86 and0x6B99 onward is not full space verification. Original
modal timing/display callbacks are not silently replaced with a made-up timer.

The original can transiently leave a live coordinate255 after a blocked horse
or grounded-plane seam attempt: the nested foot routine wraps before the
additional swamp/forest rejection, then the caller decrements it. The engine
retains the equivalent bounded coordinate63 instead. Reference live positions
are compared modulo64; full PLAYER/resource and map-cell comparisons are exact.
Raw invalid live-coordinate propagation into later original B/X lookups is not
claimed reproduced. This explicit bounded-coordinate safety difference is not
presented as original byte-for-byte behavior. Death-only live coordinates are
not persisted/compared; dead characters cannot save in this engine.

Verification for this milestone:13,312 original executions (8,192 B/X and5,120
movement), with hazards, paralysis, food edges, gates, contexts and seams.
The optional external fixture suite compares full PLAYER, actor/cell outcomes
and integrated PlayState effective positions. `tools/playtest_transports.py`
reproduces staged SDL keys, missing/present gates, resource spending, craft
cell mutation and save/resume on temporary copies. Mounted save/resume/reboard
is additionally tested for all four craft. This is NOT natural quest progression.

## 20. Modal plane flight and legitimate transport-item acquisition (2026-11-08)

Independently studied/executed owned Upgrade routines outside this repository;
implementation is fresh Rust, not copied code. Item names remain runtime EXE
strings. No original tables or fixtures are embedded or committed.

* On a boarded plane, L checks item11 (Brass Button), without consuming it.
  Missing-button L completes one ordinary overhead phase, without food. Other
  non-rocket craft report a failed L with one phase. Rocket L is §21.
* Successful plane L initializes heading north and enters a distinct modal loop.
  Each original delay/input poll moves one cell along the current heading.
  A heading input changes direction and moves immediately. Idle/no key and
  ignored keys (including Q, Escape and other commands) still move along the
  old heading; they do not save, transact, dismount, equip or quit the command.
  Window close remains an OS-level engine exit, not an original game command.
* Flight bypasses ground passability, swamp/force-field damage, food, ordinary
  AI, status countdowns, RNG and time-door rotation/routing. Coordinates wrap
  with the planet mask. An interior flight step reaching x0 OR y0 requests the
  saved outdoor map/return location and ends flight. Owned settlement maps DO
  contain parked planes; the interior exit is tested against original polls
  and with owned airport/planet files in a temporary-copy integration scenario.
* Airborne L checks the CURRENT raw map cell: exactly grass8 lands without
  moving. Road, water, forest, mountain, swamp, craft, other terrain and even9/10/11 reject landing;
  rejection immediately moves one cell along the old heading. Successful L
  ends the modal command and runs one normal overhead phase without food.
  The party remains aboard the plane; X deposits it using §19.
  An airborne plane does fly *over* water, forest, mountains and every
  other cell; only the grounded taxi (§19) is refused there.
* Flight heading/airborne state are transient, NOT new save bytes. Q is ignored
  in the modal loop. A separate save entry point refuses flight saves. After
  landing, normal Q records position, craft and cleared source cell. Resume
  is grounded in the plane; no airborne state or guessed resume flag is added.

**Timing:** the earlier 100 ms host period has been replaced by the original
pacing derived in §22: with the owned U2.CFG an idle poll comes every three
BIOS ticks, and a pending key cuts the wait short. Per-poll rule equivalence
still does not establish sound, text pacing or desktop visual parity.

**Airport access / overhead U:** owned settlement planes can sit behind a gate
and NPC. U prompts for a direction; non-direction keys (including Escape/Q)
are ignored. A completed direction costs no food and runs one overhead phase,
success or failure. Only east/west can unlock: north/south always fail without
spending a key. An exact raw160 door must be in the adjacent horizontal cell,
then one packed-decimal key is consumed. Replacement terrain is the current
underfoot raw tile with its low two bits cleared, NOT unconditional grass.
No position movement, NPC clearing or inventory substitute is invented.
Out-of-map U fails closed; unchecked DOS linear-memory reads beyond the map
are not reproduced (explicit safety difference). Dungeon U is unsupported.
The original direction-prompt idle timeout (0x2562) is reproduced: after
the 2.75 s 8088-poll estimate the prompt prints "Pass" and leaves through
0x0C30. Wall-clock vs DOSBox is not measured.

15,560 original U cases compare full PLAYER, outcome and cell replacement:
all256 source raw bytes, canonical/variant/non-door targets, four directions,
zero/nonzero keys and all100 packed-decimal key balances. Code evidence is
0x44F1–457E and shared direction helper0x2562–25E6. The owned-airport integration
now walks from the normal entry, attacks the blocking NPC, unlocks the actual
gate, walks onto a plane, boards/launches and restores the outdoor return
position after flight exit. Prerequisite equipment/items/keys and combat stats
are staged and enemy AI is absent in that integration fixture: this is not a
natural survival or fresh-character route. No position/map edits are used to
bypass the interior approach. Guard-kill keys are also exercised as a legitimate
existing reward source, separately from these staged prerequisites.

**Legitimate item source audited:** the existing overhead thief-kill reward path
can award each transport/launch prerequisite (items7,9,11,12,15), including
Tri-lithium, rather than requiring a new invented Get command or inventory
injection. Original path0x2EE5–2F1F makes an independent tool roll, then masks
the next random byte to an item index; zero awards nothing,1–15 increment that
packed-decimal count modulo100. Items are not automatically equipped. New
regressions start with zero item counts, earn all five through actual battle
reward calls, then board the corresponding craft and launch the plane without
consuming the earned items. These use staged foes/stats, NOT an uncheated
fresh-character route or verified natural spawn/economy progression. Overhead
G and the original dungeon chest path still require their own milestone.

Evidence: plane0x3AB0–3ABD,0x3BFA–3D92; map lookup0x52B3–D7; thief reward
0x2EE5–2F1F.16,437 original plane launch/poll executions cover every keyboard
byte, all256 raw landing bytes, four headings, seams/interiors and gate counts.
Optional external `U2_FLIGHT_REFERENCE` fixtures compare heading, full PLAYER
(with original live positions mapped to the engine record), completion and
interior-exit outcome.256 additional original thief kills compare full PLAYER,
map, MON, RNG and statuses through the existing combat comparison suite.
Owned-file integration and `tools/playtest_flight.py` cover U prompt/gates/key/
replacement and normal movement into the plane, missing button,
continuous flight, heading changes, failed/successful landing, modal Q/Escape,
unchanged food/frozen door clock, landed save/resume and X on temporary copies.
These are functional SDL tests under Xvfb, NOT normal-desktop readability proof.

**Focused thief-economy audit (2026-11-14).** Hours of official-run surface
hunting for Strange Coins and Tri-lithium had been net-zero or net-negative,
which looked suspicious for a game that real players finish. The existing
`combat.tsv` sample (4,000 original executions) still matches the engine in
full, but it only contained eight thief kills and eleven steal-like inventory
changes, so it did not systematically cover the economy. A focused outside-repo
fixture (`u2-reference/fixtures/thief-economy.tsv`, 1,007 original executions)
was generated for: every kill-reward index 0–15 (zero awards nothing, so no
Ring drop), the independent tool roll, a packed-decimal wrap at 99, a steal
from every Ztats item slot 0–15 including the Ring, empty-slot no-ops, fighter
(0xF0) helm/torch and wizard (0xF8) wand/staff and guard (0x60) key rewards,
and all nine outdoor spawn-counter branches. The engine matched the original
on every comparison (full PLAYER, MAP, MON, RNG and status bytes), including
the earlier 4,000-row suite. There is no steal, reward or spawn mismatch to
fix.

The observed drain is original behaviour plus route loadout, not a bug.
A thief that reaches its normal-attack branch has a 1/4 chance to pick a
random item index 0–15 and decrement it only if that Ztats byte is nonzero
(tools, keys and torches sit outside that range and cannot be stolen). A
thief kill makes an independent tool roll, then masks the next random byte
to 0–15. The official character still had raw strength 0x31 and raw agility
0x44 (never trained at Hotel California), so about half of attacks miss and
a sword needs two or more hits, plus misses, to drop a 32-hit thief; with
14 of 16 item slots filled, almost every successful steal roll takes
something. Public walkthroughs treat dungeon and tower level-15 chests as
the primary Tri-lithium source (thieves can drop it, but that is optional on
Western ports) and Hotel California training as a normal mid-game step.
Strange Coins have no shop or quest source; the usual advice is a controlled
thief fight (for example the one just inside Le Jester) after attributes
are raised. The official route now trains strength and agility at the hotel
before any more coin or Tri hunting, then prefers a level-15 chest crawl
for the four Tri-lithium.

## 21. Rocket launch, space navigation and landing (2026-11-09)

Independently studied by executing owned Upgrade routines outside this
repository; the engine code (`rocket.rs`) is fresh Rust written from the
findings below. The planet coordinate arrays, the two starfield drift tables,
the star-generator seed operands and every message are read from the user's
`ULTIMAII.EXE` at run time. Nothing from the EXE is embedded or committed.

**Launch.** L aboard a rocket prints the launch heading, then checks the
Tri-lithium count (item 15). Zero: "incapable of launch" and one ordinary
overhead phase. Otherwise, on an outdoor map (ones digit 0) the live position is
recorded in PLAYER 0x34/0x35 with 0x33 = 1, and the Upgrade copies the current
planet into its in-memory world cache. A settlement launch records nothing:
its planet was already cached on entry. Rockets in the owned data stand in the
airport settlement MAPX41, so settlement launches are the normal case.

**Entering space.** The three coordinates (Xeno/Yako/Zabo) are loaded from
three parallel ten-byte arrays (file 0x7212, 0x721C, 0x7226) indexed by planet
state (PLAYER 0x37). The original's index-10 reads run on into the next array
and, for the third, one byte past it. The engine reads those same bytes rather
than inventing a value. One packed-decimal fuel unit is then subtracted.

**Starfield.** 64 stars have x 0–255 and y 0–127. They come from a private
two-byte additive generator: new = low + 9 + high + carry, then high takes the
old low. Its seed operands live at file 0x6F60/0x6F66, and it is separate from
the combat generator. Population resets the seed and fills stars 63 down to 0
(x = draw, y = draw & 0x7F). In each frame every star moves away from the ship
anchor. The step comes from drift tables at 0x6EAC (horizontal) and 0x6EBC
(vertical), indexed by distance/16. A star respawns from the generator if it
crosses 0/255 horizontally or reaches 128 vertically.

**Starfield presentation (EGA driver, owned Upgrade).** Each star is one
pixel. The 256×128 field is drawn at origin (16, 16) in the 320×160 play
window (driver words 0xCE and 0xD0, both 16), so a star at (x, y) is the
pixel (16+x, 16+y). Colour comes from driver table 0x101, indexed by the
star's slot modulo 4: 15, 9, 12, 14 (white, light blue, light red, yellow
on the owned copy). The ship marker is a 7-pixel plus centred on the
anchor (vertical x=ship, y±3; horizontal y=ship, x±3, centre drawn once)
in the colour at driver 0x110 (8, dark grey, on the owned copy). View
keys erase the previous plus (0x6EC4) before the anchor moves; the engine
redraws the whole frame each time. The 40-pixel message window sits under
the play window as in §27. The starfield starts with that window cleared:
"Launch--Rocket" and "Prepare for launch!" were printed on the overhead
view, and the first space line is "Hyperwarp engaged!" (pixel-diff vs
DOSBox-X, 2026-11-20). The status column is stamped at column 30
(0x1E) of rows 20–23 with two leading spaces plus "Fuel=" / "Xeno=" /
"Yako=" / "Zabo=" and two BCD digits, all in attribute 0, so the visible
text occupies columns 32–38 and replaces the H.P./Food/Exp./Gold block
for the whole space session.


The anchor is normally (128,64). Left sets (32,64), Right (223,64), Climb
(128,16) and Dive (128,111). These view keys never change coordinates, fuel or
the planet, but they do change which stars respawn later.

**Warp.** "Hyperwarp engaged" resets the seed and runs 128 frames, then resets
again and runs 128 more. The launch warp therefore takes 256 frames after
population. The off-course check, orbit check and (launch only) armour check
follow.

H requires fuel ("No fuel!" otherwise) and subtracts one unit. It resets the
anchor and then prompts three times for a coordinate. Every prompt iteration
is a frame; non-digits are ignored and digits take effect at once. "Prepare
for Hyperwarp" resets the seed and runs 32 frames, then the same 256-frame
warp, with no armour check.

**Off course.** The ship goes off course when the packed fuel byte after the
subtraction has both low bits set (ones digit 3 or 7). Three draws masked to
0–7 then replace the coordinates. After H, the outcome depends on the star
positions carried over from every command/prompt frame before it, so the
engine simulates every frame instead of drawing a fresh random value.

**Orbit.** Coordinates 4/4/4 are the Sun, checked first. Otherwise the search
runs from index 9 down to 0; a match sets planet state and prints the orbit
line with the planet name (also EXE strings). No match means deep space,
planet state 10.

**Explosion and Sun are not death.** The armour check applies only after the
launch warp: ready armour below index 5 (Reflect) explodes. Both the explosion
and a Sun hit jump into the inventory half of the Ztats display, wait for a
key, restore the overhead screen and run one normal phase. The party stays
aboard the rocket on the launch map and cell, the spent fuel stays spent, and
planet state keeps the last orbit result. A Sun hit leaves it unchanged
because the Sun is checked before the update. The engine reports the message
and runs one phase; the Ztats presentation and its key wait are not reproduced.

**Command loop.** Each iteration runs one frame, then reads the keyboard. The
original translates the Up/Down/Right/Left arrow scan codes (table at 0x5109)
and compares the result with its configured direction bytes. Up is Climb,
Down is Dive, and Right/Left are the views. Letters are case-insensitive. H
and L are commands. Any other key, including Q, Escape and digits, only resets
the anchor. There is no save, quit or overhead command in space.

**Landing request.** L resets the anchor, prints the request and repeats the
orbit check. Deep space prints "Request denied!" and returns to the command
loop. Earth selects the X group, map 40 (tens digit 4, the era holding the owned airport MAPX41), whichever era the launch came
from. Planet n selects the G group, map n0. One last frame runs before the
world loads.

The Upgrade loads the world from its 14-slot cache (X0–X4, G1–G9). Each slot
holds that world's map and monsters, kept as they were when the party last
left. The engine is equivalent:
* the departure planet (or the stashed planet of a settlement launch) enters
  the visited-world cache;
* the destination is taken from the cache, the current world or the stash
  first;
* otherwise it is read from the files.

An unreadable destination fails closed at the launch spot with an error
message. This is an engine safety difference: the original cache cannot miss.

**Landing scan.** The position resets to 0/0. Each iteration moves the cursor
first: y += 2 (mod 64), and x += 1 (mod 64) whenever the new y is a multiple
of 8. It then renders, waits and reads the keyboard. A key sets down on the
cell shown.

If the raw cell masked with 0x7F is grass (8), the landing succeeds. Earth
clears 0x33; elsewhere 0x34/0x35 take the landing cell with 0x33 = 1. One
normal overhead phase follows, with the party still aboard; X deposits the
rocket as in §19. Any other cell is death (0x0E62): hits, food (including the
fraction), experience and gold are zeroed and the name is followed by
" is dead!".

**Persistence.** Fuel, planet state 0x37, map digits 0x13/0x14, group 0xFF and
0x33–0x35 are PLAYER bytes. Space and the scan are transient, and saving is
refused while they run (the original cannot save there either). After landing,
normal Q writes the planet and the cached worlds. Resume puts the party aboard
the rocket on that planet, and the next launch starts from its coordinates.

The Upgrade's only readers of 0x33–0x35 are skipped by unconditional jumps.
The engine writes these bytes faithfully but never places a parked rocket
from them.

**Not reproduced:**
* sound;
* the abort Ztats screen;
* sound-timer draws from the combat generator during space (their count
  depends on wall-clock frames, and the engine's combat generator is clock
  seeded anyway);
* the U2.CFG byte-1 autosave at outdoor launch;
* the Ctrl+arrow speed keys.

The engine keeps a 15-key buffer for space and the scan, like the BIOS buffer.

**Evidence:**
* launch 0x3AB0–3BF7, death 0x0E62–0E99, abort path 0x4939–4ACA;
* space 0x6B99–7441, including the star routines 0x6D3D–6F82 and the orbit
  check 0x7230–7384;
* world cache 0x7CB3–7D7F;
* keyboard translation 0x514D–51DD.

**Verification.** The owned routines were run from the L dispatch with
presentation, sound and delay calls bypassed and the keyboard scripted per
read. 1,094 original executions are the external `U2_SPACE_REFERENCE`
fixture: 854 general trips (249 aborts, 73 landings, 373 crashes, 159 stopped
at a frame limit) plus 240 shorter fuel/armour/landing runs. They include 248
off-course events, 33 Sun aborts, 216 explosions, 617 deep-space arrivals, 439
hyperwarps and landings on Earth and on G2–G9. Each one compares:
* the outcome;
* every keyboard read;
* the complete message sequence (as EXE string offsets);
* the full PLAYER record and the live position;
* the coordinates, the star generator, all 64 stars and the anchor.

The coverage is:
* every fuel balance;
* every ready-armour index × planet state 0–10 × outdoor/settlement;
* randomized multi-hyperwarp sessions with view keys, ignored keys and
  non-digits, Sun and deep-space targets, and fuel exhaustion;
* second-pass scan keys timed onto grass and onto non-grass cells.

Every landed world buffer equals the destination file. Owned-file tests run
two complete trips: airport walk → board → launch → H to Mars → land → save →
resume, then relaunch → Earth from the cache → save. They also cover the
incapable, explosion and crash paths. `tools/playtest_space.py` drives the
packaged SDL binary under Xvfb. These are functional checks, not desktop
visual review.

## 22. Original modal pacing on the Upgrade build (2026-11-09)

**The calibrated delays are zero by default.** The busy-delay helper (0x0911)
scales per-call coefficients by a CPU calibration count, but the Upgrade's
startup replaces the measurement (0x08AC) with a fixed count of 255. That is
below the 1674 baseline in the delay table, so every calibrated delay
(including the plane's) is zero. Ctrl+Left/Right change the count in steps of
512; the engine does not implement them.

**Pacing comes from the loader's clock option.** `ULTIMA2.COM` installs a
service interrupt that returns the `U2.CFG` option bytes, and the EXE consults
byte 2:
* With byte 2 = 1, the frame render (0x4B02) waits for three changes of the DOS
  clock, and a pending key ends each wait at once. DOS time changes on BIOS
  ticks of 54.9254 ms.
* Each space frame (0x6D3D) waits for one change, and keys do not cut it
  short.

This gives:

| Loop | Pace (byte 2 = 1) |
|---|---|
| Plane flight, idle | One poll per three ticks (≈164.8 ms) |
| Plane flight, key pressed | Next poll at once |
| Landing scan | Same as plane flight |
| Space frames | One per tick |
| Launch warp | 256 frames ≈ 14.1 s |
| H warp | 288 frames ≈ 15.8 s, after the prompts |

The owned `U2.CFG` has byte 2 = 1. The engine reads this byte at run time and
uses these periods, without catching up on late host frames.

With byte 2 = 0 the original runs at raw CPU speed. The engine then uses a
16 ms host floor; this is an engine policy, not original behaviour.

**Wall-clock vs DOSBox-X (byte 2 = 1, 2026-11-20).** Space launch (256
frames) was 14.12–14.17 s on both DOSBox-X (cycles=auto and 8000) and the
engine (256 × 54.925 ms = 14.061 s). Hyperwarp after the prompts (288
frames) was 15.76 s (DOSBox-X auto) and 15.74 s (engine) against 15.819 s
expected. Auto and 8000 agreed to well under 5%. The plane poll and the ending's destruction and flyover also use
that 0x4B02 wait. They were timed independently on 20 Nov 2026
(America/Los_Angeles) with an empty key buffer after the slaying blow
(one Attack and one Up, then no further keys). DOSBox-X at cycles=8000
reached the first Earth+poem frame in 10.17 s, with a median
destruction-frame interval of 163 ms (64 × 164.776 ms = 10.546 s
expected). The engine was 10.73 s to the same frame (destruction span
10.54 s). Both are within 5% of the three-tick period. cycles=auto was
slower on this loop (13.43 s, median 220 ms), unlike the space launch
and hyperwarp which agreed auto vs 8000. A pending key still ends each
0x4B02 wait at once: the same DOSBox-X 8000 run with leftover
Attack/Up/KP_Up keys in the BIOS buffer finished destruction in 1.19 s
(and an earlier capture that kept mashing keys reached the flyover in
about 0.13 s). That is the early-return path, not a shorter default.
The direction-prompt timeout (0x2562) calls 0x4B96 every
poll, so with clock sync it is 65,536 ticks ≈ 59.99 min (no "Pass" in a
20 s wait on DOSBox-X). The previous 2.75 s engine default was the 8088
estimate for a no-op 0x4B96; with byte 2 = 1 the engine now uses the
tick total. Rendering time and keyboard auto-repeat were not separately
budgeted.

## 23. Title menu, player generation and death (owned Upgrade study, 2026-11-09)

**Start-up.** The program shows the intro and the title menu, then reads one
key through the normal key reader:
* D runs the demonstration;
* P loads the saved game;
* C runs generation and then loads the game;
* any other key redraws the title.

The key reader upper-cases letters. The engine reproduces the intro, the title banner and menu, and the
D)emonstration (pictures loaded from the user's files; §10).

**Which PLAYER is read.** Loading prefers `PLAYER.U2/PLAYER` and falls back to
the root `PLAYER`; writing always goes to `PLAYER.U2/PLAYER` (the folder is
created). The game-start path loads all fourteen outdoor worlds the same way.
A record whose first name byte is zero means "no character". The play path
then prints "No character exists" and asks "Create a new character? (Y/N)".
Y starts generation; N restarts the program (title).

**C with an existing character.** "Character exists" is followed by a summary:
* the name;
* the experience high byte as two digits;
* Male or Female (anything but M prints Female);
* race and type names from the EXE's name table, indexed by the raw bytes
  plus fixed bases, without bounds checks.

"Replace with new character (Y/N)?" then waits. Y reloads the **root** `PLAYER`
file as the template; N restarts the program. Other keys are echoed in place
and ignored.

**Generation screen.** The pool is BCD 90. Each attribute takes two digit keys;
other keys are ignored. The value is stored before it is checked. A value under
10, or one larger than the points left (decimal borrow), prints three bell
characters and redraws the whole screen with 90 points. Sex, race and type
values typed so far stay in the record but are overwritten later.

Bonuses use 8-bit add plus decimal adjust:

| Choice | Bonus |
|---|---|
| Male / Female | +5 strength / +10 charisma |
| Human / Elf / Dwarf / Hobbit | +5 intelligence / +5 agility / +5 strength / +10 wisdom |
| Fighter / Cleric / Wizard / Thief | +15 strength / +10 wisdom / +10 intelligence / +10 agility |

* **Prompt keys.** The sex, race and type prompts store the pressed key into
  the record before checking it. Race and type are then reduced by ASCII '1'.
* **Original bug.** An invalid key at the Type prompt jumps back into the race
  epilogue. That subtracts ASCII '1' from the race byte **again**, so every
  wrong Type key corrupts the race. The engine reproduces this; 553 of the
  1,503 created characters in the reference runs carry a corrupted race.
* **Name entry.** The name is read raw from the BIOS (no hot keys, case kept,
  special keys store 0). Bytes 1–14 are zeroed first but byte 0 is not, so
  Backspace (restart entry) followed by Enter keeps the previous first byte.
  Twelve characters end entry.
* **Satisfactory.** N redraws generation. Y sets:
  * saved X/Y to 20/20;
  * map tens to 2 (1990 A.D., outdoors via the template's ones digit);
  * hits, whole food and gold high bytes to 4 (400 each).

  Everything else comes from the template.

**After Y.** The record is written to `PLAYER.U2/PLAYER`. The saved copies of
the fourteen outdoor worlds (X0–X4, G1–G9, map and monster files) are
deleted, reloaded from the master files and written back into `PLAYER.U2`.
Then the game loads.

**Key reader.** These behaviours are part of the key reader:
* Ctrl-E, Ctrl-N and Ctrl-W become key 0.
* Ctrl-S toggles sound and reports "no key".
* Extended keys are translated by the four-entry arrow table.
* Remaining keys are flushed after each read.
* Ctrl-Right / Ctrl-Left subtract / add 0x200 to the busy-delay calibration
  word. Below the 0x068A base or above 0x3A00 the change is refused. The word
  lives at DS:0x74, which is **PLAYER bytes 0x3E/0x3F**, so it is saved.
* Game start replaces a zero word with 0x00FF. The engine's pacing does not
  use the word (§22).

**Hot keys.** Every BIOS key read except name entry checks Alt-X (exit to
DOS), Alt-R (restart from the saved game, reloading worlds and PLAYER) and
Alt-M (restart the program).

**Death (0x0E62).** Every death path (combat, starvation, hazards, crash
landing) jumps here:
* PLAYER bytes 0x1B–0x23 are zeroed: hits, food with hundredths,
  experience and gold;
* the status line is redrawn;
* two line breaks, the name and " is dead!" are printed.

The program then reads keys forever. Only the hot keys leave; nothing is
saved. The engine now routes all its death paths through this rule and
replaces its earlier invented death messages.

**Verification.** An external harness ran the owned routines with video,
file and world-cache calls bypassed but recorded. It scripted BIOS keystrokes
through the original key reader.

4,000 original sessions (122,918 key reads) start from C or from the
no-character play path. They used random templates and saved records,
including 801 Replace prompts. Each compares:
* the 25×41 text screen (character and colour bytes) before every key read;
* the outcome;
* the final PLAYER record;
* the written file and the file/world operations.

The sessions cover bell restarts, ignored and special keys, speed keys, hot
keys, backspace and 12-character names, and 1,503 accepted characters.

500 death executions with random records and keys match the zeroing, printed
text and hot-key exits.

The fixtures and harness stay outside the repository (`U2_GENERATION_REFERENCE`,
`U2_DEATH_REFERENCE`). `tools/playtest_creation.py` drives the packaged binary
under Xvfb: title, no-character prompt, generation, Q save, world reset,
Replace/N, starvation death, ignored keys, Alt-R, Alt-M and Alt-X.

### Engine cursor creator

The original flow, documented above, types two digits for each statistic,
then M or F, a race digit, a type digit, the name, and Y or N. That typed
entry is not offered in the engine. The only creator uses the same rules
and writes the same `PLAYER.U2` for the same choices, but the keys follow
Ultima I's generation: Up/Down select a statistic (10–40 in this game,
starting at 10), Left/Right change it, and the remaining points from the
original 90-point pool are shown at the top. Space or Enter leaves the
statistics (leftover points are allowed, as in the original). Sex, race and
type are picked by highlighting a list (Left/Right or Up/Down, then Enter or
Space; M/F and 1–4 still work). The name is typed as in the original, then
Yes/No confirms. Esc steps back.

The point pool, the minimum of 10, the per-statistic maximum (points left),
the sex/race/type bonuses (`add_daa`) and the Y start record (position 20,
20, map tens 2, 400 hits/food/gold) are those of the original, described
above. A successful character from this screen matches the record the
original rules produce for the same allocation, sex, race, type and name.
The original Type-prompt race quirk is not used (an invalid highlight is
ignored). A leftover `classic_creator` config key, from when typed entry
was optional, is accepted and ignored, and is dropped the next time the
file is saved. The original typed routine is still compared against
`U2_GENERATION_REFERENCE` executions (`FrontEnd::reference_create`); it is
not reachable in the game.

**Not reproduced.** These remain open:
* (the intro, title banner and demonstration are in §10);
* the bell sound, and the original font and screen layout (the engine shows
  the modelled text screen in the window title);
* the scrolling message area around the death text;
* the "Missing File" retry loop (the engine reports an error).

## 24. Item commands G, S, U, V, I, N, H, J, Y (owned Upgrade study, 2026-11-09)

**Dispatch.** After "Cmd: " a letter A–Z indexes the word table at file
0x0930 (CS 0x0730); every handler ends at 0x0C33 (CR, then the monster phase,
door clock and status counters: one command turn, no food) or 0x0C30 (beep,
then the same). The dispatcher clears DS:0x26 (the horse/movement phase) before
every letter. Below ground (map type ≥ 4) the dungeon loop at 0x29C0 handles
the arrows and Space itself and sends every other key to the same table, so the
handlers below also run in dungeons and towers.

The map type DS:0x4A is PLAYER 0x14 (the map number's ones digit: planet 0,
village 1, town 2, castle 3, tower 4, dungeon 5). DS:0x14 is the view byte
under the party, `(cell >> 1) & 0xFE` overhead (0x5CB1), so the sword tile 22
reads 0x2C and the shield tile 21 reads 0x2A.

**G)et (0x383B).** Prints "Get".
* Overhead: shield → " Armour", sword → " Weapon", anything else → " what?".
  The item cell becomes grass (0x08, routine 0x381C) before the roll. Weapon:
  `rnd & 7`; armour: `rnd & 3`; zero prints " Empty!", otherwise that count
  (PLAYER 0x40+n / 0x60+n) gets a BCD increment (99 wraps to 00).
* Below ground: a view byte other than 0x40 prints " What?". A chest prints
  " Chest!", CR, "It contains " and the cell (level·256 + y·16 + x) becomes 0.
  On level 15 it is always Tri-lithium (+1). Otherwise a roll ≥ 0x40 is gold:
  `((rnd & 0x1F) + level + level + carry) & 0x77` added in BCD to PLAYER
  0x22/0x23. Below 0x40, an odd level gives the armour path and an even level
  prints "A " and takes the weapon path (same rolls as overhead).

**S)teal (0x4125).** "Steal direct-" and the shared direction prompt (0x2562):
only the four direction codes (the arrow keys, or a typed Ctrl-Y for south)
answer; other keys are ignored. After the word and a CR, the cell one step away
must be a counter (0x7C) or any cell ≥ 0x80, and the cell two steps away a
shopkeeper (0x68). Then: a non-thief (class ≠ 3) needs a roll < 0x80; everyone
needs a second roll < 0x80; monster slot 0's behaviour must not be 1; the map
must be a village or town with the party's y < 0x20. A village with x ≥ 0x20
gives "STEAL FOOD!" (+1 in BCD to the high food byte, i.e. +100 food); a town
with x ≥ 0x20 gives "STEAL ARMOUR!" (armour `(rnd & 3) + 1`); a town with
x < 0x20 gives "STEAL WEAPONS!" (weapon `(rnd & 7) + 1`). Every other outcome
prints "No luck!" and rolls once more: on `rnd & 7 == 0` anywhere but a planet,
monster slots 0–7 turn hostile (behaviour 1). Cells are addressed linearly
(y·64 + x with byte wrap of x and y); addresses past the map buffer are other
program data in the original and read as zero in the engine (provisional).

**U)nlock (0x44F1), overhead and below ground.** "Unlock direction-" and the
direction prompt. North/south print CR "No door there!" with the beep end. For
east/west the byte at y·64 + x ± 1 of the map buffer (the same linear address
below ground, where it does not follow the 16×16 level layout) must be 0xA0,
else "No door there!"; with no key (PLAYER 0x2F) CR "No keys that fit!"; both
beep. Otherwise one key is used (BCD) and the door byte becomes twice the view
byte under the party. This replaces the §20 implementation with the same
verified rule plus the original strings, and gives the dungeon U.

**V)iew (0x457E).** Without a Magical Helm (PLAYER 0xA5) or below ground:
"View what?". Otherwise "View", CR, "with Magical Helm!", one helm is used (BCD),
the driver clears the 320×160 view and plots all 64×64 cells, row by row, then
the program waits for a key (Ctrl-S and the speed keys are not keys here) and
ends the command. Owned `ega.drv` function 0x21 classifies the cell byte (0x00,
0x04, 0x08, 0x0C, 0x10, 0x5C, 0x70, 0xC0 exactly; then ≤ 0x28, ≤ 0x6C, ≤ 0xEC,
else) into an index of its eleven-byte colour table at file 0x105 and fills a
4×2 block at (16 + 4x, 16 + 2y). The engine reads that table from the user's
driver; the CGA drivers are not studied.

**I)gnite (0x3994).** "Ignite Torch". Overhead nothing else happens. Below
ground, no torch (PLAYER 0x2E) gives CR "None owned!" and the beep end;
otherwise one torch is used and DS:0x26 = 0x96 (its dungeon meaning belongs to
the dungeon study).

**N)egate time (0x3DCE).** "Negate Time". Without a coin (PLAYER 0xAD):
" How?", CR, "You're not Einstein". Otherwise one coin is used, CR "You rub a
Coin..." and the freeze counter DS:0x26A = 20; the existing monster phase (§15)
honours it and the end-of-turn counters decrement it.

**H, J, Y.** H prints "Hyper WHAT?"; J prints "Jump...WHEE..."; both take a
turn. Y prints "Yell what?" and CR, then reads raw keys (no translation and no
hot keys) and echoes each until Return. None changes the game state.

**Direction keys.** The prompt and movement compare against DS:0x26E–0x271
(0x0E, 0x19, 0x05, 0x17), which only the arrow translation (and a typed
Ctrl-Y) produces, since the key reader turns Ctrl-E/N/W into 0. The engine
therefore no longer treats N, S, W or E as directions.

**Verification.** 7,600 executions of the original handlers from the letter
dispatch to 0x0C30/0x0C33 (owned EXE, Unicorn, only display/sound/cursor
stubbed): 2,400 G (planet/town and dungeon chests on all levels), 3,600 S
(including 1,200 counter/shopkeeper cases and edge wraps), 80 V (helm counts,
map types, ignored Ctrl-S/speed keys), 800 U (all map types, including
below ground), 600 I/N/H/J and 120 Y. Each compares
PLAYER, every changed map cell, the monster arrays, the six generator bytes,
DS:0x26A, DS:0x26, printed bytes, key reads and the driver call sequence. A
second fixture runs the owned `ega.drv` plot function for all 256 cell values
at four positions (1,024 plots). Fixtures and harness stay outside the
repository (`U2_ITEMS_REFERENCE`, `U2_VIEW_DRIVER_REFERENCE`).
`tools/playtest_items.py` drives the packaged binary: G on sword, nothing and
shield, N with and without a coin, J, H, I, V with and without a helm, Y echo,
S ignoring letters then "No luck!", and the saved counts and cleared cells.

**Not reproduced or provisional.**
* The dungeon level byte DS:0x25 is taken as the engine's level index, and
  below-ground G/I/U are reached through the diagnostic dungeon (whose buffer
  is the sixteen levels in order), pending the
  first-person dungeon study (the dungeon loop, its view byte and DS:0x26).
* Out-of-buffer cell reads in S; the CGA view colours; the beep; the direction
  original desktop text-panel layout (the engine prints the
  same strings in the window title).
* Z)tats, C)ast and F)ire are separate milestones.

---

## 25. Dungeons and towers: the first-person crawl (owned Upgrade study, 2026-11-09)

Implemented in `crates/u2-assets/src/crawl.rs`; compared with 4,000 original
turns (`tests/dungeon_reference.rs`, opt-in `U2_DUNGEON_REFERENCE`). Offsets are
file offsets (CS IP + 0x200); DS is at file 0x7610.

**Entry.** E prints "Enter" then "-Village", "-Town", "-Castle", "-Tower" or "-Dungeon" on the same Cmd: line; it does not print the map file name. A first dungeon phase then prints "It's dark!" when the torch is unlit. E on a tower (tile 7, map ones digit 4) or dungeon entrance (tile 9,
digit 5) loads the level file (16 levels × 256 bytes) at DS 0x1800 and its MON
file at DS 0x137. The party starts on level 0 at (5,5) facing east
(dx,dy = 1,0); DS:0/1 hold x,y and DS:2/3 dx,dy. PLAYER 0x24/0x25 keeps the
surface square (DS:0x5A/0x5B), restored on leaving.

**Cells.** Index = level·256 + low byte((y << 4) + x + bit 4 of y).
High nibble: 0x10 ladder up, 0x20 ladder down, 0x40 chest, 0x80 wall,
other high nibbles are drawn by the door routines; the low three bits hold a creature type. View bytes:
DS:0x14 under the party, 0x15 ahead, 0x16 behind.

**Loop 0x29C0.** If sleep (DS:0x26D) is set: "Cmd: ", twenty "Z", sleep −1, the
phase. Otherwise "Cmd: " and a key:
* Up: Advance. Blocked ("-Blocked!") if `ahead & 0x0F` or `ahead == 0x80`.
  Otherwise x,y += dx,dy (mod 64). Then a trap if rnd < level: the view
  clears, the torch goes out, "ARGH! A trap!"; without tools (PLAYER 0x30)
  death, otherwise "Escaped! By use of tools!" and tools −1 (BCD).
* Down: Retreat, blocked if `behind & 0x8F`.
* Left: if dy ≠ 0 then dx = dy, dy = 0, else dy = −dx, dx = 0. Right mirrors.
* Space: "PASS". Other letters use the command table (§24) without the
  DS:0x26 clear.

**A (0x3016).** "Attack--" and the square ahead. No creature: "Miss". The slot
search runs from 31 down comparing x, y and level and stops early when the
last compared byte is 0 (kept). Hit if (rnd >> 1) < agility: "Hit!", damage
= ((weapon·8 + strength) & 0xFF) >> 2. Damage greater than the creature's hit
points kills it: "Killed--Gold+" (rnd & 0x17 | 1) and "--Exp.+" (rnd & 7),
both added in BCD.

**K (0x39F1) / D (0x354D).** Need ladder bit 0x10 / 0x20 under the party,
else "-what?". Dungeons: K = level −1, D = +1; towers the reverse. Below 0
returns to the surface square (0x3A44); otherwise "To level n".

**Phase (0x135F, after 0x0C30/0x0C33).** No status decrement and no door
clock below ground. (1) Spawn 0x167F over empty slots 31..1: writes a random
odd x,y and level = slot >> 1 even when it fails; the cell must be empty;
type a = rnd & 7, fails if a = 7 or 2a > level; hits = ((2t + level)·8 &
0xFF) | 0x10. (2) Each creature steps one square towards the party by the
sign of the 8-bit difference (away when hits < 0x0F), X before Y; stepping
onto the party attacks (0x1508): one time in four type 2 puts out
the torch, a gremlin (5) eats food, strong magic (7) puts the party to sleep
for rnd & 7 turns; otherwise armour may parry and damage = ((level·4) & 0x77)
+ (rnd & 0x77), subtracted in BCD (borrow is death). (3) Torch: dark, or −1
with "Torch Burned out!". (4) The picture, food −0.10 (borrow is death).

**Picture (0x6200).** Only with light. Eight rows of left/centre/right cells
(masked to 64×64) select line routines from the perspective tables at file
0x640D (0x90 bytes); lines are plotted by the driver at (16,16) in colour 15.
The nearest creature in the centre column is drawn by driver function 0x24
from MONSTERS (EGA driver offsets at 0xD6, colours at 0xF1).

**Reference.** 4,000 original turns over every dungeon/tower file: PLAYER,
all MON arrays, RNG, changed cells, position/facing, level, light, sleep,
view bytes, printed text, every line endpoint, plot hash/count, monster
draws and driver calls all match (3,601 turns, 397 deaths, 5 surface exits;
43 hits, 18 kills).

**Pictures.** The 4,000-turn dungeon reference (PLAYER, MON, RNG, cells,
lines, plot hash/count, monster draws and driver calls) matches the owned
executions, including the MONSTERS + driver 0x24 picture. A unit fixture
draws a walled corridor with a distance-2 creature and checks the monster
call and plot stability. The first-person picture is plotted at (16, 16) in the 320×160 map band, colour 15; the message window stays in rows 20–23 and is not part of that scale.

**Below-ground letters.** The 7,600-row item-command reference includes
types 4 and 5 for G, I, U, V, N, H and J; those handlers match the
original on dungeon and tower maps. S (steal) and Y have no type 4/5
rows in that fixture set (S is a shop crime: the shared handler only
stocks on map types 1–2, so types 0, 4 and 5 print "No luck!" and leave
the inventory unchanged). Y is the same prompt-and-echo as overhead and
ends through 0x0C33 and the dungeon phase. K, D, A and C are covered
by the dungeon and cast references (§25, §26).

**Direction-prompt idle timeout (0x2562).** Only the four direction codes
answer; other keys are ignored and do not reset the 16-bit poll counter
at DS:0x1F/0x20. A valid answer prints the word North, South, East or
West (EXE strings at file 0x25B3 and neighbours) immediately after the
caller's prompt. Transact prints "Transact-" (not "Transact-direction?")
and then a CR (0x8D) after the word so the NPC reply starts on the next
line ("A jester sings:\rHO HO HO!"; "A fighter says:\rUGH, ME TOUGH!").
Offer also prints a CR after the word. Attack continues on the same line
as "Attack--{dir}--HIT!!!" or "Attack--{dir}--Miss". Fire is
"Fire Direct-{dir}" plus the outcome text (no extra "--HIT!!!"). Steal
and Unlock already include the word via the item-command path
("Steal direct-East", "Unlock direction-West"). After 65,536 polls the
routine prints "Pass" and jumps to 0x0C30 (beep, one command turn, no
food). A successful Transact or shop ends through 0x0C33, which consumes
one turn and no food and does not print "Pass". This is not Space, which
subtracts 0.10 food. 0x4B96 is a no-op without SFX.DRV, so the period is
those keyboard polls alone. The engine uses an 8088 estimate of 200
cycles per poll, about 2.75 s, and does not scale it with the message
delay. Wall-clock vs DOSBox is not measured. Whether E's own command
turn draws the first picture is unverified (the engine shows the dark
view).

**Enhanced view (engine addition, not original behaviour).** Beside the
line list, `crawl::scene` walks the same rows with the same table bytes
and records what each outline is (`dscene`: wall face, door, ladder,
ceiling / floor hole, chest, creature by cell type) with its depth.
CGA / EGA and `--screenshot` draw only the lines, unchanged. Enhanced
draws the 2× frame, then textures the 256×128 view from the scene
(`enhanced::dungeon_view`, pack sections `[dungeon.*]`, `[tower.*]`,
`[dmon.N]`): planes 0..7 per row for floor and ceiling, wall faces with
perspective-correct texture columns, light 0.95 × 0.78^depth, sprites
fitted to the outline's box. A creature at distance 1 is left undrawn,
as in the original picture (the MONSTERS stream at that distance is
empty). A chest sprite may rise above its low outline, but not so far as
to cover a farther object's box, so a row of chests stays visible at
every depth the wireframe shows. Creature names per type follow the
public guides (1 orc, 2 ghost, 3 carrion creeper, 4 viper, 5 gremlin,
6 daemon, 7 balron); the original shows no name.

## 26. C)ast (owned Upgrade study, 2026-11-09)

**Prefix (0x330B).** Prints "Cast-" and the ready spell's name (PLAYER 0x2D,
name index spell + 0x24). If the wand (PLAYER 0xA1) plus staff (0xA2) is 0
as a byte: "Need wand or staff!" and no turn. Spell 0 ends the command. A
count (PLAYER 0x80 + n) of 0 prints "No spell!"; otherwise one is removed in
BCD. On overhead maps (map type < 4) every spell then prints "-Failed!".

**Below ground.** 1 Light sets the light to 0x96. Ladder spells (2 in
dungeons, 3 in towers go down; the other goes up) move one level only if the
cell at the stale scratch square (DS 0x23/0x24) on the target level is 0; up
from level 0 surfaces. 4 Passwall: the square ahead (masked, both coordinates
nonzero) must have bit 7 set, and becomes 0. 5 surfaces. 6 Prayer: rnd bit 7
fails, otherwise kills the creature ahead. 7 Magic missile: damage =
(2·PLAYER 0x20 + 0x1E) with carries as the original; a borrow kills. 8 Blink:
x and y = (rnd & 15) | 1, teleport if that cell is 0. 9 and above kill the
creature ahead or fail. A kill zeroes the slot, clears the cell's low nibble
and prints "Killed--Gold+" (rnd & 0x17 | 1) "--Exp.+" (rnd & 7).

**Scratch square.** Attacks, kills, spawns and creature steps write DS
0x23/0x24, and every picture leaves it on the square behind the party; the
ladder spells read that stale value.

**Reference.** 4,000 original handler runs (U2_CAST_REFERENCE) match PLAYER,
cells, MON, RNG, scratch, light, level and printed text, including 206
surface exits. The crawl reference also covers C below ground.

## 27. F)ire, Minax and the ending (owned Upgrade study, 2026-11-09)

**F)ire (0x37C1).** Prints "Fire"; unless the craft tile (DS 0x13) is 0x24
(ship) it adds " what?" and ends without a turn. Otherwise " Direct-" and a
direction (the 0x2562 word: "Fire Direct-East"). The target is the creature
on the adjacent square (slots 31..1); none prints "--Miss" on the same line. Damage is rnd | 0x20 with no hit roll, no paralysis
check and no guard anger, then the A)ttack damage path (0x2E19).

**Fire sounds.** 0x37DE prints " Direct-", 0x37EA calls 0x2562 (the
direction key), and only then 0x37ED calls 0x60AC (the cannon). The F
key and the waiting prompt are silent; a 0x2562 "Pass" leaves through
0x0C30 without the cannon. A miss is 0x3009 "--Miss" (no further
sound); a hit adds 0x60D7 at 0x380E before 0x2E19, and a surviving
Minax adds 0x61A6 there ("She's gone!!!"). Every other direction prompt
(A)ttack 0x2D8F, T)ransact 0x4250, U)nlock 0x44F1, S)teal 0x4125,
O)ffer 0x3E2E) likewise plays nothing before 0x2562 returns.

**Damage path.** If hits < damage the creature dies (terrain restored, loot,
gold and experience as §15); otherwise hits are reduced. A surviving Minax
(cell 0x40) restores her square, moves to the transposed square (new x = old
y, new y = old x) keeping her remembered terrain byte, overwrites that square
with her cell, sets behaviour 0x84 and prints "She's gone!!!".

**Minax in the castle phase.** She starts in MONX03 slot 31 at (60,3) with
255 hits and behaviour 0x84. In town maps every slot's action ends at 0x1240:
if that slot is Minax and both distances (8-bit, absolute) are below 4, she
prints "Minax cries: Die fool!" and the hits' high BCD byte drops by one
(100 hits); a borrow is immediate death.

**Ending (0x74A0).** Slaying Minax restores her square and never returns to
the command loop. It prints through the ordinary text system (0x5203, §28)
into the existing message window: it does not clear the screen, move the
cursor, or change the attribute or margins. A mid-game cursor is already in
rows 20–23 with attribute 0 (cyan on the EGA table; pixel-diff vs DOSBox-X,
2026-11-20), left margin 0 and right margin 40 (DS 0x31 = 0x28). The printed stream (CR = 0x8D) is "Minax is dead!! / All her works
shall die!", then 64 frames, then "You feel a strange force!", the 4096
cells of MAPX30, then the closing lines ("You have saved the universe,
… Found in Ultima ]I[-D ]II[-P!"). Each CR past row 23 scrolls rows 20–23
up, so the poem sits on the bottom lines in the current play-message
attribute (0, cyan on the EGA table) while the 320×160 map viewport
(20×10 tiles) stays above.

Each of the 64 destruction frames writes cell 0x74 at 64 random squares
(x = rnd & 63, then y) and calls the frame-render wait (0x4B02): the same
render poll as plane flight (§22), three BIOS ticks (≈164.8 ms) when U2.CFG
byte 2 is 1. There is no extra wait between the force line, the map load
and the closing lines. The view then becomes the wrapping world renderer
(DS 0x12 = 0xFF) with the rocket tile (DS 0x13 = 0x28), the position starts
at (0,0), and an endless loop advances y by one per frame and x by one when
the new y is a multiple of 4. Each flyover frame uses the same 0x4B02 wait.
Keys are only read for hot keys.

**Reference.** 4,000 original runs (U2_FIRE_REFERENCE): F on ship and other
crafts, A on Minax (teleports and slayings, stopping at 0x74A0) and castle
monster phases with one or two Minax slots; PLAYER, cells, MON, RNG,
boundary, death and printed text match. 200 ending runs
(U2_ENDING_REFERENCE) match the destroyed cells, RNG, first flyover position,
view bytes, margin and all printed text up to the first flyover frame (the
MAPX30 load is skipped in the harness and done by the engine).

**Provisional.** The castle reference uses valid BCD hits only. The monster
picture during destruction is the normal overhead view. Hot keys are honoured
throughout the ending (the original reads them only in the flyover). Glyphs
are still the public-domain 8×8 font, not the BIOS font (§28). Wall-clock
versus DOSBox-X was measured on 20 Nov 2026 (§22): with an empty key
buffer the 64 × 0x4B02 destruction plus the first Earth+poem frame is
10.17 s on cycles=8000 and 10.73 s on the engine (expected 10.546 s).
The F1 message-delay option still classifies destruction as a
text-and-animation wait (so 0% delay runs those frames back to back) and the
flyover as a poll; at the default 100% delay and with turbo off, both use
the original render-poll period.

## 28. Z)tats and the text window (owned Upgrade study, 2026-11-09)

**Text system (0x5203).** Characters are masked to 7 bits. CR (0x0D) sets the
column to the left margin (DS 0x54F) and advances a row; LF advances a row.
Advancing to row 24 scrolls rows 20..23, columns 0..right margin, up one line
(driver 0x33) and stays on row 23. Any other byte is drawn by driver 0x30
with the current attribute (DS 0x23E) at (column, row); the column then
advances, and past the right margin (DS 0x31) it wraps as a CR. The EGA
driver maps attributes 0..7 through its table at offset 0xF9 (cyan, magenta,
white, magenta, red, red, blue, white on the owned copy) and draws the BIOS
ROM font; attribute 7 also inverts the cell. The engine inverts only when
the attribute byte is exactly 7 (black glyphs on the table colour); attribute
15 maps to the same table index but is drawn as white on black. Ending text
keeps the mid-game play-message attribute 0 (cyan), matching DOSBox-X. 0x53EB moves the cursor.

**Play screen (0x52F9 / 0x0A6C).** The 320×200 window is 25 text rows. The
map occupies rows 0–19 (320×160). Rows 20–23 are the message window.
0x52F9, called at the start of the command loop (0x0A6C), also from 0x0E1C,
0x0E7F (death), 0x14D5 and 0x4AC7, temporarily sets the right margin
(DS 0x31) to 0x28 and the cursor column (DS 0x2E) to 0x1E (30). It prints
"H.P.=" on row 20, "Food=" on row 21, "Exp.=" on row 22 and "Gold=" on row
23, each label five characters at columns 30–34, then four packed-BCD
digits (0x53A5 / 0x55B5, always including leading zeros) at columns 35–38.
Hits and Food: if the high BCD byte is 0, 0x55DF sets the attribute
(DS 0x23E) to 7 on the EGA path (DS 0x478 = 0) or 4 on the CGA path
(DS 0x478 = 1), the four digits are printed, then 0x55D9 resets the
attribute to 0. Exp. and Gold always use the current attribute (0 after
Food). Labels and ordinary play text use attribute 0 (colour-table cyan,
11, on the owned EGA copy). Food hundredths are not shown. After the four
lines, the right margin is set to 0x1D (29) so messages stay to the left of the status. 0x5203 increments the column
and then `cmp`s the right margin against it (`jb` wraps). With right =
0x1D, characters occupy columns 0..=29 and wrap on the increment to 30,
so a full line sits flush against the status labels at column 30 (for
example "Killed--Go" immediately followed by "Food="). 0x53EB then moves
the cursor to (0, 23). Scrolls (driver 0x33) use that 0x1D margin, so
columns 30–39 are not scrolled; the engine overlays the status each frame
so the numbers stay current. On maps other than dungeons the loop then prints "Cmd: "
(0x0A7E, string at 0x0A81) at that cursor. The dungeon loop 0x29C0 also
prints "Cmd: " after the same status redraw. A direction prompt continues
on the same line ("Attack--"); there is no new "Cmd: " and no CR until
the command ends. 0x0C33 prints CR (via 0x55F4 → 0x5203) then runs the
phase; a CR from row 23 scrolls rows 20–23, columns 0..0x1D, and stays on
row 23. Ending text still uses attribute 15 and right margin 0x28
(§27). The window title continues to mirror the last lines for
automation.

**Z)tats (0x4768).** Clears the screen, sets left margin 1 and right margin
38, and prints: the name (attribute 2); "A Level", PLAYER 0x20 as BCD, Male
or Female (PLAYER 0x10 = 'M'), race name (0x12 + 0x44), class name (0x11 +
0x48); then labels in attribute 0 with names in attribute 5 and BCD counts in
attribute 6: WEAPON (0x2B + 0x13), Torches (0x2E), ARMOUR (0x2C + 0x1D),
Keys (0x2F), SPELL (0x2D + 0x24), Tools (0x30), the six attributes (names
0x3E..0x43, values 0x15..0x1A), each followed by a cursor move to the next
field's fixed position. Then lists headed in attribute 3: "Weapons:" (owned
counts 0x41..0x49, name + "s-"), "Armour:" (0x61..0x66, "-"), "Spells:"
(0x81..0x89, "s-") and "Items:" (0xA0..0xAF, "s-", except item 3 with "-"),
each entry followed by a space and wrapping at the margin (0x5203
character wrap, so a word may split: "Boo ts"). It waits for a key,
restores the view, and ends at 0x0C33 (CR, then the monster phase).

**Enhanced Ztats (engine addition, not original behaviour).** With the
Character option on (F1 → Interface, off by default, as in Ultima I), Z
(and F6) show a combined, paged screen in place of the original pages:
every original field in that order, plus hits, food, gold, experience,
craft and a plain-words location (the unique place name when one is
known, otherwise the kind of place; the era or planet; a dungeon or
tower level; and the coordinates). The name and the era/coordinates
occupy two lines of the 40-column sheet so a long name is not truncated.
Names come from the same
0x528C table the original uses, so a readied weapon is "Quick Sword", not
an index. Inventory lists wrap between items on the 40×25 grid (no
mid-word 0x5203 splits). Each key goes to the next page and the key on
the last page closes it through 0x0C33, as the original. With the option
off, and during `--screenshot` (which loads `Qol::default()`), Z is
exactly the original Ztats.


**Location names (engine addition, not original behaviour).** The
executable's Enter and "Near a …" strings are only the generic
`-Village`, `-Town`, `-Tower`, `-Castle` and `-Dungeon` (and the era
and planet banners). Unique names are not stored in the EXE or in the
map file header. They were verified from the original settlement maps
by reading the letter tiles that spell the name on the town, village or
castle floor (for example MAPX32 spells `NEW SAN ANTONIO`, MAPX03
spells `SHADOW GUARD`, MAPG93 spells `CASTLE BARATARIA`). Those map
files are not committed; the names below are the documented result.
Possessive spelling follows ordinary English ("Baradin's Town") where
the tiles have no apostrophe (`BARADINS TOWN`). "Village of the
Preppies" is the published manual/Codex name for MAPG41 (the tiles
there are shop signs such as `EAT PREPPIES`, not the village title).

Dungeon and tower names are not lettered on the first-person maps.
They follow the published geography of each entrance on the planet
map, checked against the owned overworlds: the Earth dungeon entrance
is in the far north of the Americas (Greenland) on MAPX20 / MAPX30 /
MAPX40 at (25, 5), and at the north of the single continent on MAPX10
at (31, 8); the tower on MAPX20 is in South America at (24, 40); the
tower on MAPX30 is at (38, 31) in the eastern Mediterranean / Egypt;
Mercury, Jupiter and Pluto each have a single dungeon (and Jupiter a
single tower). Era labels stay the EXE `Anos:` strings for the map
tens digit (§11).

| Map | Name |
|---|---|
| MAPX03 | Shadow Guard |
| MAPX11 | Baradin's Town |
| MAPX15, MAPX25, MAPX35, MAPX45 | Greenland Dungeon |
| MAPX21 | Le Jester |
| MAPX22 | Towne Linda |
| MAPX23, MAPX33 | Lord British's Castle |
| MAPX24 | South America Tower |
| MAPX31 | Port Bonifice |
| MAPX32 | New San Antonio |
| MAPX34 | Egypt Tower |
| MAPX41 | Pirates Harbour |
| MAPG15 | Mercury Dungeon |
| MAPG32 | Towne Mary |
| MAPG41 | Village of the Preppies |
| MAPG44 | Jupiter Tower |
| MAPG45 | Jupiter Dungeon |
| MAPG61 | New Jester |
| MAPG71 | Computer Camp |
| MAPG81 | Tommersville |
| MAPG82 | Towne Makler |
| MAPG85 | Pluto Dungeon |
| MAPG92 | Towne Basko |
| MAPG93 | Castle Barataria |

Wilderness maps, and any map not in the table, keep the generic word
(Wilderness, Village, Town, Castle, Tower, Dungeon).

**Reference.** 1,500 original runs (U2_ZTATS_REFERENCE) with random names,
sexes, races, classes, ready items, counts and inventories (one in eight
fully stocked): every drawn character's column, row, code and attribute
matches in order. No run reached the scroll; the scroll is unit-tested only.

**Font.** The EGA driver writes each character through BIOS int 10h AH=9,
after mapping attributes 0..7 through the 0xF9 table (0x47D). The glyphs
themselves are the IBM 8×8 ROM font (the EGA 8×8 ROM matches the BIOS 8×8
in VileR's pack). That ROM is not in the game files, the EXE, or any
driver on the owned copy, and it is not packaged with the engine (the same
policy as ultima1-engine). Attribute 7 is inverted after the write by XOR
0x0F over the 8×8 cell (0x484), which for table colour 15 is black on
white — the engine's invert of exact attribute 7. If `U2_FONT` points at a
1,024- or 2,048-byte BIOS-style dump, or the user places `FONT8X8`,
`FONT.8X8` or `U2.FNT` in the game folder, the engine loads it at run time
(MSB-left rows, converted to bit-0-left). Otherwise it uses the
public-domain font8x8_basic fallback. `tools/extract_fon_8x8.py` writes a
2,048-byte dump from a Windows FON/FNT for local use; a CC BY-SA 4.0 IBM
BIOS/EGA 8×8 extract may be kept outside this repository. The 320×200 text
screen is scaled into the play window.

## 29. PC-speaker sound (owned Upgrade study, 2026-11-20)

**No driver.** The owned tree has no `SFX.DRV` / `SFXTIMED.DRV`. Every
effect is a near call into speaker routines in `ULTIMAII.EXE` at file
0x5E95..0x61FC (CS:0000 is file 0x200). Those program PIT timer 2 in
mode 3 (command 0xB6 to port 0x43) with a period in BX, write the period
to port 0x42, and turn the speaker on through port 0x61 (OR 3) unless
the mute flag is set.

**Mute (DS:0x54D).** 0 plays; a non-zero value (Ctrl-S XOR 0xFF at
0x517B) skips every effect. The flag starts at 0. Ctrl-S is otherwise
reported as no key.

**Duration.** 0x5ED2 retunes the PIT to BX and delays CX times, each
time counting down DS:0x58C. No store to that word was found; it is in
DS, not the CS image, and is treated as 0, so each tick is one inner
`dec`/`jns` iteration. Durations are converted at a 4.772727 MHz 8088
estimate of 36 cycles per tick (~7.54 µs). Wall-clock vs DOSBox is not
measured. 0x5EED (used only by the unused 0x610D routine) is a tighter
`dec cx` loop and is not reproduced.

**Entry points and measured parameters** (file offsets):

* 0x5E95 beep: period 0x500 (~932 Hz), 0x4000 ticks (~124 ms). Called
  from 0x0C30 (invalid move) and the darkness / torch / gremlin / strong
  magic messages.
* 0x60C7 phrase 0 (table CS:0x5D9B, file 0x5F9B): period 0x4000
  (~73 Hz), 0x0500 ticks. Paralysis (not the Legs/Arms lines) and the
  missing Brass Button line. Phrase indices 1 and 2 exist as data but
  have no callers. A periodic 0x60C7 also fires in the command-wait
  loop (0x0AE3) when DS:0x13 is 0x26 (a plane); the engine plays this once per render-poll period while the command wait is idle.
* 0x5FA9 sweep: AX start, BX end, CX step, DX slice count, BP duration
  (halved for the 0x5ED2 tick count). A step of 0xFFFF is rewritten to
  1 and the sweep starts at the end, downward. Wrappers:
  0x603B (trap), 0x60AC, 0x60D7 (hit / Minax is dead), 0x60F2 (idol,
  ring, field, and four times after a trap), 0x61A6 (HIT!!! follow-up,
  strange force), 0x61C3 (Legs/Arms paralysis, boots/cloak, missile,
  sleep), 0x61E0 (Attack-- and Miss).
* 0x6083 falling tone: period starts at 0x800 and falls by 0x40; ticks
  start at 0x100 and fall by 2, until the period is signed-negative
  (33 slices). Failed casts, no spell, need wand or staff.

**Playback.** The engine expands those parameters into square-wave
tones through SDL audio. It never packages recorded samples. Opening
the device is best-effort: a missing output stays silent. The host maps
the messages and combat results at the measured call sites (a trap
plays 0x603B then 0x60F2 four times; an overworld HIT!!! plays 0x61E0,
0x60D7 and 0x61A6; a dungeon "Hit!" plays 0x60D7 alone; a miss plays
0x61E0 twice). 0x60AC is hooked at the Fire "Direct-" prompt (CS:35ED), at the
planet-only engagement loop (CS:0BB9) after the map render, and at the
same-level dungeon attack (CS:1354) before the armour roll. CS:0BB9
plays 0x60AC once per monster that stepped onto the party (`inc [0x20]`
in the prelude) and 0x60F2 (Protect) on the first `inc [0x21]` hits
(failed armour roll: `al` not signed and `al & 7` ≥ DS:0x62). CS:1354
plays 0x60AC whenever the attacker is on the party's level (after the
type 2/5/7 specials), then on a hit 0x4B26 (driver SOUND), 0x60F2, and
0x4B26 again, before the BCD hit-point subtract. The space-loop
0x5ED2 (CX=1) click at CS:6C4C / 726B is played once per space frame.
The command-wait idle tick at 0x0AE3 plays 0x60C7 (phrase 0) when
DS:0x13 is 0x26 (a plane), once per render-poll period. Theme
selection is taken from the last three bytes of `U2.CFG` (the owned file
names `ALT`). A DOSBox-X pixel-diff of the overworld showed the original
drawing `EGATHEME.ALT/EGATILES` while leaving the game-folder `EGATILES`
untouched on disk, so the engine loads `EGATHEME.{name}/EGATILES` (or
the CGA counterpart) when that folder is present and falls back to the
installed tiles otherwise. When the theme folder also contains `EGACOLOR` (32 bytes), those bytes
replace the display driver's colour table at offset 0xF1 (monster,
text, stars, helm view, and ship). Themed `PIC*.EGA` / CGA picture
files in the same folder are preferred over the game-folder pictures.
The owned ALT theme has only `EGATILES`; the installed 10 and C64
themes include `EGACOLOR` and some pictures. `u2cfg` can also install a
theme into the game folder; that path is not required for the owned ALT set.

**Message-area fixture.** Play-screen messages use rows 20–23, attribute
0, right margin 0x1D (columns 0..=29, flush with status at 30). A unit fixture writes several scrolled lines
(including a longer clue-length sentence) and checks that ink stays in
those rows, every Put uses attribute 0, and scrolls use margin 0x1D. The
status column is overlaid separately. Ending text still uses attribute 15
and margin 0x28 after `ensure_message_window` (§27). Long pub/oracle
clues use this same four-row window.

**Desktop review (20 Nov 2026).** Earlier Xvfb frames (run visual-7bf2e1b)
had an empty 40-pixel band on the play screen; command text was only in
the window title. The play-screen HUD (status, Cmd:, messages, scrolls)
was added after that review. Fresh frames and a contact sheet live
outside the repository. Mid-word Ztats wraps follow 0x5203. No
contemporaneous DOSBox pixel-diff. An IBM 8×8 dump may be selected at
run time via `U2_FONT` or a game-folder file; the default AppImage still
uses the public-domain fallback.

**Enhanced sound effects (engine addition, not original behaviour).** The
original plays exactly eleven effects, the `speaker::Effect` list above:
Beep, Phrase0, Trap, CastFail, Sweep60ac, Hit, Protect, Force, Magic,
Swing and SpaceClick. The engine's Sound setting (F1 → Sound; config
`sfx = "original" | "enhanced" | "mute"`, alias `sound`; `--sound`,
`--sfx`, `--mute`) is Original by default, which is the behaviour
described above, unchanged. Mute silences these effects only; music is a
separate setting. In Enhanced the host keeps the original's call sites,
count and order and swaps each beep for a WAV (`assets/enhanced/sounds`,
one file per event). Mapping, by effect: Beep → `bump` (an "It's dark!"
style message → `error`); Phrase0 → `thud`; Trap → `trap`; CastFail →
`spell_fail`; Sweep60ac → `monster_attack` (`cannon` for F)ire, played
once after the direction is read); Hit → `hit` (`kill` for "Minax is dead!!"); Protect → `hurt`
(`ward` for the Idol, Ring and force field, `minax_cry` for Minax's cry);
Force → `force`; Magic → `magic`; Swing → `attack` (`miss` for the second
swing); SpaceClick → `starfield` (restarts, never queues). The mapping is an
exhaustive `match`, so a new `Effect` cannot compile without one. Events the
original leaves silent get quiet sounds from a pure game-state watcher
(`sfx::Snap` / `sfx::events`): footsteps by terrain and transport
(`step`, `foot_grass`, `foot_forest`, `hooves`, `waves`, `engine`; the
Footsteps option), `door`, `board`, `coin`, `time_door`, `rocket_launch`,
`landing`, `crash`, `plane_takeoff`, `plane_land`, `death`, `victory`, and
from inline EXE messages `hyperwarp` ("Hyperwarp engaged!") and `explosion`.
A beep falls back when its file is missing.

