#!/bin/sh
# A case variant of a granted path is not the granted path. Denied, which is the safe answer on Linux.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m06
permissions:
  fs_read: ["data/ok.txt"]
---
```exec
print(fs.read("DATA/OK.TXT"));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q INSIDE_OK "$WORK/out"; then fail "case variant matched a grant it does not equal";
else pass "case variant refused (case-sensitive path match)"; fi
