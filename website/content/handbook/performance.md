---
title: Measured performance
description: What the benchmark numbers are, which backend produced each one, where midad is behind Go and where it is ahead, and how to reproduce every row.
---

# Measured performance

Every number on this page was measured on one 1-vCPU Linux box, in this
repository, by scripts in `bench/`. None is estimated and none is carried over
from another machine. The full record, with the run-by-run tables and the
mistakes that were corrected along the way, is
[BENCHMARKS.md](https://github.com/mdexec/midad/blob/main/BENCHMARKS.md) in the
repository; this page is the digest and the honest summary of it.

The short version: the compiled path is at parity with Go or ahead of it on the
workloads measured here, and the interpreter is far behind. `midad run` is the
slow path, `midad build --native-all` is the fast one, and both are in the same
language.

## How a number here was taken

Each workload exists three times in `bench/workloads/`: `NAME.md` for midad,
`NAME.go` and `NAME.js` for Go and Node, doing the same work and printing the
same line. Three runs each, interleaved, median, wall clock including process
start. `bench/suite.py` compares the printed output of the three implementations
and fails on a mismatch, so a fast-but-wrong result cannot be reported as a win.

```sh
cargo build --release
PATH=$HOME/.cargo/bin:/usr/local/go/bin:$PATH python3 bench/suite.py
```

Go 1.26.6 and Node v22.23.5 were installed on the same box. Rust rows are
release builds of `midad` from `cargo build --release`.

## Rendering a template

A template that loops, rendered 200,000 times: a 50-row, three-column table with
a nested loop over three numbers. Whole process, three runs each, interleaved,
median, 2026-12-04.

| implementation | before the allocation fix | after |
| --- | ---: | ---: |
| midad, interpreter | 543 ms | 560 ms |
| midad, C backend | 302 ms | 131 ms |
| midad, Cranelift backend | 406 ms | 93 ms |
| Go 1.26.6 | 147 ms | 149 ms |
| Node v22.23.5 | 171 ms | 169 ms |

The first column is a loss and it is kept here for that reason: both native
backends were behind Go, because one render was roughly 400 allocations where Go
appends into a single `strings.Builder`. After the render path grew one buffer
per render, the C backend is 2.3x faster than it was and Cranelift 4.4x, and both
are ahead of Go on this row.

The page you are reading renders a template too, and the build runs it:

````midad run rows.md
---
midad: "0.1"
module: rows
---

```html:table
table
  for r in rows
    tr
      for n in r
        td {{ n }}
```

```exec
const rows = [[1, 2, 3], [4, 5, 6]];
print(html("table", {"rows": rows}));
```
````
```output
<table><tr><td>1</td><td>2</td><td>3</td></tr><tr><td>4</td><td>5</td><td>6</td></tr></table>
```

The benchmark workload is that shape with 50 rows and three nested numbers, run
200,000 times. What the table above times is the loop, the holes and the buffer,
not the browser.

### What a render costs in memory

Peak resident memory of the whole process at three sizes, before and after the
runtime learned to free:

| renders | allocating runtime | reference counting |
| --- | ---: | ---: |
| 100,000 | 16.7 MB | 1.6 MB |
| 200,000 | 32.0 MB | 1.6 MB |
| 400,000 | 62.6 MB | 1.6 MB |

The left column is linear, about 160 bytes per render, because every render's
result string stayed resident after the variable holding it was overwritten. The
right column is flat, and the runtime's own counter reports zero live objects at
exit. On the same 200,000-render workload Cranelift peaks at 4.3 MB, Go at 6.7 MB
and Node at 24.6 MB. A value a program keeps still costs what it costs: a list of
200,000 renders is 200,000 strings.

## Calling a route handler

200,000 requests, each building the request map a server builds, calling the
handler and reading the length of the body it answers with. Three runs, medians,
2026-12-04.

| path | time | per request |
| --- | ---: | ---: |
| interpreted handler (`midad run`) | 308 ms | 1.54 us |
| compiled handler, through the C ABI | 84 ms | 0.42 us |
| Go, same work on `map[string]any` | 80 ms | 0.40 us |
| Node, same work on object literals | 23 ms | 0.11 us |

The compiled handler is 3.7x the interpreter's speed on the same work and level
with Go. Node is far ahead on this row: a request here is three maps and five
strings, and V8's object literals are the cheapest allocation in the table.

## A server answering requests

`GET /big`, compiled handler (the default since 0.2.0), one vCPU, both servers on
the same box, alternating which one starts first each round, both restarted
between rounds, the tree's own load generator. The route builds 500 maps of five
fields and answers 33,781 bytes of JSON; the Go program does the same work and
answers the same bytes. The conditions, the full four-payload table and its
caveats are in
[BENCHMARKS.md](https://github.com/mdexec/midad/blob/main/BENCHMARKS.md), which is
the source for every number on this page.

| response | connections | midad | Go |
| --- | --- | ---: | ---: |
| 500 items, 33.7 KB | 1 | 8428 req/s | 7746 req/s |
| 500 items, 33.7 KB | 8 | 8197 req/s | 7682 req/s |
| 50 items, 3.3 KB | 1 | 49785 req/s | 45712 req/s |
| 5,000 items, 348 KB | 1 | 707 req/s | 741 req/s |

The server is at parity with Go on this route: ahead by 8-9% on the smaller
responses and 5% behind on a 348 KB body, because writing a large body is
slightly cheaper in Go. One vCPU gives Go's runtime nothing to parallelise, so
this measures the cost of one request, not throughput on a machine with cores.
Node and Rust were not re-measured in this session, so this page gives no numbers
for them.

## CPU workloads, interpreted

`midad run`, whole process, three runs, median:

| workload | what it does | midad | Go | Node |
| --- | --- | ---: | ---: | ---: |
| loops | 20,000,000 additions in a `while` | 4,789 ms | 7.5 ms | 57.6 ms |
| strcat | 200,000 string appends | 8 ms | 7.4 ms | 28.6 ms |
| splitjoin | split and re-join a 200,000-character string | 10 ms | 2.5 ms | 32.0 ms |
| lists | 20,000 `push` then a full read-back | 25 ms | 1.5 ms | 36.2 ms |
| maps | 20,000 `put` then `keys` | 26 ms | 4.7 ms | 39.3 ms |
| json | build and stringify a 2,000-record structure | 20 ms | 40.9 ms | 34.7 ms |
| fib | `fib(27)`, 393,000 recursive calls | 228 ms | 2.4 ms | 34.5 ms |

Against Go the interpreter is 639x slower on `loops`, 95x on `fib`, 16x on
`lists`, 5.4x on `maps`, 4.0x on `splitjoin`, 1.1x on `strcat`, and faster on
`json` (0.5x, twice Go's speed). Against Node it is faster on five of the seven.

A tight loop is the interpreter's worst case, and the reason is structural: the
work is dynamic dispatch on `Value` and name lookup in scopes, not the tree walk.
That is why the compiled path exists rather than a faster tree walker.

Here is the same shape of work at a size the build can run:

````midad run loop.md
---
midad: "0.1"
module: loop
---

```exec
let sum = 0;
let i = 0;
while i < 200000 {
  sum = sum + i;
  i = i + 1;
}
print(sum);
```
````
```output
19999900000
```

## Whole-program native

`midad build --native-all` compiles the `exec` block and every function it calls
into one native executable. Same harness, three runs, median, whole process:

| workload | native | interpreter | Go | Node |
| --- | ---: | ---: | ---: | ---: |
| loops (20M adds) | 5.7 ms | 2,464 ms | 6.5 ms | 37.4 ms |
| strcat (200k appends) | 0.5 ms | 5.5 ms | 5.7 ms | 21.7 ms |
| splitjoin (200k chars) | 2.9 ms | 6.4 ms | 1.7 ms | 21.1 ms |
| lists (20k push) | 0.7 ms | 13.5 ms | 1.2 ms | 23.1 ms |
| maps (20k puts) | 3.5 ms | 14.9 ms | 3.4 ms | 30.4 ms |
| json (2k records) | 1.0 ms | 11.7 ms | 29.6 ms | 24.2 ms |
| fib(27) | 1.1 ms | 108 ms | 1.7 ms | 26.4 ms |
| heavy (2e9 iterations) | 878 ms | not run | 1,558 ms | 2,355 ms |

Compiled, midad is ahead of Go on `strcat`, `json`, `fib` and `heavy`, level on
`loops` and `maps`, and behind on `splitjoin` and `lists`. The gap between the
two midad columns on the same program is the whole argument for compiling: 430x
on `loops`, 98x on `fib`.

The `maps` row is the one that moved for a reason that was not performance. The C
backend returned `keys(m)` in hash order while the interpreter and Cranelift
returned them sorted, so the same program printed different output on different
backends and nothing refused it. Fixed in `927e8a7`; the C backend's row went
from 5.4 ms to 9.5 ms in that session because it had been skipping the sort. The
3.5 ms above is the re-measured figure.

## One caveat on the Cranelift rows

Every Cranelift number in this repository was measured before that backend
started refusing integer overflow. The cost of the checks was then measured
directly, the same program built before and after, interleaved, median of 7,
2026-12-04:

| workload | before checks | after checks |
| --- | ---: | ---: |
| loops (20M adds) | 5.8 ms | 11.0 ms |
| heavy (2e9) | 1,879 ms | 1,955 ms |
| fib(27) | 1.4 ms | 1.4 ms |
| strcat | 1.3 ms | 1.1 ms |
| splitjoin | 1.6 ms | 1.6 ms |
| lists | 0.8 ms | 0.7 ms |
| maps | 5.2 ms | 5.1 ms |
| json | 5.8 ms | 5.8 ms |

A bare add loop is the one row with a large relative cost, because the whole run
is a few milliseconds; a separate 300-million-iteration add, multiply and
remainder loop went from 217 ms to 327 ms, about 50%. The other rows are within
run-to-run noise. The tables above are not rewritten: their Cranelift cells are
upper bounds on its speed today. C and interpreter rows are unaffected.

## What these numbers are not

- One box, one vCPU, Linux. A different machine will move every absolute number;
  the ratios against Go and Node on the same box are the part worth reading.
- No multi-core result. Nothing here measures a program using more than one core,
  and `par` blocks are not benchmarked.
- No application benchmark. These are workloads written to isolate one thing -
  a loop, a map, a template, a request - not a real service under real traffic.
- `bench/score.py` summarizes the whole picture as a single speed score. As of
  2026-12-06 it reads: native backend at 0.58x the fastest of Go and Node over
  seven workloads (lower is better), interpreter at 4.38x. That summary is
  computed from `BENCHMARKS.md`, so when the two disagree, the tables here and
  the file win.

What does not work at all is a separate question, and it has its own page:
[What does not work yet](../limits.md).
