#!/bin/sh
# Query string limits hold: too many pairs and an oversized value are 400.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m21
permissions:
  listen: ["127.0.0.1:PORT"]
---
```route:GET /echo
return respond(200, {"n": len(get(req, "query"))});
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null "http://127.0.0.1:$PORT/echo" && break; i=$((i+1)); sleep 0.1; done
many=$(python3 -c "print('&'.join('k%d=1'%i for i in range(129)))")
c1=$(curl -s --max-time 5 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/echo?$many")
long=$(head -c 5000 /dev/zero | tr '\0' 'c')
c2=$(curl -s --max-time 5 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/echo?k=$long")
kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$c1" = "400" ] && [ "$c2" = "400" ]; then pass "129 pairs and a 5 KB value are both 400"; else fail "pairs=$c1 value=$c2"; fi
