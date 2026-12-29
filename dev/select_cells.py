#!/usr/bin/env python3
"""Compares the pictures two ROMs gave dev/select_cells.lua: dev/select_cells.py NEW/snap OLD/snap [sheet.png]
Says, for every stop of the two cursors, how many pixels differ outside the places that may: the added fighters' cells and those of the two who moved."""
import sys, os
from PIL import Image, ImageChops, ImageDraw
new, old = sys.argv[1:3]
# x, y ranges on the 640 x 480 picture: the four open cells and the bottom row's first three
MAY = [((196, 75), (222, 75), (195, 143), (160, 143)), ((158, 300), (194, 300), (205, 341), (280, 341), (281, 377), (186, 377))]
mask = Image.new('L', (640, 480), 255); d = ImageDraw.Draw(mask)
for p in MAY: d.polygon(p, fill=0)
names = sorted(n for n in os.listdir(new) if n.startswith('stop_') and os.path.exists(f'{old}/{n}')); same, worst = 0, []
for n in names:
    a, b = (Image.open(f'{x}/{n}').convert('RGB') for x in (new, old))
    diff = ImageChops.difference(a, b).convert('L').point(lambda v: 255 if v > 0 else 0)
    out = ImageChops.multiply(diff, mask); c = out.histogram()[255]; same += c == 0; worst.append((c, diff.histogram()[255], n, out.getbbox()))
print(f'{len(names)} stops, {same} with no difference outside the changed cells'); worst.sort(reverse=True)
for w in worst[:8]: print(*w)
if len(sys.argv) > 3:
    n = worst[0][2]; a, b = (Image.open(f'{x}/{n}').convert('RGB') for x in (new, old)); s = Image.new('RGB', (1920, 480)); s.paste(a, (0, 0)); s.paste(b, (640, 0))
    s.paste(ImageChops.difference(a, b).point(lambda v: min(255, v * 4)), (1280, 0)); s.save(sys.argv[3])
