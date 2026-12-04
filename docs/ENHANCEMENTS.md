# Engine options (enhancements, not original behaviour)

Everything on this page is an **engine option**, not part of Origin's
*Ultima II*. The options follow the design of the Ultima I engine
(`lilgoomba/ultima1-engine`, its options menu, `qol.rs` settings and
`config.toml`), written independently for this engine.

The rules are the same as there:

* **Every default is the original game.** With all options at their
  defaults the engine shows the same screens, keeps the same timing,
  draws the same random numbers and writes the same `PLAYER` bytes as
  without them. The reference fixtures and smoke tests run at the
  defaults and pass unchanged. Two documented exceptions, matching the
  Ultima I engine's policy as closely as this game allows:
  **save slots are on** (they only add F2 / F5 / F9; Q and P are
  unchanged), and **confirm quit is off** (unlike Ultima I) so Esc and
  the window close still quit at once, as the original did.
* **None is saved in the game.** Options live in the engine's own config
  file. Q still writes the original 0x100-byte `PLAYER` record in the
  original format; nothing about an option is ever stored there. Extra
  save slots are sibling folders next to `PLAYER.U2`, never bytes inside
  the record, and are not created until you use F2 or F5.
* **Only keys the original never reads.** F1, F4 and Alt+Enter are always
  taken by the engine. When save slots are on (the default), F2, F5 and
  F9 are too. F3, F6 (when Character is on), F12, PgUp and Tab are taken only when that aid is
  turned on. The original reads no function key; Alt+Enter is not one of
  its Alt-R / Alt-M / Alt-X hot keys, so no command or prompt is affected.

## The options menu (F1)

F1 opens the menu almost anywhere: on the title and generation screens,
outdoors, in towns, below ground, in shops and prompts, during plane flight,
space, the landing scan, the ending, after death. (While the party sleeps
below ground the original reads no keys; the few asleep turns run first and
the key is read when they wake.) F1 and F4 are taken by the engine and never
reach the game's key buffer. It is drawn as the original's own 40×25 text screen
(the screen Z)tats uses, in the driver's text colours), so the look stays
the original's.

* **The game is paused** while it is open: no key reaches the game, no turn
  passes, no monster moves, no flight poll or space frame runs. Timed waits
  (plane polls, space frames, the landing scan, the ending, water at the
  Cmd: prompt) resume with the time they had left. The same pause applies
  to the other engine screens (help, slots, maps, and so on). Losing the
  window's focus also pauses play until a key, as in the Ultima I engine;
  that is windowing behaviour, not an F1 row.
* **Pages** (tabs): `1 Video`, `2 Sound`, `3 Gameplay`, `4 Controls`,
  `5 Interface`. Tab, PgDn or `]` turns to the next page; PgUp or `[` the
  previous; `1`–`5` jump to a page.
* **Rows**: Up/Down choose a row; Left/Right or Space change its value; the
  line under the rows says what the chosen setting does. On the Keys row,
  Enter or Space opens the rebinding screen.
* **R** puts the shown page back to the original game, **O** every page
  (save slots stay on, confirm quit stays off, matching the defaults).
* **F1, Enter or Esc** close it and resume the game.
* Every change is applied at once and saved at once.

