# 0.1.0-beta.1

Beta targets: Linux x86-64 (AppImage, glibc 2.35 or newer) and Windows
x64 (portable ZIP, built by the `Windows portable` GitHub Actions
workflow; Windows 10/11 recommended). This is a prerelease, not a final
release. There is no macOS build; it is not claimed as release-tested.
Beta work should prioritize bug fixes and regressions rather than new
features.

Unlike Ultima I's 0.1.0-beta.1, this tree was never published as an
alpha. Ultima I's `v0.1.0-alpha.1` tag was a prior public prerelease of
that engine, not a prerequisite for a first Ultima II beta. This
repository is public and `v0.1.0-beta.1` is published as a GitHub
prerelease. Its first assets are the Linux AppImage and SHA256SUMS; the
Windows portable ZIP is built by `.github/workflows/windows-portable.yml`
(packaging/windows) and added to a release by the maintainer.

## Try it

- You must supply a legally owned copy of *Ultima II* (the MS-DOS
  port, as sold on the *Ultima 1-3* CD-ROM or by GOG.com). The AppImage
  contains none of those files.
- Back up your existing saves and config before updating. Do not
  overwrite your own game files.
- Linux: make the AppImage executable and run it. See [PLAYING.md](../PLAYING.md)
  for game discovery and normal per-user save/config locations. The
  AppImage may need FUSE, or `--appimage-extract-and-run`, depending
  on the host.
- Windows: extract the entire ZIP to a writable folder, copy your own
  game files into `ULTIMA2`, run `ultima2-engine.exe`. Keep
  `portable.txt`: `config.toml` and `screenshots\` then stay beside the
  exe, independent of the working folder. Saves are written where Ultima
  II has always kept them: `PLAYER.U2` and the F1 save slots beside your
  game files (here `ULTIMA2\`); your original files are never
  overwritten. Existing portable users should preserve `config.toml` and
  the whole `ULTIMA2` folder when updating. No installer or
  administrator access is needed.
- F1 controls the enhancements. Confirm quit is off by default, so
  Escape still quits at once (the original behaviour). God mode stays
  off unless you turn it on (a testing cheat). `--screenshot` stays on
  the original 8×8 glyphs and original video path.
- Report the version, OS, steps to reproduce, settings, and (if useful)
  a description of the affected save. Do not post original game files
  or saves made from the supplied game data. The AppImage filename and the workspace package version record 0.1.0-beta.1.

## Tested and remaining gaps

Automated tests cover game logic, including the opt-in original-trace
reference fixtures when those files are present locally. Twelve packaged
AppImage smokes run under Xvfb. CI does not have original game files
and skips those scenarios. None of this is a comprehensive hardware
matrix.

An official uncheated packaged playthrough produced checkpoints 01–11
(fresh character through a Minax-ready FILE with the Ring, Phaser,
Reflect armour, quest flag, and key items). See
[PLAYTHROUGH.md](PLAYTHROUGH.md) and [RELEASE_READINESS.md](RELEASE_READINESS.md).

On 2026-12-04 (America/Los_Angeles) a packaged AppImage validation
under an isolated XDG, with turbo and 0% message delay and God mode
off, verified:

- A new character created with the cursor-key creator (the only
  creation UI), then Q / quit / relaunch / P with a byte-for-byte
  resume.
- A copy of official checkpoint 11 (hash
  `09ea050341de16de01b405b833a1fadb8e74446bf79dde19aa0f225266a4d3c2`;
  the official FILE was not written) resumed the same way, taxied a
  time door to Pangea, and entered Minax's castle.
- The uncheated fight landed two of the five Phaser blows needed at
  STR 0x99. The playthrough harness then aborted *alive* (a two-tile
  oscillation guard at 441 hits). This is not a completed ending and
  was not treated as an engine bug.

The packaged ending sequence has been reached only with God mode on a
*copy* of that official FILE. The uncheated packaged ending is
therefore still unverified. A full fresh-character-to-Minax grind was
not repeated in the beta cycle; checkpoints 01–11 already record that
path.

### Known limitations

- This is a beta, not a claim of perfect DOS fidelity or zero remaining
  bugs.
- **Ending.** Uncheated packaged ending not completed (see above).
- **Enhanced video.** The optional CC BY-SA pack textures the map and
  the first-person dungeon/tower over the original wireframe, as in
  Ultima I. The space starfield, helm view, and intro / ending pictures
  stay the original art (scaled to the 640×400 frame). CGA driver
  colour tables are not yet applied (SPEC §1). Composite CGA, Tandy,
  VGA and Hercules are not offered. Neighbour-voted wilderness
  backdrops are an Enhanced-only presentation; `--screenshot` stays on
  original tiles.
- **Ztats.** The original Ztats path is the default. A combined, paged
  Character sheet (F1 → Interface, off) is optional and is not a
  fidelity claim. `--screenshot` leaves it off.
- **Space.** The abort Ztats screen and its sound are not reproduced.
  The starfield is drawn from the EGA driver origin and colours.
- **Platforms.** Linux AppImage and Windows x64 portable ZIP. No macOS
  package. The Windows ZIP is built and smoke-tested (version, pack
  found beside the program, missing-files report) by CI, but has not yet
  been played interactively on Windows by the maintainer; none of this is
  a hardware matrix. The executable is unsigned, so SmartScreen or
  unknown-publisher warnings are possible. Non-portable Windows config
  discovery still uses the HOME / XDG policy, which can lack a config
  path when HOME is absent; use the portable ZIP, whose config path does
  not depend on HOME.
- Fresh beta packages are rebuilt from this source; they are not
  themselves a new complete playthrough on every host.
