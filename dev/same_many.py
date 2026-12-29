#!/usr/bin/env python3
"""The same fights on two ROMs, compared frame by frame like dev/same_all.sh, but several fights to one emulator run.
  dev/same_many.py ROM_A ROM_B FOLDER [--moves | --cpu] [--frames 1500] [--teams 1-24]
--moves: play_moves.lua with AIM=1 (random moves, the teams of same_all.sh that put every changed fighter in front); --cpu: play_teams.lua. With - as ROM_B it only plays.
--pictures 60: also a picture of every 60th frame from both, compared (nothing is skipped then, so it is slower).
--one: only player 1 puts a coin in, for play_first.lua.
--script play_cpu.lua --list '3b 3d 3f 41 13 27/3d 3b 13 3f 41 0f': another script and other teams."""
import argparse, os, re, shutil, subprocess, sys
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
p = argparse.ArgumentParser(); p.add_argument('a'); p.add_argument('b'); p.add_argument('folder'); p.add_argument('--cpu', action='store_true'); p.add_argument('--moves', action='store_true')
p.add_argument('--frames', type=int, default=1500); p.add_argument('--teams', default='1-24'); p.add_argument('--each', type=int, default=5); p.add_argument('--seed', default='1')
p.add_argument('--pictures', type=int); p.add_argument('--one', action='store_true'); p.add_argument('--script'); p.add_argument('--list')
p.add_argument('--force', help='address of _arcade_stage_force in ROM_B: its fights get the stages they had in ROM_A')
p.add_argument('--keep', action='store_true', help='ROM_A was played before, in the same folder: only ROM_B plays')
args = p.parse_args(); text = open(f'{HERE}/dev/same_all.sh').read(); lists = re.findall(r"<<'T'\n(.*?)\nT", text, re.S)
teams = args.list.split('/') if args.list else lists[1 if args.cpu else 0].split('\n'); lo, hi = map(int, args.teams.split('-')); teams = [(i, t) for i, t in enumerate(teams, 1) if lo <= i <= hi]
for name, rom in (('a', args.a), ('b', args.b)):
    if rom == '-' or args.keep and name == 'a': continue
    folder = f'{HERE}/{args.folder}/{name}'; shutil.rmtree(folder + '/out', ignore_errors=True); os.makedirs(folder + '/out')
    force = args.force if name == 'b' else None
    stage = lambda i: ', ' + re.search(r'^STAGE (\d+)', open(f'{HERE}/{args.folder}/a/out/{i}.txt').read(), re.M).group(1) if force else ''
    for k in range(0, len(teams), args.each):
        part = teams[k:k + args.each]
        open(folder + '/many.lua', 'w').write(('return { random = true, force = %s, ' % (f'0x8{force[-7:]}' if force else 'nil')) + 'one = %s, pictures = %s, script = "%s", frames = %d, teams = { %s } }\n' % ('true' if args.one else 'nil', args.pictures or 'nil', args.script or ('play_teams.lua' if args.cpu else 'play_moves.lua'), args.frames,
            ', '.join('{ %d, "%s"%s }' % (*t, stage(t[0])) for t in part)))
        env = dict(os.environ, FAST='1', SKIP='0' if args.pictures else os.environ.get('SKIP', '9'), THREADS='no', CPUS=os.environ.get('CPUS', '2.5'), SEED=args.seed)
        if not args.cpu and not args.script: env['AIM'] = '1'
        subprocess.run([f'{HERE}/dev/flycast_run.sh', rom, folder, '280', os.environ.get('EVERY', '280'), 'play_many.lua'], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        print(name, [i for i, _ in part], 'played:', re.findall(r'^DONE (\d+)', open(folder + '/log.txt', errors='replace').read(), re.M), flush=True)
if args.b == '-': sys.exit()
bad = 0
for i, t in teams:
    print(f'team {i} ({t}): ', end='', flush=True)
    bad |= subprocess.run([sys.executable, f'{HERE}/dev/same.py', f'{HERE}/{args.folder}/a/out/{i}.txt', f'{HERE}/{args.folder}/b/out/{i}.txt']).returncode
if args.pictures:
    import glob
    from PIL import Image, ImageChops
    same = other = 0
    for p in sorted(glob.glob(f'{HERE}/{args.folder}/a/out/*.png')):
        q = p.replace('/a/out/', '/b/out/')
        if not os.path.exists(q): print('missing', q); bad = 1; continue
        # without Flycast's own corner, bottom left
        x, y = (Image.open(z).convert('RGB').crop((0, 0, 640, 450)) for z in (p, q)); box = ImageChops.difference(x, y).getbbox()
        if box: other += 1; print('differs:', os.path.basename(p), box) if other < 20 else None
        else: same += 1
    print(same, 'pictures the same,', other, 'not')
sys.exit(bad)
