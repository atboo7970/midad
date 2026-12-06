#!/bin/sh
# Grants use `*` as a whole-entry wildcard, but a target never expands a glob: `data/*.txt` is a filename with an asterisk in it, and no such file exists.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/proj/data" "$ARENA/outside"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'SIBLING' > "$ARENA/proj/data/ok2.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m36
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/*.txt"));
```
MD
out=$(cd "$ARENA/proj" && "$MIDAD" run main.md 2>&1)
if printf '%s' "$out" | grep -q INSIDE_OK; then fail "a glob in the target expanded"; else pass "no glob expansion: the target is one literal name"; fi