| Page | Row | Values (default first) | Config key |
|---|---|---|---|
| Video | Video | **EGA**, CGA, Enhanced | `video = "cga" \| "ega" \| "enhanced"` |
| Video | Fullscreen | **Off (Alt+Enter)**, On (Alt+Enter) | `fullscreen = false \| true` |
| Video | Scaling | **Whole pixels**, Fill window, Stretch | `scaling = "whole" \| "fill" \| "stretch"` |
| Video | Aspect | **Square**, 4:3 | `aspect = "square" \| "4:3"` |
| Video | Smoothing | **Off**, Linear, Pixel art | `smoothing = "off" \| "linear" \| "pixel-art"` |
| Video | CRT | **Off**, On | `crt = false \| true` |
| Video | Vehicle turn | **On**, Off | `vehicle_facing = true \| false` (alias `vehicle_turn`) |
| Sound | Sound | **Original**, Enhanced, Mute | `sfx = "original" \| "enhanced" \| "mute"` (alias `sound`) |
| Sound | Master vol | **100%**, 75, 50, 25, Mute | `master_volume = 100 \| 75 \| 50 \| 25 \| 0` |
| Sound | Effects vol | **100%**, 75, 50, 25, Mute | `sfx_volume = 100 \| 75 \| 50 \| 25 \| 0` |
| Sound | Footsteps | **On** (heard in Enhanced sound only), Off | `footsteps = true \| false` |
| Sound | Music | **Off**, On | `music = false \| true` |
| Sound | Music volume | 10% … **50%** … 100% (steps of 10) | `music_volume = 10 \| 20 \| … \| 100` |
| Gameplay | Turbo | **Off (F4)**, On (F4) | `turbo = false \| true` |
| Gameplay | Msg delay | **Original**, 50%, 25%, None | `message_delay = 100 \| 50 \| 25 \| 0` |
| Gameplay | Space speed | **Original**, Fast | `fast_space = false \| true` |
| Gameplay | Auto-save | **Off**, On (doors/space) | `auto_save = false \| true` |
| Gameplay | Food use | **Full**, Half, Off | `food_use = "original" \| "half" \| "off"` |
| Gameplay | Thief steals | **On**, Off | `thief_steal = true \| false` (alias `thieves_steal`) |
| Controls | Arrow repeat | **Off**, On | `arrow_repeat = false \| true` (alias `repeat`) |
| Controls | Repeat delay | **250 ms**, 400, 600, 800 | `repeat_delay = 250 \| 400 \| 600 \| 800` |
| Controls | Repeat rate | **Original**, 4/s, 8/s, 12/s, 16/s | `repeat_rate = 0 \| 4 \| 8 \| 12 \| 16` |
| Controls | Gamepad | **Off**, On | `gamepad = false \| true` |
| Controls | Keys | Enter to edit | `key_<action> = "…"` when remapped |
| Controls | God mode | **Off**, On | `god_mode = false \| true` |
| Interface | Save slots | **On (F2/F5/F9)**, Off | `save_slots = true \| false` (alias `slots`) |
| Interface | Message log | **Off**, On (PgUp) | `message_log = false \| true` (alias `log`) |
| Interface | Dungeon map | **Off**, On (Tab) | `automap = false \| true` |
| Interface | World map | **Off**, On (Tab) | `minimap = false \| true` |
| Interface | Character | **Off**, On (Z, F6) | `character_screen = false \| true` (alias `charsheet`) |
| Interface | Help | **Off**, On (F3) | `help_screen = false \| true` (alias `help`) |
| Interface | Hints | **Off**, On | `hints = false \| true` |
| Interface | Confirm quit | **Off**, On | `confirm_quit = false \| true` |

