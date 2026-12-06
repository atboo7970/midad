"""Draw the midad wordmark from the display face's own outlines.

The wordmark is not text set in a font at runtime: the glyph outlines are pulled
out of Instrument Serif once, here, and written as SVG paths. That is what makes
it a drawing rather than a letter in a box, and it means the nav, the favicon and
the og:image all show the same shape without loading a font for them.
"""
import json
import pathlib
import re
import urllib.request

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "website" / "assets"
TTF_DIR = pathlib.Path("/tmp/ttfs")
TTF_DIR.mkdir(exist_ok=True)

UA = {"User-Agent": "Mozilla/5.0"}


def fetch_ttf(spec, slug):
    css = urllib.request.urlopen(urllib.request.Request(
        f"https://fonts.googleapis.com/css2?family={spec}", headers=UA)).read().decode()
    out = {}
    for block in re.split(r"@font-face\s*\{", css)[1:]:
        weight = re.search(r"font-weight:\s*(\d+)", block).group(1)
        url = re.search(r"url\((https://[^)]+\.ttf)\)", block).group(1)
        path = TTF_DIR / f"{slug}-{weight}.ttf"
        if not path.exists():
            path.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers=UA)).read())
        out[weight] = path
    return out


def wordmark(font_path, text, tracking=0.0, size=1000):
    """The text as one SVG path, y flipped into SVG space, tight to its ink."""
    font = TTFont(font_path)
    upem = font["head"].unitsPerEm
    cmap = font.getBestCmap()
    glyphs = font.getGlyphSet()
    hmtx = font["hmtx"]
    scale = size / upem
    pen_out = []
    x = 0.0
    bounds = None
    for ch in text:
        name = cmap[ord(ch)]
        glyph = glyphs[name]
        spen = SVGPathPen(glyphs)
        pen = TransformPen(spen, (scale, 0, 0, -scale, x, size * 0.72))
        glyph.draw(pen)
        d = spen.getCommands()
        if d:
            pen_out.append(d)
        x += hmtx[name][0] * scale + tracking * scale
        gb = glyph.boundingBox() if hasattr(glyph, "boundingBox") else None
        if gb:
            b = (gb[0] * scale + x - hmtx[name][0] * scale, gb[1], gb[2], gb[3])
            bounds = b if bounds is None else bounds
    return " ".join(pen_out), x


def tight(word_path, font_path, text, tracking, size):
    """Recompute the ink box so the SVG viewBox hugs the drawing."""
    from fontTools.pens.boundsPen import BoundsPen
    font = TTFont(font_path)
    upem = font["head"].unitsPerEm
    cmap = font.getBestCmap()
    glyphs = font.getGlyphSet()
    hmtx = font["hmtx"]
    scale = size / upem
    x = 0.0
    xs, ys = [], []
    for ch in text:
        name = cmap[ord(ch)]
        glyph = glyphs[name]
        bp = BoundsPen(glyphs)
        glyph.draw(bp)
        if bp.bounds:
            x0, y0, x1, y1 = bp.bounds
            xs += [x0 * scale + x, x1 * scale + x]
            ys += [y0 * scale, y1 * scale]
        x += hmtx[name][0] * scale + tracking * scale
    return min(xs), min(ys), max(xs), max(ys)


def main():
    serif = fetch_ttf("Instrument+Serif", "instrument-serif")["400"]

    # The wordmark: "midad" set slightly tight, as drawn outlines.
    text = "midad"
    size = 1000
    tracking = -0.012
    d, advance = wordmark(serif, text, tracking=tracking, size=size)
    x0, y0, x1, y1 = tight(d, serif, text, tracking, size)
    # ink box, padded a little, y flipped (font y is up, SVG y is down)
    pad = 12
    w = (x1 - x0) + pad * 2
    h = (y1 - y0) + pad * 2
    # every glyph was drawn with baseline at size*0.72; shift so ink sits at pad
    shift_x = -x0 + pad
    shift_y = size * 0.72 - y1 + pad
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" '
        f'role="img" aria-label="midad">'
        f'<g transform="translate({shift_x:.1f} {shift_y:.1f})" fill="currentColor">'
        f'<path d="{d}"/></g></svg>'
    )
    (ASSETS / "wordmark.svg").write_text(svg + "\n")
    print("wordmark.svg", len(svg), f"viewBox 0 0 {w:.0f} {h:.0f}")

    # The mark: the approved M with a semicolon, two cuts, written rather than
    # drawn. The outlines come from the brand asset set at assets/, one file
    # each, so the site and the README ship the same mark. The serif wordmark
    # above is untouched: the pairing is the lockup.
    full = (ROOT / "assets" / "midad-mark.svg").read_text().strip()
    small = (ROOT / "assets" / "midad-mark-small.svg").read_text().strip()
    (ASSETS / "midad-mark.svg").write_text(full + "\n")
    (ASSETS / "midad-mark-small.svg").write_text(small + "\n")
    print("midad-mark.svg", len(full), "midad-mark-small.svg", len(small))

    # The favicon: the bare cut on the navy tile, because inside a tile the
    # tile is the frame, and the dot is dropped below 24px. One file, literal
    # colours, since a favicon has no stylesheet to read a class from.
    side, ink, cream, amber = 758, "#171A1E", "#F4F1EA", "#F2B03C"
    mw, mh = 147.0, 82.0
    scale = (side * 0.70) / mw
    tx = (side - mw * scale) / 2 - 24 * scale
    ty = (side - mh * scale) / 2 - 22 * scale
    body = small[small.index(">") + 1 : small.rindex("</svg>")]
    body = body.replace('class="accent"', 'fill="%s"' % amber)
    mark = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" '
        f'role="img" aria-label="midad">'
        f'<rect width="{side}" height="{side}" rx="{side*0.16:.0f}" fill="{ink}"/>'
        f'<g transform="translate({tx:.1f} {ty:.1f}) scale({scale:.4f})" fill="{cream}">'
        f'{body}</g></svg>'
    )
    (ASSETS / "favicon.svg").write_text(mark + "\n")
    print("favicon.svg", len(mark))

    # a transparent-ink variant for the og:image and the readme
    ink = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" role="img" aria-label="midad">'
        f'<g transform="translate({shift_x:.1f} {shift_y:.1f})" fill="#171A1E"><path d="{d}"/></g></svg>'
    )
    (ASSETS / "wordmark-ink.svg").write_text(ink + "\n")
    print("wordmark-ink.svg", len(ink))


if __name__ == "__main__":
    main()
