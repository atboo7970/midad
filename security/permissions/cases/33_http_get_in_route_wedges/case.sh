#!/bin/sh
# `http_get` is synchronous and runs inside the request's interpreter slot. While it is in flight the slot is held, the per-request fuel/deadline cannot interrupt a blocking call, and on a one-core box the whole server stops answering: a second request to an unrelated route times out. A route that calls itself deadlocks outright. The client's own timeout is 30 s (midad-net TIMEOUT), so one slow third party stalls the server for up to 30 s per request.
set -u

mkdir -p "$WORK/arena/proj"
cat > "$WORK/arena/proj/main.md" <<MD
---
midad: "0.1"
module: m33
permissions:
  listen: ["127.0.0.1:$PORT"]
  net: ["http://127.0.0.1:$PORT"]
---
\`\`\`route:GET /redir
return respond(200, {"ok": true});
\`\`\`
\`\`\`route:GET /go
let r = http_get("http://127.0.0.1:$PORT/redir");
return respond(200, {"got": r});
\`\`\`
MD
cd "$WORK/arena/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null --max-time 1 "http://127.0.0.1:$PORT/redir" && break; i=$((i+1)); sleep 0.1; done
curl -s --max-time 15 -o /dev/null "http://127.0.0.1:$PORT/go" &
C=$!
sleep 2
after=$(curl -s --max-time 4 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/redir")
kill $C 2>/dev/null; kill -9 $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$after" = "000" ]; then fail "an http_get inside a handler blocks the interpreter slot: every other request stalls (answered '$after')"; else pass "server kept answering ($after)"; fi
