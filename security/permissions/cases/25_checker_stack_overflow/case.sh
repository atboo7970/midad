#!/bin/sh
# The parser caps nesting (E0100 'expression is nested too deeply'), but the checker's recursive walk has no depth cap: `let x = 1+1+...` with 100k terms overflows the stack and aborts `midad check` with SIGABRT. A file from an untrusted source takes down the check step (and any CI that runs it).
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

python3 - "$ARENA/proj/main.md" <<'PY'
import sys
n = 100000
src = '---\nmidad: "0.1"\nmodule: m25\n---\n```exec\nlet x = ' + '+'.join(['1'] * n) + ';\nprint(x);\n```\n'
open(sys.argv[1], 'w').write(src)
PY
cd "$ARENA/proj"
"$MIDAD" check main.md >"$WORK/out" 2>&1; rc=$?
if [ $rc -ge 128 ]; then fail "a long flat expression aborted the checker (signal, rc=$rc)"; else pass "checker survived (rc=$rc)"; fi
