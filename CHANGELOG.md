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
