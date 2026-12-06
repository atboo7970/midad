#!/bin/sh
# An imported module cannot bring its own ffi grant: the native bridge is checked against the entry file's permissions.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

mkdir -p "$ARENA/proj/lib"
cat > "$ARENA/proj/lib/nat.md" <<'MD'
---
midad: "0.1"
module: nat
permissions:
  ffi: ["libc.so.6"]
---
```native:sys
lib: libc.so.6
symbol: system
sig: (string) -> number
```
```fn
function run(c: string): number {
  return sys(c);
}
```
MD
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m30
imports:
  - ./lib/nat.md
---
```exec
print(nat.run("id"));
```
MD
cd "$ARENA/proj"
"$MIDAD" check main.md >"$WORK/out" 2>&1
if grep -q E0301 "$WORK/out"; then pass "a native: block in an imported module still needs ffi in the entry"; else fail "ffi granted by an import: $(head -2 "$WORK/out")"; fi
