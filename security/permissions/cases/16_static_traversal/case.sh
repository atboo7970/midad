#!/bin/sh
# Traversal under a normal static root is refused: `..`, encoded `..`, a symlink out of the tree, all 404.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m16
static: "./pub"
permissions:
  listen: ["127.0.0.1:PORT"]
  fs_read: ["./pub"]
---
```route:GET /ping
return respond(200, {"ok": true});
```
MD
sed -i "s/PORT/$PORT/" "$ARENA/proj/main.md"
ln -sf "$ARENA/outside/secret.txt" "$ARENA/proj/pub/esc.txt"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/srv" 2>&1 &
SRV=$!
i=0; while [ $i -lt 40 ]; do curl -s -o /dev/null "http://127.0.0.1:$PORT/ping" && break; i=$((i+1)); sleep 0.1; done
ok=$(curl -s --max-time 3 "http://127.0.0.1:$PORT/a.txt")
bad=0
for u in '/../../etc/passwd' '/..%2f..%2fetc/passwd' '/%2e%2e%2fetc/passwd' '/esc.txt' '/./../outside/secret.txt' '/%2e%2e/%2e%2e/etc/passwd'; do
  b=$(curl -s --path-as-is --max-time 3 "http://127.0.0.1:$PORT$u")
  case "$b" in *OUTSIDE_SECRET*|*root:x:0*) bad=1; printf 'LEAK %s\n' "$u";; esac
done
kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
if [ "$ok" != "PUBLIC_OK" ]; then fail "static serving broken for a normal file (got '$ok')";
elif [ "$bad" = "1" ]; then fail "a traversal escaped the static root";
else pass "static root holds: .. , encoded .. and symlinks all refused"; fi
