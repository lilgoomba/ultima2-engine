# Full working-engine release readiness

Status: **NO-GO / incomplete**, plane-flight milestone (2026-11-08).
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
| Overhead A/combat/monster phases/equipment/rewards/statuses/spawns | REFERENCE + TESTED; STAGED GUI | Survival/economy progression; Minax explicitly excluded; RNG clock timing not identical |
| R/W/M selection, ownership, thresholds, costs/persistence | REFERENCE + TESTED; STAGED GUI | Natural acquisition of required equipment; M is ready, not cast |
| Retail prices, stock, payment, delivery/overflow, class gates | REFERENCE + TESTED; STAGED GUI | Natural economy route; no invented service fallbacks |
| Pub/oracle/tribute/O/hotel training | REFERENCE + TESTED; STAGED GUI | Long clues must be readable; original sound/pacing not implemented |
| NPC TLK binding/fixed responses | REFERENCE + TESTED on owned NPCs | Missing/invalid selectors fail closed, not unchecked original reads; visual wrapping/pacing not parity tested |
| Ring flag, ring/quest-sword/weapon-gift reward transactions | REFERENCE + TESTED, staged persistence | Legitimately reach/earn prerequisites and obtain rewards without state edits |
| Ground B/X and horse/ship/plane/rocket movement | REFERENCE + TESTED; STAGED GUI | Natural required-item acquisition; original invalid seam coordinates normalized to equivalent bounded tile |
| L plane launch / modal flight / landing | REFERENCE + TESTED per poll; STAGED GUI; **HOST CADENCE STAND-IN** | Match original calibrated speed/input buffering and review normal-desktop presentation; natural route |
| Ship cannons | **MISSING** | Original targeting/range/damage/costs/integration |
| Rocket/space, coordinates/planet arrivals and return | **MISSING**;2,299 bounded original control paths studied | Full navigation/off-course/starfield sequencing, runtime planet tables, landing scan, world/MON loads and saves |
| Dungeons/towers | **STAND-IN** top-down diagnostic | Original first-person orientation, entrances/ladders, light, traps, chests/rewards, secrets, foes/turns |
| Casting/spells | **MISSING** | Original class/location/ownership/target/consumption/effects/invalid cases |
| Overhead U Unlock / airport approach | REFERENCE + TESTED; STAGED GUI | Natural keys/combat survival; border reads fail closed; direction idle timeout unimplemented |
| Other commands/items (steal, use/jimmy/view etc.) | **MISSING / UNTESTED** | Audit original dispatch and progression-critical commands, including dungeon U; no guessed substitutions |
| Character creation/name/sex/race/class/stats/start | **MISSING**, untracked draft not integrated | Independently verify and expose creation; full initialized record and chosen equipment |
| Death/restart menu and recovery | **MISSING / STAND-IN** | Original death flow; current death blocks saving |
| Minax fight, counters/teleports, ending and win state | **MISSING** | Original prerequisites and encounter/ending behavior |
| Fresh-character-to-Minax packaged run | **UNTESTED, blocked** | Complete the mandatory run below, without cheats |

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
- [ ] Original calibrated flight cadence/input buffering and presentation parity
  (current100ms host period is an explicit stand-in, not a verified DOS speed).
- [ ] Natural resource starvation/death/restart and save recovery exercised in GUI.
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

- [ ] Create character through UI; verify chosen stats/start/equipment against original.
- [ ] Survive, earn food/gold/equipment, transact and converse naturally.
- [ ] Use time doors to reach required eras; save, exit/relaunch, resume en route.
- [ ] Acquire required keys/tools/vehicle items legitimately; board/use/disembark.
- [ ] Complete necessary dungeon/tower and spell/item progression authentically.
- [ ] Launch, navigate to required planets, land, converse/earn prerequisite,
  return; save/resume without losing craft, map mutations or quest state.
- [ ] Obtain the ring and required weapon/other prerequisites by actual transactions.
- [ ] Reach Minax; survive original encounter rules; trigger and verify ending.
- [ ] Repeat critical checkpoints with save/relaunch/resume, including before ending.
- [ ] Verify no original master files changed and no original data packaged.

Only this completed run, together with passing regressions and no remaining
progression-blocking stand-ins, permits “full working engine.” It has NOT happened.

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
```

Optional external original-execution fixtures (never commit them) are enabled
by `U2_COMBAT_REFERENCE`, `U2_EQUIPMENT_REFERENCE`, `U2_SHOP_REFERENCE`,
`U2_SHOP_DISPATCH`, `U2_SERVICE_REFERENCE`, `U2_NPC_REFERENCE`,
`U2_TRANSPORT_REFERENCE`, `U2_FLIGHT_REFERENCE`, `U2_UNLOCK_REFERENCE`,
with `U2_GAME_DIR`.
Local reference artifacts for this milestone live outside the repo in
`/tmp/u2-reference-flight-nov8/`; temporary paths are not archival evidence.
Record exact comparison counts and CI/artifact URLs/hashes in milestone reports.
CI must be observed green for the pushed commit; Linux/Windows green does not
mean owned-data/reference tests ran there. Compare owned-file and draft hashes
before/after. The GUI harness writes only a new temporary directory and checks
all original hashes; retained temp logs/screenshots assist failure diagnosis.

## Next bounded milestone

Implement a verified coherent rocket/space trip, including runtime coordinate
tables, initial/H fuel, armour/off-course gates, navigation, landing scan, world
loading/return bookkeeping and persistence. Required items have a verified thief
reward source, but the natural route is untested; overhead G remains unaudited.
Resolve the plane host-cadence stand-in; plane functionality alone does not
unblock the ring quest. Character
creation, dungeon/spell/item command audit and Minax must follow before the
mandatory full progression run. Keep every step evidence-backed and bounded.
