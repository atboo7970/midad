# Resources, parallelism, and the gaps

This note is about machine resources: cores, threads, memory. It says what midad
does today, what it does not, and the order in which the gaps are worth closing.
Every number here is measured on the same single-vCPU sandbox as
[BENCHMARKS.md](../BENCHMARKS.md), and the one thing that cannot be measured on
it is stated as such rather than estimated and dressed up.

## What midad does today

**The interpreter is one thread and holds no garbage collector.** A program
runs to completion on the thread that started it. There is no GC, no finalizer,
and no background thread. Idle footprint of the whole runtime, parser and HTTP
server included, is 4.9 MB.

**The HTTP server is async at the socket level and serialized at the program
level.** It runs on a multi-threaded Tokio runtime, so connections are accepted
and parsed on several threads, but the midad runtime itself sits behind a single
`tokio::sync::Mutex` (`crates/midad-cli/src/serve.rs`). Every request takes that
lock and executes the program inline on a runtime thread. So the server can keep
many sockets busy and cannot run two handlers at once. Measured on one vCPU:
0.033 ms of CPU per request and about 8,000 requests per second, level with Go's
`net/http` and ahead of Node.

**Native programs are single-threaded and carry no runtime.** The C backend
emits straight-line C with a small runtime of allocation, strings, lists, maps
and JSON; the binary is 20 KB, peak RSS is 1.3-2.5 MB on the numeric, list and
string workloads, and there is no scheduler, no GC and no threads. The Cranelift
path is 1.16 MB and single-threaded the same way.

**The language has no concurrency.** There are no threads, no `async`/`await`, no
channels, no atomics, no shared-memory primitives, and no way to express a
parallel loop. `state` blocks are process globals; they are not synchronized
across threads because there are no other threads to synchronize with.

**Memory is never reclaimed.** The interpreter drops values when their scope
ends, but the native runtime allocates and never frees. That is why peak RSS is
fine where buffers are reused (`strcat` 1.3 MB against Go's 8.3 MB) and higher
where a loop builds many short-lived values (`maps` 8.1 MB against 3.8,
`splitjoin` 6.0 MB against 3.0).

## The gaps, ranked by what they cost

1. **No parallel execution model.** One program uses one core, by construction.
   The `heavy` benchmark is two billion iterations on one thread; nothing in the
   language lets a program say "run these halves at once".
2. **The server serializes handlers.** The mutex means a CPU-bound handler uses
   one core no matter how many cores the machine has, and a slow handler holds
   the lock that every other request needs.
3. **No memory reclamation in native code.** Long-running native programs that
   allocate in a loop grow without bound.
4. **Blocking builtins block a runtime thread.** `read_file` and friends are
   synchronous; a slow disk stalls the task that called them.
5. **No vectorization controls.** The C compiler auto-vectorizes what it can, and
   the language offers no way to express or check that a loop is
   vectorizable.
6. **The interpreter is about 100x slower than native** (3,374 ms against 6 ms on
   20M additions), so any resource story depends on the native path being
   available.

## The plan, in order, with what each is expected to buy

Expectations below say whether they are measured or not. Nothing is claimed as
measured that has not been run here.

**1. Remove the handler lock: one runtime per worker thread.**
A pool of N runtimes, each owned by one thread, with requests handed to a free
one. Expected effect: CPU-bound throughput scales with cores; on this one-vCPU
box the measurable outcome is that throughput stays flat (no regression) and
p99 latency under concurrency improves because a slow handler no longer blocks
others. Measurable here: throughput and latency percentiles on one vCPU.
Not measurable here: the multi-core scaling curve, which needs a multi-core
machine and is the number that would actually justify the change.

**2. A `par` loop in the C backend.**
Emit a pthread pool and split a loop with independent iterations across it. This
is the only way a program uses more than one core. Expected effect on N cores:
close to linear for arithmetic loops like `heavy` (no shared state, no
allocation in the loop), bounded by memory bandwidth beyond that.

Built. Measured on one vCPU, the overhead is **33%, not the single-digit percent
this note expected**: `heavy` as a serial `while` loop takes 727 ms and the same
work as a `par` loop with one thread takes 968-1013 ms. Thread setup is not the
cause (a 1000-iteration `par` loop costs 0.34 ms end to end), and a hand-written
C equivalent of the worker runs at 796-799 ms inline and threaded, so the loop
body and the threading are both exonerated. The cause is an open question and is
recorded in [BENCHMARKS.md](../BENCHMARKS.md).

The speedup itself cannot be measured on one vCPU, and saying "4x on 4 cores"
without measuring it would be exactly the kind of claim this project does not
make.

**3. Region memory instead of no memory management.**
Give each request, and each native program run, an arena that is reset when the
unit of work ends. Expected effect: bounded peak RSS for long-running servers and
loops that allocate, at the cost of retaining everything until the region ends.
Measurable here: peak RSS on `maps` and `splitjoin` against today's 8.1 MB and
6.0 MB, and on a server loop that allocates per request.

**4. Async file and network builtins in the interpreter.**
Move `read_file` and friends onto Tokio's blocking pool so a slow call yields
its thread. Expected effect: latency, not throughput, for I/O-bound handlers.
Measurable here with concurrent slow requests against one vCPU.

**5. Vectorization pass.**
Try `-O3 -march=native` on a numeric kernel and check whether the C compiler
vectorizes it; then decide whether the language needs an explicit
vectorizable-loop form. Measurable here, but the sandbox CPU may not have wide
SIMD, so the honest first step is to measure whether there is a delta at all
before designing syntax for it.

## What this note does not claim

midad does not solve the main problems of current languages. It addresses a
narrower set: programs that are plain text, permissions checked before the
program runs, and a small runtime. On resources it is behind Go and Node today
in the two places that matter most: it uses one core, and it never reclaims
memory. Both are design work that has not been done, not tuning that is missing,
and the plan above is ordered by which one costs a real program the most.
