# Persistence beyond a JSON file: the SQLite design

Status: design only, nothing built. Sprint 2 item 5. The owner decides whether
to build it, and in what order. The ORM question is answered in section 8.

## 1. What exists today

`persist:` in the frontmatter names one file. The `state` block is loaded from
it at startup and written back after every request or command, as JSON, with a
write-then-rename so a crash cannot leave a half-written file. The checker
refuses `persist:` without both `fs_read` and `fs_write` on that path (E0304),
and a native build bakes those permissions into the binary.

That is enough for one process writing one document of state. It stops being
enough as soon as there is more than one collection, a query that is not "the
whole file", or a write that must not interleave with another.

## 2. What SQLite would add

- Several tables instead of one document, with indexes, so a lookup does not
  read everything.
- One statement that changes several rows atomically (a transaction), instead
  of a whole-file rewrite.
- Concurrent readers while one writer works (WAL), which is what a server with
  more than one request at a time needs.
- A file format that survives schema changes with a migration, rather than a
  JSON document whose shape is whatever the program happened to write.

## 3. Shape of the surface

Two candidates, and the owner picks one.

**A. `persist:` grows a scheme.** `persist: "sqlite://app.db"` keeps today's
meaning: the `state` block is still the program's state, stored in a SQLite
database instead of a JSON file. Nothing else in the language changes, and an
existing program switches by editing one line. Tables, queries and transactions
then need a library (`lib/midad-db`), because a `state` block is a map of
values, not a schema.

**B. A `db` builtin.** `db.open(path)`, `db.exec(...)`, `db.query(...)`,
`db.tx(...)`, with SQL strings. More surface in the language, no library
required for a two-table app, and a much larger thing to specify: a connection
handle is a value type the language does not have, and every backend has to
carry it.

My recommendation is A first and B only if a real program needs it: A is a
storage backend for a feature that already exists, while B is new language
surface that has to be specified, checked, and implemented three times.

## 4. Parameterized queries only

Every statement that takes a value from the program takes it as a parameter,
never by interpolating into the SQL text:

```
let rows = db.query("select id, title from links where owner = ?", [owner]);
```

Reasons, in order: string-interpolated SQL is the classic injection hole, and
a language that made it easy would be handing that to its users; parameters let
SQLite cache the statement, which is also faster; and a typed parameter list is
something the checker can look at, where a concatenated string is opaque.

The one thing this forbids is dynamic table or column names, which SQLite also
refuses to parameterize. The answer is a closed set the program names in code
(`order_by` values from a fixed list), not a string from a request.

## 5. Transactions

`db.tx` takes a function and runs it inside `begin` / `commit`, rolling back if
the function returns an `Err` or raises:

```
let r = db.tx(function (t: any): result {
  t.exec("insert into links (url) values (?)", [url]);
  t.exec("insert into log (what) values (?)", ["added"]);
  return Ok(1);
});
```

Two rules worth stating up front because they are cheap now and expensive
later: a transaction handle is only valid inside its own function (the checker
can see it, the native backends can enforce it by construction), and a
transaction is not nested by default. Nested `db.tx` inside `db.tx` saves to a
savepoint, or is refused; refusing is simpler and can be relaxed later.

## 6. Each backend

**Interpreter (Rust).** `rusqlite` with the `bundled` feature, one connection
per program, opened at startup. The `persist:` code path in `runtime.rs` gains a
SQLite arm next to the JSON one.

**C backend.** Two options: compile the SQLite amalgamation into the runtime
`midad-rt` exposes, or `dlopen("libsqlite3.so")` at startup and refuse to run if
it is missing. The first is one static binary that always works and grows by
roughly the size of SQLite; the second keeps the binary small and makes the
deployment depend on the system library. That size has to be measured on the
static build before choosing: today's static musl binary is 3.5 MB, and the
number after adding SQLite is the deciding fact, not an estimate.

**Cranelift backend.** It links the same `midad-rt` static library as the C
backend, so it gets the same helpers and the same decision. A connection is a
handle, which the Cranelift subset does not have: a native build would carry it
as an `i64` block pointer, the way it carries lists and maps, and the helpers
would be plain `extern "C"` functions.