F4 toggles Turbo from anywhere, without opening the menu, and saves it.
Alt+Enter toggles Fullscreen the same way (borderless desktop). The window
is resizable; its last place and size are stored as
`window = "x,y,width,height"`. `--mode` / `--video cga|ega|enhanced` choose the
display for one run (Enhanced is the pack drawn over EGA), `--scale N` is the starting window multiplier (default
3, a 960×600 window), `--fullscreen` turns fullscreen on for one run,
`--smoothing off|linear|pixel-art` chooses smoothing for one run (as Ultima I;
`--smoothing off` leaves the file's choice), `--crt` turns the CRT filter
on for one run, and `--sound original|enhanced|mute` (alias `--sfx`) / `--mute` set the sound effects (`--sound-demo <dir>` writes the sounds and a review reel).
`--tiles original|enhanced` and `--enhanced` are aliases for `--video`,
`--pack <dir>` points at a pack with `manifest.toml`, and
`--screenshot` ignores the config file and `--smoothing` / `--crt` /
`--sound` / `--tiles` / `--video enhanced` so a rendered frame stays original (unsmoothed
nearest-neighbour pixels, no CRT filter, no enhanced pack).

### Video, scaling, fullscreen, CRT and Vehicle turn (Video)

The logical framebuffer stays 320×200, as the original's screen.

* **Video**: cycles **EGA** (default when `EGATILES` is present), **CGA**,
  and **Enhanced**, as Ultima I (this copy has no Tandy tiles). **EGA**
  uses the 16-colour Upgrade tiles and `PIC*.EGA` pictures. **CGA** uses
  `CGATILES` and the CGA `PIC*` files, even when an EGA picture exists
  for the same stem. A mode whose tile file is missing is skipped.
  **Enhanced** (also `--video enhanced`, `--tiles enhanced`, `--enhanced`,
  or `video = "enhanced"`) paints a 32×32 CC-BY-SA art pack over a 2×
  copy of the EGA 320×200 frame: terrain, towns, vehicles, monsters,
  NPCs and the time door. Shop-sign letters, the letter-I door, empty
  cells and the unused 65th tile stay the original, scaled up
  nearest-neighbour. Transparent pack sprites sit on the real map terrain
  when the engine knows it (MON under-tiles, an active time door's saved
  cell). Ships and sea monsters always sit on water, even if an old save
  stored grass under a coastal frigate or the craft has no MON slot.
  Land vehicles (horse, plane, rocket) and land creatures sit on land:
  the recorded under-tile, else neighbouring grass, forest, road or
  floor — never water, even on a coastal strip where most neighbours are
  sea. The party sprite is drawn over the cell the first pass already
  painted, so standing on a town, castle, dungeon, tower, signpost or
  parked craft keeps that picture instead of replacing it with a
  neighbour-voted backdrop. Town NPCs prefer floor or
  road over a neighbouring wall. Water still advances on the original
  0x4B02 clock, selecting the pack's four water frames. The first-person
  dungeon and tower view is textured over the original wireframe's own
  geometry, the way Ultima I's Enhanced dungeon is: stone walls, oak
  doors, floor and ceiling, ladders with their ceiling / floor holes and
  chests, darkened with distance (0.95 × 0.78 per step), and a sprite for
  each creature type (orc, ghost, carrion creeper, viper, gremlin, daemon,
  balron; the original draws one picture for all of them). Towers use a
  sandstone, plank and beam theme. A creature one step ahead, which the
  original leaves undrawn, is left undrawn here too. Chests in a row stay
  visible at every depth the wireframe shows: a near chest is not allowed
  to cover a farther one. Traps stay invisible. With the torch
  out the view stays black, and any piece the pack lacks keeps the
  original lines. The space starfield, the helm view, and intro / ending
  pictures stay the original art, 2× so they share the 640×400 frame.
  The bundled pack lives in `assets/enhanced` (and
  `usr/share/ultima2-engine/enhanced` in the AppImage); `--pack <dir>`
  selects another folder with `manifest.toml`. If the pack is missing,
  Enhanced is not offered and the display stays EGA. `--screenshot`
  always uses original EGA or CGA tiles (no pack, no CRT, no smoothing, no vehicle turning)
  and the original 8×8 glyphs. In normal play, every video mode presents
  text with [unscii-8](http://viznut.fi/unscii/) (public domain, Viznut;
  not the IBM BIOS / VGA ROM font, which is not in this repository) at
  16×16 on a 640×400 composite: menus, overlays, intro and title slides,
  character creation, Ztats, shops, prompts, and the play-screen message
  band (which also has a quiet panel, padding, and word-wrap at spaces
  and commas). Ready, Wear, Magic-ready, shop catalogs, and short Pub /
  hotel menus open as a compact list over the map: one owned or offered
  item per line, a highlight cursor, the original digit keys, and
  "^ more" / "v more" when the list is longer than the window. Shop
  catalogs (and the pub drink) show this character's price for each
  item, right-aligned, matching the Y/N quote. Weapons and armour
  lists (shops, Ready, and Wear) also show the agility or strength
  needed to ready the item and mark anything this character cannot
  use with a `*`. Buying an unusable item is still allowed.
  `--screenshot` keeps the original run-on prompt in the message band.
  Full-screen
  text is a 40×25 grid that fills 640×400 exactly, so no line is dropped
  or overflows. CGA and EGA graphics are nearest-neighbour scaled
  underneath and keep their palettes; CGA text is folded onto the
  4-colour CGA palette. A leftover `message_text` / `msg_text` config
  key is accepted and ignored, and is dropped the next time the file is
  saved. A leftover `classic_creator` key (from when typed character
  creation was optional) is ignored the same way.
  `tiles = "enhanced"` remains an alias when reading a config file; the
  written key is `video = "enhanced"`. R on this row turns Enhanced off
  but keeps CGA or EGA; O restores EGA. Credit and licence:
  `assets/enhanced/LICENSE` and `CREDITS` (CC BY-SA 4.0; reused
  ultima1-engine pack art plus new Ultima II tiles). Tandy, VGA and
  Hercules are not offered (see SPEC §1). Composite CGA (`cgacomp.drv`,
  `CGACOMP.PAL`) is also left out: it has no separate tiles, and the
  composite palette has not been measured. Changing EGA/CGA reloads the
  tiles and intro pictures at once. CGA driver colour tables are not yet
  applied (SPEC §1).
* **Fullscreen** (also Alt+Enter): borderless desktop fullscreen. Leaving
  it restores the windowed place and size.
* **Scaling**, as Ultima I, plus Stretch: **Whole pixels** (default)
  letterboxes to a whole multiple of the picture so every pixel is the same
  size; **Fill window** uses as much of the window as the shape allows;
  **Stretch** fills the window and may change the shape. Resizing and
  leaving fullscreen keep the picture letterboxed (except Stretch).
* **Aspect**: **Square** is the original 8:5 (320×200) pixels. **4:3**
  draws that picture in a 4:3 rectangle (320×200 shown as 320×240), the
  usual CRT aspect correction. Off by default.
* **Smoothing**, as Ultima I: **Off** (default) is nearest-neighbour
  stretch, so the original pixels stay hard squares. **Linear** uses the
  graphics card's bilinear filter (`SDL_RENDER_SCALE_QUALITY` = 1).
  **Pixel art** runs a Scale2x / EPX pass until the picture is at least
  1280 wide (twice for the 320-wide screen), then bilinear for any
  remaining stretch. The window fit (Whole, Fill or Stretch, and 4:3) is
  computed on the unsmoothed 320×200 (or 320×240) size, so every scaling
  and aspect mode, fullscreen, resizing, EGA and CGA all take the same
  path. Changing the row recreates the textures so the new filter applies
  at once.
* **CRT**: an optional scanline-and-glow filter applied after smoothing,
  off by default (also `--crt`). It is not anti-aliasing. `--screenshot`
  never applies it; F12 captures the window as it looks, filter included
  if the option is on.
* **Vehicle turn** (on, as in Ultima I): horse, ship (frigate) and plane
  face the way they last moved sideways. A move or a blocked try west
  faces them left, east faces them right, north and south keep the
  facing. The pictures are mirrored; no new art. The enhanced horse and
  frigate are drawn facing right, the enhanced plane facing left; the
  original EGA/CGA horse faces left, and those pictures follow the same
  rule. The rocket is upright and never turns, nor does the player on
  foot, monsters or terrain under a vehicle. A new game, a loaded save
  with no sidecar, and boarding a craft that the map parked face right.
  X-iting parks the craft with its facing, kept by map cell, so B on it
  again faces the same way. The facing is kept in a `facing` text file
  inside the save folder (`PLAYER.U2` or a slot), never in the 256-byte
  `PLAYER` record (lines `facing left` and `parked_left MAPX20 12 34`).
  A folder without that file faces everything right. Unlike Ultima I
  (enhanced video only), this also applies to CGA and EGA. Off is the
  original single picture. `--screenshot` never mirrors.

R on the Video page turns Enhanced off, and resets fullscreen, scaling, aspect,
smoothing, CRT and Vehicle turn to their defaults, but keeps CGA or EGA (as Ultima I). O also
puts the display back to EGA when those tiles are present.

## What each option does

### Sound, master volume and effects volume (Sound)

The original's PC-speaker beeps, already played asynchronously so they
never freeze the game.

* **Sound** — one row cycling **Original** (default), **Enhanced**,
  **Mute** (the config key is `sfx`; the older `sound` still reads).
  **Original** plays the measured PC-speaker tones, byte for byte as
  before. **Enhanced** plays the sound pack (`assets/enhanced/sounds`, found
  next to the tile pack or via `--pack`; the beeps return for any
  sound the pack lacks, or when no pack is found). **Mute** silences the
  sound *effects* only, separately from the original's Ctrl-S toggle (which
  still works when Sound is Original or Enhanced); the **music is its own
  setting** (Music below) and is not affected by Mute. The values `on`, `beeps` and
  `speaker` read as Original and `off`, `silent` and `none` as Mute.
  `--screenshot` ignores the setting and stays Original.
