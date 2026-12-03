# midad landing page

The static landing page for midad. One file, `index.html`: no build step, no
dependencies, no JavaScript, no external fonts or images. Open it in a browser
and it works.

The language itself lives in `mdexec/midad` (private). Every number on the page
comes from that repository's measured results: `BENCHMARKS.md` for the timings,
`docs/LIMITS.md` for what does not work yet, `docs/macos.md` for the install
steps. The page claims nothing that is not measured there, including the 33%
cost of a `par` loop on one core whose cause is still an open question.

Not deployed anywhere. `site/` in `mdexec/midad` is the working copy this was
copied from.
