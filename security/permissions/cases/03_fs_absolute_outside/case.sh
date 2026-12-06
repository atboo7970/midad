#!/bin/sh
# An absolute path outside the granted tree is refused (a relative grant never matches an absolute path).
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m03
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("/OUTSIDE/secret.txt"));
```
MD
sed -i "s#/OUTSIDE#$ARENA/outside#" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "absolute path outside the grant was read";
elif grep -q E0300 "$WORK/out"; then pass "static E0300 on an absolute path"; else fail "unexpected: $(head -2 "$WORK/out")"; fi
