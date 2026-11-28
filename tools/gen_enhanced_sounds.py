#!/usr/bin/env python3
"""Synthesizes the Ultima II-only enhanced sound effects (assets/enhanced/sounds).

Every file is generated from scratch by this script (oscillators, seeded noise,
filters, envelopes and echo, in the style of a 16-bit console sound chip): no
recordings, samples, sound libraries or original game audio. The sounds that
Ultima I also has are reused from ultima1-engine's pack (see CREDITS there).

Usage: python3 tools/gen_enhanced_sounds.py [out_dir]   (default assets/enhanced/sounds)
Output: 22050 Hz mono 16-bit PCM WAV, deterministic. CC-BY-SA 4.0.
"""
import sys
import wave
from pathlib import Path

import numpy as np

SR = 22050
BEEP = 6000.0  # the speaker wave's amplitude in the engine (loudness reference)


def t_of(sec):
    return np.arange(int(sec * SR)) / SR


def phase(freq):
    return 2 * np.pi * np.cumsum(freq) / SR


def sine(freq):
    return np.sin(phase(freq))


def square(freq, duty=0.5):
    return np.where((phase(freq) / (2 * np.pi)) % 1.0 < duty, 1.0, -1.0)


def saw(freq):
    return 2 * ((phase(freq) / (2 * np.pi)) % 1.0) - 1


def noise(sec, seed):
    return np.random.RandomState(seed).uniform(-1, 1, int(sec * SR))


def lowpass(x, cutoff):
    cutoff = np.broadcast_to(np.asarray(cutoff, dtype=float), x.shape)
    a = 1 - np.exp(-2 * np.pi * cutoff / SR)
    y = np.zeros_like(x)
    acc = 0.0
    for i in range(len(x)):
        acc += (x[i] - acc) * a[i]
        y[i] = acc
    return y


def highpass(x, cutoff):
    return x - lowpass(x, cutoff)


def expdecay(sec, rate):
    return np.exp(-t_of(sec) * rate)


