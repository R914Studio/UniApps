"""Renders the UniTV logo files in assets/ from the SVGs in assets/logo/.

The design follows the UniApps design language (UniView is the reference):
dark-green tile, golden U, "Uni" in gold and the rest in warm ivory.

Usage: python assets/make_logo.py <svgrender.exe>
`svgrender` renders an SVG to raw RGBA with resvg (the library UniView's
build script uses): svgrender <in.svg> <size> <out.rgba>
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


def header_logo(height):
    """Icon plus "UniTV" on a transparent background, for the app header."""
    icon = render("unitv-icon.svg", height)
    font = ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", int(height * 0.62))
    gap = int(height * 0.22)
    uni_w = font.getlength("Uni")
    tv_w = font.getlength("TV")
    width = height + gap + int(uni_w + tv_w) + 4
    img = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    img.alpha_composite(icon, (0, 0))
    d = ImageDraw.Draw(img)
    x = height + gap
    y = height / 2
    d.text((x, y), "Uni", font=font, fill=GOLD, anchor="lm")
    d.text((x + uni_w, y), "TV", font=font, fill=TEXT, anchor="lm")
    return img


def main():
    render("unitv-icon.svg", 256).save(os.path.join(HERE, "icon.png"))
    header_logo(104).save(os.path.join(HERE, "logo.png"))

    sizes = [(16, "unitv-icon-small.svg"), (24, "unitv-icon-small.svg"), (32, "unitv-icon-small.svg"),
             (48, "unitv-icon.svg"), (64, "unitv-icon.svg"), (128, "unitv-icon.svg"), (256, "unitv-icon.svg")]
    frames = [render(svg, size) for size, svg in sizes]
    frames[-1].save(os.path.join(HERE, "unitv.ico"), format="ICO",
                    sizes=[(s, s) for s, _ in sizes], append_images=frames[:-1])

    # iPad app (../../iPad-App): full-bleed icon without transparency, and a sharper header logo.
    xc = os.path.join(HERE, "..", "..", "iPad-App", "UNITV", "Assets.xcassets")
    render("unitv-icon-ios.svg", 1024).convert("RGB").save(os.path.join(xc, "AppIcon.appiconset", "icon-1024.png"))
    header_logo(208).save(os.path.join(xc, "Logo.imageset", "logo.png"))


if __name__ == "__main__":
    main()
