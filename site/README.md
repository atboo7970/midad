# midad site

The landing page, deployed by `.github/workflows/pages.yml` to
https://mdexec.github.io/midad/ on every push to `main` that touches this folder.

- `landing.html` is the page. One file: no build step, no external fonts or images. It carries both
  languages (English and Arabic, with right-to-left layout); a few lines of inline
  JavaScript switch the language and remember the choice. Without JavaScript it
  shows English.
- `site.md` is the same page as an midad program. `midad run site.md` serves it at
  `127.0.0.1:8787`, and `midad run site.md export` writes `index.html`.
- `index.html` is that export, committed because GitHub Pages serves files and
  cannot run the midad binary. It is generated: edit `landing.html`, run the
  export, commit both. The two files are identical.
- `report.md` is the program the page shows. The interpreter, the C backend and
  the Cranelift backend print the same output for it.

Every number on the page is measured in this repository: `BENCHMARKS.md` for the
timings, `docs/LIMITS.md` for what does not work yet, and the release workflow for
which archives were built and smoke-run. Nothing on the page is projected or
copied from another machine.
