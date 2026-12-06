#!/bin/sh
# The CLI flag cannot widen the frontmatter: an address not in `permissions.listen` is refused.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m18
permissions:
  listen: ["127.0.0.1:8787"]
---
```route:GET /
return respond(200, {"ok": true});
```
MD
cd "$ARENA/proj"
out=$(timeout 5 "$MIDAD" run main.md --listen 0.0.0.0:9999 2>&1)
if printf '%s' "$out" | grep -q 'is not granted'; then pass "--listen cannot widen permissions.listen"; else fail "an ungranted bind address was accepted: $(printf '%s' "$out" | head -2)"; fi
