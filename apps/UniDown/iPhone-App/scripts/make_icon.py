"""Draw the UNIDOWN app icon at 1024x1024 (same design as Web-App/static/icons/apple-touch-icon.png:
a glowing ring with a download arrow). Colours follow the UniApps design language
(UniView is the reference): dark-green tile gradient, gold ring and arrow."""

import sys

from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
SS = 3  # supersampling for smooth edges
S = SIZE * SS
TILE = ((0x17, 0x63, 0x4A), (0x0A, 0x2A, 0x20))  # top-left -> bottom-right
GOLD = ((0xF6, 0xD3, 0x65), (0xC9, 0x96, 0x1E))  # top -> bottom


def blend(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def tile() -> Image.Image:
    """Diagonal tile gradient, top-left to bottom-right."""
    small = Image.new("RGB", (256, 256))
    px = small.load()
    for y in range(256):
        for x in range(256):
            px[x, y] = blend(*TILE, (x + y) / 510)
    return small.resize((S, S), Image.BICUBIC)


def gradient() -> Image.Image:
    """Vertical gold gradient, top to bottom."""
    small = Image.new("RGB", (1, 256))
    for y in range(256):
        small.putpixel((0, y), blend(*GOLD, y / 255))
    return small.resize((S, S), Image.BICUBIC)


def shape_mask() -> Image.Image:
    m = Image.new("L", (S, S), 0)
    d = ImageDraw.Draw(m)
    c = S / 2
    r, w = 262 * SS, 74 * SS
    d.ellipse([c - r - w / 2, c - r - w / 2, c + r + w / 2, c + r + w / 2], fill=255)
    d.ellipse([c - r + w / 2, c - r + w / 2, c + r - w / 2, c + r - w / 2], fill=0)
    lw = 72 * SS
    top, bottom, arm = c - 175 * SS, c + 135 * SS, 122 * SS

    def line(p, q):
        d.line([p, q], fill=255, width=lw)
        for x, y in (p, q):
            d.ellipse([x - lw / 2, y - lw / 2, x + lw / 2, y + lw / 2], fill=255)

    line((c, top), (c, bottom))
    line((c - arm, bottom - arm), (c, bottom))
    line((c + arm, bottom - arm), (c, bottom))
    return m


def main(out: str) -> None:
    grad = gradient()
    mask = shape_mask()
    img = tile()
    # soft glow underneath
    glow_mask = mask.filter(ImageFilter.GaussianBlur(38 * SS)).point(lambda v: int(v * 0.45))
    img.paste(grad, (0, 0), glow_mask)
    img.paste(grad, (0, 0), mask)
    img.resize((SIZE, SIZE), Image.LANCZOS).save(out, "PNG")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "AppIcon.png")
