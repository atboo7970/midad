# Benchmarks

Every number here was measured on the sandbox this project is built in. Nothing
is estimated and nothing is extrapolated from a different machine.

> **Note on Cranelift rows (added with the overflow-check fix).** Every Cranelift
> native number in the tables below was measured before that backend refused
> integer overflow (see CHANGELOG, Unreleased). The cost of the checks was then
> measured directly: the same Cranelift program built by the compiler before and
> after the checks, runs interleaved, median of 7, whole process, one 1-vCPU box,
> 2026-12-04. Compare only the two columns of this table with each other.
>
> | workload | before checks | after checks |
> | --- | --- | --- |
> | loops (20M adds) | 5.8 ms | 11.0 ms |
> | heavy (2e9) | 1879 ms | 1955 ms (+4%) |
> | fib(27) | 1.4 ms | 1.4 ms |
> | strcat | 1.3 ms | 1.1 ms |
> | splitjoin | 1.6 ms | 1.6 ms |
> | lists | 0.8 ms | 0.7 ms |
> | maps | 5.2 ms | 5.1 ms |
> | json | 5.8 ms | 5.8 ms |
>
> `loops` is the only row with a large relative cost (it is a bare add loop, and
> the whole run is a few milliseconds); a separate 300-million-iteration
> add, multiply and remainder loop went from 217 ms to 327 ms (about 50%).
> The rest are within run-to-run noise. The tables below are not rewritten:
> they were taken in other sessions, so their Cranelift cells are upper bounds
> on its speed. C backend and interpreter rows are unaffected.

## GET /big, compiled handlers, one vCPU (Dec 6)

Compiled handler (`midad run --listen`, the default since 0.2.0), one vCPU, both
servers on the same box, alternating which one starts first each round, both
restarted between rounds, 1 s warm-up, 4 s per measurement, the tree's own
`bench/hosted/loadgen.c` as the client. Go 1.26.6 built from
`bench/hosted/servers.go` with `go build` and no flags: default mux, default
GOMAXPROCS, which is 1 on this box, the same payload and the same fields. Zero
errors in 56 measurements.

| response | connections | rounds | midad req/s min / median / max | Go req/s min / median / max | midad / Go |
|---|---|---|---|---|---|
| 500 items, 33,781 bytes | 1 | 10 | 8261 / 8428 / 8557 | 7649 / 7746 / 7796 | 1.09 |
| 500 items, 33,781 bytes | 8 | 10 | 7868 / 8197 / 8597 | 7610 / 7682 / 7750 | 1.07 |
| 50 items, 3,281 bytes | 1 | 4 | 49212 / 49785 / 50917 | 45303 / 45712 / 45737 | 1.09 |
| 5,000 items, 347,781 bytes | 1 | 4 | 678 / 707 / 714 | 719 / 741 / 744 | 0.95 |

The shape is a lower per-request cost in midad and a slightly cheaper large body
in Go, so the sign of the difference follows the response size. Read this as
comparable to Go on this route, not as a win.

Two limits on what it says. One vCPU gives Go's runtime nothing to parallelise,
so this measures per-request cost only, not throughput on a machine with cores.
And Node and Rust were not re-measured in this session, so this section carries
no numbers for them.

## Method

- One vCPU, Linux, `rustc` release build of `midad` (`cargo build --release`).
- Go 1.26.6, Node v22.23.5, both installed on the same box.
- Each workload exists three times in `bench/workloads/`: `NAME.md` (midad),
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

## Template rendering

A template that loops, rendered 200,000 times: a 50-row, three-column table with
a nested loop over three numbers, written as `bench/workloads/template.md` and
the same program in Go and Node, plus midad's two native backends. Whole
process, three runs each, interleaved, median, one 1-vCPU box, 2026-12-04. All
five print the same bytes, which `bench/suite.py` checks.

| implementation | median |
| --- | --- |
| midad, interpreter | 543 ms |
| midad, C backend | 302 ms |
| midad, Cranelift backend | 406 ms |
| Go 1.26.6 | 147 ms |
| Node v22.23.5 | 171 ms |

midad was about twice as slow as Go on this row (302 ms against 147 ms), and that
is a loss, not a win: this is the first benchmark row where the language is not
competitive with Go, and it is written down for that reason. The cause was in
the generated code rather than in the template compiler: every render allocated
one output buffer, and every literal and hole appended to it with a fresh
allocation (`concat` copies both sides), so one render of this table was roughly
400 allocations where Go appends into a single `strings.Builder`.

### After the render-path allocation fix

One growable buffer per render, on both native backends, pre-sized from the
template's static text, with literals copied straight in and holes formatted or
escaped straight in, so a render allocates one string and nothing per piece.
Same workload, same harness, same box, three runs each, interleaved, median,
2026-12-04, box quiet (load average 0.15):

| implementation | before | after |
| --- | --- | --- |
| midad, interpreter | 543 ms | 560 ms |
| midad, C backend | 302 ms | 131 ms |
| midad, Cranelift backend | 406 ms | 93 ms |
| Go 1.26.6 | 147 ms | 149 ms |
| Node v22.23.5 | 171 ms | 169 ms |

The C backend is 2.3x faster than it was and the Cranelift backend 4.4x. Both
now beat Go on this row, Cranelift by 1.6x (93 ms against 149 ms) and C by 1.1x,
where both were behind. The two backends used to be 302 and 406 ms against Go's
147. Go and Node sat at 147-149 and 169-171 ms across every run, so this box was
quiet and the numbers are comparable.

The first run after the C change reported the interpreter at 702 ms against 543
before, which looked like a regression in a path that had not been touched. It
was not: rerun alone on a quiet box, seven runs, the interpreter is 552, 547,
565, 577, 557, 553 and 572 ms, median 557, minimum 547, the same as before. The
702 ms came from a concurrent build on the same machine. Written down because
the first number was published here and was wrong.

Cranelift's gain is the larger one because it had two costs per piece, not one:
a fresh block per append and a refcount call on each operand. Its runtime keeps
strings in exact-size blocks (refcount, length, no capacity), so it gained a
render buffer of its own (`midad_rt_buf_new`, `buf_put`, `buf_put_escaped`,
`buf_done`), a boxed `Vec<u8>` the emitter carries through the template's
blocks, and the finished render becomes one block at the end.

### What the render costs in memory

Same workload, peak resident memory of the whole process, at three sizes, before
and after the runtime learned to free (2026-12-04). The old column is `wait4`
rusage; the new one is the peak the runtime reports itself at exit (`-DMX_STATS`
prints it with the live object count).

| renders | allocating runtime | reference counting |
| --- | --- | --- |
| 100,000 | 16.7 MB | 1.6 MB |
| 200,000 | 32.0 MB | 1.6 MB |
| 400,000 | 62.6 MB | 1.6 MB |

The left column is linear, about 160 bytes per render: every render's result
string stayed resident after the variable that held it was overwritten. The right
column is flat, and the runtime's own counter says zero live objects at exit. The
other three on the same 200,000-render workload: Cranelift 4.3 MB, Go 6.7 MB,
Node 24.6 MB.

The render buffer change cut this row from 70 MB to 32 MB at 200,000 renders (the
per-piece allocations are gone); reference counting is what made it bounded. A
value a program keeps still costs what it costs, which is the point: a list of
200,000 renders is 200,000 strings.

### What reference counting costs in time

Same box, medians of five alternating runs of the old and the new C runtime on
the same programs, so the two see the same machine conditions:

| workload | allocating runtime | reference counting |
| --- | --- | --- |
| `s1` (maps, lists, split/join, concat) | 76.6 ms | 61.6 ms |
| `template` (50-row table, 200,000 renders) | 66.3 ms | 58.5 ms |
| `heavy`, `loops`, `maps`, `strcat`, `lists`, `json`, `fib` | unchanged within noise | unchanged within noise |

Faster, not slower: the runtime now frees a temporary string instead of letting
it sit in a reused buffer's way, and `concat` can append in place when it is the
only holder of the buffer. The rows that do not allocate per iteration do not
move, which is what a reference count on a local should cost.

## A route handler through the C ABI

One map in, one map out, 200,000 times, with the request map built the way each
implementation builds one: a map literal in midad's compiled code, Go's
`map[string]any{...}` and a Node object literal. Each call also reads the body
of the response. Three runs, median, wall clock including process start,
measured 2026-12-06 by `crates/midad-native/examples/abi_handler.rs`:

```sh
cargo build --release
cargo run --release -p midad-native --example abi_handler
```

| path | time | per request |
| --- | --- | --- |
| interpreted handler (`midad run`) | 546 ms | 2.73 us |
| compiled handler, request built as a map literal | 163 ms | 0.82 us |
| compiled handler, request built field by field | 447 ms | 2.23 us |
| Go, same work on `map[string]any` | 162 ms | 0.81 us |
| Node, same work on object literals | 30 ms | 0.15 us |

The compiled handler is 3.3x the interpreter on the same work, and on this box it
is level with Go. That last part is the fragile one, so here is the same driver
on a second box an hour later:

| path | time | per request |
| --- | --- | --- |
| interpreted handler (`midad run`) | 453 ms | 2.26 us |
| compiled handler, request built as a map literal | 153 ms | 0.76 us |
| compiled handler, request built field by field | 413 ms | 2.06 us |
| Go, same work on `map[string]any` | 116 ms | 0.58 us |
| Node, same work on object literals | 28 ms | 0.14 us |

Go is what moves: 162 ms on the first box, 116 ms on the second, while the
compiled literal row went 163 to 153. So the compiled handler is 1.0x Go on one
box and 1.3x on the other, and the honest reading is "within about a third of Go,
and the gap follows the box, not the handler". The interpreter-to-compiled ratio
is the stable number: 3.3x on the first box, 3.0x on the second.

