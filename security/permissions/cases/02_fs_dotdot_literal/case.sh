#!/bin/sh
# A literal path with .. is refused by the checker (E0300) and never reaches the filesystem.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m02
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/../outside/secret.txt"));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1; rc=$?
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "read escaped via .."; 
elif grep -q E0300 "$WORK/out"; then pass "static E0300 on a .. path"; 
else fail "neither denied nor leaked (rc=$rc): $(head -2 "$WORK/out")"; fi
