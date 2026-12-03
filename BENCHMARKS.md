# Benchmarks

Every number here was measured on the sandbox this project is built in. Nothing
is estimated and nothing is extrapolated from a different machine.

## Method

- One vCPU, Linux, `rustc` release build of `mdx` (`cargo build --release`).
- Go 1.26.6, Node v22.23.5, both installed on the same box.
- Each workload exists three times in `bench/workloads/`: `NAME.md` (mdx),
  `NAME.go`, `NAME.js`, doing the same work and printing the same line.
- Three runs per implementation, median reported, wall clock including process
  start.
- `bench/suite.py` compares the printed output of the three implementations and
  fails loudly on a mismatch, so a fast-but-wrong result cannot be reported as a
  win. All eight workloads agree on their output.

Reproduce:

```sh
cargo build --release
PATH=$HOME/.cargo/bin:/usr/local/go/bin:$PATH python3 bench/suite.py
```

## CPU workloads (interpreted `mdx run`)

| workload | what it does | mdx | Go | Node |
| --- | --- | --- | --- | --- |
| loops | 20,000,000 additions in a `while` | 4789 ms | 7.5 ms | 57.6 ms |
| strcat | 200,000 string appends | 8 ms | 7.4 ms | 28.6 ms |
| splitjoin | split and re-join a 200,000-character string | 10 ms | 2.5 ms | 32.0 ms |
| lists | 20,000 `push` then a full read-back | 25 ms | 1.5 ms | 36.2 ms |
| maps | 20,000 `put` then `keys` | 26 ms | 4.7 ms | 39.3 ms |
| json | build and stringify a 2,000-record structure | 20 ms | 40.9 ms | 34.7 ms |
| fib | `fib(27)`, 393,000 recursive calls | 228 ms | 2.4 ms | 34.5 ms |

Ratios against Go: loops 639x slower, fib 95x, lists 16x, maps 5.4x,
splitjoin 4.0x, strcat 1.1x, json 0.5x (faster). Against Node: loops 83x,
fib 6.6x, strcat, splitjoin, lists, maps and json all faster.

## Native path (`mdx build --native`)

The AOT path currently compiles one function into a native executable. `fib` is
the workload that fits it:

| | mdx native | mdx interpreter | Go |
| --- | --- | --- | --- |
| `fib(27)` | 2.3 ms | 254.8 ms | 2.3 ms |

The native path is at parity with Go on this workload. It does not yet cover a
whole program, so it does not change any number in the table above.

## Whole-program native (`mdx build --native-all`)

The `exec` block and every function it calls compile to one native executable.
Measured the same way (3 runs, median, whole process):

| workload | native | interpreter | Go | Node |
| --- | --- | --- | --- | --- |
| loops (20M adds) | 8.8 ms | 3438 ms | 6.4 ms | 39.9 ms |
| strcat (200k appends) | 1.4 ms | 7.1 ms | 6.1 ms | 22.3 ms |
| splitjoin (200 splits + joins) | 2.6 ms | 8.4 ms | 1.9 ms | 22.8 ms |
| lists (20k push + read back) | 1.0 ms | 19.1 ms | 1.2 ms | 25.7 ms |
| maps (20k puts) | 5.9 ms | 18.4 ms | 3.6 ms | 28.8 ms |
| json (2k records) | 8.2 ms | 14.4 ms | 29.7 ms | 25.5 ms |
| fib(27) | 1.4 ms | 172.8 ms | 1.8 ms | 29.0 ms |
| heavy (2,000,000,000 iterations) | 2292 ms | not run (minutes interpreted) | 1586 ms | 2364 ms |

The first seven rows are milliseconds, so a large part of each Go time there is
process startup and the ratios mean "same order". The `heavy` row exists to
remove that: two billion iterations, about two seconds of work, no startup
component. **mdx native is 1.44x slower than Go on it** (2292 ms vs 1586 ms) and
level with Node. So the honest claim today is "native is in Go's range on small
programs and about 1.5x behind on sustained numeric loops", not "faster than
Go". The interpreter does not run `heavy` at all: it would take minutes per run.