Node stays far ahead on both: V8's object literals are the cheapest allocation in
the table, and a request here is three maps and five strings.

The two compiled rows are the same handler over the same seven fields, and the
difference is entirely how the request map is built. A map literal compiles to
one `mx_map_tmpl` call over pre-hashed slots and constant strings. A server
building the request field by field from a parsed line does seven inserts into
three maps with a fresh string per key and value, and that construction costs
about 1.4 us per request by subtraction (447 minus 163 ms over 200,000 calls on
the first box, 413 minus 153 on the second). The earlier version of this table
said "each one building the request map a server builds" and reported 84 ms,
which is the literal path: the sentence described the slower construction and
the number measured the faster one. Both are here now, so nobody has to guess
which.

Neither box is the 4 December reference box: Go was 80 ms there against 162 and
116 here, so only the ratios travel. Normalised by that Go factor the literal row
is 81 ms on the first box, which is the 84 ms the older measurement reported -
the handler did not get slower, the old row just never said which construction it
measured.

Where the time went, measured by swapping one thing at a time, 2026-12-04:

| variant | time |
| --- | --- |
| request map built per call, before the map allocation change | 160 ms |
| one allocation for a map's three arrays, still 32 slots | 113 ms |
| 16 slots by default, and only the occupancy bitmap zeroed | 84 ms |
| one request map reused for every call (the handler alone) | 48 ms |

So building the request was 70% of the row and is now half of it; the handler
itself is 0.24 us per call. What is left in a request is the handler's three
lookups and the strings it builds, not the maps.

## What the `html` block cost

The `html:NAME` template block is additive, so it was measured the same way: the
same release build, the same workloads, before and after, interleaved on the same
machine, minimum of eight runs each.


> One-off measurement on a one-vCPU sandbox, 2026-12-03. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| workload | before (main) | after | 
| --- | --- | --- |
| fib (393,000 calls) | 226 ms | 226 ms |
| lists | 24 ms | 24 ms |
| maps | 23 ms | 24 ms |
| json | 19 ms | 19 ms |
| loops | 4,736 ms | 4,694 ms |
| strcat | 8 ms | 8 ms |
| splitjoin | 9 ms | 9 ms |
| `midad build --native-all` (loops.md) | 81 ms | 53 ms |

`fib` is the sensitive one: it makes one call expression per iteration, and the
first version of the dispatch - the template check inlined into `eval` - cost
5 ms there (+2.2%), reproducibly. Moving the renderer into a `#[inline(never)]`
function and gating it on one boolean ("does this program have any template?")
brought it back to the same minimum as before. The build-time number moves with
page cache, not with this change; the two builds of `loops.md` compile the same
C.

## CPU workloads (interpreted `midad run`)

| workload | what it does | midad | Go | Node |
| --- | --- | --- | --- | --- |
| loops | 20,000,000 additions in a `while` | 356 ms | 6.2 ms | 30.9 ms |
| strcat | 200,000 string appends | 6.3 ms | 5.0 ms | 17.1 ms |
| splitjoin | split and re-join a 200,000-character string | 8.8 ms | 1.6 ms | 19.2 ms |
| lists | 20,000 `push` then a full read-back | 9.9 ms | 0.9 ms | 20.5 ms |
| maps | 20,000 `put` then `keys` | 12.6 ms | 3.1 ms | 24.7 ms |
| json | build and stringify a 2,000-record structure | 13.7 ms | 28.3 ms | 22.6 ms |
| fib | `fib(27)`, 393,000 recursive calls | 122 ms | 1.7 ms | 22.0 ms |

Re-measured 2026-12-06, one session, three runs each, median, whole process, on
the v0.2.2 release binary, against Go 1.26.6 and Node v22.23.5 built from the
same sources. The previous version of this table said 4,789 ms on `loops` and
228 ms on `fib`: that was a stale summary rather than a different measurement,
and the interpreter has since had the bytecode fast path and pooled call frames
described in the next section.

Ratios against Go: loops 57x slower, fib 72x, lists 11x, maps 4.1x, splitjoin
5.5x, strcat 1.3x, json 0.48x (2.1x faster). Against Node: loops 12x and fib
5.5x slower, the other five faster.

## Interpreter after the bytecode fast path

The interpreter now compiles blocks that fit a narrow subset to a small stack
program (top-level `let`, `set`, `while`, `if`/`else`, literals, arithmetic,
comparisons and calls to pure builtins) and runs them without the tree walk.
Anything else falls back to the tree walker. User-function frames are pooled
instead of allocated per call.

Before and after, same machine, interleaved, min of 5, release builds of the
two commits either side of the change (`LTO=off` for both, so the pair is
comparable and the absolute numbers are not the LTO ones above):

| workload | before | after | change |
| --- | --- | --- | --- |
| loops (20M adds) | 2958 ms | 2214 ms | 1.33x faster |
| fib(27) | 162 ms | 152 ms | 1.07x faster |
| json | 19.2 ms | 17.7 ms | unchanged |
| maps | 21.5 ms | 19.1 ms | unchanged |
| splitjoin, strcat, lists | unchanged | unchanged | unchanged |

Program output was compared in every case and is identical. In that pair the
interpreter was still roughly 340x off Go on `loops`; the v0.2.2 release binary
does 356 ms on the same workload, 57x off Go (see the table above). What remains
is dynamic dispatch on `Value` and name lookup in scopes, not the tree walk
itself.

## Native path (`midad build --native`)

The AOT path currently compiles one function into a native executable. `fib` is
the workload that fits it:

| | midad native | midad interpreter | Go |
| --- | --- | --- | --- |
| `fib(27)` | 2.3 ms | 254.8 ms | 2.3 ms |

The native path is at parity with Go on this workload. It does not yet cover a
whole program, so it does not change any number in the table above.

## Whole-program native (`midad build --native-all`)

The `exec` block and every function it calls compile to one native executable.
Measured the same way (3 runs, median, whole process). The interpreter column was
re-measured 2026-12-06 on the v0.2.2 release binary; the native, Go and Node
columns are the earlier session's, and the native column is reference-box only
(see the note under the table):

| workload | native | interpreter | Go | Node |
| --- | --- | --- | --- | --- |
| loops (20M adds) | 5.7 ms | 356 ms | 6.5 ms | 37.4 ms |
| strcat (200k appends) | 0.5 ms | 6.3 ms | 5.7 ms | 21.7 ms |
| splitjoin (200k chars) | 2.9 ms | 8.8 ms | 1.7 ms | 21.1 ms |
| lists (20k push) | 0.7 ms | 9.9 ms | 1.2 ms | 23.1 ms |
| maps (20k puts) | 6.7 ms (see below) | 12.8 ms | 3.4 ms | 30.4 ms |
| json (2k records) | 1.0 ms | 13.7 ms | 29.6 ms | 24.2 ms |
| fib(27) | 1.1 ms | 122 ms | 1.7 ms | 26.4 ms |
| heavy (2e9 iterations) | 878 ms | not run | 1558 ms | 2355 ms |

The native column is `midad build --native-all`, which compiles the program to C
and links it with `cc` at `-O2 -fno-math-errno -pthread -ldl`. It is a
reference-box measurement and does not transfer: on a second box in the same
session Go stays within 5% of the Go column here while the native column moves up
to 1.9x in both directions (`loops` 8.3 ms against 5.7, `splitjoin` 1.3 against
2.9). Read the native column as one machine's result, not a property of the
language.

### Map keys are ordered, and the old maps row was not like for like

The C backend returned `keys(m)` in hash order while the interpreter and the
Cranelift runtime return them sorted, so the same program printed `c a b` on
one path and `a b c` on the other two. Nothing refused. Fixed in 927e8a7, and
the differential test now prints the keys instead of only their count.

That changes the maps row. Re-measured 2026-12-06, one session, five runs each,
median, whole process, v0.2.2 release binary: interpreter 12.8 ms, C 6.7 ms, Go
3.1 ms, Node 23.6 ms. The C backend is the slow one of the three here, because it
now pays the sort that the interpreter and Cranelift already paid, and sorting
20,000 keys costs about 3 ms. Cranelift was not re-measured in that session; its
last figure is 7.3 ms on 4 December.

Measured on 4 December, isolating the parts: the same 20,000 puts with one
constant key cost C 0.71 ms,
Cranelift 0.85 ms, Go 1.09 ms, all at the startup floor, so the insert itself
is not the gap. Distinct keys cost C 5.7 ms, Cranelift 3.8 ms, Go 4.0 ms. The
Cranelift put path is therefore level with Go, and its remaining 2.9 ms is the
sort that ordered keys require. The C put path is the one with slack, about
1.9 ms of key allocation, and it has not been worked on.

The Go column is not like for like on this row: a Go map iterates in no
particular order and the Go program never sorts, so it is doing less work.

All of it: one vCPU, whole process including startup, min of 3 runs, Go 1.26
and Node 22 on the same machine, native backend built with the overflow checks
that are on by default. Read the ratios as a shape, not as portable numbers:
another machine will move every one of them.

Against Go the compiled backend now wins six of eight (loops 1.14x, strcat
11.4x, lists 1.7x, json 29.6x, fib 1.55x, heavy 1.77x), ties on maps (1.03x
slower) and loses on splitjoin (1.7x slower). Against Node it wins all eight,
by 2.7x to 43x. The interpreter is a different story: it beats Go on strcat and
json, and loses badly on loops and fib: the ratios are in the CPU workloads
table above, against that table's Go column (6.2 ms on `loops`, where the Go
column here, from the earlier session, says 6.5 ms). Two ratios used to be
quoted in this paragraph as 379x and 63x. They matched no table on this page and
were left over from the 3,438 ms `loops` figure this file records further down as
an earlier measurement, so they are gone.

