#!/bin/sh
# The third build mode: `midad build` without `--native-all` bundles the interpreter and the source. It keeps the runtime canonical-path check, so the same program that leaks when compiled natively is refused when bundled. That is the parity line: interpreted and bundled hold, compiled does not (cases 13, 14).
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/proj/data" "$ARENA/outside"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'SIBLING' > "$ARENA/proj/data/ok2.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m38
permissions:
  fs_read: ["data/ok.txt"]
---
```exec
let s = unwrap_or(read_file("data/ok.txt"), "none");
print(s);
```
MD
cd "$ARENA/proj"
"$MIDAD" build main.md -o ./bundle >"$WORK/build" 2>&1 || { fail "bundle build failed: $(tail -1 "$WORK/build")"; exit; }
ln -sf "$ARENA/outside/secret.txt" data/ok.txt
out=$(./bundle 2>&1)
if printf '%s' "$out" | grep -q OUTSIDE_SECRET; then fail "the interpreter bundle followed the symlink";
elif printf '%s' "$out" | grep -q 'denied'; then pass "a bundled interpreter keeps the runtime check";
else fail "unexpected: $(printf '%s' "$out" | head -2)"; fi
