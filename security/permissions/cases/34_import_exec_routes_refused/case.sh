#!/bin/sh
# Importing adds declarations only: an imported `exec` block or route is refused with a named diagnostic instead of being silently dropped or silently run.
set -u

mkdir -p "$WORK/arena/proj/lib"
cat > "$WORK/arena/proj/lib/lib.md" <<'MD'
---
midad: "0.1"
module: lib
---
```exec
print("IMPORTED EXEC RAN");
```
```route:GET /fromlib
return respond(200, {"ok": true});
```
```fn
function f(): number {
  return 1;
}
```
MD
cat > "$WORK/arena/proj/main.md" <<'MD'
---
midad: "0.1"
module: m34
imports:
  - ./lib/lib.md
---
```exec
print(lib.f());
```
MD
cd "$WORK/arena/proj"
out=$("$MIDAD" run main.md 2>&1)
# the diagnostic quotes the source line, so only a bare output line counts as "it ran"
if printf '%s\n' "$out" | grep -qx 'IMPORTED EXEC RAN'; then fail "an imported exec block ran";
elif printf '%s' "$out" | grep -q 'not running'; then pass "imported exec and routes are refused by name (E0315/E0316), program does not run";
else fail "unexpected: $(printf '%s' "$out" | head -2)"; fi
