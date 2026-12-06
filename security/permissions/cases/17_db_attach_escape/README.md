# 17_db_attach_escape

`db: ["data/app.db"]` grants a path, but `db.exec` runs arbitrary SQL, and SQLite's ATTACH DATABASE creates and writes any file the process can reach. Confirmed: /tmp/.../outside/evil.db is created and written while the grant names data/app.db. The same SQL can read another SQLite file.
