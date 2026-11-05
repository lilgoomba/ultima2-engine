# Ultima II (DOS) — data file & format specification

Status: **draft 0.3 (2026-11-05)**. Compiled from public community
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

All multi-byte integers are little-endian (x86) unless stated otherwise.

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
  `EGATILES` and embeds CGA tiles only in `ULTIMAII.EXE`.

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
| `MONXnn` / `MONGnn` | 256 or 384 | Per-map monster table (§7) | size VERIFIED; layout UNKNOWN |
| `TLKXnn` / `TLKGnn` | 256 or 384 | Per-map NPC dialogue (§6) | VERIFIED (original data) [M-talk] |
| `MONSTERS` | 2,176 | Global monster table (§7) | size VERIFIED (2,048 + 128); layout UNKNOWN |
| `PLAYER` | 384 | Save template / last save (§8) | size VERIFIED; name field VERIFIED |
| `PLAYER.U2/PLAYER` | 256 | In-progress save (§8) | size VERIFIED; name field VERIFIED |
| `PLAYER.U2/MAP*` | 4,096 | Snapshots of maps the save has visited | VERIFIED (original data) [M-size]: always the 64×64 core, no trailer |
| `PLAYER.U2/MON*` | 256 | Snapshots of the matching monster tables | VERIFIED (original data) [M-size] |
| `PICCAS`, `PICDNG`, `PICMIN`, `PICOUT`, `PICSPA`, `PICTWN` | 16,384 | CGA full-screen pictures (§9) | VERIFIED (original data) |
| `PICDRA` | 16,512 | Same, plus a 128-byte trailer | VERIFIED (original data) [M-trailer] |
| `PICDNG.EGA`, `PICDRA.EGA`, `PICSPA.EGA` | 64,000 | Upgrade EGA pictures, 320×200 (§9) | VERIFIED (original data) |
| `PICCAS.IDX`, `PICMIN.IDX`, `PICOUT.IDX`, `PICTWN.IDX` | 200 | Companion index for some CGA pictures | size VERIFIED; layout UNKNOWN |
| `EGATHEME.* / EGATILES` | 8,320 | Alternate Upgrade tile sets | size VERIFIED; selection UNKNOWN |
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

Animation (water scroll, town frames, and so on) is UNKNOWN for Ultima II
in this draft; the viewer blits each tile as stored.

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
| 0xA0 | 96 | unused (zeros on the files we checked) |

An empty slot has `cell == 0` and `hits == 0` (coordinates may be stale).
Town files use the same layout for NPCs (guards, shopkeepers, and so on).

**`MONSTERS` (global).** Size VERIFIED (2,048 + optional 128). The bytes
look like packed coordinate pairs, but the record grouping is not yet
established. Layout: **UNKNOWN**. The engine keeps the 2,048-byte core
verbatim.

---

## 8. Player save (`PLAYER`, `PLAYER.U2/`)

The logical record is 256 bytes. `PLAYER` in the game folder is often
384 bytes (256 plus the usual `0x1A` tail); `PLAYER.U2/PLAYER` is 256
bytes. VERIFIED (original data) [M-size][M-trailer].

Offset `0x00` is an ASCIIZ name of at most 16 bytes. VERIFIED (original
data) on `PLAYER.U2/PLAYER`. A fresh `PLAYER` in the game folder may be
all zeros (empty name).

The other documented fields were published as a hex-cheat table [S7]
and checked against the owned in-progress save ([M-save]: the values
are internally consistent, and sex/race/class match the executable's
creation menu). No character's name or scores are stored in this
repository.

