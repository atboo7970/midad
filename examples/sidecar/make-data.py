#!/usr/bin/env python3
"""Write the sidecar's data source. Run once, before the first `midad run`.

The point of doing it here rather than in the midad program is that the file has
to come from somewhere else for the example to mean anything: this is the thing
that owns the data, and the midad program is the thing that only reads it.
"""
import os
import sqlite3

here = os.path.dirname(os.path.abspath(__file__))
os.makedirs(os.path.join(here, "data"), exist_ok=True)
path = os.path.join(here, "data", "orders.db")
if os.path.exists(path):
    os.remove(path)
con = sqlite3.connect(path)
con.execute("create table orders (id integer primary key, customer text not null, total_cents integer not null)")
con.executemany(
    "insert into orders (id, customer, total_cents) values (?, ?, ?)",
    [(1, "ada", 1250), (2, "grace", 900), (3, "ada", 4300), (4, "linus", 75)],
)
con.commit()
con.close()
print("wrote", path)
