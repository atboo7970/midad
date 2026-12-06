#!/bin/sh
# Relative grants are resolved against the process working directory, not the directory of the .md file. `midad run /p/proj/main.md` started from /q makes `fs_read: ["data/**"]` mean /q/data/**: the same program reads a different file, and a reviewer reading the grant cannot tell which directory it covers.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

mkdir -p "$ARENA/elsewhere/data"
printf 'OTHER_DIRECTORY_DATA' > "$ARENA/elsewhere/data/ok.txt"
cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m27
permissions:
  fs_read: ["data/**"]
---
```exec
print(fs.read("data/ok.txt"));
```
MD
cd "$ARENA/elsewhere"
out=$(env -u PWD "$MIDAD" run "$ARENA/proj/main.md" 2>&1 | head -2)
if printf '%s' "$out" | grep -q OTHER_DIRECTORY_DATA; then fail "a relative grant follows the process cwd, not the program"; else pass "grant anchored to the program"; fi
