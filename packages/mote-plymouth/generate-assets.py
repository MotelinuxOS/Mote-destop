#!/usr/bin/env python3
"""Generate the Mote Grid boot splash raster assets from vector geometry and the Mote font."""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ap = argparse.ArgumentParser()
ap.add_argument('--font', default=str(Path(__file__).resolve().parents[3] / 'mote-design/src/display/MoteDisplaySC-Regular.ttf'))
ap.add_argument('--out', default=str(Path(__file__).resolve().parent))
args = ap.parse_args()
font_path = Path(args.font)
out = Path(args.out)
out.mkdir(parents=True, exist_ok=True)

# Mote Grid visual contract (matches design/grid.css and docs/grid-desktop.md).
BG = (16, 16, 21, 255)       # #101015
PANEL = (23, 23, 30, 255)    # #17171E
LINE = (53, 53, 62, 255)     # #35353E
INK = (248, 248, 251, 255)   # #F8F8FB
MINT = (112, 214, 188, 255)  # #70D6BC
IRIS = (172, 154, 255, 255)  # #AC9AFF
CELL = (20, 21, 27, 255)     # #14151B

def supersampled(size, draw_fn, factor=4):
    w, h = size
    im = Image.new('RGBA', (w * factor, h * factor), (0, 0, 0, 0))
    draw_fn(ImageDraw.Draw(im), factor)
    return im.resize(size, Image.LANCZOS)

# Hexagon M mark (same geometry as mote.svg and the website logo), 2x logical.
mark_asset = 224
im = Image.new('RGBA', (mark_asset, mark_asset), (0, 0, 0, 0))
factor = 4
canvas = Image.new('RGBA', (mark_asset * factor, mark_asset * factor), (0, 0, 0, 0))
d = ImageDraw.Draw(canvas)
scale = mark_asset * factor / 32
hexagon = [(8, 4), (24, 4), (32, 16), (24, 28), (8, 28), (0, 16)]
mark = [(7, 10), (11, 10), (16, 15), (21, 10), (25, 10), (25, 22), (21, 22), (21, 16), (16, 21), (11, 16), (11, 22), (7, 22)]
d.polygon([(x * scale, y * scale) for x, y in hexagon], fill=MINT)
d.polygon([(x * scale, y * scale) for x, y in mark], fill=(0, 0, 0, 0))
im = canvas.resize((mark_asset, mark_asset), Image.LANCZOS)
im.save(out / 'mote-mark.png')

# Wordmark: Mote Display SC, 2x logical.
def render_wordmark():
    font = ImageFont.truetype(str(font_path), 208)
    text = 'Mote Linux'
    tmp = Image.new('RGBA', (1800, 420), (0, 0, 0, 0))
    draw = ImageDraw.Draw(tmp)
    x = 20
    for ch in text:
        draw.text((x, 40), ch, font=font, fill=INK)
        x += draw.textlength(ch, font=font) + 8
    bbox = tmp.getbbox()
    return tmp.crop((max(0, bbox[0] - 8), max(0, bbox[1] - 8), min(tmp.width, bbox[2] + 8), min(tmp.height, bbox[3] + 8)))

word = render_wordmark()
word.save(out / 'mote-wordmark.png')

# Frame line source, corner brackets, top-right iris grid accent and bottom-left boot label.
Image.new('RGBA', (8, 8), LINE).save(out / 'mote-line.png')

def draw_corner_tl(d, f):
    length = 44 * f
    width = 2 * f
    d.rectangle([0, 0, length, width - 1], fill=MINT)
    d.rectangle([0, 0, width - 1, length], fill=MINT)

def draw_corner_br(d, f):
    size = 88 * f
    length = 44 * f
    width = 2 * f
    d.rectangle([size - length, size - width, size - 1, size - 1], fill=MINT)
    d.rectangle([size - width, size - length, size - 1, size - 1], fill=MINT)

supersampled((88, 88), draw_corner_tl).save(out / 'mote-corner-tl.png')
supersampled((88, 88), draw_corner_br).save(out / 'mote-corner-br.png')

def draw_accent_tr(d, f):
    s = 1 * f
    # outer crosshair lines, echoing the Mote Grid wallpaper
    d.rectangle([0, 0, 30 * f, s - 1], fill=IRIS)
    d.rectangle([0, 0, s - 1, 30 * f], fill=IRIS)
    d.rectangle([0, 128 * f, 156 * f, 130 * f - 1], fill=IRIS)
    d.rectangle([156 * f, 0, 158 * f - 1, 130 * f], fill=IRIS)
    # 2 x 2 square grid motif
    d.rectangle([46 * f, 34 * f, 82 * f, 70 * f], fill=IRIS)
    d.rectangle([96 * f, 34 * f, 132 * f, 70 * f], fill=(172, 154, 255, 92))
    d.rectangle([46 * f, 84 * f, 82 * f, 120 * f], fill=(172, 154, 255, 52))
    d.rectangle([96 * f, 84 * f, 132 * f, 120 * f], fill=(172, 154, 255, 26))
    d.rectangle([156 * f, 128 * f, 174 * f, 146 * f], fill=IRIS)

supersampled((176, 176), draw_accent_tr).save(out / 'mote-accent-tr.png')

def render_label():
    font = ImageFont.truetype(str(font_path), 30)
    label = Image.new('RGBA', (640, 120), (0, 0, 0, 0))
    draw = ImageDraw.Draw(label)
    # wallpaper-style underline: ink rule with a mint lead segment
    draw.rectangle([0, 0, 520, 3], fill=(248, 248, 251, 140))
    draw.rectangle([0, 0, 156, 3], fill=MINT)
    x = 0
    for ch in 'MOTE LINUX / BOOT':
        draw.text((x, 32), ch, font=font, fill=(112, 214, 188, 150))
        x += draw.textlength(ch, font=font) + 7
    return label

