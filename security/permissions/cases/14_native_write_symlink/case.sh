#!/bin/sh
# The write side of the same gap: a native binary writes through a symlink at the granted path and clobbers a file outside the grant. The interpreter refuses it.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m14
permissions:
  fs_write: ["data/out.txt"]
---
```exec
print(is_ok(write_file("data/out.txt", "OVERWRITTEN")));
```
MD
cd "$ARENA/proj"
printf 'ORIGINAL' > "$ARENA/outside/target.txt"
"$MIDAD" build main.md --native-all -o ./prog >"$WORK/build" 2>&1 || { fail "native build failed"; exit; }
ln -sf "$ARENA/outside/target.txt" data/out.txt
./prog >"$WORK/out" 2>&1
if [ "$(cat "$ARENA/outside/target.txt")" = "OVERWRITTEN" ]; then fail "native write followed a symlink out of the grant"; else pass "native write refused"; fi
