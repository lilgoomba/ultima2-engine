#!/usr/bin/env python3
"""Build the Enhanced first-person dungeon / tower art (assets/enhanced/dungeon).

Reused from the ultima1-engine enhanced pack (CC BY-SA 4.0, copied as-is):
stone wall, door, floor, ceiling, ladder, ceiling / floor holes, chest, and
the orc, viper, carrion creeper, gremlin, daemon and balron sprites.

New for ultima2-engine (same license; made here with Pillow, no Origin art
as input): the ghost (Ultima II's torch-snuffing dungeon creature, drawn
from the U1 wraith: re-coloured pale, made translucent and wisped at the
hem) and the tower theme: sandstone brick walls, a plank floor, a beamed
ceiling and an iron-banded oak door.

Run: python3 tools/gen_enhanced_dungeon.py [path-to-ultima1-engine]
"""
from __future__ import annotations

import random
import shutil
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "enhanced" / "dungeon"
U1 = Path(sys.argv[1] if len(sys.argv) > 1 else "/workspace/ultima1-engine") / "assets" / "enhanced" / "dungeon"

REUSE = {
    "wall.png": "wall.png",
    "door.png": "door.png",
    "floor.png": "floor.png",
    "ceiling.png": "ceiling.png",
    "ladder.png": "ladder.png",
    "hole_up.png": "hole_up.png",
    "hole_down.png": "hole_down.png",
    "chest.png": "chest.png",
    "m07.png": "orc.png",
    "m06.png": "viper.png",
    "m14.png": "carrion_creeper.png",
    "m16.png": "gremlin.png",
    "m23.png": "daemon.png",
    "m24.png": "balron.png",
}


def ghost(wraith: Image.Image) -> Image.Image:
    """A pale, translucent spirit from the wraith's silhouette."""
    src = wraith.convert("RGBA")
    w, h = src.size
    out = Image.new("RGBA", (w, h))
    sp, dp = src.load(), out.load()
    for y in range(h):
        # fade out over the lower third, with a wavy hem
        fade = 1.0
        hem = 0.62 * h
        if y > hem:
            fade = max(0.0, 1.0 - (y - hem) / (h - hem))
        for x in range(w):
            r, g, b, a = sp[x, y]
            if a == 0:
                continue
            lum = (r * 30 + g * 59 + b * 11) / 100
            v = min(255, int(110 + lum * 1.05))
            wave = 0.85 + 0.15 * ((x * 7 + y * 3) % 11) / 10
            alpha = int(a * 0.78 * fade * wave)
            if alpha <= 6:
                continue
            dp[x, y] = (int(v * 0.86), int(v * 0.94), min(255, v + 18), alpha)
    # glowing eyes: the two brightest pixels' neighbourhood in the hood
    eyes = sorted(((sp[x, y][0] + sp[x, y][1] + sp[x, y][2], x, y) for y in range(int(h * 0.12), int(h * 0.35)) for x in range(w) if sp[x, y][3] > 0), reverse=True)[:2]
    for _, x, y in eyes:
        for ex in (x - 1, x, x + 1):
            if 0 <= ex < w:
                dp[ex, y] = (170, 255, 230, 255)
    return out


def brick_wall(w=192, h=96, seed=4) -> Image.Image:
    rnd = random.Random(seed)
    im = Image.new("RGBA", (w, h), (52, 40, 28, 255))
    d = ImageDraw.Draw(im)
    bh, bw = 12, 32
    for row in range(h // bh):
        off = (bw // 2) if row % 2 else 0
        for col in range(-1, w // bw + 1):
            x0, y0 = col * bw + off, row * bh
            base = rnd.randint(-14, 14)
            c = (138 + base, 106 + base, 70 + base // 2, 255)
            d.rectangle([x0 + 1, y0 + 1, x0 + bw - 2, y0 + bh - 2], fill=c)
            d.line([x0 + 1, y0 + 1, x0 + bw - 2, y0 + 1], fill=(min(255, c[0] + 28), min(255, c[1] + 24), min(255, c[2] + 16), 255))
            d.line([x0 + 1, y0 + bh - 2, x0 + bw - 2, y0 + bh - 2], fill=(c[0] - 40, c[1] - 36, c[2] - 26, 255))
            for _ in range(10):
                px, py = rnd.randint(x0 + 2, x0 + bw - 3), rnd.randint(y0 + 2, y0 + bh - 3)
                if 0 <= px < w:
                    k = rnd.randint(-22, 10)
                    d.point((px, py), fill=(c[0] + k, c[1] + k, c[2] + k, 255))
    return im


def planks(w=64, h=64, seed=9, beams=False) -> Image.Image:
    rnd = random.Random(seed)
    im = Image.new("RGBA", (w, h), (46, 28, 16, 255))
    d = ImageDraw.Draw(im)
    n = 4
    pw = w // n
    for i in range(n):
        base = rnd.randint(-12, 12)
        c = (92 + base, 58 + base, 32 + base // 2, 255)
        if beams:
            c = (74 + base, 46 + base, 26 + base // 2, 255)
        x0 = i * pw
        d.rectangle([x0 + 1, 0, x0 + pw - 2, h - 1], fill=c)
        d.line([x0 + 1, 0, x0 + 1, h - 1], fill=(c[0] + 26, c[1] + 18, c[2] + 10, 255))
        for _ in range(5):
            gx = rnd.randint(x0 + 3, x0 + pw - 4)
            d.line([gx, rnd.randint(0, h // 2), gx, rnd.randint(h // 2, h - 1)], fill=(c[0] - 22, c[1] - 16, c[2] - 10, 255))
        if not beams:
            jy = rnd.randint(8, h - 8)
            d.line([x0 + 1, jy, x0 + pw - 2, jy], fill=(40, 24, 14, 255))
            d.point((x0 + 4, jy - 3), fill=(30, 30, 34, 255))
    if beams:
        d.rectangle([0, h // 2 - 5, w - 1, h // 2 + 5], fill=(64, 38, 22, 255))
        d.line([0, h // 2 - 5, w - 1, h // 2 - 5], fill=(110, 70, 40, 255))
    return im


def tower_door(src: Image.Image) -> Image.Image:
    """The oak door re-toned warmer with brass fittings for the tower."""
    im = src.convert("RGBA")
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            if abs(r - g) < 14 and abs(g - b) < 14 and r < 120:
                # iron -> darkened brass
                px[x, y] = (min(255, int(r * 1.35 + 20)), min(255, int(g * 1.15 + 12)), int(b * 0.7), a)
            else:
                px[x, y] = (min(255, int(r * 1.12 + 8)), min(255, int(g * 1.02 + 4)), int(b * 0.9), a)
    return im


def main():
    if not U1.is_dir():
        raise SystemExit(f"need the ultima1-engine pack at {U1}")
    OUT.mkdir(parents=True, exist_ok=True)
    for src, dst in REUSE.items():
        shutil.copyfile(U1 / src, OUT / dst)
    ghost(Image.open(U1 / "m18.png")).save(OUT / "ghost.png")
    brick_wall().save(OUT / "tower_wall.png")
    planks().save(OUT / "tower_floor.png")
    planks(seed=21, beams=True).save(OUT / "tower_ceiling.png")
    tower_door(Image.open(U1 / "door.png")).save(OUT / "tower_door.png")
    for p in sorted(OUT.glob("*.png")):
        print(p.relative_to(ROOT), Image.open(p).size)


if __name__ == "__main__":
    main()
