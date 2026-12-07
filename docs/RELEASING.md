# Releasing midad

Every batch that lands and passes the gates gets cut as a release. This page is
the checklist for one release, in order, including the parts that are easy to
get wrong.

## 0. Before anything

    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --release
    cargo clippy --workspace --release --all-targets -- -D warnings

All of them green, in that order. A release with a red gate does not ship.

The second pair is the same code built for release: a different optimisation
profile, which is where a release-only path shows up. It is not a feature
matrix.

`native-handlers` is a default feature of the `midad` package, and it is
genuinely optional: the CLI's `progress` and `native_routes` modules are behind
it, and a build without it answers every route with the interpreter. Anyone who
builds `--no-default-features` gets that configuration, so it is a second
configuration and it has to pass too:

    cargo test --workspace --no-default-features
    cargo clippy --workspace --all-targets --no-default-features -- -D warnings

Then the scoreboard, which refuses to check if it disagrees with the tree:

    cargo build --release
    python3 bench/score.py --check
    python3 bench/readiness.py --check

### The cells a sandbox cannot run

Not every machine can run the two release commands to the end. One with a
120-second command cap cannot: the release build of `midad-core` alone takes
longer than that, and so does the CLI's release-profile test binary. Measured
here, three attempts in a row were killed while still compiling `midad-core`,
which leaves the release-profile suites of `midad-core`, `midad-rt`,
`midad-native` and `midad` unrun.

The rule is one attempt per cell, then move on. A run that cannot finish a cell
says which cells did not run, in one line, in the release notes, and does not
spend a second or third attempt on it. A stated gap is a limitation; silence
about a cell is the failure this section exists to prevent.

What covers those cells instead:

| cell | what runs | what stays uncovered |
| --- | --- | --- |
| `cargo test --release` on `midad-core`, `midad-rt`, `midad-native` and `midad` | the `test-release` job: `cargo clippy --workspace --all-targets --release` and `cargo test --workspace --release` on every push (`.github/workflows/ci.yml`) | nothing, once the job is green on the commit |
| `cargo clippy --workspace --release --all-targets` | it has been cheap enough to run everywhere; a cap hit is handled the same way, one attempt and a stated gap | nothing, when it runs |

The `test-release` job closes that row: it runs the whole suite in the release
profile on every push, so a sandbox that cannot finish it locally is no longer
the last word on whether it passes. What the sandbox does locally is the debug
suite, the clippy pair and the cells above; the release tests are read from CI
on the pushed commit, and the release notes say so.

### Steps that feed other steps run in dependency order

A build step that produces an input for another step is ordered by that
dependency, not by convenience. The pages job learned it the hard way: the docs
build states the playground module's size, and the module was built after the
docs, so the page had to type the number, and the typed number went stale the
first time the module grew. The module now builds first, and a sentence that
needs a build's output is filled from that output instead of written by hand.

## 1. Version and changelog

The version is written by hand in five places. A release that misses one leaves
a page or a package that disagrees with the binary, so this is a list, not a
sentence:

| place | what it carries |
| --- | --- |
| `Cargo.toml` | `[workspace.package] version`, the one every crate inherits |
| `crates/*/Cargo.toml` | the sibling pins: `midad-core`, `midad-cli`, `midad-native`, `midad-rt` and `midad-wasm` each name a version for the crates they depend on by path |
| `packaging/homebrew/midad.rb` | `version`, and the four `sha256` sums from the release assets |
| `site/landing.html` | the badge (both language spans), the download line's release tag, the footer, and a new row in the release list |
| `README.md` | the status line, "The tree is at X.Y.Z, and X.Y.Z is the last release" |

`site/index.html` is the export of `site/landing.html`, so it is edited by
editing the landing page and re-running the export, never by hand.
`website/app/src/content/landing.json` carries the version too, but
`website/build.py` writes it from the version in `Cargo.toml`; do not edit it.
`website/content/launch.md` says `version {{version}}` and the build fills it
from the same place.

`crates/midad-cli/tests/docs_claims.rs` is the gate, and it covers every place a
version is shown rather than a sample of them:

- the badge and the footer of `site/landing.html`, against `Cargo.toml`
- every `releases/tag/vX` and `releases/download/vX` URL on that page, and the
  link text beside it, so a page cannot say "v0.3.0 release" over an href that
  points at v0.4.0
- `site/index.html` byte for byte against `site/landing.html`, so an export that
  was not re-run fails the build instead of serving last release's page
- the formula's `version`, and the README's status line
- `website/content/launch.md` carrying `{{version}}` and not a typed number, and
  the generated `site/launch/index.html` agreeing with it

A stale version anywhere is a defect, not a cosmetic issue: a reader who copies
"v0.3.0 release" lands on a page that is not the release they are being offered.
The audit for a release is `cargo test -p midad --test docs_claims`, and it runs
inside the normal gate.

Then write the changelog section, and regenerate the scoreboard and the
readiness page if a measured number or a line count moved.

## 2. The published page

