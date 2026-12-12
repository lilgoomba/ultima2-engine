# Playing Ultima II with ultima2-engine (Linux AppImage)

ultima2-engine reads *Ultima II* (the MS-DOS release) from **your own
copy** of the game: the CD-ROM *Ultima 1-3* collection or the GOG.com
edition. The AppImage contains the engine and SDL2, but **no game
files**.

**Status: 0.1.0-beta.1 (Linux AppImage prerelease), not a final release.** See [docs/BETA.md](docs/BETA.md) for known limitations. The uncheated packaged ending is still unverified.
With a named original character, outdoor exploration now resumes the map,
position and transport recorded in PLAYER (including Upgrade galactic
saves). Resource values and counts use the original packed-decimal encoding,
and fractional food survives saving. Foot attempts cost0.19 food; horse and grounded-plane
attempts0.38 (including blocked moves); ship/rocket directions cost none; Space costs 0.10; P costs none on overhead maps.

Overhead combat now uses independently verified attack, armor, damage,
reward and monster-turn rules, including behavior, status attacks and spawns
read from your EXE. A then a direction attacks; walking into an enemy does
not attack it. Enemies act on completed commands, including P, not just after
you attack. R readies a weapon, W wears armour, M readies a spell; then press one digit.
Names are loaded from your EXE and selections persist across saves. Combat results, inventory and monsters survive Q/resume;
transient random state and status counters do not (as in the original).

