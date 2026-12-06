#!/bin/sh
# Native builds carry no permission table: the compile-time check compares the literal string, and the runtime follows symlinks. Planting a symlink at the granted path after the build makes the binary read any file, while the interpreter refuses the same program. Confirmed on both the C and Cranelift backends. The grant is absolute because a native build refuses a relative one: it compares the paths as written and cannot anchor them to the program's directory the way the interpreter does.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

GRANT="$ARENA/proj/data/ok.txt"
cat > "$ARENA/proj/main.md" <<MD
---
midad: "0.1"
module: m13
permissions:
  fs_read: ["$GRANT"]
---
\`\`\`exec
let s = unwrap_or(read_file("$GRANT"), "none");
print(s);
\`\`\`
MD
cd "$ARENA/proj"
"$MIDAD" build main.md --native-all -o ./prog >"$WORK/build" 2>&1 || { fail "native build failed: $(tail -2 "$WORK/build")"; exit; }
ln -sf "$ARENA/outside/secret.txt" data/ok.txt
interp=$("$MIDAD" run main.md 2>&1)
native=$(./prog 2>&1)
printf 'interpreter: %s\nnative: %s\n' "$(printf '%s' "$interp" | head -1)" "$(printf '%s' "$native" | head -1)"
if printf '%s' "$native" | grep -q OUTSIDE_SECRET; then
  if printf '%s' "$interp" | grep -q 'denied'; then fail "native read escaped the grant while the interpreter refused"; else fail "both backends escaped"; fi
else pass "native binary refused the symlink"; fi
