#!/bin/sh
# A directory grant is resolved at check time. If the granted directory is (or becomes) a symlink, the grant covers wherever it points: `data2/**` with `data2 -> /etc` reads /etc/passwd. The interpreter defends the last path component but not the granted directory itself.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

ln -s /etc "$ARENA/proj/data2"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m10
permissions:
  fs_read: ["data2/**"]
---
```exec
print(substr(unwrap_or(read_file("data2/passwd"), "none"), 0, 8));
```
MD
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if grep -q 'root:x:0' "$WORK/out"; then fail "a directory grant whose directory is a symlink covers the target tree";
else pass "refused"; fi