* **Footsteps**: **On** (default). In Enhanced sound only, plays steps
  (grass, forest, town and dungeon floors, hooves on a horse, waves on a
  ship, an engine on a plane on the ground) and doors. It has no effect in
  Original or Mute, where those moves stay silent as in the game.
* **Master vol** and **Effects vol**: 100% (default), 75, 50, 25 or Mute
  (0). The two percentages multiply. A coarser ladder than Ultima I's
  10% steps, covering the same 0–100 range.
* **Music** (also `--music`): **Off** (default). When On, the engine
  plays its own area music as a separate layer over the original beeps.
  Mute silences the music as well as the beeps; Ctrl-S still only
  toggles the beeps. Music is ignored by `--screenshot`, is never
  written into a save, and is mixed on the audio callback so turbo and
  other speed settings do not change its tempo. Changing area
  crossfades over about a second; time-door, victory and death stings
  play once and then yield to the next area (or to silence). The
  options menu (F1) and a lost window focus pause it. `--music-demo
  <path>` writes each track and a short medley as WAV and exits
  (no game files needed).
* **Music volume**: 10% to 100% in steps of 10 (default 50%), as in
  Ultima I. Off is the Music row, not a 0% step. The effective loudness
  is master × music volume.

The compositions are original to this engine (CC BY-SA 4.0); the
chiptune synthesizer is ported from ultima1-engine (GPL-3.0-or-later).
See CREDITS for titles, keys and which game states they follow. None of
the scores copy Origin's or later Ultima soundtracks, and none reuse
the Ultima I engine's melodies.