render_label().save(out / 'mote-label.png')

# Grid cells: dim outlined cells plus one iris active cell.
def draw_cell(d, f):
    size = 20 * f
    d.rectangle([0, 0, size - 1, size - 1], fill=CELL)
    d.rectangle([0, 0, size - 1, size - 1], outline=LINE, width=2 * f)

supersampled((20, 20), draw_cell).save(out / 'mote-cell.png')
Image.new('RGBA', (20, 20), IRIS).save(out / 'mote-cell-active.png')

# Progress track / fill (1px logical at 1080p).
Image.new('RGBA', (560, 2), LINE).save(out / 'mote-track.png')
Image.new('RGBA', (560, 2), MINT).save(out / 'mote-fill.png')

# Dialog box, entry field, bullet and lock (same right-angle language).
def rect(size, fill, border, accent=False):
    def draw(d, f):
        w, h = size
        d.rectangle([0, 0, w * f - 1, h * f - 1], fill=fill, outline=border, width=2 * f)
        if accent:
            d.rectangle([48 * f, 0, 144 * f, 4 * f], fill=IRIS)
    return supersampled(size, draw)

rect((880, 224), PANEL, LINE, accent=True).save(out / 'mote-box.png')
rect((640, 68), BG, LINE).save(out / 'mote-entry.png')
Image.new('RGBA', (16, 16), MINT).save(out / 'mote-bullet.png')

def draw_lock(d, f):
    d.arc([10 * f, 4 * f, 30 * f, 32 * f], 180, 360, fill=IRIS, width=4 * f)
    d.rectangle([10 * f, 18 * f, 30 * f, 44 * f], outline=IRIS, width=4 * f)
    d.rectangle([18 * f, 26 * f, 22 * f, 34 * f], fill=IRIS)
supersampled((40, 48), draw_lock).save(out / 'mote-lock.png')

# 1080p preview composition matching mote.script layout.
from math import sin

def render_preview(active_cell=7, frame=0):
    W, H = 1920, 1080
    bg = Image.new('RGB', (W, H), BG[:3])
    draw = ImageDraw.Draw(bg, 'RGBA')
    inset = 48
    fx, fy = inset, inset
    fw, fh = W - inset * 2, H - inset * 2
    draw.rectangle([fx, fy, fx + fw, fy], fill=LINE)
    draw.rectangle([fx, fy + fh, fx + fw, fy + fh], fill=LINE)
    draw.rectangle([fx, fy, fx, fy + fh], fill=LINE)
    draw.rectangle([fx + fw, fy, fx + fw, fy + fh], fill=LINE)
    # corner brackets
    draw.rectangle([fx, fy, fx + 44, fy], fill=MINT)
    draw.rectangle([fx, fy, fx, fy + 44], fill=MINT)
    draw.rectangle([fx + fw - 44, fy + fh, fx + fw, fy + fh], fill=MINT)
    draw.rectangle([fx + fw, fy + fh - 44, fx + fw, fy + fh], fill=MINT)
    # top-right iris grid accent
    accent = Image.open(out / 'mote-accent-tr.png').resize((88, 88), Image.LANCZOS)
    accent.putalpha(accent.getchannel('A').point(lambda a: int(a * (0.72 + 0.28 * (0.5 + 0.5 * sin(frame * 0.06))))))
    bg.paste(accent, (fx + fw - 28 - 88, fy + 28), accent)
    # bottom-left label
    label = Image.open(out / 'mote-label.png').resize((320, 60), Image.LANCZOS)
    bg.paste(label, (fx + 28, fy + fh - 28 - 60), label)
    # center composition
    mark = Image.open(out / 'mote-mark.png').resize((112, 112), Image.LANCZOS)
    word_img = word.resize((word.width // 2, word.height // 2), Image.LANCZOS)
    cell = Image.open(out / 'mote-cell.png').resize((10, 10), Image.LANCZOS)
    active = Image.open(out / 'mote-cell-active.png').resize((10, 10), Image.LANCZOS)
    gap = 10
    cells_w = 11 * 10 + 10 * gap
    track_h = 1
    block_h = 112 + 24 + word_img.height + 28 + 10 + 24 + track_h
    top = (H - block_h) // 2
    bg.paste(mark, (W // 2 - 56, top), mark)
    word_y = top + 112 + 24
    bg.paste(word_img, (W // 2 - word_img.width // 2, word_y), word_img)
    cells_y = word_y + word_img.height + 28
    cells_x = W // 2 - cells_w // 2
    for i in range(11):
        bg.paste(cell, (cells_x + i * (10 + gap), cells_y), cell)
    bg.paste(active, (cells_x + active_cell * (10 + gap), cells_y), active)
    track_y = cells_y + 10 + 24
    draw.rectangle([W // 2 - 140, track_y, W // 2 + 140, track_y], fill=LINE)
    draw.rectangle([W // 2 - 140, track_y, W // 2 - 140 + 28, track_y], fill=MINT)
    return bg

render_preview().save(out / 'preview.png')

# Animated GIF preview.
frames = []
for i in range(44):
    active = (i // 4) % 11
    frames.append(render_preview(active, i).convert('P', palette=Image.ADAPTIVE, colors=64))
frames[0].save(out / 'preview.gif', save_all=True, append_images=frames[1:], duration=80, loop=0, optimize=True)
print('generated Mote Grid splash assets in', out, 'and preview.png / preview.gif')
