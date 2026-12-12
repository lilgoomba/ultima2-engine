# Changelog

## windows-portable (unreleased)

### Added
- Portable Windows x86-64 ZIP (`packaging/windows`, Actions workflow
  `windows-portable.yml`, as in ultima1-engine): extract anywhere, put
  your own game files in `ULTIMA2`, run `ultima2-engine.exe`; no
  installer or admin rights.
- Portable mode (`portable.txt` beside the program, or `--portable`):
  `config.toml` and F12 `screenshots\` beside the program, its own
  `assets/enhanced`, game files looked for only there (or in `ULTIMA2`),
  as with `U2_GAME_DIR` and `--game-dir`. Without the marker every path
  is unchanged. Saves stay with the game files (`PLAYER.U2`). `--portable`
  now keeps `config.toml` directly beside the program or AppImage (it was
  `ultima2-engine/config.toml`).
- `u2/windows-gui` Cargo feature (used by the ZIP only): no console
  window; start-up errors show in a message box.
- `--version`; AppImage and ZIP carry `BUILD-INFO.txt`. The release
  workflow checks both against Cargo.toml and the commit.
- F12 pictures use the C library's local time (no `date` program) and
  `%USERPROFILE%\Pictures` when HOME is not set.

## 0.1.0-beta.1

First Linux x86-64 beta of ultima2-engine. This is a prerelease, not a
final release. Beta work should focus on bugs and regressions.

- Faithful outdoor, town, castle, dungeon/tower, space, combat, shops,
  services, transport, time doors, character generation, death/restart,
  Ztats, Ready/Wear/Magic, Cast, Fire, Minax and ending logic as
  documented in docs/SPEC.md and verified against original traces
  where those fixtures exist.
- Engine options (F1), readable unscii-8 text, Enhanced video/sound
  packs, and original music, all off-default except save slots (on).
  Shop and Ready/Wear lists show this character's price and the
  agility or strength needed to ready a weapon or armour.
- Linux AppImage only. Your own Ultima II files are required; none
  are distributed. See docs/BETA.md and docs/PUBLICATION-AUDIT.md.

Testing scope and caveats: see docs/BETA.md. Historical milestone
entries below.


## Shop and Ready lists show use requirements (2026-12-02)

### Added (engine options, not original behaviour)
- Weapons and armour in shop catalogs, and in the Ready and Wear
  lists, now show the agility or strength needed to use the item
  (the original `8 × index` raw-byte check, written as e.g. Agi 29
  or Str 21). Items this character cannot currently ready are marked
  with a `*` (and a dimmer colour). Prices stay on the shop list.
  Buying an unusable item is still allowed, as in the original.
  Magic-ready and spell shops have no per-item use check. `--screenshot`
  is unchanged.

## Shop lists show this character's prices (2026-12-02)

### Added (engine options, not original behaviour)
- Weapons, armour, cleric and wizard shop catalogs now show the gold
  this character would be charged next to each item, right-aligned as
  e.g. 123g. The figure uses the verified shop formula (charisma,
  intelligence, and shop-specific ranks) and always matches the Y/N
  quote. The pub list shows the drink price the same way. Tip, hotel
  attribute, food and horse prompts have no extra list (food and horse
  already quote a price). `--screenshot` is unchanged.

## Ready and Wear lists stay on screen (2026-12-02)

### Fixed (engine options, not original behaviour)
- Ready weapon, Wear armour, Magic-ready, shop catalogs, and short Pub /
  hotel menus no longer dump a run-on list into the four-line message
  band, where it wrapped mid-word and scrolled the first items off the
  screen. In normal play a compact list opens over the map: only 0 and
  the items you own (or the shop's offered stock), one per line, with a
  highlight on the current choice. Digit keys and Esc still finish the
  command as they always did; Up/Down, PgUp/PgDn and Enter move or
  confirm the highlight. When the list is longer than the window it
  scrolls and shows "^ more" / "v more". The message wrapper now breaks
  at spaces and commas, not mid-word. `--screenshot` is unchanged.

## Message log line scrolling (2026-11-29)

### Changed (engine options, not original behaviour)
- The message log (Interface, off by default) now scrolls one line with
  Up/Down, like Ultima I, in addition to PgUp/PgDn (a page) and
  Home/End. Key remapping (F1 Controls) and Msg delay (F1 Gameplay)
  were already present, with original defaults. Off and `--screenshot`
  are unchanged.

## Quick-save writes its own slot (2026-11-29)

### Changed (engine options, not original behaviour)
- F5 and F2 saves to slots 2–5, Quick or Auto now write only that folder.
  They no longer update the official `PLAYER.U2` first. Q and F2 slot 1
  still write the live Q save, as before. An opt-in Auto-save (F1 →
  Gameplay, off by default) writes `PLAYER.U2-auto` after a time door or
  a landing from space, and just before a rocket launch. F9 and F2 load
  still copy the chosen slot over `PLAYER.U2` and reload. `--screenshot`
  and Qol defaults are unchanged.

## Unique Ztats location names (2026-11-29)

### Added (engine options, not original behaviour)
- The combined Ztats sheet (Character on) now shows each map's unique
  name — New San Antonio, Towne Linda, Shadow Guard, and so on — instead
  of the generic Town / Castle / Dungeon / Tower / Village labels. The
  name and the era or planet plus coordinates occupy two lines so a long
  title still fits the 40-column sheet. Names were verified from the
  original settlement letter tiles and the published geography of
  dungeon and tower entrances (SPEC §28). Off and `--screenshot` are
  unchanged. Original map files are not committed.

## Enhanced dungeon visibility (2026-11-29)

### Fixed (engine options, not original behaviour)
- The Enhanced first-person view no longer draws a creature standing one
  step ahead. The original's picture at distance 1 is empty, and Enhanced
  now matches that. A chest in a corridor is also no longer allowed to
  grow so tall that it hides farther chests (or other objects) the
  wireframe still outlines. CGA / EGA and `--screenshot` were already the
  original lines.

## Combined Ztats character sheet (2026-11-28)

### Added (engine options, not original behaviour)
- The Character option (F1 → Interface, off by default, as in Ultima I)
  now folds the engine character sheet into Ztats instead of a separate
  F6 page. With the option on, Z shows one combined, paged screen: every
  original Ztats field in its original order, plus hits, food, gold,
  experience, craft, and the location in plain words (era or planet, the
  kind of place, and dungeon/tower level). Readied weapon, armour and
  spell are the names from the game, not raw indices. Lines fit the 40×25
  grid with the readable font and wrap between items, never mid-word.
  Each key turns the page; the last page closes it as original Ztats does.
  F6 opens the same sheet (and turns or closes its pages). Off, and under
  `--screenshot`, Z is exactly the original Ztats and F6 does nothing.
  The old one-page F6 sheet, which wrapped mid-word ("Wizar" / "d"), is
  gone.

## Enhanced dungeons and towers (2026-11-28)

### Added (engine options, not original behaviour)
- Enhanced video now textures the first-person dungeon and tower view
  like Ultima I's Enhanced dungeon, over the original wireframe's own
  geometry (SPEC §25): stone walls, oak doors, floor and ceiling, ladders
  up and down with their ceiling / floor holes, chests, distance shading,
  and a sprite per creature type (orc, ghost, carrion creeper, viper,
  gremlin, daemon, balron). Towers get a sandstone / plank / beam theme
  and a brass-fitted door. Art in `assets/enhanced/dungeon` (manifest
  `[dungeon.*]`, `[tower.*]`, `[dmon.1]`..`[dmon.7]`): U1 pack art reused
  for walls, door, floor, ceiling, ladder, holes, chest and six
  creatures; the ghost and the tower theme are new
  (`tools/gen_enhanced_dungeon.py`), CC BY-SA 4.0. Enhanced also shows a
  creature one step ahead, which the original leaves undrawn. CGA / EGA
  and `--screenshot` keep the original wireframe unchanged. There is no
  new option; it follows the Video setting.

## Ship cannon sound timing (2026-11-28)

### Fixed (original behaviour)
- F)ire played the cannon sound twice: once when F was pressed and again
  after the direction. The original (0x37C1) calls 0x60AC only after
  0x2562 has read the direction, so the F key and the "Fire Direct-"
  prompt are now silent and the cannon plays once with the shot, in
  Original and Enhanced sound. A hit now also plays 0x60D7 (and 0x61A6
  when Minax flees), as the original does; a "Pass" timeout plays no
  cannon. No direction prompt (Attack, Transact, Unlock, Steal, Offer)
  plays a sound while it waits. SPEC §27.

## Enhanced guard tile (2026-11-28)

### Changed (engine options, not original behaviour)
- The Enhanced-pack guard (tile 24, `assets/enhanced/world/guard.png`) is
  redrawn as an armored soldier: a steel nasal helm, chain and plate with
  a crimson tabard and gold cross, gauntlets, greaves, and a halberd. The
  previous grey-bearded villager in a blue tunic is replaced. The sprite
  is 32×32 with a transparent background, CC BY-SA 4.0, in the pack's
  style, and is distinct from the fighter (brown hair, blue tunic, sword
  and shield, no helm). Tile 24 is only used for guards and has a single
  frame, so no other NPC mapping changed. `--screenshot` still uses the
  original tiles.

## Readable unscii-8 text in every video mode (2026-11-28)

### Changed (engine options, not original behaviour; the default look changes)
- The public-domain unscii-8 readable font is used for all text in all
  video modes (CGA, EGA, Enhanced): the play message band and status
  column, F1, F2/F3/F6/PgUp/Tab overlays, prompts, shops, Ztats,
  character creation, intro and title slides, and ending text. Full-screen
  text is a 40×25 grid at 16×16 on a 640×400 composite (CGA/EGA graphics
  are nearest-neighbour scaled underneath and keep their palettes; CGA
  text is folded onto the 4-colour CGA palette). The message band still
  has a quiet panel, padding and word-wrap; no gameplay text is dropped.
  `--screenshot` is the exception and stays on the original 8×8 glyphs
  for reference comparison.


## Readable messages follow Enhanced video (2026-11-28)

### Changed (engine options, not original behaviour)
- The F1 → Interface → Message text row is removed. The readable message
  panel (public-domain unscii-8 at 16×16 on the 640×400 composite) is
  used automatically when Video is Enhanced. CGA and EGA always use the
  original 8×8 band. `--screenshot` stays original. A leftover
  `message_text` / `msg_text` config key is accepted and ignored, and is
  dropped the next time the file is saved.


## Playtest fixes and readable messages (2026-11-28)

### Fixed (original behaviour)
- The title-picture (`PICDRA`, the Ultima II / dragon screen) now waits
  the same 96 BIOS ticks (~5.27 s) as the Origin and Part ][ slides.
  The earlier engine treated only a negligible busy loop as its delay,
  so the picture flashed in one host frame. SPEC §10.
- Direction prompts (Transact, Attack, Fire, Offer, Steal, Unlock)
  echo North/South/East/West from the shared 0x2562 helper. (Board has no
  direction prompt; walk onto the craft and press B.) Finishing a
  talk or shop no longer prints "Pass", and Transact/Offer start the
  reply on a new line (the original prompt is "Transact-", not
  "Transact-direction?"). Attack is "Attack--{dir}--HIT!!!" / "--Miss";
  Fire is "Fire Direct-{dir}" plus the outcome. A silent end-of-command
  (0x0C33) is used when the original does not print Pass.
- Enhanced tiles: a ship cell always sits on water, including when the
  party is standing on an unboarded ship (the player sprite had been
  using a neighbour-grass backdrop). Time doors still use their saved
  ground tile.

### Added (engine options, not original behaviour; every default is the original)
- F1 → Interface → Message text: Original (default, pixel-identical;
  `--screenshot` stays Original) or Readable (public-domain unscii-8 at
  16×16 on the 640×400 composite, more spacing, a quiet panel, word-wrap
  at spaces; same four message rows and status column). Config
  `message_text` (alias `msg_text`).


## Enhanced sound effects (2026-11-28)

### Added (engine options, not original behaviour; every default is the original)
- One F1 → Sound row cycling Original, Enhanced and Mute (config `sfx`, the
  old `sound` key still reads; `--sound original|enhanced|mute`, `--sfx`,
  `--mute`). Original is the default and is unchanged. Mute silences the
  sound effects only; the music stays its own setting.
- Enhanced sounds: a 36-file synthesized WAV pack (`assets/enhanced/sounds`,
  CC BY-SA 4.0; 23 reused from ultima1-engine, 13 new from
  `tools/gen_enhanced_sounds.py`). Every one of the original's eleven beeps
  has a matching sound; footsteps, doors, boarding, gold, time doors, rocket
  launch, hyperwarp, landing, crash, explosion, plane take-off and landing,
  death and victory are added. Footsteps option; `--sound-demo <dir>`.
- Tests for the mapping (exhaustive, every effect and file), the config round
  trip and default, the options row, the mixer and the modes.

### Fixed
- The music mixer let beeps overlap; they queue one after another again,
  as the original's (and the pre-music engine's) did.

## Engine options: F1 menu, food use, God mode, turbo, message delay (2026-11-20)

### Added (engine options, not original behaviour; every default is the original)
- F1 options menu modelled on the Ultima I engine's, drawn as the original
  40x25 text screen, with the game paused; pages Gameplay and Speed; R/O
  reset; changes saved at once to `~/.config/ultima2-engine/config.toml`
  (never to `PLAYER`; unknown lines kept; screenshot runs ignore it).
- Food use: Full, Half (exact, with a half-hundredth carry), Off.
- God mode (also `--god`): Hits never fall; combat, traps and starvation
  never kill; landed blows kill. Same random draws; story deaths kept.
- Turbo (also F4): every modal timed wait 4x shorter.
- Msg delay: text-and-animation waits at 100/50/25/0 per cent.
- docs/ENHANCEMENTS.md; unit tests for the Half accumulator, God mode,
  the config round trip and the defaults.

## C)ast, F)ire, Z)tats, Minax and the ending (2026-11-09)

### Added, verified against original executions of the owned Upgrade
- C)ast: wand/staff and count checks, overhead failure, and every spell
  below ground (light, ladders via the stale scratch square, passwall,
  surface, prayer, magic missile, blink, kill); 4,000 handler runs.
- F)ire: ship-only cannons, adjacent target, rnd | 0x20 damage, shared kill
  path; A)ttack and F)ire on Minax (transposed teleport, "She's gone!!!");
  Minax's "Die fool!" in the castle phase; 4,000 runs.
- The ending: 64 destruction frames, MAPX30, the closing text and the
  endless rocket flyover; 200 runs to the first flyover frame.
- Z)tats: the full character screen through a model of the text system
  (margins, wrap, scroll); 1,500 runs, every character and attribute.

### Provisional
- Z)tats glyphs come from the public-domain font8x8_basic; ending text is
  shown in the window title.

## Item commands milestone (2026-11-09)

### Added, verified against original executions of the owned Upgrade
- G)et: sword/shield items overhead (random weapon 1–7 or armour 1–3, or
  Empty!, the cell becomes grass) and the dungeon chest rule (gold formula,
  weapon/armour by level parity, Tri-lithium on level 15).
- S)teal: direction prompt, counter-then-shopkeeper test, thief bonus roll,
  alarm on one fail in eight, food/armour/weapons by town type and quadrant.
- V)iew with a Magical Helm: the whole 64×64 map through the owned
  `ega.drv` colour table (1,024 driver plots compared), any key returns.
- U)nlock now uses the original strings and also works below ground with
  the original linear door address.
- I)gnite, N)egate time (coin, 20-turn freeze), H, J, Y)ell echo.
- 7,600 original handler executions compared (PLAYER, cells, monster
  arrays, generator, printed text, key reads, driver calls);
  `U2_ITEMS_REFERENCE`, `U2_VIEW_DRIVER_REFERENCE` and
  `tools/playtest_items.py`.

### Changed
- N and S no longer walk north/south, and W/E are no longer direction
  aliases at prompts: in the original letters are commands and only arrow
  keys give directions.

## Character generation and death milestone (2026-11-09)

### Added, verified against original executions of the owned Upgrade
- Start-up title menu (P/C), "No character exists" and "Character exists"
  prompts with the summary line, and the full Player Generation screen: point
  pool, two-digit entry, bell restart, sex/race/type bonuses with BCD
  arithmetic, raw name entry (12 characters, backspace quirk), Satisfactory
  Y/N, the original start record and the reset of all saved worlds.
- 4,000 original executions (122,918 key reads) match screen cells and
  colours before every read, the PLAYER record and the written file.
- Original death routine on every death path: hits, food, experience and gold
  zeroed, "<name> is dead!", keys ignored, nothing saved (500 executions).
- Alt-R / Alt-M / Alt-X hot keys, Ctrl-S consumed, Ctrl-Left/Right speed word
  in PLAYER 0x3E/0x3F, and the 0x00FF default at game start.
- `tools/playtest_creation.py` packaged SDL smoke; `U2_GENERATION_REFERENCE`
  and `U2_DEATH_REFERENCE` fixture tests.

### Changed
- The engine now opens on the title menu; existing smokes press P.
- Combat, starvation and movement deaths no longer use invented messages.

## Rocket/space milestone (2026-11-09)

### Added, verified against original executions of the owned Upgrade
- Rocket L: Tri-lithium gate and burn, departure bookkeeping, 256-frame launch
  warp with the original starfield generator, off-course rule (packed fuel low
  bits), orbit lookup from runtime EXE coordinate arrays, Sun and armour aborts
  (back at the launch spot, not death), view keys, H with three digits and the
  32+256-frame warp, landing request/denial, Earth (map X40) and planet worlds
  from the visited-world cache or files, landing scan with grass-or-death.
- Save/resume of planet state, G-group worlds and rocket bookkeeping.
- Original pacing (SPEC §22): U2.CFG clock option; plane/scan polls every three
  BIOS ticks (key interrupts), one-tick space frames. Replaces the 100 ms
  host stand-in.
- `tools/playtest_space.py` packaged SDL smoke; `U2_SPACE_REFERENCE` fixture test.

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
