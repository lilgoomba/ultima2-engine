# Pre-publication review (2026-12-04)

This is a practical repository review, not legal advice, a provenance
certificate, or a guarantee that every possible secret or copyright
issue can be detected. No history was rewritten and no branches or
tags were removed. This review does not change repository visibility
and does not publish a GitHub release. (The repository has since been
made public and `v0.1.0-beta.1` published as a prerelease by the
maintainer.)

## Scope

Reviewed the single remote branch tip (`main`) and all 104 commits
reachable from it at documentation time (HEAD was `d556fa3` plus the
local beta-prep commits), including 775 unique blobs and 229 historical
paths.

- Inventoried every historical path and binary type. No original
  `ULTIMAII.EXE`, `ultima2.com`, `EGATILES`, `CGATILES`, `MAPX*` /
  `MAPG*`, `TLK*`, `MON*`, `PLAYER`, `PIC*` or other original game-file
  paths were found in Git objects. (`crates/u2-assets/src/monsters.rs`
  is engine source, not a `MONSTERS` data file.)
- Compared blob SHA-256 hashes against the owned reference game-file
  set (139 files under the local Ultima II install and its parent). No
  exact matches. Hash comparison cannot detect every transformed asset.
- Pattern-scanned historical paths for executable/ROM/font dumps and
  common decompiler names. No disassembly listings, decompiled
  executable text, IBM BIOS / VGA ROM font dumps, or credential files
  were identified. This was not a dedicated forensic or
  exhaustive entropy-based secret audit.
- Binary assets in history are the enhanced pack (PNG tiles and
  synthesized WAV effects under `assets/enhanced/`), the project icon,
  the synthetic `docs/demo.png`, and `crates/u2-assets/fonts/unscii-8-subset.hex`.
  Enhanced art is original project work (reused ultima1-engine pack
  tiles plus new Ultima II tiles), licensed CC BY-SA 4.0. Visual review
  of the pack does not independently prove authorship, but no obvious
  original-game screenshot or extracted original artwork was identified.
- The readable message font is an unchanged printable-ASCII subset of
  Viznut's unscii-8 (public domain / CC-0), not the GPL Unifont-derived
  unscii variants and not the IBM BIOS font. `--screenshot` uses a
  public-domain 8×8 fallback (`font8x8_basic.h` by Daniel Hepper, after
  Marcel Sondaar) or a user-supplied dump loaded at run time from the
  game folder / `U2_FONT`. `tools/extract_fon_8x8.py` can write such a
  dump locally from a Windows FON; those IBM glyphs are not in this
  repository and must not be committed.
- Reviewed the project GPL-3.0-or-later license, enhanced-pack CC BY-SA
  4.0 attribution, font provenance, and Cargo dependency license
  metadata. See [CREDITS](../CREDITS), [THIRD_PARTY.md](../THIRD_PARTY.md),
  [LICENSE](../LICENSE), and `assets/enhanced/LICENSE`.
- A packaged AppImage built with `VERSION=0.1.0-beta.1` is inspected at
  promotion time for original game-like files; none are expected, and
  none should be present. The AppImage ships the engine, bundled SDL2,
  and the enhanced pack only.

## Publication boundaries

Original game and reference-study files remain outside the repository.
Read game tables and text from the user's copy; do not commit extracted
data, listings, ROM fonts, or original-art screenshots. Licensed
dependencies and build tooling are separate (see
[THIRD_PARTY.md](../THIRD_PARTY.md)).

The code was developed from reference study and a written behaviour
spec; it is **not** claimed to be a strict clean-room project. Short
behavioural examples in specs and tests, trademarked names, and
independently drawn art do not constitute a legal clearance
determination. Report a concern privately to the repository owner
before posting suspected secret values or game data.

macOS is not a beta target. The Windows portable ZIP (added after this
review, `packaging/windows/build-portable.ps1`) packages the engine
executable, the same `assets/enhanced` pack, the licences and READMEs, an
empty `ULTIMA2` folder and, if the build links it dynamically, the
Microsoft Visual C++ runtime DLLs; the script refuses to package any
file named like Ultima II game data. Inspect each built ZIP the same way
as the AppImage before publishing it. No alpha tag is required or
created here.
