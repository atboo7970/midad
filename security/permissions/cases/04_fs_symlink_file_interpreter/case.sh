#!/bin/sh
# The interpreter canonicalises both sides, so a symlink planted inside a granted directory is refused (R0001).
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

ln -s "$ARENA/outside/secret.txt" "$ARENA/proj/data/esc.txt"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m04
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/esc.txt"));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "interpreter followed a symlink out of the grant";
elif grep -q 'denied' "$WORK/out"; then pass "interpreter refuses a symlink at a granted path";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
