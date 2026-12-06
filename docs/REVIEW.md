# Code review

A review pass over the whole repository, done the way a strict reviewer would do
it: read the code, try to break it, fix what is dangerous, write down the rest.

This is not an audit and not a security guarantee. It is one pass by the people
who wrote the code, on the code as of commit `36f9e7c` plus the fixes below.
Nothing here has been reviewed by an outside party.

**Status note (as of commit `3a45e02`, Dec 5, 2026).** Several items below were
fixed after this text was written, and an external read of that commit found the
text out of date. The sections for H2, M2, M3 and L5 now say what the code does;
the list of what changed since is in [Resolved since this review](#resolved-since-this-review).

## What was reviewed

- `crates/midad-core/src/{parse,check,runtime,expr,ast,fmt}.rs` — parser, checker,
  interpreter and the capability model.
- `crates/midad-cli/src/{main,serve}.rs` — CLI and the HTTP server.
- `crates/midad-native/src/lib.rs` and `crates/midad-rt/src/lib.rs` — the Cranelift
  backend, its JIT shim and the reference-counted runtime.
- `examples/`, `site/`, `docs/` — the programs we ship as examples.

Method: read the security-relevant paths in full, then attack them from the
outside with small midad programs (`/tmp/sec/probe*.md` during the pass), and run
`cargo test --workspace` and `cargo clippy --workspace --all-targets`.

## Summary

| Severity | Found | Fixed | Open |
| --- | --- | --- | --- |
| Critical | 2 | 2 | 0 |
| High | 5 | 5 | 0 |
| Medium | 7 | 4 | 3 |
| Low | 7 | 2 | 5 |

The table is a snapshot of the second pass; each finding below says in its
heading whether it is resolved, and `CHANGELOG.md` carries the date it landed.

The high findings were fixed in a second pass, after the first one was reported.
Each entry says what changed and what is still true.

## Critical — fixed

### C1. `read_file`, `write_file` and `http_get` ignored the permission system

The frontmatter `permissions:` block is the language's capability model, and
`fs.read` / `fs.write` enforced it. But the builtins that the docs and every
example actually use are the older names `read_file`, `write_file` and
`http_get`, and `capability()` in `crates/midad-core/src/check.rs` returned `None`
for them, so no check ran at check time and none at runtime either.

Proof, before the fix. A file with no `permissions:` block at all:

    ---
    midad: "0.1"
    module: probe
    ---
    ```exec
    print(unwrap_or(read_file("/etc/hostname"), "DENIED"));
    print(str(write_file("/tmp/sec/written.txt", "pwned")));
    print(unwrap_or(http_get("https://example.com"), "NO_NET"));
    ```

`midad check` said `ok`, and `midad run` printed the host name, wrote the file and
fetched the page.

Why it is critical: an midad HTTP route can put request input into `read_file`.
With no permission enforcement, one route is enough to turn any midad server into
an arbitrary file read (and with `write_file`, a file write) as the server user.
The declared capability model was decorative.

Fixed in `check.rs` (`capability()` now maps `read_file` → `fs_read`,
`write_file` → `fs_write`, `http_get` → `net`; `perm_ok` is used for the static
check) and in `runtime.rs` (the three builtins re-check the target at call time,
which also covers a computed target). Programs that used them without a grant
now fail with `E0300`. The repository's own programs and tests were updated:
`site/site.md` (`fs_read: ["landing.html"]`, `fs_write: ["index.html"]`),
`examples/job-tracker/tracker.md` (`fs_read: ["applications.json"]`),
`examples/sales_report.md` (`fs_read: ["*"]`, it reads whatever path it is
given), `docs/getting-started.md`.

Tests: `file_and_net_builtins_need_permission`,
`computed_file_target_needs_wildcard`, `net_grant_covers_paths_under_the_host`,
`net_grant_does_not_cover_another_host` in `crates/midad-core/tests/analyze.rs`.

### C2. Argument injection into `curl` in `http_get`

`http_get` ran `curl -fsSL --max-time 30 <url>` with the URL as the last
argument and no `--` separator, so a URL that started with `-` was parsed by
curl as an option. `http_get("--version")` returned curl's version banner;
`http_get("-o/tmp/x")` writes a file, `-K <file>` reads a config file, and a
route that passes request input into `http_get` hands those flags to curl.

Fixed in both engines (`crates/midad-core/src/runtime.rs`,
`crates/midad-rt/src/lib.rs`): the URL now comes after `--`, and the call is
pinned to `--proto =http,https` and `--max-filesize 16777216`.

Test: `http_get_treats_a_leading_dash_as_a_url` in
`crates/midad-core/tests/runtime.rs`.

## High — fixed in the second pass

### H1. The native runtime enforces no permissions at all

The checker rejects a literal target without a grant, and the interpreter
re-checks at call time (C1 fix). The native path does not: `midad_rt_read_file`,
`midad_rt_write_file` and `midad_rt_http_get` take no permission argument and know
nothing about the frontmatter. A program checked once with `fs_read: ["*"]` and
compiled to a binary keeps that full access forever, and the AOT binary can be
handed to anyone.

Fixed differently, and the limitation is worth stating plainly. A native
binary has no permission table, so rather than add global mutable state to the
runtime (which would be shared across threads and tests), a native build now
refuses a wildcard grant: `compile()` and `build_executable()` reject
`fs_read: ["*"]`, `fs_write: ["*"]` or `net: ["*"]` with
"a native build cannot enforce ...". The checker already rejects a computed
target without a wildcard, so a native binary can now only reach the exact
paths and hosts its frontmatter names. The native runtime still has no checks
of its own; what is gone is the unbounded access. Test:
`wildcard_grants_are_refused_by_native_builds`.

### H2. One slow request stalls the whole server

`serve.rs` holds one `Arc<Mutex<Runtime>>` and takes the lock for the entire
request. The builtins can block for a long time: `http_get` up to 30 s,
`read_file` on a FIFO or a device forever (`/dev/zero` also allocates until the
process dies). While that request holds the lock, every other request waits.
There is no per-request timeout and no concurrency.

Fixed in part. (Later, `MIDAD_WORKERS` made the runtime a pool of instances,
each behind its own mutex, with 503 when all are busy; `serve_pool.rs` tests
it.) The shared runtime was first a `tokio::sync::Mutex`, each request
gets a 2 second budget (`Runtime::deadline`, checked every 512 steps) and a
request that waits more than 5 seconds for the runtime is answered with `503
{"error":"server busy"}` instead of queueing forever. Verified with five
concurrent playground requests: all answered 200, serialized, worst case 336 ms,
server healthy afterwards. Still open: a blocking builtin (`curl` up to 30 s, a
`read_file` on a FIFO) holds the runtime for its whole duration; the deadline
only stops interpreter loops.

### H3. Panics in the native runtime abort the process

`midad_rt_oob` and `midad_rt_div_zero` are `extern "C"` functions; `midad_rt_oob`
calls `panic!`, and a panic that crosses an `extern "C"` boundary aborts the
process rather than unwinding. A list index bug therefore kills a long-running
native program instead of reporting an error. Fixed: `midad_rt_oob` now prints
`midad runtime error: list index out of bounds` and calls `std::process::abort()`,
so no panic ever unwinds across the C ABI, and the trap is documented as a trap
in `midad-rt`.

### H4. String results from JIT calls leak

In `crates/midad-native/src/lib.rs`, the `(Some(Ty::Str), _)` arms do
`String::from_utf8_lossy(block_bytes(f(...)))` and copy the bytes but never
release the returned block. The `OptS`, `ListI`, `MapS` and `Res*` arms do
release theirs. A loop that calls a compiled function returning a string grows
the heap without bound.

Fixed: the string arms copy the bytes out and then call
`midad_rt_str_decref` on the returned block, the same way the option, list, map
and result arms already did.

### H5. `http_get` follows redirects anywhere

`curl -L` follows a redirect to any host, so a grant for `https://example.com`
still reaches whatever that host redirects to, including internal addresses
(`127.0.0.1`, `169.254.169.254`). The permission is checked once, on the URL
that was asked for.

Fixed in the interpreter: `-L` is gone and `http_get` follows the chain itself,
up to three hops, checking the `net` grant on every hop before the request is
made. A granted host can no longer bounce the request to a host the program was
never given. In a native binary redirects are not followed at all (there is no
permission table to check a hop against), which is a difference between the
engines and is documented here rather than hidden.

## Medium — open

### M1. Unbounded reads (resolved)

`read_file` reads the whole file into a `String` with no size limit, and a route
can return a body of any size. A single request can exhaust memory.

### M2. `json_get` parses the document on every call (resolved)

`json_get` still re-parses on every call. `json.parse` plus `json.at` parse once
and read many; see `docs/friction-log.md` #2.

### M3. Error messages reach the HTTP client (resolved)

This was true when written. `error_response` in `serve.rs` now sends only
`route failed` or `server busy`; the message stays on the server.

### M4. No request log (resolved)

`serve.rs` logs one line at startup and nothing per request. There is no way to
see what a deployed site is doing, or that a route is failing, without adding
logging.

### M5. The server answers `HEAD` with a body (resolved)

The axum handler treats every method the same and the file's routes decide. A
`HEAD` on a route returns the body; the proxy usually strips it, but the server
should not send it.

### M6. No security headers

No `Content-Security-Policy`, `X-Content-Type-Options` or `Referrer-Policy`, and
no CORS policy. A site that inlines CSS and JS needs a CSP if it is going to be
public.

### M7. Query parsing is lossy

`pct_decode` keeps a literal `%` on a malformed escape, duplicate keys silently
overwrite (last wins), and there is no length limit on keys or values.

## Low — open

- **L1. Clippy is clean.** Fixed: `midad_rt_str_new` is now `unsafe extern "C"`
  with a `# Safety` section and a safe `str_new` wrapper for Rust callers, and
  the remaining warnings were fixed rather than silenced (needless borrows,
  `matches!`, `contains`, let-else to `?`, doc list indentation, `[lints]` in
  `midad-bench`, an explicit `#[allow(unreachable_patterns)]` with a comment on
  the defensive arm in the codegen). `cargo clippy --workspace --all-targets`
  now reports zero warnings and zero errors.
- **L2. `unsafe` documentation.** Fixed by documenting the invariants where
  they are established rather than repeating a comment on every block: `midad-rt`
  has a `# Safety` module section listing the block layout, the static-block
  rule, ownership of returned blocks and the bounds check; the JIT shim has a
  `# Safety contract` section listing the arity, signature and ownership rules;
  the FFI call in `midad-core` carries a `// SAFETY:` note; `midad_rt_str_new` has a
  `# Safety` section.
- **L3. `midad_rt_box_value` does not check for the None sentinel.** It reads
  `p + 16` unconditionally; the callers check `is_some` first, but the function
  itself is unsafe to call on `None`.
- **L4. Unreachable match patterns** in the native codegen produce warnings
  (10 patterns), which hides a real unreachable arm if one appears later.
- **L5. Test gaps (mostly resolved).** When written: no test exercised
  `serve.rs`, there was no fuzz test for the parser, and no cross-engine parity
  test. Now `serve_pool.rs` and `serve_form.rs` exercise the server, and
  `fuzz_lite.rs`, `fuzz_mutate.rs` and `fuzz_structured.rs` are deterministic
  in-process fuzz passes (not coverage-guided). `four_paths.rs` and
  `differential.rs` compare the interpreter against the native paths. The
  stdlib is still implemented separately in each engine and can drift; the
  parity suites are what catches it.
- **L6. `write_file` is not atomic.** A failed write leaves a partial file;
  `persist` does it right (write to `.tmp`, then rename).
- **L7. `midad build` writes `<out>.o` and `<out>.main.c` next to the output** and
  only removes them on success, and it needs `cc` and
  `target/release/libmidad_rt.a` (overridable with `MIDAD_RT_A`).

## Architecture notes

- Two engines, one language: the interpreter (`midad-core`) and the Cranelift
  backend (`midad-native` + `midad-rt`). Every stdlib function exists twice, written
  by hand in two places (`json_get`, `http_get`, `read_file`, string ops). This
  is the largest structural risk in the repository: C1 and C2 were both a
  consequence of the second copy being written later and differently.
- The block layout (refcount and length in band, `-1` for static, copy-on-write
  lists and maps, immutable strings) is coherent and the refcount discipline in
  `midad-rt` is consistent. The risk is not the layout, it is the number of places
  that build blocks by hand in generated C.
- The capability model is a good design and is now enforced on the interpreter
  path at both check time and runtime. It needs the same treatment in the native
  runtime (H1) before native binaries can be described as sandboxed.
- `serve.rs` is 712 lines. It has a worker pool, a queue wait, a per-request
  time budget, a header read timeout and a connection cap; what it does not have
  is a memory budget (a per-request allocation ceiling), which is the next
  item.

## What this review did not cover

- No fuzzing, no sanitizers, no Miri, no formal verification.
- No review of the Cranelift-generated machine code itself, only of the Rust
  that produces it and the invariants it relies on.
- No adversarial review by anyone other than the authors.
- Nothing about performance (see `BENCHMARKS.md`).

## Test suite after the fixes

`cargo test --workspace`: 21 analyze, 25 runtime, 7 sandbox, 60 native, 2 + 4
runtime-sys tests, all passing. `cargo clippy --workspace --all-targets`: no
warnings, no errors.

## Resolved since this review

- Parser nesting: 16,000 `(`, `[`, `{`, calls or unary minus aborted the process
  with a stack overflow (reproduced with `midad check` on `3a45e02`). Expressions
  and blocks now have depth caps and report `E0100` / `E0102`. Tests:
  `crates/midad-core/tests/nesting.rs`, run on a 2 MiB stack.
- Memory growth: forty `s = s + s` steps got the process killed by the OS
  (reproduced under `ulimit -v`). String concatenation, `replace` and `push` now
  have per-operation caps. Tests: `crates/midad-core/tests/limits_memory.rs`.
  This is not a whole-heap budget; see [LIMITS.md](LIMITS.md).
- `http_get`: connects only to public addresses unless the host is named
  explicitly in `net`, pins the checked address, and ignores `~/.curlrc`. Tests:
  `crates/midad-core/tests/netguard.rs`.

Update (Dec 5): the interpreter's `http_get` no longer runs curl; see LIMITS.md, Network. The C2 and M-series notes above describe the curl version as reviewed.
