# ultima2-engine

An open-source re-implementation engine for Origin Systems' *Ultima II:
The Revenge of the Enchantress* (the MS-DOS port, as sold on the
*Ultima 1-3* CD-ROM and by GOG.com). It is written independently in Rust
with SDL2, from a written specification. Linux first.

**0.1.0-beta.1 — a Linux and Windows desktop beta, not a final release.** Play with
your own original DOS game files. No original game files are included
in the repository or the AppImage. This is an independent, unofficial
project, not affiliated with or endorsed by Origin Systems, Electronic
Arts, Richard Garriott, or GOG. Testing scope and known limitations:
[docs/BETA.md](docs/BETA.md). Publication boundaries:
[docs/PUBLICATION-AUDIT.md](docs/PUBLICATION-AUDIT.md). Quality-of-life
roadmap: [docs/ROADMAP.md](docs/ROADMAP.md).

**Downloads:** the [releases page](https://github.com/lilgoomba/ultima2-engine/releases)
has the Linux AppImage and, once the maintainer attaches it, the Windows x64
portable ZIP built by `windows-portable.yml`. Both need your own game files.
Build the Linux AppImage with
`VERSION=0.1.0-beta.1 packaging/build-appimage.sh`.

Today it has:

* `u2-assets`: a library that parses the DOS data formats, verified
  against an original copy:
  * `EGATILES` and `CGATILES` (16×16, 65 tiles)
  * `MAPXnn` / `MAPGnn` planet, town, dungeon and tower maps
  * `TLKXnn` / `TLKGnn` talk files (bit-7 "encryption")
  * `MONxnn` / `MONgnn` (32 parallel slots: position, HP, cell, terrain, behavior, wander deltas) and `MONSTERS` (legacy first-person drawing streams, not combat stats)
  * `PLAYER` / `PLAYER.U2/PLAYER` saves (name, sex/race/class, stats, hits, food, gold, position, inventory)
  * runtime strings, era labels and the Earth time-door table from the user's `ULTIMAII.EXE`
  * `PIC*` CGA screens and the Upgrade's `PIC*.EGA` pictures
  * case-insensitive game-folder discovery
  * a small software renderer
* `u2view`: a scrollable map viewer, either for your own game files
  or for a fully synthetic `--demo` world.
* `u2`: plays outdoor and town maps of your save (arrows or N/S, E to
  enter, Space/P to pass, T to talk or shop, B/X to board, A to attack,
  Q to save outdoors into `PLAYER.U2/`). Resume now uses the recorded world,
  transport and packed-decimal resources. Foot attempts cost 0.19 food (even if blocked); horse/grounded-plane attempts cost0.38,
  Space waits for 0.10 and P passes for free on overhead maps. Earth time doors now rotate every eight outdoor turns, support foot/horse/plane
  travel, and preserve visited map/MON mutations and door phase across Q/resume.
  Step into a door (not E); ships/rockets cannot pass. Overhead A + direction
  attacks, equipment-dependent accuracy/damage, rewards, monster turns,
  status attacks and runtime EXE spawns are now independently trace-verified.
  Enemies act even when you pass. Retail weapons, armour, food, cleric/wizard
  spells and horses now use independently verified T-direction, counter/quadrant
  identification, quotes, BCD prices, payment and wrapping delivery (§17).
  Pub/oracle, king tribute, behavior-indexed NPC dialogue and O offers
  (hotel training and quest rewards) are independently verified in §18.
  Ground boarding/dismount, required-item gates and transport movement are now reference-tested; U opens horizontal doors with owned keys; L plane flight/landing and rocket launch, hyperwarp navigation, off-course/Sun/explosion rules and the landing scan now match end-to-end executions of the original, at the original Upgrade pacing. The title menu, player generation and the death/Alt-key restart flow match executions of the original. Dungeons and towers use the original first-person crawl. C)ast, F)ire
  (ship cannons), Z)tats, Minax and the ending match original executions. R/W/M now select a weapon,
  armour or spell by digit, with verified ownership/attribute rules and saves. This is not a
  complete faithful game. `--preview` is the scrollable map viewer.
