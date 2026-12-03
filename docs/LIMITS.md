# What does not work yet, for a bigger project

A plain list, so you find the wall before you hit it. Nothing here is a plan;
[RESOURCES.md](RESOURCES.md) and [../SPEC.md](../SPEC.md) hold the intentions.

## Structure

- **No imports or modules.** One `.md` file is one program. The frontmatter has
  a `dependencies` field and the parser accepts it, but nothing resolves it. A
  project is several programs plus data files; they cannot share code.
- **No package manager and no dependency resolution.**
- **No types of your own.** No structs, records, enums or classes. A map with
  string keys is the only record.
- **No generics, no closures, no function values.** You cannot pass a function
  to another function.
- **No tests framework and no debugger.** `mdx check`, `mdx fmt` and running the
  program are the tooling.

## Types

- **Lists and maps are untyped.** `at(list, i)` returns `any`, so every read
  needs `int(...)` or `str(...)` before it is arithmetic or a comparison. This
  is the most common friction in practice; see [LLM-EVAL.md](LLM-EVAL.md).
- **Numbers are `number` (i64) and `float` (f64)** and nothing else. No decimal,
  no big integers, no unsigned.
- **`option` and `result` carry no payload type.** `number?` parses as sugar for
  `option`; the payload is checked when used, not when declared.
- **Map key order is not specified, and the backends disagree.** `keys()` comes
  back sorted in the interpreter and in hash order from the C backend (measured:
  `alpha,mike,zebra` against `mike,zebra,alpha`). Do not build output that
  depends on key order.
- **No string formatting control.** `print` adds the newline; there is no
  padding, precision or alignment.

## Backends

The C backend (`mdx build --native-all`, the default when `cc` exists) covers a
subset and refuses the rest by name rather than miscompiling it:

- `state` blocks, `ai` blocks, routes, commands, FFI
- `read_file` and the other blocking builtins
- `eval_source`
- assigning a different type to an existing variable
- a variable whose name is a C keyword (`short`, `int`, `free`, `main`, ...)

Anything on that list runs in the interpreter and needs `--backend cranelift`
or plain `mdx run`. Cranelift in turn refuses `par`.

## Concurrency

- **`par` is the only parallel construct.** No threads you can create, no
  channels, no atomics, no locks, no `async`/`await` in the language.
- **The interpreter runs `par` serially.** Same answer, no speedup.
- **The HTTP server serializes handlers**: one mutex around the interpreter, so
  a CPU-bound route uses one core and blocks the others.
- **No speedup has been measured on more than one core.** On one vCPU the `par`
  form costs 33% more than the serial loop; the cause is an open question in
  [../BENCHMARKS.md](../BENCHMARKS.md).

## Memory

- **The native runtime never frees.** Peak RSS is fine where buffers are reused
  and grows in loops that allocate (`maps` 8.1 MB, `splitjoin` 6.0 MB against
  Go's 3.8 and 3.0). A long-running native program that allocates will grow.
- **No region or arena yet**, so there is no bounded-memory mode.

## Runtime behaviour

- **A runtime error aborts the program** with a span, not a resumable error.
  `result` is a value you build yourself; nothing in the runtime produces one
  except your own code.
- **No step budget in native programs**; the interpreter has one, HTTP requests
  get 50M steps.
- **Blocking builtins block a runtime thread.**
- **`ai:intent` blocks only run their `fallback:`**; there is no LLM provider in
  this build.

## Not built at all

- WebAssembly target, JS target, mobile targets.
- A language server, editor integration, or a real formatter beyond `mdx fmt`.
- Incremental builds; every `--native-all` build calls `cc` on the whole program.
- A license file: all rights reserved until one is chosen.
