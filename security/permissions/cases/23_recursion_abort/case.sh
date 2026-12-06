#!/bin/sh
# Unbounded midad recursion is not counted: the interpreter overflows the OS stack and the process aborts (`stack overflow, aborting`, SIGABRT). `midad check` says ok, and the sandbox that the website playground uses has an 800-frame cap the real runtime does not. Behind a route this is a remote kill: one unauthenticated request aborts the process, the listener dies with it, and no fuel or time budget can interrupt a stack overflow. Measured on the debug build: 200 frames fine, 400 abort.
set -u

mkdir -p "$WORK/arena/proj"
cat > "$WORK/arena/proj/main.md" <<'MD'
---
midad: "0.1"
module: m23
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function f(n: number): number {
  return f(n + 1);
}
```
```exec
print(f(1));
```
MD
sed -i "s/PORT/$PORT/" "$WORK/arena/proj/main.md"
cd "$WORK/arena/proj"
check=$("$MIDAD" check main.md 2>&1)
"$MIDAD" run main.md >"$WORK/out" 2>&1; rc=$?
exec_verdict="clean"
[ $rc -ge 128 ] && exec_verdict="abort(rc=$rc)"

# the same shape behind a route: one request to a running server
cat > srv.md <<MD
---
midad: "0.1"
module: m23srv
permissions:
  listen: ["127.0.0.1:$PORT"]
---
\`\`\`fn
function boom(req: map): map {
  return boom(req);
}
\`\`\`
\`\`\`route:GET /boom
return boom(req);
\`\`\`
MD
"$MIDAD" run srv.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null --max-time 1 "http://127.0.0.1:$PORT/boom" && break; i=$((i+1)); sleep 0.1; done
sleep 0.5
if kill -0 $SRV 2>/dev/null; then srv_verdict="survived"; else srv_verdict="server died"; fi
kill -9 $SRV 2>/dev/null; wait $SRV 2>/dev/null
printf 'check: %s | exec: %s | route: %s\n' "$(printf '%s' "$check" | head -1)" "$exec_verdict" "$srv_verdict"
if [ "$srv_verdict" = "server died" ] || [ "$exec_verdict" != "clean" ]; then
  fail "unbounded recursion aborts the process ($exec_verdict, $srv_verdict) instead of a midad error"
else pass "recursion reported as an error"; fi
