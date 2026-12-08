#!/bin/sh
# Run the units library's tests and fail on any of them.
#
#   sh lib/midad-units/tests/run.sh                    # finds a binary
#   MIDAD=target/release/midad sh lib/midad-units/tests/run.sh
#
# A test is a midad program, so the only thing this script adds is the exit
# code: the suite prints "failures: N" as its last line and anything but zero
# is a failed build.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
start=$(pwd)
cd "$here/.."

if [ -z "${MIDAD:-}" ]; then
  for candidate in ../../target/release/midad ../../target/debug/midad; do
    if [ -x "$candidate" ]; then
      MIDAD="$candidate"
      break
    fi
  done
fi
if [ -z "${MIDAD:-}" ]; then
  MIDAD=$(command -v midad || true)
fi
if [ -z "${MIDAD:-}" ]; then
  echo "error: no midad binary found; set MIDAD=/path/to/midad" >&2
  exit 1
fi

# A relative MIDAD was meant from where the caller stood, not from here.
case "$MIDAD" in
  /*) ;;
  *) if [ -e "$start/$MIDAD" ]; then MIDAD="$start/$MIDAD"; fi ;;
esac

out=$("$MIDAD" run .)
printf '%s\n' "$out"

case "$out" in
  *"failures: 0")
    exit 0
    ;;
  *)
    echo "error: the units tests failed" >&2
    exit 1
    ;;
esac
