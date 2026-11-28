#!/usr/bin/env python3
"""Finish generated or reused pictures into 32x32 pack tiles.

U1 method (docs/DEVELOPING.md): pictures are made from text descriptions
(no original Origin tiles as input), cut to the pixel grid, and
hand-finished with Pillow. This script: scales 16x16 town patterns with
Scale2x/EPX, recentres and resizes generated sprites, optional hue
shifts, and writes the 32x32 PNGs used by assets/enhanced.

The U1 pack itself is original CC-BY-SA 4.0 work; we reuse those files
as-is or with the transforms below. Generated pictures are also original.
"""
from __future__ import annotations

import shutil
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "assets" / "enhanced"
U1 = Path("/workspace/ultima1-engine/assets/enhanced")
RAW = Path("/workspace/u2-reference/playthrough/runs/enh-tiles/gen-raw")


def scale2x(im: Image.Image) -> Image.Image:
    """Scale2x / EPX (same rule as the engine's pixel-art scaler)."""
    src = im.convert("RGBA")
    w, h = src.size
    px = src.load()
    out = Image.new("RGBA", (w * 2, h * 2))
    d = out.load()
    def at(x, y):
        if 0 <= x < w and 0 <= y < h:
            return px[x, y]
        return (0, 0, 0, 0)
    for y in range(h):
        for x in range(w):
            p = px[x, y]
            a, b, c, e = at(x, y - 1), at(x - 1, y), at(x + 1, y), at(x, y + 1)
            p0 = p1 = p2 = p3 = p
            if a == b and a != c and b != e:
                p0 = a
            if a == c and a != b and c != e:
                p1 = a
            if b == e and b != a and e != c:
                p2 = e
            if c == e and c != a and e != b:
                p3 = e
            d[x * 2, y * 2] = p0
            d[x * 2 + 1, y * 2] = p1
            d[x * 2, y * 2 + 1] = p2
            d[x * 2 + 1, y * 2 + 1] = p3
    return out


def tile2x(im: Image.Image) -> Image.Image:
    """Repeat a 16x16 seamless tile into 32x32."""
    im = im.convert("RGBA")
    out = Image.new("RGBA", (32, 32))
    for y in (0, 16):
        for x in (0, 16):
            out.paste(im, (x, y))
    return out


def hue_shift(im: Image.Image, deg: float, sat=1.0) -> Image.Image:
    import colorsys
    im = im.convert("RGBA")
    px = im.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            hls = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
            nh = (hls[0] + deg / 360.0) % 1.0
            s = min(1.0, hls[2] * sat) if False else min(1.0, hls[2] * sat)
            # hls is (h, l, s)
            nr, ng, nb = colorsys.hls_to_rgb(nh, hls[1], min(1.0, hls[2] * sat))
            px[x, y] = (int(nr * 255), int(ng * 255), int(nb * 255), a)
    return im


def recolor_ness_to_green(im: Image.Image) -> Image.Image:
    """Shift the U1 Ness creature's reds toward the U2 sea-monster green."""
    im = im.convert("RGBA")
    px = im.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            # reddish / brown body -> green
            if r > g + 10 and r > b:
                px[x, y] = (min(255, int(g * 0.7 + 20)), min(255, int(r * 0.75 + g * 0.2)), min(255, int(b * 0.6 + 20)), a)
            elif r > 80 and abs(r - g) < 40 and b < r * 0.7:
                px[x, y] = (min(255, int(g * 0.5)), min(255, r), min(255, int(b * 0.8)), a)
    return im


def tint_brick_red(im: Image.Image) -> Image.Image:
    """Turn U1 grey brick into the red brick road U2 uses."""
    im = im.convert("RGBA")
    px = im.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            # keep grout darker; shift body toward clay red
            lum = (r + g + b) / 3
            if lum < 50:
                px[x, y] = (40, 22, 18, a)
            else:
                px[x, y] = (min(255, int(lum * 1.15 + 40)), min(255, int(lum * 0.45 + 10)), min(255, int(lum * 0.30)), a)
    return im


