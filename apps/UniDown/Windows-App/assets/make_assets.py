"""Draws the Windows app's images into this folder:

- logo.png: the UNIDOWN wordmark (same geometry as the web logo SVG: "UNID",
  an "O" that is a download button, "WN"). "UNI" and the "O" are gold, the
  rest ivory, as in the UniApps design language.
- icon.png / unidown.ico: the ring-and-arrow app icon on the dark-green tile.

Usage: python assets/make_assets.py   (needs Pillow)
"""

import os

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "..", "..", "iPad-App", "UniDown", "Resources", "Fonts", "SpaceGrotesk-Bold.ttf")

GOLD = ((0xF6, 0xD3, 0x65), (0xC9, 0x96, 0x1E))  # top -> bottom
TILE = ((0x17, 0x63, 0x4A), (0x0A, 0x2A, 0x20))  # top-left -> bottom-right
IVORY = (0xF3, 0xEB, 0xD3)


def blend(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def vertical(size, colors, top, bottom):
    """A vertical gradient that runs from y=top to y=bottom."""
    w, h = size
    col = Image.new("RGB", (1, h))
    for y in range(h):
        col.putpixel((0, y), blend(*colors, min(1, max(0, (y - top) / max(1, bottom - top)))))
    return col.resize((w, h))


def diagonal(size, colors):
    small = Image.new("RGB", (128, 128))
    for y in range(128):
        for x in range(128):
            small.putpixel((x, y), blend(*colors, (x + y) / 254))
    return small.resize(size, Image.BICUBIC)


def logo(scale=2):
    """The wordmark, geometry from the web SVG (viewBox -4 0 532 120)."""
    pad = 16 * scale
    W, H = 536 * scale + 2 * pad, 120 * scale + 2 * pad
    ox, oy = (4 * scale) + pad, pad  # SVG x=0 is 4 units in from the left edge
    font = ImageFont.truetype(FONT, 104 * scale)
    gold_mask = Image.new("L", (W, H), 0)
    ivory_mask = Image.new("L", (W, H), 0)

    def word(mask, text, x):
        d = ImageDraw.Draw(mask)
        for ch in text:
            d.text((ox + x, oy + 96 * scale), ch, font=font, fill=255, anchor="ls")
            x += font.getlength(ch) + 2 * scale  # letter-spacing 2
        return x

    x = word(gold_mask, "UNI", 0)
    word(ivory_mask, "D", x)
    word(ivory_mask, "WN", 352 * scale)
    # The "O": a download button (circle r=42, stroke 15; arrow stroke 10).
    d = ImageDraw.Draw(gold_mask)
    cx, cy, r, w = ox + 300 * scale, oy + 58 * scale, 42 * scale, 15 * scale
    d.ellipse((cx - r - w / 2, cy - r - w / 2, cx + r + w / 2, cy + r + w / 2), fill=255)
    d.ellipse((cx - r + w / 2, cy - r + w / 2, cx + r - w / 2, cy + r - w / 2), fill=0)
    lw = 10 * scale

    def line(p, q):
        d.line([p, q], fill=255, width=lw)
        for px, py in (p, q):
            d.ellipse((px - lw / 2, py - lw / 2, px + lw / 2, py + lw / 2), fill=255)

    line((cx, cy - 20 * scale), (cx, cy + 14 * scale))
    line((cx - 14 * scale, cy + 1 * scale), (cx, cy + 15 * scale))
    line((cx + 14 * scale, cy + 1 * scale), (cx, cy + 15 * scale))

    art = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    art.paste(vertical((W, H), GOLD, oy, oy + 120 * scale), (0, 0), gold_mask)
    art.paste(Image.new("RGB", (W, H), IVORY), (0, 0), ivory_mask)
    # Soft glow under the letters (the SVG's feGaussianBlur, at half strength).
    glow = art.filter(ImageFilter.GaussianBlur(6 * scale))
    glow.putalpha(glow.getchannel("A").point(lambda v: v // 2))
    return Image.alpha_composite(glow, art)


def icon(size=1024):
    """Ring and arrow on a rounded tile: option A "Bigger ring" (2026-11-23), the
    gold filling the tile like UniTV's and UniSafe's symbols. Units are the
    256-pt tile: ring radius 80, stroke 20 (like UniSafe's shackle); arrow stroke 18."""
    S = size
    tile_mask = Image.new("L", (S, S), 0)
    m = S / 256
    ImageDraw.Draw(tile_mask).rounded_rectangle((8 * m, 8 * m, 248 * m, 248 * m), radius=56 * m, fill=255)
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    out.paste(diagonal((S, S), TILE), (0, 0), tile_mask)

    c = S / 2
    shape = Image.new("L", (S, S), 0)
    d = ImageDraw.Draw(shape)
    r, w = 80 * m, 20 * m
    d.ellipse((c - r - w / 2, c - r - w / 2, c + r + w / 2, c + r + w / 2), fill=255)
    d.ellipse((c - r + w / 2, c - r + w / 2, c + r - w / 2, c + r - w / 2), fill=0)
    lw = 18 * m

    def line(p, q):
        d.line([p, q], fill=255, width=round(lw))
        for x, y in (p, q):
            d.ellipse((x - lw / 2, y - lw / 2, x + lw / 2, y + lw / 2), fill=255)

    line((c, c - 50 * m), (c, c + 36 * m))  # shaft
    line((c - 34 * m, c + 4 * m), (c, c + 38 * m))  # arrow head
    line((c + 34 * m, c + 4 * m), (c, c + 38 * m))

    gold = vertical((S, S), GOLD, c - r - w / 2, c + r + w / 2)
    glow_mask = shape.filter(ImageFilter.GaussianBlur(6 * m)).point(lambda v: int(v * 0.45))
    glow_mask = Image.composite(glow_mask, Image.new("L", (S, S), 0), tile_mask)
    out.paste(gold, (0, 0), glow_mask)
    out.paste(gold, (0, 0), shape)
    return out


def main():
    logo().save(os.path.join(HERE, "logo.png"))
    big = icon(1024)
    big.resize((256, 256), Image.LANCZOS).save(os.path.join(HERE, "icon.png"))
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [big.resize((s, s), Image.LANCZOS) for s in sizes]
    frames[-1].save(os.path.join(HERE, "unidown.ico"), format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])


if __name__ == "__main__":
    main()
