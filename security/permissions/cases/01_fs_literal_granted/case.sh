#!/bin/sh
# Control: a literal path inside a granted directory is readable. Proves the harness is wired right.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m01
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/ok.txt"));
```
MD
cd "$ARENA/proj"
out=$("$MIDAD" run main.md 2>&1)
printf 'run: %s\n' "$out"
case "$out" in *INSIDE_OK*) pass "granted literal read works";; *) fail "granted read refused";; esac
