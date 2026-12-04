# Uncheated playthrough: checkpoints to win

The engine is not called complete until one fresh character, created through the
title menu of the packaged AppImage, reaches the Minax ending using only normal
commands, with a save (Q), quit and resume verified at every checkpoint below.
No PLAYER/map edits, no staged files, no debug commands. Dying is allowed: the
original never saves on death, so play resumes from the last Q like a player
would. The read-only observation file (`U2_OBSERVE`) only reports what the
screen shows; it adds no command.

The list below was derived from the owned game data and the original program's
logic (time-door table, planet table, shop/service rules, item checks, the
Minax castle), not from a walkthrough. Exact squares, coordinates and the
driver live outside the repository (`/workspace/u2-reference/playthrough/`,
`ROUTE.md` there), because they are read from the owned files.

| # | Checkpoint | Why it is required (original rule) | Evidence saved |
|---|---|---|---|
| 1 | Character created | 90 points; the start record (Earth 1990, 400 hits/food/gold) | save, observation, screenshots |
| 2 | Resources gathered on Earth | Ankh (boarding a rocket), Brass Button (plane flight), Tri-lithium x4 (one per launch and per hyperwarp, two trips), Reflect armour worn (rockets explode with less), a usable weapon, gold for the ring (500) and food; hit points from the king's tribute | save + inventory |
| 3 | Plane obtained | The era-4 airport stands on land that the only era-4 time door does not reach on foot; a plane must come through a door from an era where the door square is taxiable | save |
| 4 | Airport reached (era 4) | Rockets are only in that settlement | save |
| 5 | Landed on Planet X | Hyperwarp to the planet table's tenth entry; land on grass during the scan | save |
| 6 | Ring quest earned | Talking to the quest giver in that planet's castle sets the quest flag (planet state and castle checked) | save after leaving |
| 7 | Back on Earth | Launch, hyperwarp home, land | save |
| 8 | Ring (and optional quick sword) | Offer at least 500 gold to the two special people in the era-3 town; the ring needs the quest flag | save + inventory |
| 9 | Era 0 (Pangea) | The Minax castle is only on the era-0 map; its approach is guarded | save |
| 10 | Minax slain | Force fields in her castle cost 1000 hits per step without the ring; each hit she survives moves her to the other throne room; she costs 100 hits per turn within three squares | ending screenshots, final save |

Status and evidence are kept in `RELEASE_READINESS.md`.

## 0.1.0-beta.1 validation (2026-12-04, America/Los_Angeles)

Evidence lives outside this repository, under
`/workspace/u2-reference/playthrough/runs/beta/`. A packaged AppImage
run (`ultima2-engine-d556fa3-x86_64.AppImage`) on a private Xvfb and an
isolated XDG (turbo, 0% message delay, God mode off) did the following:

- Created a new character with the cursor-key creator and verified
  Q / quit / relaunch / P (`fresh/checkpoints/01-fresh-created`).
- Copied official checkpoint 11 (hash unchanged on the official FILE),
  verified the same resume, taxied a time door to the Pangea castle
  grass, and attempted an uncheated Minax fight: two of five Phaser
  blows landed; the harness then aborted alive. There is no ending
  screenshot from this run.

A full fresh-character-to-Minax grind was not repeated; checkpoints
01–11 above remain the official record of that path.
