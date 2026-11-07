# Changelog

No tagged releases yet; entries are by milestone.

## Save/resume correctness milestone (2026-11-07)

### Fixed and verified against owned Upgrade executable
- PLAYER hits/food/experience/gold are high-pair-first packed decimal, not
  little-endian binary. Inventory amounts are BCD; attributes stay encoded
  for original byte comparisons. Weapon index is at 0x2B, not 0x13.
- Resume the map digits at 0x13/0x14, group at 0xFF and transport at 0xFE;
  missing/invalid worlds fail explicitly instead of falling back to MAPX20.
- Keep the fractional food byte at 0x1F: foot steps 0.19, horse 0.38,
  Space 0.10, overhead P zero. Starvation occurs on subtraction borrow.
- Keep interior return coordinates separate from save bytes. Original
  village/town/castle entry is (31,62), not a heuristic door search.
- Stage and flush save files before per-file replacement; publish PLAYER
  last and preserve DOS filename case. This is not a multi-file transaction.
- Portable absolute paths in the Windows XDG test that broke earlier CI.

### Fidelity clarification
Earlier engine-written binary saves are not safely auto-migratable. See
SPEC §13 for the audit of existing combat, talk, shop, transport and dungeon
stand-ins. No era travel, space, creation, Minax or complete playthrough is
claimed by this milestone. Four untracked local drafts were left untouched.

## 0.1.0 (unreleased)

### Added
- Repository skeleton modelled on ultima1-engine: workspace (`u2-assets`,
  `u2view`, `u2`), development policy, `docs/SPEC.md`, AppImage packaging
  and CI.
- `u2-assets` parsers for tile files, planet/town/dungeon maps, talk
  files, monster-file sizes, the player-save name field, and CGA/EGA
  pictures, with case-insensitive game-folder discovery.
- `u2view`, a scrollable map viewer, including `--demo` with procedural
  placeholder art.
- `u2`, an engine front-end that locates your game files and opens the
  same preview. A playable game is not implemented yet.
- Tests that skip when `U2_GAME_DIR` is unset.
- `PLAYER` field table (stats, hits, food, gold, position, inventory,
  ready items, sex/race/class) and per-map `MON*` parallel arrays.
- Runtime strings and era labels read from the user's `ULTIMAII.EXE`;
  overworld settlement entry mapped by tile type to `MAP*` ones-digits.
- Outdoor movement on planet maps in `u2`: walk, wrap, passability, food
  per turn. `--preview` restores the map viewer.
- Spell counts at `PLAYER` offset 0x81 and a writer for `PLAYER.U2/`
  (256-byte `PLAYER`, outdoor `MAP*`/`MON*` snapshots only).
- Settlement entry (E) with town/castle interiors, T)ransact / TLK talk,
  and shops priced on the published Fibonacci scale.
- Boarding (B) and X-it for horse, ship, plane and rocket.
- Combat against `MON*` slots (A or walk into a creature).
- Dungeon/tower crawling (top-down 16×16 levels, ladders, chests).
- Q saves outdoors to `PLAYER.U2/` and never overwrites master files.
