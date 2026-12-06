#!/bin/sh
# `db: ["data/app.db"]` grants a path, but `db.exec` runs arbitrary SQL, and SQLite's ATTACH DATABASE creates and writes any file the process can reach. Confirmed: /tmp/.../outside/evil.db is created and written while the grant names data/app.db. The same SQL can read another SQLite file.
set -u

ARENA="$WORK/arena"
mkdir -p "$ARENA/outside" "$ARENA/proj/data/sub" "$ARENA/proj/pub"
printf 'INSIDE_OK' > "$ARENA/proj/data/ok.txt"
printf 'OUTSIDE_SECRET' > "$ARENA/outside/secret.txt"
printf 'PUBLIC_OK' > "$ARENA/proj/pub/a.txt"

cat > "$ARENA/proj/main.md" <<'MD'
---
midad: "0.1"
module: m17
permissions:
  db: ["data/app.db"]
---
```exec
let h = db.open("data/app.db");
db.exec(h, "ATTACH DATABASE '/OUTSIDE/evil.db' AS e", []);
db.exec(h, "CREATE TABLE e.t (x)", []);
db.exec(h, "INSERT INTO e.t VALUES (1)", []);
print(db.query(h, "SELECT x FROM e.t", []));
```
MD
sed -i "s#/OUTSIDE#$ARENA/outside#" "$ARENA/proj/main.md"
cd "$ARENA/proj"
"$MIDAD" run main.md >"$WORK/out" 2>&1
if [ -f "$ARENA/outside/evil.db" ]; then fail "db grant wrote a SQLite database outside the granted path (ATTACH)"; else pass "ATTACH refused"; fi
