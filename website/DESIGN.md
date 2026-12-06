# The design system

The site is a reference document that happens to have a front page. It is read
by people deciding whether to install a language, and by people looking up one
builtin at a time. Both of them want the same thing: the fact, in the smallest
space that holds it, with the evidence next to it.

Direction C. Dense, technical, monospace detail, real numbers above the fold.
Nothing on the page is there to look like a product.

## What it is built from

Two faces, both self-hosted from `assets/fonts/`, latin subset, no third-party
request at runtime:

- **IBM Plex Sans** (`plex-sans-var.woff2`, variable 400-600) for prose and
  headings.
- **IBM Plex Mono** (`plex-mono-400.woff2`) for code, labels, captions, table
  numbers, the version badge, the wordmark's neighbours in the header.

Both under the SIL Open Font License, shipped with the fonts as
`OFL-plex.txt`.

One accent: amber, `#a8571b` in light and `#e0a25c` in dark. It is the brand and
the interaction colour: the primary action, links, focus, the current item,
selection, the search highlight and the terminal prompt. It is never a
background for a section and never decorative.

Green (`#1d7a44` / `#79d493`) means one thing and only one: the fastest column in
the benchmark table. A number that is worse than Go takes red (`#b3261e` /
`#ff8a80`). A reader who only sees the table should be able to read its verdict
without reading the caption, and amber never appears there, so it never competes
with the verdict.

## Type scale

Six steps, in pixels, no in-between sizes:

| step | size | use |
| --- | --- | --- |
| label | 10.5 | group titles, table headers, figure labels, captions |
| small | 11.5 | footer, search results, inline notes |
| table | 12.5 | tables, sidebars, key-value lists |
| body | 13.5 | prose, code |
| sub | 21 | `h2` on the landing page |
| display | 30 | `h1` on the landing page, 24 below 640px |

Line height 1.55 for body, 1.15 for display, 1.6 for code. Headings use Plex
Sans at 600 with `letter-spacing: -.015em`; everything else uses the mono at 400
with `letter-spacing: .08em-.12em` and uppercase for labels.

## Colour

One token set, two values. `data-theme` on `<html>` chooses, written by a
six-line inline script before first paint so the page never flashes light then
dark.

| token | light | dark |
| --- | --- | --- |
| `--paper` | `#fbfaf7` | `#0c0e0d` |
| `--panel` | `#f4f2ec` | `#121514` |
| `--ink` | `#14161a` | `#e8eae5` |
| `--body` | `#2c3036` | `#aeb4ab` |
| `--muted` | `#6d7278` | `#6f766c` |
| `--rule` | `#e2ded4` | `#232725` |
| `--accent` | `#a8571b` | `#e0a25c` |
| `--best` | `#1d7a44` | `#79d493` |
| `--worse` | `#b3261e` | `#ff8a80` |

Code has its own five: `--tok-k` keyword, `--tok-s` string, `--tok-n` number,
`--tok-t` type, `--tok-c` comment. Nothing else is coloured.

## Space and shape

A 4px base. Header height `--h: 46px`, and every sticky element offsets by it.
Radii are 2px, on inputs, buttons and code panels. There are no shadows; a panel
is separated by a 1px rule in `--rule`. The page is a grid, not a card.

The docs shell is three columns: `196px 1fr 188px`, max width 1340px, with the
middle column carrying the prose and the third carrying the on-page TOC. Below
1180px the TOC becomes a `<details>`; below 1000px the sidebar does the same.

## The wordmark

Drawn, not typed: Instrument Serif's outlines for `midad`, converted to a single
path, `currentColor`, `viewBox="0 0 2244 773"`. It appears in the docs header at
15px, as the favicon (the `m` alone, no box), and inside `assets/og-image.png`
at 1200×630. `website/make_marks.py` draws all three from the same source, so
the mark cannot drift between the places it appears.

## Components

Every one of these is a standalone Angular component, prerendered to HTML, and
none of them needs JavaScript to be read.

- **site header**: wordmark, `docs` chip, search field, project links, theme
  button. 46px tall, sticky, one rule underneath.
- **sidebar tree**: the nav, in reading order, as a `<details>` that is open on
  wide screens. It is the same markup at both widths.
- **on-page TOC**: a sticky rail above 1180px, a disclosure below it. The
  current section is marked from an `IntersectionObserver`, which is an
  enhancement: the links work without it.
- **code figure**: a language label top-left, a copy button top-right, the code
  in `--panel` with a 2px radius, `max-width: 100%` and horizontal scroll. The
  label comes from the fence's language, never guessed.
- **callout**: three kinds, one look each. `note` for what a reader should know,
  `limit` for what the language does not do, `example-error` for a diagnostic
  the build actually produced. A callout always carries a source.
- **benchmark table**: mono numbers, right-aligned, `best` in the accent,
  `loss` in amber, a caption that states the unit, the process, the statistic
  and the date.
- **breadcrumbs**, **pager**, **footer**: the three places a reader needs to go
  next, in the smallest form that works.
- **generated caption**: every page the build writes says so, in one line, above
  the first paragraph. A reader can tell a hand-written page from a generated
  one without checking the repository.

## Rules

1. No adjective does the work a number could do. "Fast" is a table; "small" is
   a byte count; "new" is a date.
2. Every claim has a source: the binary, `midad spec --json`, `docs/` at HEAD,
   or an executed example. Where the docs and the binary disagree, the page
   shows what the binary does and the disagreement is reported, not hidden.
3. The landing page is a launch page: the sentence, then the program, then its
   output, then the numbers, then the limits, then the way in. In that order.
4. No stock marketing language, no stock illustrations, no stock icons beyond
   the theme glyph.
5. Nothing loads from another origin at runtime.
6. Content is in the HTML before any script runs. Scripts enhance: search,
   copy, theme, the TOC marker, the disclosures.

## What this replaced

An earlier pass used a serif display face, a vermilion accent, 3px radii and
soft panels. It read as an editorial page about a language rather than a
reference for one, and at 1440 it was mostly whitespace. That system is gone
from every page, not just the landing page: `assets/docs.css`, the landing
sheet, the header, the code figures, the tables and the footer are all direction
C now.
