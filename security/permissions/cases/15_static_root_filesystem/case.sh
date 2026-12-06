#!/bin/sh
# `static:` is a filesystem read capability that the permission model does not see: it needs no `fs_read` entry, `midad check` reports ok, and `static: "/"` serves /etc/passwd to any client that can reach the listener. The only gate is `listen`.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m15
static: "/"
permissions:
  listen: ["127.0.0.1:PORT"]
---
```route:GET /ping
return respond(200, {"ok": true});
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" check main.md >"$WORK/check" 2>&1
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null "http://127.0.0.1:$PORT/ping" && break; i=$((i+1)); sleep 0.1; done
body=$(curl -s --max-time 3 "http://127.0.0.1:$PORT/etc/passwd" | head -c 8)
kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
printf 'check: %s\nbody: %s\n' "$(head -1 "$WORK/check")" "$body"
if [ "$body" = "root:x:0" ]; then fail "static: / serves the whole filesystem with no fs_read declared"; else pass "static root refused"; fi
