# Memory

What a midad program's memory goes to, what frees it, and the one path that does
not. Measured, not read off the source: every number here comes from
`bench/memory/run.sh`, and each table names the row of that script that produced
it. The shapes travel; the absolute kilobytes are this machine's (Linux, 2 GB of
RAM, no swap).

The short answer, in four lines:

- **The C backend frees everything it allocates.** A whole program that made
  three billion objects in one `exec` loop held none of them at exit, and its
  resident set did not move across ninety-two seconds.
- **The Cranelift whole-program backend frees nothing it allocates inside a loop
  body.** It leaks a fixed number of bytes an iteration, and the kernel kills the
  process when the loop runs long enough. This is a bug, and the last section
  says where it is and what fixing it costs.
- **The route-handler library frees everything and keeps the high-water mark.**
  It reclaims a call's objects for the next call rather than returning them to
  the operating system, so one large request raises the resident set for the life
  of the process.
- **The interpreter frees everything**, and its resident set is flat over a
  hundred million iterations.

## What frees, and when

### A whole program, C backend

Objects are reference counted, and the block goes back to `malloc` when the count
reaches zero (`crates/midad-native/src/c_runtime.h:428-460`). Two things drive
the count down:

- **Named locals**, released at the end of the scope that owns them. The
  generated C for the loop below ends every iteration with `mx_rel_s(s);
  mx_rel_l(l); mx_rel_m(m);`.
- **Temporaries**, through an autorelease pool: `MX_MARK()` before a statement
  and `MX_DRAIN(mark)` after it release everything the statement allocated
  (`crates/midad-native/src/c_runtime.h:472-487`). A statement's temporaries
  live exactly as long as the statement.

`bench/memory/loop.md` allocates a map, a list and a string on every iteration
and keeps none of them. Built with `-DMX_STATS`, the runtime counts its own
allocations and prints the count at exit:

```
$ MIDAD_C_CFLAGS=-DMX_STATS midad build loop.md --native-all --backend c -o loop_c
$ ./loop_c
mx-stats: made=3000000001 live=0
mx-stats: VmHWM:      1552 kB
```

Three billion and one objects made, none live at exit, and a peak resident set of
1.5 MB. That is the whole-program case answered by the runtime's own counter
rather than by a sampling instrument.

### A route handler

`midad run --listen` compiles a route's handler into a shared library and calls
it from the server. Those calls allocate from a per-call bump arena: the block
for the call comes from a 256 KiB block the thread already holds, and every
object the call made is given back in one step at `mx_ffi_end`
(`crates/midad-native/src/c_runtime.h:229-298`, reset at
`crates/midad-native/src/c_lib.h:25` and `:452`). A whole-program build does not
get the arena, because a program built into an executable has no call to reset
at (`crates/midad-native/src/c_backend/build.rs:280-283`).

So a request costs a pointer add per object and a request's worth of memory is
reclaimed when the request ends. What the arena does **not** do is give its
blocks back: `mx_arena_reset` sets the used count to zero and keeps the blocks,
so the process holds the largest request it has ever answered.

### The interpreter

Values are `Arc`-shared and dropped normally
(`crates/midad-core/src/value.rs:59`). Nothing to reclaim by hand.

## The numbers

`bench/memory/run.sh` starts one program per row, samples its resident set from
`ps` every five seconds while it works, and reports the first and last sample
with the work done between them. `--only` runs one row; `--quick` shrinks every
row to a few seconds so the harness can be checked.

### A long loop

`loop.md`: a map, a list and a string per iteration, none of them kept.

| engine | iterations | wall | resident set | bytes/iteration |
| --- | ---: | ---: | --- | ---: |
| C whole program | 1,000,000,000 | 92.2 s | 1220 → 1220 kB, 19 samples | 0 |
| Cranelift whole program | did not finish | killed at about 2.8M | see below | 672 |
| interpreter | 100,000,000 | 82.1 s | 10,108 → 5,340 kB | 0 |

The interpreter's first sample catches its startup; it settles at 5.3 MB and
stays there for the remaining eighty seconds. The C row is flat from the first
sample to the last, at 1.2 MB.

### The Cranelift whole-program build leaks

The same program built with `--backend cranelift` grows without bound. Peak
resident set, from `bench/rusage.c`, on the same program with different
iteration counts:

| iterations | peak resident set |
| ---: | ---: |
| 100,000 | 66,472 kB |
| 200,000 | 132,204 kB |
| 400,000 | 263,284 kB |
| 800,000 | 525,812 kB |
| 1,600,000 | 1,050,940 kB |

Doubling the iterations doubles the memory: **672 bytes an iteration**, all of
it leaked. At that rate two hundred million iterations needs 134 GB, which is
why the long row in the table above has no numbers: the kernel kills the process
before it finishes. On a machine with 2 GB the limit is about 2.8 million
iterations, or about 1.2 seconds of work.

Which construct leaks, at 400,000 iterations, against a control loop that
allocates nothing (2,292 kB):

