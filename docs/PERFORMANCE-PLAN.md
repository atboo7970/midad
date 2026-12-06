# The path to faster than Go, in numbers

This is a plan, not a claim. Every number below was measured on this box and is
already in [../BENCHMARKS.md](../BENCHMARKS.md) or in [NATIVE.md](NATIVE.md);
each milestone says what gets measured before and after, and where the expected
gain is zero it says that too.

## Where it stands today

| workload | midad interpreter | midad C | midad Cranelift | Go 1.26.6 | Node 22 | Rust |
|---|---|---|---|---|---|---|
| template render, 200k renders | 560 ms | 131 ms | **93 ms** | 149 ms | 169 ms | - |
| route, us per request (server) | 136.5 | - | - | 85.5 | 211.6 | 325.4 (axum) |
| one compiled handler call | 1.54 us | 0.42 us | - | 0.40 us | 0.11 us | - |
| tight loop and fib(27) | 55x-123x behind Go | not re-measured since the overflow checks | same | 1x | - | - |

Builtin coverage is measured, one row per builtin and one column per backend,
in [BUILTIN-SUPPORT.md](BUILTIN-SUPPORT.md); that table carries the counts and
this page does not repeat them. Two things it shows matter here: the two
refusal sets are not nested, so a builtin C refuses can still build on
Cranelift, and the refusal lists are families rather than scattered gaps
(`time.*` and the JSON parsers on C, `db.*` `crypto.*` `hex.*` `time.*` and the
HTTP responders on Cranelift).

## What the numbers actually say

The language is not slow. **The interpreter is slow, and the compiled path is
already at or ahead of Go on the work that matters.** Compiled midad renders a
template 1.6x faster than Go and calls a route handler within 6% of Go's time.
Two things are behind: the interpreter (every `midad run`) and the server row
(136.5 us against Go's 85.5), which is the interpreter pool answering requests,
not the compiled handler.

That splits the work cleanly. Serving through compiled handlers is a measured
1.6x win waiting on plumbing. Everything else is either an adoption gate with no
speed claim (builtin coverage) or a structural change that makes the wins hold
(two stdlibs, a real benchmark suite).

## Milestones

### M1. Compiled handlers become the way a route is served (the win)

Today `midad run --listen` serves through the interpreter pool, and the
`native-handlers` feature compiles handlers but is not the default.

- Before: 136.5 us per request (interpreter pool); handler call 1.54 us.
- After: the same workload served by compiled handlers, target under 100 us per
  request. The handler micro is already 0.42 us against Go's 0.40, so parity with
  Go's 85.5 is reachable; beating it is not expected without the request-map
  change named at the end of this document.
- What breaks, and must be answered first: a program with a `state:` block cannot
  use compiled handlers (it needs one instance); `db.*` is refused by Cranelift
  but covered by C, so the default compiled backend stays C; a compiled handler
  has no source spans, so a handler error must carry the route name and line from
  a table emitted at build time; `--watch` has nothing to reload.
- Effort: medium. This is the one milestone with a measured, expected win.

### M2. Close the C builtin gap, 46 to 72 (an adoption gate, not a speed win)

The 26 names C refuses are what makes a real program fall back to the
interpreter. The mechanical group first (`starts_with`, `substr`, `set_at`,
`remove_at`, `del`, `sort`, `json.*`), then `time.*`, then `upper` and `lower`
(which need a Unicode case table) and `crypto.pbkdf2_sha256`.

- Coverage: 46/72 to 72/72 on C.
- Expected gain: **none in speed.** It removes the cliff where a program compiles
  until it calls one of these.
- Effort: about a week of small, individually tested changes.

### M3. Cranelift to parity, 31 to 72 (where the fastest numbers are)

Cranelift is 1.4x faster than C on the template row (93 against 131 ms) and needs
no C compiler at build time. Its gap is the widest: `db.*` needs a calling
convention into a loaded library, `crypto.*` and `hex.*` need the portable
implementations written a third time, `type_of` and `is_null` need value tags the
backend does not carry yet.

- Coverage: 31/72 to 72/72.
- Expected gain: the 1.4x Cranelift-over-C that is already measured carries to
  every workload once the builtins exist; no new claim until each row is measured.
- Effort: large. `db.*` alone is weeks.

### M4. One standard library instead of three (makes the wins hold)

Every builtin exists in the interpreter, in `midad-rt` and in the C runtime.
Tonight's work is the illustration: `replace` was capped in two of the three
places and not the third, and the two native backends do not cover the same
names.

- Shape: one table of builtins (name, arity, types, capability) read by the
  checker, the interpreter and both code generators, and one body per builtin
  where the language allows it, with the native paths calling into `midad-rt`.
- Expected gain: no direct speed. It is what makes M1's default safe and stops
  M2 and M3 from having to be done twice.
- Effort: large, and it should follow M1 rather than block it.

### M5. A benchmark suite on real work, in CI (so every number can be checked)

Routes answering, JSON parse and render, a db query, a template render, each in
midad (interpreter, C, Cranelift), Go, Node and Rust, interleaved, median with
the spread, recorded per commit.

- Expected gain: none in speed; it is what lets a reviewer reproduce any number
  in the README, and it is the only defence against the drift this project has
  already had.
- Effort: medium. The harness exists in `bench/suite.py`; it needs the real-work
  workloads and a CI job.

### M6. The interpreter, honestly

The 55x-123x rows are tight loops and `fib`, where a tree-walking interpreter
pays for every node. A bytecode VM with inline caches plausibly gets 5-15x over
the current tree-walker, which still leaves it an order of magnitude behind Go.

- Expected gain: `midad run` becomes usable for development; it does not become
  competitive, and this plan does not claim it will.
- Effort: large. It should not start before M1 to M5.

## The order, and why

1. **M1**: the only milestone with a measured 1.6x waiting on plumbing.
2. **M5**: before M2 and M3, so their effect is measured rather than asserted.
3. **M2**: adoption gate; makes M1 safe for real programs.
4. **M4**: structural, after the two wins are in hand.
5. **M3**: large, and its payoff (1.4x over C) is already known.
6. **M6**: last, and with no promise of parity.

## Where this will not win

- **The interpreter against Go on tight loops.** Not in this plan's horizon.
- **The handler micro against Node** (0.11 us against midad's 0.42). Node's object
  literals cost nothing; midad builds a map per request. Closing that needs a
  request representation that does not allocate a map per field, which is a
  language-visible change and is not in this plan.
- **Rust on peak throughput.** Rust's axum row is 325 us here, which is worse than
  Go and midad, so this is not a loss today; it would be dishonest to claim Rust
  is beaten in general.
