# Install, run, and serve a read-only sidecar

The shortest path from a machine with nothing on it to a service answering over
HTTP about a SQLite file that something else wrote.

Four steps, in order.

## 1. Install midad, one command

On a machine with Rust:

    cargo install midad

On a machine without it, take the archive for the platform from the
[release page](https://github.com/midadlang/midad/releases/latest), unpack it, and
put `midad` on your `PATH`:

    tar xzf midad-x86_64-unknown-linux-gnu.tar.gz
    install -m 755 midad ~/.local/bin/midad
    midad --version

Both give the same binary. The archive is the one to use on a server where you
do not want a Rust toolchain, and it is the one that has been through the
release's own install check.

## 2. Make the data source

The point of a sidecar is that the data belongs to something else, so the
example writes its file with Python's standard library rather than from the
midad program:

    python3 make-data.py

That writes `data/orders.db` with four rows. In a real deployment this step is
whatever already owns the data: your application's migrations, a nightly
export, or a database file copied into place.

## 3. Run it

From this directory, because a relative `db:` grant resolves against the
process's working directory rather than the program's:

    midad run .

It prints the port and keeps running. `midad check .` is the step before this
one, and it is what CI should run: it type-checks, lints, and audits the
permissions, including the `db:` grant.

## 4. Prove it answers

    curl -s 127.0.0.1:8801/health
    curl -s 127.0.0.1:8801/orders
    curl -s 127.0.0.1:8801/orders/ada

Expected, in order: `{"ok":true}`, four rows, and the two rows that belong to
`ada`. The second query binds its parameter (`where customer = ?` with the value
passed separately), so the customer name never becomes part of the SQL text.

## What this recipe does not give you

- **The `db:` grant is not a read-only mount.** It names one file, refuses
  `ATTACH`, and refuses a symlink standing at that path. It does not stop the
  program's own SQL from writing. This program never does, and a reviewer can
  check that by reading four `select` statements. If you need the guarantee to
  come from the database rather than the program, give the file to a process
  that cannot write it: a read-only bind mount, or a file owned by another user
  with a read-only mode.
- **No TLS.** `midad run` speaks plain HTTP. Put it behind a reverse proxy, and
  change `listen` to `0.0.0.0:8801` only if the proxy is not on the same host.
- **No authentication.** Every route here is open. Auth belongs in the proxy or
  in front of it, and `examples/signin` is the starting point if you need it in
  the program.
- **No connection pool.** Each request opens the file and closes it again, which
  is cheap for SQLite and honest for a sample. A busy service would keep a
  handle open, and that is a change to this file, not to the language.
- **No migrations.** The schema is whatever the other program made.
