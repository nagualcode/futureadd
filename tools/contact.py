#!/usr/bin/env python3
"""The ten pictures on one sheet: docs/ten.png, from what the test `pictures` leaves in target/sizes."""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).parent.parent
# The picture alone, without the signs beside it and the controls below.
STAGE = (146, 50, 1080, 482)


def main():
    files = sorted((ROOT / "target/sizes").glob("[01][0-9]-*-paper.png"))
    w, h, gap = 467, 216, 6
    sheet = Image.new("RGB", (2 * w + gap, 5 * h + 4 * gap), "#F2EDE1")
    for i, f in enumerate(files):
        picture = Image.open(f).convert("RGB").crop(STAGE).resize((w, h), Image.LANCZOS)
        sheet.paste(picture, ((i % 2) * (w + gap), (i // 2) * (h + gap)))
    sheet.save(ROOT / "docs/ten.png")
    print(len(files), "pictures")


if __name__ == "__main__":
    main()
