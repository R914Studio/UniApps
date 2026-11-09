"""Draws the UNITV wordmark, the app mark and the .ico into assets/."""
import sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops

OUT = sys.argv[1]
PREVIEW = sys.argv[2]
SS = 4  # supersampling
PURPLE, PINK, ORANGE = (0xA8, 0x55, 0xF7), (0xFF, 0x4F, 0xD8), (0xFF, 0x9A, 0x62)
BG = (0x0B, 0x0B, 0x14)


def gradient(w, h):
    """Diagonal purple -> pink -> orange, top-left to bottom-right."""
    sw, sh = max(2, w // 8), max(2, h // 8)
    g = Image.new("RGB", (sw, sh))
    for y in range(sh):
        for x in range(sw):
            t = min(1.0, max(0.0, (x / sw) * 0.85 + (y / sh) * 0.15 * (sh / sw + 0.5)))
            a, c, u = (PURPLE, PINK, t * 2) if t < 0.5 else (PINK, ORANGE, t * 2 - 1)
            g.putpixel((x, y), tuple(round(a[i] + (c[i] - a[i]) * u) for i in range(3)))
    return g.resize((w, h), Image.BILINEAR)


def screen_mark(d, x, y, size, stroke):
    """TV screen outline with antennas and a V inside, drawn into mask `d`."""
    top = y + size * 0.3
    r = size * 0.2
    d.rounded_rectangle((x + stroke / 2, top, x + size - stroke / 2, y + size - stroke / 2), radius=r, outline=255, width=round(stroke))
    cx = x + size / 2
    w = stroke * 0.7
    d.line((cx - size * 0.2, y + stroke * 0.3, cx, top + stroke * 0.2), fill=255, width=round(w))
    d.line((cx + size * 0.2, y + stroke * 0.3, cx, top + stroke * 0.2), fill=255, width=round(w))
    for ax in (cx - size * 0.2, cx + size * 0.2):
        d.ellipse((ax - w * 0.6, y + stroke * 0.3 - w * 0.6, ax + w * 0.6, y + stroke * 0.3 + w * 0.6), fill=255)
    # the V: a thick chevron, centered in the screen
    sh = (y + size - stroke) - (top + stroke)
    vx, vy, vw, vh = cx, top + stroke + sh * 0.2, size * 0.42, sh * 0.6
    d.polygon([(vx - vw / 2, vy), (vx - vw / 2 + vw * 0.27, vy), (vx, vy + vh * 0.62),
               (vx + vw / 2 - vw * 0.27, vy), (vx + vw / 2, vy), (vx + vw * 0.11, vy + vh), (vx - vw * 0.11, vy + vh)], fill=255)


def glow(mask, color_img, radius, strength):
    """Gradient-colored shape on transparency with a soft glow under it."""
    w, h = mask.size
    halo = mask.filter(ImageFilter.GaussianBlur(radius)).point(lambda v: min(255, int(v * strength)))
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.paste(color_img, (0, 0), halo)
    shape = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    shape.paste(color_img, (0, 0), mask)
    return Image.alpha_composite(out, shape)


def font(px):
    f = ImageFont.truetype("C:/Windows/Fonts/bahnschrift.ttf", px)
    f.set_variation_by_name("Bold")
    return f


def wordmark(height):
    """'UNIT' in letters, then the screen mark standing in for the V."""
    H = height * SS
    pad = H // 4
    f = font(H)
    l, t, r, b = f.getbbox("UNIT")
    cap = b - t
    mark = cap / 0.7
    gap = cap * 0.12
    W = pad * 2 + (r - l) + int(gap + mark)
    Hh = pad * 2 + int(mark)
    mask = Image.new("L", (W, Hh), 0)
    d = ImageDraw.Draw(mask)
    base = pad + (mark - cap)
    d.text((pad - l, base - t), "UNIT", font=f, fill=255)
    screen_mark(d, pad + (r - l) + gap, pad, mark, cap * 0.15)
    img = glow(mask, gradient(W, Hh), H * 0.09, 1.6)
    return img.resize((W // SS, Hh // SS), Image.LANCZOS)


def app_icon(size, bg=True):
    S = size * SS
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    if bg:
        ImageDraw.Draw(img).rounded_rectangle((0, 0, S - 1, S - 1), radius=S * 0.22, fill=BG + (255,))
    mask = Image.new("L", (S, S), 0)
    m = S * 0.68 if bg else S * 0.9
    x0, y0 = (S - m) / 2, (S - m) / 2 - S * 0.02
    screen_mark(ImageDraw.Draw(mask), x0, y0, m, m * 0.1)
    color = Image.new("RGB", (S, S), PINK)
    color.paste(gradient(int(m), int(m)), (int(x0), int(y0)))
    img = Image.alpha_composite(img, glow(mask, color, S * 0.03, 1.4))
    return img.resize((size, size), Image.LANCZOS)


logo = wordmark(128)
logo.save(f"{OUT}/logo.png")
icon = app_icon(256)
icon.save(f"{OUT}/icon.png")
icon.save(f"{OUT}/unitv.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

prev = Image.new("RGBA", (logo.width + 300, max(logo.height, 256) + 40), BG + (255,))
prev.alpha_composite(logo, (20, 20))
prev.alpha_composite(icon, (logo.width + 30, 20))
prev.save(PREVIEW)
print(logo.size)