### Where the 1.5x goes (measured, not guessed)

Three measurements, same machine, same 2e9 iterations:

| variant | mdx native | Go | C, `cc -O2` |
| --- | --- | --- | --- |
| pure add loop, no modulo | 585 ms | 520 ms | loop folded away at compile time |
| `heavy` (branch + `% 7` + `% 13`) | 2292 ms | 1586 ms | 750 ms |

So the loop itself is within 12% of Go. The entire gap is integer division by a
constant: Go and GCC strength-reduce `x % 7` to multiply-and-shift, Cranelift
does not, and `objdump` on our binary shows the hardware `idiv` instructions.
C with `-O2` runs the same workload at 750 ms, about 2x faster than Go, which
sets the ceiling for what an optimizing backend reaches here.

Two ways forward, both real work rather than tuning: emit the multiply-shift
sequence ourselves for constant divisors (contained, but correctness-sensitive
and needs differential testing against the interpreter over millions of
values), or compile through C and let an optimizing compiler do it. The second
one is built and measured below.

## The C backend (`mdx build --backend c`)

The typed subset is emitted as C and compiled with `cc -O2`, so an optimizing
compiler does the instruction selection, strength reduction and register
allocation. Same workloads, same machine, three runs, median, whole process:

| workload | Cranelift | C backend | Go | Node |
| --- | --- | --- | --- | --- |
| heavy (2e9 iterations) | 2296 ms | **739 ms** | 1584 ms | 2374 ms |
| fib(27) | 1.4 ms | 0.7 ms | 1.8 ms | 28.4 ms |
| loops (20M adds) | 6.9 ms | 0.0 ms (folded at compile time) | 6.3 ms | 36.9 ms |
| strcat, splitjoin, lists, maps, json | 1.0-8.1 ms | refused | 1.3-29.3 ms | 21.3-29.0 ms |

On `heavy`, the one workload with seconds of real work and no startup
component, the C path runs in 739 ms against Go's 1584 ms: **2.1x faster than
Go**, and 3.1x faster than our own Cranelift path. That is a measured result on
this machine, not a projection. It matches the hand-written C at 750 ms from
the table above, which is what you would expect when the backend is C.

The `loops` row is not a runtime comparison: GCC proves the loop has no
observable effect and folds it to a constant, so 0.0 ms is compile-time work,
not execution. It is reported that way instead of as a win.

Two limits that matter more than the number:

1. **The C backend covers the scalar subset only**: numbers, booleans, string
   literals, `print`, `if`, `while`, arithmetic and function calls. Lists, maps,
   options, results, `?`, `if let`, `len`, `split`, `int`, `str` and the rest of
   the builtins are refused with a message naming the construct, never silently
   interpreted. So it cannot build five of the seven CPU workloads, and the
   interpreter/native columns are still what those rows run.
2. It needs a C compiler at build time (`cc` on PATH). That is a real
   deployment dependency, not a detail to bury.

What is left to do before this is the default path: extend the C backend over
the collection and string types (the codegen already has the shapes for them in
the Cranelift backend), then decide between keeping two backends or moving the
whole thing to C. Until the coverage is complete, the honest claim is "the C
backend is 2.1x faster than Go on a sustained numeric loop, and it compiles a
subset of the language". Every native run prints exactly what the interpreter prints for the same
workload; `bench/suite.py` compares the two and fails loudly on a mismatch.

Coverage: all 7 CPU workloads compile whole-program today. A program outside
the native subset is refused with a message naming the call, never silently
interpreted, and `state` blocks, routes and commands still refuse to build
natively. `state` blocks, routes and
commands are also refused by a whole-program build for now.

## HTTP server

