# Playing Ultima II with ultima2-engine (Linux AppImage)

ultima2-engine reads *Ultima II* (the MS-DOS release) from **your own
copy** of the game: the CD-ROM *Ultima 1-3* collection or the GOG.com
edition. The AppImage contains the engine and SDL2, but **no game
files**.

**Status: early.** This build is a map viewer, not a playable game. It
opens a scrollable preview of the worlds, towns, dungeons and towers in
your copy. Gameplay (movement, combat, time doors, talking, saving) is
not implemented yet.

## 1. Download

Take `ultima2-engine-<version>-x86_64.AppImage` from the
[Releases page](https://github.com/lilgoomba/ultima2-engine/releases) and
make it executable:

```sh
chmod +x ultima2-engine-*-x86_64.AppImage
./ultima2-engine-*-x86_64.AppImage
```

It is built on Ubuntu 22.04 and runs on x86-64 distributions with glibc
2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+, and so on). AppImages
need FUSE 2 (`libfuse2`, called `libfuse2t64` on Ubuntu 24.04). Without it,
run it as `./ultima2-engine-*.AppImage --appimage-extract-and-run` or set
`APPIMAGE_EXTRACT_AND_RUN=1`.

## 2. Point it at your game files

The engine needs these files from your copy (any case of the name):
`ULTIMAII.EXE`, `EGATILES` or `CGATILES`, and at least one map file
(`MAPX00`, `MAPX20`, `MAPG50`, …). The rest (`MONxnn`, `TLKxnn`, `PIC*`,
`PLAYER`, `MONSTERS`) are used when present; copy the whole folder to be
safe. On the CD and in GOG installs they are in a folder called
`ULTIMA2`.

Any one of these works. Without `--game-dir` the places are tried in this
order and the first complete one wins:

1. `--game-dir /path/to/ULTIMA2` on the command line.
2. `$U2_GAME_DIR`.
3. Put the AppImage **in the game folder, or next to the `ULTIMA2`
   folder** (each place is also searched for an `ULTIMA2`/`U2` folder
   inside it).
4. The folder you start it from.
5. `~/.local/share/ultima2-engine/game` (`$XDG_DATA_HOME/ultima2-engine/game`),
   e.g. `mkdir -p ~/.local/share/ultima2-engine/game && cp /path/to/ULTIMA2/* ~/.local/share/ultima2-engine/game/`.

If no place has the files, the engine says which places it tried and which
files each one lacks.

The game folder is only ever read.

## 3. Starting

With game files found, a map preview opens (`MAPX00` if present, otherwise
the first map in the folder). `--map MAPX20` picks another; `[` and `]`
cycle through every map. `--help` lists every option.

From a source checkout you can also run a demo that needs no game files
(`cargo run -p u2view -- --demo`) and a richer viewer (`u2view`) with
`--list-maps`, `--level`, `--full-map` and `--demo`.

## 4. Keys

| Key | What it does |
|---|---|
| Arrow keys | Scroll (Shift: 8 cells) |
| `[` / `]` or PageUp / PageDown | Previous / next map |
| Home | Recentre |
| Esc | Quit |

## 5. What is not here yet

Movement, food, combat, shops, conversation, time travel, space flight
and saving a playable character. Those belong to later milestones; this
one established the file formats, a map viewer and the packaging pipeline.
