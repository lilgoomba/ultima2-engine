#!/usr/bin/env python3
"""Draws the engine's icon (packaging/ultima2-engine.png): our own 16-bit
style pixel art, a glowing time-door ring around a tiny world on a dusk
sky, inside a dark-outlined rounded tile. Nothing in it comes from the
original game. CC-BY-SA 4.0.
Needs Pillow."""
from PIL import Image

N = 32
img = Image.new("RGBA", (N, N), (0, 0, 0, 0))
px = img.load()
OUT = (20, 16, 32, 255)

def inside(x, y, r=5):
    cx = min(max(x, r), N - 1 - r)
    cy = min(max(y, r), N - 1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r

SKY = [(28, 24, 72), (64, 36, 110), (140, 56, 100), (220, 120, 80)]
for y in range(N):
    for x in range(N):
        if not inside(x, y):
            continue
        f = y / 22 * (len(SKY) - 1)
        i = min(int(f), len(SKY) - 2)
        frac = f - i
        c = SKY[i + 1] if (frac > 0.5) ^ ((x + y) % 2 == 0 and abs(frac - 0.5) < 0.2) else SKY[i]
        px[x, y] = c + (255,)

for x, y in [(5, 3), (11, 2), (22, 4), (27, 8), (18, 3), (8, 7)]:
    if inside(x, y):
        px[x, y] = (255, 246, 210, 255)

def put(x, y, c):
    if 0 <= x < N and 0 <= y < N and inside(x, y):
        px[x, y] = c + (255,) if len(c) == 3 else c

# Tiny world (ocean + a green land blob), original placeholder, not Earth.
for y in range(N):
    for x in range(N):
        dx, dy = x - 16, y - 17
        if dx * dx + dy * dy <= 6 * 6:
            land = (dx + 2) ** 2 + (dy + 1) ** 2 <= 4 * 4 and dy < 3
            put(x, y, (48, 140, 64) if land else (32, 64, 170))

# Time-door ring.
RING1, RING2, RING3 = (255, 220, 120), (220, 140, 40), (120, 60, 20)
for y in range(N):
    for x in range(N):
        dx, dy = x - 16, y - 17
        r2 = dx * dx + dy * dy
        if 7 * 7 <= r2 <= 9 * 9:
            put(x, y, RING1 if r2 <= 8 * 8 else RING2)
        elif 9 * 9 < r2 <= 10 * 10:
            put(x, y, RING3)

# Outline of the rounded tile.
for y in range(N):
    for x in range(N):
        if inside(x, y) and not inside(x, y, r=4):
            if (x - 16) ** 2 + (y - 16) ** 2 > 12:
                near = any(not inside(x + dx, y + dy) for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)))
                if near:
                    put(x, y, OUT[:3])

img.save(Path_out := __import__("pathlib").Path(__file__).with_name("ultima2-engine.png"))
print("wrote", Path_out)
