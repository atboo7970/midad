# Code review

A review pass over the whole repository, done the way a strict reviewer would do
it: read the code, try to break it, fix what is dangerous, write down the rest.

This is not an audit and not a security guarantee. It is one pass by the people
who wrote the code, on the code as of commit `36f9e7c` plus the fixes below.
Nothing here has been reviewed by an outside party.

## What was reviewed

- `crates/mdx-core/src/{parse,check,runtime,expr,ast,fmt}.rs` — parser, checker,
  interpreter and the capability model.
- `crates/mdx-cli/src/{main,serve}.rs` — CLI and the HTTP server.
- `crates/mdx-native/src/lib.rs` and `crates/mdx-rt/src/lib.rs` — the Cranelift
  backend, its JIT shim and the reference-counted runtime.
- `examples/`, `site/`, `docs/` — the programs we ship as examples.

Method: read the security-relevant paths in full, then attack them from the
outside with small mdx programs (`/tmp/sec/probe*.md` during the pass), and run
`cargo test --workspace` and `cargo clippy --workspace --all-targets`.

## Summary

| Severity | Found | Fixed here | Open |
| --- | --- | --- | --- |
| Critical | 2 | 2 | 0 |
| High | 5 | 0 | 5 |
| Medium | 7 | 0 | 7 |
| Low | 7 | 0 | 7 |

## Critical — fixed

### C1. `read_file`, `write_file` and `http_get` ignored the permission system

The frontmatter `permissions:` block is the language's capability model, and
`fs.read` / `fs.write` enforced it. But the builtins that the docs and every
example actually use are the older names `read_file`, `write_file` and
`http_get`, and `capability()` in `crates/mdx-core/src/check.rs` returned `None`
for them, so no check ran at check time and none at runtime either.

Proof, before the fix. A file with no `permissions:` block at all:

    ---
    mdx: "0.1"
    module: probe
    ---
    ```exec
    print(unwrap_or(read_file("/etc/hostname"), "DENIED"));
    print(str(write_file("/tmp/sec/written.txt", "pwned")));
    print(unwrap_or(http_get("https://example.com"), "NO_NET"));
    ```

`mdx check` said `ok`, and `mdx run` printed the host name, wrote the file and
fetched the page.

Why it is critical: an mdx HTTP route can put request input into `read_file`.
With no permission enforcement, one route is enough to turn any mdx server into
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
`net_grant_does_not_cover_another_host` in `crates/mdx-core/tests/analyze.rs`.

### C2. Argument injection into `curl` in `http_get`

`http_get` ran `curl -fsSL --max-time 30 <url>` with the URL as the last
argument and no `--` separator, so a URL that started with `-` was parsed by
curl as an option. `http_get("--version")` returned curl's version banner;
`http_get("-o/tmp/x")` writes a file, `-K <file>` reads a config file, and a
route that passes request input into `http_get` hands those flags to curl.

Fixed in both engines (`crates/mdx-core/src/runtime.rs`,
`crates/mdx-rt/src/lib.rs`): the URL now comes after `--`, and the call is
pinned to `--proto =http,https` and `--max-filesize 16777216`.

Test: `http_get_treats_a_leading_dash_as_a_url` in
`crates/mdx-core/tests/runtime.rs`.

## High — open

### H1. The native runtime enforces no permissions at all

The checker rejects a literal target without a grant, and the interpreter
re-checks at call time (C1 fix). The native path does not: `mdx_rt_read_file`,
`mdx_rt_write_file` and `mdx_rt_http_get` take no permission argument and know
nothing about the frontmatter. A program checked once with `fs_read: ["*"]` and
compiled to a binary keeps that full access forever, and the AOT binary can be
handed to anyone.

Fix direction: pass the granted list (or a hash of it) into the generated
program and check at the runtime call site, or generate a check before each
call.

### H2. One slow request stalls the whole server

`serve.rs` holds one `Arc<Mutex<Runtime>>` and takes the lock for the entire
request. The builtins can block for a long time: `http_get` up to 30 s,
`read_file` on a FIFO or a device forever (`/dev/zero` also allocates until the
process dies). While that request holds the lock, every other request waits.
There is no per-request timeout and no concurrency.

Fix direction: a runtime per worker or a pool, plus a wall-clock timeout on the
request and a size cap on `read_file`.

### H3. Panics in the native runtime abort the process

`mdx_rt_oob` and `mdx_rt_div_zero` are `extern "C"` functions; `mdx_rt_oob`
calls `panic!`, and a panic that crosses an `extern "C"` boundary aborts the
process rather than unwinding. A list index bug therefore kills a long-running
native program instead of reporting an error. This is a deliberate trap today,
but it should be an explicit `abort` with a message, not a panic, and it should
be documented as a trap rather than an error.

### H4. String results from JIT calls leak

