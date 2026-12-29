"""Generate demo/embedded PNG + JPG assets for HPBridge (icon, demo phone screen, demo photos).

Run from the project root:  python tools/gen_demo_assets.py
Requires Pillow.
"""
from __future__ import annotations

import math
import os
import random

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets")
DEMO = os.path.join(ASSETS, "demo")
FONTS = os.path.join(ASSETS, "fonts")
os.makedirs(DEMO, exist_ok=True)


def font(weight: int, size: int) -> ImageFont.FreeTypeFont:
    family = "jetbrains" if weight >= 900 else "jakarta"
    if weight >= 900:
        weight -= 900
    path = os.path.join(FONTS, f"{family}-{weight}.ttf")
    return ImageFont.truetype(path, size)


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def vertical_gradient(size, top, bottom):
    w, h = size
    img = Image.new("RGB", size, top)
    px = img.load()
    for y in range(h):
        c = lerp(top, bottom, y / max(1, h - 1))
        for x in range(w):
            px[x, y] = c
    return img


def rounded_mask(size, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius=radius, fill=255)
    return mask


def draw_glow(img, center, radius, color, strength=120):
    """Soft radial glow blended onto an RGB image."""
    w, h = img.size
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    steps = 14
    for i in range(steps, 0, -1):
        r = radius * i / steps
        a = int(strength * (1 - i / steps) ** 1.6)
        d.ellipse([center[0] - r, center[1] - r, center[0] + r, center[1] + r], fill=color + (a,))
    layer = layer.filter(ImageFilter.GaussianBlur(radius / 14))
    img.paste(Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB"), (0, 0))


# --------------------------------------------------------------------------
# App icon
# --------------------------------------------------------------------------
def make_icon():
    s = 256
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    grad = vertical_gradient((s, s), (34, 211, 190), (14, 116, 144))
    img.paste(grad, (0, 0), rounded_mask((s, s), 56))
    d = ImageDraw.Draw(img)
    # phone body
    d.rounded_rectangle([84, 46, 172, 210], radius=22, fill=(8, 17, 30), outline=(214, 250, 246), width=7)
    d.rounded_rectangle([96, 66, 160, 174], radius=10, fill=(16, 38, 58))
    # signal bars on screen
    for i, hgt in enumerate([22, 36, 50, 40]):
        x = 104 + i * 13
        d.rounded_rectangle([x, 150 - hgt, x + 8, 150], radius=3, fill=(45, 212, 191))
    # home indicator
    d.rounded_rectangle([114, 188, 142, 194], radius=3, fill=(160, 220, 220))
    # sync arrows badge on the right
    cx, cy, r = 186, 176, 34
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 255, 255), outline=(14, 116, 144), width=4)
    d.arc([cx - 19, cy - 19, cx + 19, cy + 19], start=200, end=340, fill=(14, 116, 144), width=7)
    d.polygon([(cx + 17, cy - 16), (cx + 26, cy - 2), (cx + 9, cy - 4)], fill=(14, 116, 144))
    d.arc([cx - 19, cy - 19, cx + 19, cy + 19], start=20, end=160, fill=(236, 72, 153), width=7)
    d.polygon([(cx - 17, cy + 16), (cx - 26, cy + 2), (cx - 9, cy + 4)], fill=(236, 72, 153))
    img.save(os.path.join(ASSETS, "icon.png"))


# --------------------------------------------------------------------------
# Demo phone screen (720 x 1600 lock screen with notifications)
# --------------------------------------------------------------------------
APPS = [
    ("SP", "Spotify", "Lagu Malam", "Sedang diputar · Midnight City — M83", (30, 185, 84), True),
    ("IG", "Instagram", "rendi.pratama", "mulai mengikuti kamu", (219, 39, 119), False),
    ("GM", "Gmail", "Tokopedia", "Pesanan kamu sedang dikirim", (234, 67, 53), False),
    ("GO", "Gojek", "Driver sedang menuju lokasi", "3 menit lagi sampai · B 4821 KJT", (16, 170, 60), False),
    ("TG", "Telegram", "DevOps Bot", "Deploy #482 selesai — semua service sehat", (37, 150, 190), False),
    ("WA", "WhatsApp", "Dina", "Nanti malam jadi main? Aku di kafe depan stasiun", (37, 211, 102), False),
]


