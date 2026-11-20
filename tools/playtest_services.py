#!/usr/bin/env python3
"""Packaged GUI regression with synthetic scenarios in temporary owned-data copies.

Usage: xvfb-run -a python3 tools/playtest_services.py APPIMAGE OWNED_GAME_DIR
Requires xdotool. Never treats this staged smoke as an uncheated playthrough.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


def hashes(folder, recursive=True):
    files = folder.rglob('*') if recursive else folder.iterdir()
    return {str(p.relative_to(folder)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in files if p.is_file()}


def run(app, original):
    original_hashes = hashes(original)
    root = Path(tempfile.mkdtemp(prefix='u2-service-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    save = game / 'PLAYER.U2'
    save.mkdir(exist_ok=True)
    source = (save / 'PLAYER') if (save / 'PLAYER').exists() else game / 'PLAYER'
    p = bytearray(source.read_bytes())
    p[0x11:0x15] = bytes([0, 0, 3, 0])
    p[0x15:0x1b] = bytes([0x10, 0x99, 0x10, 0x10, 0x10, 0x10])
    p[0x1b:0x24] = bytes([0x49, 0x99, 0x12, 0x34, 0x56, 0, 0, 0x99, 0x99])
    p[0x24:0x26] = bytes([10, 10])
    p[0x2b:0x2e] = bytes(3)
    p[0x36:0x3b] = bytes([0, 0, 0, 8, 8])
    p[0x41:0x4a] = bytes(9)
    p[0xa0] = 0
    p[0xfe:0x100] = bytes(2)
    (save / 'PLAYER').write_bytes(p)
    cfg = bytearray((game / 'U2.CFG').read_bytes()) if (game / 'U2.CFG').exists() else bytearray(11)
    cfg[5] |= 1  # Synthetic scenario explicitly exercises the selectable branch.
    (game / 'U2.CFG').write_bytes(cfg)
    for name, base in [('MAPX30', 112), ('MAPX32', 8), ('MAPX31', 8)]:
        m = bytearray([base]) * 4096
        mon = bytearray(256)
        if name == 'MAPX30':
            m[10 * 64 + 10] = 24
            m[10 * 64 + 11] = 20
        elif name == 'MAPX32':
            m[62 * 64 + 30] = 128
            m[62 * 64 + 29] = 104
            for i, x, y, cell, behavior in [(1, 32, 62, 108, 0), (2, 31, 61, 104, 132),
                                           (3, 33, 62, 240, 129), (4, 34, 62, 104, 130)]:
                mon[i], mon[32+i], mon[64+i], mon[96+i] = x, y, 99, cell
                mon[128+i], mon[160+i] = 8, behavior
                m[y * 64 + x] = cell
        else:
            m[31 * 64 + 30] = 128
            m[31 * 64 + 29] = 104
        (save / name).write_bytes(m)
        (save / name.replace('MAP', 'MON')).write_bytes(mon)
    master_hashes = hashes(game, recursive=False)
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
                raise RuntimeError('GUI timed out: ' + (title() if wid else 'no window'))
            time.sleep(.03)

    def window():
        nonlocal wid
        result = subprocess.run(['xdotool', 'search', '--name', '^ultima2-engine'], capture_output=True, text=True)
        if result.returncode == 0:
            wid = result.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool', 'key', '--window', wid, '--delay', '40', *values])

    def service(command, direction):
        keys(command, direction)

    try:
        until(window)
        subprocess.check_call(['xdotool', 'windowfocus', '--sync', wid])
        # Title menu: P plays the saved game (SPEC §23).
        until(lambda: 'Choice' in title())
        keys('p')
        until(lambda: 'Hits:' in title())
        keys('e')
        until(lambda: 'MAPX32' in title())
        service('t', 'Left')
        until(lambda: 'Pub:' in title())
        before = title()
        keys('Escape', 'q', 'r')
        assert title() == before
        keys('0')
        until(lambda: 'No transaction.' in title())
        service('t', 'Left')
        keys('1')
        until(lambda: 'Barkeep:' in title())
        assert 'Gold:9994' in title(), title()
        service('t', 'Right')
        until(lambda: '+300 hits.' in title())
        assert 'Hits:5299' in title() and 'Gold:9944' in title(), title()
        keys('o')
        until(lambda: 'Offer gold-direction?' in title())
        before = title()
        keys('Escape', 'q')
        assert title() == before
        keys('Up')
        until(lambda: 'Offer how much?' in title())
        keys('1')
        until(lambda: 'already paid' in title())
        assert 'Gold:9844' in title(), title()
        before = title()
        keys('Escape', 'q')
        assert title() == before
        keys('6')
        until(lambda: 'already paid' not in title())
        service('t', 'Up')  # Actual TLK selection4, not slot modulo text.
        until(lambda: 'Gold:9844' in title() and 'Transact-direction' not in title())
        keys('Down', 'Right', 'Right')
        until(lambda: '(33,63)' in title())
        service('o', 'Up')
        keys('5')
        until(lambda: 'Gold:9344' in title())
        keys('Right')
        service('o', 'Up')
        keys('5')  # Ring not earned: payment remains, no invented reward.
        until(lambda: 'Gold:8844' in title())
        keys('r', '9')
        until(lambda: 'Ready.' in title())
        keys('Down')
        until(lambda: 'MAPX30' in title())
        keys('Right', 'e')
        until(lambda: 'MAPX31' in title())
        keys(*(['Up'] * 31))
        until(lambda: '(31,31)' in title())
        service('t', 'Left')
        until(lambda: 'Oracle:' in title())
        keys('0')
        until(lambda: 'Oracle:' not in title())
        assert 'Gold:8844' in title(), title()
        service('t', 'Left')
        keys('1')
        until(lambda: 'Gold:8744' in title())
        keys(*(['Up'] * 32))
        until(lambda: 'MAPX30' in title())
        keys('q')
        until(lambda: 'One moment please!' in title())
        subprocess.check_call(['xdotool', 'keydown', '--window', wid, 'Escape'])
        assert proc.wait(timeout=5) == 0
        after = (save / 'PLAYER').read_bytes()
        assert after[0x1b:0x1d] == bytes([0x52, 0x99])
        assert after[0x22:0x24] == bytes([0x87, 0x44])
        assert after[0x1a] == 0x14 and after[0x49] == 1 and after[0x2b] == 9
        assert after[0xa0] == 0 and after[0x36] == 0
        assert after[0x1d:0x20] == bytes([0x12, 0x21, 0x83]), after[0x1d:0x20]
        before = hashes(save)
        resumed = subprocess.run([str(app), '--game-dir', str(game), '--screenshot', str(root / 'resumed.png')],
                                 env=env, capture_output=True, text=True, timeout=20)
        assert resumed.returncode == 0, resumed.stderr
        assert (root / 'resumed.png').stat().st_size > 0
        assert before == hashes(save)
        assert master_hashes == hashes(game, recursive=False)
        assert original_hashes == hashes(original)
        print(json.dumps({'artifact': str(app), 'temporary_game': str(game),
                          'result': 'Packaged GUI pub, tribute, hotel, O rewards, oracle, Ready, exit, exact food/payment and save/resume passed',
                          'scope': 'Staged synthetic regression, NOT fresh-character-to-ending progression'}, indent=2))
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        log.close()


if __name__ == '__main__':
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
