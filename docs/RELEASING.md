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

## 1. Version and changelog

Bump the version in every place it appears, write the changelog section, and
regenerate the scoreboard if any measured number moved.

## 2. Push and tag

Push `main`, then tag the pushed commit and push the tag:

    git tag -a vX.Y.Z -m "midad X.Y.Z"
    git push origin main
    git push origin vX.Y.Z

The release workflow builds the four targets and attaches the archives and
their `.sha256` files.

## 3. crates.io

Publish in dependency order, so each crate can be resolved when the next one
needs it:

    midad-net  ->  midad-rt  ->  midad-core  ->  midad-native  ->  midad

`midad-net` is published with `--no-verify` because its verification build pulls
in the workspace; the other four run full verification.

Verify from outside the workspace, so the answer comes from the registry rather
than from the local path:

    cd /tmp && cargo info -q midad

## 4. Homebrew

Copy `packaging/homebrew/midad.rb` into the `midadlang/homebrew-tap` repository as
`Formula/midad.rb`, byte for byte, after filling in the four checksums from the
release assets. Commit and push the tap.

The formula installs both files of the archive, `midad` and `libmidad_rt.a`, into
`libexec` and symlinks the command from `bin`, because the binary looks for the
archive next to itself. Its `test` block compiles a whole-program Cranelift
binary, which is the check that fails if the archive is missing from the release.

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
  shred the files.

An account-wide SSH key or a token with org-wide scope is not a shortcut worth
taking here: if the narrow route looks impossible, stop and say so instead of
widening the credential.
