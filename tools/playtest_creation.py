#!/usr/bin/env python3
"""Packaged SDL smoke for the title menu, player generation and death flow.
Usage: xvfb-run -a python3 tools/playtest_creation.py APPIMAGE OWNED_GAME_DIR
Runs on a temporary copy; never a natural-progression or visual-parity claim.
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
    root = Path(tempfile.mkdtemp(prefix='u2-creation-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    save = game / 'PLAYER.U2'
    if save.exists():
        shutil.rmtree(save)
    env = os.environ.copy()
    env.update(APPIMAGE_EXTRACT_AND_RUN='1', SDL_AUDIODRIVER='dummy')
    env.pop('U2_GAME_DIR', None)
    log = (root / 'app.log').open('w')
    state = {'proc': None, 'wid': None}

    def title():
        return subprocess.check_output(['xdotool', 'getwindowname', state['wid']], text=True).strip()

    def until(predicate, limit=60):
        deadline = time.monotonic() + limit
        while not predicate():
            if state['proc'].poll() is not None and state['wid'] is None:
                raise RuntimeError('App exited: ' + (root / 'app.log').read_text())
            if time.monotonic() > deadline:
                raise RuntimeError('Timeout: ' + (title() if state['wid'] else 'no window'))
            time.sleep(.01)

    def window():
        q = subprocess.run(['xdotool', 'search', '--name', '^ultima2-engine'], capture_output=True, text=True)
        if q.returncode == 0:
            state['wid'] = q.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool', 'key', '--window', state['wid'], '--delay', '40', *values])

    def start():
        state['wid'] = None
        state['proc'] = subprocess.Popen([str(app), '--game-dir', str(game)], env=env, stdout=log, stderr=log)
        until(window)
        subprocess.check_call(['xdotool', 'windowfocus', '--sync', state['wid']])
        until(lambda: 'Choice' in title())

    def quit_alt_x():
        subprocess.check_call(['xdotool', 'keydown', '--window', state['wid'], 'alt+x'])
        exited()
        subprocess.run(['xdotool', 'keyup', 'alt+x'], capture_output=True)

    def exited():
        code = state['proc'].wait(timeout=10)
        assert code == 0, code
        state['wid'] = None

    report = {}
    try:
        # No saved character: P reports it and offers generation.
        start()
        keys('p')
        until(lambda: 'Create a new character? (Y/N)' in title())
        keys('y')
        until(lambda: 'Points left to distribute' in title())
        keys('Tab')                            # original typed entry (default is the cursor screen)
        until(lambda: 'Points left to distribute : 90' in title())
        keys('0', '5')                         # under ten: bell, start again
        until(lambda: 'Strength.......' in title() and 'Strength.......05' not in title())
        keys(*'202015151010')
        until(lambda: 'distribute : 00' in title())
        keys('x', 'f')                         # ignored, then female
        until(lambda: 'Female' in title())
        keys('2', '9', '2')                    # elf; one bad type key; cleric
        until(lambda: 'Cleric' in title())
        keys('shift+i', 'o', 'l', 'o', 'BackSpace', 'shift+a', 'r', 'i', 'Return')
        until(lambda: 'Satisfactory' in title())
        keys('y')
        until(lambda: 'Hits:400' in title())
        assert 'MAPX20 (20,20)' in title(), title()
        assert 'Food:400 Gold:400' in title(), title()
        report['created_title'] = title()
        keys('q')
        until(lambda: 'One moment please!' in title())
        p = (save / 'PLAYER').read_bytes()
        # Backspace restarts the name but keeps the first byte; one bad type
        # key subtracted '1' from the race byte once more.
        assert p[:4] == b'Ari\0', p[:16]
        assert p[0x10] == ord('F') and p[0x11] == 1 and p[0x12] == (1 - 0x31) & 0xFF, p[0x10:0x13].hex()
        assert p[0x15:0x1B] == bytes([0x20, 0x25, 0x15, 0x25, 0x20, 0x10]), p[0x15:0x1B].hex()
        assert p[0x3E:0x40] == bytes([0xFF, 0]), p[0x3E:0x40].hex()
        for name in ['MAPX30', 'MONG90']:
            assert (save / name).read_bytes() == (game / name).read_bytes()[:len((save / name).read_bytes())], name
        # Alt-M returns to the title; C finds the character; N restarts.
        keys('alt+m')
        until(lambda: 'Choice' in title())
        keys('c')
        until(lambda: 'Replace with new character' in title())
        assert 'Ari' in title(), title()
        keys('n')
        until(lambda: 'Choice' in title())
        quit_alt_x()

        # Staged starvation: death zeroes resources, ignores keys, saves nothing.
        p = bytearray(p)
        p[0x1D:0x20] = bytes([0, 0, 0x05])
        (save / 'PLAYER').write_bytes(p)
        start()
        keys('p')
        until(lambda: 'Hits:400' in title())
        keys('space')
        until(lambda: 'is dead!' in title())
        report['death_title'] = title()
        assert 'Ari is dead!' in title() and 'Hits:0 Food:0 Gold:0' in title(), title()
        keys('Up', 'q', 'p')
        time.sleep(.3)
        assert 'Hits:0' in title() and state['proc'].poll() is None
        assert (save / 'PLAYER').read_bytes() == bytes(p), 'death must not be saved'
        keys('alt+r')                          # restart from the saved game
        until(lambda: 'Hits:400' in title())
        keys('alt+m')
        until(lambda: 'Choice' in title())
        quit_alt_x()
        assert hashes(original) == before_original, 'original files changed'
        report.update(artifact=str(app), temporary_game=str(game),
                      result='SDL title P/C, no-character prompt, generation (bell restart, ignored keys, race quirk, name backspace), start record, Q save, world reset, Alt-M/C/N, starvation death, ignored keys, Alt-R reload, Alt-X passed',
                      scope='Staged regression under Xvfb; NOT natural progression or desktop visual parity')
        print(json.dumps(report, indent=2))
    finally:
        if state['proc'] and state['proc'].poll() is None:
            state['proc'].kill()


if __name__ == '__main__':
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