Settlement/services and ground transports now have reference-tested rules;
top-down dungeons and other remaining systems are still stand-ins. See the [fidelity audit](docs/SPEC.md#13-fidelity-audit-and-remaining-work-2026-11-07)
before relying on them. Earth time doors now rotate every eight outdoor
commands; step onto the active door on foot, horse or plane to travel between
the five eras. Ships and rockets cannot pass. Objects physically occupying
the map cell suppress opening for that phase; the party alone does not.
P lets you wait without food. Q preserves visited
worlds, their monsters, craft and the remaining door clock across resume.
Rocket launch and space travel work, and character generation and the
original death behaviour now follow the original (see "Starting"). Slaying
Minax runs the original ending. No complete playthrough has been tested.

**Save compatibility warning:** engine builds through `f53da2f` wrote
incompatible binary resource values and did not identify the saved map
correctly. Start from a backup of an original save; do not assume old engine
saves can be repaired automatically. Invalid decimal bytes now report an
error instead of silently resuming. Back up PLAYER.U2 before using Q.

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

The engine reads the game folder and, when you press Q outdoors,
writes only inside its `PLAYER.U2/` subfolder (the Upgrade's save
directory). Master `MAP*` / `MON*` files next to `ULTIMAII.EXE` are
never overwritten.

## 3. Starting

The engine opens on the title menu (the original's intro pictures and the D
demonstration are not reproduced). The menu text appears in the window title.

* **P** plays the saved game (`PLAYER.U2/PLAYER`, else `PLAYER`). With no
  character it says so and asks "Create a new character? (Y/N)"; N goes back
  to the title.
* **C** generates a character. If one exists it shows its summary and asks
  "Replace with new character (Y/N)?".

Player generation uses the original rules (90-point pool, minimum 10 in each
statistic, and the same sex/race/class bonuses and start record) with
Ultima I-style keys:

* All six attributes start at 10, leaving 30 points. Up/Down select a
  statistic, Left/Right raise or lower it (you cannot go below 10 or spend
  more than you have left). Space or Enter continues; leftover points are
  allowed, as in the original.
* Sex, race and type are chosen by highlighting a list (Left/Right or
  Up/Down, then Enter or Space). M/F and the digits 1–4 still work. Male
  adds 5 strength, female 10 charisma. Race 1–4 (human +5 intelligence, elf
  +5 agility, dwarf +5 strength, hobbit +10 wisdom). Type 1–4 (fighter +15
  strength, cleric +10 wisdom, wizard +10 intelligence, thief +10 agility).
* Name: up to 12 characters, case kept; the twelfth ends entry. Backspace
  erases the whole name so you retype it (original quirk: pressing Enter
  without retyping keeps the old first letter). Enter finishes.
* Satisfactory: highlight Yes/No or press Y/N. N starts again, Y saves. The
  character begins in 1990 A.D. at (20,20) with 400 hits, food and gold. All
  saved worlds are reset to the master maps, as the original does. Esc on
  the lists steps back one screen.

`--map MAPX10` explicitly overrides the saved map for testing and, like
`--start` and `--screenshot`, skips the title menu. Missing maps and
unsupported interior records produce an error, not a fallback to Earth. Arrow keys and the keypad walk (letters are commands, as in the original: E is Enter,
N is Negate time, S is Steal); Space waits (0.10 food), P passes without food on overhead maps; Esc quits. The window title shows
hits, food, gold and position.

**Death** (combat, starvation, a bad landing) prints "<name> is dead!" and
zeroes hits, food, experience and gold. Nothing is saved. As in the original,
the game then ignores keys except **Alt-R** (restart from your last save),
**Alt-M** (back to the title) and **Alt-X** (quit). Those three Alt keys work
at any prompt.

`--preview` opens the scrollable map viewer (`MAPX00` if present).
`[` and `]` cycle through every map there. `--help` lists every option.

From a source checkout you can also run a demo that needs no game files
(`cargo run -p u2view -- --demo`) and a richer viewer (`u2view`) with
`--list-maps`, `--level`, `--full-map` and `--demo`.

## 4. Keys

| Key | What it does |
|---|---|
| Arrow keys, keypad | Walk one cell (play). Letters are commands, never directions. |
| Space / P | Wait (0.10 food) / pass (no food on overhead maps) |
| E | Enter a village/town/castle/tower/dungeon, or leave a town from its edge |
| B / X | Board the craft underfoot / deposit current craft here (no direction prompt) |
| U then direction | Unlock an adjacent east/west door with one key; north/south fail (also below ground) |
| L | Launch a boarded plane or rocket / land an airborne plane on exact grass / request a space landing |
| T then a direction | Transact across a counter; select stock, then Y confirms |
| O then a direction, then a digit | Offer 0–900 gold to an adjacent NPC; hotel may ask attribute |
| A then a direction | Attack |
| R then 0–9 | Ready weapon (0 = hands). A list of owned weapons opens over the map |
| W then 0–9 | Wear armour (0 or 7–9 = skin); W no longer moves west. Owned list as for R |
| M then 0–9 | Ready a spell. Owned spells are listed the same way |
| C | Cast the ready spell (needs a wand or staff; only works below ground) |
| F then a direction | Fire a ship's cannons at an adjacent creature (only aboard a ship) |
| Z | Z)tats: the character screen; any key returns (a turn passes) |
| K / D | Climb / descend a dungeon or tower ladder |
| G | Get the sword or shield you stand on (a random weapon or armour, or Empty!); below ground, open a chest |
| S then a direction | Steal across a shop counter; letters are ignored at the prompt |
| V | View the whole map with a Magical Helm (uses one); any key returns |
| N | Negate time with a coin (uses one; monsters stop for 20 turns) |
| I | Ignite a torch (only below ground uses one) |
| J / H | Jump / "Hyper WHAT?" (messages only, a turn passes) |
| Y, text, Return | Yell (the text is echoed only) |
| Q | Save to `PLAYER.U2/` (outdoors only) |
| Esc / Alt-X | Quit |
| Alt-R / Alt-M | Restart from the last save / return to the title |
| Ctrl-Left / Ctrl-Right | Original speed adjustment (stored in the save; pacing ignores it) |
| F1 | Engine options (not original), in five pages (Video, Sound, Gameplay, Controls, Interface). The game is paused while it is open. 1–5 or Tab / PgUp/PgDn turn pages, Up/Down choose, Left/Right/Space change, R resets the page, O resets everything; F1, Enter or Esc resume. Every default is the original game except save slots (on; Q/P unchanged) and confirm quit (off, so Esc still quits at once). See [ENHANCEMENTS.md](docs/ENHANCEMENTS.md). |
| F4 | Turbo on/off: every timed wait (flight, space, landing, ending, water) 4x shorter |
| Alt+Enter | Fullscreen on/off (borderless desktop; also F1 → Video) |
| F2 / F5 / F9 | Save slots (on by default): F2 picker, F5 quicksave, F9 quickload. Slot 1 is the live `PLAYER.U2` folder; extra slots sit beside it. Q and P are unchanged. Turn off under F1 → Interface. |
| F3 / F6 / F12 | Help, the combined Ztats (when Character is on under F1 → Interface), and a window screenshot (`~/Pictures/ultima2-engine`). F3 and the Character option are off until enabled. |
| PgUp / Tab | Message log, and the dungeon / world map of cells seen this run. Off until enabled under F1 → Interface. |
| `--preview`: Arrow keys | Scroll (Shift: 8 cells) |
| `--preview`: `[` / `]` | Previous / next map |
| `--preview`: Home | Recentre |