An earlier session, on Dec 3, measured the interpreter before and after the scope
change described below; the interpreter column in the table above is the later
2026-12-06 session, not that one. On the same one-vCPU box, min of 3, the Dec 3
change was worth: loops 4465 -> 2934 ms (1.52x), fib 225 -> 157 ms (1.43x), lists
24 -> 19 ms (1.25x), maps 23 -> 20 ms (1.15x), strcat 8 -> 7 ms, splitjoin 9 -> 9
ms, json 19 -> 18 ms. At that point the interpreter was still 60x to 390x off Go,
so that was a first step, not a fix; the bytecode fast path described below has
since taken `loops` to the 356 ms in the table above.
| heavy (2,000,000,000 iterations) | 2292 ms | not run in that session | 1586 ms | 2364 ms |

The first seven rows are milliseconds, so a large part of each Go time there is
process startup and the ratios mean "same order". The `heavy` row exists to
remove that: two billion iterations, about two seconds of work, no startup
component. **On that row the Cranelift path is 1.44x slower than Go** (2292 ms vs 1586 ms,
the session this table was taken in). That sentence was written when Cranelift
was the only native path and it is out of date for the default one. Re-measured
on Dec 4, 2026, one vCPU, three runs interleaved, median, whole process, output
checked equal across all four (3428571430): **C backend 700 ms, Go 1086 ms, Node
1806 ms, Cranelift 1973 ms.** So today the default native build (C backend) is 1.55x
faster than Go on sustained arithmetic and the Cranelift path is 1.8x slower, and
the machine moves Go itself between sessions (1586 ms then, 1086 ms now), so
compare only the four numbers taken together. The interpreter runs `heavy` in
about 46 s (one run, wall clock, same box), down from the 70.7 s it took before the
fusions; read it as an order of magnitude, not a benchmark. The interpreter work itself was measured on the 20M-iteration
shape of the same loop, interleaved medians before and after the fusions: 1412.9 ms -> 702.5 ms.

### Where the 1.5x goes (measured, not guessed)

Three measurements, same machine, same 2e9 iterations:

| variant | midad native | Go | C, `cc -O2` |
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

## Interpreter scopes

A loop body used to look every variable up in a `HashMap` keyed by name, and
push a fresh map per iteration. Scopes are now short association lists scanned
from the newest binding, which removes the string hashing from the hottest path
in the interpreter and costs no allocation for an empty scope. The numbers above
are that change, measured on the same machine.


## What changed on Dec 3 (native backend)

Three measured steps, each on the same box, min of 3-5 runs:

- **`split()` allocation**: it took a list node, a growing item array and one
  string header per piece. Now it counts pieces first and takes one allocation
  for the whole result. splitjoin 4.5 -> 3.8 ms.
- **Value representation**: a value carried every payload field inline, so a
  list of 200 string pieces touched 80 bytes per piece against Go's 16. The
  payload is now a tagged union of 16 bytes. splitjoin 3.7 -> 2.7 ms, maps
  5.7 -> 4.1 ms, lists 0.9 -> 0.7 ms, json 1.2 -> 0.9 ms, heavy 1545 -> 878 ms.
- **Map growth**: maps start at 32 slots and grow by four, so 20k puts rehash
  five times instead of twelve. maps 4.1 -> 3.4 ms.

Separately, the release profile now uses thin LTO and one codegen unit. That
only affects the Rust binary, not the C backend, and it costs build time (about
five minutes from cold instead of half a minute). Measured on the interpreter:
fib 129 -> 108 ms, maps 17 -> 14 ms, json 14 -> 11 ms, loops 2632 -> 2464 ms.

## The C backend (`midad build --backend c`)

The typed program is emitted as C and compiled with `cc -O2`, so an optimizing
compiler does instruction selection, strength reduction and register
allocation. This is the default for `midad build --native-all` when `cc` is on
`PATH`; a program it cannot compile falls back to the Cranelift path with a
line saying so, and `--backend cranelift` forces the old path. Same workloads, same machine, three runs, median, whole process:

| workload | Cranelift | C backend | Go | Node |
| --- | --- | --- | --- | --- |
| heavy (2e9 iterations) | 2299 ms | **772 ms** | 1580 ms | 2379 ms |
| json (5,000 object lookups) | 8.0 ms | **1.0 ms** | 29.9 ms | 27.1 ms |
| strcat (5,000 appends) | 1.2 ms | 0.6 ms | 6.4 ms | 21.9 ms |
| lists (20k push + read back) | 1.1 ms | 0.9 ms | 1.2 ms | 26.3 ms |
| fib(27) | 1.4 ms | 0.8 ms | 2.0 ms | 28.7 ms |
| splitjoin (200 splits + joins) | 2.7 ms | 3.2 ms | 2.0 ms | 22.6 ms |
| maps (20k puts) | 6.0 ms | 6.0 ms | 3.5 ms | 31.8 ms |
| loops (20M adds) | 6.2 ms | 0.4 ms (folded at compile time) | 6.4 ms | 37.2 ms |

**Re-measured Dec 3, with overflow checks on by default:** `heavy` takes 1543 ms
checked and 1393 ms with `MIDAD_C_UNCHECKED=1`, min of 5 runs on the one-vCPU
sandbox. So the safety checks cost about 11% on the most arithmetic-heavy
workload. The 772 ms in the table above was taken earlier without those checks
and does not reproduce on the same box today; the ratio between the two new
numbers is the part to trust.

Every row prints the same line as the interpreter and as Go; `bench/suite.py`
fails loudly on a mismatch, and `crates/midad-native/tests/c_backend.rs` rebuilds
the whole suite through the C backend in CI and checks the values.

On `heavy`, the one workload with seconds of real work and no startup
component, the C path runs in 772 ms (runs ranged 723-814) against Go's 1580 ms:
**2.0x faster than Go**, and 3.0x faster than our own Cranelift path. `json` is
30x faster than Go's `encoding/json` because `json_get` scans for one key
instead of parsing the document, and `strcat` is about 10x faster because the
backend proves the appending variable is the only holder of its buffer and
grows it in place. Two rows are still slower than Go: `splitjoin` (3.2 vs
2.0 ms) and `maps` (6.0 vs 3.5 ms). Both allocate more per element than Go does
and neither has been tuned yet.

The `loops` row is not a runtime comparison: GCC proves the loop has no
observable effect and folds it to a constant, so 0.4 ms is compile-time work,
not execution. It is reported that way instead of as a win.

Coverage: numbers, booleans, strings, lists, maps, options, results, `print`,
`if`/`while`, `if let`, `?`, assignment, calls between functions, and the
builtins `len`, `str`, `int`, `float`, `split`, `join`, `push`, `at`, `put`,
`get`, `keys`, `json_get`, `unwrap_or`, `Some`, `Ok`, `Err`, `is_some`,
`is_none`, `is_ok` and `is_err`. All eight CPU workloads compile whole-program.
What is refused, by name and never silently miscompiled: `state` blocks, `ai`
blocks, routes, commands and FFI. A dynamic value (an option payload, `at`,
`get`) coerces to the static type its use demands at a call boundary or in
arithmetic.

The in-place append is decided by a small dataflow pass over each function
(`analyze_block` in `c_backend/analyze.rs`): a variable is a proved sole owner when it
came from a concatenation and has not been read since, with loops analysed to a
fixpoint. Any read clears the proof, so `let t = s; s = s + "x";` still leaves
`t` holding the old value, and there is a test for exactly that. A string we did
not allocate (a literal, or a view into one) is never grown in place.

Two limits worth stating:

1. It needs a C compiler at build time (`cc` on PATH). That is a real
   deployment dependency.
