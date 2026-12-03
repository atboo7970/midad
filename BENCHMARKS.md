# Benchmarks

All numbers are measured by `bench/run.sh` on one machine: a 1 vCPU, 2 GB Linux
sandbox. The load generator (`crates/mdx-bench`) runs on the same core as the
server, so absolute numbers are low-fidelity and only the ratios are useful.
One run each, no tuning. Versions: Go 1.x (system), Node v22.23.5, Python 3.10.12,
mdx 0.1.0 release build.

## Startup (print "hello"), median of 200 runs

| Runtime | Median | p95 |
| --- | --- | --- |
| Go (compiled) | 0.64 ms | 0.85 ms |
| mdx | 2.81 ms | 4.72 ms |
| Python 3 | 10.83 ms | 11.61 ms |
| Node | 28.24 ms | 33.62 ms |

mdx startup is not sub-millisecond.

## CPU: fib(27), median of 5

| Runtime | Median |
| --- | --- |
| Go (compiled) | 2.12 ms |
| Node | 32.55 ms |
| Python 3 | 53.78 ms |
| mdx (tree-walking interpreter) | 240.31 ms |

The interpreter is about 4.5x slower than CPython and about 110x slower than Go on this test.

## Native backend (Cranelift JIT, typed subset), fib(27), 30 runs

| Runtime | Best | Median |
| --- | --- | --- |
| mdx native (JIT, all-`number` function) | 0.795 ms | 0.804 ms |
| Go (compiled) | 2.12 ms | - |
| mdx (tree-walking interpreter) | 182 ms wall including startup | 240.31 ms (earlier in-process median) |

Measured with `cargo run --release -p mdx-native --bin native_bench -- bench/fib.md fib 27`
(JIT compile time 0.4 ms, excluded from the per-call numbers). On this box the
native path is about 2.6x faster than Go and about 300x faster than the
interpreter on this one microbenchmark. One benchmark says nothing about
general performance.

## Native subset v2 (number + float + boolean, early returns, cross-function calls), 30 runs each

| Benchmark | mdx native best/median | Go (wall minus ~0.6 ms startup) | mdx interpreter wall |
| --- | --- | --- | --- |
| count_primes(20000) (booleans, early returns, 2 functions) | 0.836 / 0.852 ms | ~0.96-1.1 ms | 79.5 ms |
| pi4 (4M-term Leibniz series, all float) | 4.118 / 4.130 ms | ~4.5 ms | 1173.6 ms |

Both new benchmarks produce the correct values (2262 primes; pi to 7 digits).
The native path is at rough parity with Go on these three microbenchmarks on
this box and 95-285x faster than our interpreter. Still microbenchmarks only;
the subset has no strings, lists, maps or builtins yet.

## HTTP: GET /health -> {"ok":true}, 8 keep-alive connections, 5 s

| Server | req/s |
| --- | --- |
| mdx | 79,209 |
| Go net/http | 69,230 |
| Node http | 40,015 |
| Python http.server | 174 (unreliable, likely a keep-alive/Nagle artifact) |

This endpoint does almost no work, so the result mostly reflects hyper versus
the other HTTP stacks. It says nothing about speed on real route logic, where
the interpreter cost from the table above applies.

## Strings (Dec 3, v3)

`bench/strcat.md` builds a 40,000-byte string by appending "ab" 20,000 times and
returns its length. Same algorithm in `bench/strcat.go`.

| implementation | best of 30 | median of 30 |
|---|---|---|
| mdx native (JIT) | 12.531 ms | 12.681 ms |
| mdx AOT executable | 13.282 ms wall | 13.371 ms wall |
| Go | 33.339 ms wall | 34.233 ms wall |

Correctness: `build(20000)` returns `Int(40000)` under all three.

History: the first string version (v3) kept every intermediate string in a
never-freeing arena and measured 130.580 ms best, ~4x slower than Go, because
the run materialized ~400 MB of short-lived strings on freshly faulted pages.
v4 replaced the arena with reference-counted blocks (strings are immutable, so
refcounting cannot cycle); intermediates are freed as variables are
overwritten, which is what closed the gap. mdx is ~2.6x faster than Go on this
allocation-heavy loop on this 1 vCPU sandbox; treat ratios as low-fidelity.

## AOT (Dec 3, v4)

`mdxc <file.md> <fn> -o out` compiles a scalar-subset function to a standalone
executable (cranelift-object emits an object; a generated C main parses argv
and prints the result; cc links both against libmdx_rt.a). Measured wall time,
30 runs: `count_primes(20000)` aot 1.333 ms best vs Go 1.606 ms best (both
dominated by ~1 ms process startup).
