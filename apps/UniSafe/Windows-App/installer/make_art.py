"""Draws the installer wizard images into installer\\build, in the same style as
UniView's installer: a green gradient panel with the app icon and a thin gold
rule (large), and the icon on bg.surface (small).

Usage: python installer/make_art.py   (needs Pillow; uses assets/icon.png)
"""

import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ICON = os.path.join(HERE, "..", "assets", "icon.png")
OUT = os.path.join(HERE, "build")

TOP = (0x14, 0x5A, 0x42)
BOTTOM = (0x06, 0x12, 0x0E)  # UniSafe's very dark green background
SURFACE = (0x0F, 0x3D, 0x2E)
GOLD = (0xD4, 0xA7, 0x2C)


def icon(size):
    return Image.open(ICON).convert("RGBA").resize((size, size), Image.LANCZOS)


def large(scale):
    w, h = round(164 * scale), round(314 * scale)
    img = Image.new("RGB", (w, h))
    for y in range(h):
        t = y / (h - 1)
        color = tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM))
        img.paste(color, (0, y, w, y + 1))
    logo = round(w * 0.70)
    cy = int(h * 0.36)
    img.paste(icon(logo), ((w - logo) // 2, cy - logo // 2), icon(logo))
    # thin gold rule under the icon
    ly, lw = cy + logo // 2 + int(14 * scale), int(w * 0.36)
    img.paste(GOLD, ((w - lw) // 2, ly, (w + lw) // 2, ly + max(1, int(2 * scale))))
    return img


def small(scale):
    s = round(55 * scale)
    img = Image.new("RGB", (s, s), SURFACE)
    img.paste(icon(s), (0, 0), icon(s))
    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    for pct, scale in ((100, 1.0), (150, 1.5), (200, 2.0)):
        large(scale).save(os.path.join(OUT, f"wizard-large-{pct}.bmp"))
        small(scale).save(os.path.join(OUT, f"wizard-small-{pct}.bmp"))


if __name__ == "__main__":
    main()
