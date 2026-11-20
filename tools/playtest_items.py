#!/usr/bin/env python3
"""Packaged SDL smoke for the item commands G, N, J, H, I, V, Y and S (SPEC §24).
Usage: xvfb-run -a python3 tools/playtest_items.py APPIMAGE OWNED_GAME_DIR
Runs on a temporary copy with a staged planet; never a natural-progression
or visual-parity claim.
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


def run(app, original):
    before_original = hashes(original)
    root = Path(tempfile.mkdtemp(prefix='u2-items-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    save = game / 'PLAYER.U2'
    source = (save / 'PLAYER') if (save / 'PLAYER').exists() else game / 'PLAYER'
    p = bytearray(source.read_bytes())
    if save.exists():
        shutil.rmtree(save)
    save.mkdir()
    p[0:16] = b'Iolo'.ljust(16, b'\0')
    p[0x11:0x15] = bytes([0, 0, 3, 0])                 # fighter on planet X30
    p[0x1b:0x24] = bytes([0x49, 0x99, 0x12, 0x34, 0x56, 0, 0, 0x99, 0x99])
    p[0x24:0x26] = bytes([10, 10])
    p[0x2e] = 2                                        # torches
    p[0x36:0x3b] = bytes([0, 0, 0, 8, 8])
    p[0x41:0x4a] = bytes(9)
    p[0x61:0x67] = bytes(6)
    p[0xa5] = 1                                        # magical helm
    p[0xad] = 1                                        # coin
    p[0xfe:0x100] = bytes(2)
    (save / 'PLAYER').write_bytes(p)
    m = bytearray([8]) * 4096
    m[10 * 64 + 10] = 22 * 4                           # sword under the party
    m[10 * 64 + 11] = 21 * 4                           # shield east of it
    (save / 'MAPX30').write_bytes(m)
    (save / 'MONX30').write_bytes(bytes(256))
    master = hashes(game, recursive=False)
    env = os.environ.copy()
    env.update(APPIMAGE_EXTRACT_AND_RUN='1', SDL_AUDIODRIVER='dummy')
    env.pop('U2_GAME_DIR', None)
    log = (root / 'app.log').open('w')
    proc = subprocess.Popen([str(app), '--game-dir', str(game)], env=env, stdout=log, stderr=log)
    wid = None

    def title():
        return subprocess.check_output(['xdotool', 'getwindowname', wid], text=True).strip()

    def until(predicate, limit=20):
        deadline = time.monotonic() + limit
        while not predicate():
            if proc.poll() is not None:
                raise RuntimeError('App exited: ' + (root / 'app.log').read_text())
            if time.monotonic() > deadline:
                raise RuntimeError('GUI timed out: ' + (title() if wid else 'no window'))
            time.sleep(.03)

    def window():
        nonlocal wid
        q = subprocess.run(['xdotool', 'search', '--name', '^ultima2-engine'], capture_output=True, text=True)
        if q.returncode == 0:
            wid = q.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool', 'key', '--window', wid, '--delay', '40', *values])

    def says(text):
        until(lambda: text in title())

    try:
        until(window)
        subprocess.check_call(['xdotool', 'windowfocus', '--sync', wid])
        until(lambda: 'Choice' in title())
        keys('p')
        says('Hits:')
        keys('g')
        says('Get Weapon')
        keys('g')
        says('Get what?')
        keys('Right', 'g')
        says('Get Armour')
        keys('n')
        says('You rub a Coin...')
        keys('n')
        says("You're not Einstein")
        keys('j')
        says('Jump...WHEE...')
        keys('h')
        says('Hyper WHAT?')
        keys('i')
        says('Ignite Torch')
        keys('v')
        says('with Magical Helm!')
        time.sleep(.3)
        keys('a')                                      # any key ends the view
        keys('v')
        says('View what?')
        keys('y', 'h', 'i', 'Return')
        says('Yell what?')
        says('hi')
        keys('s')
        says('Steal direct-')
        before = title()
        keys('a', 'q')                                 # not directions: ignored
        time.sleep(.3)
        assert title() == before, title()
        keys('Left')
        says('No luck!')
        keys('q')
        says('One moment please!')
        subprocess.check_call(['xdotool', 'keydown', '--window', wid, 'Escape'])
        assert proc.wait(timeout=5) == 0
        subprocess.run(['xdotool', 'keyup', 'Escape'], capture_output=True)
        after = (save / 'PLAYER').read_bytes()
        assert after[0xa5] == 0 and after[0xad] == 0 and after[0x2e] == 2, after[0xa0:0xb0].hex()
        assert sum(after[0x41:0x48]) <= 1 and sum(after[0x61:0x64]) <= 1
        world = (save / 'MAPX30').read_bytes()
        assert world[10 * 64 + 10] == 8 and world[10 * 64 + 11] == 8
        assert master == hashes(game, recursive=False)
        assert before_original == hashes(original)
        print(json.dumps({'artifact': str(app), 'temporary_game': str(game),
                          'result': 'Packaged GUI G (sword, shield, nothing), N with and without a coin, J, H, I, '
                                    'V helm view and key, V without helm, Y echo, S prompt ignoring letters, '
                                    'no-luck steal, save of counts and cleared cells passed',
                          'scope': 'Staged synthetic regression, NOT natural progression or visual parity'}, indent=2))
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        log.close()


if __name__ == '__main__':
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