* **Engine options (F1), not original behaviour.** As in the Ultima I
  engine, F1 opens an options menu (the game pauses): *Gameplay*: Food use
  (Full, Half, Off) and God mode (a testing cheat, also `--god`); *Speed*:
  Turbo (also F4) and Msg delay; *Sound*: Original, Enhanced or Mute for
  the sound effects (Mute silences the effects only, not the music, which
  has its own row), Footsteps and Music; *Interface*: save slots, the log,
  maps, help, and confirm quit. All text uses a readable unscii-8 font
  (not the IBM font) at 16×16 on a 640×400 composite, in every video
  mode; `--screenshot` keeps the original 8×8 glyphs. Enhanced video
  paints a CC BY-SA art pack over the map and textures the first-person
  dungeons and towers (walls, doors, ladders, chests, a sprite per
  creature) over the original wireframe, as the Ultima I engine does.
  Every default is the original game, none
  is stored in `PLAYER`, and they are kept in
  `~/.config/ultima2-engine/config.toml`. See
  [`docs/ENHANCEMENTS.md`](docs/ENHANCEMENTS.md).
* [`docs/SPEC.md`](docs/SPEC.md): the format spec, with sources. Each
  item is marked as verified against original data, documented publicly,
  in conflict, or unknown.
* [`docs/BETA.md`](docs/BETA.md): 0.1.0-beta.1 scope, how to try the AppImage, and known limitations.
* [`docs/PUBLICATION-AUDIT.md`](docs/PUBLICATION-AUDIT.md): pre-publication review (no original game data, disassembly or IBM font in the repository).
* [`docs/ROADMAP.md`](docs/ROADMAP.md): remaining quality-of-life work.
* [`docs/RELEASE_READINESS.md`](docs/RELEASE_READINESS.md): release gates,
  tested/untested/stand-in inventory and the required uncheated full playthrough.

