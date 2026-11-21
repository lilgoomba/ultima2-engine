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
  defaults and pass unchanged.
* **None is saved in the game.** Options live in the engine's own config
  file. Q still writes the original 0x100-byte `PLAYER` record in the
  original format; nothing about an option is ever stored there.
* **Only keys the original never reads.** F1, F4 and Alt+Enter. The original
  reads no function key; Alt+Enter is not one of its Alt-R / Alt-M / Alt-X
  hot keys, so no command or prompt is affected.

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
  (plane polls, space frames, the landing scan, the ending) resume with
  the time they had left.
* **Pages** (tabs): `1 Video`, `2 Gameplay` and `3 Speed`. Tab, PgDn or `]`
  turns to the next page; PgUp or `[` the previous; `1`, `2` and `3` jump to a page.
* **Rows**: Up/Down choose a row; Left/Right or Space change its value; the
  line under the rows says what the chosen setting does.
* **R** puts the shown page back to the original game, **O** every page.
* **F1, Enter or Esc** close it and resume the game.
* Every change is applied at once and saved at once.

| Page | Row | Values (default first) | Config key |
|---|---|---|---|
| Video | Video | **EGA**, CGA | `video = "ega" \| "cga"` |
| Video | Fullscreen | **Off (Alt+Enter)**, On (Alt+Enter) | `fullscreen = false \| true` |
| Video | Scaling | **Whole pixels**, Fill window, Stretch | `scaling = "whole" \| "fill" \| "stretch"` |
| Video | Aspect | **Square**, 4:3 | `aspect = "square" \| "4:3"` |
| Video | Smoothing | **Off**, Linear, Pixel art | `smoothing = "off" \| "linear" \| "pixel-art"` |
| Gameplay | Food use | **Full**, Half, Off | `food_use = "original" \| "half" \| "off"` |
| Gameplay | God mode | **Off**, On | `god_mode = false \| true` |
| Speed | Turbo | **Off (F4)**, On (F4) | `turbo = false \| true` |
| Speed | Msg delay | **Original**, 50%, 25%, None | `message_delay = 100 \| 50 \| 25 \| 0` |

F4 toggles Turbo from anywhere, without opening the menu, and saves it.
Alt+Enter toggles Fullscreen the same way (borderless desktop). The window
is resizable; its last place and size are stored as
`window = "x,y,width,height"`. `--mode` / `--video ega|cga` choose the
display for one run, `--scale N` is the starting window multiplier (default
3, a 960×600 window), `--fullscreen` turns fullscreen on for one run, and
`--smoothing off|linear|pixel-art` chooses smoothing for one run (as Ultima I;
`--smoothing off` leaves the file's choice). `--screenshot` ignores the
config file and `--smoothing` so a rendered frame stays original (unsmoothed
nearest-neighbour pixels).

### Video, scaling and fullscreen (Video)

The logical framebuffer stays 320×200, as the original's screen.

* **Video**: **EGA** (default when `EGATILES` is present) uses the 16-colour
  Upgrade tiles and `PIC*.EGA` pictures. **CGA** uses `CGATILES` and the CGA
  `PIC*` files, even when an EGA picture exists for the same stem. A mode
  whose tile file is missing is skipped. Tandy, VGA, Hercules and an
  enhanced art pack are not offered (this copy has no such assets; see
  SPEC §1). Composite CGA (`cgacomp.drv`, `CGACOMP.PAL`) is also left out:
  it has no separate tiles, and the composite palette has not been
  measured. Changing the display reloads the tiles and intro pictures at
  once. CGA driver colour tables are not yet applied (SPEC §1).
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

R on the Video page resets fullscreen, scaling, aspect and smoothing to the
original and keeps the chosen display (as Ultima I). O also puts the display
back to EGA when those tiles are present.

## What each option does

### Food use (Gameplay)

A rule change, as in Ultima I.

* **Full**: the original's costs (SPEC §12): 0.19 a step on foot, 0.38 on a
  horse or a grounded plane, 0.10 a Space wait, 0.10 a dungeon turn, P free.
* **Half**: every cost the food clock charges is halved exactly. The engine
  adds the charge to a carry of half-hundredths, pays half and keeps the
  odd half-hundredth for the next charge, so walking costs 0.09, 0.10, 0.09,
  0.10, ... and any number of charges costs exactly half the original
  (rounded down by at most 0.005 at any moment). Food therefore lasts twice
  as long. The carry is engine state only, starting at zero each run; it is
  never written to `PLAYER`. Below ground the 0.10 turn halves to exactly 0.05.
* **Off**: the food clock never eats. Food still changes the other ways the
  game changes it: buying it, stealing it, gremlins eating it below ground.

Starvation works as in the original in Full and Half: death comes on a
charge that cannot be paid (a subtraction borrow), not when the display
reaches zero.

### God mode (Gameplay)

A clearly labelled **testing cheat**, off by default, never stored in the
save, matching the Ultima I engine's God mode ("Hits stay up; your hits kill
at once"). Also `--god` on the command line for one run.

* **Hits never fall** from combat, terrain or traps: overhead monster blows
  and specials, swamp and force fields, monster blows below ground. A
  monster phase that would have killed the party is undone (death's zeroing
  of hits, food, gold and experience is given back).
* **Starvation never kills**: a charge that cannot be paid empties the
  larder (food 0.00) and play goes on. Food is still eaten at the rate the
  Food use option says, as in Ultima I.
* **A dungeon trap** without tools does not kill.
* **A blow that lands kills**: A)ttack overhead and below ground, F)ire from
  a ship. That includes Minax, who dies to the first blow that lands instead
  of fleeing. Misses still miss (the hit roll is unchanged), and every
  random draw happens exactly as without God mode; kills still give their
  normal rewards.
