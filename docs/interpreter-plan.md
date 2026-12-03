# Making the interpreter faster

The interpreter is the weakest number on the scoreboard. This note records what
was measured, what was fixed, and what the next real step is, so the work can be
picked up without re-deriving it.

## Where it stands

Measured on one vCPU, min of several runs, against Go on the same machine
(`BENCHMARKS.md`): the compiled backend is within about 1.4x of Go, the
interpreter is 5.6x slower at the median and 458x on the 20M-add loop.

## What was fixed (Dec 3)

Scopes were `Vec<HashMap<&str, Value>>`. Every variable read and write hashed
its name, and a loop body pushed a fresh map per iteration. In the loop
benchmark that is roughly ten name hashes per iteration, 20 million times.

Scopes are now short association lists scanned from the newest binding. A scope
holds a handful of variables, so a few string compares beat SipHash, and an
empty scope costs no allocation. Measured before and after on the same box:
loops 4465 -> 2934 ms (1.52x), fib 225 -> 157 ms (1.43x), lists 24 -> 19 ms,
maps 23 -> 20 ms; json, strcat and splitjoin unchanged.

## What is left

Per iteration of the loop benchmark the remaining cost is spread evenly over
tree-walk dispatch: about seven `eval` calls, each returning
`Result<Value, RuntimeError>`, a `Value` copy per variable read, a fuel tick per
statement, and a `match` per operator. No single item dominates, which is why
another local tweak will not buy much: the next factor has to come from
changing how a program is executed, not from making one call cheaper.

Two candidate designs, in increasing cost:

1. **Resolved slots.** Give every variable reference a (scope depth, slot)
   resolved once and stored next to the AST node, so a read never scans by
   name. Cheap to build, but it only removes the name comparisons, which the
   measurement above says is now a small part. Estimated 1.2-1.4x. Not worth
   the complexity on its own.
2. **Bytecode.** Compile the AST once into a flat instruction array with slot
   operands and a value stack. This removes tree-walk dispatch and the
   per-node `Result` plumbing, which is where the time now goes. Estimated
   3-6x for loops and recursion, which would put the interpreter within 10-60x
   of Go rather than 90-460x. It is a substantial piece of work: a compiler, a
   new execution loop, and a way to keep the existing runtime builtins.

## How to do it without regressions

- `bench/suite.py` already runs the same workloads across languages. Use it as
  the gate: the bytecode path must produce byte-identical output to the tree
  walker on every example in `examples/` and every workload in
  `bench/workloads/`.
- Keep the tree walker until the bytecode path passes those comparisons; select
  between them with a flag so a bad build can fall back.
- `cargo test --workspace` currently pins interpreter behaviour in
  `crates/midad-core/tests/`; those tests are the specification the new engine
  has to satisfy unchanged.
- `docs/SCOREBOARD.md` scores speed per workload and per backend. A change that
  improves the loop benchmark but regresses `maps` should not be counted as
  progress, so re-run the whole suite and compare the table, not one number.

## What is not worth doing

- An LTO / `codegen-units = 1` release profile was tried and backed out: the
  build is longer than the sandbox allows in one command, so it could not be
  measured, and an unmeasured optimisation is not worth shipping. It is worth
  one measured attempt when a longer build window exists; the usual payoff for
  an interpreter is 5-15%.
- Micro-tuning individual builtins. The loop benchmark does not call any.