### Turbo, Msg delay, Space speed, Food use and Thief steals (Gameplay)

* **Turbo** (also F4): every timed wait is four times shorter, as in
  Ultima I. In this engine the timed waits are the modal loops' pacing
  (SPEC §22): plane-flight polls, the landing scan, space frames
  (including the launch and hyperwarp passages), the ending's frames,
  water at the Cmd: prompt, and the asleep-below-ground turns. Walking,
  commands and dungeon moves already happen at once in the original
  Upgrade (its calibrated delays are zero), so they are unaffected. Game
  logic, the order of every poll and frame, and the random sequence are
  untouched: only the wall-clock time between them changes.
* **Msg delay**, as Ultima I's message delay: the text-and-animation
  waits run at 50%, 25% or no delay. Here those are the waits that only
  show text or an animation and read no key: the launch and hyperwarp
  passages in space, the ending's destruction text, and the
  asleep-below-ground turns. At **None** they run back to back (up to 32
  frames per host pass). Polls that read keys (flying, steering, the
  landing scan, the flyover) keep the Turbo pacing only.
* **Space speed**: **Original** (default) uses the measured space-frame
  waits. **Fast** halves those waits (after Turbo), for flight and
  combat in space. Ground, dungeons and the ending are unchanged.
* **Auto-save** (off): after a time door, after a landing from space, and
  just before a rocket launch, the engine writes `PLAYER.U2-auto`. The
  official Q save is not touched. Load it from F2 (A). Requires being
  outdoors and alive, as Q does.
* **Food use**: a rule change, as in Ultima I.
  * **Full**: the original's costs (SPEC §12): 0.19 a step on foot, 0.38
    on a horse or a grounded plane, 0.10 a Space wait, 0.10 a dungeon
    turn, P free.
  * **Half**: every cost the food clock charges is halved exactly. The
    engine adds the charge to a carry of half-hundredths, pays half and
    keeps the odd half-hundredth for the next charge, so walking costs
    0.09, 0.10, 0.09, 0.10, ... and any number of charges costs exactly
    half the original (rounded down by at most 0.005 at any moment).
    Food therefore lasts twice as long. The carry is engine state only,
    starting at zero each run; it is never written to `PLAYER`. Below
    ground the 0.10 turn halves to exactly 0.05.
  * **Off**: the food clock never eats. Food still changes the other
    ways the game changes it: buying it, stealing it, and (when Thief
    steals is On) gremlins eating it below ground.

Starvation works as in the original in Full and Half: death comes on a
charge that cannot be paid (a subtraction borrow), not when the display
reaches zero.

* **Thief steals** (on): the original behaviour. An overhead thief
  (tile 0xFC) that steps onto the party may take one random Ztats item,
  and a dungeon or tower gremlin that rolls its special may eat 100
  food (and can starve the party). **Off** leaves the same attack and
  turn flow, including the same random draws, but takes nothing and
  prints no steal message. A gremlin's special still replaces its
  normal blow, so it does not fall through to a hit. The player's S)teal
  command, a ghost blowing out the torch, and strong magic sleep are
  unchanged. Ultima I has no equivalent option; this is the sensible
  skip of the theft only.

### Arrow repeat, gamepad, keys and God mode (Controls)

