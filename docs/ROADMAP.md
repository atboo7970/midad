# Roadmap

What is planned and not built. Nothing here is a promise of a date. Each item says
what exists today, so the gap is visible. Sources: an external review of
`3a45e02` (the language list in its section 11) and the recommendations the
project owner sent after it.

## Language

1. **Generic and typed collections** (`list<number>`, `map<string, number>`).
   Today `at(list, i)` answers `any`, which is the top friction in
   [friction-log.md](friction-log.md). Typed collections would also let the native
   backends accept more programs.
2. **Records.** A map with string keys is the only record type today. A `type`
   block, checked, compiled to a fixed layout. (A `types` fence exists; it does
   not give records a fixed native layout.)
3. **`test` blocks and `midad test`**, so a library ships its tests with its code.
4. **Function values and closures**, for `map`/`filter` helpers and middleware.
5. **Error values with a payload type** (`result<number, string>`); today
   `option` and `result` carry no payload type.
6. **Package versioning**: a lockfile with source URL, version and hash, and
   `midad vendor --update`. Today `midad vendor` records fingerprints only.
7. Formatting control (`pad`, precision), time zones, decimals for money.
8. A debugger story: `--trace` with spans, a step-limit flag.

## Diagnostics

- **Structured diagnostics.** Errors have stable codes (`E0100`, `R0001`, ...)
  and spans and print as text. A machine-readable form (JSON with code, span,
  message, help) for editors and for the LLM loop is not built.

## Safety and resource limits

- **Sandbox.** Permissions are checked statically and at run time; there is no OS
  level sandbox (no seccomp, no namespace, no separate process). `docs/SECURITY.md`
  says what is and is not checked.
- **Resource limits.** Fuel, a wall-clock deadline, call depth, captured output,
  parser nesting and per-operation string and list caps exist. Not built: a
  whole-heap budget, a cap on `read_file` size, caps in the native backends,
  header and connection limits and a slow-read timeout in the server, timeouts
  on blocking builtins.
- **In-process HTTP client** with a custom resolver, replacing `curl`, returning
  status, headers and a typed error. `http_get` still shells out; the address
  check and `-q` are in.
- **Native permission table**: a read-only table emitted at build time and checked
  in the native runtime, so native programs can enforce exact paths at run time
  and, later, directory grants.
- **Server hardening**: done: `nosniff` and `no-referrer` headers by default,
  opt-in request log with ids. Not done: `Content-Security-Policy`, query
  parsing limits (duplicate keys, key and value length, malformed `%`), `HEAD`
  on routes, header size and count limits, a connection cap, a slow-read timeout.
- **Supply chain**: `cargo audit` runs in CI (advisory); a pinned toolchain and
  MSRV, release checksums and signatures, and a plan for `serde_yaml` (archived
  upstream) are not done.

## Verification

- **Parity tests.** `four_paths.rs`, `differential.rs`, `native_handlers.rs` and
  the examples parity script compare the interpreter and the native paths. Not
  built: a single stdlib table (name, arity, types, permission, backends) that
  the checker, the backends and the tests all read, and edge-case inputs (empty
  string, non-UTF-8, `i64::MIN`, NUL, negative index) in every parity suite.
- **Key order** is sorted in the interpreter and in hash order in the C backend
  for `keys()`; specifying and fixing it is open (see [LIMITS.md](LIMITS.md)).
- **AI evaluation benchmark.** [LLM-EVAL.md](LLM-EVAL.md) describes a first
  evaluation; a repeatable benchmark (fixed tasks, several models, pass rate and
  error-code feedback loops, published method and limits) is not built.
- **CI on macOS** runs the suite (advisory); Windows is unsupported and the README
  should say so.
