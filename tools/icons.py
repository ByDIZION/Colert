"""Рисует значки проекта: python tools/icons.py"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 1024


def tile(color):
    im = Image.new("RGBA", (S, S))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((32, 32, S - 32, S - 32), 220, fill=color)
    return im, d


# Colert: буква C, а в её просвете точка-сигнал.
im, d = tile("#1D2126")
d.arc((232, 232, 792, 792), 48, 312, fill="#EDEEEA", width=130)
d.ellipse((672, 432, 832, 592), fill="#F4A63C")
im = im.resize((256, 256), Image.LANCZOS)
im.save(ROOT / "assets/colert.png")
im.save(ROOT / "assets/colert.ico", sizes=[(n, n) for n in (16, 20, 24, 32, 48, 64, 256)])

# Battery Live: батарея с зарядом.
im, d = tile("#1F6F52")
d.rounded_rectangle((212, 352, 752, 672), 76, outline="#F2F6F3", width=52)
d.rounded_rectangle((782, 442, 836, 582), 26, fill="#F2F6F3")
d.rounded_rectangle((292, 432, 562, 592), 26, fill="#9BE8BE")
im.resize((256, 256), Image.LANCZOS).save(ROOT / "battery-live.png")
