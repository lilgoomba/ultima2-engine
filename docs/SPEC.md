# Ultima II (DOS) — data file & format specification

Status: **draft 0.1 (2026-11-05)**. Compiled from public community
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
| 5 | (unnamed in the public table) |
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
| 27 | (unnamed) |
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

The record layout inside those cores is not described by the public
pages we consulted ([S4] lists the files without a field table). Bytes
that look like coordinates (values in 0..=63) appear in town files;
many wilderness files are all zeros. Layout: **UNKNOWN**. The engine
keeps the 256- or 2,048-byte core verbatim so a later pass can fill
this in (including, if needed, reading a table from the user's
`ULTIMAII.EXE` at run time).

---

## 8. Player save (`PLAYER`, `PLAYER.U2/`)

The logical record is 256 bytes. `PLAYER` in the game folder is often
384 bytes (256 plus the usual `0x1A` tail); `PLAYER.U2/PLAYER` is 256
bytes. VERIFIED (original data) [M-size][M-trailer].

Offset `0x00` is an ASCIIZ name of at most 16 bytes (the buffer is 16
bytes long). VERIFIED (original data) on `PLAYER.U2/PLAYER`. A
fresh `PLAYER` in the game folder may be all zeros (empty name).

The rest of the 256 bytes (attributes, hits, food, gold, position, map
id, inventory, quest flags, and so on) is **UNKNOWN** in this draft.
Public sources name the file but do not publish a field table [S4].
The engine preserves the raw record so later work can establish the
layout by save diffs ([M-save] style) without embedding any player's
values.

`PLAYER.U2/` also holds 4,096-byte map cores and 256-byte monster
cores for places the save has visited (§2, §4). The engine does not
yet write this directory.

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

## 10. What this milestone does not cover

The following are known to exist but are not specified here yet:

* Movement, food, combat, time doors, and other game rules (hard-coded
  in `ULTIMAII.EXE`; to be restated from observation and, where a table
  is needed, read from the user's executable at run time).
* The mapping from an overworld town/castle/dungeon/sign tile to a
  destination `MapId`.
* Sound / PC speaker, display drivers (`ega.drv`, `cga.drv`), and
  Upgrade theme selection beyond noting that `U2.CFG` can name a
  theme folder.
* Writing saves, or the full `PLAYER` field table.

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