| Offset | Type | Field | Status |
|---:|---|---|---|
| 0x00 | ASCIIZ[16] | Name | VERIFIED (original data) |
| 0x10 | u8 `'M'`/`'F'` | Sex | VERIFIED (original data); creation strings in `ULTIMAII.EXE` |
| 0x11 | u8 1..=4 | Race (1 Human, 2 Elf, 3 Dwarf, 4 Hobbit) | VERIFIED (original data) against the creation menu |
| 0x12 | u8 1..=4 | Class (1 Fighter, 2 Cleric, 3 Wizard, 4 Thief) | VERIFIED (original data) |
| 0x13 | u8 | Ready weapon (0 = hands, 1..=9 = dagger..quicksword) | VERIFIED by consistency with owned counts and the EXE name list |
| 0x15 | u8 | Strength | VERIFIED (original data) [S7] |
| 0x16 | u8 | Agility | VERIFIED [S7] |
| 0x17 | u8 | Stamina | VERIFIED [S7] |
| 0x18 | u8 | Charisma | VERIFIED [S7] |
| 0x19 | u8 | Wisdom | VERIFIED [S7] |
| 0x1A | u8 | Intelligence | VERIFIED [S7] |
| 0x1B | u16le | Hits | VERIFIED [S7] |
| 0x1D | u16le | Food | VERIFIED [S7] |
| 0x20 | u16le | Experience | VERIFIED [S7] |
| 0x22 | u16le | Gold | VERIFIED [S7] |
| 0x24 | u8 | X position (0..=63) | VERIFIED (original data): in range, next to the numeric block |
| 0x25 | u8 | Y position (0..=63) | VERIFIED (original data) |
| 0x2C | u8 | Ready armour (0 = skin, 1..=6 = cloth..power) | VERIFIED by consistency with owned counts and the EXE name list |
| 0x2D | u8 | Ready spell (0 = none, 1..=9) | consistent with a fighter (no spells) |
| 0x2E | u8 | Torches | VERIFIED [S7] |
| 0x2F | u8 | Keys | VERIFIED [S7] |
| 0x30 | u8 | Tools | VERIFIED [S7] |
| 0x41 | u8[9] | Weapon counts (dagger .. quicksword) | VERIFIED [S7] |
| 0x5A | u8 | Overworld return X (written when entering a settlement) | VERIFIED from the enter-town code next to `"-Town"` in `ULTIMAII.EXE` (memory offsets 0x00/0x01 copied to 0x5A/0x5B) |
| 0x5B | u8 | Overworld return Y | VERIFIED as above |
| 0x61 | u8[6] | Armour counts (cloth .. power) | VERIFIED [S7] |
| 0x81 | u8[9] | Spell counts (Light .. Kill) | VERIFIED from the Ztats loop in `ULTIMAII.EXE`, which reads spells at DS:[index+0xB6] the same way it reads weapons at DS:[index+0x76] and armour at DS:[index+0x96]. Those memory addresses sit 0x36 above the known file offsets 0x41 and 0x61, so the file table starts at 0xB7 − 0x36 = 0x81. A fighter save has zeros here. |
| 0xA0 | u8[16] | Special items (ring .. tri-lithium) | VERIFIED [S7] |

**UNKNOWN** in the 256-byte record: which planet map the party is on
(the X/Y pair is stored, but not a `MAPXnn` / `MAPGnn` id we have
located). Bytes 0x14, 0x1F, 0x26–0x2B, 0x31–0x40, 0x4A–0x59
(except 0x5A/0x5B), 0x67–0x80, 0x8A–0x9F and 0xB0–0xFF are unused
on a fresh template; a played save may contain leftover scratch
values there. They are preserved on read/write and not interpreted.

`PLAYER.U2/` holds a 256-byte `PLAYER` plus 4,096-byte planet-map
cores and 256-byte `MON*` cores for wilderness maps (ones digit 0).
Town, castle, tower and dungeon files are not written there. The
executable refuses to save except outdoors ("Only outdoors!"). The
engine writes the same directory and never overwrites master files
outside `PLAYER.U2/`.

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

Which picture is shown when (title, town, dungeon, space, ending) is
UNKNOWN pending a study of how `ULTIMAII.EXE` selects them.

---

## 10. Pictures (when they are shown)

Which picture is shown when (title, town, dungeon, space, ending) is
UNKNOWN pending a fuller study of how `ULTIMAII.EXE` selects them.
See §9 for the pixel formats.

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