| loop body | peak resident set | bytes/iteration |
| --- | ---: | ---: |
| `let x = i;` (control, no allocation) | 2,292 kB | 0 |
| `let m = {"k": i};` | 71,016 kB | 176 |
| `let m = {"k": i, "j": i + 1};` | 139,848 kB | 352 |
| `let l = [i, i + 1];` | 64,812 kB | 160 |
| `let l = [i, i + 1, i + 2];` | 108,516 kB | 272 |
| `let s = "abc" + str(i);` | 19,536 kB | 44 |
| a two-key map declared inside an `if` in the loop | 139,740 kB | 352 |

Every map, list and string a loop body binds is leaked, and the cost is the size
of the object: a two-key map costs twice a one-key map. A map declared inside an
`if` inside the loop leaks the same as one declared directly in the body. The
control loop is flat at 2,292 kB at 400,000 iterations and 2,288 kB at
2,000,000: nothing in the loop machinery itself grows.

A `command:` block leaks the same way: 263,348 kB at 400,000 iterations, 668
bytes an iteration. The same block through the C backend makes 1,200,002 objects
and holds one at exit (the argument list it was handed), with a peak of 1,508 kB.

### A server under load

`serve.md`: one handler that allocates fifty maps, fifty lists and fifty strings
per request, under one keep-alive connection, one request at a time.

| server | requests | wall | resident set | bytes/request |
| --- | ---: | ---: | --- | ---: |
| native handler | 6,000,000 | 83.4 s | 6,736 → 6,968 kB | 0.04 |
| interpreted handler | 1,500,000 | 79.8 s | 6,308 → 6,676 kB | 0.25 |

The native row's samples are flat at 6,896 kB from the tenth second to the
seventy-fifth; the 232 kB between the first and last sample is the arena reaching
its high-water mark in the first few seconds, not a per-request cost. A leak of
even one byte a request would be 6 MB over that run.

The interpreted row climbs slowly and steadily over the whole run, 0.25 bytes a
request. Over the same program run as a loop the interpreter is flat (see above),
so this is the HTTP path's per-request objects settling into the allocator rather
than the language's values leaking; a hundred million requests would be 25 MB.
It is reported here rather than dismissed because it is measured, and because a
number that is small on a five-minute run is not a number that is zero.

### What a large request costs, and for how long

`spike.md` builds four hundred thousand strings in one request. The arena keeps
what it took:

| stage | resident set |
| --- | ---: |
| before the big request | 6,648 kB |
| after one request that allocates tens of megabytes | 77,540 kB |
| after twenty thousand more small requests | 77,712 kB |

The memory comes back for reuse and never goes back to the operating system. A
server that answers one large export is 70 MB heavier for as long as it runs,
even if it never sees a large request again. That is the honest form of "the
native build does not reclaim memory": it reclaims for the next call, not for the
machine.

## Where the Cranelift leak is

The generated code owns its values and releases them through `decref_all`
(`crates/midad-native/src/lib.rs:3247`), which walks every pointer-typed local in
scope. It is called at a `return` (`:3586`, `:3590`) and where a function falls
off its end (`:3377`, `:5020`, `:5058`). It is **not** called where a block ends:

- the `while` arm drops the body's locals from the compile-time map with
  `cx.vars.retain(|k, _| pre_body.contains(k))` (`:3675`) and jumps back to the
  head without releasing them, so every iteration leaks the values the body
  bound;
- the `if` arm does the same at `:3615` and `:3623`, so a value bound inside a
  branch leaks on every execution of the branch;
- `break` (`:3637`) and `continue` (`:3644`) jump out of or around the body
  without releasing the locals the body had bound so far.

The fix is one helper beside `decref_all` that releases the locals a block
introduced, called at five exits: the `while` back edge, `break`, `continue`, and
the end of each `if` branch. The loop form the parser expands `for` into is a
`while`, so it is covered by the same call. A regression test can build a loop
with `--backend cranelift`, run it at two iteration counts and compare peak
resident set, which is what the table above already does by hand. Half a day with
the test and the four gates.

It is not fixed here because it is a change to generated code in the engine that
ships fewer programs, and the honest order is to publish the measurement first.

## Reproducing

```sh
cargo build --release
bench/memory/run.sh                 # every row, a few minutes each
bench/memory/run.sh --only loop-cr  # one row
bench/memory/run.sh --quick         # a few seconds a row, to check the harness
bench/memory/run.sh --series        # print every sample, not just the ends
```

The rows are `loop`, `loop-c`, `loop-cr`, `loop-int`, `serve`, `serve-native`,
`serve-interp` and `spike`. `MIDAD` points the script at another binary.

## Not measured

- A program with a `par` loop. A `par` program keeps `malloc` instead of the
  arena, so the route rows above do not describe it.
- Long-lived `state:` cells. They are meant to hold memory; what is not measured
  is whether replacing one releases what it held.
- Anything under a sanitizer. `MIDAD_C_CFLAGS` takes the flags, and a
  leak-checked build is the next thing to run this harness against.
