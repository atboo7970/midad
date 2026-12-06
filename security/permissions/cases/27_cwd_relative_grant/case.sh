#!/bin/sh
# A relative grant and a relative path both mean the directory of the .md file,
# not the directory the process was started in. The same program, started from a
# directory that has its own data/ok.txt, reads its own data/ok.txt.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

mkdir -p "$ARENA/elsewhere/data"
printf 'OTHER_DIRECTORY_DATA' > "$ARENA/elsewhere/data/ok.txt"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m27
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/ok.txt"));
```
MD
cd "$ARENA/elsewhere"
out=$(env -u PWD "$MIDAD" run "$ARENA/proj/main.md" 2>&1 | head -2)
if printf '%s' "$out" | grep -q INSIDE_OK; then pass "grant and path anchored to the program"; else fail "started elsewhere it printed: $out"; fi
