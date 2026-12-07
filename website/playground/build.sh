#!/bin/sh
# Build the playground's WebAssembly module and put it where the site serves it.
#
# The module is the interpreter from `crates/midad-core` with every host feature
# turned off (no SQLite to bind, no socket to open, no shared library to load),
# wrapped by `crates/midad-wasm`. Nothing about the language changes: the same
# sandbox that answers `eval_source` on the server runs the program here.
#
#   sh website/playground/build.sh            # build and copy into the app
#   sh website/playground/build.sh --check    # build, then answer a few programs
#
# The output is not committed: `website/app/public/playground/` is generated, the
# way `site/docs/` is, so the module the page serves is always built from the
# source at the commit that built the page.
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/website/app/public/playground"
wasm="$root/target/wasm32-unknown-unknown/release/midad_wasm.wasm"

if ! rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
    echo "build.sh: the wasm32-unknown-unknown target is not installed." >&2
    echo "          rustup target add wasm32-unknown-unknown" >&2
    exit 1
fi

# `opt-level=z` because this file is downloaded by a reader who only wanted to
# try a program, and size is the only thing this build trades away. The page
# states the size it measures, so there is no number typed here to drift. Release
# LTO and one codegen unit come from the workspace profile.
RUSTFLAGS="-C opt-level=z" cargo build \
    --manifest-path "$root/Cargo.toml" \
    --package midad-wasm \
    --target wasm32-unknown-unknown \
    --release

mkdir -p "$out"
cp "$wasm" "$out/midad.wasm"
cp "$root/website/playground/worker.js" "$out/worker.js"

printf 'playground module: %s bytes (%s bytes gzipped)\n' \
    "$(wc -c < "$out/midad.wasm")" "$(gzip -9 -c "$out/midad.wasm" | wc -c)"

if [ "${1:-}" = "--check" ]; then
    node "$root/website/playground/check.mjs" "$out/midad.wasm"
fi
