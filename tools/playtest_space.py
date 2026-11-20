#!/usr/bin/env python3
"""Staged SDL rocket regression; never a natural progression/visual parity claim.
Usage: xvfb-run -a python3 tools/playtest_space.py APPIMAGE OWNED_GAME_DIR
Planet coordinates are read from the user's EXE at run time, as the engine does.
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
from playtest_services import hashes


def scan_positions(n):
    x = y = 0
    for _ in range(n):
        y = (y + 2) & 63
        if y & 7 == 0:
            x = (x + 1) & 63
        yield (x, y)


def run(app, original):
    before_original = hashes(original)
    root = Path(tempfile.mkdtemp(prefix='u2-space-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    exe = (game / 'ULTIMAII.EXE').read_bytes()
    planet = 3
    coords = [exe[0x7212 + planet], exe[0x721c + planet], exe[0x7226 + planet]]
    save = game / 'PLAYER.U2'
    save.mkdir(exist_ok=True)
    source = save / 'PLAYER' if (save / 'PLAYER').exists() else game / 'PLAYER'
    p = bytearray(source.read_bytes())
    p[0x13:0x15] = bytes([4, 0])            # MAPX40, outdoors
    p[0x15:0x1b] = bytes([0x50]) * 6
    p[0x1b:0x24] = bytes([0x99, 0x99, 0x12, 0x34, 0x56, 0, 0, 0, 0])
    p[0x24:0x26] = bytes([20, 20])
    p[0x2c] = 6                             # ready power armour
    p[0x37:0x3b] = bytes([0, 0, 8, 8])      # Earth planet state, door clock
    p[0xa0:0xb0] = bytes(16)
    p[0xaf] = 0x12                          # Tri-lithium
    p[0xfe:0x100] = bytes([0x28, 0])        # aboard the rocket, X group
    (save / 'PLAYER').write_bytes(p)
    mars = ((save / 'MAPG30') if (save / 'MAPG30').exists() else (game / 'MAPG30')).read_bytes()[:4096]
    before_master = hashes(game, recursive=False)
    env = os.environ.copy()
    env.update(APPIMAGE_EXTRACT_AND_RUN='1', SDL_AUDIODRIVER='dummy')
    env.pop('U2_GAME_DIR', None)
    log = (root / 'app.log').open('w')
    proc = None
    wid = None

    def title():
        return subprocess.check_output(['xdotool', 'getwindowname', wid], text=True).strip()

    def position():
        match = re.search(r'\((\d+),(\d+)\)', title())
        return tuple(map(int, match.groups())) if match else None

    def until(predicate, limit=60):
        deadline = time.monotonic() + limit
        while not predicate():
            if proc.poll() is not None:
                raise RuntimeError('App exited: ' + (root / 'app.log').read_text())
            if time.monotonic() > deadline:
                raise RuntimeError('Timeout: ' + (title() if wid else 'no window'))
            time.sleep(.005)

    def window():
        nonlocal wid
        q = subprocess.run(['xdotool', 'search', '--name', '^ultima2-engine'], capture_output=True, text=True)
        if q.returncode == 0:
            wid = q.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool', 'key', '--window', wid, '--delay', '30', *values])

    def start():
        nonlocal proc, wid
        wid = None
        proc = subprocess.Popen([str(app), '--game-dir', str(game)], env=env, stdout=log, stderr=log)
        until(window)
        subprocess.check_call(['xdotool', 'windowfocus', '--sync', wid])
        # Title menu: P plays the saved game (SPEC §23).
        until(lambda: 'Choice' in title())
        keys('p')
        until(lambda: position() is not None)

    def stop():
        subprocess.check_call(['xdotool', 'keydown', '--window', wid, 'Escape'])
        assert proc.wait(timeout=5) == 0

    try:
        start()
        assert 'MAPX40' in title(), title()
        t0 = time.monotonic()
        keys('l')
        until(lambda: 'Hyperwarp engaged' in title())
        keys('q')                                 # buffered, ignored as a space key
        until(lambda: 'Cmd:' in title() and 'orbiting Earth' in title())
        launch_seconds = time.monotonic() - t0
        assert (save / 'PLAYER').read_bytes() == p  # no save from space
        keys('Left')
        until(lambda: 'Left' in title())
        keys('h')
        until(lambda: 'Xeno=' in title())
        keys('a', *[str(c) for c in coords])
        until(lambda: 'Prepare for Hyperwarp' in title())
        until(lambda: 'Cmd:' in title() and 'orbiting Mars' in title())
        keys('l')
        until(lambda: 'Press Any Key' in title())
        grass = [xy for xy in scan_positions(300) if mars[xy[1] * 64 + xy[0]] & 0x7f == 8]
        target = grass[0]
        until(lambda: position() == target)
        keys('space')
        # 0x3B94 / SPEC §21: a grass landing prints nothing; the scan stops on
        # the cell. A still-running scan would advance within a flight poll.
        landing = None
        deadline = time.monotonic() + 20
        held = 0.0
        last = None
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError('App exited: ' + (root / 'app.log').read_text())
            pos = position()
            title_now = title()
            alive = 'Hits:0' not in title_now and 'is dead' not in title_now
            if pos == target and alive and 'MAPG30' in title_now:
                if last == pos:
                    held += 0.05
                    if held >= 0.35:
                        landing = pos
                        break
                else:
                    held = 0.0
                last = pos
            else:
                held = 0.0
                last = pos
            time.sleep(0.05)
        if landing is None:
            raise RuntimeError('Timeout waiting for grass landing: ' + title())
        keys('q')
        until(lambda: 'One moment please!' in title())
        stop()
        saved = (save / 'PLAYER').read_bytes()
        assert saved[0x13:0x15] == bytes([3, 0]) and saved[0xff] == 1, saved[0x13:0x15]
        assert saved[0x37] == planet
        assert saved[0xaf] == 0x10                # launch and one hyperwarp
        assert saved[0xfe] == 0x28
        assert saved[0x24:0x26] == bytes(landing)
        assert saved[0x33:0x36] == bytes([1, *landing])
        assert saved[0x1d:0x20] == p[0x1d:0x20]   # space costs no food
        assert (save / 'MAPX40').exists() and (save / 'MAPG30').exists()
        start()
        assert 'MAPG30' in title() and position() == landing
        stop()
        assert before_master == hashes(game, recursive=False)
        assert before_original == hashes(original)
        print(json.dumps({'artifact': str(app), 'temporary_game': str(game),
                          'launch_to_command_seconds': round(launch_seconds, 2),
                          'result': 'SDL rocket L, warp frames, buffered/ignored keys, view key, H with ignored non-digit, '
                                    'runtime EXE Mars coordinates, orbit, L, landing scan on grass, Q save, resume on MAPG30 passed',
                          'scope': 'Staged regression under Xvfb; NOT natural progression or desktop visual parity'}, indent=2))
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        log.close()


if __name__ == '__main__':
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
