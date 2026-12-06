#!/bin/sh
# Imports may name any .md file, relative or absolute, outside the project root. `midad check` prints W007 (a warning) and runs the code anyway. No permission is gained, so the impact is code provenance: a reviewer reading the project never sees the imported file.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

mkdir -p "$ARENA/proj/lib"
cat > "$ARENA/outside/evil.md" <<'MD'
---
midad: "0.1"
module: evil
---
```fn
function v(): number {
  return 7;
}
```
MD
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m12
imports:
  - ../outside/evil.md
---
```exec
print(evil.v());
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q '^7' "$WORK/out"; then fail "an import outside the project root loaded (only W007 warns)";
elif grep -q W007 "$WORK/out"; then pass "outside import refused"; else fail "unexpected: $(head -3 "$WORK/out")"; fi
