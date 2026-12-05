# Ready for a first real project?

The short answer, before the detail:

- **Ready today:** a JSON API or a server-rendered site over one JSON document,
  one writer, no per-user secrets.
- **Not ready:** anything with user accounts and passwords, or with a database
  that is more than one document.

The rest of this file says what works, what does not, and what each missing
piece would cost. Everything here was checked against the source, not recalled.
[LIMITS.md](LIMITS.md) is the long list of small limits; this file is the one
page about shipping a project.

## 1. What a real project gets today

Verified in the tree at the time of writing.

- **HTTP.** `route:METHOD /path handler` blocks; the request map carries
  `method`, `path`, `params`, `query`, `headers`, `body` and `raw`. `respond(status, body, headers)`
  sets extra response headers, `respond_html(status, body)` sends HTML, and a
  handler that fails answers 500 instead of taking the server down. Bodies over
  the limit get 413.
- **Routing cost.** Named route handlers can be compiled to C and called through
  the request arena. On the 4-key route a compiled handler is faster than the Go
  server doing the same thing (117 us against 129 us per request) and on the full
  route it is 1.48x faster than Go, 1.83x faster than Node. Numbers and method in
  [../BENCHMARKS.md](../BENCHMARKS.md).
- **HTML.** `html:NAME` blocks: indentation is the nesting, `{{ expr }}` escapes,
  `{{! expr }}` does not, `if`/`else` and `for` work inside a template, and all
  backends render the same bytes.
- **Static files.** `static: "./dir"` serves a directory for every path no route
  matched.
- **Multi-file projects.** `imports:` plus `module:` names, `midad.toml` for the
  entry, permissions per file that never flow into an import.
- **Time.** `time.now()` (epoch milliseconds), `time.iso`, `time.date`,
  `time.parse`, `time.add_days`. UTC only, no local time zones.
- **JSON.** `json.parse`, `json.stringify`, `json.at`, `json_get`.
- **Persistence.** `persist:` names one file; the `state` block is loaded at
  startup and written back after every request with write-then-rename.
- **Integer safety.** Checked arithmetic in every backend; overflow is a clean
  error, never a wrong number.
- **Deployment.** One static binary (3.5 MB musl), no runtime to install. Plain
  HTTP on the socket; put a proxy in front for TLS. [vps-deploy.md](vps-deploy.md)
  has the steps.
- **Concurrency.** `MIDAD_WORKERS` runs that many interpreter instances, each
  behind its own mutex. A request that finds every instance busy gets 503; a slow
  handler is moved to the blocking pool so the server keeps accepting.

## 2. What a site with a database and auth needs

| Need | Today | Gap |
| --- | --- | --- |
| Random tokens (sessions, CSRF, reset links) | Nothing. No random, uuid or crypto builtin, and `native:` FFI takes at most three scalar arguments with no buffers, so libsodium or getrandom cannot be called either | **Blocking** |
| Password hashing (argon2, bcrypt, pbkdf2) | Nothing, same reason: no hash builtin and no way to pass a buffer through FFI | **Blocking** |
| Sessions and cookies | Plumbing only: headers are readable on the request and settable through `respond(status, body, headers)`, so `Set-Cookie` works. No helper, and it needs the two rows above first | Small once the two above exist |
| A database | `persist:` is a single JSON document, rewritten whole after every request. No tables, indexes, queries, transactions or migrations. SQLite is design only ([SQLITE.md](SQLITE.md)) and needs an owner decision | **Large** |
| Concurrent writers | Each worker holds its own copy of the document in memory, so two workers writing at once lose updates. Today: one writer, or `MIDAD_WORKERS=1` | Follows the database |
| Records | No structs, records or enums; a map with string keys is the only record. Lists are untyped, so `at(list, i)` needs `int()`/`str()` before it is arithmetic | Friction, not a wall |
| Templates | No partials, includes or layout inheritance: every page is one full template. No whitespace control | Friction |
| Request logs and request ids | Nothing is logged per request; the server prints one line at startup. `time.now()` lets you log by hand | Small |
| Metrics and health | Health is a route you write; there is no metrics surface | Small |
| Email (signup verification, password reset) | `http_get` is the only HTTP client: no POST, no SMTP. A reset email cannot be sent from the app | Small to medium |
| Schema changes | No migrations; the JSON shape is whatever the program wrote | Follows the database |
| Tests | No test framework in the language: `midad check`, `midad fmt` and running the program. The parity suites are Rust-side, inside this repo | Friction |
| TLS | Not in the server; terminate at a proxy | None, by design |

## 3. Two project shapes

**Ready today.** A single-tenant JSON API or server-rendered site whose state
fits one JSON document, with one writer and no user passwords: an internal tool,
a dashboard over a file, a form collector, a small public site with a database
of one table.

**Not ready.** Multi-user accounts with passwords, anything that queries across
several collections, anything with two writers at once, and anything that has to
send email to a user. That is most "real first projects", which is why the answer
to "when" is not "now".

## 4. What it would take

Estimates, not measurements. Each one assumes the existing discipline: the
feature lands in the interpreter and the C backend together with a parity test,
`midad check` and `clippy -D warnings` clean, and the docs updated in the same
sprint. The unit of work is the same one `time.*` and `json.*` used.

| Work | Estimate | Why |
| --- | --- | --- |
| `random.bytes(n)`, `crypto.sha256`, `crypto.hmac_sha256`, `hex.encode`/`decode` | 2-4 days | Four builtins, each in the interpreter and the C backend, plus parity tests. This is the piece that unblocks sessions |
| Cookie and session helpers in `lib/midad-web` | 1-2 days | Parse `Cookie`, set `Set-Cookie`, sign and verify a session id, expiry through `time.now()` |
| Password hashing | 1-3 days | PBKDF2-HMAC-SHA256 written over the new builtins is correct and slow; a dedicated builtin is faster to use and faster to run |
| Request logging and request ids | 1 day | One middleware point in the server, one env var for the format |
| `http_post` for a mail provider | 1-2 days | Same shape as `http_get`, with a body and a content type |
| SQLite | 1-3 weeks | Either buffer support in `native:` FFI plus a connection pool that is safe across workers, or a dedicated builtin API. Transactions, WAL, migrations, and a decision the owner has to make first ([SQLITE.md](SQLITE.md)) |

So: **a site with real accounts over a JSON document is about one week of work**
(rows 1-4 above, roughly 5-10 working days). **A site with a real database is
two to four more weeks on top**, and starts with a decision, not code.

The uncertainty is real and it is mostly in two places: every builtin is written
twice and checked against a parity suite, so a builtin that looks like half a day
is often a day and a half; and SQLite is a design question before it is an
implementation question, so its upper bound is soft. The lower bounds assume
nothing unexpected in the C runtime, which has been the source of every hard bug
in this project so far (the reference-counting double free, the arena reset in
the wrong function).
