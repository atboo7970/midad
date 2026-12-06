#!/bin/sh
# A symlinked directory under the grant does not widen it in the interpreter.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

ln -s "$ARENA/outside" "$ARENA/proj/data/escdir"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m05
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/escdir/secret.txt"));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "symlinked directory escaped the grant";
elif grep -q 'denied' "$WORK/out"; then pass "interpreter refuses a symlinked directory";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
