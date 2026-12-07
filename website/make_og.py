"""Draw the Open Graph card. Run once; the PNG is committed, the build does not need PIL."""
import pathlib, re, urllib.request
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
UA = {"User-Agent": "Mozilla/5.0"}
# The version on the card is read from the workspace manifest, so a regenerated
# card cannot state a version the tree no longer has.
VERSION = re.search(r'^version\s*=\s*"([^"]+)"',
                    (ROOT / "Cargo.toml").read_text(), re.M).group(1)


def ttf(spec, slug):
    css = urllib.request.urlopen(urllib.request.Request(
        f"https://fonts.googleapis.com/css2?family={spec}", headers=UA)).read().decode()
    block = re.split(r"@font-face\s*\{", css)[1]
    url = re.search(r"url\((https://[^)]+\.ttf)\)", block).group(1)
    path = pathlib.Path("/tmp/ttfs") / f"{slug}.ttf"
    path.parent.mkdir(exist_ok=True)
    if not path.exists():
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers=UA)).read())
    return path


def main():
    paper, ink, muted, rule, accent = "#FBFAF6", "#16181B", "#6B6F77", "#E0DCD1", "#A8571B"
    W, H = 1200, 630
    img = Image.new("RGB", (W, H), paper)
    d = ImageDraw.Draw(img)
    display = ImageFont.truetype(str(ttf("Instrument+Serif", "instrument-serif-400")), 168)
    text = ImageFont.truetype(str(ttf("IBM+Plex+Sans:wght@400", "plex-sans-400")), 40)
    mono = ImageFont.truetype(str(ttf("IBM+Plex+Mono:wght@400", "plex-mono-400")), 26)

    d.text((72, 176), "midad", font=display, fill=ink)
    d.line([(76, 392), (1124, 392)], fill=rule, width=2)
    d.text((76, 424), "The AI-native language.", font=text, fill=ink)
    d.text((76, 496), "$ midad run report.md", font=mono, fill=muted)
    d.rectangle([76, 556, 116, 560], fill=accent)
    d.text((132, 546), f"midad {VERSION}  ·  MIT  ·  github.com/midadlang/midad", font=mono, fill=muted)
    out = ROOT / "website" / "assets" / "og-image.png"
    img.save(out, optimize=True)
    print(out, out.stat().st_size)


if __name__ == "__main__":
    main()