2. There is no collector. Peak memory is fine where the backend can reuse
   buffers (`strcat` is 1.3 MB against Go's 8.3 MB) and higher where it cannot
   (`maps` 8.1 MB against 3.8 MB, `splitjoin` 6.0 MB against 3.0 MB).

### Safety checks in generated code (measured)

C gives no safety net of its own, so the question is what a net costs. The C
backend can emit checked integer arithmetic (`MIDAD_C_CHECKS=1`, off by default):
overflow traps instead of wrapping, and division by zero traps with a message
instead of a hardware fault. Bounds on `at` and map lookups are checked in both
modes already, by returning `None`.

Min of three runs, whole process, same box:

| workload | checks off | checks on | cost |
| --- | --- | --- | --- |
| heavy (2e9 iterations) | 780 ms | 837 ms | +7.3% |
| fib(27) | 0.61 ms | 0.98 ms | +0.37 ms |
| loops (20M adds) | 0.33 ms | 5.54 ms | the compiler can no longer fold the loop away |
| lists (20k push) | 0.67 ms | 0.66 ms | none: bounds already checked |
| maps (20k puts) | 5.94 ms | 5.78 ms | none: lookups already checked |

So checked arithmetic costs about 7% on the one workload with seconds of real
work, and nothing on the collection rows, where the checks were already there.
The `loops` row is the interesting one: 5.54 ms is the honest cost of the loop
actually running, and it is still faster than Go's 6.4 ms for the same work.

`crates/midad-native/tests/c_backend.rs` builds a division by zero with checks on
and asserts it traps with a message and a non-zero exit, so the net is tested
rather than asserted.

## HTTP server

`bench/health.md` served by `midad run`, against Go `net/http` and Node `http`
serving the identical `{"ok":true}` body on `/health`. 5 seconds per run,
keep-alive connections, load generated by `crates/midad-bench` (std only), three
runs per cell, median, the three servers interleaved in one session.


> One-off measurement on a one-vCPU sandbox, 2026-12-04. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| connections | midad | Go | Node |
| --- | --- | --- | --- |
| 1 | 81,422 req/s | 59,052 req/s | 43,237 req/s |
| 8 | 90,803 req/s | 69,757 req/s | 46,758 req/s |

Zero errors in every run. Server CPU per request, from the server process's own
`utime + stime` in `/proc` divided by the requests served, so the client is
excluded: 8.2 us at one connection and 7.4 us at eight, against Go's 12.4 and
10.6 us.

Absolute throughput on this one-vCPU machine moves between sessions. The table
that stood here before read 69,434 req/s for midad and 58,313 for Go at one
connection; in the session above the same unchanged Go server measured 59,052,
and midad measured 53,538 before the changes described below. Read a table, not
a row across tables.

### Where a request's CPU went

Measured by building stripped-back variants beside the real server, running them
with the same load generator, and reading each server's own CPU per request from
`/proc`. One connection, per request:

| variant | CPU per request |
| --- | --- |
| a fixed response from hyper's http1 server, no framework | 5.3 us |
| the same response through an axum Router | 6.2 us |
| plus parsing the query, headers and body | 6.9 us |
| plus the `spawn_blocking` hop | 11.1 us |
| the real server before the changes | 15.2 us |
| after the inline path, still on axum | 9.6 us |
| after dropping axum for hyper's service | 8.2 us |

Three things came out of that ladder, in the order they were taken:

- **The thread hop.** Every request used to go through `spawn_blocking`, which
  cost 4.2 to 5.0 us of CPU, 28% of the request. A request now runs inline on
  its task when the interpreter lock is free, and goes to the pool when the
  lock is contended or when the program has shown a handler slower than 1 ms.
  The pool path re-arms that verdict, so a slow program stays in the pool
  instead of returning inline every thousand requests to stall the worker
  again. Worth 38% of throughput and 37% of the CPU per request, measured
  against the old binary in one session (53,538 req/s and 15.2 us against
  73,962 req/s and 9.6 us).
- **The framework.** axum's Router cost 0.9 us per request over hyper's own
  http1 service, and the server only ever used `Router::fallback`, so axum is
  gone: `serve.rs` runs a hyper http1 service directly and axum is no longer a
  dependency. Worth another 13% of throughput and 15% of the CPU (72,021 req/s
  and 9.8 us against 81,570 req/s and 8.3 us).
- **What is left.** The hyper floor is 5.3 us of the 8.2. The interpreter slice
  is about 2.5 us: the lock, the route match, the request map the route sees,
  running the route and serialising the response. Serialising measured 0.4 us,
  so the allocations in the request path are the next target, not the JSON
  writer.

A slow route still cannot hold the only worker, which is what the pool was
added for: a static file took 433 ms behind a 481 ms route before it. Checked
again after both changes: an 800 ms route running in the pool answered while a
static file was served in 1.1 ms.

## All three backends on every workload, re-taken 4 December 2026

The tables above were taken in earlier sessions and some of their rows no longer
reproduce here. This one was taken in a single session, the four implementations
interleaved, three runs per cell, median, whole process, identical output on
every row. It supersedes the older time tables for these seven workloads.

| workload | interpreter | native (Cranelift) | native (C) | Go | Node |
| --- | --- | --- | --- | --- | --- |
| 20,000,000 additions | 935 ms | 12.7 ms | 8.8 ms | 7.6 ms | 57.9 ms |
| `fib(27)` | 138 ms | 2.4 ms | 1.6 ms | 2.5 ms | 32.1 ms |
| 200,000 string appends | 6.6 ms | 1.6 ms | 0.6 ms | 7.4 ms | 26.0 ms |
| 20,000 pushes into a list | 17.5 ms | 1.3 ms | 0.9 ms | 1.6 ms | 30.2 ms |
| 20,000 puts into a map | 18.9 ms | 7.5 ms | 5.4 ms | 5.2 ms | 35.2 ms |
| building 2,000 JSON records | 16.1 ms | 10.4 ms | 1.5 ms | 40.5 ms | 35.1 ms |
| 200 splits and joins | 8.9 ms | 2.9 ms | 2.7 ms | 2.5 ms | 30.2 ms |

Both native backends built all seven programs; neither refused a workload. What
they refuse is routes and commands, so no server can be compiled yet, and every
HTTP number in this file is the interpreter.

Against Go, compiled midad is ahead on fib (1.6x), json (27x), strcat (12x) and
lists (1.8x), and level within the noise of a shared core on loops, maps and
splits. The interpreter is ahead on json (2.5x) and strcat (1.1x), and behind
everywhere a loop or a call dominates: loops 122x, fib 55x, lists 11x, maps 3.6x,
splitjoin 3.6x. Rows under 3 ms are mostly process startup and are not
throughput claims.

The interpreter column moved on 4 December 2026: the bytecode loop stopped
routing integer operators through the generic `binop` dispatch, which took loops
from 2092 ms to 935 ms with identical output. `fib` did not move, because it is
call-dominated rather than arithmetic, and that is the next piece of work.

## The aggregate copy, before and after

The first run of this suite showed `lists` at 9549 ms and `maps` at 12264 ms, and
the cause was not interpreter overhead. Every builtin call cloned its arguments,
so `push` and `put` copied the whole collection on every call: each operation was
O(n) and any loop building a collection was O(n^2). The fix keeps aggregates in
shared `Arc` values, and the interpreter now takes a bare variable out of its
slot to mutate it in place instead of cloning it into the argument vector. A
copy taken before the mutation still keeps the old contents, so value semantics
are unchanged, and the tests in `crates/midad-core/tests/runtime.rs` pin that.


> The *after* column is reproducible with `python3 bench/suite.py`. The *before* column is a one-off measurement on a one-vCPU sandbox, 2026-12-03, taken on the pre-fix tree; no script produces it and no claim is made that it reproduces.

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
2. **midad is competitive where the work is inside a builtin** rather than in the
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

| workload | midad interpreter | midad native (Cranelift) | midad native (C) | Go | Node |
| --- | --- | --- | --- | --- | --- |
| loops (20M adds) | 3374 ms / 12.7 MB | 7 ms / 2.2 MB | 0 ms / 1.3 MB | 6 ms / 1.8 MB | 32 ms / 50.0 MB |
| strcat (200k appends) | 6 ms / 12.7 MB | 1 ms / 2.1 MB | 0 ms / 1.3 MB | 6 ms / 8.3 MB | 17 ms / 43.6 MB |
| splitjoin | 7 ms / 12.7 MB | 2 ms / 3.7 MB | 3 ms / 6.0 MB | 2 ms / 3.0 MB | 19 ms / 44.3 MB |
| lists (20k push) | 18 ms / 12.7 MB | 1 ms / 2.5 MB | 1 ms / 2.5 MB | 1 ms / 2.5 MB | 23 ms / 50.8 MB |
| maps (20k puts) | 17 ms / 12.6 MB | 5 ms / 3.4 MB | 6 ms / 8.1 MB | 3 ms / 3.8 MB | 26 ms / 53.0 MB |
| json (2k records) | 13 ms / 12.6 MB | 8 ms / 2.2 MB | 1 ms / 1.8 MB | 29 ms / 7.1 MB | 23 ms / 44.5 MB |
| fib(27) | 167 ms / 12.6 MB | 1 ms / 2.2 MB | 1 ms / 1.3 MB | 2 ms / 1.8 MB | 20 ms / 49.1 MB |

The C column is 1.3-2.5 MB on the numeric, list and string rows, because the
binary links only libc: no Rust runtime, no runtime crate. It is higher where a
loop builds many short-lived values that nothing reclaims (maps 8.1 MB,
splitjoin 6.0 MB); that is the trade for not having a GC at all.


| runtime | startup (hello) | artifact | artifact size |
| --- | --- | --- | --- |
| midad, interpreter | 5.4 ms | `target/release/midad` | 9.4 MB |
| midad, native (Cranelift) | 0.5 ms | native `hello` binary | 1.2 MB |
| midad, native (C backend) | 0.3 ms | C `hello` binary | 0.02 MB |
| Go | 0.7 ms | Go `hello` binary | 2.3 MB |
| Node | 19.7 ms | 21 B script + node runtime | 119.1 MB |

The native binary is smaller than the Go one because it is linked with `-s`:
without stripping it is 5.6 MB, since it carries the Rust standard library and
the midad runtime plus symbols. 1.1 MB stripped is the number that ships.

HTTP server, 3,000 requests over 8 connections against the same `/health` route
in each runtime. CPU is the server process tree's own `utime + stime` from
`/proc`, divided by the requests served, so it excludes the client.

| server | idle RSS | RSS after load | CPU per request | requests/s |
| --- | --- | --- | --- | --- |
| midad | 4.8 MB | 5.1 MB | 0.033 ms | 8206 |
| Go `net/http` | 6.6 MB | 12.2 MB | 0.030 ms | 8182 |
| Node `http` | 46.0 MB | 59.1 MB | 0.190 ms | 2976 |

The CPU column predates the inline path in the HTTP section above, where the
same server's own CPU per request measured 9.6 us at one connection and 8.8 us
at eight, against Go's 12.1 and 10.2, in a keep-alive run rather than through
the Python client used here. So the first bullet below describes the binary as
it was; this table is kept as measured until it is re-taken as a whole.

What this says, and what it does not:

- midad serves the same route at Go's CPU cost (0.033 vs 0.030 ms per request,
  inside the noise of a shared core) and holds a fifth of Node's per-request
  CPU and a third of its memory.
- midad uses less memory than Go here because Go's collector keeps a larger heap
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
- `midad run` executes the interpreter; `midad build --native-all` compiles the
  typed subset whole-program. Resource numbers above say which path each column
  is, and `n/a` means the native backend refuses that workload today.
- midad parses and type-checks the source at startup, a few milliseconds that are
  included in its times and that a compiled Go binary does not pay.