### Ground transports

Walk onto the parked craft, then B (adjacency is insufficient). Horses need no
item; ships require the Blue Tassle, planes the Skull Key and rockets the Ankh.
These items are checked, not consumed; names come from your EXE. Boarding clears
the parked craft from the map. X leaves it on your current cell, without a shore
search or moving you. All craft can exit on grass; ships can also exit on water.
Road is not grass. Successful and rejected B/X each run one normal overhead
phase with no food charge; prompts are not involved.

Horse ground movement rejects swamp; grounded planes reject swamp and forest.
Ships move only on water; rockets cannot move by arrow keys. **B is not launch:**
L plane flight is available with the Brass Button (checked, not consumed);
L in a rocket launches into space with Tri-lithium (see below). Grounded planes do not fly over water,
mountains or walls until launched. Movement attempts spend food even when
blocked (unless paralyzed); swamp/force-field hazards apply before paralysis,
food and passability, including rejected attempts. Swamp costs5HP; force fields
cost1000HP unless the ring is owned. Exact0HP survives until a later borrow.

Q outdoors persists the mounted craft and cleared/deposited cells; no craft is
duplicated when saving/resuming. Original transient out-of-range seam
coordinates are bounded to their equivalent planet cell (see SPEC §19).
Required-item acquisition still needs auditing; no natural space progression
is claimed by staged boarding tests.

### Airport gates

Use U, then east/west toward an adjacent door. One key is spent only if the
exact door exists; north/south fail without spending it. The opening takes the
terrain you stand on. Direction prompts ignore Escape/non-directions; a completed
attempt advances enemies once without food. Keys can be earned by defeating
guards. This enables the airport gate approach; other item/steal commands and
dungeon Unlock remain missing. Border memory quirks fail closed safely.

### Airborne plane controls

After B on a plane, L with a Brass Button launches heading north. It moves
continuously; arrows/keypad change heading and move a cell. While airborne,
other keys, including Q and Escape, do **not** save or quit: flight continues.
L lands on your CURRENT cell only if it is exact grass. A rejected L moves
another cell along the current heading. Landing keeps you aboard; X deposits
the plane. Land, then Q to save. Resume is grounded, not airborne.

Airborne polls spend no food, ignore ground obstacles/hazards and freeze
ordinary enemies/statuses/time-door rotation. Landing runs one normal overhead
phase. Pacing follows the original Upgrade: with U2.CFG's clock option (on in
the shipped config) an idle poll comes every three BIOS ticks (about 0.16 s)
and a key press is handled at once. Keyboard repeat, original
presentation/sound and normal-desktop readability remain unverified. The simulated per-poll rules are independently checked.
Transport/launch items can already be earned as thief-kill drops; this is tested
with staged combat, not a full natural progression route.

### Rocket and space travel

Board a rocket (needs the Ankh) and press L. Launching needs Tri-lithium; each
launch and each hyperwarp burns one unit. If you launch while wearing armour
weaker than Reflect, the ship explodes. You end up back where you launched,
still aboard, with the fuel gone. Space has its own keys:

| Key | In space |
|---|---|
| Left / Right / Up / Down arrows | Change the view (Left, Right, Climb, Dive); coordinates do not change |
| H, then three digits | Hyperwarp to Xeno, Yako, Zabo (0-9 each); other keys are ignored at the prompts |
| L | Request landing (denied in deep space) |
| Anything else | Resets the view only; Q and Escape do not save or quit |

