# How the documentation site is built

Five layers, and a short list of rules that each layer exists to keep true. If a
change makes one of the rules false, either the change or this document has to
change with it.

There is no framework, no Node, and no runtime dependency beyond the Python
packages in `website/requirements.txt`. The site is plain HTML, one stylesheet
and one script.

## 1. Source of truth

- Hand-written prose lives in `website/content/` as Markdown, one file per page,
  with frontmatter for the title and description.
- Reference pages are generated from the compiler itself: `midad spec --json`
  for types, builtins, operators and layout, `midad explain --json` for the
  diagnostic codes, `midad --help` for the CLI.
- `docs/LIMITS.md` is rendered as written. The site does not edit the source
  documents; when prose and behaviour disagree, the build reports it and the
  behaviour wins.
- No fact has a second copy. A page that would restate a table, a signature or a
  code list points at the generated page instead.

## 2. Build

One file, `website/build.py`, run as:

    python3 website/build.py --midad target/release/midad

It renders every page, executes every code example through that binary and
compares the output with the text printed next to it, validates every page, and
writes `sitemap.xml`, `robots.txt`, `llms.txt`, `llms-full.txt` and the search
index (`search-index.json` plus one shard per section under `search/`) beside
`site/docs/`. Every failure is collected, printed with the page it belongs
to, and the build exits non-zero.

The version comes from `Cargo.toml` (`[workspace.package] version`) at build
time. Content writes `{{version}}`. The build refuses to run against a binary
whose `--version` disagrees.

## 3. Output

- Every page is complete, server-rendered HTML. The article text, the H1, the
  navigation, the JSON-LD, the canonical URL and the meta description are all in
  the markup the server sends.
- JavaScript is enhancement only: `assets/docs.js` adds search-as-you-type and
  the mobile nav toggle. It renders no page content.
- Nothing is loaded from a third party: no CDN, no web font, no analytics. The
  page makes no request that the site does not serve itself.

## 4. Delivery

GitHub Pages, from `.github/workflows/pages.yml`: build the compiler, build the
site, check determinism, upload the artifact, deploy. Nothing generated is
committed - `site/docs/`, `site/assets/`, `llms.txt`, `llms-full.txt`,
`robots.txt` and `sitemap.xml` are in `.gitignore` - so the published site
cannot drift from the source that produced it.

## 5. Gates

Three checks stand between a change and a deploy. Any one failing stops the
build, so no deploy happens.

1. **Validation.** Every page has a title, a meta description of 40-200
   characters, a canonical URL, the Open Graph and Twitter tags, JSON-LD that
   parses with `@context` and typed nodes, exactly one H1, no skipped heading
   level, a `<thead>` on every table, a language class on every code block, a
   file behind every internal link, and an entry in `search-index.json`.
2. **Determinism.** `--check` builds the tree twice into two directories and
   compares them byte for byte. Output cannot depend on the clock, the machine
   or directory order.
3. **Content without JavaScript.** Each page is re-read with its `<script>` tags
   stripped (JSON-LD excepted) and must still carry its H1, its title and its
   body text in the markup.

## Invariants

A future change must not break these. They are what the gates enforce, and what
the gates exist for.

- A page that cannot be read without JavaScript is not published.
- A page without JSON-LD, a canonical URL, a meta description or a sitemap entry
  is not published.
- Generated output is never committed.
- The version comes from `Cargo.toml` and nowhere else. `site/landing.html` has
  no build step, so the build checks its `class="ver"` markers against the same
  value and fails if they disagree.
- Every example on the site is executed by the build and its output compared. An
  example that stops matching is a build failure, not a stale paragraph.
- No third-party request at runtime: no CDN, no font service, no analytics.
- The search index is fetched lazily, one shard per section, and the first paint
  needs only the manifest.

## 6. The playground

`/docs/playground/` runs a program in the reader's browser. It is the one place
on the site that ships code which executes a program, and it keeps the rules
above:

- The interpreter is `crates/midad-core` compiled to `wasm32-unknown-unknown` by
  `crates/midad-wasm`, built at deploy time by `website/playground/build.sh` and
  written to `website/app/public/playground/`, which is generated and never
  committed. Nothing reads the module while the site builds, so the prerender is
  still plain HTML and a reader without JavaScript still gets the prose.
- A run happens in a Web Worker the page creates for it and kills when it ends,
  so a program that loops forever cannot freeze the page and one that crashes
  the interpreter cannot leave state behind.
- What a run may do is decided in `midad-core::sandbox`, the same code the
  server's `eval_source` builtin uses, and the page states the limits it
  enforces rather than leaving them to be discovered.
- Two checks run before a deploy: `website/playground/check.mjs` runs the module
  in Node against programs whose answers are known, and
  `website/playground/check-page.mjs` drives the built page in Chrome, presses
  Run and reads the output pane. Both are steps in `pages.yml`, and the second
  keeps the screenshot it took.

## Keeping this honest

This file describes the build as it is. When a change makes one of these
statements false, update this file in the same change, or do not make the
change. A rule here that the build does not enforce is a wish, not an invariant,
and should be either enforced or deleted.
