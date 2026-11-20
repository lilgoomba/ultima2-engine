#!/usr/bin/env python3
"""Staged SDL plane regression; never a natural progression/visual parity claim.
Usage: xvfb-run -a python3 tools/playtest_flight.py APPIMAGE OWNED_GAME_DIR
Host pacing follows the U2.CFG clock option (SPEC §22); this is still not desktop visual review.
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


def run(app, original, button):
    before_original = hashes(original)
    root = Path(tempfile.mkdtemp(prefix='u2-flight-playtest-'))
    game = root / 'ULTIMA2'
    shutil.copytree(original, game)
    save = game / 'PLAYER.U2'
    save.mkdir(exist_ok=True)
    source = save / 'PLAYER' if (save/'PLAYER').exists() else game/'PLAYER'
    p = bytearray(source.read_bytes())
    p[0x11:0x15] = bytes([0,0,2,0])
    p[0x15:0x1b] = bytes([0x99])*6
    p[0x1b:0x24] = bytes([0x99,0x99,0x12,0x34,0x56,0,0,0,0])
    p[0x24:0x26] = bytes([8,10])
    p[0x2a:0x2e] = bytes([0,0,6,0])
    p[0x2f] = 1
    p[0x37:0x3b] = bytes([0,0,8,8])
    p[0xa0:0xb0] = bytes(16)
    p[0xa9] = 1
    p[0xab] = 1 if button else 0
    p[0xfe:0x100] = bytes(2)
    (save/'PLAYER').write_bytes(p)
    m = bytearray(4096)
    for i in range(32*64,4096):
        m[i] = 8
    m[10*64+8] = 8
    m[10*64+9] = 160
    m[10*64+10] = 76
    (save/'MAPX20').write_bytes(m)
    (save/'MONX20').write_bytes(bytes(256))
    before_master = hashes(game, recursive=False)
    env = os.environ.copy()
    env.update(APPIMAGE_EXTRACT_AND_RUN='1',SDL_AUDIODRIVER='dummy')
    env.pop('U2_GAME_DIR', None)
    log = (root/'app.log').open('w')
    proc = None
    wid = None

    def title():
        return subprocess.check_output(['xdotool','getwindowname',wid],text=True).strip()

    def position():
        match = re.search(r'\((\d+),(\d+)\)',title())
        return tuple(map(int, match.groups())) if match else None

    def until(predicate):
        deadline = time.monotonic()+20
        while not predicate():
            if proc.poll() is not None:
                raise RuntimeError('App exited: '+(root/'app.log').read_text())
            if time.monotonic()>deadline:
                raise RuntimeError('Timeout: '+(title() if wid else 'no window'))
            time.sleep(.01)

    def window():
        nonlocal wid
        q = subprocess.run(['xdotool','search','--name','^ultima2-engine'],capture_output=True,text=True)
        if q.returncode==0:
            wid=q.stdout.splitlines()[0]
            return True
        return False

    def keys(*values):
        subprocess.check_call(['xdotool','key','--window',wid,'--delay','30',*values])

    def start():
        nonlocal proc,wid
        wid=None
        proc=subprocess.Popen([str(app),'--game-dir',str(game)],env=env,stdout=log,stderr=log)
        until(window)
        subprocess.check_call(['xdotool','windowfocus','--sync',wid])
        # Title menu: P plays the saved game (SPEC §23).
        until(lambda: 'Choice' in title())
        keys('p')
        until(lambda: position() is not None)

    def stop():
        subprocess.check_call(['xdotool','keydown','--window',wid,'Escape'])
        assert proc.wait(timeout=5)==0

    try:
        start()
        keys('u')
        until(lambda:'Unlock direction-' in title())
        before=title()
        keys('Escape','q')
        assert title()==before
        assert (save/'PLAYER').read_bytes()==p
        keys('Up')
        until(lambda:'No door there!' in title())
        keys('u','Right')
        until(lambda:'Unlock direction-East' in title())
        keys('Right','Right','b')
        until(lambda:'Board Plane' in title())
        keys('l')
        if not button:
            until(lambda:'missing a Brass Button' in title())
            assert position()==(10,10)
        else:
            # Launch--Plane appears, then the first idle flight poll clears the
            # title line (message.clear, no new printed text). North is the
            # original launch heading (SPEC §20).
            until(lambda:'Launch--Plane' in title() or (position() is not None and position()[1]<10))
            until(lambda:position() is not None and position()[1]<10)
            first=position()
            until(lambda:position()!=first)  # Continuous movement without input.
            keys('q','Escape')
            until(lambda:position()[1]<first[1]-2)
            assert (save/'PLAYER').read_bytes()==p  # Q ignored while airborne.
            before_east=position()
            keys('Right')
            until(lambda:'East' in title() or position()[0]!=before_east[0])
            keys('l')
            until(lambda:'Land--Not here' in title() or position()[0]!=before_east[0])
            assert proc.poll() is None
            before_south=position()
            keys('Down')
            until(lambda:'South' in title() or position()[1]!=before_south[1])
            until(lambda:position()[1]>=32)
            keys('l')
            until(lambda:'Land plane.' in title())
        landing=position()
        keys('q')
        until(lambda:'One moment please!' in title())
        stop()
        saved=(save/'PLAYER').read_bytes()
        assert saved[0xfe]==0x26
        assert saved[0x24:0x26]==bytes(landing)
        assert saved[0x1d:0x20]==bytes([0x12,0x34,0x18])
        assert saved[0xa0:0xb0]==p[0xa0:0xb0]
        assert saved[0x39]==2, saved[0x37:0x3b]  # Two U outcomes, two foot steps, B and L; Q saves before its phase.
        assert saved[0x2f]==0
        assert (save/'MAPX20').read_bytes()[10*64+9]==8
        assert (save/'MAPX20').read_bytes()[10*64+10]==8
        if button:
            start()
            assert position()==landing
            keys('x')
            until(lambda: title().rstrip().endswith('X-it'))
            keys('q')
            until(lambda:'One moment please!' in title())
            stop()
            assert (save/'PLAYER').read_bytes()[0xfe]==0
            assert (save/'MAPX20').read_bytes()[landing[1]*64+landing[0]]==76
        assert before_master==hashes(game,recursive=False)
        assert before_original==hashes(original)
        print(json.dumps({'artifact':str(app),'temporary_game':str(game),'button_present':button,
                          'result':'SDL U gate/key/replacement/modal input, B/L gate, continuous modal flight, headings, rejected/successful L, Q/Escape suppression, frozen food/clock, landing/save/resume/X passed' if button else 'SDL U modal inputs/vertical failure/horizontal unlock/key, missing-button rejection and mounted save passed',
                          'scope':'Staged regression; NOT natural progression, DOS timing or desktop visual parity'},indent=2))
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        log.close()


if __name__=='__main__':
    for supplied in (False,True):
        run(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve(),supplied)
