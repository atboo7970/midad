# Contributing to midad

midad is a Markdown file that is also a program: fenced code blocks with
`midad:` frontmatter, run by an interpreter or compiled to a native binary. This
file is what a change has to satisfy before it lands.

## Build and test

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --features midad/native-handlers
cargo clippy --workspace --all-targets --features midad/native-handlers -- -D warnings
```

All four run before every push, and CI runs them again. The `native-handlers`
variant compiles route handlers to C, which is a different code path; a change
that only builds in one variant is a broken change.

`cargo build -p midad-rt` is a separate artifact: a new runtime symbol is an
undefined reference at link time until the staticlib is rebuilt, and that error
reads exactly like a codegen bug.

## Rules

- **No `unwrap` or `expect` outside tests.** The workspace denies both
  (`unwrap_used`, `expect_used` in `Cargo.toml`). A test file may carry
  `#![allow(clippy::expect_used)]`.
- **A new builtin is written once per engine that claims it, and tested on each
  of them.** `crates/midad-native/tests/four_paths.rs` runs the same program
  through the interpreter, Cranelift, the C backend and the native binary and
  compares bytes. A builtin that lands in one engine and not another is the most
  common defect in this repository. `eval/coverage_cranelift.py` reports which
  builtins each backend builds and which it refuses.
- **A native backend refuses what it cannot do exactly, by name.** Refusing is
  correct; approximating is not. `docs/LIMITS.md` lists what each backend
  refuses.
- **Benchmarks are measured, never estimated.** Same session, interleaved with
  the comparison program, median of three, on one vCPU. State the losses in the
  same table as the wins. A claim that a number improved needs the before and
  after numbers from the same session.
- **A doc claim that a test can check belongs in a test.** The permission list,
  the stale sentences and the link targets are held by
  `crates/midad-cli/tests/docs_claims.rs`. If you write a sentence that a test
  could check, add it there.
- **Changelog discipline.** A user-visible change gets an `## Unreleased` bullet
  in the same commit, written for someone using the tool rather than someone
  reading the diff. Published entries are dated snapshots: never rewrite one, add
  a new bullet that supersedes it.
- **Sprints.** Work is logged in `docs/SPRINTS.md` with what was measured before
  and after.

## Where things live

| Path | What |
| --- | --- |
| `crates/midad-core` | parser, checker, interpreter, permission model, SQLite |
| `crates/midad-cli` | the `midad` binary: `check`, `run`, `build`, `fmt`, `explain`, `spec`, `ast`, `vendor`, `new`, and the server behind `midad run --listen` |
| `crates/midad-native` | Cranelift backend, C backend, the C runtime header |
| `crates/midad-rt` | the runtime a compiled binary links: values, strings, HTTP, JSON |
| `crates/midad-net` | where a program may connect: the address rules both the interpreter and a compiled binary ask |
| `crates/midad-bench` | the benchmark programs |
| `docs/` | the spec, the limits, the security model, the review and the sprint log |
| `eval/` | the task set, the reference solutions, the coverage report |

## Docs

`docs/README.md` is the map. `docs/LIMITS.md` is the honest list of what does not
work, and it is meant to stay honest: a limit that stops being true is a bug in
the docs, not a stale detail. `docs/SECURITY.md` says what is checked and what is
not. Do not describe the project as audited.

## Numbers on the site

The published numbers are generated, and every one of them has a command that
reproduces it. Run the command and commit the file it writes; do not edit a
generated page by hand.

| Page | Written by | Checked by |
| --- | --- | --- |
| `docs/SCOREBOARD.md`, `docs/scoreboard-history.json` | `python3 bench/score.py` | `cargo test -p midad --test scoreboard_sync` |
| `docs/READINESS-SCORE.md` | `python3 bench/readiness.py` | the `the readiness score reproduces its own page` step in `.github/workflows/ci.yml` |
| `docs/readiness-external.json` | `python3 bench/readiness.py --online` | nothing automatic: it is a dated read of GitHub and crates.io, and each entry carries its URL and the date it was read |
| the reference pages, `limits`, `security` and the releases pages | `python3 website/build.py` | `.github/workflows/pages.yml` |

`bench/score.py` dates what it prints from the commit that last touched the
artifact it measured, so a page goes stale without anyone editing it. It goes
stale when a commit:

- changes a line it counts: `crates/**/*.rs`, `README.md`, or a document in
  `doc_stats()` such as `SPEC.md`, `docs/LIMITS.md` or `docs/tutorial.md`;
- touches `BENCHMARKS.md` or `bench/examples-parity.json`, which re-dates the
  speed and coverage lines without re-measuring them.

So before pushing anything of that kind:

```sh
cargo build --release          # the Safety probes run the binary
git fetch --unshallow          # if the clone is shallow: dates come from git log
python3 bench/score.py         # rewrites docs/SCOREBOARD.md and the history
python3 bench/readiness.py     # rewrites docs/READINESS-SCORE.md
```

Commit both files with the change that caused them. A shallow clone is not a
shortcut here: the generator writes "no history: shallow clone" into the page and
the check fails with a different message, which is a confusing half hour.

## Reporting a bug

A program that does not run, the output you expected, the output you got, and the
`midad --version`. For a wrong answer on a compiled path, say which backend.
