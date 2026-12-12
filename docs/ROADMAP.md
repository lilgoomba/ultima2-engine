# Quality-of-life roadmap

Engine options (F1) and other non-original helpers already built for
this beta are documented in [ENHANCEMENTS.md](ENHANCEMENTS.md). Defaults
stay on the original game. This page lists remaining work, not a promise
that any item will ship in a given release.

## Display

- Apply CGA driver colour tables (SPEC §1). Composite CGA
  (`cgacomp.drv`, `CGACOMP.PAL`) is also still out: it has no separate
  tiles, and the composite palette has not been measured.
- Tandy, VGA and Hercules are not offered.
- Enhanced video still uses original art for the space starfield, the
  helm view, and intro / ending pictures. Wilderness backdrops use
  neighbour voting; the party sprite was recently kept on the cell the
  first pass already painted, but further Enhanced presentation work may
  continue.
- `--screenshot` remains the original 8×8 / original-tile path.

## Character and information

- Combined Ztats (F1 → Interface → Character) is optional and off by
  default. Further layout or naming work is optional; the original
  Ztats path stays the default.
- Optional world / dungeon Tab maps are off by default.

## Space and ending

- Reproduce the space abort Ztats screen and its sound, if a later
  fidelity pass wants them.
- Complete an uncheated packaged ending (the outstanding release
  gate in [RELEASE_READINESS.md](RELEASE_READINESS.md)): five Phaser
  blows at STR 0x99 without God mode, recorded on the AppImage.

## Platforms

- A portable Windows ZIP, as for ultima1-engine's 0.1.0-beta.1, is
  built by `.github/workflows/windows-portable.yml`. Still to do: play
  it through on a real Windows machine, and code signing.
- A per-user config location on Windows without HOME (%APPDATA%).
- macOS is not a beta target.

## Future ideas (not built)

Items Ultima I offers that do not fit this game stay unoffered (see
ENHANCEMENTS.md): Ultima I space-combat options, docking fees, Attack
gem, and similar. New ideas should stay behind F1, off by default, and
must not change `PLAYER` layout.
