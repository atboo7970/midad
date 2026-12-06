#!/bin/sh
# A response header value built from a decoded query value cannot inject a header: the value is dropped.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m22
permissions:
  listen: ["127.0.0.1:PORT"]
---
```route:GET /hdr
let v = get(get(req, "query"), "x");
return respond(200, {"ok": true}, {"x-test": v});
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null "http://127.0.0.1:$PORT/hdr" && break; i=$((i+1)); sleep 0.1; done
hdr=$(curl -s --max-time 5 -D - -o /dev/null "http://127.0.0.1:$PORT/hdr?x=a%0d%0aX-Injected:%201")
kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
if printf '%s' "$hdr" | grep -qi 'x-injected'; then fail "CRLF in a response header value injected a header"; else pass "CRLF header value dropped, no injection"; fi
