#!/usr/bin/env python3
"""Draws the made-up games' labels for the README's shelf pictures, so they show no one else's
art: each a sky, a sun or a moon, hills or waves, and the title over them. Run it with Pillow:

    python3 site/media/readme/labels.py

It writes site/media/readme/card/Labels/<system>/<game>.png at the sizes Labels/README.txt asks
for. The font is Pixel Code, the one Proto-Zero draws in.
"""

import math
import os
import random

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "../../../crates/omega-ui/assets/PixelCode-Regular.ttf")
OUT = os.path.join(HERE, "card/Labels")

SIZES = {"GBA": (1280, 661), "GB": (1024, 901), "GBC": (1024, 901), "SNES": (1280, 661)}

# system, title, sky top, sky bottom, sun, ground, scene
GAMES = [
    ("GBA", "Star Courier", "#0b1033", "#5a2a8a", "#ffd56b", "#1a1440", "hills"),
    ("GBA", "Neon Drift", "#12002b", "#ff2e88", "#fff066", "#0a0018", "grid"),
    ("GBA", "Moss & Moon", "#06221c", "#2f7a5a", "#e8f5d0", "#0b2e1f", "forest"),
    ("GBA", "Tide Runner", "#0a3d62", "#48c9e0", "#fff3c4", "#0b5a7a", "waves"),
    ("GBA", "Sky Forge", "#3b1d0e", "#f08a3c", "#fff1b8", "#2a130a", "peaks"),
    ("GBA", "Pixel Knight", "#1b1b3a", "#b44a5a", "#f6e7b0", "#221a2e", "castle"),
    ("GB", "Lantern Cave", "#1e2a10", "#8bac0f", "#e0f8a0", "#0f380f", "peaks"),
    ("GBC", "Coral Quest", "#063a5c", "#26b5c9", "#ffe28a", "#0a6b7a", "waves"),
    ("SNES", "Iron Comet", "#050b24", "#3a4fb0", "#ffb347", "#0b1030", "hills"),
]


def hex_rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def sky(w, h, top, bottom):
    img = Image.new("RGB", (w, h))
    px = img.load()
    for y in range(h):
        c = mix(top, bottom, (y / (h - 1)) ** 1.3)
        for x in range(w):
            px[x, y] = c
    return img


def stars(d, w, h, rng, colour):
    for _ in range(90):
        x, y = rng.randrange(w), rng.randrange(int(h * 0.55))
        r = rng.choice((1, 2, 2, 3))
        d.rectangle([x, y, x + r, y + r], fill=colour)


def ridge(d, w, h, base, amp, colour, rng, sharp=False):
    pts = [(0, h)]
    phase = rng.random() * 6
    for x in range(0, w + 16, 16):
        t = x / w * math.pi * 2
        y = base - amp * (abs(math.sin(t * 1.3 + phase)) if sharp else (math.sin(t * 1.1 + phase) * 0.6 + math.sin(t * 2.7 + phase * 2) * 0.4))
        pts.append((x, y))
    pts.append((w, h))
    d.polygon(pts, fill=colour)


def scene(img, kind, ground, sun, rng):
    w, h = img.size
    d = ImageDraw.Draw(img)
    g = hex_rgb(ground)
    s = hex_rgb(sun)
    # the sun or moon, with a soft glow
    cx, cy, r = int(w * 0.68), int(h * 0.36), int(h * 0.17)
    glow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(glow).ellipse([cx - r * 2, cy - r * 2, cx + r * 2, cy + r * 2], fill=90)
    glow = glow.filter(ImageFilter.GaussianBlur(r * 0.8))
    img.paste(Image.new("RGB", (w, h), s), (0, 0), glow)
    d = ImageDraw.Draw(img)
    stars(d, w, h, rng, mix(s, (255, 255, 255), 0.5))
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=s)
    far = mix(g, s, 0.25)
    if kind == "grid":
        horizon = int(h * 0.62)
        d.rectangle([0, horizon, w, h], fill=g)
        line = hex_rgb("#ff2e88")
        for i in range(-12, 13):
            d.line([(w / 2 + i * 40, horizon), (w / 2 + i * 260, h)], fill=line, width=3)
        y, step = horizon, 8
        while y < h:
            d.line([(0, y), (w, y)], fill=line, width=3)
            y += step
            step = int(step * 1.45) + 2
    elif kind == "waves":
        for i, t in enumerate((0.58, 0.68, 0.8)):
            ridge(d, w, h, h * t, h * 0.03, mix(g, s, 0.3 - i * 0.12), rng)
    elif kind == "peaks":
        ridge(d, w, h, h * 0.62, h * 0.22, far, rng, sharp=True)
        ridge(d, w, h, h * 0.8, h * 0.16, g, rng, sharp=True)
    elif kind == "forest":
        ridge(d, w, h, h * 0.66, h * 0.08, far, rng)
        for x in range(-20, w + 40, 46):
            th = rng.randint(int(h * 0.18), int(h * 0.34))
            base = h * 0.86
            d.polygon([(x, base), (x + 26, base - th), (x + 52, base)], fill=g)
        d.rectangle([0, int(h * 0.85), w, h], fill=g)
    elif kind == "castle":
        ridge(d, w, h, h * 0.7, h * 0.06, far, rng)
        bx = int(w * 0.18)
        top = int(h * 0.42)
        d.rectangle([bx, top, bx + 220, h], fill=g)
        for i in range(6):
            d.rectangle([bx + i * 40, top - 26, bx + i * 40 + 22, top], fill=g)
        d.rectangle([bx + 150, top - 120, bx + 210, top], fill=g)
        d.polygon([(bx + 140, top - 120), (bx + 180, top - 190), (bx + 220, top - 120)], fill=g)
        d.rectangle([bx + 92, h - 120, bx + 128, h], fill=mix(g, (0, 0, 0), 0.5))
        d.rectangle([0, int(h * 0.88), w, h], fill=g)
    else:  # hills
        ridge(d, w, h, h * 0.68, h * 0.1, far, rng)
        ridge(d, w, h, h * 0.82, h * 0.08, g, rng)


def title(img, text, top=0.08):
    w, h = img.size
    d = ImageDraw.Draw(img)
    size = int(h * 0.2)
    font = ImageFont.truetype(FONT, size)
    while d.textlength(text.upper(), font=font) > w * 0.86:
        size -= 4
        font = ImageFont.truetype(FONT, size)
    text = text.upper()
    tw = d.textlength(text, font=font)
    x, y = (w - tw) / 2, h * top
    shadow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(shadow).text((x + 8, y + 10), text, font=font, fill=200)
    img.paste(Image.new("RGB", (w, h), (0, 0, 0)), (0, 0), shadow.filter(ImageFilter.GaussianBlur(6)))
    d = ImageDraw.Draw(img)
    d.text((x, y), text, font=font, fill=(255, 255, 255), stroke_width=max(4, size // 14), stroke_fill=(20, 16, 30))


def main():
    for system, name, top, bottom, sun, ground, kind in GAMES:
        w, h = SIZES[system]
        rng = random.Random(name)
        img = sky(w, h, hex_rgb(top), hex_rgb(bottom))
        scene(img, kind, ground, sun, rng)
        # the SNES cart's window cuts the label's top off: its title sits lower
        title(img, name, 0.2 if system == "SNES" else 0.08)
        os.makedirs(os.path.join(OUT, system), exist_ok=True)
        img.save(os.path.join(OUT, system, f"{name}.png"), optimize=True)
        print(system, name)


if __name__ == "__main__":
    main()