Shop *prices* are not stored as a 20,32,52 table in the executable
(a search for that word list found none). They are computed from a
Fibonacci scale that public sources document and that matches the
printed maxima: 20, 32, 52, 84, 136, 220, 356, 576 (and 932 for
Kill). Food uses the 52 rung (100 food). The sum of Charisma and
Intelligence (added as 16-bit values in the Upgrade, so they do not
wrap at 255) steps one rung down the scale at 64 and two rungs at
128. Shop type is not a table either: letter tiles next to a
shopkeeper spell WEAPONS, ARMOURY, PUB, TRANSPORT, and so on.
Hotel training prices remain **UNKNOWN**.

**Overworld entry.** Walking onto a settlement tile does not look up
coordinates in the executable (those pairs are not stored as `x,y`
runs). Each planet map has at most one village (tile 5), town (6),
castle (8), tower (7) and dungeon (9). The destination is the same
group and tens digit with ones digit 1, 2, 3, 4 or 5 respectively.
VERIFIED (original data): `MAPX20` has one of each feature and the
files `MAPX21`…`MAPX25` exist; `MAPX00` has a castle and `MAPX03`
exists. Signposts (tile 10) stay on the planet map; time doors are
not stored in the static map files we checked (they appear at run
time). The time-door spawn / destination table is **UNKNOWN**.

---

## 12. Outdoor movement, passability, food and time

Restated from the manual [S8], public command lists, and the
passability implied by the tile types:

* Planet maps wrap (a torus). Walking off the west edge appears on the
  east, and the same for north/south. CONFIRMED (standard behaviour of
  this overworld; `--Invalid move!` is used for blocked tiles, not
  edges).
* On foot, grass, swamp, forest, road, empty ground, letters and
  signposts are walkable. Water, mountains, walls and force fields
  block (`--Invalid move!`). Stepping onto a creature is combat (not
  specified here yet). Stepping onto a horse/ship/plane/rocket is
  boarding (not specified here yet).
* Each turn, including Pass, consumes 1 food while on foot [S8]. When
  food reaches 0 the adventurer starves. Hits reaching 0 is death
  (combat is the usual cause; not specified here yet).
* A blocked step does not consume food or advance the turn.
* The era banner for the current planet is the tens digit of the map
  number, read from the executable (§11).

The engine implements the walk/block/food/wrap rules on planet maps.
Settlement icons are standable; E)nter (on foot) loads the destination
of §11. Town and castle maps do not wrap: walking off the edge returns
to the saved overworld coordinates. Interior movement uses the same
passability as on foot. T)ransact talks to an adjacent NPC (dialogue
from the matching `TLK*` file, picked by that NPC's `MON*` slot index
modulo the number of dialogues) or opens a shop identified by nearby
letter tiles, or heals at a king.

B)oard mounts an adjacent horse, ship, plane or rocket; X-it leaves it
on the cell (a ship can only be left onto adjacent land). A ship sails
on water and does not eat food; a plane flies over everything except a
force field. Attack (the A command, or walking into a creature) uses
the `MON*` slot at that cell: damage is `ready_weapon + strength/8`
(a stand-in — the exact original formula is not yet restated from the
executable). A kill restores the slot's original terrain, then adds
gold and experience proportional to the blow.

Time-door travel is still **UNKNOWN** (the spawn table has not been
located in the executable). Dungeon and tower crawling uses the 16×16
levels of §5, top-down: walls block, ladders change level (or return
to the surface from level 0), G)et turns a chest into floor and adds
gold. A first-person view of those levels is not implemented.

---

## 13. What this milestone does not cover

* Time-door spawn / destination table and era travel.
* First-person dungeon rendering (levels are playable top-down).
* Space travel (H)yper, L)aunch), pub/oracle/hotel extras, stealing,
  and the exact original combat damage formula.
* Sound / PC speaker, display drivers (`ega.drv`, `cga.drv`), and
  Upgrade theme selection beyond noting that `U2.CFG` can name a
  theme folder.
* Which planet map a save belongs to (still **UNKNOWN** inside `PLAYER`).

---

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
