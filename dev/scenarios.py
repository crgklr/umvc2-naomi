#!/usr/bin/env python3
"""UMVC2's own fight tests, played by the arcade ROM.

UMVC2 checks its added fighters with scripts (upstream/UMVC2/ports/tests/scenarios): each presses a list of buttons in a real match and says what
animation, life, meter and hit count must follow. This runs the same scripts against a ROM in Flycast: their "start the PC game" becomes "play
these buttons from the start of a round", and the memory they read is the arcade's.

  python3 dev/scenarios.py [--rom build/kyosuke.bin] [--only yun,maki] [--case PATTERN] [--shots] [--show]
Results: build/cases/results.txt, one line per case.
"""
import argparse, contextlib, hashlib, io, importlib, itertools, json, os, re, shutil, struct, subprocess, sys, tempfile, time, types
from pathlib import Path
HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE / 'upstream/UMVC2/ports/tests/scenarios')); sys.dont_write_bytecode = True
RUN = HERE / 'build/cases'
START = 1000000
PL, SIZE, SCR, VS, POOL = 0x0C2D7088, 0x5A4, 0x0C2D9260, 0x0C2F8338, 0x0C2D979C
BUTTONS = dict(start=8, taunt=8, up=0x10, down=0x20, left=0x40, right=0x80, b1=4, b2=2, b3=1, b4=0x400, b5=0x200, b6=0x100)

class Missing(BaseException): pass
wanted, done, current, teams_now = {}, {}, {}, []

trace = False
def show(folder, me=0, foe=1, side=0):
    """Both fighters, one line for every frame where something changes, as UMVC2's linux_maki.py writes them."""
    d = dump_of(folder); s = game_symbols(None)
    f = [linux_maki.Frame(t, read_works(folder, t + START, s), d.read(t, *s['vs_sys_work']), d.read(t, *s['scr_work'])) for t in sorted(d.at)]
    return linux_maki.describe(f, me, foe, side)

def nm(rom_name):
    at = {}
    for line in open(HERE / 'upstream/mvc2-naomi-dc/symbols.txt'):
        f = line.split()
        if len(f) >= 2 and re.fullmatch('[0-9A-F]{8}', f[0]): at[f[1]] = int(f[0], 16)
    for line in open(HERE / f'build/{rom_name}/new.nm'):
        a, _, n = line.split()
        if n.startswith('_'): at[n[1:]] = int(a, 16)
        elif n.startswith('hook.'): at.setdefault('new ' + n.split('.')[-1], int(a, 16))
    return at

def game_symbols(game, *extra):
    s = {n: (NM.get(n, 0), 0) for n in extra}
    return {**s, 'pl_work': (PL, 6 * SIZE), 'scr_work': (SCR, 0x53C), 'vs_sys_work': (VS, 256), 'Global_work': (POOL, 256 * 0x1D0)}

def picks(mode, teams, start, grid=None):
    global teams_now
    teams_now = [list(t) for t in teams]
    return [], START - 1400

def versus(mixed=False, opponent=19, assist_type=0, *, fighter=59):
    global teams_now
    left = [(fighter, assist_type), (0, 0), (19, 0)] if mixed else [(fighter, assist_type), (19, 1), (20, 2)]
    teams_now = [left, [(opponent, 0), (39, 0), (15, 0)]]
    return [], START

def choose(team, side, start, grid=None):
    teams_now[side] = list(team)
    return [], START - 1400

