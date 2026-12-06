# The path to faster than Go, in numbers

This is a plan, not a claim. Every number below was measured on this box and is
already in [../BENCHMARKS.md](../BENCHMARKS.md) or in [NATIVE.md](NATIVE.md);
each milestone says what gets measured before and after, and where the expected
gain is zero it says that too.

## Where it stands today

| workload | midad interpreter | midad C | midad Cranelift | Go 1.26.6 | Node 22 | Rust |
|---|---|---|---|---|---|---|
| template render, 200k renders | 560 ms | 131 ms | **93 ms** | 149 ms | 169 ms | - |
| one compiled handler call | 1.54 us | 0.42 us | - | 0.40 us | 0.11 us | - |
| tight loop and fib(27) | 55x-123x behind Go | not re-measured since the overflow checks | same | 1x | - | - |

The server row is not in this table. It is measured, with its conditions, in
[../BENCHMARKS.md](../BENCHMARKS.md), and this page does not repeat it.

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
One thing is behind: the interpreter, which is every `midad run` that does not
serve. The server is not: with compiled handlers, the default since 0.2.0, it is
at parity with Go on the route this project benchmarks, and the largest responses
are where Go is marginally ahead. The numbers and their conditions are in
[../BENCHMARKS.md](../BENCHMARKS.md).

That split the work cleanly, and the first half of it is now shipped: compiled
handlers serve by default since 0.2.0 and the server sits at parity with Go on
the benchmarked route. What is left is either an adoption gate with no speed
claim (builtin coverage) or a structural change that makes the wins hold (one
stdlib, a real benchmark suite).

## Milestones

### M1. Compiled handlers became the way a route is served (shipped in 0.2.0)

Done. The claim that this was the win was right, and it is in the release now.

- `native-handlers` is a default feature and `midad run --listen` compiles the
  handlers without being asked; `--no-native-handlers` asks for the interpreter.
  A machine with no C compiler, or a handler the C backend refuses by name, falls
  back to the interpreter with one line on stderr rather than failing to serve.
- Measured result: the server is at parity with Go on the benchmarked route
  rather than behind it, with the conditions in [../BENCHMARKS.md](../BENCHMARKS.md).
- What is still open from this milestone: a program with a `state:` block cannot
  use compiled handlers because it needs one instance; a compiled handler carries
  no source spans, so a handler error has to name the route and line from a table
  emitted at build time; `--watch` has nothing to reload.

### M2. Close the C builtin gap (an adoption gate, not a speed win)

The names C refuses are what makes a real program fall back to the
interpreter. Which names, and how many each backend covers, is measured one row
per builtin in [BUILTIN-SUPPORT.md](BUILTIN-SUPPORT.md); this page does not
restate the counts. The mechanical group first (`starts_with`, `substr`, `set_at`,
`remove_at`, `del`, `sort`, `json.*`), then `time.*`, then `upper` and `lower`
(which need a Unicode case table) and `crypto.pbkdf2_sha256`.

- Coverage: every name in the measured table building on C.
- Expected gain: **none in speed.** It removes the cliff where a program compiles
  until it calls one of these.
- Effort: about a week of small, individually tested changes.

### M3. Cranelift to parity (where the fastest numbers are)

Cranelift is 1.4x faster than C on the template row (93 against 131 ms) and needs
no C compiler at build time. Its gap is the widest: `db.*` needs a calling
convention into a loaded library, `crypto.*` and `hex.*` need the portable
implementations written a third time, `type_of` and `is_null` need value tags the
backend does not carry yet.

- Coverage: every name in the measured table building on Cranelift.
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

1. **M1**: done, shipped in 0.2.0; the numbers are in BENCHMARKS.md.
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