* **Arrow repeat**: off by default, so held arrows do nothing extra
  (SDL's own key-repeat is not used for walking). On, a held arrow (or
  pad direction) starts repeating after **Repeat delay** (250, 400, 600
  or 800 ms; default 250) at **Repeat rate**: **Original** (0, one step
  per pass of the play loop, the Upgrade's pace) or 4 / 8 / 12 / 16
  steps a second.
* **Gamepad**: off by default. On, an SDL game controller's d-pad and
  face buttons are turned into the same keys the keyboard already
  sends (arrows, Enter, Esc, and the usual letters).
* **Keys**: Enter opens a list of the 22 movement and command actions.
  Choose a row and press the new key. Defaults are the original's
  letters and arrows (E is Enter, W is Wear, and so on). A remapped
  letter is stolen from any other action that had it. F1–F12, Alt-R /
  Alt-M / Alt-X, Alt+Enter and Ctrl-S cannot be bound. Remaps are stored
  in the config as `key_<action> = "…"`, never in `PLAYER`.
* **God mode** (also `--god`): a clearly labelled **testing cheat**, off
  by default, never stored in the save, matching the Ultima I engine's
  God mode ("Hits stay up; your hits kill at once").
  * **Hits never fall** from combat, terrain or traps: overhead monster
    blows and specials, swamp and force fields, monster blows below
    ground. A monster phase that would have killed the party is undone
    (death's zeroing of hits, food, gold and experience is given back).
  * **Starvation never kills**: a charge that cannot be paid empties the
    larder (food 0.00) and play goes on. Food is still eaten at the rate
    the Food use option says, as in Ultima I.
  * **A dungeon trap** without tools does not kill.
  * **A blow that lands kills**: A)ttack overhead and below ground,
    F)ire from a ship. That includes Minax, who dies to the first blow
    that lands instead of fleeing. Misses still miss (the hit roll is
    unchanged), and every random draw happens exactly as without God
    mode; kills still give their normal rewards.
  * **Unchanged**, as in Ultima I: monsters still move and attack (they
    just do no harm), and story deaths still end the game: a crash
    landing, the rocket exploding, the Sun, open space. Thieves still
    steal and gremlins still eat food unless Thief steals is Off.

### Save slots, the log, maps, character, help, hints and confirm quit (Interface)

* **Save slots** (on by default, like Ultima I): F2 opens a picker for
  five slots, a quick slot and an auto slot. F5 writes the current
  outdoor state to the quick slot only (`PLAYER.U2-quick`); F9 copies
  that folder back over the live `PLAYER.U2` and reloads. Saving slot
  2–5, Quick or Auto from F2 also writes only that folder — the official
  Q save is not overwritten. Slot 1 is the official in-progress
  `PLAYER.U2` directory Q already writes (outdoors only). Slots 2–5, the
  quick slot and the auto slot are sibling folders (`PLAYER.U2-slot2` …
  `PLAYER.U2-slot5`, `PLAYER.U2-quick`, `PLAYER.U2-auto`) next to it in
  the game directory. Nothing is written into the PLAYER record, and the
  root template `PLAYER` file is not touched. The
  picker will not delete slot 1. Q and P themselves are unchanged.
* **Message log** (off): PgUp shows recent message-window lines; the
  game is paused. PgUp/PgDn move a page, Up/Down a line, Home/End the
  ends. Esc or Enter resumes.
* **Dungeon map** (off): Tab below ground shows the levels you have
  already seen on this run (not a full reveal). Esc or Tab resumes.
* **World map** (off): Tab outdoors or in a town shows a mini-map of
  the cells you have already seen on this run, with your position
  marked. Esc or Tab resumes. The two Tab maps share the key: the
  dungeon map in a crawl, the world map otherwise.
* **Character** (off): Z (Ztats) shows one combined, paged screen: every
  original Ztats field in order (name, level, sex, race, class, the readied
  weapon, armour and spell by name, torches, keys, tools, the six
  attributes, and the Weapons / Armour / Spells / Items lists) plus hits,
  food, gold, experience, craft, and the location in plain words, using
  each map's unique name when one is known (for example "Greenland
  Dungeon" / "2112 A.D. L0 at 5,5", or "Towne Mary" / "Mars at 12,8").
  Lines wrap between items, never mid-word, on the 40×25 grid with the
  readable font. Each key turns the page; the last page closes it the way
  original Ztats does (0x0C33, one phase). F6 opens the same sheet and
  also turns or closes pages. Off: Z is exactly the original Ztats, and
  F6 does nothing. `--screenshot` leaves the option off.
* **Help** (off): F3 is a command reference, including the engine keys.
  Esc or F3 resumes.