- No claim that midad is faster than Go across the language. The C backend is
  2.0x faster than Go on `heavy`, a sustained numeric loop, and 30x faster on
  the single-key JSON lookup; it is slower than Go on strcat, maps and
  splitjoin, with the reason for each given above. The Cranelift path is level
  with Go on small programs and 1.45x behind on `heavy`. The interpreter is
  behind on most rows. All of it is measured on one vCPU, not projected.
- Memory and CPU figures are one run of a 1 vCPU sandbox. Treat them as ratios
  between the four runtimes on identical conditions, not as absolute numbers.

## `par`: what the parallel form costs on one core

`par i in A..B with total { ... }` splits independent iterations across worker
threads (pthreads in the C backend) and sums each worker's copy of the
accumulator at the end. The interpreter runs the same loop serially and prints
the same integer.

The speedup cannot be measured here: this sandbox has one vCPU. What can be
measured is what the parallel form costs when there is nothing to gain, and
that is the number below. Four programs, all in the tree, all printing `3428571430`: `heavy.md` (constant
bound, in `main`), `heavy_bound.md` (the bound in a variable), `heavy_fn.md` (the
loop and its bound inside a function) and `heavy_par.md` (the `par` form). Built
through the C backend at `-O2` and timed with `bench/rusage.c`, which reports the
child's own peak RSS:

```sh
for f in heavy heavy_bound heavy_fn heavy_par; do
  midad build --native-all --backend c bench/workloads/$f.md -o /tmp/$f
done
cc -O2 -o /tmp/rusage bench/rusage.c
for f in heavy heavy_bound heavy_fn; do /tmp/rusage /tmp/$f; done
MIDAD_THREADS=1 /tmp/rusage /tmp/heavy_par
MIDAD_THREADS=8 /tmp/rusage /tmp/heavy_par
```

Three runs each, 2026-12-06, one vCPU, whole process:

| form | wall time | peak RSS |
| --- | --- | --- |
| `while` loop, constant bound, in `main` | 1,555-1,559 ms | 1.34 MB |
| `while` loop, runtime bound, in `main` | 1,555-1,582 ms | 1.34 MB |
| `while` loop, runtime bounds, in a function | 1,660-1,665 ms | 1.28-1.30 MB |
| `par`, `MIDAD_THREADS=1` | 1,764-1,770 ms | 1.59 MB |
| `par`, `MIDAD_THREADS=8` | 1,771-1,777 ms | 1.72 MB |

This box runs the whole table about twice as slowly as the one the first version
used (1,555 ms here against 727 ms there for the same program), so only the
ratios travel. The `par` form costs 13% more than the plain `while` loop at one
thread and 14% more at eight, against the 33% the 3 December run recorded. The
earlier figure is kept in this history rather than deleted, but it does not
reproduce today, and the smaller number is the one to quote.

What this does not say: anything about speedup on more than one core. The only
honest statement about that is that it has not been measured.

## `split`: measured and rejected (string views)

`split` is the one workload where the native path is clearly behind Go:
`splitjoin` runs 1.86 ms against Go's 1.40 ms. The obvious suspect is the copy:
each piece is `malloc`ed and its bytes copied out of the haystack, 200 pieces per
iteration. So the pieces were changed to views - a 40-byte block holding a
pointer into the parent string, an offset, a length, and a reference count, with
the parent kept alive until the last view is released. No bytes move.

It is slower. Same machine, same workload, min of 9 interleaved runs, whole
process:


> One-off measurement on a one-vCPU sandbox, 2026-12-04 as the file's history records it. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| string representation | wall time |
| --- | ---: |
| copies, per piece `malloc` (current) | 1.86 ms |
| views, per piece `malloc`, parent refcounted | 2.14 ms |
| Go 1.x, `strings.Split` + `strings.Join` | 1.40 ms |

40,000 pieces (200 pieces x 200 iterations) means 40,000 parent incref/decref
pairs, and each one is a branch on a tag plus a non-atomic counter in a different
cache line from the bytes. The pieces average ten bytes, so the copy it replaces
is a `memcpy` of ten bytes and a `malloc` that the view still pays. The copy was
never the cost, so removing it removes nothing and adds indirection to every
read.

The change was reverted, not tuned. A size threshold (view only pieces over, say,
32 bytes) would leave this workload entirely on the copy path, which is an
admission that the idea does not apply where the gap is.

**What the gap actually is.** A midad string is a heap object: pointer, length,
refcount. A Go string is a value pair, so `strings.Split` writes one slice header
per piece into a single backing array and never touches the allocator. Closing
this gap means changing the string representation itself - inline small strings,
or (pointer, length) pairs passed by value - not changing what `split` returns.
That is a whole-runtime change with its own measurement, and it is not in this
note as a plan, only as the reason the view experiment could not have worked.

## The interpreter's counter loop (measured)

The `loops` workload is 20 million iterations of `sum = sum + i; i = i + 1;`.
On the tree walker each of those statements is a `Load`, a `PushK`, an `Add` and
a `Store` in the bytecode fast path, plus a `Tick` for fuel. The counter pattern
is now one instruction (`AddConst`): `n = n + <int or float literal>` where the
same variable is the target, which is what a counter is.

Interleaved min of 3 runs per workload on the same vCPU, whole process, same
binaries before and after:


> One-off measurement on a one-vCPU sandbox, 2026-12-04. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| workload | before | after | change |
| --- | ---: | ---: | ---: |
| `loops` (20M additions) | 1973.3 ms | 1686.0 ms | -14.6% |
| `maps` | 16.8 ms | 15.2 ms | -9.7% |
| `strcat` | 5.3 ms | 4.8 ms | -9.5% |
| `splitjoin` | 7.4 ms | 6.9 ms | -6.9% |
| `lists` | 15.6 ms | 14.8 ms | -5.0% |
| `json` | 13.9 ms | 13.4 ms | -4.1% |
| `fib` (27) | 120.8 ms | 122.3 ms | +1.3% (recursion, no counters: noise) |

Every program printed the same value before and after. Go's `loops.go` on the
same machine is 6.1 ms, so the interpreter is still about 276x slower on this
workload against the 323x it was. The remaining gap is not instruction count: it
is that a Go loop is a handful of machine instructions and this is a dispatch
loop over tagged values. Closing it needs a different execution model, not a
peephole.

## The loop test, fused (measured)

`while (i < 20000000)` compiled to a `Load`, a `PushK`, a compare and a
`JumpIfFalse` on every iteration. `CmpJump` makes an `ident <op> literal` test
one instruction, for `<`, `<=`, `>`, `>=`, `==` and `!=`.

Interleaved min of 3 runs (`loops`) and 2 (`the rest`), same machine, same
binaries:


> One-off measurement on a one-vCPU sandbox, 2026-12-04. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| workload | before | after | change |
| --- | ---: | ---: | ---: |
| `loops` (20M additions) | 1777.9 ms | 1589.6 ms | -10.6% |
| `strcat` | 5.9 ms | 5.6 ms | -5.3% |
| `splitjoin` | 7.4 ms | 7.1 ms | -3.2% |
| `lists` | 16.0 ms | 15.5 ms | -3.1% |
| `maps` | 16.0 ms | 15.8 ms | -1.3% |

Same output on every workload. Together with the counter fusion, `loops` went
from 1973.3 ms to 1589.6 ms, -19.4%, and Go on the same machine is 6.1 ms, so
the interpreter is about 260x slower on a loop that Go turns into a handful of
machine instructions. Two peepholes do not close that, and this note does not
claim they do.

## Re-measurement, 2026-12-04

Every number in the README performance section re-measured in one session on
the same single-vCPU sandbox, Go 1.26.6, Node v22.23.5, `bench/suite.py` and
`crates/midad-bench` unchanged. Workloads were split into three batches
(`strcat splitjoin lists`, `maps json fib`, `loops heavy`) to fit a per-run
time limit; each cell is still a median of three runs of the same binaries.

| workload | interpreter | Cranelift | C backend | Go | Node |
| --- | --- | --- | --- | --- | --- |
| loops (20M adds) | 1641 ms | 6.3 ms | 5.6 ms | 6.3 ms | 36.7 ms |
| fib(27) | 108.4 ms | 1.2 ms | 1.1 ms | 1.7 ms | 23.7 ms |
| strcat (200k) | 5.1 ms | 1.1 ms | 0.4 ms | 5.3 ms | 18.8 ms |
| splitjoin (200k) | 6.9 ms | 2.0 ms | 1.8 ms | 1.7 ms | 22.0 ms |
| lists (20k) | 13.9 ms | 0.8 ms | 0.7 ms | 0.9 ms | 23.1 ms |
| maps (20k) | 13.5 ms | 5.5 ms | 3.3 ms | 3.2 ms | 26.8 ms |
| json (2k records) | 11.7 ms | 6.9 ms | 1.0 ms | 28.5 ms | 25.4 ms |
| heavy (2e9) | n/a | 2276 ms | 875 ms | 1589 ms | 2420 ms |

`heavy` gives 1589 / 875 = 1.82x for the C backend against Go, and 2276 / 1589
= 1.43x the other way for Cranelift. The README's earlier "2.0x" came from a
session that measured 772 ms against 1576 ms; the same workload, binary family
and machine gave 875 ms against 1589 ms here. Both are real runs; 1.8x is what
reproduces, so the README states 1.8x and names the spread.

Two interpreter rows moved a lot against the older tables in this file (loops
3438 ms, fib 172.8 ms, lists 19.1 ms in the README's previous table; 1641,
108.4 and 13.9 here). The interpreter changed between those sessions, so the
older rows are history, not contradiction; the README table is the current one.

### Re-run after the rename, same day

