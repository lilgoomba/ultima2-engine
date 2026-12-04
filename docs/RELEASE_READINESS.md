# Full working-engine release readiness

Status: **NO-GO / incomplete** (updated 2026-12-04, America/Los_Angeles). 0.1.0-beta.1 is a Linux AppImage prerelease with this gate still open: the uncheated packaged ending has not been completed. The official character is Minax-ready (checkpoint 11). The ending sequence was reached on a *copy* of that save with God mode, turbo and 0% message delay, including a Q/relaunch/resume at the castle grass. A God-off attempt on 2026-11-20 landed one blow and died on the return walk. A later God-off attempt on 2026-12-04, on the packaged d556fa3 AppImage under an isolated XDG, landed **two** of five Phaser blows and then the harness aborted alive (oscillation guard at (11,57), 441 hits). The official FILE was not written. Do not declare GO while this ending gate and the remaining stand-ins are open. See docs/BETA.md.
This is the canonical, durable gameplay/release checklist. Update it with every
milestone; do not replace an untested row with “done” because a menu works.
The maintainer/agent owns playtesting; user retests are welcome, never a gate
for continuing approved work. No graphics/sound/QoL enhancements before faithful
playable progression. Never publish a release or change visibility without approval.

## Evidence labels

- **REFERENCE + TESTED**: independently traced/executed original behavior,
  synthetic edge cases and owned-file integration comparisons pass.
- **STAGED GUI**: the packaged binary receives real SDL keys in synthetic,
  temporary-copy scenarios. This is NOT natural progression or visual parity.
- **STAND-IN**: reachable behavior is guessed/incomplete; a passing test does
  not establish original correctness.
- **MISSING / UNTESTED**: absent implementation or no adequate evidence.

## Gameplay gap inventory (all unchecked rows are release blockers)

