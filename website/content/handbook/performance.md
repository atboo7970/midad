---
title: Measured performance
description: What the benchmark numbers are, which backend produced each one, where midad is behind Go and where it is ahead, and how to reproduce every row.
---

# Measured performance

Every number on this page was measured on one 1-vCPU Linux box, in this
repository, by scripts in `bench/`. None is estimated and none is carried over
from another machine. The full record, with the run-by-run tables and the
mistakes that were corrected along the way, is
[BENCHMARKS.md](https://github.com/midadlang/midad/blob/main/BENCHMARKS.md) in the
repository; this page is the digest and the honest summary of it.

The short version: a compiled handler is about three times the interpreter on the
same work, and how close it sits to Go depends on the machine it runs on, because
that gap follows the box rather than the code. The interpreter is far behind
both. `midad run` is the slow path, `midad build --native-all` is the fast one,
and both are in the same language.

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

200,000 requests, each one building the request map a server builds, calling the
handler and reading the length of the body it answers with. One vCPU, three runs,
medians, 2026-12-06:

| path | time | per request |
| --- | --- | --- |
| interpreted handler (`midad run`) | 546 ms | 2.73 us |
| compiled handler, request built as a map literal | 163 ms | 0.82 us |
| compiled handler, request built field by field | 447 ms | 2.23 us |
| Go, same work on `map[string]any` | 162 ms | 0.81 us |
| Node, same work on object literals | 30 ms | 0.15 us |

The compiled handler is 3.3x the interpreter on the same work. How close it is to
Go is the fragile part of this row: the same driver on a second box an hour later
read 153 ms for the literal row against 116 ms for Go, where this box reads 163
against 162, so the compiled handler is 1.0x Go on one box and 1.3x on the other
and the gap follows the machine. What travels is the ratio to the interpreter,
3.3x on the first box and 3.0x on the second.

The two compiled rows are the same handler over the same seven fields, and the
difference is how the request map is built: a map literal compiles to one call
over pre-hashed slots and constant strings, while a server building the request
field by field does seven inserts into three maps with a fresh string per key and
value. That construction costs about 1.4 us per request by subtraction, which is
why an older version of this table reported 84 ms for a row it described as the
server's construction but measured the literal one. Both rows are here now.

Node is far ahead on both boxes: a request here is three maps and five strings,
and V8's object literals are the cheapest allocation in the table.

## A server answering requests

`GET /big`, compiled handler (the default since 0.2.0), one vCPU, both servers on
the same box, alternating which one starts first each round, both restarted
between rounds, the tree's own load generator. The route builds 500 maps of five
fields and answers 33,781 bytes of JSON; the Go program does the same work and
answers the same bytes. The conditions, the full four-payload table and its
caveats are in
[BENCHMARKS.md](https://github.com/midadlang/midad/blob/main/BENCHMARKS.md), which is
the source for every number on this page.

| response | connections | midad | Go |
| --- | --- | ---: | ---: |
| 500 items, 33.7 KB | 1 | 8428 req/s | 7746 req/s |
| 500 items, 33.7 KB | 8 | 8197 req/s | 7682 req/s |
| 50 items, 3.3 KB | 1 | 49785 req/s | 45712 req/s |
| 5,000 items, 348 KB | 1 | 707 req/s | 741 req/s |

Read this as comparable to Go on this route, not as a win: ahead by 7-9% on the
smaller responses and 5% behind on a 348 KB body, because writing a large body is
slightly cheaper in Go. Two limits on what it says. One vCPU gives Go's runtime
nothing to parallelise, so this measures the cost of one request, not throughput
on a machine with cores. And Node and Rust were not re-measured in this session,
so this page gives no numbers for them.

## CPU workloads, interpreted

`midad run`, the interpreter, whole process, three runs, median, v0.2.2, measured
2026-12-06 on one vCPU:

| workload | what it does | midad | Go | Node |
| --- | --- | ---: | ---: | ---: |
| loops | 20,000,000 additions in a `while` | 356 ms | 6.2 ms | 30.9 ms |
| strcat | 200,000 string appends | 6.3 ms | 5.0 ms | 17.1 ms |
| splitjoin | split and re-join a 200,000-character string | 8.8 ms | 1.6 ms | 19.2 ms |
| lists | 20,000 `push` then a full read-back | 9.9 ms | 0.9 ms | 20.5 ms |
| maps | 20,000 `put` then `keys` | 12.6 ms | 3.1 ms | 24.7 ms |
| json | build and stringify a 2,000-record structure | 13.7 ms | 28.3 ms | 22.6 ms |
| fib | `fib(27)`, 393,000 recursive calls | 122 ms | 1.7 ms | 22.0 ms |

Against Go the interpreter is 58x slower on `loops`, 70x on `fib`, 11x on
`lists`, 5.6x on `splitjoin`, 4.1x on `maps`, 1.3x on `strcat`, and faster on
`json` (0.5x, twice Go's speed). Against Node it is faster on five of the seven.

These figures were wrong until 2026-12-06, by up to 13x, and in our favour: the
table used to say the interpreter took 4,789 ms on `loops` and 228 ms on `fib`.
That was a stale summary rather than a different measurement - the interpreter
gained a bytecode fast path and pooled call frames, `BENCHMARKS.md` records that
change in its own section, and the summary table above it was never refreshed.

A tight loop is still the interpreter's worst case, and the reason is structural:
the work is dynamic dispatch on `Value` and name lookup in scopes, not the tree
walk. That is why the compiled path exists rather than a faster tree walker.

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

| workload | native | interpreter | Go | Node |
| --- | ---: | ---: | ---: | ---: |
| loops (20M adds) | 5.7 ms | 356 ms | 6.5 ms | 37.4 ms |
| strcat (200k appends) | 0.5 ms | 6.3 ms | 5.7 ms | 21.7 ms |
| splitjoin (200k chars) | 2.9 ms | 8.8 ms | 1.7 ms | 21.1 ms |
| lists (20k push) | 0.7 ms | 9.9 ms | 1.2 ms | 23.1 ms |
| maps (20k puts) | 6.7 ms (see below) | 12.8 ms | 3.4 ms | 30.4 ms |
| json (2k records) | 1.0 ms | 13.7 ms | 29.6 ms | 24.2 ms |
| fib(27) | 1.1 ms | 122 ms | 1.7 ms | 26.4 ms |
| heavy (2e9 iterations) | 878 ms | not run | 1558 ms | 2355 ms |

The interpreter column was re-measured on 2026-12-06 and is about 7x faster on
`loops` than it used to read here, for the reason given under the CPU workloads
above; the other columns are the earlier session's, and Go re-run beside the new
interpreter column lands within 20% of the figures shown, so the ratios hold.

The native column is `midad build --native-all`, which compiles the program to C
and links it with `cc` at `-O2 -fno-math-errno -pthread -ldl` (cc 11.4.0 on this
box). It is a reference-box measurement and does not transfer: on a second box in
the same session Go stays within 5% of these numbers while the native column
moves up to 1.9x in both directions - `loops` 8.3 ms here against 5.7, `splitjoin`
1.3 against 2.9. Read the native column as one machine's result, not a property
of the language.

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
upper bounds on its speed today. C rows are unaffected. The interpreter rows have moved since for a different reason: see the CPU workloads table above.

## What these numbers are not

- One box, one vCPU, Linux. A different machine will move every absolute number;
  the ratios against Go and Node on the same box are the part worth reading.
- No multi-core result. Nothing here measures a program using more than one core,
  and `par` blocks are not benchmarked.
- No application benchmark. These are workloads written to isolate one thing -
  a loop, a map, a template, a request - not a real service under real traffic.
- `bench/score.py` summarizes the whole picture as a single speed score. As of
  2026-12-06 it reads: native backend at 0.58x the fastest of Go and Node over
  seven workloads (lower is better), interpreter at 5.18x. The median moved out
  even as the subscore moved up: `loops` is 7x faster than the figure it
  replaced, while four rows came out 15-35% slower when they were re-taken, so
  the interpreter's typical distance from the fastest of the two grew. That
  summary is computed from `BENCHMARKS.md`, so when the two disagree, the tables
  here and the file win.

The `maps` row in the whole-program table is the one that moved for a reason that
was not performance. The C backend returned `keys(m)` in hash order while the
interpreter and Cranelift return them sorted, so the same program printed `c a b`
on one path and `a b c` on the other two, and nothing refused it. Fixed in
`927e8a7`. Re-measured afterwards, the C backend is the slow one of the three at
6.7 ms, because it now pays the sort the other two already paid, and sorting
20,000 keys costs about 3 ms.

What does not work at all is a separate question, and it has its own page:
[What does not work yet](../limits.md).
