#!/usr/bin/env python3
"""Draws what is behind the ready screen, after the look of UMVC2's select screen: draw_backdrop.py FOLDER. Needs Pillow and NumPy.
Writes backdrop.jpg, dark red with lines of blue text, and globe.png, a globe of light. Nothing in them is taken from a game."""
import os, random, sys
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont
out = sys.argv[1]; fonts = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../assets/fonts')
rng = np.random.default_rng(2); random.seed(2)

# Dark cells in a dark red web, wider than they are high.
W, H = 1920, 1200; w, h = W // 2, H // 2
y, x = np.mgrid[0:h, 0:w].astype('float32')
bend = lambda a, b, c: np.sin(a / 37 + c) * 9 + np.sin(b / 23 + 2 * c) * 6
px, py = x + bend(y, x, 1.0), (y + bend(x, y, 2.3)) * 1.7
near = np.full((h, w), 1e9, 'float32'); second = near.copy()
for cx, cy in zip(rng.uniform(-60, w + 60, 170), rng.uniform(-60, h * 1.7 + 60, 170)):
    d = np.hypot(px - cx, py - cy); second = np.minimum(second, np.maximum(d, near)); near = np.minimum(near, d)
web = np.clip(1 - (second - near) / 26, 0, 1)[..., None] ** 0.8
base = np.array([30, 5, 14]) * (1 - web) + np.array([104, 10, 38]) * web
base *= (1.08 - 0.5 * np.hypot((x - w * .4) / w, (y - h * .45) / h))[..., None]
back = Image.fromarray(np.clip(base, 0, 255).astype('uint8')).resize((W, H), Image.BICUBIC).filter(ImageFilter.GaussianBlur(1.5))

# Text running across it: blocks of small code, and the name in large letters.
text = Image.new('RGB', (W, H)); draw = ImageDraw.Draw(text)
small = ImageFont.truetype(f'{fonts}/BootyLabel.ttf', 17); large = ImageFont.truetype(f'{fonts}/BootyPoster.ttf', 46)
for _ in range(17):
    bx, by = random.randrange(-80, W - 200), random.randrange(-20, H)
    for row in range(random.randrange(4, 12)):
        line = ' '.join(''.join(random.choice('0123456789ABCDEF') for _ in range(random.randrange(2, 9))) for _ in range(random.randrange(2, 6)))
        draw.text((bx + random.choice((0, 0, 34)), by + row * 21), line, (4, 50, 84), small)
for i, ty in enumerate(range(40, H, 232)):
    tx = (-900, -260, -1310, -620, -80)[i % 5]
    while tx < W:
        draw.text((tx, ty), 'ULTIMATE MARVEL VS. CAPCOM 2', (2, 44, 78), large); tx += 1710
streak = text.resize((W // 24, H), Image.BOX).resize((W, H), Image.BICUBIC)
back = ImageChops.add(back, ImageChops.add(text.filter(ImageFilter.GaussianBlur(1.3)), streak.point(lambda v: v // 3)))
back.save(f'{out}/backdrop.jpg', quality=86, optimize=True, progressive=False)

# The globe: meridians and parallels of a sphere leaned toward the eye, brighter in front than behind.
S = 2000; R = 0.45 * S; lean = np.radians(18)
def seen(lat, lon):
    X = np.cos(lat) * np.sin(lon); Y = np.sin(lat); Z = np.cos(lat) * np.cos(lon)
    return S / 2 + R * X, S / 2 - R * (Y * np.cos(lean) - Z * np.sin(lean)), Y * np.sin(lean) + Z * np.cos(lean)
globe = Image.new('RGB', (S, S)); draw = ImageDraw.Draw(globe)
turn = np.linspace(-np.pi, np.pi, 241); rise = np.linspace(-np.pi / 2, np.pi / 2, 121)
lines = [seen(rise, np.full_like(rise, a)) for a in np.radians(np.arange(0, 360, 10) + 4)] + [seen(np.full_like(turn, a), turn) for a in np.radians(np.arange(-80, 81, 10))]
top, low = np.array([70, 170, 255]), np.array([214, 70, 255])
for front in (False, True):
    for X, Y, Z in lines:
        for k in range(len(X) - 1):
            if (Z[k] > 0) != front: continue
            c = top + (low - top) * np.clip(Y[k] / S, 0, 1); c = c * (0.9 if front else 0.3)
            draw.line((X[k], Y[k], X[k + 1], Y[k + 1]), tuple(int(v) for v in c), 5 if front else 3)
draw.ellipse((S / 2 - R, S / 2 - R, S / 2 + R, S / 2 + R), outline=(150, 150, 255), width=6)
globe = globe.resize((S // 2, S // 2), Image.LANCZOS)
for r, much in ((5, 1.0), (18, 0.9)): globe = ImageChops.add(globe, globe.filter(ImageFilter.GaussianBlur(r)).point(lambda v: min(255, int(v * much))))
# Light, so it is as solid as it is bright.
a = np.asarray(globe).astype('float32'); solid = a.max(2)
rgb = np.where(solid[..., None] > 0, a * 255 / np.maximum(solid, 1)[..., None], 0)
Image.fromarray(np.dstack([rgb, solid]).clip(0, 255).astype('uint8'), 'RGBA').save(f'{out}/globe.png', optimize=True)
