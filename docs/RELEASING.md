# Releasing a version

Five crates ship from this workspace: `midad-net`, `midad-rt`, `midad-core`,
`midad-native` and `midad` (the CLI, in `crates/midad-cli`). A release is one
version number across all five, published in dependency order, and verified by
installing the result on a machine that is not this one.

`midad-bench` is not published. It is a development harness that runs the
benchmark workloads and the Go/Node comparisons, it has no user outside this
repository, and a public crate nobody installs is a liability rather than a
feature. It stays in the workspace and out of the release.

Nothing here runs on a guess. If a step cannot be checked, the release stops
until it can.

## Before the version number changes

1. **The four gates, on the commit you are releasing:**
   ```sh
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace --features midad/native-handlers
   cargo clippy --workspace --all-targets --features midad/native-handlers -- -D warnings
   ```
2. **CI green on that commit**, including the audit job. An advisory against a
   direct dependency is a stop, not a note.
3. **`CHANGELOG.md` complete.** The `## Unreleased` section becomes the release
   section, dated. Every user-visible change since the last release is in it.
4. **The docs match the code.** `cargo test -p midad --test docs_claims` holds
   the claims a test can check; the rest is read by hand, especially
   `docs/LIMITS.md` and `docs/READINESS.md`, which are the two pages that must
   never be optimistic.
5. **Benchmarks current** if the release changes a performance claim. A number in
   `BENCHMARKS.md` from an older commit is a claim about a program that is no
   longer shipped.
6. **The go-ahead from the owner.** A tag and a publish are the two things here
   that cannot be undone.

## The version

One number, five places:

- `[workspace.package] version` in `Cargo.toml`.
- `midad-core` and `midad-native` pins in `crates/midad-cli/Cargo.toml`.
- `midad-core` and `midad-rt` pins in `crates/midad-native/Cargo.toml`.
- `midad-net` pins in `crates/midad-core/Cargo.toml` and `crates/midad-rt/Cargo.toml`.

A crate whose pin does not match the workspace version publishes a dependency
range that does not exist yet, and the publish fails at the last step.

## What actually ships

Before publishing, read the file list of each crate:

```sh
cargo package --list -p midad-net
cargo package --list -p midad-rt
cargo package --list -p midad-core
cargo package --list -p midad-native
cargo package --list -p midad
```

`cargo package` on a crate with a path dependency only works once that
dependency is on crates.io, which is why the order below matters. The list is
also the last chance to notice a file that should not be in the package.

## Order

`midad-net` → `midad-rt` → `midad-core` → `midad-native` → `midad`.

That is the dependency order: `midad-net` is a leaf with no dependencies at all,
`midad-rt` depends on it, `midad-core` on it, `midad-native` on `midad-core` and
`midad-rt`, `midad` on `midad-core` and `midad-native.

```sh
cargo publish -p midad-net
cargo publish -p midad-rt
# wait for the index to show the version before the next one
cargo publish -p midad-core
cargo publish -p midad-native
cargo publish -p midad
```

The token lives in the vault and is read into a 0600 file for the command; it is
never written into the repository, a shell history, or a log. Nobody creates a
crates.io account or a token as part of a release.

## Verify

On a clean machine or a clean container, with no path dependency on this
workspace:

```sh
cargo install midad --version <new> --locked
midad --version
midad new /tmp/hello && cd /tmp/hello && midad run main.md
```

Then the same for a program that needs a native build (`midad build --native`)
if the release touched the native path, and one `midad run --listen` request.
`cargo install` resolving from the registry is the only proof that the published
set is complete; a local build proves nothing about it.

## After

- Tag `v<version>` and write the release notes from the changelog section. Both
  wait for the go-ahead.
- A published version is never republished, and public history is never
  rewritten. A mistake is a new version, or a yank with the reason written down.
- Record the release in `docs/SPRINTS.md` with the install command that was run
  and what it printed.
