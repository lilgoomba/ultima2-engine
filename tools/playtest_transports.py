#!/usr/bin/env python3
"""SDL ground-craft regression, synthetic TEMP copies only; not progression.
Usage: xvfb-run -a python3 tools/playtest_transports.py APPIMAGE OWNED_GAME_DIR
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from playtest_services import hashes


def run(app, original, gates):
    before_original = hashes(original)
    root = Path(tempfile.mkdtemp(prefix='u2-transport-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    save = game / 'PLAYER.U2'
    save.mkdir(exist_ok=True)
    source = save / 'PLAYER' if (save / 'PLAYER').exists() else game / 'PLAYER'
    p = bytearray(source.read_bytes())
    p[0x11:0x15] = bytes([0, 0, 2, 0])
    p[0x15:0x1b] = bytes([0x99]) * 6
    p[0x1b:0x24] = bytes([0x99, 0x99, 0x12, 0x34, 0x56, 0, 0, 0, 0])
    p[0x24:0x26] = bytes([10, 10])
    p[0x2a:0x2e] = bytes([0, 0, 6, 0])
    p[0x37:0x3b] = bytes([0, 0, 8, 8])
    p[0xa0:0xb0] = bytes(16)
    for index in [7, 9, 12]:
        p[0xa0 + index] = 0x99 if gates else 0
    p[0xfe:0x100] = bytes(2)
    (save / 'PLAYER').write_bytes(p)
    # Most of the synthetic world is wall, limiting incidental spawn terrain.
    m = bytearray([120]) * 4096
    for x in range(9, 21):
        m[10 * 64 + x] = 8
    for x in range(15, 18):
        m[11 * 64 + x] = 8
    m[9 * 64 + 13] = 12
    for x, raw in [(11, 68), (13, 76), (15, 72), (18, 80)]:
        m[10 * 64 + x] = raw
    m[11 * 64 + 15] = 0
    (save / 'MAPX20').write_bytes(m)
    (save / 'MONX20').write_bytes(bytes(256))
    before_master = hashes(game, recursive=False)
    env = os.environ.copy()
    env.update(APPIMAGE_EXTRACT_AND_RUN='1', SDL_AUDIODRIVER='dummy')
    env.pop('U2_GAME_DIR', None)
    log = (root / 'app.log').open('w')
    proc = subprocess.Popen([str(app), '--game-dir', str(game)], env=env, stdout=log, stderr=log)
    wid = None

    def title():
        return subprocess.check_output(['xdotool', 'getwindowname', wid], text=True).strip()

    def until(predicate):
        deadline = time.monotonic() + 20
        while not predicate():
            if proc.poll() is not None:
                raise RuntimeError('App exited: ' + (root / 'app.log').read_text())
            if time.monotonic() > deadline:
                raise RuntimeError('GUI timeout: ' + (title() if wid else 'no window'))
            time.sleep(.03)

    def window():
        nonlocal wid
        q = subprocess.run(['xdotool', 'search', '--name', '^ultima2-engine'], capture_output=True, text=True)
        if q.returncode == 0:
            wid = q.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool', 'key', '--window', wid, '--delay', '50', *values])

    def board(name):
        keys('b')
        until(lambda: ('Board ' + name) in title())

    def check_position(x, y):
        until(lambda: f'({x},{y})' in title())

    try:
        until(window)
        subprocess.check_call(['xdotool', 'windowfocus', '--sync', wid])
        # Title menu: P plays the saved game (SPEC §23).
        until(lambda: 'Choice' in title())
        keys('p')
        until(lambda: 'Hits:' in title())
        keys('b')
        until(lambda: 'Board what?' in title())
        check_position(10, 10)
        keys('Right')
        board('Horse')
        if not gates:
            keys('x', 'Right', 'Right', 'b')
            until(lambda: "can't get in" in title())
            check_position(13, 10)
            keys('Right', 'Right', 'b')
            until(lambda: 'will not let you board' in title())
            check_position(15, 10)
            keys('Right', 'Right', 'Right', 'b')
            until(lambda: 'must have an Ankh' in title())
            check_position(18, 10)
        else:
            keys('Right', 'x', 'Right')
            board('Plane')
            keys('Up')  # Grounded plane rejects forest but pays0.38.
            until(lambda: 'Invalid move!' in title())
            check_position(13, 10)
            keys('Right', 'x', 'Right')
            board('Frigate')
            keys('Right')
            until(lambda: 'Invalid move!' in title())
            check_position(15, 10)
            keys('Down', 'x')
            until(lambda: title().rstrip().endswith('X-it'))
            check_position(15, 11)  # X never teleports to adjacent land.
            keys('Right', 'Right', 'Up', 'Right')
            board('Rocket')
            keys('Right')
            until(lambda: 'Invalid move!' in title())
            check_position(18, 10)
            keys('x')
            until(lambda: title().rstrip().endswith('X-it'))
        keys('q')
        until(lambda: 'One moment please!' in title())
        subprocess.check_call(['xdotool', 'keydown', '--window', wid, 'Escape'])
        assert proc.wait(timeout=5) == 0
        after = (save / 'PLAYER').read_bytes()
        expected_food = bytes([0x12, 0x32, 0x09]) if gates else bytes([0x12, 0x33, 0x04])
        assert after[0x1d:0x20] == expected_food, after[0x1d:0x20]
        assert after[0xfe] == 0 and after[0x24:0x26] == bytes([18, 10])
        assert after[0xa0:0xb0] == p[0xa0:0xb0]
        saved_map = (save / 'MAPX20').read_bytes()
        if gates:
            for x, y, raw in [(11,10,8), (12,10,68), (13,10,8), (14,10,76), (15,10,0), (15,11,72), (18,10,80)]:
                assert saved_map[y*64+x] == raw, (x,y,saved_map[y*64+x])
        else:
            for x, raw in [(11,68), (13,76), (15,72), (18,80)]:
                assert saved_map[10*64+x] == raw
        before_save = hashes(save)
        resumed = subprocess.run([str(app), '--game-dir', str(game), '--screenshot', str(root/'resumed.png')], env=env, capture_output=True, text=True, timeout=20)
        assert resumed.returncode == 0, resumed.stderr
        assert (root/'resumed.png').stat().st_size > 0
        assert before_save == hashes(save)
        assert before_master == hashes(game, recursive=False)
        assert before_original == hashes(original)
        print(json.dumps({'artifact': str(app), 'temporary_game': str(game), 'gates_present': gates,
                          'result': 'SDL B/X, underfoot gates, movement limits/costs, map craft removal/deposit and save/resume passed',
                          'scope': 'Staged ground-transport regression, NOT launch/flight/space progression'}, indent=2))
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        log.close()


if __name__ == '__main__':
    for supplied in (False, True):
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), supplied)