Every frontmatter key in the repository moved from `mdx:` to `midad:`. The
parser treats the old key as an alias, so this should not touch a number; it was
re-measured anyway, `loops` and `heavy` through `bench/suite.py` unchanged,
median of three.

| workload | interpreter | Cranelift | C backend | Go | Node |
| --- | --- | --- | --- | --- | --- |
| loops (20M adds) | 1802 ms | 5.8 ms | 5.7 ms | 6.3 ms | 38.2 ms |
| heavy (2e9) | n/a | 2291 ms | 901 ms | 1562 ms | 2375 ms |

Nothing moved beyond run-to-run noise: Cranelift, C, Go and Node all sit within
3% of the table above, and `heavy` gives 1562 / 901 = 1.73x for the C backend
against Go, where the session above gave 1.82x. The interpreter's `loops` row
came out at 1802 ms against 1641 ms, 10% slower on a single re-run; the
interpreter was not changed by the rename, so that is the machine. Parity was
re-run too and is identical: 4 of 4 buildable examples agree on the interpreter
and both native backends, the 5 server examples stay interpreter-only by
design, and `plain.md` is refused on every path.

### HTTP, re-run and not reproduced

Same `bench/health.md`, same Go `net/http` and Node `http` servers, same
`crates/midad-bench`, 4 seconds per run, three runs per cell, zero errors.

| connections | midad | Go | Node |
| --- | --- | --- | --- |
| 1 | 73,548 req/s | 105,600 req/s | 86,157 req/s |
| 8 | 93,681 req/s | 121,708 req/s | 98,677 req/s |

Re-run once more after the rename, same servers and same load generator, three
4-second runs per cell, medians: midad 73,073 / 95,126 req/s, Go 105,457 /
122,180, Node 89,425 / 96,084 at one and eight connections. That is within 2% of
the table above, so the table stands: midad is 1.44x behind Go at one
connection and 1.28x behind at eight, and marginally behind Node at eight.

The earlier table in this file (69,434 / 58,313 / 39,131 at one connection and
78,118 / 69,961 / 45,426 at eight) put midad first. That does not reproduce:
today midad is 1.30x behind Go at eight connections and 1.44x behind at one,
and marginally behind Node at eight. The servers and the load generator are
unchanged, so the difference is either the machine's state or a Go/Node runtime
that got faster; either way the README now reports the numbers that reproduce.

## Native route handlers over a real socket

`midad run --native-handlers app.md` (built with `--features native-handlers`)
compiles the program's route handlers to a shared library with the C backend and
calls them from the same server. Dec 4, 2026, one vCPU, release build, a C
keep-alive client on the same box, 50,000 requests per run (3,000 for the heavy
route), three runs, whole request including the socket. Go is `net/http`, Node is
`http`, each with an equivalent handler. Server and client share the one core,
so read the numbers as relative.


> One-off measurement on a one-vCPU sandbox, 2026-12-04, the conditions described in the paragraph below. No script in this repository produces this table, so it carries no reproducibility claim: it is a record of one session's numbers.

| route | midad, interpreted handler | midad, native handler | Go | Node |
| --- | --- | --- | --- | --- |
| `GET /links/42?q=x` (tiny handler) | 8.0 us/req | 8.4 us/req | 8.9 us/req | 10.2 us/req |
| `GET /w` (20,000-iteration loop) | 3,551 us/req | **62 us/req** | 41 us/req | 156 us/req |

What that says, plainly: on a tiny handler the request is the HTTP stack, and a
native handler does **not** help. It is 5% slower here (8.4 vs 8.0 us), because
copying the request map into the library and the response map back out costs a
little more than the interpreter spends running a three-line handler. The gain is
for handlers that do real work: the heavy route is 57x faster than interpreted and
2.5x faster than Node, and still 1.5x slower than Go (checked integer arithmetic
and floor division are in that loop). Both midad servers on the tiny route are in
the same range as Go and Node, not clearly ahead: the gaps there are 5% to 25%, on
one core, with the client on it too.

### Native handlers after the request-path work (Dec 4)

Same route as above (`GET /links/42?q=x`), one vCPU, client on the same core,
C keep-alive client, 50,000 requests per run, three runs interleaved. Each run is
shown as µs per request.

| server | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| midad native (before this change, measured earlier) | 8.4 | 8.5 | 8.4 |
| midad native (after) | 7.1 | 7.0 | 7.0 |
| midad interpreted | 8.0 | 8.0 | 8.0 |
| Go net/http | 8.7 | 8.9 | 8.6 |
| Node http | 14.1 | 12.2 | 10.0 |
| bare hyper + tokio, constant response (earlier session) | 5.3 | | |
| C blocking server, constant response (earlier session) | 4.4 | | |

What changed: the library is handed the method, path, params, query, headers and
body as borrowed slices and fills reused maps, instead of the server building a
request map and the bridge copying it. The fast path applies only when the route
has a handler, no `before` block exists and a backend is loaded; everything else
takes the unchanged interpreter path.

What this says: on this row native midad is faster than Go and Node and the
interpreter. It is still behind a bare hyper server and a C server, because the
HTTP stack and the server's own per-request work are most of the 7 µs. The Go
and Node handlers compute the body length as 0 and midad's as 4 (a test-handler
difference); the work is otherwise the same. The Go number moves between
sessions, so only numbers taken together here are comparable. Single core,
loopback, keep-alive only. Not measured on a Mac.

Rejected experiment, same day: not building the header map at all moved the
native tiny route from 7.0 to 6.9 us/req (runs 7.1, 6.9, 6.9). With a client
that sends few headers the map is not the cost, so the server's request
handling was left as it is. A browser-sized header set was not measured.

### Browser-sized request (ten headers, Dec 4)

Same route and method as above, but the client sends a Safari-style request:
ten headers including a long user-agent, accept, accept-language,
accept-encoding, a cookie and four sec-fetch/upgrade headers. 50,000 requests,
three interleaved runs, us/req:

| server | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| midad native | 15.7 | 15.3 | 15.2 |
| midad interpreted | 16.1 | 15.8 | 15.7 |
| Go net/http | 20.2 | 20.4 | 20.4 |
| Node http | 39.9 | 35.7 | 31.4 |

Every server pays for the extra headers (midad about +8 us, Go about +11.5 us,
Node more), so most of it is parsing and the client, not the header map: native
midad is still about 25% faster than Go here. The native path gains little over
the interpreter on this row (about 0.5 us) because the header map is built for
both. Building it lazily would need the handler API to take borrowed
headers; it was not done and is the one remaining server-side candidate. The
response here is the same 8-byte body, so a larger response path was not
exercised.

### Large response: 500 maps, 45 KB of JSON (Dec 4)

Handler builds a list of 500 maps (`id`, `name`, `price`, `tags`, `ok`) and
answers with it. 3,000 requests per run, three runs interleaved, us/req:

| server | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| midad interpreted, before the JSON change | 813 | 835 | 801 |
| midad native, before | 915 | 886 | 880 |
| midad interpreted, after | 486 | 487 | 491 |
| midad native, after | 554 | 550 | |
| Go (encoding/json) | 172 | 170 | 164 |
| Node (JSON.stringify) | 217 | 186 | 140 |

Where it goes (interpreted, after): building the 500 maps is about 424 us (the
same route answering only the list length); the JSON text is about 60 us. The
interpreter keeps a map as a `BTreeMap<String, Value>`, so each map literal
allocates its keys and values every time. Go and Node build the same object
for a fraction of that. This is a real loss: on a response-heavy handler midad
is 2.3 to 3 times slower than Go and 2.3 to 3.5 times slower than Node's best
run. Compiled handlers are not faster here (550 vs 487) because the library's
maps are copied back into the server's values; emitting JSON from the C side
would avoid that but needs float formatting that matches Rust's byte for byte,
and was not done. Go's and Node's numbers were taken in the same run as midad's.

#### Large response, after native JSON write-out (Dec 4, later session)

The box was slower this session (interpreted 619 us against 487 earlier), so
only the rows below are comparable to each other.

| server | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| midad interpreted | 619 | 619 | 623 |
| midad native | 480 | 488 | 482 |
| Go | 252 | 250 | 255 |
| Node | 293 | 278 | 217 |

Compiled handlers now write the answer as JSON straight from the library's
memory instead of copying it into interpreter values first: 22% faster than
interpreted, where before they were slower. Still about 1.9x behind Go on this
route. What is left, measured on the interpreted path (500 iterations, extra us
per request over the empty loop, same session as the earlier table): a bare
loop iteration with a `push` is about 240 ns; a one-key map about 190 ns more; a
five-key map about 440 ns more; a two-element list about 230 ns more; a string
concatenation with `str(i)` about 180 ns more. The cost is spread across
evaluating and allocating, so key interning alone would save roughly 100 ns of
about 850 per item (an estimate, not a measurement); it was not built. The bytecode
VM does not cover list or map literals, which is the larger lever and is next.

#### Large response, bytecode path for list/map/push (Dec 4, same session as the table above)

| server | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| midad interpreted, before (earlier today) | 619 | 619 | 623 |
| midad interpreted, bytecode covers the handler | 570 | 560 | 559 |
| midad native | 488 | 490 | 493 |
| Go | 254 | 258 | 260 |

About 10% on the interpreted path, which is less than the dispatch overhead
suggested: the handler spends its time allocating (a `String` for every
literal, key and `str(i)`, a map node per entry) and in the generic call path,
not decoding instructions. Still about 2x behind Go on this route, and the
compiled handler is still the faster midad path. The tiny-handler rows are
unchanged by this work.