def make_screen():
    W, H = 720, 1600
    rnd = random.Random(7)
    img = vertical_gradient((W, H), (10, 22, 44), (5, 10, 24))
    # aurora blobs
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for cx, cy, r, col in [(120, 260, 420, (32, 160, 190, 110)), (640, 520, 380, (99, 102, 241, 85)),
                           (300, 1250, 460, (16, 185, 129, 70)), (620, 1000, 300, (236, 72, 153, 45))]:
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=col)
    layer = layer.filter(ImageFilter.GaussianBlur(110))
    img = Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB")

    d = ImageDraw.Draw(img)
    # status bar
    d.text((40, 30), "09.41", font=font(700, 30), fill=(230, 240, 255))
    for i in range(4):
        d.rounded_rectangle([W - 190 + i * 12, 52 - (i + 1) * 5, W - 182 + i * 12, 54], radius=2, fill=(220, 232, 250))
    d.rounded_rectangle([W - 118, 36, W - 44, 62], radius=8, outline=(220, 232, 250), width=3)
    d.rounded_rectangle([W - 114, 40, W - 70, 58], radius=4, fill=(220, 232, 250))

    # clock + date
    d.text((W // 2, 168), "09.41", font=font(700, 150), fill=(244, 248, 255), anchor="mm")
    d.text((W // 2, 268), "Minggu, 28 Desember", font=font(500, 30), fill=(186, 204, 230), anchor="mm")
    d.text((W // 2, 310), "☀ 29° · Cerah berawan", font=font(500, 24), fill=(150, 172, 204), anchor="mm")

    # notification cards
    y = 380
    for short, app, title, body, color, ongoing in APPS:
        ch = 132
        card = Image.new("RGBA", (W - 56, ch), (0, 0, 0, 0))
        cd = ImageDraw.Draw(card)
        cd.rounded_rectangle([0, 0, W - 57, ch - 1], radius=34, fill=(18, 30, 52, 228), outline=(52, 74, 108, 200), width=2)
        # app icon
        cd.rounded_rectangle([26, 26, 26 + 64, 26 + 64], radius=18, fill=color)
        cd.text((26 + 32, 26 + 32), short, font=font(800, 24), fill=(255, 255, 255), anchor="mm")
        cd.text((112, 28), app.upper(), font=font(700, 19), fill=(140, 164, 198))
        cd.text((112, 48), title, font=font(700, 30), fill=(240, 247, 255))
        cd.text((112, 86), body, font=font(500, 23), fill=(168, 188, 214))
        if ongoing:
            tw = cd.textlength("BERJALAN", font=font(700, 15))
            bx = 112 + cd.textlength(app.upper() + "  ", font=font(700, 19)) + 8
            cd.rounded_rectangle([bx, 26, bx + tw + 22, 52], radius=13, fill=(20, 90, 74))
            cd.text((bx + 11, 30), "BERJALAN", font=font(700, 15), fill=(110, 231, 183))
        img.paste(card, (28, y), card)
        y += ch + 18

    # fingerprint + home bar
    d.rounded_rectangle([W // 2 - 46, H - 52, W // 2 + 46, H - 42], radius=5, fill=(210, 224, 244))
    img.save(os.path.join(DEMO, "screen.png"), optimize=True)


# --------------------------------------------------------------------------
# Demo photos (gallery)
# --------------------------------------------------------------------------
def photo_sunset(path, seed):
    rnd = random.Random(seed)
    W, H = 900, 675
    img = Image.new("RGB", (W, H), (10, 10, 30))
    d = ImageDraw.Draw(img)
    for y in range(H):
        t = y / H
        if t < 0.62:
            c = lerp((24, 20, 66), (232, 112, 74), (t / 0.62) ** 1.3)
        else:
            c = lerp((232, 112, 74), (36, 24, 52), (t - 0.62) / 0.38)
        d.line([(0, y), (W, y)], fill=c)
    d.ellipse([W * 0.58, H * 0.42, W * 0.58 + 120, H * 0.42 + 120], fill=(255, 214, 140))
    img = img.filter(ImageFilter.GaussianBlur(0.4))
    d = ImageDraw.Draw(img)
    # mountains
    for layer_i, (base, col) in enumerate([(0.66, (58, 40, 82)), (0.74, (34, 24, 56)), (0.83, (18, 14, 36))]):
        pts = [(0, H)]
        x = 0
        yb = H * base
        while x <= W:
            yb2 = H * base - rnd.randint(20, 90) * (1 - layer_i * 0.25)
            pts.append((x, yb2))
            x += rnd.randint(60, 150)
        pts += [(W, H)]
        d.polygon(pts, fill=col)
    d.text((36, 30), "Senja di perbukitan", font=font(700, 34), fill=(255, 236, 214))
    img.save(path, quality=88)


def photo_beach(path, seed):
    rnd = random.Random(seed)
    W, H = 900, 675
    img = vertical_gradient((W, H), (90, 180, 230), (210, 240, 250))
    d = ImageDraw.Draw(img)
    d.ellipse([80, 60, 200, 180], fill=(255, 244, 190))
    for i in range(4):
        d.rounded_rectangle([rnd.randint(200, 720), rnd.randint(60, 200), rnd.randint(260, 780), rnd.randint(90, 220)], radius=40, fill=(255, 255, 255))
    # sea
    for y in range(320, 470):
        c = lerp((28, 140, 190), (64, 196, 214), (y - 320) / 150)
        d.line([(0, y), (W, y)], fill=c)
    for i in range(60):
        x = rnd.randint(0, W)
        y = rnd.randint(330, 460)
        d.line([(x, y), (x + rnd.randint(12, 50), y)], fill=(220, 246, 252), width=2)
    # sand
    for y in range(470, H):
        c = lerp((236, 214, 160), (206, 176, 122), (y - 470) / (H - 470))
        d.line([(0, y), (W, y)], fill=c)
    # palm
    d.line([(760, 560), (735, 360)], fill=(96, 64, 40), width=18)
    for ang in (-150, -120, -90, -60, -30, 10):
        a = math.radians(ang)
        x2 = 735 + math.cos(a) * 150
        y2 = 360 + math.sin(a) * 90
        d.line([(735, 360), (x2, y2)], fill=(34, 120, 74), width=14)
    d.text((36, 600), "Pantai pagi", font=font(700, 34), fill=(70, 50, 30))
    img.save(path, quality=88)


def photo_city(path, seed):
    rnd = random.Random(seed)
    W, H = 900, 675
    img = vertical_gradient((W, H), (8, 12, 34), (40, 26, 72))
    d = ImageDraw.Draw(img)
    for i in range(80):
        x, y = rnd.randint(0, W), rnd.randint(0, 360)
        d.point((x, y), fill=(230, 236, 255))
    x = 10
    while x < W:
        w = rnd.randint(48, 110)
        h = rnd.randint(160, 380)
        col = rnd.choice([(16, 22, 50), (22, 28, 62), (12, 16, 38)])
        d.rectangle([x, H - 40 - h, x + w, H - 40], fill=col)
        for wy in range(int(H - 40 - h + 14), H - 60, 22):
            for wx in range(x + 10, x + w - 10, 18):
                if rnd.random() < 0.55:
                    d.rectangle([wx, wy, wx + 8, wy + 12], fill=rnd.choice([(255, 214, 130), (140, 220, 255), (255, 160, 120)]))
        x += w + rnd.randint(4, 14)
    d.rectangle([0, H - 40, W, H], fill=(8, 10, 24))
    d.text((36, 28), "Kota tengah malam", font=font(700, 34), fill=(226, 232, 255))
    img.save(path, quality=88)


def photo_coffee(path, seed):
    W, H = 900, 675
    img = vertical_gradient((W, H), (238, 224, 204), (206, 180, 148))
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # table shadow + saucer
    d.ellipse([170, 380, 730, 610], fill=(120, 86, 56, 90))
    d.ellipse([210, 300, 700, 560], fill=(250, 246, 238, 255))
    d.ellipse([240, 320, 670, 540], fill=(226, 216, 200, 255))
    # cup
    d.ellipse([300, 320, 620, 545], fill=(255, 255, 255, 255))
    d.ellipse([322, 340, 598, 525], fill=(94, 56, 32, 255))
    d.ellipse([346, 356, 574, 505], fill=(140, 88, 50, 255))
    # latte art heart
    d.ellipse([410, 392, 478, 452], fill=(236, 214, 186, 255))
    d.ellipse([452, 392, 520, 452], fill=(236, 214, 186, 255))
    d.polygon([(412, 436), (518, 436), (465, 492)], fill=(236, 214, 186, 255))
    # steam
    for i, sx in enumerate([420, 470, 520]):
        for k in range(8):
            d.ellipse([sx - 12 + int(math.sin(k * 0.9 + i) * 10), 250 - k * 20, sx + 12 + int(math.sin(k * 0.9 + i) * 10), 270 - k * 20], fill=(255, 250, 240, 90))
    layer = layer.filter(ImageFilter.GaussianBlur(3))
    img = Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB")
    ImageDraw.Draw(img).text((36, 28), "Kopi pagi", font=font(700, 34), fill=(84, 54, 30))
    img.save(path, quality=88)


def photo_flowers(path, seed):
    rnd = random.Random(seed)
    W, H = 900, 675
    img = vertical_gradient((W, H), (22, 66, 58), (10, 36, 40))
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for i in range(46):
        cx, cy = rnd.randint(40, W - 40), rnd.randint(70, H - 50)
        r = rnd.randint(18, 46)
        col = rnd.choice([(244, 114, 182), (251, 191, 36), (252, 165, 165), (196, 181, 253), (255, 255, 255)])
        for k in range(5):
            a = k * math.tau / 5
            px, py = cx + math.cos(a) * r, cy + math.sin(a) * r
            d.ellipse([px - r * 0.7, py - r * 0.7, px + r * 0.7, py + r * 0.7], fill=col + (220,))
        d.ellipse([cx - r * 0.35, cy - r * 0.35, cx + r * 0.35, cy + r * 0.35], fill=(255, 236, 160, 255))
    layer = layer.filter(ImageFilter.GaussianBlur(1.2))
    img = Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB")
    ImageDraw.Draw(img).text((36, 30), "Bunga taman", font=font(700, 34), fill=(255, 246, 250))
    img.save(path, quality=88)


def make_photos():
    photo_sunset(os.path.join(DEMO, "photo-1.jpg"), 1)
    photo_beach(os.path.join(DEMO, "photo-2.jpg"), 2)
    photo_city(os.path.join(DEMO, "photo-3.jpg"), 3)
    photo_coffee(os.path.join(DEMO, "photo-4.jpg"), 4)
    photo_flowers(os.path.join(DEMO, "photo-5.jpg"), 5)


if __name__ == "__main__":
    make_icon()
    make_screen()
    make_photos()
    for f in sorted(os.listdir(DEMO)):
        print(f, os.path.getsize(os.path.join(DEMO, f)))
    print("icon.png", os.path.getsize(os.path.join(ASSETS, "icon.png")))
