#!/bin/sh
# A 2 MB body is refused with 413 and the server keeps answering.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m20
permissions:
  listen: ["127.0.0.1:PORT"]
---
```route:POST /post
return respond(200, {"len": get(req, "body_len")});
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null -X POST "http://127.0.0.1:$PORT/post" && break; i=$((i+1)); sleep 0.1; done
head -c 2000000 /dev/zero | tr '\0' 'a' > "$WORK/big"
code=$(curl -s --max-time 20 -X POST --data-binary @"$WORK/big" -H 'content-type: application/json' -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/post")
alive=$(curl -s --max-time 3 -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$PORT/post")
kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$code" = "413" ] && [ "$alive" = "200" ]; then pass "2 MB body refused with 413, server still serving"; else fail "big body: code=$code alive=$alive"; fi