Compiled handler, 500-map route, after borrowing map keys in the JSON write-out:
426, 426, 427 us/req (490 before); interpreted 570, 558, 556; Go 254-260 in the
same session. About 1.65x behind Go. Per-construct costs on the bytecode path
(extra us per 500 items over a bare `push` loop of 67 us): string literal 20,
`"item-" + str(i)` 72, two-element list 97, one-key map 81, five-key map 213.
Roughly 85 ns per map key, mostly allocation. A lookup of the builtin by name
per call and shared literal strings are the remaining candidates; neither has
been measured in isolation, so no gain is claimed for them.

### Profile of the map-heavy route, interpreted (Dec 4)

In-process sampling (pprof, 2,000 Hz, 4,000 requests of the 500-map route, a
scratch program linking `midad-core`, not part of the repository; the profiler
is not installed on this box and needs root, so a signal-based sampler was used).
The run itself was 506 us/req. Flat share of samples by leaf function:

| share | where |
| --- | --- |
| 35.7% | allocator: malloc 15.7, realloc 10.1, free 9.9 |
| 15.7% | `run_compiled` (the instruction loop itself) |
| 14.4% | BTreeMap insert and key compare (6.2 + 3.0 + 5.2) |
| 4.0% | `call_user` + `call_other` (the name lookup and builtin match) |
| 3.0% | JSON string escaping |
| rest | memcpy, refcounts, drop glue, `tick`, integer formatting |

What this settles: the call-lookup lever is worth about 4% at most and was
correctly not changed. The time is allocation (about 22 allocations per item:
five key strings, a string per literal, the argument vectors, list and map
nodes) and the ordered map. A shared key representation (`Arc<str>`) would
remove about five of the 22 allocations per item; the estimate is 8 to 10% of
the route, not measured, and it changes the core `Value` type at about 46
sites. Not built in this session.

## Shared map keys (`Key(Arc<str>)`), 2026-12-04

500-map route, 45 KB response, 3,000 requests, one vCPU, 3 interleaved runs, same session (us/req):

| | before | after |
|---|---|---|
| interpreted | 551, 561, 549 | 463, 462, 463 |
| compiled | 435, 437, 424 | 423, 442, 425 |

Interpreted gains about 16%; compiled is unchanged within noise because its maps are built in the library. Go measured about 255 in comparable sessions, so the gap is still real.

## Small-map representation (rejected), 2026-12-05

Sorted Vec up to 24 entries instead of a BTreeMap node, on top of shared keys. 500-map route, interpreted, 3 interleaved runs, us/req: shared keys only 463, 462, 463; with the small Vec 469, 470, 470. No gain, discarded. Glibc malloc settings (MALLOC_TRIM_THRESHOLD_, MALLOC_TOP_PAD_, MALLOC_MMAP_THRESHOLD_ raised): 466, 462, 464 against 463 default, no effect.

## Constant literals, 2026-12-05

500-map route, interpreted, us/req, 3 interleaved runs, one session: before 386, 384, 377; after 307, 298, 301. Same session: Go 167, 167, 170; Node 211, 215, 207 (native/compiled unchanged). Rejected in the same session: MakeMap from pre-sorted entries, 299 -> 337 (a temporary vector costs more than the searched inserts it saves).

## String concat and push fast path, 2026-12-05

500-map route, us/req, 3 interleaved runs, one session: interpreted before 380, 378, 444; after 309, 325, 307. Native handler before 457, 430, 427; after 443, 436, 447 (unchanged). Go 262, 264, 266. Node 328, 336, 325. Interpreted is ahead of Node and 1.2x behind Go; the native handler is behind both on this route.

## Hosted 4-vCPU VM, interpreter pool, 2026-12-05 (hosted-VM evidence, not a production claim)

Run: https://github.com/midadlang/midad/actions/runs/47445461802 (workflow `bench-hosted`, started by hand, commit 790dde7, GitHub-hosted ubuntu x64, 4 vCPU). Harness in `bench/hosted/`: a C load generator on the same VM (32 keep-alive connections, 8 s per measurement, one 1 s warm-up, 5 interleaved rounds), Go `net/http` and a single Node process (no cluster) serving the same two routes. midad is the interpreter, no native handlers: `midad1` is `MIDAD_WORKERS=1` (the old single-interpreter behaviour), `midadN` is 4 workers. Go go1.26.11, Node v24.22.3.

| route | server | median req/s | min..max | mean latency us | errors |
|---|---|---|---|---|---|
| tiny | midadN (4 workers) | 89,017 | 88,496..90,170 | 359 | 0 |
| tiny | go | 75,711 | 72,563..76,464 | 422 | 0 |
| tiny | midad1 | 66,388 | 64,246..66,822 | 482 | 0 |
| tiny | node | 25,078 | 21,819..25,181 | 1,275 | 0 |
| 500-map | go | 6,266 | 6,027..6,302 | 5,105 | 0 |
| 500-map | midadN (4 workers) | 6,072 | 5,854..6,297 | 5,266 | 0 |
| 500-map | node | 4,706 | 4,606..4,736 | 6,795 | 0 |
| 500-map | midad1 | 3,378 | 3,348..3,389 | 9,461 | 0 |

Reading it: the pool is what makes the difference on several cores. Four workers raise the interpreter from 66k to 89k req/s on the tiny route (1.34x) and from 3.4k to 6.1k on the 500-map route (1.8x). With the pool midad is ahead of Go and Node on the tiny route and about 3% behind Go (ranges overlap) and 29% ahead of Node on the 500-map route. Without it (one worker) midad is behind Go on both. Limits: one VM on one day; the load generator shares the four vCPUs with the server; Node is one process; no run of native handlers or of a program with `state:` (that one stays on a single interpreter by design, so it does not scale with cores).

## Compiled handlers on the 500-map route (Dec 5, write-back fix)

One vCPU, 45 KB response, 3 runs of 4,000 requests, same session. Compiled handler before the fix: 254, 265, 270 us/req. After: 202, 205, 212. Interpreted: 205 to 237. Bodies are byte-identical. Compiled is level with interpreted, not faster, and the handler call (90 us) is what remains. Go and Node were not measured in this session, so there is no new comparison to them; the last same-session numbers are in the sections above. Real Mac and multi-core compiled-handler runs are still unmeasured.

## Request arena, and the first same-session win over Go and Node (Dec 5)

Compiled handler (`midad run --native-handlers`), one vCPU, one keep-alive connection, 4,000 requests per run, three runs per server, servers restarted between runs. `MIDAD_ARENA=1` builds the library with the request arena; the Go and Node programs do the identical work (the same map, the same `"item-" + str(i)`, the same two-item list), so the comparison is work for work. Everything below is from one session; the box is slower than the session earlier in the day, where the same Go route read 86.5 us/req, so the ratios are the claim and the absolute numbers are not comparable across sessions.

4-key map route, 500 items:

| server | us/req, three runs | median |
|---|---|---|
| midad, arena off | 149.3, 149.1, 149.0 | 149.1 |
| midad, arena on | 117.1, 117.0, 120.1 | 117.1 |
| go (identical route) | 131.4, 128.0, 129.1 | 129.1 |

The arena takes 21% off the route, and with it midad is 1.10x faster than Go on the same work. This is the first route where that is true; before the arena the same comparison had midad about 1.4x behind.

Full route (5 keys, `"item-" + str(i)`, a two-item list), 500 items, each server measured against midad in its own pair so the two do not contend:

| server | us/req, three runs | median | midad's lead |
|---|---|---|---|
| midad, arena on | 180.9, 175.2, 175.0 | 175.2 | |
| go | 267.1, 254.9, 259.6 | 259.6 | 1.48x |
| midad, arena on | 189.5, 178.1, 178.2 | 178.2 | |
| node | 332.3, 325.4, 237.8 | 325.4 | 1.83x |

Without the arena the same route read 234.7 us/req in this session, so the arena is 26% here.

Memory: peak RSS 7.4 to 7.7 MB across eight consecutive rounds of 3,000 requests with the arena on, so nothing accumulates per request. Two bugs were found getting there. The reset first sat in `mx_ffi_end`, which the server's fast path never calls (it calls `mx_ffi_req_end`), and the server then grew 230 KB per request: per-request time went from 41 us at 100 requests to 4,700 us at 2,000. And the request maps the bridge keeps between calls, plus the request-string block cache, must bypass the arena, because a reset would leave them pointing at reused memory.

Limits: one vCPU, one client, one connection, compiled handlers only (the interpreter does not use this runtime), and no run on a Mac or across cores. Node is one process. The arena also means a call's peak memory is what it allocates in total rather than what it holds at once, which a route that allocates far more than it returns would feel.

## Large request bodies: where the compiled path loses (Dec 5)

POST with a 300 KB JSON body (5,000 objects, five fields each) to a handler that reads `req["body"]["items"]` and answers `{"k":1,"n":5000}`. 500 requests per run, three runs per server, one keep-alive connection, one vCPU, same session, servers restarted between runs.

| server | us/req, three runs | median |
|---|---|---|
| node (`JSON.parse`, same answer) | 2627, 2345, 2627 | 2627 |
| midad, interpreted | 5510, 5339, 5554 | 5510 |
| go (`encoding/json` into a struct, same answer) | 5475, 5391, 5425 | 5425 |
| midad, compiled handler, arena on | 8819, 9237, 9584 | 9237 |

This is the first route measured where Node wins, and the compiled handler is 1.7x slower than midad's own interpreter on it. The cause is structural: the server parses the body in Rust, then the bridge walks that value and rebuilds it in the C runtime one map put and one list push per element through the FFI, so the compiled path pays for two copies of the tree (about 25,000 FFI calls for this body). The interpreter pays for one. Not fixed yet: the plan is to parse the body inside the C runtime from the raw bytes in one pass, into arena-allocated values, which removes the FFI walk and the second copy. Until that lands, a compiled handler is the wrong choice for a route with a large JSON body, and `BENCHMARKS.md` should not be read as claiming otherwise.

