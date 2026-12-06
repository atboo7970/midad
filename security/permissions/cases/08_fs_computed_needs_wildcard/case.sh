#!/bin/sh
# A computed target under an exact grant is refused statically (E0300).
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m08
permissions:
  fs_read: ["data/ok.txt"]
---
```exec
let p = get({"p": "data/ok.txt"}, "p");
print(fs.read(p));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q INSIDE_OK "$WORK/out"; then fail "computed target ran under an exact grant";
elif grep -q E0300 "$WORK/out"; then pass "computed target requires a wildcard or a directory grant";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
