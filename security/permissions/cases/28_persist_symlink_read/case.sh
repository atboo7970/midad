#!/bin/sh
# `persist:` loads the state file at startup with no runtime path check (only the static E0304). A symlink at the granted path makes the program load state from any file it can read. The write side is atomic (tmp + rename) and does not follow the symlink.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m28
persist: "state.json"
permissions:
  fs_read: ["state.json"]
  fs_write: ["state.json"]
---
```state
n: number = 0;
```
```exec
print(n);
```
MD
printf '{"n":424242}' > "$ARENA/outside/state.json"
ln -sf "$ARENA/outside/state.json" "$ARENA/proj/state.json"
cd "$ARENA/proj"
out=$("$MIDAD" run main.md 2>&1 | head -2)
if printf '%s' "$out" | grep -q 424242; then fail "persist read through a symlink outside the granted path"; else pass "persist refused the symlink"; fi
