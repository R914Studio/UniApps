"""Draw the UNIDOWN app icon at 1024x1024 (same design as static/icons/apple-touch-icon.png:
a glowing gradient ring with a download arrow on a dark background)."""

import sys

from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
SS = 3  # supersampling for smooth edges
S = SIZE * SS
BG = (17, 16, 27)
C1 = (178, 92, 255)  # between --accent and --accent-2
C2 = (255, 79, 205)  # --accent-2


def gradient() -> Image.Image:
    """Diagonal gradient accent -> accent-2 (top-left to bottom-right)."""
    small = Image.new("RGB", (256, 256))
    px = small.load()
    for y in range(256):
        for x in range(256):
            t = min(1.0, max(0.0, (x + y) / 510 * 1.15 - 0.05))
            px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(C1, C2))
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
    img = Image.new("RGB", (S, S), BG)
    # soft glow underneath
    glow_mask = mask.filter(ImageFilter.GaussianBlur(38 * SS)).point(lambda v: int(v * 0.75))
    img.paste(grad, (0, 0), glow_mask)
    img.paste(grad, (0, 0), mask)
    img.resize((SIZE, SIZE), Image.LANCZOS).save(out, "PNG")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "AppIcon.png")
