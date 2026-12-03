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
