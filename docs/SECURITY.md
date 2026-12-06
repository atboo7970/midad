# Security: what is checked, and what is not

This file is a record, not a promise. It lists what the code does today, what
was actually run to check it, and what has not been checked at all. midad makes
no claim of being free of vulnerabilities, and nothing here should be read as
one. When something moves from the second list to the first, it moves with the
test that shows it.

## Checked, with the check named

- **Integer arithmetic cannot wrap silently.** `+ - * / %` refuse to overflow in
  the interpreter, the C backend and the JIT; overflow is `R0001: integer
  overflow` or one `midad runtime error: integer overflow` line and exit 1. The
  cost is measured in [../BENCHMARKS.md](../BENCHMARKS.md) (about 11% on the
  `heavy` workload), and `MIDAD_C_UNCHECKED=1` exists for benchmarking only.
- **Capabilities are checked twice.** `fs_read`, `fs_write`, `env`, `net`, `ffi`,
  `ai` and `listen` are checked statically against the literal argument and again
  at run time; a native build bakes the allowed paths into the binary and refuses
  a wildcard grant by name instead of enforcing something weaker.
- **HTML holes escape by default.** `{{ expr }}` escapes `& < > " '`; raw output
  requires `{{! expr }}`, which is visible in the source.
- **A bad request does not take the server down.** A body over the limit answers
  413, a handler that fails answers 500, a full worker pool answers 503, and the
  process keeps serving.
- **A slow client cannot hold a connection forever.** A request whose headers
  have not arrived within 10 s is closed (`header_read_timeout`, overridable with
  `MIDAD_HEADER_TIMEOUT_MS`), and a connection past the ceiling
  (`MIDAD_MAX_CONNECTIONS`, 4096 by default) is answered 503 and closed at once
  rather than queued. Tests: `a_half_sent_request_is_closed_by_the_header_timeout`
  and `past_the_connection_ceiling_the_next_one_gets_503` in
  `crates/midad-cli/tests/serve_limits.rs`.
- **A compiled binary checks the address it fetches, with the interpreter's own
  client.** `midad-net` holds both the rules and the client, so there is one
  `http_get` in the workspace: the interpreter asks it with the program's `net`
  grants, a native build asks it with no grant list at all. `midad_rt_http_get`
  resolves the host, refuses any non-public address before the request, and pins
  the checked address through the resolver, so a second DNS answer cannot swap it
  between the check and the connection. It is stricter than the interpreter,
  because with no permission table it refuses every private address rather than
  the ones the program did not name, and it does not follow a redirect at all.
  Nothing has to be installed on the host: the client is in the binary. Test:
  `a_compiled_binary_refuses_a_private_address` in `four_paths.rs`, and the rules
  and the client in `crates/midad-net/src/lib.rs`.
- **A single file read or write is capped at 16 MiB.** The cap is checked before
  the read and again on what came back, going over it is a named runtime error,
  and the native paths carry the same message. A route that reads a path it did
  not choose cannot take the process down by finding a big file there.
- **A native backend refuses rather than miscompiles.** Anything the C backend
  cannot do exactly (a wildcard permission, a `persist:` program, `upper`/`lower`,
  a `par`-free subset it does not cover) is refused by name at build time. The
  parity suites (`four_paths.rs`, `native_handlers.rs`, `differential.rs`) hold
  every path to the interpreter's bytes.
- **The C runtime's memory is reference counted, and the counting was checked
  under AddressSanitizer.** Two real bugs were found that way and fixed: a
  double free of a parsed body (the autorelease pool owns the first reference)
  and an arena reset in a function the server's fast path never calls, which grew
  memory 230 KB per request.
- **Crypto is pinned to published vectors.** SHA-256 and HMAC-SHA-256 are written
  out on both paths and checked against FIPS 180-4 and RFC 4231 in unit tests and
  in `four_paths.rs`. `hex.decode` refuses bytes that are not UTF-8 instead of
  replacing them, and `random.hex` stops the program when `/dev/urandom` cannot be
  read instead of returning something that only looks random.

## Not checked, or not built

- **No coverage-guided fuzzing.** `fuzz_lite.rs`, `fuzz_mutate.rs` and
  `fuzz_structured.rs` run a deterministic, seeded pass over the parser, checker
  and interpreter on every test run, and a panic fails the test. There is no
  libFuzzer or AFL target, no corpus, and nothing aimed at the JSON reader, the
  HTML template reader, the HTTP request parser or the C runtime.
- **The dependency audit cannot fail the build yet.** A `cargo audit` job runs in
  CI with `continue-on-error: true`, so an advisory in a direct dependency still
  arrives as a green check, and the dependency set has not been reviewed by hand.
  Making that job fail on a direct dependency is the next step.
- **No TLS in the server.** `midad run` speaks plain HTTP; TLS is the proxy's job,
  and the docs say so rather than implying otherwise.
- **No rate limiting.** Per-request logging and request ids exist but are off by
  default (`MIDAD_REQUEST_LOG=1`; method, path without the query, status, ms and
  an id on stderr, `x-request-id` on the response), so a server started without it still
  cannot tell you who sent what. The id is the caller's `x-request-id` only when it is short and made of letters,
  digits, `-`, `_` and `.`. A server built
  today cannot tell you who sent what, which is a security property as much as an
  operational one.
- **No sandbox around FFI.** Once `ffi` is granted, the callee runs with the
  process's full rights, which is what the grant means.
- **No `db:` layer yet**, so no statement about it here. [DATABASE.md](DATABASE.md)
  is the design, including what parameter binding does and does not protect.
- **No memory-safety guarantee for the C backend.** It is C. It is written to
  refuse what it cannot do and it is checked by the parity suites and by ASAN
  during development, but there is no proof, no formal model and no sanitizer run
  in CI.
- **No review by anyone outside this project.**

## The plan, in order

1. A fuzzing target per parser (parser, JSON, templates, HTTP), run locally and
   recorded in this file with the corpus size and the hours.
2. `cargo-audit` in CI, and a written review of the dependency set.
3. Input limits as a first-class thing: header count and size, parameter count,
   URL length, template recursion, with the limits written down and tested.
4. Request logging and request ids, because a server you cannot audit is a server
   you cannot secure.
5. The database layer, with the injection tests [DATABASE.md](DATABASE.md) lists.

Each item lands with the check that shows it, and this file changes in the same
commit.