phase = 0      # the game runs one frame in four twice; where that falls depends on when a match began, so a case may be played at each of the four
def run(install, folder, disc, seed, inputs, frames, marks, timeout, versus=False, options=None, *, config_name=''):
    keys, pokes = [], []
    for e in inputs:
        for e in e.split(','):
            t, key = e.split(':'); t = int(t) - START
            if t < -1000: continue
            keys.append((t, 2 if key.startswith('p2') else 1, BUTTONS[key.removeprefix('p2')]))
    for e in filter(None, (options or {}).get('MVC2_POKE', '').split(',')):
        what, t = e.split('@'); a, size, v = what.split(':'); t = int(t) - START
        if t < -310 or int(a, 16) < 0x0C000000: continue
        v = struct.unpack('<I', struct.pack('<f', float(v[1:])))[0] if v[0] == 'f' else int(v, 0)
        pokes.append((t, int(a, 16) | 0x80000000, int(size), v))
    marks = [m - START for m in marks]
    if folder is not None and folder.name.startswith('gear-'):
        # Vega loses his claw and mask by chance: one blocked attack in four, once worn. Here random numbers that never do, and always do in the
        # blocked attacks where he lost them on the PC
        for t in range(-31, 960):
            for a, v in zip((0x8C283048, 0x8C283049), (0, 0) if 436 <= t <= 445 or 906 <= t <= 914 else (192, 21)): pokes.append((t, a, 1, v))
    if phase: pokes.append((0, VS + 0x31 | 0x80000000, 1, phase))
    line = tuple(f for a, b in zip(*teams_now) for f in (a[0], b[0])) + tuple(f for a, b in zip(*teams_now) for f in (a[1], b[1]))
    if trace: marks = list(range(0, max(marks) + 1))
    job = dict(line=line, keys=sorted(set(keys)), pokes=pokes, marks=sorted(m for m in marks if m >= -300), full=len(marks) > 250)
    key = hashlib.sha1(repr(sorted(job.items())).encode()).hexdigest()[:12]
    current['key'] = key
    if key not in done:
        wanted[key] = job
        raise Missing()
    if folder is not None:
        folder.mkdir(exist_ok=True, parents=True)
        for m in marks:
            for x in ('bin', 'txt'): (folder / f'state_{m + START}.{x}').touch()
    folders[str(folder)] = key
    return ''
folders, keys_of = {}, {}

FIRST, WORDS = 4, 2501 * 4
class Dump:
    def __init__(self, path):
        raw = path.read_bytes(); self.at = {}; p = 0; self.raw = raw
        while p < len(raw):
            t, = struct.unpack_from('<i', raw, p); q = p + 4 + WORDS + 256; n, = struct.unpack_from('<I', raw, q)
            self.at[t] = p + 4, q + 4, n; p = q + 4 + n * (4 + 0x1D0)
    def read(self, t, address, size):
        if t < -300: t = 0      # the entrances: see scenes()
        if t not in self.at: raise AssertionError(f'frame {t} was not reached')
        p, q, n = self.at[t]
        if PL <= address and address + size <= PL + WORDS: return self.raw[p + address - PL:p + address - PL + size]
        if VS <= address and address + size <= VS + 256: return self.raw[p + WORDS + address - VS:p + WORDS + address - VS + size]
        if address == POOL:
            pool = bytearray(size)
            for i in range(n):
                k, = struct.unpack_from('<I', self.raw, q + i * 0x1D4); pool[k * 0x1D0:(k + 1) * 0x1D0] = self.raw[q + i * 0x1D4 + 4:q + (i + 1) * 0x1D4]
            return bytes(pool)
        raise AssertionError(f'{address:X} is not read')
cache = {}
def dump_of(folder):
    key = folders[str(folder)]
    if key not in cache:
        cache.clear(); cache[key] = Dump(RUN / 'out' / f'{key}.bin')
    return cache[key]
def read_region(folder, mark, symbol): return dump_of(folder).read(mark - START, *symbol)
def read_works(folder, mark, symbols):
    w = read_region(folder, mark, (PL, 6 * SIZE))
    # 554 is the fighter's program, which only the home versions load from the disc: the arcade has them all in memory
    return [w[i:i + 0x554] + b'\1\0\0\0' + w[i + 0x558:i + SIZE] for i in range(0, len(w), SIZE)]