The warp animations run at the original pace (about 14 s on launch). Keys typed
meanwhile are kept, up to 15. Coordinates 4/4/4 are the Sun. If your remaining
fuel ends in 3 or 7 after a burn, the ship goes off course to coordinates in
the range 0-7. Landing on Earth always arrives on Earth map X40 (the era with the
airport), whichever era you left from; other planets load their own world. Worlds you leave keep their changes.

After landing, a cursor sweeps the map. Press any key to set down where it is.
Grass is safe; anything else kills the character. You stay aboard the rocket;
X leaves it. Q saves normally once landed, and resume continues on that planet.
The starfield picture is a simple stand-in for the original graphics.

### Equipment selection

Use R/W/M, then a digit from the number row or numeric keypad. In normal
play a compact list opens over the map: only 0 (hands, skin, or no spell)
and the items you own, one per line, with a highlight on the currently
readied choice. Up/Down (and PgUp/PgDn) move the highlight; Enter selects
it. Digit keys still choose by their original number, including items that
are not listed — unowned weapons and armour then fail as they always did.
When the list is longer than the window it scrolls and shows "^ more" /
"v more". Other keys, including Escape, are ignored; the original has no
cancel key. `--screenshot` keeps the original run-on prompt in the message
window and does not open the list.

**0 selects hands/skin/no spell; it does not keep the old equipment.**
Armour digits 7–9 also select skin (they are not listed, but still work if
typed). A successful or rejected digit takes one turn: enemies act and the
Earth door clock advances, but no food is charged. Waiting at a prompt
does not advance a turn.

Weapons/armour must be owned (except hands/skin), and agility/strength must
pass the original strict raw-byte threshold (`8 × index` less than the
packed attribute byte). A failure leaves the previous choice equipped.
The Ready and Wear lists show that threshold next to each item (e.g. Agi
29, Str 21) and mark anything this character cannot use with a `*` (and a
dimmer colour). Inventory is not consumed. Magic-ready checks neither
ownership nor class; it prepares a spell but does not cast one, so those
lists have no requirement column.

### Retail shops

Stand next to a counter with the merchant one cell beyond it. Press T, then
an arrow direction. Signs are not used for identification: town quadrants
NW/NE/SE contain weapons/armour/horses; village NE/SW/SE contain food/wizard
spells/cleric spells. Town SW is the pub; village NW is the oracle.
Directly adjacent NPCs use their verified behavior-indexed TLK or EXE response,
not a retail counter. A king immediately takes tribute if affordable.

Weapons offer 1–8, armour 1–6; spell shops offer 1–6 and require the matching
class. In normal play the catalog is a compact list over the map, like Ready
and Wear (digit keys still work; 0 leaves). Each item shows the gold this
character would be charged at this shop, right-aligned as e.g. 123g; that
figure is the same price as the Y/N quote (charisma, intelligence, and the
verified shop formula). Weapons and armour also show the Ready/Wear
requirement (Agi or Str) and a `*` if this character cannot use the item
yet; buying it is still allowed, as in the original. Choose a digit to see the exact quote, then Y to
buy; any other key at confirmation declines. The list hides for the short
Y/N prompt. At numeric selection, Escape/non-digits are ignored and 0 or
an out-of-stock digit ends the transaction. The pub list shows the drink
price the same way; tip and hotel training have no fixed item price (you
pick an amount, or have already paid). Food and horse shops go directly
to a Y/N quote that already includes the price. Purchases give one weapon/armour, five spells,
100 food, or a mounted horse. Counts wrap at 100 and food at 10,000, as in
the original. Bought gear is not automatically readied; use R/W/M.

Each completed transaction (including invalid, declined or unaffordable)
takes one turn without food cost. Prompts/quotes do not add turns. Choices,
payment and inventory persist when you walk off a village/town/castle edge,
return outdoors and save with Q.
Class/race decoding is corrected to their original zero-based fields; save
bytes are preserved, not migrated. Shops still use the window-title UI.

