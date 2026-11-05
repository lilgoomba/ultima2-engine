# Changelog

No tagged releases yet; entries are by milestone.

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