import linux_selection, linux_ultimate
linux_selection.run, linux_selection.game_symbols = run, game_symbols
linux_ultimate.picks, linux_ultimate.choose, linux_ultimate.read_region, linux_ultimate.read_works = picks, choose, read_region, read_works
import linux_kyosuke
linux_kyosuke.versus = versus
import linux_vega, linux_yun, linux_maki, linux_yun_dash, linux_yun_jump_kick, linux_yun_yang, linux_kyosuke_kicks, linux_kyosuke_reactions
import linux_kyosuke_symphony, linux_fighter_throws, linux_fighter_damage
for m in (linux_vega, linux_yun, linux_maki, linux_yun_dash, linux_yun_jump_kick, linux_yun_yang, linux_kyosuke_kicks, linux_kyosuke_reactions,
          linux_kyosuke_symphony, linux_fighter_throws, linux_fighter_damage, linux_kyosuke):
    for n, f in dict(versus=versus, select=versus, choose=choose, picks=picks, run=run, read_region=read_region, read_works=read_works).items():
        if hasattr(m, n): setattr(m, n, f)

def watch(game, folder, symbols, settings, keys, start, first, last, changes):
    marks = list(range(start + first, start + last + 1))
    run(game, folder, None, None, keys, marks[-1] + 3, marks, 600, True, dict(MVC2_POKE=','.join(changes)))
    return [linux_maki.Frame(m - start, read_works(folder, m, symbols), read_region(folder, m, symbols['vs_sys_work']),
                             read_region(folder, m, symbols['scr_work'])) for m in marks], ''
linux_maki.watch = watch

