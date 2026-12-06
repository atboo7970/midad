#!/bin/sh
# `midad run prog.md | head` makes `print` write to a closed pipe and the runtime panics (`failed printing to stdout: Broken pipe (os error 32)`, exit 101). Any program whose consumer exits early panics instead of stopping quietly.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m26
---
```exec
let i = 0;
while (i < 200000) {
  print("line " + str(i));
  i = i + 1;
}
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md 2>"$WORK/err" | head -2 >/dev/null
if grep -q 'panicked' "$WORK/err"; then fail "print to a closed stdout panics: $(head -2 "$WORK/err" | tail -1)"; else pass "no panic on a closed stdout"; fi