In `crates/mdx-native/src/lib.rs`, the `(Some(Ty::Str), _)` arms do
`String::from_utf8_lossy(block_bytes(f(...)))` and copy the bytes but never
release the returned block. The `OptS`, `ListI`, `MapS` and `Res*` arms do
release theirs. A loop that calls a compiled function returning a string grows
the heap without bound.

Fix direction: hold the pointer, copy, then `mdx_rt_str_decref`.

### H5. `http_get` follows redirects anywhere

`curl -L` follows a redirect to any host, so a grant for `https://example.com`
still reaches whatever that host redirects to, including internal addresses
(`127.0.0.1`, `169.254.169.254`). The permission is checked once, on the URL
that was asked for.

Fix direction: do not use `-L`; follow redirects in the runtime and re-check
each hop against the grant.

## Medium — open

### M1. Unbounded reads

`read_file` reads the whole file into a `String` with no size limit, and a route
can return a body of any size. A single request can exhaust memory.

### M2. `json_get` parses the document on every call

Every call re-runs `serde_json::from_str` on the full text, in both engines.
Eight fields is eight parses. See `docs/friction-log.md` #2.

### M3. Error messages reach the HTTP client

`err_response` puts the runtime error message in the JSON body, and those
messages contain file paths and internal state. Fine for a development server,
not for a public one.

### M4. No request log

`serve.rs` logs one line at startup and nothing per request. There is no way to
see what a deployed site is doing, or that a route is failing, without adding
logging.

### M5. The server answers `HEAD` with a body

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

- **L1. Clippy is not clean.** `cargo clippy --workspace --all-targets` fails
  with one error (`not_unsafe_ptr_arg_deref` at `crates/mdx-rt/src/lib.rs:403`,
  `mdx_rt_str_new` dereferences a raw pointer in a safe `pub fn`) and 16
  warnings (5 useless conversions, 2 elidable lifetimes, 1 complex type, 1
  collapsible `if`, 1 manual prefix strip, 1 redundant guard, 1 `matches!`
  candidate, 1 doc indentation, 1 missing `[lints]` in `mdx-bench`).
- **L2. No `unsafe` documentation.** 97 `unsafe` blocks, mostly the JIT shim's
  `transmute` calls, and none carries a `// SAFETY:` note. The arity is checked
  before the transmute (`ints.len() > 3` is rejected), so the dispatch is sound
  today, but that invariant lives only in the code.
- **L3. `mdx_rt_box_value` does not check for the None sentinel.** It reads
  `p + 16` unconditionally; the callers check `is_some` first, but the function
  itself is unsafe to call on `None`.
- **L4. Unreachable match patterns** in the native codegen produce warnings
  (10 patterns), which hides a real unreachable arm if one appears later.
- **L5. Test gaps.** No test exercises `serve.rs` (the HTTP handler, status
  codes, the body cap, the content-type path), there is no property or fuzz
  test for the parser, and there is no cross-engine parity test that runs the
  same program through the interpreter and the native compiler and compares
  output. The two stdlib implementations are separate code and can drift.
- **L6. `write_file` is not atomic.** A failed write leaves a partial file;
  `persist` does it right (write to `.tmp`, then rename).
- **L7. `mdx build` writes `<out>.o` and `<out>.main.c` next to the output** and
  only removes them on success, and it needs `cc` and
  `target/release/libmdx_rt.a` (overridable with `MDX_RT_A`).

## Architecture notes

- Two engines, one language: the interpreter (`mdx-core`) and the Cranelift
  backend (`mdx-native` + `mdx-rt`). Every stdlib function exists twice, written
  by hand in two places (`json_get`, `http_get`, `read_file`, string ops). This
  is the largest structural risk in the repository: C1 and C2 were both a
  consequence of the second copy being written later and differently.
- The block layout (refcount and length in band, `-1` for static, copy-on-write
  lists and maps, immutable strings) is coherent and the refcount discipline in
  `mdx-rt` is consistent. The risk is not the layout, it is the number of places
  that build blocks by hand in generated C.
- The capability model is a good design and is now enforced on the interpreter
  path at both check time and runtime. It needs the same treatment in the native
  runtime (H1) before native binaries can be described as sandboxed.
- `serve.rs` is deliberately small (100 lines). Its limits are the right ones
  (1 MiB body, fuel per request, JSON errors) but it has no timeouts and one
  lock.

## What this review did not cover

- No fuzzing, no sanitizers, no Miri, no formal verification.
- No review of the Cranelift-generated machine code itself, only of the Rust
  that produces it and the invariants it relies on.
- No adversarial review by anyone other than the authors.
- Nothing about performance (see `BENCHMARKS.md`).

## Test suite after the fixes

`cargo test --workspace`: 21 analyze, 25 runtime, 59 native, 2 + 4 runtime-sys
tests, all passing.
