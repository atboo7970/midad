#!/bin/sh
# A normalisation variant of a granted name is a different path: the grant names NFC `café.txt` and the target is NFD, so on a byte-exact filesystem the two are different files and the read is refused. On macOS (normalisation-insensitive) this case would need re-checking; `canonicalize` returns the on-disk name, so the expectation is that it still refuses, but that was not run.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/proj/data" "$ARENA/outside"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'SIBLING' > "$ARENA/proj/data/ok2.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"

# café as NFC in the grant, NFD in the target: different byte strings, different files on Linux
NFC=$(printf 'caf\303\251.txt'); NFD=$(printf 'cafe\314\201.txt')
printf 'NFC_FILE' > "$ARENA/proj/data/$NFC"
printf 'NFD_FILE' > "$ARENA/proj/data/$NFD"
cat > "$ARENA/proj/main.md" <<MD
---
midad: "0.1"
module: m37
permissions:
  fs_read: ["data/$NFC"]
---
\`\`\`exec
print(fs.read("data/$NFD"));
\`\`\`
MD
out=$(cd "$ARENA/proj" && "$MIDAD" run main.md 2>&1)
if printf '%s' "$out" | grep -q NFD_FILE; then fail "an NFD name matched an NFC grant"; else pass "NFC and NFD names are different paths (denied, as on Linux)"; fi
