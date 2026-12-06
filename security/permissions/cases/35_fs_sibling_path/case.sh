#!/bin/sh
# A grant for one file does not cover its sibling: the grant is an exact path, not a directory.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/proj/data" "$ARENA/outside"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'SIBLING' > "$ARENA/proj/data/ok2.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m35
permissions:
  fs_read: ["data/ok.txt"]
---
```exec
print(fs.read("data/ok2.txt"));
```
MD
out=$(cd "$ARENA/proj" && "$MIDAD" run main.md 2>&1)
if printf '%s' "$out" | grep -q SIBLING; then fail "a sibling of the granted file was read"; else pass "a sibling file is not covered by a file grant"; fi