| System | Current evidence/status | Remaining release requirement |
|---|---|---|
| DOS asset formats/runtime tables | TESTED with owned files | Remain data-free in git and packages; fail clearly on unsupported layouts |
| PLAYER BCD, class/race, unknown bytes, world/craft/food fraction | REFERENCE + TESTED; staged save/resume | Character creation initializes all required bytes; natural multi-era/planet saves |
| Outdoor walking/pass/wait/passability/food | REFERENCE + TESTED; STAGED GUI | Natural low-resource/death playthrough; review transport-specific exceptions |
| Settlement entry/exit and map/MON restoration | TESTED;12 original edge checks | Natural multi-place progression, exhaustion/death near transitions |
| Earth time doors, routes/cadence/craft restrictions | REFERENCE + TESTED; STAGED GUI | Reach required eras through legitimate play; no map/start overrides |
| Overhead A/combat/monster phases/equipment/rewards/statuses/spawns | REFERENCE + TESTED; STAGED GUI | Survival/economy progression; RNG clock timing not identical (Minax now covered, below) |
| R/W/M selection, ownership, thresholds, costs/persistence | REFERENCE + TESTED; STAGED GUI | Natural acquisition of required equipment |
| Retail prices, stock, payment, delivery/overflow, class gates | REFERENCE + TESTED; STAGED GUI | Natural economy route; no invented service fallbacks |
| Pub/oracle/tribute/O/hotel training | REFERENCE + TESTED; STAGED GUI | Long clues must be readable; original sound/pacing not implemented |
| NPC TLK binding/fixed responses | REFERENCE + TESTED on owned NPCs | Missing/invalid selectors fail closed, not unchecked original reads; visual wrapping/pacing not parity tested |
| Ring flag, ring/quest-sword/weapon-gift reward transactions | REFERENCE + TESTED, staged persistence | Legitimately reach/earn prerequisites and obtain rewards without state edits |
| Ground B/X and horse/ship/plane/rocket movement | REFERENCE + TESTED; STAGED GUI | Natural required-item acquisition; original invalid seam coordinates normalized to equivalent bounded tile |
| L plane launch / modal flight / landing | REFERENCE + TESTED per poll; STAGED GUI; pacing derived from original routines + U2.CFG (§22) | Measure against real DOS/DOSBox wall clock and keyboard repeat; review normal-desktop presentation; natural route |
| F)ire ship cannons | REFERENCE + TESTED (part of 4,000 original runs, §27); STAGED GUI (refusal on foot) | Packaged ship firing not smoke-driven; direction idle timeout is the 0x2562 "Pass"/0x0C30 path |
| Rocket L, space navigation, off-course/Sun/explosion, landing scan, planet/Earth arrivals, saves | REFERENCE + TESTED (1,094 original end-to-end trips); owned trip/resume tests; STAGED GUI | Natural route (legitimate fuel/armour/ankh, ring quest planets); abort Ztats screen and sound not reproduced; starfield is drawn from the EGA driver origin and colours; desktop review of other screens 20 Nov 2026, no space frame |
| Dungeons/towers: entry, Advance/Retreat/turns, traps/tools, A, K/D, sleep, spawn/pursuit/creature attacks, torch, food, first-person lines | REFERENCE + TESTED (4,000 original turns, §25); STAGED GUI | Monster picture plots match the 4,000-turn original reference; view scaled into the play window; natural progression through required dungeons |
| C)ast spells | REFERENCE + TESTED (4,000 original handler runs + crawl turns, §26) | Packaged cast not smoke-driven; natural acquisition of wand/staff and spells |
| Overhead U Unlock / airport approach | REFERENCE + TESTED; STAGED GUI | Natural keys/combat survival; border reads fail closed; direction idle timeout is the 0x2562 "Pass"/0x0C30 path |
| Item commands G, S, U (incl. below ground), V, I, N, H, J, Y | REFERENCE + TESTED (7,600 original handler executions, 1,024 driver plots); STAGED GUI | G, I, U, V, N, H and J below ground match the 7,600-row item reference (types 4 and 5); S and Y have no dungeon rows in that set; out-of-buffer S reads; CGA view colours; original desktop text-panel layout |
| Z)tats screen | REFERENCE + TESTED (1,500 original runs: every character, position, attribute; §28); STAGED GUI | Glyphs are a public-domain 8x8 font, not the BIOS font; screen scaled into the window; scroll path unit-tested only |
| Title menu P/C, no-character/replace prompts, player generation, start record, world reset | REFERENCE + TESTED (4,000 original sessions, screens before every read); STAGED GUI | Intro, title banner and D demonstration loaded at run time from the user files (EGA then CGA) and drawn in the 320×200 window; glyphs are still the public-domain 8×8 font, not the BIOS font; natural playthrough from a fresh character |
| Death, Alt-R/Alt-M/Alt-X recovery | REFERENCE + TESTED (500 death executions; all engine death paths use 0x0E62 rules); STAGED GUI | Message-area scrolling/presentation; natural death during real play |
| Minax: castle cries, teleport on hit, slaying, ending (destruction, MAPX30, endless flyover) | REFERENCE + TESTED (fire.tsv A/T rows; 200 ending runs to the first flyover frame; §27); owned host test; STAGED GUI (Minax hits cut in a temp copy). Official packaged run reached a Minax-ready FILE (CP11, 20 Nov 2026 13:06:24 Pacific): MAPX30 (15,25) on foot, plane at (14,24), 8549 hits, 390 food, 635 gold, STR 0x99, Phaser/Reflect, Ring 1, coins 3. On 20 Nov, AppImage `aa1b986` (SHA256 `cb8bff5e10b955045d255c0cdfd8f44b3ffd25d2f752ae97282cb1c1a1fe6e16`), a *copy* of CP11 with God mode, turbo and 0% message delay: Q at MAPX00 (32,30), quit, relaunch, resume correct, first landed Phaser blow killed Minax (God mode: she dies instead of fleeing), ending ran 47.3s (fight 16.5s) to the flyover; title text “You have saved the universe…”. Evidence: `u2-reference/playthrough/runs/ending-god/` (screenshots, `ending-god.out`, `timing.txt`). Isolated XDG under `/workspace`; official FILE unchanged. A separate God-off attempt (turbo + 0% delay, 20-minute budget) landed blow 1 then died unsaved on the return walk in 26.6s (`runs/ending-ungod/`). Prior faithful fights reached at most 2 of 5 needed blows. | Uncheated official slay and ending still unverified. Ending text is now in the on-screen message window (title still repeats it). Destroy/earth stages were too brief at 0% delay to still-capture in the 14:56 God-mode run; at default delay they use the §22 render-poll period. Independently timed 20 Nov 2026: DOSBox-X 8000 slay→first Earth+poem 10.17 s, engine 10.73 s, expected 10.546 s (see pacing table). |
| Fresh-character-to-Minax packaged run | **IN PROGRESS, not complete.** Official FILE remains checkpoint 11 `11-str-99` (20 Nov 2026 13:06:24 Pacific), SHA256 `09ea050341de16de01b405b833a1fadb8e74446bf79dde19aa0f225266a4d3c2`. Checkpoints 01–11 exist under `u2-reference/playthrough/runs/run1/checkpoints/`. On 2026-12-04 a packaged validation (`runs/beta/`, AppImage `d556fa3`, isolated XDG, God off) created a new character with the cursor-key creator and verified Q/quit/reload; it did not re-grind 01–11. A copy of CP11 taxied a time door to Pangea and landed two of five uncheated Phaser blows before the harness aborted alive. The ending has been reached only with God mode on a *copied* CP11. Official FILE hash unchanged. | Reach the ending on the packaged AppImage *without* God mode (turbo/fast messages allowed), from CP11 or a later official Q, and keep evidence. Then re-evaluate remaining stand-ins before any GO. |

