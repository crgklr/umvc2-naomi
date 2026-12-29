#!/usr/bin/env python3
"""Compares two runs of dev/play_teams.lua frame by frame: dev/same.py LOG LOG"""
import re, sys
def load(p): return [l.split() for l in open(p, errors='replace') if re.match(r'F\d+ \d+ ', l)]
def lines(p, k): return [l.strip() for l in open(p, errors='replace') if l.startswith(k)]
a, b = load(sys.argv[1]), load(sys.argv[2]); n = min(len(a), len(b))
first = next((i for i in range(n) if a[i] != b[i]), None)
h = [lines(p, 'HIT') for p in sys.argv[1:3]]; m = min(map(len, h))
print(f'{n} frames of the fight, {m} hits:', 'the same to the last byte' if first is None else f'the same until frame {a[first][0]}: {a[first][1:]} / {b[first][1:]}')
sys.exit(0 if n and first is None else 1)