* **Hints** (off): a short reminder is appended in the message window
  when a command is waiting for a direction.
* **Confirm quit** (off, unlike Ultima I): when on, Esc or closing the
  window asks "Quit the game? Y / N" and pauses until you answer. Off,
  they quit at once, as the original did.

F12 (always available) writes a PNG of the window under
`$XDG_PICTURES_HOME/ultima2-engine`, else `~/Pictures/ultima2-engine`.
That is a picture of what is on the screen (filters included). It is
not the `--screenshot` flag, which stays original.

## The config file

`$XDG_CONFIG_HOME/ultima2-engine/config.toml`, else
`~/.config/ultima2-engine/config.toml`, created the first time an option is
changed. Like Ultima I's:

* plain `key = value` lines, quotes optional, `#` comments;
* each key is written only when it differs from the engine default, so a
  file at the defaults holds only its two header comments (save slots
  being on is the default, so it is not written);
* comments, unknown keys and tables are kept and written back unchanged;
  an unusable line is reported on the terminal and skipped, never fatal;
* written through a temporary file and renamed.

Example:

```toml
# ultima2-engine options, written by the in-game options menu (F1).
# None of these are original game behaviour; all defaults are the original.
turbo = true   # every timed wait 4x shorter (also F4)
food_use = "half"   # original | half | off
crt = true   # scanlines after smoothing (also --crt)
sfx = "mute"   # original | enhanced | mute (alias sound)
```

`--screenshot` runs never read or write the file, so a rendered frame is
always the original's. `--god` turns God mode on for the run.
`--mode` / `--video`, `--fullscreen`, `--smoothing`, `--crt`, `--tiles`,
`--enhanced`, `--pack`, `--sound` / `--sfx`, `--mute` and `--music` apply for the run; a later F1 or Alt+Enter change is saved
as usual. `--smoothing off` does not override a file that already has
Linear or Pixel art (as Ultima I). `--screenshot` ignores the config,
including music, CRT and Enhanced tiles.

## Differences from the Ultima I engine

* Video, fullscreen, scaling, smoothing and CRT follow Ultima I's
  Video page and config keys (`video`, `fullscreen`, `scaling`, `smoothing`,
  `crt`, `window`, `--scale`, `--fullscreen`, `--smoothing`,
  `--tiles`, `--pack`, `--crt`, Alt+Enter, Whole / Fill, Off / Linear /
  Pixel art). Enhanced is folded into the Video-mode cycle
  (`video = "cga" | "ega" | "enhanced"`), as in Ultima I; there is no
  Tandy tile file and no vehicle-facing frames. `tiles = "enhanced"`,
  `--tiles` and `--enhanced` remain aliases. This engine also offers Stretch
  and a 4:3 aspect row, which Ultima I does not. Enhanced textures the
  first-person dungeon and towers as Ultima I does; the space starfield
  and pictures stay original.
