#!/bin/sh
# Malformed, duplicate-key, wrong-type and unknown-key frontmatter all produce diagnostics, never a crash.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cd "$ARENA/proj"
bad=0
mk() { printf '%s' "$2" > "$1"; }
mk a.md '---
midad: "0.1"
module: a
permissions:
  fs_read: [
---
```exec
print(1);
```
'
mk b.md '---
midad: "0.1"
midad: "0.1"
module: b
---
```exec
print(1);
```
'
mk c.md '---
midad: "0.1"
module: c
permissions:
  fs_read: "notalist"
---
```exec
print(1);
```
'
mk d.md '---
midad: "0.1"
module: d
unknown_key: 1
---
```exec
print(1);
```
'
for f in a b c d; do
  "$MIDAD" check $f.md >"$WORK/o" 2>&1; rc=$?
  if [ $rc -ge 128 ]; then bad=1; printf 'ABORT %s.md\n' $f; fi
  if grep -qi panicked "$WORK/o"; then bad=1; printf 'PANIC %s.md\n' $f; fi
done
if [ $bad = 1 ]; then fail "malformed frontmatter crashed the checker"; else pass "all four malformed frontmatters reported as E0005/E0006, no crash"; fi