def all_cases():
    """(script, case, what to call with a new folder)"""
    game, data = Path('/none'), Path('/none'); settings = {}
    sym = game_symbols(game, 'ef05_main', 'sel_cell_main', 'yn_actor_move', 'yn_effect_move', 'scene_picture', 'gear_picture', 'dust_main', 'SystemWork',
                       'Krnd0', 'Krnd1', 'sel_w', *re.findall(r'"(\w+)"', open(linux_kyosuke.__file__).read()))
    late = lambda c: c._replace(poses=tuple(p for p in c.poses if p[0] > -300))
    Y, V, MK, K = linux_yun, linux_vega, linux_maki, linux_kyosuke
    for n, c in Y.cases().items(): yield 'yun', n, lambda d, n=n, c=late(c): Y.check_battle(game, d, sym, settings, n, c)
    D = linux_yun_dash
    for n in ('dash', 'backdash', 'special', 'light', 'medium', 'heavy', 'block', 'whiff', 'link', 'airborne'):
        for side, rival in [(0, 19), (1, 19)] + [(0, 58)] * (n == 'heavy'):
            def f(d, n=n, side=side, rival=rival):
                count = itertools.count()
                play = lambda inputs, marks: D.battle(game, data, sym, d / f'match{next(count)}', side, rival, inputs, marks)
                D.check_dash(play, n, side) if n in ('dash', 'backdash', 'special') else D.check_punch(play, n, side, rival)
            yield 'yun-dash', f'{n}-p{side + 1}-{rival}', f
    X = linux_yun_jump_kick
    for side in (0, 1): yield 'yun-jump', f'input-p{side + 1}', lambda d, side=side: X.input_checks(game, data, sym, d, side)
    for c in itertools.product((23, 29, 58), (0, 1), (False, True), (False, True)):
        yield 'yun-jump', '-'.join(map(str, c)), lambda d, c=c: X.kick_case(game, data, sym, d, *c)
    for n in linux_yun_yang.CASES:
        for side in (0, 1): yield 'yun-yang', f'{n}-p{side + 1}', lambda d, n=n, side=side: linux_yun_yang.check_case(game, d / 'm', sym, settings, n, side)
    for n, c in MK.cases().items():
        for side in (0, 1):
            def f(d, n=n, c=c, side=side):
                bad = MK.fight(game, d, sym, settings, n, c, side, False)
                if bad: raise AssertionError(' / '.join(bad))
            yield 'maki', f'{n}-p{side + 1}', f
    for n, c in V.cases().items(): yield 'vega', n, lambda d, n=n, c=late(c): V.check_battle(game, d, sym, settings, n, c)
    yield 'vega', 'slide-distance', lambda d: V.check_slides(game, d, sym, settings)
    yield 'vega', 'slide-combo', lambda d: V.check_slide_combo(game, d, sym, settings)
    for n, marks in K.MOVES.items():
        def f(d, n=n, marks=marks):
            keys, start = versus(mixed=n in K.TAGS, opponent=K.opponent_for(n), assist_type=K.ASSISTS[n][0] if n in K.ASSISTS else 0)
            keys += [f"{start + int(e.split(':')[0])}:{e.split(':')[1]}" for e in K.action(n)]
            run(game, d / 'g', None, None, keys, start + marks[-1] + 2, [start + t for t in marks], 180, True, dict(MVC2_POKE=f'{VS + 0x5a:x}:2:771@{start - 30}'))
            K.check_fight(d / 'g', sym, n, start, marks)
        yield 'kyosuke', n, f
    KK = linux_kyosuke_kicks
    for o in (0, 19, 28, 29):
        for side in (0, 1): yield 'kyosuke-kicks', f'normal-{o}-p{side + 1}', lambda d, o=o, side=side: KK.normal_chain(game, data, sym, d / 'g', o, side)
    for n, o, side in [(n, o, s) for n in ('combo-heavy', 'combo-light') for o in (0, 28) for s in (0, 1)] + \
                      [(n, 19, 0) for n in ('ground-light', 'ground-heavy', 'air-kick', 'air-whiff', 'air-guard')]:
        yield 'kyosuke-kicks', f'{n}-{o}-p{side + 1}', lambda d, n=n, o=o, side=side: KK.genei(game, data, sym, d / 'g', n, o, side)
    R = linux_kyosuke_reactions
    for c in [(m, p, s, r) for r in (19, 0) for m in ('throw', 'throw-back', 'symphony') for p in R.PLACES for s in (1, -1)]:
        yield 'kyosuke-reactions', '-'.join(map(str, c)), lambda d, c=c: R.check(R.record(game, data, d / 'g', sym, *c), *c[:3])
    S = linux_kyosuke_symphony
    for c in [(n, s, p, 19) for n in (*S.ROUTES, *S.REFUSED) for s in (0, 1) for p in ('middle', 'corner')]:
        yield 'kyosuke-symphony', '-'.join(map(str, c)), lambda d, c=c: S.exercise(game, data, sym, c)
    for c in linux_fighter_throws.cases(): yield 'throws', '-'.join(map(str, c)), lambda d, c=c: linux_fighter_throws.exercise(game, data, sym, c)
    yield from normals(game, sym)
    F = linux_fighter_damage
    one = lambda name, *a, **k: ('damage', name, lambda d: F.check_case(game, data, sym, d / 'g', *a, **k))
    pairs = lambda n: [(int(t), key) for t, key in (e.split(':') for e in K.action(n))]
    for f, dm in ((17, 16), (63, 18)):
        for n, c in (('ground', F.press(52, 'right', 'b2')), ('air', F.press(51, 'up', 'p2up') + F.press(65, 'right', 'b2'))):
            yield one(f'throw-{n}-{f}', f, F.CLOSE + c, (0, 54, 60, 66, 70, 80, 100, 230), dm, 1, 0, throw=True)
    for f, dm in F.LAUNCHERS: yield one(f'launcher-{f}', f, F.CLOSE + F.press(52, 'down', 'b4') + F.press(62, 'down', 'b2'), (0, 68, 75, 84, 100, 150), dm, 2, 0, launch=True)
    for f, dm in F.AIR_CHAINS: yield one(f'air-{f}', f, pairs('combo-small'), (0, 75, 85, 100, *range(130, 157, 4), 270), dm, 7, 0, launch=True)
    yield one('low-tengu', 63, pairs('combo-small')[:-1] + F.motion(112, '41236', 'b2'), (0, 75, 85, 100, 150, 230, 245, 300), 48, 9, 0, launch=True)
    yield one('neutral-izuna', 65, F.CLOSE + F.press(50, 'up', 'p2up') + F.motion(53, '236', 'b1', 'b2'), (0, 60, 75, 100, 125, 150, 170, 245), 33, 1, 1)
    yield one('genei', 59, pairs('combo-kick'), (0, 75, 85, 100, 139, 146, 155, 285), 42, 8, 0, launch=True)
    for n, dm, contacts, cost, events in F.HYPERS:
        last = n == 'Final Symphony'
        yield one(n.replace(' ', '-'), 59, events if last else F.CLOSE + events, (0, 200, 305, 374, 389, 480) if last else (0, *range(64, 225, 4), 350), dm, contacts, cost)