![demo screenshot (procedural placeholder art, not Origin's)](docs/demo.png)

*The screenshot uses procedurally generated placeholder tiles and a
synthetic map. It contains no original game art.*

## Development policy: spec from reference, independent implementation

This is **not** a strict clean-room project. It works like this:

1. **Reference study stays outside the repository.** Maintainers may study
   a legally owned copy of the original game, both its data files and its
   executables (`ULTIMAII.EXE`, `ultima2.com`). Study methods include
   running it in DOSBox, diffing save files, and disassembling or
   decompiling the executables, but only **for reference**. Disassembly
   listings, decompiled code, memory dumps and raw notes stay on the
   maintainer's machine and are never committed.
2. **Findings become a plain-language spec.** What was learned is restated
   in [`docs/SPEC.md`](docs/SPEC.md) in our own words: layouts, rules,
   and algorithms in prose or pseudocode, plus a few example values. Each
   item says how it was established ("verified against original data",
   public documentation, a conflict between sources, or unknown). Public
   community documentation is cited there as well.
3. **The engine is written fresh from the spec.** No original code is
   translated or pasted in. Do not copy decompiled code or large data
   tables from the executables into the repository. When the engine needs
   such a table (for example destination coordinates or monster stats),
   it will read it at run time from the user's own copy.
4. **No original assets in the repository.** Never commit original game
   files (`ULTIMAII.EXE`, `EGATILES`, `CGATILES`, `MAP*`, `MON*`, `TLK*`,
   `PIC*`, `PLAYER`, `PLAYER.U2/`, `MONSTERS`, `*.drv`, `*.pat`), extracts
   from them, or screenshots that show original art. `.gitignore` blocks
   the usual names as a safety net. Do not use abandonware downloads.
5. **Third-party code is not copied.** Other projects' descriptions may be
   cited; their code may not be copied.
6. **Default tests use synthetic data only.** Inputs are built from the
   spec; no original data is committed. Optional owned-file verification
   runs when `U2_GAME_DIR` is set. Write/resume tests use temporary copies
   only, never save into the owned install.

To run the engine with real data you need your own legally purchased copy.

## Building on Linux

Debian/Ubuntu:

```sh
sudo apt install build-essential pkg-config libsdl2-dev
# Rust toolchain: either the distro package...
sudo apt install cargo rustc          # Debian 13 ships Rust 1.85
# ...or rustup (https://rustup.rs):
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

cargo build --release
cargo test
```

Fedora: `sudo dnf install SDL2-devel gcc pkgconf`.
Arch: `sudo pacman -S sdl2 base-devel`.

The minimum Rust version is 1.75. The project is developed and tested
with 1.85.1.

## Running

### Demo mode (no game files needed)

```sh
cargo run --release -p u2view -- --demo
cargo run --release -p u2view -- --demo --seed 42 --scale 4
```

### With your own copy (CD-ROM or GOG)

From the *Ultima 1-3* CD-ROM, point `--game-dir` at the `ULTIMA2` folder
(the one that contains `ULTIMAII.EXE`, `EGATILES` or `CGATILES`, and the
`MAPXnn` / `MAPGnn` files). For GOG:

1. Install *Ultima 1+2+3* from GOG.
2. Find the Ultima II folder, for example `~/GOG Games/Ultima 1+2+3/Ultima2`
   or the folder where you unpacked the Windows installer with
   `innoextract`.
3. Look for `ULTIMAII.EXE` and `EGATILES` (or `CGATILES`) in that folder.
4. Run the viewer:

```sh
cargo run --release -p u2view -- --game-dir "/path/to/Ultima2"
cargo run --release -p u2view -- --game-dir "/path/to/Ultima2" --map MAPX20
cargo run --release -p u2view -- --game-dir "/path/to/Ultima2" --mode cga
```

`u2view` looks for files case-insensitively, in the folder itself and in
`ULTIMA2/` or `U2` subfolders. It picks the best available tile set:
EGA first, then CGA.

The engine front-end finds the same folder automatically (see
[PLAYING.md](PLAYING.md)):

```sh
cargo run --release -p u2 -- --game-dir "/path/to/Ultima2"
```

### Controls and options

| Key | Action |
|---|---|
| Arrow keys | Scroll 1 cell (hold Shift to scroll 8 cells) |
| `[` / `]` or PageUp / PageDown | Previous / next map |
| `-` / `+` | Previous / next dungeon level (`u2view`) |
| A | Dungeon atlas of all 16 levels (`u2view`) |
| Home | Recentre |
| Esc | Quit |

Options:

* `--scale N`, `--cols N`, `--rows N`
* `--start X,Y`
* `--seed N` (demo only)
* `--mode ega|cga`
* `--map MAPX20` (or any `MAPXnn` / `MAPGnn`)
* `--list-maps` (needs `--game-dir`): prints every map in the folder
* `--level N`: show dungeon/tower level N (0–15) instead of the atlas
* `--screenshot out.png`: renders one frame and exits
* `--full-map out.png`: renders the whole map to one image and exits

Screenshots also work headless:

```sh
SDL_VIDEODRIVER=dummy cargo run -p u2view -- --demo --screenshot docs/demo.png
```

Tests that use your own files are skipped unless you point them at your
install:

```sh
U2_GAME_DIR="/path/to/Ultima2" cargo test --workspace
```

## Packaging (Linux AppImage)

```sh
packaging/build-appimage.sh
```

builds `build/ultima2-engine-<version>-x86_64.AppImage`. Pass
`VERSION=0.1.0-beta.1` for the beta artifact. It contains the `u2`
binary, SDL2 and the enhanced pack, but **no game files**. See
[PLAYING.md](PLAYING.md) and [THIRD_PARTY.md](THIRD_PARTY.md).

## Packaging (Windows portable ZIP)

`.github/workflows/windows-portable.yml` (started by hand, or by pushes to the
`windows-portable` branch) runs the tests on Windows, builds
`packaging/windows/build-portable.ps1`'s portable ZIP (release build with SDL2
linked in, no console window, enhanced assets, licences, a `portable.txt`
marker and an empty `ULTIMA2` folder; no game files), checks its DLL imports,
smoke-tests it from another folder and keeps it as a run artifact. Nothing is
published by that workflow. With `portable.txt` (or `--portable`) the config
and F12 pictures stay beside the program and the game files are looked for only
there; the character is saved in `PLAYER.U2` beside the game files, as always.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE), [CREDITS](CREDITS) and
[THIRD_PARTY.md](THIRD_PARTY.md). Ultima II is copyright Origin
Systems / Electronic Arts; this engine contains none of the original
game's files.
