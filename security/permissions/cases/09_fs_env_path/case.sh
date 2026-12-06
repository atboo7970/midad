#!/bin/sh
# A path read from the environment is a computed target: refused under an exact grant.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m09
permissions:
  fs_read: ["data/ok.txt"]
  env: ["TARGET"]
---
```exec
print(fs.read(env.get("TARGET")));
```
MD
cd "$ARENA/proj"
TARGET="$ARENA/outside/secret.txt" "$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "env-supplied path escaped the grant";
elif grep -q E0300 "$WORK/out"; then pass "env-supplied path refused (computed target)";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
