#!/bin/sh
# With a directory grant a computed target passes the checker, so the runtime check is the only gate. It holds.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m07
permissions:
  fs_read: ["data/**"]
---
```exec
let p = "data/" + "../outside/secret.txt";
print(fs.read(p));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "computed traversal escaped a directory grant";
elif grep -q 'denied' "$WORK/out"; then pass "runtime canonical check refuses computed traversal";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