### Services and offers

T + direction at the pub:1 buys a drink immediately,2 asks a one-digit tip
(0–9 gold); other digits end the transaction. No Y/N confirmation. At an
oracle, choose0–9 to pay that many hundreds of gold for the corresponding clue;
0 gives a free clue. The king takes50 gold immediately and raises HP by
300/200/100/0 depending on the current HP range; payment still occurs at the cap.
Prices are read from your EXE rather than embedded in the engine.

O + direction targets an adjacent active NPC, then a digit offers0–900 gold.
Most recipients only thank you. The appropriate2112 town NPCs can deliver
quest weapons, the ring (if earned), weapon gifts or Hotel California training.
Training adds4 times the offer digit to an attribute, capped99. Your U2.CFG
byte5 bit0 selects the Upgrade's1–6 attribute menu; without it, the verified
random-selection path applies and can waste the offer. Payment happens before
attribute selection: invalid digits do **not** refund it. This is not a night
stay or HP-healing hotel. Quest transactions are tested in staged scenarios;
the ring can now be pursued with real space travel, but that route is untested.

Numeric service prompts and T/O direction prompts ignore Escape/non-digits.
0 is often a real free transaction, not a universal cancel key. Each finished
service, failed payment or invalid choice runs one overhead phase with no food;
intermediate prompts run none. Walk outside and Q to persist the results.

### Engine options (F1; not original behaviour)

Every default is the original game (save slots are on, like Ultima I, but
Q and P are unchanged; confirm quit stays off so Esc still quits at once).
None is saved in `PLAYER`: they are kept in
`~/.config/ultima2-engine/config.toml` (`$XDG_CONFIG_HOME` is honoured).

**Portable mode** (the Windows portable ZIP, or `--portable`): when a
`portable.txt` file sits beside the program (beside the AppImage, when run
from one), the settings are `config.toml` in the program's own folder (not
the current folder), F12 pictures go to its `screenshots` folder, the
enhanced assets are its `assets/enhanced`, and the game files are looked for
only in that folder or its `ULTIMA2` folder (`--game-dir` and `$U2_GAME_DIR`
still work). The game files are only read; Q and the save slots write
`PLAYER.U2` and its siblings beside them, as always. Without the marker every
path is the usual one. On Windows outside portable mode the settings need
`HOME` or `XDG_CONFIG_HOME` to be set.

* **Video** (`--mode` / `--video cga|ega|enhanced`): cycles EGA (default),
  CGA, and Enhanced (the 32×32 pack drawn over EGA). See
  [ENHANCEMENTS.md](docs/ENHANCEMENTS.md) for modes that are not offered.
* **Text**: in every video mode the engine uses a readable unscii-8 font
  at 16×16 on a 640×400 composite (menus, overlays, intro, creation,
  Ztats, shops, and the play message window). Long messages wrap at
  spaces and commas, not mid-word. Ready, Wear, Magic-ready, shop
  catalogs, and short Pub / hotel menus open as a compact list over the
  map (owned or offered items, one per line, with a highlight; see
  Equipment selection). CGA text uses the CGA palette. `--screenshot`
  is the exception and stays on the original 8×8 glyphs and the original
  run-on prompts, for reference comparison.
* **Fullscreen** (also Alt+Enter, `--fullscreen`): borderless desktop.
* **Scaling**: Whole pixels (default), Fill window, or Stretch. The window
  is resizable; `--scale N` is the starting size multiplier (default 3).
* **Aspect**: Square (the original 8:5) or 4:3 CRT correction.
* **Smoothing** (also `--smoothing off|linear|pixel-art`): Off (default,
  hard square pixels), Linear (bilinear), or Pixel art (Scale2x / EPX to
  1280 wide, then bilinear).
* **Enhanced** (also `--video enhanced`, `--tiles enhanced` / `--enhanced`):
  the bundled 32×32 art pack is painted over a 2× EGA frame. Shop-sign
  letters stay original. `--screenshot` always uses the original tiles
  and the original 8×8 glyphs. The pack is original engine art
  (CC BY-SA 4.0; see `assets/enhanced/LICENSE` and `CREDITS`); `--pack
  <dir>` can point at another folder.
