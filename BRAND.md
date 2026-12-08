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

## Three cuts

| cut | file | box | use |
| --- | --- | --- | --- |
| full | `assets/midad-mark.svg` | 208x128 | 96 px and up: og image, press, the 1024 icon |
| optical | `assets/midad-mark-optical.svg` | 208x128 | 16 to 64 px on screen: the site header at 24 px, docs, anything at text size |
| bare | `assets/midad-mark-small.svg` | 150x89 | inside a tile or avatar, where the tile is the frame |

The semicolon is the one part that does not survive being scaled down. In the
full cut the gap between the foot and the dot is 2 units, which is 0.4 px at
24 px and 0.25 px at 16 px: it never renders as a clear row, the dot's edge
touches the foot, and a bar with a blob over it reads as an exclamation mark.
The foot disappears into the antialiasing at the same time.

So the small cuts redraw the semicolon and leave the M and the frame exactly
as they are. The dot goes from 18 to 24 units, the gap from 2 to 12, the foot
from 20 to 26, and the stem gives up 14 units of height to pay for them. The
framed cut is a notch tighter than the bare one, because its dot also has to
clear the frame's inner edge.

Measured on the rendered pixels, in clear rows between the foot and the dot,
and the size of the dot:

| px | gap | dot | foot taper |
| --- | --- | --- | --- |
| 16 | 2 rows | 5x5 | 5-4-3-2-1 |
| 20 | 2 rows | 6x6 | 4-4-3-2-1 |
| 24 | 3 rows | 8x7 | 4-4-3-2-1 |
| 28 | 4 rows | 8x8 | 4-3-3-2-1 |
| 32 | 4 rows | 10x9 | 4-3-3-2-1 |

16 px is the smallest size where the mark reads as a semicolon. At 15 px the
gap is one clear row and the dot is 5 px, at 14 px one row and 4 px, and the
shape goes back to reading as a bar with a period under it.

## Motion

`assets/midad-mark-load.svg` is the mark building itself on page load, one
file, CSS keyframes, no script. It tells the story the mark already tells: the
frame closes, the M resolves, the stem cuts, and the dot lands last and
settles. 840 ms, and it stops on the static mark with nothing left running.
Nothing spins, nothing bounces, nothing sweeps.

`prefers-reduced-motion: reduce` removes the animation and leaves the finished
mark. The CLI spinner is the same idea in the terminal: the mark drawn once,
and only the semicolon's dot breathing while a build runs.

## Colour

- Ink `#14161a` on paper, cream `#F4F1EA` on navy `#171A1E`.
- Accent, the semicolon only: `#A05F11` on paper (4.86:1), `#F2B03C` on navy
  (9.19:1). The M and the frame never take the accent.
- Green and red are reserved for the compiler's own success and error output.
  The mark never uses them, so it never competes with a diagnostic or implies
  one. That is why the accent is amber.

## Files

- `assets/midad-mark.svg`, `assets/midad-mark-optical.svg`,
  `assets/midad-mark-small.svg` — the three cuts, one colour, `currentColor`;
  the comma and the dot carry `class="accent"`.
- `assets/favicon-16.png`, `-32.png`, `-48.png` — the bare optical cut on the
  navy tile. All three carry the dot; below 24 px it used to be dropped.
- `assets/apple-touch-icon.png` — the bare cut on the navy tile.
- `assets/midad-logo-512.png`, `-1024.png` — the navy tile; `-512-light.png`,
  `-1024-light.png` — the same on paper.
- `assets/midad-logo-wordmark-light.png`, `-dark.png`, 1200x500 — tile,
  wordmark and tagline.
- `assets/og-image.png`, 1200x630 — mark, wordmark and tagline on navy.
- the terminal is not an asset. There is no block-art mark and no generator for
  one: at seven rows of characters the stem and the dot merge and the mark reads
  as an exclamation mark. The terminal mark lives in one place, the progress
  line a build draws while it runs: `M;` in the terminal's own font, with only
  the semicolon's dot breathing. `--help` does not print it. A bare `M;` line
  above `usage:` reads as stray output to someone who has never seen the mark,
  and on a freshly downloaded binary it was the first line they saw.