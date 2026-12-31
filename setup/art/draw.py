"""Рисует картинки установщика: python setup/art/draw.py"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
GROUND, RAISED, LINE, MUTED = (21, 24, 28), (42, 48, 55), (58, 66, 74), (157, 165, 172)
AMBER, INK = (244, 166, 60), (29, 20, 5)
K = 4


def back():
    """Фон окна: тёмный, с тёплым светом и большой буквой C из значка."""
    w, h = 1160, 800
    im = Image.new("RGB", (w, h), GROUND)
    glow = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(glow)
    d.ellipse((760, -260, 1360, 340), fill=(92, 58, 14))
    d.ellipse((-320, 560, 260, 1140), fill=(14, 34, 48))
    im = ImageChops.add(im, glow.filter(ImageFilter.GaussianBlur(150)))
    big = Image.new("L", (w * 2, h * 2))
    d = ImageDraw.Draw(big)
    d.arc((1330, 300, 2370, 1340), 48, 312, fill=255, width=230)
    ring = big.resize((w, h), Image.LANCZOS)
    im.paste(Image.new("RGB", (w, h), (255, 255, 255)), mask=ring.point(lambda v: v * 9 // 255))
    dot = Image.new("L", (w * 2, h * 2))
    ImageDraw.Draw(dot).ellipse((2010, 680, 2290, 960), fill=255)
    im.paste(Image.new("RGB", (w, h), AMBER), mask=dot.resize((w, h), Image.LANCZOS).point(lambda v: v * 46 // 255))
    im.save(HERE / "back.png", optimize=True)


def rounded(name, w, h, r, fill, line=None):
    im = Image.new("RGBA", (w * K, h * K))
    ImageDraw.Draw(im).rounded_rectangle((0, 0, w * K - 1, h * K - 1), r * K, fill=fill, outline=line, width=3 * K)
    im.resize((w, h), Image.LANCZOS).save(HERE / name, optimize=True)


def check(name, on):
    im = Image.new("RGBA", (60 * K, 60 * K))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, 60 * K - 1, 60 * K - 1), 15 * K, fill=AMBER if on else RAISED, outline=AMBER if on else MUTED, width=3 * K)
    if on:
        d.line([(15 * K, 31 * K), (26 * K, 42 * K), (45 * K, 19 * K)], fill=INK, width=6 * K, joint="curve")
    im.resize((60, 60), Image.LANCZOS).save(HERE / name, optimize=True)


back()
rounded("button.png", 600, 132, 24, AMBER)
rounded("plain.png", 600, 132, 24, RAISED, LINE)
check("on.png", True)
check("off.png", False)
Image.new("RGB", (8, 8), RAISED).save(HERE / "track.png")
Image.new("RGB", (8, 8), AMBER).save(HERE / "fill.png")
