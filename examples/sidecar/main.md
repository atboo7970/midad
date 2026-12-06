---
midad: "0.1"
module: sidecar
permissions:
  listen: ["127.0.0.1:8801"]
  db: ["./data/orders.db"]
---

# A read-only sidecar over a SQLite file

The database is not this program's. Something else wrote `data/orders.db`, and
this program only ever reads it: every statement below is a `select`, and there
is no `insert`, `update` or `delete` anywhere in the file. That is the whole
point of a sidecar: the service that owns the data keeps writing it, and this
one answers questions about it over HTTP.

`db: ["./data/orders.db"]` names one file. The program can open that file and no
other, `ATTACH` is refused, and a symlink standing at that path is refused too.
What the grant does not do is decide which SQL verbs run: it is not a read-only
mount, so the read-only part is this program's own discipline. A sidecar that
must not write needs its statements read, or a database user without write
rights, which SQLite does not have per-connection the way a server does.

Run it from this directory (`midad run .`), then:

    curl -s 127.0.0.1:8801/health
    curl -s 127.0.0.1:8801/orders
    curl -s 127.0.0.1:8801/orders/ada

```fn
function open(): number {
  return db.open("./data/orders.db");
}

function orders(): list {
  let conn = open();
  let rows = db.query(conn, "select id, customer, total_cents from orders order by id", []);
  db.close(conn);
  return rows;
}

function orders_of(who: string): list {
  let conn = open();
  let rows = db.query(conn, "select id, total_cents from orders where customer = ? order by id", [who]);
  db.close(conn);
  return rows;
}
```

```route:GET /health
return respond(200, {"ok": true});
```

```route:GET /orders
return respond(200, orders());
```

```route:GET /orders/:customer
let who = get(get(req, "params"), "customer");
return respond(200, orders_of(who));
```