`site/index.html` is what Pages serves, and it is generated: `site/site.md` reads
`site/landing.html` and exports it, so the two files carry the same page.
`landing.html` is the one edited by hand (step 1), and the export is what keeps
`index.html` in step with it:

    (cd site && ../target/release/midad run site.md export)

Commit the regenerated `site/index.html`. `ci` runs the same export and fails on
any diff, so a forgotten export is a red build rather than a page that lies.
This has gone wrong twice: once after the `sameAs` change, and again in 0.2.8,
where `landing.html` said 0.2.8 and the served page still said 0.2.2 in the
badge, the footer, the download line and the updates list.

## 3. Push and tag

Push `main`, then tag the pushed commit and push the tag:

    git tag -a vX.Y.Z -m "midad X.Y.Z"
    git push origin main
    git push origin vX.Y.Z

The release workflow builds the four targets and attaches the archives and
their `.sha256` files.

## 4. crates.io

Publish in dependency order, so each crate can be resolved when the next one
needs it:

    midad-net  ->  midad-rt  ->  midad-core  ->  midad-native  ->  midad

`midad-net` is published with `--no-verify` because its verification build pulls
in the workspace; the other four run full verification.

Verify from outside the workspace, so the answer comes from the registry rather
than from the local path:

    cd /tmp && cargo info -q midad

## 5. Homebrew

Copy `packaging/homebrew/midad.rb` into the `midadlang/homebrew-tap` repository as
`Formula/midad.rb`, byte for byte, after filling in the four checksums from the
release assets. Commit and push the tap.

The formula installs both files of the archive, `midad` and `libmidad_rt.a`, into
`libexec` and symlinks the command from `bin`, because the binary looks for the
archive next to itself. Its `test` block compiles a whole-program Cranelift
binary, which is the check that fails if the archive is missing from the release.

## 6. Revoke the crates.io token

A crates.io token outlives the release that minted it, and one left behind is a
publish-capable credential sitting on the account. The 0.2.7 token was still
live three days later; this step is what stops that happening again, so it is a
pass of its own, not an afterthought to the publish.

1. Open <https://crates.io/settings/tokens> and delete every entry used for this
   release. Regenerating a token creates a **second** entry with the same name
   and leaves the original live, so read the list instead of assuming one row
   per name.
2. Reload the page and confirm it says no tokens are left. That list is the
   account's state; a delete that did not land shows up here.
3. Prove the old value is dead against the registry, expecting `403` with
   `authentication failed`:

       curl -s -H "Authorization: $TOKEN" https://crates.io/api/v1/me

4. Shred the file that held it, and delete it from any other place it was copied
   to.

## 7. The release post

A release is not done when the binaries are up. It is done when there is a short
post that says what changed, why it matters, and what it cost, with the numbers
this release measured. Without that, the only record of a release is a changelog
that says what moved and a reader who cannot tell whether it was worth moving.

The post is generated, not written from scratch. One command:

    python3 bench/release_post.py --version 0.4.0 > /tmp/post-0.4.0.md

It reads two inputs and writes one Markdown file:

- the `## <version> - <date>` section of `CHANGELOG.md`, which is already the
  list of what changed, one bullet per change;
- `bench/release-notes/<version>.json`, which carries the two things a changelog
  does not: the numbers this release measured, each with the file it came from,
  and the one paragraph that says why the release matters.

The output has a fixed shape, so the writing is the manifest and nothing else:

| section | where it comes from | who writes it |
| --- | --- | --- |
| title: `midad <version>: <headline>` | the changelog section's first bullet | nobody, it is copied |
| What changed | the changelog bullets, verbatim | nobody |
| What it cost, measured | a small table from the manifest's numbers | the manifest, from a measured file |
| What is still not there | two or three limits from `docs/LIMITS.md` named in the manifest | the manifest, by section name |
| Install | the three install lines, version stamped | nobody |
| Where to read more | the release URL and the changelog URL | nobody |

So a release post costs about six lines of JSON and a read of the numbers, and
the gate is that every number in the manifest names a file in the tree that
carries it. A release with no post is an unfinished release, and the next
release's post says what the last one shipped.

## Credentials

Both pushes in a release need a token, and the rule for it is simple: the token
is minted, used, and revoked inside one sitting, and its value never reaches a
terminal log, a shell history, a commit, or any transcript.

- Mint a **fine-grained** personal access token with `contents: write` on
  exactly the repositories the release touches (`midadlang/midad` and
  `midadlang/homebrew-tap`) and nothing else. Shortest expiry offered.
- Read the value straight into a file or an environment variable, never to the
  screen. If it is read from a web page, pipe it through the transform and into
  the destination in one command, so the value is never printed.
- `chmod 600` anything that holds it, and delete it as soon as the pushes are
  done.
- Revoke on the settings page, confirm the token is gone from the list, and
  shred the files. Step 6 is that step for crates.io, with the check that the
  value is dead.

An account-wide SSH key or a token with org-wide scope is not a shortcut worth
taking here: if the narrow route looks impossible, stop and say so instead of
widening the credential.