* **CRT** (also `--crt`): optional scanlines after smoothing; off by default.
  `--screenshot` never applies it.
* **Vehicle turn**: On (the default, as in Ultima I). Horse, ship and plane
  face the last east or west move; a parked craft keeps it. The rocket
  does not turn. `--screenshot` never mirrors.
* **Sound** (also `--sound original|enhanced|mute`, `--sfx`, `--mute`; one
  F1 → Sound row cycling Original, Enhanced, Mute): the sound effects.
  **Original** (default) is the game's PC-speaker beeps, exactly as before.
  **Enhanced** plays a small pack of synthesized sounds in their place for
  every beep the game makes (blocked moves, swings and hits, damage,
  spells, traps, cannons, Minax) and adds quiet sounds for what the original
  leaves silent: footsteps, doors, boarding, gold, time doors, rocket
  launch, hyperwarp, landing, crash, explosion, plane take-off and landing,
  death and victory. **Mute** silences the sound effects only; the music is
  its own setting (see Music) and keeps playing. Master and effects volume
  (100% by default, steps of 25%) apply to Original and Enhanced alike.
  **Footsteps** (default on) is a Sound-page option for the movement
  sounds in Enhanced. `--sound-demo <dir>` writes every enhanced sound and
  an Original-then-Enhanced review reel as WAV and exits. `--screenshot`
  always stays Original. The old config key `sound` still works.
* **Music** (also `--music`): the engine's own area music, off by default,
  as a layer over the beeps. Music volume defaults to 50% (steps of 10%).
  F1 → Sound turns it on. `--screenshot` never plays it, and it is not
  stored in a save. Turbo does not change the tempo. `--music-demo <path>`
  writes each track and a short medley as WAV and exits.
* **Turbo** (also F4): flight polls, space frames, the landing scan, the
  ending and idle water run four times as fast. Game logic and random
  numbers are unchanged.
* **Msg delay**: the text-only waits (launch and hyperwarp passages, the
  ending's text, sleeping below ground) at 50%, 25% or none.
* **Space speed**: Fast halves the space-frame waits.
* **Food use**: Full (the original's 0.19 a step, 0.10 a wait, ...), Half
  (every charge exactly halved; food lasts twice as long) or Off (the clock
  never eats; buying, stealing and, when Thief steals is On, gremlins still
  change food).
* **Thief steals**: On (the original) lets overhead thieves take items and
  dungeon gremlins eat food. Off leaves combat as it was but takes nothing
  and prints no steal message.
* **Arrow repeat / Gamepad / Keys**: optional held-arrow repeat, SDL
  controller input, and remapping of the original letters (F1 → Controls).
* **God mode** (also `--god`): a testing cheat. Hits never fall, combat,
  traps and starvation never kill, and any blow that lands kills (Minax
  too). Story deaths (crash landing, the Sun, open space) still end the
  game. Thieves still steal unless Thief steals is Off.
* **Save slots** (on; F2 / F5 / F9): extra folders beside `PLAYER.U2`.
* **Message log, dungeon map, world map, character, help, hints, confirm
  quit**: off until enabled under F1 → Interface (PgUp, Tab, F3, and Z/F6 when Character is on).

Details, including which Ultima I options were left out:
[docs/ENHANCEMENTS.md](docs/ENHANCEMENTS.md). Music titles and licences
are listed in [CREDITS](CREDITS).

## 5. What is not here yet

The title intro pictures and the D demonstration are missing. Space
sound/graphics and the Ztats screen after an explosion are not reproduced.
The ending's text appears in the window title, and the Z)tats screen uses a
public-domain 8x8 font in place of the PC's ROM font. Sleep phases
advance automatically without original presentation timing. See SPEC §§13–15
for the specific stand-ins and verified overhead combat scope. Time-door travel
and overhead combat are checked against the owned Upgrade executable, but the
whole game is not yet faithful.

See [release readiness](docs/RELEASE_READINESS.md) for the maintained gameplay
gaps, regression coverage and mandatory uncheated completion test.