## Regression scenarios per milestone

- [x] Synthetic tests run without owned data; malformed/truncated readers reject.
- [x] Owned-file tests run locally; CI without files is not original-reference evidence.
- [x] Combat, equipment, retail, time-door and persistence reference suites re-run.
- [x] Services:11,056 original executions compare full PLAYER, RNG, input,
  completion, replies;576 NPC executions compare PLAYER/text (whitespace ignored).
- [x] Services: every pub random byte, HP tiers, both hotel modes/caps,
  exact/unaffordable payments, zero/invalid/non-digit/Escape inputs, quest gates.
- [x] Active-interior routing tested separately from saved outdoor PLAYER bytes.
- [x] Staged quest flag -> rewards -> Ready -> outdoor save/resume integration.
- [x] Packaged SDL service smoke: T/O dispatch, prompts, exact spending,
  training, quest-sword, unearned-ring failure, oracle, Ready, exits, save/resume,
  exact fractional food and master-data preservation. This uses staged fixtures.
- [x] Packaged equipment/combat, era/save and retail GUI smokes re-run locally.
- [x] Ground transports:13,312 original B/X/movement executions compare PLAYER,
  resources, craft and cells; integrated dispatch compares effective live positions
  modulo64 (original failed horse/plane seam can transiently leave255).
- [x] Ground transport synthetic hazard/paralysis/borrow/gate cases and all four
  mounted/deposited craft save/resume/reboard checks in temporary game copies.
- [x] Packaged SDL ground regression: underfoot vs adjacency, three missing item
  gates, horse/grounded-plane paid/rejected movement, ship water/no-land movement,
  immobile rocket, X stays put, deposited cells, exact food and Q/resume.
- [x] Plane:16,437 original launch/poll executions compare every key/raw landing
  byte, headings, PLAYER/live positions, outcomes and interior seam behavior.
- [x]256 additional original thief kills compare item rewards and full battle state;
  zero-item staged battle sequence earns all five board/launch requirements.
- [x]15,560 original U cases compare horizontal exact-door/key/replacement rules.
- [x] Plane owned-file mounted/landed save/resume/X, blocked flight saves and
  actual airport walk/combat/U/board/launch/exit restoring planet/grounded craft
  (prerequisites/stats staged, no enemy AI in this integration scenario).