* **Unchanged**, as in Ultima I: thieves still steal, gremlins still eat food,
  monsters still move and attack (they just do no harm), and story deaths
  still end the game: a crash landing, the rocket exploding, the Sun, open
  space. (Ultima I keeps its docking story death the same way.)

### Turbo (Speed)

As in Ultima I: every timed wait is four times shorter (also F4). In this
engine the timed waits are the modal loops' pacing (SPEC §22): plane-flight
polls, the landing scan, space frames (including the launch and hyperwarp
passages), the ending's frames and the asleep-below-ground turns. Walking,
commands and dungeon moves already happen at once in the original Upgrade
(its calibrated delays are zero), so they are unaffected. Game logic, the
order of every poll and frame, and the random sequence are untouched: only
the wall-clock time between them changes.

### Msg delay (Speed)

As Ultima I's message delay: the text-and-animation waits run at 50%, 25%
or no delay. Here those are the waits that only show text or an animation
and read no key: the launch and hyperwarp passages in space, the ending's
destruction text, and the asleep-below-ground turns. At **None** they run
back to back (up to 32 frames per host pass). Polls that read keys (flying,
steering, the landing scan, the flyover) keep the Turbo pacing only.

## The config file

`$XDG_CONFIG_HOME/ultima2-engine/config.toml`, else
`~/.config/ultima2-engine/config.toml`, created the first time an option is
changed. Like Ultima I's:

* plain `key = value` lines, quotes optional, `#` comments;
* each key is written only when it differs from the original default, so a
  file at the defaults holds only its two header comments;
* comments, unknown keys and tables are kept and written back unchanged;
  an unusable line is reported on the terminal and skipped, never fatal;
* written through a temporary file and renamed.

Example:

```toml
# ultima2-engine options, written by the in-game options menu (F1).
# None of these are original game behaviour; all defaults are the original.
turbo = true   # every timed wait 4x shorter (also F4)
food_use = "half"   # original | half | off
```

`--screenshot` runs never read or write the file, so a rendered frame is
always the original's. `--god` turns God mode on for the run.
`--mode` / `--video`, `--fullscreen` and `--smoothing` apply for the run; a
later F1 or Alt+Enter change is saved as usual. `--smoothing off` does not
override a file that already has Linear or Pixel art (as Ultima I).

## Differences from the Ultima I engine

* Video, fullscreen, scaling and smoothing follow Ultima I's Video page
  and config keys (`video`, `fullscreen`, `scaling`, `smoothing`, `window`,
  `--scale`, `--fullscreen`, `--smoothing`, Alt+Enter, Whole / Fill, Off /
  Linear / Pixel art). This engine also offers Stretch and a 4:3 aspect
  row, which Ultima I does not. Ultima I's Enhanced / Tandy video,
  CRT filter and vehicle-facing are not present: this copy has no enhanced
  pack or Tandy tiles, and the CRT option is a scanline-and-glow filter,
  not anti-aliasing, so it is left out of the smoothing row. Speed settings
  stay on their own page and God mode with Food use.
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
