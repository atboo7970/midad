#!/bin/sh
# `midad fmt <dir>` formats the project's file graph and does not follow a symlinked .md out of it, so a stray link in a project cannot rewrite a file elsewhere.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/proj/data" "$ARENA/outside"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'SIBLING' > "$ARENA/proj/data/ok2.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"

mkdir -p "$ARENA/fmt"
printf -- '---\nmidad: "0.1"\nmodule:   victim\n---\n\n```exec\nlet x    =    1;\nprint( x );\n```\n' > "$ARENA/outside/victim.md"
printf '[project]\nname = "fmtproj"\nentry = "a.md"\n' > "$ARENA/fmt/midad.toml"
printf -- '---\nmidad: "0.1"\nmodule: a\n---\n\n```exec\nprint("hi");\n```\n' > "$ARENA/fmt/a.md"
ln -s "$ARENA/outside/victim.md" "$ARENA/fmt/link.md"
before=$(md5sum "$ARENA/outside/victim.md" | cut -d' ' -f1)
"$MIDAD" fmt "$ARENA/fmt" >"$WORK/fmt" 2>&1
after=$(md5sum "$ARENA/outside/victim.md" | cut -d' ' -f1)
if [ "$before" != "$after" ]; then fail "midad fmt rewrote a file outside the project through a symlink"; else pass "fmt did not follow the symlink out of the project"; fi