**Refusal rule.** A build without SQLite in it must refuse `persist:
"sqlite://…"` by name, the way a native build refuses anything outside its
subset, rather than writing JSON into a file named `.db`.

## 7. Permissions and concurrency

- A new permission: `db: ["app.db"]`, default deny, checked like `fs_read` and
  baked into a native binary. `persist: "sqlite://app.db"` would require it, the
  same way the JSON path requires `fs_read` and `fs_write` (E0304 grows a case).
- One connection per program in the interpreter, and a pool of one per worker
  if `par` or the server ever runs handlers concurrently. WAL mode on open, so
  a reader does not block the writer.
- A write outside a transaction is its own transaction, which is SQLite's own
  rule and the least surprising one.

## 8. Sequencing, and the ORM question

The owner asked whether to build a separate ORM for midad, in parallel or after
the language. The answer is no full ORM now, and this is the order:

1. **SQLite as the storage backend** (this document). Nothing ORM-shaped can be
   built before there is a database to talk to.
2. **A thin `lib/midad-db`**: a query builder and migrations, written in midad,
   over the builtin. Parameterized queries, `insert`/`select`/`update`/`delete`
   built from a table name and a map, migrations as ordered functions the
   library records in a `_midad_migrations` table. No schema mapping, no
   identity map, no lazy loading: rows come back as maps of strings to values.
3. **An ORM**, and only after **user-defined types** exist. This is the real
   prerequisite, and it is a language gap rather than an effort problem: today
   there are no user types, and a collection's elements are `any`, so a row has
   nowhere to land except a map the program indexes by string. An ORM without
   typed rows is a string-keyed map with extra steps, and it would have to be
   rewritten the day user types land. After user types, an ORM is a library
   over `lib/midad-db`, not a change to the language.

Only the design runs in parallel with Sprint 2. Building any of the three is
the owner's decision.

## 9. Decisions

The owner delegated these five to me with the instruction to take my best
recommendation and write it down. They are decisions, not open questions, and
any of them can be reversed before anything is built; each says what would
change it. Nothing here is built.

**1. The surface is A: `persist: "sqlite://app.db"`.** The `state` block keeps
its meaning and its one-line switch; tables, queries and transactions arrive as
a library (`lib/midad-db`), not as new language surface. A `db` builtin would
need a connection value type in the language, a checker rule for it, and three
implementations, to buy a two-table app something the library can give it.
Revisit if a real program needs SQL that a query builder cannot express, or if
`lib/midad-db` grows into a language-shaped thing.

**2. Static binary: the bundled amalgamation, with a measured ceiling.** One
static binary that always works is the promise the small-binary work already
makes; `dlopen` would trade that for a deployment that can fail on a machine
without libsqlite3. The cost is real and unknown until measured: today's static
musl build is 3.5 MB. The rule I am recording, so the decision is not a matter
of taste later: measure the amalgamation build; if the static binary grows past
7 MB (double today), take `dlopen` for the C and Cranelift backends and keep the
bundled build behind a `--static` flag. A build without SQLite refuses
`persist: "sqlite://…"` by name.

**3. Migrations are code, in `lib/midad-db`.** An ordered list of named
functions the library runs once each and records in `_midad_migrations`. The
runtime itself never applies a migration, so a program's schema changes only
where the program says so. SQL files would need a file-format decision, a
permission for reading them, and a rule for what happens when one fails
half-way; a function is already the language's own unit of ordered work.

**4. One connection per program, including the server.** WAL mode on open, so a
reader does not block the writer, and SQLite's own locking is the concurrency
control. A pool would need a decision about how many, and a request that holds
a connection across a suspended call is a deadlock waiting to happen. Revisit
when a measured workload shows contention, not before.

**5. A transaction does not nest.** A `db.tx` inside a `db.tx` is refused by the
library with a message naming the outer call. Savepoints are the escape hatch
if a real program needs one, and they can be added without changing what a
program that does not nest already does. Refusing now is the choice that cannot
silently produce half-committed data.

**What the owner still decides:** whether to build any of it, and when. This
document is the design and these are its decisions; the code is his call.
