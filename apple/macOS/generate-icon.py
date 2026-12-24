#!/usr/bin/env python3
"""FutureAdd.icns: the mark from the editor's corner, on paper. Needs Pillow."""
from pathlib import Path

from PIL import Image, ImageDraw

S = 4096
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
k = S / 1024


def box(x0, y0, x1, y1):
    return [x0 * k, y0 * k, x1 * k, y1 * k]


plate = Image.new("L", (S, S), 0)
ImageDraw.Draw(plate).rounded_rectangle(box(100, 100, 924, 924), 186 * k, fill=255)
art = Image.new("RGBA", (S, S), "#EFE9DB")
a = ImageDraw.Draw(art)
a.ellipse(box(-120, 560, 520, 1200), fill="#D9DEDD")
a.polygon([(620 * k, 60 * k), (980 * k, 330 * k), (700 * k, 980 * k)], fill="#E9DCC0")
a.rectangle(box(236, 440, 590, 794), fill="#F2B21D")
a.ellipse(box(424, 214, 804, 594), fill="#D93A2B")
a.rectangle(box(160, 478, 872, 546), fill="#1C1B20")
a.rectangle(box(478, 172, 546, 860), fill="#1C1B20")
a.ellipse(box(672, 668, 776, 772), fill="#1F55A8")
im.paste(art, (0, 0), plate)
out = Path(__file__).parent / "FutureAdd.icns"
im.resize((1024, 1024), Image.LANCZOS).save(out)
print(out)