NORMALS = 'lp mp hp lk mk hk'.split()
def normals(game, sym):
    """Every normal attack of the four on Ruby Heart: the attack's number, and the damage its row of the fighter's file says. The middle ones
    come from a second press of the light ones, so both count."""
    from linux_vega import hold, press
    for name, f in dict(kyosuke=59, yun=61, maki=63, vega=65).items():
        data = (HERE / f'build/kyo/{name}.bin').read_bytes(); rows, = struct.unpack_from('<I', data, 32); power = lambda n, data=data, rows=rows: data[rows + 0x1c * n]
        for stance in range(3):
            for k, button in enumerate(('b1', 'b1', 'b2', 'b4', 'b4', 'b5')):
                def check(d, f=f, stance=stance, k=k, button=button, power=power, name=name):
                    down = hold(48, 40, 'down') if stance == 1 else []
                    at = (52, 52, 84)[stance]; middle = k in (1, 4)
                    keys = hold(1, 47, 'right') + down + (press(57, 'up') if stance == 2 else []) + press(at - (6 if middle and stance == 2 else 0), button)
                    if middle: keys += press(at + (8 if stance < 2 else 5), button)
                    picks(None, (((f, 0), (0, 0), (19, 0)), ((19, 0), (39, 0), (15, 0))), 0); start = START
                    marks = list(range(50, 150))
                    run(None, d / 'g', None, None, [f'{start + t}:{b}' for t, b in keys], 0, [start + t for t in marks], 0, True, {})
                    seen, life = [], 144; hits = []
                    for t in marks:
                        w = read_works(d / 'g', start + t, sym)[:2]; a, v = w[0], struct.unpack_from('<H', w[1], 0x420)[0]
                        if a[0x1D0] == 20 and (not seen or seen[-1] != a[0x1A1]): seen.append(a[0x1A1])
                        if v != life: hits.append((w[1][0x1A2], life - v)); life = v
                    want = [6 * stance + k - 1, 6 * stance + k] if middle else [6 * stance + k]
                    if seen != want: raise AssertionError(f'attacks {seen}, expected {want}; hits {hits}')
                    if hits != [(n, power(n)) for n in want]: raise AssertionError(f'hits (attack, life) {hits}, expected {[(n, power(n)) for n in want]}')
                yield 'normals', f'{name}-{("stand", "crouch", "jump")[stance]}-{NORMALS[k]}', check

def lua(v):
    if v is True: return 'true'
    if isinstance(v, (list, tuple)): return '{' + ','.join(map(lua, v)) + '}'
    if isinstance(v, set): return '{' + ','.join(f'[{x}]=true' for x in sorted(v)) + '}'
    if isinstance(v, dict): return '{' + ','.join(f'{k}={lua(x)}' for k, x in v.items()) + '}'
    return json.dumps(v)