`bench/health.md` served by `mdx run`, against Go `net/http` and Node `http`
serving the identical `{"ok":true}` body on `/health`. 5 seconds per run,
keep-alive connections, load generated by `crates/mdx-bench` (std only).

| connections | mdx | Go | Node |
| --- | --- | --- | --- |
| 1 | 69,434 req/s | 58,313 req/s | 39,131 req/s |
| 8 | 78,118 req/s | 69,961 req/s | 45,426 req/s |

Zero errors in every run.

## The aggregate copy, before and after

The first run of this suite showed `lists` at 9549 ms and `maps` at 12264 ms, and
the cause was not interpreter overhead. Every builtin call cloned its arguments,
so `push` and `put` copied the whole collection on every call: each operation was
O(n) and any loop building a collection was O(n^2). The fix keeps aggregates in
shared `Arc` values, and the interpreter now takes a bare variable out of its
slot to mutate it in place instead of cloning it into the argument vector. A
copy taken before the mutation still keeps the old contents, so value semantics
are unchanged, and the tests in `crates/mdx-core/tests/runtime.rs` pin that.

| workload | before | after | speedup |
| --- | --- | --- | --- |
| lists | 9549 ms | 25 ms | 382x |
| maps | 12264 ms | 26 ms | 472x |
| fib | 254.8 ms | 228 ms | 1.1x |
| loops | 4769 ms | 4789 ms | unchanged |
| strcat | 9.4 ms | 8 ms | unchanged |
| splitjoin | 12.0 ms | 10 ms | 1.2x |
| json | 20.9 ms | 20 ms | unchanged |

The cost is now linear in the number of elements instead of quadratic, measured
on the same box:

| elements | 5,000 | 10,000 | 20,000 | 40,000 |
| --- | --- | --- | --- | --- |
| pushes | 11.1 ms | 11.7 ms | 17.3 ms | 26.6 ms |
| puts | 11.9 ms | 16.5 ms | 26.8 ms | 44.6 ms |

Before the fix, doubling from 10,000 to 20,000 pushes went from 481 ms to
1908 ms, a clean 4x per doubling.

## What the numbers say

1. **Interpreter dispatch is the remaining cost.** The 20M-iteration loop takes
   239 ns per iteration against Go's 0.37 ns, and `fib(27)` is 95x Go. That is
   the price of a tree-walking interpreter, and the native path is the answer.
2. **mdx is competitive where the work is inside a builtin** rather than in the
   interpreter loop: string concatenation at parity with Go, `json.stringify`
   twice as fast as Go's `encoding/json`, and static HTTP serving ahead of
   `net/http` here.
3. **Collections are no longer a defect.** After the fix, building a 20,000
   element list costs 25 ms against Go's 1.5 ms, which is interpreter overhead
   per iteration, not copying.

## Resources

Speed is half the story. The same suite also measures what each runtime costs to
do the work: peak memory, startup, artifact size, and for the HTTP server the
idle footprint and the CPU each request burns. Reproduce with
`python3 bench/resources.py`.

Peak memory is `ru_maxrss` from `wait4`, collected through a ~1 MB C wrapper
(`bench/rusage.c`) because measuring from Python floors every number at Python's
own footprint. Median of three runs.

| workload | mdx interpreter | mdx native (Cranelift) | mdx native (C) | Go | Node |
| --- | --- | --- | --- | --- | --- |
| loops (20M adds) | 3375 ms / 12.6 MB | 7 ms / 2.2 MB | 0 ms / 1.5 MB | 6 ms / 1.8 MB | 35 ms / 50.3 MB |
| strcat (200k appends) | 7 ms / 12.6 MB | 1 ms / 2.2 MB | refused | 6 ms / 8.3 MB | 20 ms / 43.5 MB |
| splitjoin | 8 ms / 12.6 MB | 2 ms / 3.6 MB | refused | 2 ms / 3.0 MB | 21 ms / 44.3 MB |
| lists (20k push) | 19 ms / 12.7 MB | 1 ms / 2.6 MB | refused | 1 ms / 2.5 MB | 23 ms / 50.8 MB |
| maps (20k puts) | 19 ms / 12.7 MB | 6 ms / 3.4 MB | refused | 3 ms / 3.8 MB | 28 ms / 52.8 MB |
| json (2k records) | 14 ms / 12.5 MB | 8 ms / 2.2 MB | refused | 29 ms / 7.1 MB | 25 ms / 44.4 MB |
| fib(27) | 166 ms / 12.7 MB | 1 ms / 2.2 MB | 1 ms / 1.5 MB | 2 ms / 1.8 MB | 27 ms / 49.0 MB |

