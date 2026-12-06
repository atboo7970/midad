# 32_db_symlink_path

`db` grants are compared as strings (`has_perm`), with no canonicalisation: a symlink at the granted database path makes `db.open` create and write a SQLite file anywhere the process can write. Confirmed: outside.db appears outside the project. The same string-only check also refuses `./data/app.db` for a `data/app.db` grant (fail-closed, but inconsistent with fs grants).