def fit_sprite(im: Image.Image, size=32, pad=1) -> Image.Image:
    """Crop to opaque pixels, leave a 1px margin, fit into size x size."""
    im = im.convert("RGBA")
    bbox = im.split()[-1].getbbox()
    if not bbox:
        return Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cropped = im.crop(bbox)
    cw, ch = cropped.size
    inner = size - pad * 2
    scale = min(inner / cw, inner / ch)
    nw, nh = max(1, int(round(cw * scale))), max(1, int(round(ch * scale)))
    # For already-small pixel art, prefer nearest; for large generated art, box then nearest.
    if cw > size * 2 or ch > size * 2:
        cropped = cropped.resize((nw, nh), Image.Resampling.BOX)
        # snap softly by a second nearest pass if we overshot
        if cropped.size != (nw, nh):
            cropped = cropped.resize((nw, nh), Image.Resampling.NEAREST)
    else:
        cropped = cropped.resize((nw, nh), Image.Resampling.NEAREST)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(cropped, ((size - nw) // 2, (size - nh) // 2), cropped)
    return out


def knock_out_bg(im: Image.Image, corner_tol=28) -> Image.Image:
    """Treat near-corner background (often mid-grey or white) as transparent."""
    im = im.convert("RGBA")
    w, h = im.size
    px = im.load()
    samples = [px[0, 0], px[w - 1, 0], px[0, h - 1], px[w - 1, h - 1]]
    # If corners disagree a lot, don't punch.
    def dist(a, b):
        return sum(abs(a[i] - b[i]) for i in range(3))
    if max(dist(samples[0], s) for s in samples[1:]) > 80:
        return im
    bg = tuple(sum(s[i] for s in samples) // 4 for i in range(3))
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if dist((r, g, b), bg) <= corner_tol:
                px[x, y] = (r, g, b, 0)
    return im


def save(im: Image.Image, path: Path):
    path.parent.mkdir(parents=True, exist_ok=True)
    im.convert("RGBA").save(path)
    print(f"wrote {path.relative_to(ROOT)} {im.size}")


def finish_generated(name: str, dest: Path, knock=True):
    # accept a few filename variants from the image tool
    cands = list(RAW.glob(f"{name}*.png")) + list(RAW.glob(f"*{name}*.png"))
    # also look at common tool output dirs later if needed
    if not cands:
        print(f"skip, no raw for {name}")
        return False
    src = max(cands, key=lambda p: p.stat().st_mtime)
    im = Image.open(src)
    if knock:
        im = knock_out_bg(im)
    save(fit_sprite(im), dest)
    return True


def main():
    # 16x16 town patterns -> 32x32 by repeating (already seamless)
    wall = tile2x(Image.open(PACK / "town/wall.png"))
    save(wall, PACK / "world/wall.png")
    road = tile2x(tint_brick_red(Image.open(PACK / "town/brick.png")))
    save(road, PACK / "world/road.png")

    for src, dst in [
        ("town/counterb.png", "world/counter.png"),
        ("town/counter10.png", "world/counter_right.png"),
        ("town/counterf.png", "world/counter_left.png"),
    ]:
        save(scale2x(Image.open(PACK / src)), PACK / dst)

    # Sea monster: green-shifted U1 Ness
    for frame in (0, 1):
        ness = Image.open(PACK / f"world/mon_ness{frame}.png")
        save(recolor_ness_to_green(ness), PACK / f"world/sea_monster{frame}.png")

    # Optional generated tiles
    generated = {
        "swamp": PACK / "world/swamp.png",
        "village": PACK / "world/village.png",
        "tower": PACK / "world/tower.png",
        "daemon": PACK / "world/daemon.png",
        "devil": PACK / "world/devil.png",
        "balron": PACK / "world/balron.png",
        "minax": PACK / "world/minax.png",
        "airplane": PACK / "world/veh_plane.png",
        "rocket": PACK / "world/veh_rocket.png",
        "shield": PACK / "world/shield.png",
        "sword": PACK / "world/sword.png",
        "forcefield0": PACK / "world/force0.png",
        "forcefield1": PACK / "world/force1.png",
        "moongate": PACK / "world/moongate.png",
        # Guard is a hand-pixelled armored soldier (not regenerated from
        # gen-raw). Keep world/guard.png out of this list.
        "jester": PACK / "world/jester.png",
        "shopkeep": PACK / "world/shopkeep.png",
        "king": PACK / "world/king.png",
        "fighter": PACK / "world/fighter.png",
        "cleric": PACK / "world/cleric.png",
        "mage": PACK / "world/mage.png",
        "thief": PACK / "world/thief.png",
    }
    # Terrain features should keep an opaque ground; knock-out only sprites.
    terrain = {"swamp", "village", "tower", "forcefield0", "forcefield1", "moongate", "road"}
    for name, dest in generated.items():
        finish_generated(name, dest, knock=name not in terrain)

    # Fighter falls back to the U1 player if no generated fighter arrived.
    if not (PACK / "world/fighter.png").exists():
        shutil.copyfile(PACK / "world/player.png", PACK / "world/fighter.png")
        print("fighter <- player fallback")


if __name__ == "__main__":
    main()