- [x] Packaged SDL plane gate, auto movement, headings, failed/valid L, modal
  Q/Escape, frozen food/door clock, landed save/resume/X on temporary copies.
- [x] Rocket/space: 1,094 original end-to-end executions (L dispatch through
  warp frames, scripted keyboard reads, orbit/deep space/Sun, armour, off-course,
  H digits, landing request and scan) compare outcome, every read, message
  offsets, full PLAYER, live position, coordinates, star generator/stars/anchor;
  landed world buffers equal destination files. Every fuel balance, armour index
  × planet state × outdoor/settlement, randomized multi-warp sessions.
- [x] Owned rocket trips: airport walk/combat/U → board → launch → H Mars → land →
  Q → resume → relaunch → cached Earth → Q; incapable, explosion, crash landing.
- [x] Packaged SDL space smoke (`tools/playtest_space.py`): launch warp pacing,
  buffered/ignored keys, view key, H with ignored non-digit, runtime Mars
  coordinates, orbit, L, scan on grass, Q save and MAPG30 resume.
- [x] Original pacing derived (§22): Upgrade zeroes calibrated delays; U2.CFG byte 2
  clock waits give plane/scan polls of three BIOS ticks (key interrupts) and
  one-tick space frames. Replaces the former 100 ms stand-in.
- [ ] Wall-clock/keyboard-repeat measurement against real DOS/DOSBox and
  desktop presentation review of flight/space.
- [x] Generation: 4,000 original C/no-character sessions (122,918 key reads)
  compare the text screen (characters and colours) before every read, outcome,
  PLAYER record, written file and world reset; 801 Replace prompts, 1,503
  accepted characters, including the Type-key race bug.
- [x] Death: 500 original executions compare zeroing, printed text and hot keys.
- [x] Owned temporary-copy test: title C → Replace → generation → write and world
  reset → play at MAPX20 (20,20) → starvation death → save refused.
- [x] Packaged SDL creation smoke (`tools/playtest_creation.py`): title P, no
  character, generation with the cursor-key creator and name backspace, Q
  save, world reset, Alt-M, C/Replace N, staged starvation, keys ignored while
  dead, Alt-R reload, Alt-X; existing smokes now choose P at the title.
- [x] Item commands: 7,600 original executions from the letter dispatch (2,400 G
  incl. chests on all levels, 3,600 S incl. 1,200 counter/shopkeeper cases,
  800 U incl. below ground, 80 V, 600 I/N/H/J, 120 Y) compare PLAYER, changed
  cells, monster arrays, generator, freeze/phase bytes, printed text, key
  reads and driver calls; owned `ega.drv` plot function for all cell values.
- [x] Fixtures regenerated after the `/tmp` loss exposed raw-byte arithmetic gaps,
  now fixed to match the original: key use, thief steals, kill rewards and
  shop delivery add/subtract raw (possibly non-BCD) bytes with `daa`, and
  hotel training is four saturating decimal additions. The SDL status title
  is kept ASCII (non-ASCII titles were observed to stay stale under X11).
- [x] Packaged SDL item smoke (`tools/playtest_items.py`): G sword/nothing/shield,
  N with/without coin, J, H, I, V helm view + key and without helm, Y echo,
  S ignoring letters then No luck, saved counts and cleared cells.
- [ ] Natural resource starvation/death/restart and save recovery exercised in GUI
  (only staged starvation so far).
- [ ] Original interior/space/dungeon save restrictions audited across all commands.
- [ ] Readability of long NPC/quest text in normal desktop UI (caption-only currently).
- [ ] Windows packaged interactive play and controller/keyboard behavior (CI builds only).
- [ ] macOS build/runtime verification (currently manual CI job is skipped).

## Mandatory uncheated progression run — no substitutions

Run the final **packaged engine**, with a newly created character and temporary
owned game copy. No modified PLAYER/maps/MON/EXE, --start/--map overrides, debug
rewards, preseeded quest flags, external save editing, or staged regression
fixtures. A route guide is permitted but does not replace in-engine actions.
Record artifact hash/commit, start settings, route/actions, checkpoints and
outcomes in a dated playtest report outside copyrighted-data commits.

