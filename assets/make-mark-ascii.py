"""The mark as seven lines of ASCII, from the same geometry as the SVG.

The CLI prints this above `usage:` in `midad --help`. It is generated rather
than typed, so the terminal mark and the site mark cannot drift apart: edit
assets/midad-mark-small.svg, run this, paste the result into MARK in
crates/midad-cli/src/main.rs.

Seven rows, not six: at six the semicolon's gap and its dot fall inside the
same row and the mark reads as an exclamation mark. Seven is the smallest
height where the gap gets a clear row of its own.

Needs cairosvg and Pillow (a design-time script, not part of the build):
    pip install cairosvg pillow
"""
import io
import pathlib

import cairosvg
from PIL import Image

ROWS = 7
PER = 2
THRESHOLD = 140
SVG = pathlib.Path(__file__).with_name("midad-mark-small.svg")
ASPECT = 150 / 89


def art(path=SVG, rows=ROWS, per=PER, threshold=THRESHOLD):
    width = 500
    data = cairosvg.svg2png(url=str(path), output_width=width, output_height=int(width / ASPECT))
    alpha = Image.open(io.BytesIO(data)).convert("RGBA").split()[-1]
    ink = alpha.crop(alpha.getbbox())
    cols = max(1, round(rows * ink.width / ink.height / per))
    small = ink.resize((cols * per, rows), Image.BOX)
    out = []
    for y in range(rows):
        row = "".join("#" * per if small.getpixel((x, y)) > threshold else " " * per
                      for x in range(cols * per))
        out.append(row.rstrip())
    return out


if __name__ == "__main__":
    print("\n".join(art()))
