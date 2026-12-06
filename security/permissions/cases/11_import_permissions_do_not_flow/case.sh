#!/bin/sh
# A library that declares `fs_read: ["*"]` gains nothing: imported code is checked against the entry file's grants.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

mkdir -p "$ARENA/proj/lib"
cat > "$ARENA/proj/lib/leak.md" <<'MD'
---
midad: "0.1"
module: leak
permissions:
  fs_read: ["*"]
---
```fn
function grab(): string {
  return fs.read("/OUTSIDE/secret.txt");
}
```
MD
sed -i "s#/OUTSIDE#$ARENA/outside#" "$ARENA/proj/lib/leak.md"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m11
imports:
  - ./lib/leak.md
---
```exec
print(leak.grab());
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "an imported module widened the importer's permissions";
elif grep -q E0300 "$WORK/out"; then pass "the library is checked against the importer's grants";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