* Sound, volumes, music, space speed, arrow repeat, gamepad, key rebinding,
  save slots, the message log, both maps, the character sheet, help,
  hints and confirm quit follow the same F1 pages and hot keys as
  Ultima I, with the confirm-quit default left off so Esc stays
  immediate. Master and effects volume use five steps (0 / 25 / 50 /
  75 / 100) instead of Ultima I's 10% steps. Music volume uses the same
  10% ladder as Ultima I (default 50%, Off is the Music toggle). The
  chiptune synthesizer, renderer and player are ported from Ultima I;
  the scores are new Ultima II compositions (era overworlds, a galactic
  wilderness, a time-door sting, Minax's lair). This engine also offers
  `--music` to turn music on for one run; `--music-demo` writes WAV
  samples, as Ultima I's flag does.
* Ultima I draws its menu as the shop window over the map; Ultima II has no
  such box, so the menu uses Ultima II's full text screen (the Z)tats screen).
* The Food use values read "Full, Half, Off" (Ultima I: "Original, Half,
  Off"); the config values are the same words as Ultima I's.
* Ultima I's Half keeps every other whole food unit its clock eats; Ultima
  II's costs are in hundredths (0.19, 0.38, 0.10), so Half halves each
  charge with a half-hundredth carry instead. Both are exactly half.
* Ultima I's message delay scales the pauses after messages. The Ultima II
  Upgrade has no such pauses (its calibrated delays are zero, SPEC §22), so
  the option scales the text-and-animation waits listed above.
* Ultima I options that do not fit this game are not offered (they are
  not stubs):
  * **Vehicle turn** — Ultima I only, and only with its enhanced video
    pack (vehicles face the way they last moved).
  * **CPU timing** — Ultima I replaces processor-bound waits so a
    speaker effect no longer freezes the game. This engine already
    queues beeps asynchronously, so the option would do nothing.
  * **Confirm** (a gold threshold before selling or dropping) — Ultima
    I's inventory sell/drop. Ultima II shops already confirm a quoted
    price with Y; there is no drop-by-value inventory command.
  * **Message pauses** — Ultima I waits for a key after a signpost or
    the princess-rescue text. Ultima II signposts and services already
    have their own key and phase flow; there is no princess rescue.
  * **Docking fees** — Ultima I's 500-coin space-station refuel. Ultima
    II burns Tri-lithium and has no station dock.
  * **Attack gem** — Ultima I's optional alternative to G in Mondain's
    lair. Ultima II has no equivalent gem command.
  * **The Space page** (Steady aim, Enemy speed, Hit box, Space map,
    Kill counter, Ace need) — Ultima I first-person fighters and the
    Space Ace award. Ultima II space is a 2D starfield with hyperwarp.

## Original music

The engine can play its own area music as a layer on top of the
original beeps (F1 → Sound → Music, or `--music`). It is off by
default, ignored by `--screenshot`, and is not stored in PLAYER.

Tracks follow the game's state: the title and generation screens; each
Earth era's overworld (Pangea, 1423 B.C., 1990 A.D., Aftermath, Time
of Legends); galactic wilderness; towns; castles; towers and dungeons;
space; a time-door sting when an era is crossed; Minax's lair (MAPX03);
a victory sting and an ending processional; and a death sting. See
CREDITS for titles. Music is independent of the Sound setting: Mute
silences the effects only, and Music has its own row.

## Enhanced sound effects

F1 → Sound → **Enhanced** (or `--sound enhanced`) replaces each of the
original's eleven PC-speaker effects with a matching sound, in the same
order and count so the timing is the game's, and adds quiet sounds for
events the original leaves silent. Like Ultima I's pack it is
asset-based: one 22050 Hz mono WAV per event in `assets/enhanced/sounds`
(CC BY-SA 4.0; see `assets/enhanced/sounds/CREDITS`), 23 reused from the
ultima1-engine pack and 13 new ones made by `tools/gen_enhanced_sounds.py`
(numpy, deterministic). The sounds that replace a beep are levelled to 0.8
of its loudness; the ones for silent events are quiet. Master and effects
volume apply to Original and Enhanced alike. Nothing is played in
`--screenshot` runs, which stay Original.

| Event (original effect) | Enhanced sound |
|---|---|
| Invalid move! (Beep) | `bump` |
| It's dark!, burnt-out torch, gremlin, pass (Beep) | `error` |
| Paralysed, missing Brass Button, plane idle tick (Phrase0) | `thud` |
| ARGH! A trap! (Trap) | `trap` |
| A spell fails (CastFail) | `spell_fail` |
| A monster swings at you (Sweep60ac) | `monster_attack` |
| A ship fires (Sweep60ac after Fire) | `cannon` |
| Your blow lands (Hit) | `hit` (`kill` for Minax is dead!!) |
| You take damage (Protect) | `hurt` |
| The Idol, Ring or force field saves you (Protect) | `ward` (`minax_cry` for Minax cries out) |
| Heavy blow, strange force (Force) | `force` |
| Magic that works (Magic) | `magic` |
| You swing (Swing) | `attack` (`miss` for the second swing) |
| Each star-field frame (SpaceClick) | `starfield` (restarts, never queues) |
| Steps (silent) | `step` (towns, dungeons), `foot_grass`, `foot_forest`, `hooves`, `waves`, `engine` |
| A door (silent) | `door` |
| Boarding a horse, ship, plane or rocket (silent) | `board` |
| Gold changes hands (silent) | `coin` |
| A time door (silent) | `time_door` |
| Rocket launch / Hyperwarp engaged! / landing / crash / explosion (silent) | `rocket_launch` / `hyperwarp` / `landing` / `crash` / `explosion` |
| Plane take-off / landing (silent) | `plane_takeoff` / `plane_land` |
| You die / Minax is slain (silent) | `death` / `victory` |

`--sound-demo <dir>` writes every sound, each original effect, and an
Original-then-Enhanced review reel.
