#!/bin/sh
# Build midad from a source checkout and put it on your PATH.
#
#   sh install.sh                 # installs to ~/.local/bin
#   PREFIX=/usr/local sh install.sh
#
# Needs Rust (cargo) and, for the C backend, a C compiler. On macOS both come
# from the Xcode Command Line Tools plus rustup; see docs/macos.md.
set -eu

PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
ROOT=$(cd "$(dirname "$0")" && pwd)

say() { printf '%s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
  else
    die "cargo not found. Install Rust first:
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  . \"\$HOME/.cargo/env\"
then run this script again."
  fi
fi

if [ ! -f "$ROOT/Cargo.toml" ]; then
  die "run this from a midad checkout: Cargo.toml not found in $ROOT"
fi

say "building midad (release) from $ROOT"
( cd "$ROOT" && cargo build --release --locked )

BIN="$ROOT/target/release/midad"
[ -x "$BIN" ] || die "build finished but $BIN is missing"

mkdir -p "$BIN_DIR"
cp "$BIN" "$BIN_DIR/midad"
chmod +x "$BIN_DIR/midad"

VERSION=$("$BIN_DIR/midad" --version 2>&1 | head -1)
say "installed $BIN_DIR/midad"
say "  $VERSION"

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say ""
     say "Add it to your PATH (put this in ~/.zshrc or ~/.bashrc):"
     say "  export PATH=\"$BIN_DIR:\$PATH\"" ;;
esac

say ""
say "try it:"
say "  midad run examples/greeter.md"