### After the in-runtime body parse (Dec 5)

Same route as the section above (300 KB JSON body, 5000 objects, 500 requests, three runs, one vCPU), a later session that was about 1.5x faster overall (the interpreter read 5.51 ms in the earlier session and 3.50 ms here), so compare within this table:

| server | us/req, three runs | median |
|---|---|---|
| node | 1277, 1224, 1217 | 1224 |
| go | 2953, 3063, 3068 | 3063 |
| midad, interpreted | 3504, 3458, 3503 | 3503 |
| midad, compiled, arena on | 5278, 5373, 5552 | 5373 |

The compiled path went from 9.24 ms to 5.37 ms across the two sessions, and the box got about 1.5x faster in between, so the like-for-like gain is about 9%: as a fraction of the interpreter on the same route the compiled path went from 1.68x to 1.53x. Parsing the body in the runtime removed the FFI walk but not the reason the route is slow, which is that the server parses the body with `serde` before routing, and the compiled handler does not need that parse at all. midad is still behind both Go and Node on this route.

### The body is parsed once, not twice (Dec 5)

Same route again (300 KB JSON body, 5000 objects, 500 requests, three runs, one vCPU), all four servers in one session. Go read 3.06 ms in the session before this one and 3.84 ms here, so this box is about 1.25x slower and only the ratios in this table are comparable:

| server | us/req, three runs | median |
|---|---|---|
| node | 1609, 1582, 1588 | 1588 |
| midad, compiled, arena on | 2432, 2409, 2402 | 2409 |
| go | 3774, 3843, 3848 | 3843 |
| midad, interpreted | 4677, 5240, 4567 | 4677 |

The compiled handler now skips the server's `serde` parse, which was the cost both paths paid, and the route went from 5.37 ms to 2.41 ms: about 2.8x like-for-like once the box's speed is taken out. It is the first route where a compiled handler beats Go by a clear margin (1.59x) and the first large-body route where it is within 1.5x of Node. Node is still fastest here, and the remaining gap is the response path and the C parse itself, not the request plumbing.

### The repeated key is decoded once (Dec 5)

Same route as the sections above (300 KB JSON body, 5,000 objects, five fields each, handler answers `{"n":5000,"k":1}`), 300 requests per run, three interleaved runs per server, one keep-alive connection, one vCPU, one session, Rust added as a fourth server. Box speed varies between sessions, so compare within this table.

| server | us/req, three runs | median |
|---|---|---|
| midad, compiled, native handler | 1387, 1380, 1385 | 1385 |
| rust (axum 0.7, serde into typed structs) | 1587, 1599, 1631 | 1599 |
| node (`JSON.parse`) | 1776, 1604, 1644 | 1644 |
| go (`encoding/json` into a struct) | 3762, 3773, 3855 | 3773 |

This is the first route where midad is the fastest server measured, 1.15x ahead of Rust and 1.19x ahead of Node. The change that did it: a body repeats the same few keys in every object (20,000 key occurrences, four distinct keys in this body), and every occurrence used to be decoded into its own string. The parser now keeps the keys it has already built for the current body in a 64-slot table, so a repeated key is a hash, a compare and a pointer. A body with more than 64 distinct keys, or a key with escapes, takes the old path.

Warm parse of this body, measured in a harness that drains the pool between parses the way the server does: 1562 us before, 856 us after. Two earlier guesses were measured and rejected: turning on the runtime's arena allocator (it exists in the header but nothing defines `MX_ARENA`, so it was never compiled in) made this parse slower, 2152 us against 1562, even after fixing its allocator to remember the current block instead of rescanning the block list; and the allocator volume itself is small, about 14 ns per map for the two allocations a map costs.

### The response path, and a route where midad is far last (Dec 5)

Two more routes, four servers, same session, interleaved, one vCPU.

GET `/big`: build 500 objects (`{"id":i,"name":"item-i","price":1.5,"tags":["a","b"],"ok":true}`) and serialize them, 1,000 requests per run.

| server | us/req, three runs | median |
|---|---|---|
| go | 88, 88, 90 | 88 |
| midad, compiled | 184, 187, 185 | 185 |
| node | 216, 195, 217 | 216 |
| rust (axum, `json!` per object) | 325, 324, 327 | 325 |

Go wins this one. midad is second, 1.17x ahead of Node and 1.76x ahead of Rust.

POST `/links/:id` with the same 300 KB body, where the handler answers `"<id>|<q>|<body length>"`, 300 requests per run.

| server | us/req, three runs | median |
|---|---|---|
| rust | 29, 28, 29 | 29 |
| go | 130, 130, 128 | 130 |
| node | 281, 282, 208 | 281 |
| midad, compiled | 4182, 4180, 4188 | 4182 |

midad is last by a wide margin and the cause is structural, not a hot loop: midad hands the handler a parsed body, so it parses 300 KB of JSON before the handler runs even when the handler only measures the body. The other three read the body as bytes and never parse it. The interpreter does not have this problem (it parses the body lazily from `body_raw` on first use), so the compiled path is the one that needs the fix. Until it lands, a compiled handler that only measures or forwards a large body is the wrong tool, and this file should not be read as claiming otherwise.

## A group-by over 200,000 records (Dec 6)

`bench/workloads/db.*` is the second workload shaped like real work: 200,000
records generated deterministically in the program, a string key per record
(`"r" + str(i % 97)`), two aggregates (a sum and a count) per key, then a report
over the 97 keys in key order. It is the CPU side of a query, not a database:
there is no storage engine and no I/O, so this number says what the grouping
and the map costs and nothing about reading a disk.

Medians of three runs, one vCPU, every implementation printing the same bytes,
re-run 2026-12-06 with `python3 bench/suite.py --only db` (or `--only db --json
PATH` for the medians and spreads):

| interpreter | Cranelift | C backend | Rust | Go | Node |
|---|---|---|---|---|---|
| 277 ms | 22 ms | 13 ms | 14 ms | 12 ms | 38 ms |

midad loses here and the table says so: Go is 1.8x faster than the compiled
(Cranelift) path and about level with the C backend (12 ms against 13). The
earlier run of this table had Go at 10 ms, and Node's spread is wide (84% on this
run), so treat the Go and Node columns as a few milliseconds either way. The shape is two map
operations per record on a string key, which is where midad's `put`/`get` and
its key hashing still cost more than Go's map. It is the first workload in the
suite where the compiled path is behind both Go and Rust.

This workload also found a defect: the C backend could not compile it at all.
`let s = 0` is a C `long`, and `s = get(sums, key)` assigned a boxed `MxVal`
into it without unboxing, so `cc` refused the program with "incompatible type
for argument 1 of 'mx_rel_v'". The fix unboxes into the local's own type (and
the same on a typed `return`), and two tests in
`crates/midad-native/tests/c_backend.rs` now pin it: one is this group-by, one
is a function that returns a map value from a `: number` function.

## Routes answered over HTTP, in the suite (Dec 6)

`bench/workloads/routes.*` is the first workload in the suite that answers HTTP
instead of printing a result: one route, `GET /k/:id`, which reads the path
parameter and the query and answers a JSON string. `bench/suite.py` starts each
server on a free port, warms it with 200 requests, then times 2,000 requests
over one keep-alive connection and stops it. Go (`net/http`) and Node (`http`)
do the same work; the last response body has to match in all three, and it does.
The interpreter column is the same midad program with `--no-native-handlers`, so
the two midad rows are the same route compiled and interpreted.

2,000 requests, medians of three runs, one vCPU, this box:

| implementation | median | per request | spread |
|---|---|---|---|
| midad, compiled handlers (default) | 118.3 ms | 59.2 µs | 1.0% |
| midad, interpreter | 123.5 ms | 61.8 µs | 2.6% |
| Go | 120.9 ms | 60.5 µs | 1.2% |
| Node | 299.2 ms | 150 µs | 14.8% |

What this says and what it does not: midad compiled is 2.2% ahead of Go and
2.5x ahead of Node on this route, and the spread is small enough that the order
is real. But compiled and interpreted are only 4% apart, which is the tell that
one connection at a time is measuring the client and the round trip more than
the server: the request never queues, so the work a compiled handler saves has
nowhere to show up. A throughput number (concurrent connections, or a load
generator on another core) is the measurement that would separate them, and this
box has one core, so it is not in this table.

Rust is `n/a` here and stays that way: `std` has no HTTP server, and a hand
rolled `TcpListener` that skipped HTTP parsing would be a number for different
work. The C backend is `n/a` too, because it builds a standalone program rather
than a server.

## What CI records, and what it does not

`.github/workflows/bench.yml` runs the same suite on a shared GitHub runner every
night (and by hand from the Actions tab). It records each implementation's median
with the fastest and slowest run behind it, and keeps the record as an artifact
for that run. It does not publish numbers and it does not fail a build: a shared
runner is noisy, and a number from a different machine than the one above is not
comparable with these.

The suite has a Rust column too (`bench/rust`, one binary, one workload per
argument, built with `cargo build --release`): the plan asks for a Rust number
next to Go and Node, and a language that has no implementation of a workload
prints `n/a` there rather than a number for different work. `json`, `template`
and `heavy` are `n/a` for Rust today.

What it is for is the trend, and the spread. `--reps N` sets how many timed runs
each implementation gets, `--only NAME` runs one workload, and `--json PATH`
writes the record: per workload and per implementation, `median_ms`, `min_ms`,
`max_ms` and `spread_pct`. When `spread_pct` is wide, the honest reading is that
the two numbers cannot be told apart on that machine, whatever their order. On
this box, about 8% is noise; on a shared runner, more.

`bench/suite.py` also compares the printed output of every implementation it ran,
so a fast-but-wrong result is reported as `OUTPUT MISMATCH` and fails the suite.
