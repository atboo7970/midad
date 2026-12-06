#!/bin/sh
# The interpreter path has a 50M-step fuel and a 2 s per-request budget (a spinning inline route answers 500 'time budget exhausted' after 2.0 s and the server stays healthy). A *named* handler is compiled to native code, which has neither: one request to it spins forever, holding the interpreter slot, and every later request to the server hangs. Confirmed: a second request and an unrelated path both time out while the process burns CPU.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m24
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function spin(req: map): map {
  let i = 0;
  while (true) {
    i = i + 1;
  }
  return respond(200, {"i": i});
}
```
```route:GET /spin spin
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null --max-time 1 "http://127.0.0.1:$PORT/nothing" && break; i=$((i+1)); sleep 0.1; done
curl -s --max-time 6 -o /dev/null "http://127.0.0.1:$PORT/spin" &
C1=$!
sleep 1
after=$(curl -s --max-time 4 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/nothing")
kill $C1 2>/dev/null
kill -9 $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$after" = "000" ]; then fail "a compiled handler with an endless loop wedges the server: no fuel, no time budget"; else pass "compiled handler bounded (server answered $after)"; fi
