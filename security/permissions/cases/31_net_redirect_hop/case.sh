#!/bin/sh
# http_get follows up to three redirects and re-checks the net grant on every hop: a granted host that answers 302 to 169.254.169.254 is refused with R0001 instead of being contacted. A compiled binary refuses every private address outright, since it has no grant list.
set -u

mkdir -p "$WORK/arena"
cat > "$WORK/redir.py" <<'PY'
import socket, threading, time
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(__import__("os").environ["PORT"]))); s.listen(5)
def serve():
    while True:
        c, _ = s.accept(); c.recv(65536)
        c.sendall(b"HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        c.close()
threading.Thread(target=serve, daemon=True).start(); time.sleep(20)
PY
python3 "$WORK/redir.py" & RP=$!
sleep 0.7
cat > "$WORK/arena/main.md" <<MD
---
midad: "0.1"
module: m31
permissions:
  net: ["http://127.0.0.1:$PORT"]
---
\`\`\`exec
let r = http_get("http://127.0.0.1:$PORT/x");
print(r);
\`\`\`
MD
out=$(cd "$WORK/arena" && timeout 20 "$MIDAD" run main.md 2>&1)
kill $RP 2>/dev/null
if printf '%s' "$out" | grep -q 'denied'; then pass "a redirect to an ungranted link-local address is re-checked and refused";
elif printf '%s' "$out" | grep -q '169.254'; then fail "the redirect target was contacted";
else fail "unexpected: $(printf '%s' "$out" | head -2)"; fi
