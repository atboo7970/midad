# The mark

midad's mark is the Markdown mark's frame and letterform, cut. The rounded
corners are mitred at 45 degrees, the M's inner vertex is cut flat, and the
down arrow is a semicolon: a stem with a 45 degree comma foot and a round dot
under it. It reads two ways at once, as the Markdown mark and as a statement
that ends, which is what the language does.

The Markdown Mark is CC0, so modification is unrestricted. Its author's
guidelines ask for the enclosure's corner radius to be kept; the mitre breaks
that on purpose, and it is the only guideline broken. Aspect ratio, the
relative sizes of the three elements and one colour across them are all kept.

## Two cuts

| cut | file | size | use |
| --- | --- | --- | --- |
| full | `assets/midad-mark.svg` | 208x128 | 24 px and above: site header, docs brand, og image, press |
| bare | `assets/midad-mark-small.svg` | tight, 147x82 | below 24 px, and inside any tile or avatar, where the tile is the frame |

The bare cut is the M and the comma stem only: no frame and no dot. Below
24 px the dot merges into the stem, so it is dropped rather than faked. The
comma foot is present at every size, but it only reads as a comma from 24 px
up; the site header sits at 24 px, exactly at that edge.

## Colour

- Ink `#14161a` on paper, cream `#F4F1EA` on navy `#171A1E`.
- Accent, the semicolon only: `#A05F11` on paper (4.86:1), `#F2B03C` on navy
  (9.19:1). The M and the frame never take the accent.
- Green and red are reserved for the compiler's own success and error output.
  The mark never uses them, so it never competes with a diagnostic or implies
  one. That is why the accent is amber.

## Files

- `assets/midad-mark.svg`, `assets/midad-mark-small.svg` — the two cuts, one
  colour, `currentColor`; the comma and the dot carry `class="accent"`.
- `assets/favicon-16.png`, `-32.png`, `-48.png`, `assets/apple-touch-icon.png`
  — the bare cut on the navy tile.
- `assets/midad-logo-512.png`, `-1024.png` — the navy tile; `-512-light.png`,
  `-1024-light.png` — the same on paper.
- `assets/midad-logo-wordmark-light.png`, `-dark.png`, 1200x500 — tile,
  wordmark and tagline.
- `assets/og-image.png`, 1200x630 — mark, wordmark and tagline on navy.
- `assets/mark-ascii.txt` and `assets/make-mark-ascii.py` — the six-line
  terminal mark in `midad --help`, generated from the bare cut.
