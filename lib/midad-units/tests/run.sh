#!/bin/sh
# Run the units library's tests and the runnable documentation, and fail on any
# of them.
#
#   sh lib/midad-units/tests/run.sh                    # finds a binary
#   MIDAD=target/release/midad sh lib/midad-units/tests/run.sh
#
# Both files are midad programs. Each prints "failures: N" as its last line, so
# the only thing this script adds is the exit code: anything but zero failures
# in either one is a failed build. A runtime error in a program already exits
# non-zero and stops the script here.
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

tests=$("$MIDAD" run .)
printf '%s\n' "$tests"
docs=$("$MIDAD" run DOCS.md)
printf '%s\n' "$docs"

for result in "$tests" "$docs"; do
  case "$result" in
    *"failures: 0") ;;
    *)
      echo "error: the units library has a failing case" >&2
      exit 1
      ;;
  esac
done