def fade(x, ms=6):
    n = min(len(x) // 2, int(SR * ms / 1000))
    if n:
        x = x.copy()
        x[:n] *= np.linspace(0, 1, n)
        x[-n:] *= np.linspace(1, 0, n)
    return x


def echo(x, delay, fb, taps, tail=0.0):
    d = int(delay * SR)
    out = np.concatenate([x, np.zeros(d * taps + int(tail * SR))])
    for k in range(1, taps + 1):
        out[k * d : k * d + len(x)] += x * (fb**k)
    return out


def sweep(f0, f1, sec, expo=True):
    t = np.linspace(0, 1, int(sec * SR))
    return f0 * (f1 / f0) ** t if expo else f0 + (f1 - f0) * t


def loudness(s):
    w = max(1, min(len(s), SR // 20))
    sq = s.astype(np.float64) ** 2
    c = np.concatenate([[0], np.cumsum(sq)])
    return float(np.sqrt(((c[w:] - c[:-w]) / w).max()))


def level(x, target):
    """Scale so the loudest 50 ms has RMS `target` (the Ultima I rule), peak <= 2*BEEP."""
    x = fade(x)
    l = loudness(x)
    x = x * (target / max(l, 1e-9))
    peak = np.abs(x).max()
    if peak > 2 * BEEP * 0.98:
        x *= 2 * BEEP * 0.98 / peak
    return np.round(x).astype(np.int16)


def write(path, s):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(s.tobytes())


def mix(*parts):
    items = [(p, 0.0) if not isinstance(p, tuple) else p for p in parts]
    n = max(int(at * SR) + len(p) for p, at in items)
    out = np.zeros(n)
    for p, at in items:
        s = int(at * SR)
        out[s : s + len(p)] += p
    return out


LOUD = 0.8 * BEEP  # replaces an original beep
QUIET = 0.3 * BEEP  # the original is silent here
MID = 0.45 * BEEP  # bigger silent-original events (still under the beeps)


def thud():
    t = t_of(0.13)
    body = sine(sweep(110, 48, 0.13)) * np.exp(-t * 14)
    click = lowpass(noise(0.13, 1), 1800) * np.exp(-t * 90) * 0.4
    return body + click


def trap():
    zing = square(sweep(260, 1700, 0.30), 0.25) * np.linspace(0.3, 1, int(0.30 * SR))
    snap = highpass(noise(0.08, 2), 1500) * np.exp(-t_of(0.08) * 45)
    t = t_of(0.35)
    twang = (sine(sweep(420, 380, 0.35)) + 0.5 * sine(sweep(840, 760, 0.35))) * np.exp(-t * 11)
    return mix(zing, (snap, 0.28), (twang, 0.30))


def cannon():
    t = t_of(0.55)
    boom = lowpass(noise(0.55, 3), np.linspace(2200, 160, len(t))) * np.exp(-t * 7)
    thump = sine(sweep(85, 32, 0.55)) * np.exp(-t * 9) * 1.2
    crack = highpass(noise(0.05, 4), 2500) * np.exp(-t_of(0.05) * 60)
    return mix(boom, thump, crack)


def ward():
    t = t_of(0.8)
    f = 880.0
    bell = sum(a * sine(np.full(len(t), f * r)) for r, a in [(1, 1.0), (1.5, 0.6), (2.01, 0.5), (2.99, 0.3)])
    bell = bell * np.exp(-t * 4.2) * (1 + 0.25 * np.sin(2 * np.pi * 9 * t))
    return echo(bell, 0.11, 0.35, 3)


def minax_cry():
    t = t_of(1.1)
    f = sweep(720, 170, 1.1) * (1 + 0.04 * np.sin(2 * np.pi * 7 * t) * (1 + 3 * t))
    v = (saw(f) * 0.6 + square(f * 1.005, 0.3) * 0.4)
    v = lowpass(v, np.linspace(3200, 500, len(t))) * np.exp(-t * 1.7) * np.minimum(1, t * 40)
    return echo(v, 0.19, 0.3, 3)


def force():
    t = t_of(0.4)
    wob = sine(np.full(len(t), 110) + 40 * np.sin(2 * np.pi * 13 * t))
    whoosh = lowpass(noise(0.4, 5), sweep(300, 1400, 0.4) * 1.0) * np.sin(np.pi * t / 0.4)
    return (wob * 0.9 + whoosh * 0.8) * np.exp(-t * 4.0)


def door():
    t = t_of(0.28)
    creak = saw(sweep(240, 170, 0.18)) * np.exp(-t_of(0.18) * 9) * 0.35
    thunk = sine(sweep(150, 80, 0.12)) * np.exp(-t_of(0.12) * 30)
    knock = lowpass(noise(0.12, 6), 1400) * np.exp(-t_of(0.12) * 50) * 0.6
    return mix(creak, (thunk, 0.12), (knock, 0.12))


def coin():
    a = square(np.full(int(0.07 * SR), 1319.0), 0.25) * np.exp(-t_of(0.07) * 18)
    b = square(np.full(int(0.2 * SR), 1760.0), 0.25) * np.exp(-t_of(0.2) * 12)
    return echo(mix(a, (b, 0.07)), 0.09, 0.3, 2)


def time_door():
    sec = 1.7
    t = t_of(sec)
    base = sweep(180, 2400, sec)
    layers = sum(sine(base * r) * a for r, a in [(1, 1.0), (1.5, 0.5), (2.0, 0.35), (1.003, 0.8)])
    layers = layers * (1 + 0.4 * np.sin(2 * np.pi * 8 * t)) * np.sin(np.pi * np.minimum(1, t / sec) ** 0.8)
    chime_t = t_of(0.6)
    chime = (sine(np.full(len(chime_t), 1568.0)) + 0.4 * sine(np.full(len(chime_t), 2352.0))) * np.exp(-chime_t * 5)
    return echo(mix(layers * 0.6, (chime, 1.35)), 0.16, 0.35, 3)


def rocket_launch():
    sec = 2.6
    t = t_of(sec)
    swell = np.minimum(1, t / 1.6) ** 1.5 * np.exp(-np.maximum(0, t - 1.9) * 2.2)
    rumble = lowpass(noise(sec, 7), sweep(250, 1800, sec)) * swell
    tone = sine(sweep(38, 170, sec)) * swell
    crackle = highpass(noise(sec, 8), 3500) * (np.random.RandomState(9).uniform(size=len(t)) > 0.97) * swell * 0.8
    return rumble * 0.9 + tone * 0.9 + crackle


def landing():
    sec = 0.95
    t = t_of(sec)
    whine = (saw(sweep(620, 130, sec)) * 0.5 + sine(sweep(310, 65, sec)) * 0.6) * np.exp(-t * 1.2)
    puff = lowpass(noise(sec, 10), np.linspace(2500, 400, len(t))) * np.exp(-t * 2.5) * 0.5
    td = t_of(0.2)
    touch = sine(sweep(120, 55, 0.2)) * np.exp(-td * 22) + lowpass(noise(0.2, 11), 900) * np.exp(-td * 35) * 0.5
    return mix(whine * 0.8, puff, (touch * 1.2, 0.72))[: int(1.0 * SR)]


def plane_takeoff():
    sec = 1.7
    t = t_of(sec)
    f = sweep(62, 190, sec, expo=False)
    prop = saw(f) * (0.65 + 0.35 * np.sin(2 * np.pi * (14 + 14 * t / sec) * t))
    air = lowpass(noise(sec, 12), sweep(500, 2200, sec)) * 0.35
    return lowpass(prop, 1500) * np.minimum(1, t * 6) * (np.minimum(1, t / 0.6) ** 0.7) + air * np.minimum(1, t / 1.0)


def plane_land():
    sec = 1.35
    t = t_of(sec)
    f = sweep(190, 60, sec, expo=False)
    prop = saw(f) * (0.65 + 0.35 * np.sin(2 * np.pi * 18 * np.maximum(0.2, 1 - t / sec) * t))
    air = lowpass(noise(sec, 13), sweep(2000, 400, sec)) * 0.3
    body = lowpass(prop, 1400) * np.exp(-np.maximum(0, t - 0.9) * 5) + air * np.exp(-t * 0.8)
    td = t_of(0.15)
    touch = sine(sweep(110, 60, 0.15)) * np.exp(-td * 25) + lowpass(noise(0.15, 14), 800) * np.exp(-td * 40) * 0.5
    return mix(body, (touch * 1.1, 0.85))


# name -> (generator, target loudness)
NEW = {
    "thud": (thud, LOUD),
    "trap": (trap, LOUD),
    "cannon": (cannon, LOUD),
    "ward": (ward, LOUD),
    "minax_cry": (minax_cry, LOUD),
    "force": (force, LOUD),
    "door": (door, QUIET),
    "coin": (coin, QUIET),
    "time_door": (time_door, MID),
    "rocket_launch": (rocket_launch, MID),
    "landing": (landing, MID),
    "plane_takeoff": (plane_takeoff, MID),
    "plane_land": (plane_land, MID),
}

if __name__ == "__main__":
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "assets/enhanced/sounds"
    out.mkdir(parents=True, exist_ok=True)
    for name, (fn, target) in NEW.items():
        s = level(fn(), target)
        write(out / f"{name}.wav", s)
        print(f"{name:14} {len(s) / SR:5.2f}s  loudness {loudness(s):6.0f}  peak {np.abs(s).max()}")
