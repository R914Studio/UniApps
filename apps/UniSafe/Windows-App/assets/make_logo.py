"""Renders UniSafe's icon files in assets/ from the SVGs in assets/logo/.

Design: UniApps design language, logo option A "Padlock" (a gold padlock whose
shackle is the golden U, on the dark-green tile).

Usage: python assets/make_logo.py <svgrender.exe>
`svgrender` renders an SVG to raw RGBA with resvg: svgrender <in.svg> <size> <out.rgba>
"""
import os
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
LOGO = os.path.join(HERE, "logo")
RENDER = sys.argv[1]
GOLD = (0xD4, 0xA7, 0x2C)
TEXT = (0xF3, 0xEB, 0xD3)


def render(svg, size):
    with tempfile.TemporaryDirectory() as tmp:
        raw = os.path.join(tmp, "out.rgba")
        subprocess.run([RENDER, os.path.join(LOGO, svg), str(size), raw], check=True)
        with open(raw, "rb") as f:
            return Image.frombytes("RGBA", (size, size), f.read())


def wordmark(height):
    """Icon plus "UniSafe" on a transparent background."""
    icon = render("unisafe-icon.svg", height)
    font = ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", int(height * 0.62))
    gap = int(height * 0.22)
    uni_w = font.getlength("Uni")
    safe_w = font.getlength("Safe")
    img = Image.new("RGBA", (height + gap + int(uni_w + safe_w) + 4, height), (0, 0, 0, 0))
    img.alpha_composite(icon, (0, 0))
    d = ImageDraw.Draw(img)
    x, y = height + gap, height / 2
    d.text((x, y), "Uni", font=font, fill=GOLD, anchor="lm")
    d.text((x + uni_w, y), "Safe", font=font, fill=TEXT, anchor="lm")
    return img


def main():
    render("unisafe-icon.svg", 256).save(os.path.join(HERE, "icon.png"))
    wordmark(112).save(os.path.join(HERE, "logo.png"))
    sizes = [(16, "unisafe-icon-small.svg"), (24, "unisafe-icon-small.svg"), (32, "unisafe-icon-small.svg"),
             (48, "unisafe-icon.svg"), (64, "unisafe-icon.svg"), (128, "unisafe-icon.svg"), (256, "unisafe-icon.svg")]
    frames = [render(svg, size) for size, svg in sizes]
    frames[-1].save(os.path.join(HERE, "unisafe.ico"), format="ICO", sizes=[(s, s) for s, _ in sizes], append_images=frames[:-1])


if __name__ == "__main__":
    main()