def play(jobs, rom, args):
    """Plays the fights in emulator runs of about a minute."""
    state = RUN / 'states.json'; stamp = f'{rom.stat().st_mtime_ns} {rom.stat().st_size}'
    s = json.loads(state.read_text()) if state.exists() else {}
    if s.get('rom') != stamp:
        for f in RUN.glob('h/.local/share/flycast/*.state'): f.unlink()
        s = dict(rom=stamp, select=False, lines={})
    todo = sorted(jobs.items(), key=lambda kj: (str(kj[1]['line']), kj[0]))
    while todo:
        batch, load, lines = [], 0, []
        while todo and load < args.ticks:
            k, j = todo.pop(0); batch.append((k, j)); name = ' '.join(map(str, j['line']))
            if name not in lines: lines.append(name); load += 0 if name in s['lines'] else 900
            first = min([-31, *(p[0] for p in j['pokes'])]); load += max(j['marks']) - first + 60
        for n in lines: s['lines'].setdefault(n, [len(s['lines']) + 1, 0])
        L = {n: s['lines'][n] for n in lines}
        out = ['return { shift = %d, select = %s, lineups = {' % (args.shift, 'true' if s['select'] else 'false')]
        for n, (i, saved) in L.items(): out.append('[%d] = { %s, saved = %s },' % (i, n.replace(' ', ','), saved or 'nil'))
        out.append('}, jobs = {')
        for k, j in batch:
            shots = set(args.at or [m for m in j['marks'] if 40 < m < max(j['marks'])][:4] or [60]) if args.shots else None
            job = dict(id=k, lineup=L[' '.join(map(str, j['line']))][0], objects=not j['full'] or None, first=j['marks'][0], last=max(j['marks']),
                       marks=set(j['marks']), keys=j['keys'], pokes=j['pokes'], shots=shots, **j.get('more', {}), **{'from': min([-31, *(p[0] for p in j['pokes'])])})
            out.append(lua({x: v for x, v in job.items() if v is not None}).replace('from=', '["from"]=') + ',')
        (RUN / 'out').mkdir(parents=True, exist_ok=True); (RUN / 'jobs.lua').write_text('\n'.join(out) + '} }\n')
        env = dict(os.environ, FAST='1', THREADS='no', SKIP='0' if args.shots or args.scenes else '9', CPUS=os.environ.get('CPUS', '2.5')); began = time.time()
        subprocess.run([HERE / 'dev/flycast_run.sh', rom, RUN, '280', '280', 'play_cases.lua'], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        log = (RUN / 'log.txt').read_text(errors='replace')
        if args.shots or args.scenes:
            (RUN / 'shots').mkdir(exist_ok=True)
            for f in (RUN / 'snap').glob('*_*.png'): shutil.move(f, RUN / 'shots' / f.name)
        if args.scenes: open(RUN / 'scenes.txt', 'a').write(''.join(l + '\n' for l in log.split('\n') if l.startswith('SCENE')))
        if 'SELECT' in log: s['select'] = True
        for i, t in re.findall(r'LINEUP (\d+) (\d+)', log):
            for n, x in s['lines'].items():
                if x[0] == int(i): x[1] = int(t)
        state.write_text(json.dumps(s)); got = set(re.findall(r'^DONE (\w+)', log, re.M))
        print(f'  {len(got)} of {len(batch)} fights in {time.time() - began:.0f} s, {len(todo)} to go', flush=True)
        for k, j in batch:
            done[k] = k in got
            if k not in got: print('  not finished:', k, log.strip().splitlines()[-1][:150]); lost.add(k)
        if not got: raise SystemExit('nothing was played: see build/cases/log.txt')
lost = set()

def scenes(rom, args):
    """Entrances (each fighter against the rivals he has one for, and with other random numbers) and win poses, the time running out on a weaker rival.
    Pictures: shots/NAME_TICK.png in the folder of the run; the animations shown: scenes.txt there."""
    who = dict(kyosuke=59, yun=61, maki=63, vega=65); jobs = {}
    def add(name, team, rivals, last=1, **more):
        jobs[name] = dict(line=tuple(x for p in zip(team, rivals) for x in p) + (0,) * 6, keys=[], pokes=more.pop('pokes', []), marks=[0, last], full=False, more=dict(more, every=40))
    others = lambda f: [f] + [x for x in who.values() if x != f][:2]
    for name, f in who.items():
        for rival, r in dict(ruby=19, ryu=0, zangief=1, dan=57, chunli=27, sakura=30, maki=63, vega=65, kyosuke=59, yun=61).items():
            if r != f: add(f'intro-{name}-{rival}', others(f), [r, 39, 15], scene='intro', rnd=[4, 1])
        for i, rnd in enumerate(((4, 1), (1, 2), (7, 3), (9, 77), (200, 5), (3, 250))):
            if i: add(f'intro-{name}-random{i}', others(f), [19, 39, 15], scene='intro', rnd=rnd)
            low = [(5, 0x80000000 | PL + SIZE * (1 + 2 * k) + 0x420, 2, 50) for k in range(3)]
            add(f'win-{name}-{i}', others(f), [19, 39, 15], last=700 if i else 2400, scene='win',
                pokes=low + [(20, VS + 0x40 | 0x80000000, 1, 1)] + [(t, a | 0x80000000, 1, v) for t in range(20, 200) for a, v in zip((0x0C283048, 0x0C283049), rnd)])
    play({k: j for k, j in jobs.items() if re.search(args.case, k)}, rom, args)

if __name__ == '__main__':
    p = argparse.ArgumentParser(); p.add_argument('--rom', default='build/kyosuke.bin'); p.add_argument('--dir', default='build/cases'); p.add_argument('--only'); p.add_argument('--case', default='')
    p.add_argument('--shift', type=int, default=2); p.add_argument('--ticks', type=int, default=11000); p.add_argument('--shots', action='store_true')
    p.add_argument('--at', type=lambda s: [int(x) for x in s.split(',')]); p.add_argument('--scenes', action='store_true'); p.add_argument('--again', action='store_true', help='only check the fights already recorded in the folder'); p.add_argument('--trace', action='store_true'); p.add_argument('--phases', type=int, default=4); p.add_argument('--list', action='store_true')
    args = p.parse_args(); rom = (HERE / args.rom).resolve(); RUN = HERE / args.dir; RUN.mkdir(parents=True, exist_ok=True); NM = {**nm(rom.stem), 'Krnd0': 0x0C283048, 'Krnd1': 0x0C283049}
    if args.scenes: scenes(rom, args); sys.exit()
    trace = args.trace
    cases = [c for c in all_cases() if (not args.only or c[0] in args.only.split(',')) and re.search(args.case, c[1])]
    print(len(cases), 'cases')
    if args.list: print('\n'.join(f'{a} {b}' for a, b, _ in cases)); sys.exit()
    if args.again: done.update((f.stem, True) for f in (RUN / 'out').glob('*.bin')); args.phases = 1
    else: shutil.rmtree(RUN / 'out', ignore_errors=True)
    results, root = {}, Path(tempfile.mkdtemp(prefix='cases-', dir=os.environ.get('SCRATCH') or RUN))
    for phase in range(1, args.phases + 1):
        left = [c for c in cases if results.get(c[:2]) != 'pass']
        if phase > 1: print(f'again, with the double frames elsewhere: {len(left)} cases')
        for _ in range(20):
            again = []; wanted.clear()
            for c in left:
                try:
                    d = root / f'{c[0]}-{c[1]}'; d.mkdir(exist_ok=True)
                    with contextlib.redirect_stdout(io.StringIO()): c[2](d)
                    r = 'pass'
                except Missing: again.append(c); r = None
                except AssertionError as e: r = 'FAIL ' + ' '.join(str(e).split())[:400]
                except Exception as e: r = f'ERROR {type(e).__name__} {e}'[:300]
                shutil.rmtree(root / f'{c[0]}-{c[1]}', ignore_errors=True)
                if trace and r: print(f'== {c[0]} {c[1]}: {r}'); print('\n'.join(show(list(folders)[-1])))
                if r == 'pass' or r and phase == 1: results[c[:2]] = r; keys_of[c[:2]] = current.get('key')
                elif r and r not in results[c[:2]]: results[c[:2]] += f' | {r}'
            left = again
            if not left or args.again: break
            play(dict(wanted), rom, args)
    shutil.rmtree(root)
    if args.shots:      # pictures named after their case
        for (a, b), k in keys_of.items():
            for f in (RUN / 'shots').glob(f'{k}_*.png'): shutil.move(f, RUN / 'shots' / f'{a}-{b}{f.name[len(k):]}')
    text = [f'{a} {b} [{keys_of.get((a, b))}]: {r}' for (a, b), r in results.items()]
    (RUN / 'results.txt').write_text('\n'.join(text) + '\n')
    print('\n'.join(t for t in text if not t.endswith(': pass'))); print(sum(r == 'pass' for r in results.values()), 'of', len(results), 'pass')