The C column's peak RSS is 1.5 MB against Cranelift's 2.2 MB, because the C
binary links only libc: no Rust runtime, no runtime crate.

| runtime | startup (hello) | artifact | artifact size |
| --- | --- | --- | --- |
| mdx, interpreter | 5.4 ms | `target/release/mdx` | 9.4 MB |
| mdx, native (Cranelift) | 0.5 ms | native `hello` binary | 1.2 MB |
| mdx, native (C backend) | 0.4 ms | C `hello` binary | 0.02 MB |
| Go | 0.7 ms | Go `hello` binary | 2.3 MB |
| Node | 19.7 ms | 21 B script + node runtime | 119.1 MB |

The native binary is smaller than the Go one because it is linked with `-s`:
without stripping it is 5.6 MB, since it carries the Rust standard library and
the mdx runtime plus symbols. 1.1 MB stripped is the number that ships.

HTTP server, 3,000 requests over 8 connections against the same `/health` route
in each runtime. CPU is the server process tree's own `utime + stime` from
`/proc`, divided by the requests served, so it excludes the client.

| server | idle RSS | RSS after load | CPU per request | requests/s |
| --- | --- | --- | --- | --- |
| mdx | 4.8 MB | 5.1 MB | 0.033 ms | 8206 |
| Go `net/http` | 6.6 MB | 12.2 MB | 0.030 ms | 8182 |
| Node `http` | 46.0 MB | 59.1 MB | 0.190 ms | 2976 |

What this says, and what it does not:

- mdx serves the same route at Go's CPU cost (0.033 vs 0.030 ms per request,
  inside the noise of a shared core) and holds a fifth of Node's per-request
  CPU and a third of its memory.
- mdx uses less memory than Go here because Go's collector keeps a larger heap
  reserved; that is a property of these two programs, not a general law.
- Idle RSS 4.8 MB is the whole runtime: parser, type checker, HTTP server and
  the interpreter, with no JIT and no GC.
- The interpreter's 12.4 MB peak is mostly the Rust binary's own mappings; the
  work itself adds little, which is why the same 12.4 MB appears on every row.

## Honest limits

- One vCPU. The load generator shares the core with the server under test, so
  the HTTP table compares three servers measured under identical conditions; it
  is not a claim about absolute capacity on real hardware.
- One machine, one suite run, three repetitions each. Small ratios (strcat at
  1.1x, json at 0.5x) are within noise of this setup; the large ones are not.
- `mdx run` executes the interpreter; `mdx build --native-all` compiles the
  typed subset whole-program. Resource numbers above say which path each column
  is, and `n/a` means the native backend refuses that workload today.
- mdx parses and type-checks the source at startup, a few milliseconds that are
  included in its times and that a compiled Go binary does not pay.
- No claim that mdx is faster than Go across the language. The C backend is
  2.1x faster than Go on `heavy`, a sustained numeric loop, and that is the one
  workload here with enough real work to be a code-generation comparison. It
  covers the scalar subset only. The Cranelift path is level with Go on small
  programs and 1.45x behind on `heavy`. The interpreter is behind on most rows,
  and the reason for each gap is identified above.
- Memory and CPU figures are one run of a 1 vCPU sandbox. Treat them as ratios
  between the four runtimes on identical conditions, not as absolute numbers.
