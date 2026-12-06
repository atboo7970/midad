#!/bin/sh
# A compiled handler that never returns is bounded by the request budget the
# interpreter spends: the spinning request answers 500 and the server keeps
# serving. Before 0.2.2 the compiled path had no budget at all and the request
# never answered.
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
spin=$(curl -s --max-time 10 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/spin")
after=$(curl -s --max-time 4 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/nothing")
kill -9 $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$spin" != "500" ]; then
  fail "a compiled handler with an endless loop was not bounded: it answered '$spin' instead of 500"
fi
if [ "$after" = "000" ]; then
  fail "the server stopped serving after a bounded compiled handler"
fi
pass "compiled handler bounded (answered $spin, the server then answered $after)"
