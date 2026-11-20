# Full working-engine release readiness

Status: **NO-GO / incomplete**, official packaged playthrough in progress (updated 2026-11-20, America/Los_Angeles). The dungeon/tower crawl and the natural route through Planet X and the Ring are done; the official Minax slay and ending have not been reached. Do not declare GO while stand-ins remain.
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
| F)ire ship cannons | REFERENCE + TESTED (part of 4,000 original runs, §27); STAGED GUI (refusal on foot) | Packaged ship firing not smoke-driven; idle-direction timeout unimplemented |
| Rocket L, space navigation, off-course/Sun/explosion, landing scan, planet/Earth arrivals, saves | REFERENCE + TESTED (1,094 original end-to-end trips); owned trip/resume tests; STAGED GUI | Natural route (legitimate fuel/armour/ankh, ring quest planets); abort Ztats screen, sound and starfield visuals not reproduced; desktop review |
| Dungeons/towers: entry, Advance/Retreat/turns, traps/tools, A, K/D, sleep, spawn/pursuit/creature attacks, torch, food, first-person lines | REFERENCE + TESTED (4,000 original turns, §25); STAGED GUI | Monster picture output not fixture-compared; view scaled into the play window; other letters below ground; natural progression through required dungeons |
| C)ast spells | REFERENCE + TESTED (4,000 original handler runs + crawl turns, §26) | Packaged cast not smoke-driven; natural acquisition of wand/staff and spells |
| Overhead U Unlock / airport approach | REFERENCE + TESTED; STAGED GUI | Natural keys/combat survival; border reads fail closed; direction idle timeout unimplemented |
| Item commands G, S, U (incl. below ground), V, I, N, H, J, Y | REFERENCE + TESTED (7,600 original handler executions, 1,024 driver plots); STAGED GUI | G/I below ground are compared through the dungeon turn (§25); other letters below ground provisional; out-of-buffer S reads; CGA view colours; original text panel |
| Z)tats screen | REFERENCE + TESTED (1,500 original runs: every character, position, attribute; §28); STAGED GUI | Glyphs are a public-domain 8x8 font, not the BIOS font; screen scaled into the window; scroll path unit-tested only |
| Title menu P/C, no-character/replace prompts, player generation, start record, world reset | REFERENCE + TESTED (4,000 original sessions, screens before every read); STAGED GUI | Title intro pictures and D demonstration missing; text screen shown in window title (no original font); natural playthrough from a fresh character |
| Death, Alt-R/Alt-M/Alt-X recovery | REFERENCE + TESTED (500 death executions; all engine death paths use 0x0E62 rules); STAGED GUI | Message-area scrolling/presentation; natural death during real play |
| Minax: castle cries, teleport on hit, slaying, ending (destruction, MAPX30, endless flyover) | REFERENCE + TESTED (fire.tsv A/T rows; 200 ending runs to the first flyover frame; §27); owned host test; STAGED GUI (Minax hits cut in a temp copy). Official packaged run: first castle attempt 2026-11-14 died unsaved after one teleport (old driver fought packed 255-HP courtyard/throne guards and did not follow the verified x/y-swap). Driver reworked around the swap rule, multi-guard avoidance, and a full ending wait. Official CP7 (20:32:43 Pacific) archived a 9930/1021/42 Ring-in-hand state at the era-0 door. A later official Q on 2026-11-14 21:16:11 Pacific superseded it (not a rewind): MAPX30 (34,21) in the plane, 9907 hits, 840 food, 515 gold, Ring 1, coins 0. | Natural slay and ending on the official packaged AppImage still unverified. Ending text is in the window title; flyover timing per §22 is not measured. |
| Fresh-character-to-Minax packaged run | **IN PROGRESS, not complete** (official AppImage `9884450`, SHA256 `00cd7d63c718a0f4f174cf3248110a6fbdff09ec8b4028ce5e6ecba0f93c659f` as recorded; engine HEAD still `613ede5`; Male Elf Fighter “Avatar”, trained STR 0x67 / AGI 0x80, ready 5/5). Checkpoints 01–07 exist under `u2-reference/playthrough/runs/run1/checkpoints/`. CP7 `07-minax-prep` (2026-11-14 20:32:43 Pacific, MAPX30 (55,48), 9930/1021/42, Ring 1, coins 0) is archived. The current official Q is later the same evening, 21:16:11 Pacific, MAPX30 (34,21) in the plane, 9907/840/515, Ring 1, coins 0 (hits/food a little lower, gold raised for a Ring re-offer reserve). Planet X was cleared with 3 coins + cap hits; the Ring was earned legitimately. The ending has not been reached. Official Minax attempts from CP7 on 2026-11-14 (20:35–20:56 Pacific) did not get a Ring-safe castle entry: the Pangea courtyard doors are 255-HP guards; a 0xfc thief can occupy the door on the same turn a guard is killed (try 32 killed a 0x34 at 9045 hits, then occ became 0xfc before the step); fighting that thief can steal Ztats slot 0, the Ring (original behavior per the 14 Nov thief-economy audit — kill-reward index 0 awards no Ring, but a steal can take slot 0). Try 8 entered MAPX03 at 7099 hits with ring 0 after four steals and was discarded unsaved. All four doors have four refill neighbours; north is still the shortest grass approach. The Ring can be re-earned for 500 gold at the MAPX32 0x82 clerk if quest flag 0x36 is set (the flag is not cleared by a steal; the reward overwrites item 0 to 1). Outdoor coin hunts after CP7 (including a 21:16 pad that lost the Ring unsaved, then a clean resume and Q of the 9907/840/515 state, and later hunts with 0 kills) have not yet produced a Strange Coin, so N)egate Time is not yet available for the gate. | Get 3–4 Strange Coins safely from the current official Q, then run the official Minax fight with N)egate Time at the north gate and the reworked driver; let destroy/Earth/flyover play fully, and keep evidence (ending screenshots, logs, all checkpoint saves). Then re-evaluate stand-ins before any GO. |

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
  character, generation with bell restart/ignored keys/race quirk/backspace, Q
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
- [ ] Reach Minax; survive original encounter rules; trigger and verify ending. (Castle entered once; first official attempt died unsaved. A second official attempt is prepared, but coins for a gate freeze have not been secured. Ending not reached.)
- [ ] Repeat critical checkpoints with save/relaunch/resume, including before ending. (01–07 exist and have been resumed; a pre-ending Q after a successful Minax approach has not happened.)
- [ ] Verify no original master files changed and no original data packaged.

