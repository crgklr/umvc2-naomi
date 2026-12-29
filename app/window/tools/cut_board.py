#!/usr/bin/env python3
"""Cuts the two parts out of the picture of a NAOMI and its cartridge: cut_board.py PICTURE.png FOLDER. Needs Pillow and NumPy.
Writes board.png and cartridge.png at the same scale and a soft shadow for each, and says where the cartridge goes. The numbers are in ui/board.slint."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
picture = Image.open(sys.argv[1]).convert('RGB'); out = sys.argv[2]; W, H = picture.size
a = np.asarray(picture.filter(ImageFilter.MedianFilter(3))).astype(int)
# The plastic is warm; the white around it and the shadows on it are not. Whatever is reached from the edge of the picture is outside.
warm = (a[..., 0] - a[..., 2] > 7)
# The black socket at the far left stands on white, and has no shadow behind it.
socket = np.zeros((H, W), bool); socket[470:580, :60] = a[470:580, :60].sum(2) < 540
seen = Image.fromarray(np.where(warm | socket, 255, 0).astype('uint8'))
# Dark lines in the plastic reach its edge: they are bridged while the outside is filled, which then takes back what it lost.
fill = seen.filter(ImageFilter.MaxFilter(9)).copy(); ImageDraw.floodfill(fill, (0, 0), 128)
outside = Image.fromarray(np.where(np.asarray(fill) == 128, 255, 0).astype('uint8')).filter(ImageFilter.MaxFilter(9))
outside = (np.asarray(outside) == 255) & (np.asarray(seen) == 0)
# And the white corners behind the cartridge's arrow, which is at its left edge.
corner = (a.min(2) > 240) & ~warm; corner[:, :1480] = corner[:, 1530:] = False
fill = Image.fromarray(np.where(outside | corner, 0, 255).astype('uint8')).copy(); ImageDraw.floodfill(fill, (0, 0), 128)
solid = np.asarray(fill) != 128
def even(m, wide=61):
    """The left edge without its teeth: each row begins where the rows around it do. Corners and steps stay."""
    rows = np.nonzero(m.any(1))[0]; first = m[rows].argmax(1); h = wide // 2
    near = np.lib.stride_tricks.sliding_window_view(np.pad(first, h, mode='edge'), wide)
    for y, at, was in zip(rows, np.median(near, 1).astype(int), first):
        if abs(at - was) < 8: m[y, :at] = False; m[y, at:at + 12] = True
    return m
def part(left, right, sides):
    m = np.zeros((H, W), bool); m[:, left:right] = solid[:, left:right]
    m = Image.fromarray(np.where(m, 255, 0).astype('uint8')).filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(5))   # no specks
    m = np.asarray(m) > 0
    if 'left' in sides: m = even(m.copy())
    if 'top' in sides: m = even(m.T.copy()).T
    if 'right' in sides: m = even(m[:, ::-1].copy())[:, ::-1]
    if 'bottom' in sides: m = even(m.T[:, ::-1].copy())[:, ::-1].T
    m = Image.fromarray(np.where(m, 255, 0).astype('uint8'))
    # drawn in by a pixel and a half, clear of the white
    return m.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(1.6)).point(lambda v: max(0, min(255, (v - 118) * 6)))
gap = int(np.argmin(solid[:, W // 2:int(W * .62)].sum(0))) + W // 2
# The board's right side has ribs, which are no teeth.
parts = {'board': part(0, gap, ('left', 'top', 'bottom')), 'cartridge': part(gap, W, ('left', 'top', 'right', 'bottom'))}
WIDE = 1000     # of the board, in the app
left, top, right, bottom = parts['board'].getbbox(); scale = WIDE / (right - left); SOFT = 60
for name, m in parts.items():
    box = m.getbbox(); size = [round((box[i + 2] - box[i]) * scale) for i in (0, 1)]
    cut = picture.convert('RGBA'); cut.putalpha(m); cut = cut.crop(box)
    # Shrunk with its colors weighed by how solid they are, so that no white from outside comes in at the edge.
    cut = cut.convert('RGBa').resize(size, Image.LANCZOS).convert('RGBA'); cut.save(f'{out}/{name}.png', optimize=True)
    # The shadow has this much room on every side, and is kept at a quarter of the size: there is nothing sharp in it.
    dark = Image.new('L', (size[0] + 2 * SOFT, size[1] + 2 * SOFT)); dark.paste(cut.getchannel('A'), (SOFT, SOFT))
    dark = dark.filter(ImageFilter.GaussianBlur(SOFT / 3)).resize((dark.width // 4, dark.height // 4), Image.LANCZOS)
    shade = Image.new('RGBA', dark.size); shade.putalpha(dark); shade.save(f'{out}/{name}_shadow.png', optimize=True)
    print(f'{name}: {size[0]} x {size[1]}, in the picture {(box[0] - left) * scale:.0f}, {(box[1] - top) * scale:.0f} from the board')
# Where it sits, found by eye on the whole picture: its body fills the metal rim of the opening.
print(f'in its place: {89 * scale:.0f}, {48 * scale:.0f}')