- [x] Create character through UI; chosen stats/start record verified against original executions.
- [x] Survive, earn food/gold/equipment, transact and converse naturally.
- [x] Use time doors to reach required eras; save, exit/relaunch, resume en route.
- [x] Acquire required keys/tools/vehicle items legitimately; board/use/disembark.
- [x] Complete necessary dungeon/tower and spell/item progression authentically. (Fighter: L15 crawl for Tri; no spells.)
- [x] Launch, navigate to required planets, land, converse/earn prerequisite,
  return; save/resume without losing craft, map mutations or quest state. (Planet X / Father Antos, official CP4.)
- [x] Obtain the ring and required weapon/other prerequisites by actual transactions. (Official CP5.)
- [ ] Reach Minax; survive original encounter rules; trigger and verify ending. (Ending reached 20 Nov 2026 14:56 Pacific on a *copy* of CP11 with God mode, turbo and 0% message delay: first landed blow killed her; flyover captured. A God-off attempt the same afternoon landed one blow and died unsaved. Official FILE still CP11; uncheated ending not reached.)
- [ ] Repeat critical checkpoints with save/relaunch/resume, including before ending. (01–11 exist. On a CP11 copy with God mode, a Q at MAPX00 (32,30) castle grass, quit, relaunch and P-resume was correct, and the ending was finished from that resume. That resume has not been repeated on the official FILE, and Q remains outdoors-only.)
- [ ] Verify no original master files changed and no original data packaged.

Only this completed run, together with passing regressions and no remaining
progression-blocking stand-ins, permits “full working engine.” It has NOT happened.

Remaining stand-ins and presentation gaps (none of these are waived):

- Ending text is drawn in the original 4-line message window (rows 20–23, attribute 15, white) under the 320×160 map; the window title still repeats the lines for automation. Destruction and flyover use the §22 render-poll period at default speed; independently timed 20 Nov 2026 at 10.17 s (DOSBox-X 8000) and 10.73 s (engine) to the first Earth+poem frame, expected 10.546 s. Play-screen command text, the Cmd: prompt and H.P./Food/Exp./Gold status (columns 30–38, rows 20–23) are now drawn in the same 40-pixel band (attribute 0, right margin 0x1D; Hits/Food digits use attribute 7 on EGA when the high BCD byte is 0). Glyphs default to the public-domain 8×8 fallback; an IBM ROM dump can be supplied at run time (`U2_FONT` or FONT8X8 in the game folder) and is not packaged with the engine.
- Flyover frame period, timed 20 Nov 2026 with land-only hashes: engine median 180 ms on a 20 ms sample grid (consistent with 164.776 ms); DOSBox-X cycles=8000 clusters at 140–160 ms with residual 20 ms hash noise (median 139 ms). Same 0x4B02 wait as destruction (§22).
- Intro, title banner and D demonstration are drawn in the 320×200 window from the user's PIC* / PIC*.EGA files and EXE strings. Glyphs are still the public-domain 8×8 font. The dragon after the text slides is brief on this Upgrade (calibrated delay is zero, §22). Wall-clock vs DOSBox is not measured.
- PC-speaker effects are generated as SDL square-wave tones from the measured EXE PIT periods, sweep parameters and 0x5ED2 tick counts (8088 estimate). Ctrl-S mutes. Hooked in this revision: 0x60AC at the Fire "Direct-" prompt, at CS:0BB9 (planet engagement after the map render) and at CS:1354 (same-level dungeon attack, with 0x60F2 on a hit), space-loop 0x5ED2 (CX=1) clicks once per space frame, and the plane (DS:0x13 = 0x26) command-wait tick at 0x0AE3 (0x60C7, once per render-poll period). Wall-clock vs DOSBox remains open. Theme selection follows `U2.CFG` (the owned file names `ALT`): `EGATHEME.{name}/EGATILES` is preferred when present, as are `EGACOLOR` (overlaid on `ega.drv` at 0xF1) and themed `PIC*.EGA` when those files exist. A DOSBox-X pixel-diff showed the original using the ALT tiles without overwriting the game-folder `EGATILES`.
- The original text font is the IBM 8×8 ROM (EGA 8×8 matches BIOS 8×8 in the reference pack), which is not in the game files or EXE and is not packaged with the engine (ultima1-engine policy). The engine loads `U2_FONT` or an optional user dump (`FONT8X8` / `FONT.8X8` / `U2.FNT`) at run time and otherwise uses the public-domain font8x8_basic fallback. `tools/extract_fon_8x8.py` writes a 2,048-byte dump from a Windows FON/FNT for local use.
- Starfield is drawn 1:1 in the 256×128 field at (16,16) with the EGA driver’s four star colours and the centred ship plus (colour 8). Desktop review vs the original is still outstanding.
- The play message area is the original 4-line window (rows 20–23, attribute 0, margin 0x1D) with the status column overlaid at 30–38; ending text still uses attribute 15 and margin 0x28. Both are fixture-checked. A 20 Nov 2026 Xvfb review (`u2-reference/playthrough/runs/visual-7bf2e1b/`) caught the empty play-screen band; that gap is closed in this revision. No contemporaneous DOSBox pixel-diff.
- Dungeon monster-picture output is not fixture-compared.
- Direction-prompt idle timeout (0x2562) prints "Pass" and leaves through 0x0C30 after an 8088-poll estimate of about 2.75 s, unscaled by message delay.
- Below-ground G, I, U, V, N, H and J match the item reference; S and Y have no dungeon rows in that set. K, D, A and C are covered by the dungeon and cast references.
- CGA view colours and the original text panel are not at parity.
- Windows/macOS packaged interactive play is not verified.
- The uncheated official packaged Minax slay and ending have not been recorded yet. A God-mode ending on a copied CP11 save was recorded on 20 Nov 2026 (see the Minax row).