Only this completed run, together with passing regressions and no remaining
progression-blocking stand-ins, permits “full working engine.” It has NOT happened.

Remaining stand-ins and presentation gaps (none of these are waived):

- Ending text is shown in the window title, not the original text panel.
- Flyover timing versus DOS/DOSBox is not measured (§22).
- Title intro pictures are missing.
- The D demonstration is missing.
- Sound is not implemented.
- Glyphs use a public-domain 8×8 font, not the BIOS/CGA font.
- Starfield visuals are not reproduced.
- Message-area scrolling and long-clue presentation are not at parity.
- Dungeon monster-picture output is not fixture-compared.
- Direction idle timeouts are unimplemented.
- Some letters below ground remain provisional.
- CGA view colours and the original text panel are not at parity.
- Windows/macOS packaged interactive play is not verified.
- The official packaged Minax slay and ending have not been recorded yet.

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

## Next bounded milestone

From the current official Q (2026-11-14 21:16:11 Pacific, MAPX30 (34,21),
9907/840/515, Ring 1, coins 0), get 3–4 Strange Coins by a safe, isolated
thief fight without Q-saving a ringless or worse-item state (re-earn the Ring
at MAPX32 first if a steal happens and gold allows). Then run the official
Minax fight on AppImage `9884450` with the reworked `minax()` driver, N)egating
Time at the north gate so the door kill and step finish before a thief or
guard walks onto the tile: follow her after each
teleport by the verified swap rule (new position is the old x/y transposed),
avoid multi-guard volleys, take the shortest safe path, and do not Q inside
the castle. If a fidelity question comes up (teleport, castle volleys, aura),
verify it against the original before blaming the driver. When she dies, let
destroy / Earth / flyover play fully and keep screenshots under
`runs/run1/ending/`, plus logs and all checkpoint saves. Then re-evaluate
this document. The title intro pictures, the D demonstration, sound, fonts,
and DOSBox pacing measurement remain open. Keep every step evidence-backed.
Do not declare GO while stand-ins remain.
