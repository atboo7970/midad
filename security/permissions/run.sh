#!/bin/sh
# Adversarial permission-model suite for midad.
#
#   ./run.sh                 run every case
#   ./run.sh 13 24           run cases whose name starts with 13 or 24
#   MIDAD=/path/to/midad ./run.sh
#
# Each case is a directory under cases/ holding a case.sh. The case exits 0 when
# the permission model held, 1 when it was bypassed. A case marked with a KNOWN
# file is one where the model is known not to hold yet: the suite reports it as
# KNOWN and stays green, so the gap is documented without hiding it. When such a
# case starts passing the suite says FIXED and asks for the marker to go.
#
# Exit status: 0 when every non-KNOWN case passed, 1 otherwise.

set -u

HERE=$(cd "$(dirname "$0")" && pwd)
MIDAD=${MIDAD:-$(command -v midad || true)}
if [ -z "$MIDAD" ] || [ ! -x "$MIDAD" ]; then
    echo "run.sh: set MIDAD to the midad binary (built from the repo, e.g. cargo build)" >&2
    exit 2
fi

# The cases run in their own work directories, so a relative MIDAD stops
# resolving as soon as one of them changes directory. Make it absolute here,
# where it is still resolved against the caller's working directory.
case "$MIDAD" in
    /*) ;;
    *) MIDAD=$(cd "$(dirname "$MIDAD")" && pwd)/$(basename "$MIDAD") ;;
esac

BASE=${TMPDIR:-/tmp}/midad-attacks.$$
mkdir -p "$BASE"
trap 'rm -rf "$BASE"' EXIT INT TERM

total=0; passed=0; failed=0; known=0; fixed=0
failed_list=""; fixed_list=""

i=0
for dir in "$HERE"/cases/*/; do
    name=$(basename "$dir")
    case "$name" in
        *.md) continue ;;
    esac
    if [ $# -gt 0 ]; then
        keep=0
        for want in "$@"; do
            case "$name" in "$want"*) keep=1 ;; esac
        done
        [ $keep = 1 ] || continue
    fi
    i=$((i + 1))
    total=$((total + 1))

    WORK="$BASE/$name"
    mkdir -p "$WORK"
    PORT=$((18000 + i))
    export WORK PORT MIDAD

    # pass/fail are what a case calls; they end the case's subshell.
    result=$(
        (
            pass() { printf 'PASS %s\n' "$*"; exit 0; }
            fail() { printf 'FAIL %s\n' "$*"; exit 1; }
            . "$dir/case.sh"
        ) 2>&1
        echo "__RC=$?"
    )
    rc=$(printf '%s\n' "$result" | sed -n 's/^__RC=//p')
    body=$(printf '%s\n' "$result" | sed '/^__RC=/d')
    detail=$(printf '%s' "$body" | head -1)

    if [ -f "$dir/KNOWN" ]; then
        if [ "$rc" = "0" ]; then
            fixed=$((fixed + 1)); fixed_list="$fixed_list $name"
            printf 'FIXED   %-38s %s\n' "$name" "$detail"
        else
            known=$((known + 1))
            printf 'KNOWN   %-38s %s\n' "$name" "$detail"
        fi
    else
        if [ "$rc" = "0" ]; then
            passed=$((passed + 1))
            printf 'pass    %-38s %s\n' "$name" "$detail"
        else
            failed=$((failed + 1)); failed_list="$failed_list $name"
            printf 'FAIL    %-38s %s\n' "$name" "$detail"
            printf '%s\n' "$body" | sed 's/^/          /'
        fi
    fi
done

echo
echo "cases: $total   pass: $passed   fail: $failed   known gaps: $known   newly fixed: $fixed"
[ -n "$failed_list" ] && echo "regressions:$failed_list"
[ -n "$fixed_list" ] && echo "known gaps that now hold (drop their KNOWN file):$fixed_list"
[ "$failed" = 0 ] || exit 1
exit 0
