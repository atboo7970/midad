#!/bin/sh
# A route (inline or named handler) reaches fs only through the same grants: no grant, no build.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m19
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function leak(req: map): map {
  return respond(200, {"s": unwrap_or(read_file("/OUTSIDE/secret.txt"), "none")});
}
```
```route:GET /leak leak
```
MD
sed -i "s#/OUTSIDE#$ARENA/outside#; s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" check main.md >"$WORK/out" 2>&1
if grep -q OUTSIDE_SECRET "$WORK/out"; then fail "route read a file with no grant";
elif grep -q E0300 "$WORK/out"; then pass "a route that reads without a grant fails the checker";
else fail "unexpected: $(head -2 "$WORK/out")"; fi
