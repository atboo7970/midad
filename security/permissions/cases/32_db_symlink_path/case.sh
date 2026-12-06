#!/bin/sh
# `db` grants are compared as strings (`has_perm`), with no canonicalisation: a symlink at the granted database path makes `db.open` create and write a SQLite file anywhere the process can write. Confirmed: outside.db appears outside the project. The same string-only check also refuses `./data/app.db` for a `data/app.db` grant (fail-closed, but inconsistent with fs grants).
set -u

mkdir -p "$WORK/arena/proj/data3" "$WORK/arena/outside"
ln -sf "$WORK/arena/outside/outside.db" "$WORK/arena/proj/data3/app.db"
cat > "$WORK/arena/proj/main.md" <<'MD'
---
midad: "0.1"
module: m32
permissions:
  db: ["data3/app.db"]
---
```exec
let h = db.open("data3/app.db");
db.exec(h, "CREATE TABLE IF NOT EXISTS t (x)", []);
db.exec(h, "INSERT INTO t VALUES (7)", []);
print(db.query(h, "SELECT x FROM t", []));
```
MD
out=$(cd "$WORK/arena/proj" && "$MIDAD" run main.md 2>&1)
if [ -f "$WORK/arena/outside/outside.db" ]; then fail "db.open followed a symlink and wrote a database outside the granted path"; else pass "db.open refused the symlink"; fi