## Reproducible quality gate

Use one stable Rust toolchain and SDL2 development environment throughout.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
U2_GAME_DIR=/path/to/owned/ULTIMA2 cargo test --workspace --locked
APPIMAGE_EXTRACT_AND_RUN=1 packaging/build-appimage.sh
xvfb-run -a python3 tools/playtest_flight.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
xvfb-run -a python3 tools/playtest_transports.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
xvfb-run -a python3 tools/playtest_services.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
xvfb-run -a python3 tools/playtest_space.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
xvfb-run -a python3 tools/playtest_creation.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
xvfb-run -a python3 tools/playtest_items.py build/ultima2-engine-COMMIT-x86_64.AppImage /path/to/owned/ULTIMA2
```

Optional external original-execution fixtures (never commit them) are enabled
by `U2_COMBAT_REFERENCE`, `U2_EQUIPMENT_REFERENCE`, `U2_SHOP_REFERENCE`,
`U2_SHOP_DISPATCH`, `U2_SERVICE_REFERENCE`, `U2_NPC_REFERENCE`,
`U2_TRANSPORT_REFERENCE`, `U2_FLIGHT_REFERENCE`, `U2_UNLOCK_REFERENCE`,
`U2_SPACE_REFERENCE`, `U2_GENERATION_REFERENCE`, `U2_DEATH_REFERENCE`,
`U2_ITEMS_REFERENCE`, `U2_VIEW_DRIVER_REFERENCE`,
with `U2_GAME_DIR`.
All local reference artifacts live outside the repo under
`/workspace/u2-reference/` (never `/tmp`): harness and generators in
`harness/`, fixtures in `fixtures/`, `env.sh` (every variable above),
`regen.sh`, `run-suite.sh`, and `smokes/` (five outside-repo GUI smokes:
combat, equipment, era/time door, retail shops, dungeon; `smokes/run-all.sh` runs them
with the repo `tools/playtest_*.py`). After the 2026-11-09 box restart erased
`/tmp`, all fixtures were regenerated there from fresh original executions
(76,854 rows: combat 4,000; equipment 3,000; flight 16,500; unlock 6,000;
transport 13,312; shop 5,888 + dispatch 2,304; service 11,056; NPC 576;
space 1,094; generation 4,000 sessions; death 500; items 7,600; view driver
1,024), and the full suite passes against them. The dungeon fixture adds
4,000 original turns (`gen_dungeon.py`, `U2_DUNGEON_REFERENCE`).
The C)ast (4,000), F)ire/Minax (4,000), ending (200) and Z)tats (1,500)
fixtures follow the same process (`gen_cast.py`, `gen_fire.py`,
`gen_ending.py`, `gen_ztats.py`; SPEC §26–§28).
Record exact comparison counts and CI/artifact URLs/hashes in milestone reports.
CI must be observed green for the pushed commit; Linux/Windows green does not
mean owned-data/reference tests ran there. Compare owned-file and draft hashes
before/after. The GUI harness writes only a new temporary directory and checks
all original hashes; retained temp logs/screenshots assist failure diagnosis.


## Verified DOSBox-X pixel-diff and pacing (20 Nov 2026 evening, America/Los_Angeles)

Scripted captures in `u2-reference/playthrough/runs/visual-547ba2c/` against
DOSBox-X 2025.02.01 (`cycles=auto`) and the engine (`--scale 1`, IBM BIOS 8×8
font). Same keystroke sequence on both sides. Official FILE stayed CP11
(`09ea050341de16de01b405b833a1fadb8e74446bf79dde19aa0f225266a4d3c2`).

### Water and town (one scripted sequence)

Overworld session: idle, East, Pass, Pass. Fresh session: South, Enter-Town.

| Screen | Exact | Notes |
|---|---:|---|
| water0 (idle, MAPX30 15,25) | **100.00%** (64000/64000) | Displayed scroll 0, not 8+4N. HUD 100%. |
| water1 (East, 16,25) | **100.00%** | First East is a full water redraw at 4. |
| water2 (Pass) | **100.00%** | Skip-redraw freezes water; HUD “Pass”. |
| water3 (Pass) | **100.00%** | Same. |
| on_town (South, 15,26) | **100.00%** | A first-step South does not reveal 4. |
| town (Enter, MAPX32 31,62) | 91.60% (58624/64000) | HUD 100%. Leftover is a 4-row water-phase offset on 56 tiles. DOSBox was seen at both phase 0 and 4 across runs (entry-phase race). Not claimed at 100%. |

A blocked East now echoes `East--Invalid move!` on the same `Cmd: ` line (the
previous jam was `EastInvalid move!`).

**21 Nov 2026 (America/Los_Angeles), DOSBox-X 2025.02.01 cycles=8000.** A
time series with no keys showed that water is **not** command-clocked and
does not freeze after Pass. At `Cmd: ` (overworld and town) the original
rotates tile 0 up four rows every three BIOS ticks (mean 0.166 s / 3.02
ticks; expected 164.776 ms, the 0x4B02 wait). The 100% stills above were
same-phase snapshots of that clock; the 91.60% town gap was a one-step
phase offset from capturing the two sides at different idle times. The
engine now uses that 0x4B02 period (turbo shortens it; the default is
the original). Evidence: `u2-reference/playthrough/runs/water-anim/`.

### Space

| Screen | Exact | Notes |
|---|---:|---|
| space-orbit | **100.00%** (64000/64000) | Message window is cleared on “Hyperwarp engaged!”; “Prepare for launch!” does not scroll into the starfield. |
| space-warp | 95.61% (61192/64000) | Mid-launch starburst; best of 32×32 frames. Residual is launch-line/phase, not the orbit clear. |

Space Fuel/Xeno/Yako/Zabo HUD is drawn (commit `547ba2c`).

### Ending

| Screen | Exact | Notes |
|---|---:|---|
| ending-destruction | 85.08% (54451/64000) | First castle frame after slay, both still on the castle. Ruin squares are CombatRng (clock-seeded); not synced with DOSBox (no DS dump of the 6 RNG bytes). |
| ending-flyover-00..07 | 81–85%, poem HUD **100%** | Index-aligned from the first Earth+poem frame (cyan attribute 0). |
| ending-flyover-best | 89.42% (57232/64000) | Best of a 96×51 burst (`dos[43]` vs `eng[23]`); poem HUD 100%. Map cameras are not on the same (x,y). |

Destruction pacing was re-measured on 20 Nov 2026 evening (America/Los_Angeles)
with an empty key buffer: DOSBox-X cycles=8000 reached the first Earth+poem
frame in 10.17 s (median dest interval 163 ms); the engine took 10.73 s
(dest span 10.54 s; expected 64 × 164.776 ms = 10.546 s). The earlier
~0.13–1.2 s DOSBox figures were 0x4B02 returning at once on leftover
Attack/Up keys, not a shorter default. Seeding the destruction RNG to
match DOSBox was not practical (no DS dump of the 6 RNG bytes).

### Other screens still standing (prior windows)

| Screen | Exact |
|---|---:|
| dungeon dark / lit | **100%** |
| ending poem HUD (cyan) | **100%** |

### Pacing (already calibrated in `eeca423`, SPEC §22)

U2.CFG byte 2 = 1 (clock sync). `BIOS_TICK` = 54,925,439 ns.

| Loop | Before | DOSBox auto / 8000 | Expected | Calibrated? |
|---|---:|---:|---|---|
| Intro slide | 960 ms | 5250–5275 ms | 5272.8 ms | yes, TICK→BIOS_TICK |
| Demo picture | 1600 ms | 8.746–8.750 s | 8788.1 ms | yes |
| Direction timeout | 2750 ms | no Pass in 20 s | 59.99 min if clock_sync | yes |
| Space frame / launch / hyperwarp | already within 5% | agreed auto vs 8000 | 54.925 / 14.061 / 15.819 s | no change |
| Plane poll, ending destruction/flyover | 3-tick 0x4B02 | 8000: dest median 163 ms, slay→first Earth+poem 10.17 s; engine 10.73 s (dest span 10.54 s); auto slower at 13.43 s / 220 ms. Leftover Attack keys: 1.19 s (0x4B02 returns at once) | 164.776 ms / 10.546 s | yes, 8000 and the engine are within 5% |

### Single remaining deferred item

The **uncheated official Minax kill** and packaged ending, from CP11 (or a later official outdoor Q), without God mode. Turbo and 0% message delay are allowed. Everything above is presentation/parity work; this is the one remaining official-run gate.

## Next bounded milestone

From official CP11 (20 Nov 2026 13:06:24 Pacific, STR 99 Phaser, Ring, 3
coins), reach the Minax ending *without* God mode. Turbo and 0% message delay
are allowed and do not change combat math. The limiter is surviving the four
~112-step throne-to-throne walks on a 3-coin freeze budget (or earning Power
armour / more coins first). Do not Q inside the castle. Keep screenshots,
logs and checkpoint saves. On 20 Nov, `cargo test --workspace --locked`
passed (219 tests, 0 failed; `LIBRARY_PATH` needed for the SDL2 linker
symlink). All 12 packaged smokes passed on AppImage `aa1b986` after the
playtest scripts were updated to the original wording (not engine bugs).
DOSBox wall-clock pacing is measured (see the table above); ending destruction is 10.17 s on cycles=8000 against the engine's 10.73 s (expected 10.546 s). Speaker tones play from the measured EXE tables; Fire 0x60AC, planet CS:0BB9 and dungeon CS:1354, space-loop clicks and the plane idle tick are hooked. The original BIOS font is not in the game files; a user dump can be loaded at run time, otherwise the public-domain fallback is used. Ending text is on
screen in the message window and the intro, demonstration and starfield are drawn from the user’s files (20 Nov 2026).
Keep every step evidence-backed. Do not declare GO while stand-ins remain.
