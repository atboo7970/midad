# What does not work yet, for a bigger project

A plain list, so you find the wall before you hit it. Nothing here is a plan;
[RESOURCES.md](RESOURCES.md) and [../SPEC.md](../SPEC.md) hold the intentions.

## Structure

- **Imports exist, a package manager does not.** `imports:` in the frontmatter
  joins files into one program and each file's declarations are reached through
  its `module:` name (or an `as` alias). What is missing is everything above
  that: no versioning, no registry, no dependency resolution. `midad vendor`
  copies a library in and records a fingerprint of each file, so a copy that has
  drifted is a `W003` warning from `midad check`; that is drift detection, not
  dependency management.
- **No types of your own.** No structs, records, enums or classes. A map with
  string keys is the only record.
- **No generics, no closures, no function values.** A function name can be an
  argument for a `fn` parameter and nothing else. See "Functions are arguments,
  not values" below.
- **No tests framework and no debugger.** `midad check`, `midad fmt` and running the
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

The C backend (`midad build --native-all`, the default when `cc` exists) covers a
subset and refuses the rest by name rather than miscompiling it:

- routes, commands, FFI
- `read_file` and the other blocking builtins
- `eval_source`
- assigning a different type to an existing variable
- a local variable whose name is a C keyword (`short`, `int`, `free`, ...)

A `state` block is a file-scope cell in a C build, and an `ai:intent` call
lowers to the intent's own `fallback` value, because a native binary has no
model to call; an intent with no fallback is refused by name. A function named
`main` is emitted as `mxf_main` rather than refused, and the binary runs the
`exec` block and then the entry function (`entry:` or `main`), like the
interpreter.

Anything on that list runs in the interpreter and needs `--backend cranelift`
or plain `midad run`. Cranelift in turn refuses `par`, and for now `state`
blocks and `ai` intents, which the C backend already covers.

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

## Native builds and `persist:`

A native build refuses a program with `persist:` by name. The interpreter loads
the `state` block from that file at startup and writes it back after every run;
nothing in the native runtime does, so a binary built from such a program used to
run, print the right output and silently lose the state (two runs of the same
binary both started from zero, and no file was written). Until the native runtime
persists, the refusal is the honest answer.

## HTML templates

`html:NAME` blocks are Pug-style: indentation is the nesting, `{{ expr }}`
inserts a value with HTML escaping on, `{{! expr }}` inserts it raw, and
`html("NAME")` renders the template to a string, and `html("NAME", {"k": v})`
binds those names for the holes, so a template can be called from anywhere
instead of only where its data happens to be in scope. What they do not have:

- **No typed parameters.** The second argument is a map of values, so every
  bound hole is typed `any` inside the template: a hole that expects a list and
  gets a number fails at render time, not at check time. A misspelled hole name
  is still a static error (`E0241`) when the map is written out at the call,
  because its literal keys are bound for the hole check. Pass a map held in a
  variable and the holes go unchecked entirely.

- **Every backend renders a template that branches or loops.** The interpreter
  runs the template's instruction list, the C backend emits that list as C (one
  buffer, a real `if`, a `for` over the list's items), and the Cranelift backend
  emits it as blocks with the output buffer as each block's parameter.
  `four_paths.rs` checks that the three render the same bytes for a template
  with a loop, nested loops, a nested `if`/`else`, a raw hole in a loop and a
  loop over an empty list. One native limit: a loop variable is a string,
  number or float, because the native subset has no dynamic values, so a loop
  over a list of lists is refused by name on a native build.
- **A native build binds a template's holes by name.** The interpreter reads a
  hole's value from the map you pass, so `html("t", {"name": other})` renders
  `other`. A native build reads it from the variable named after the hole, so on
  a native build the map must map each key to the variable of that name;
  `html("t", {"name": other})` is refused by name there instead of silently
  rendering `name`.
- **No partials, includes or layout inheritance.** One template cannot use
  another; `html("NAME")` is the only way in and only from program code.
- **No filters or pipes.** `{{ ... }}` holds the language's own expression
  syntax and nothing else.
- **No unescaped-by-default mode.** `{{ expr }}` escapes `& < > " '`. Markup
  you built yourself goes in through `{{! expr }}`.
- **No whitespace control.** Text is emitted exactly as written: no trimming and
  no pretty-printing, so nested elements come out on one line.
- **Rendering is shared, not reimplemented.** A template compiles to one
  instruction list (`html::program`), which the interpreter runs and the C
  backend emits; the flat plan is that list without control flow. A template
  produces the same bytes on every path. `examples/html_page.md` is checked for
  exactly that by `bench/examples_parity.py`, and `four_paths.rs` for a template
  that branches and loops.
- **Sibling lines must share one indentation.** A dedent that lands between two
  levels is an error (`E0253`), not something to guess at.

## Runtime behaviour

- **A runtime error aborts the program** with a span, not a resumable error.
  `result` is a value you build yourself; nothing in the runtime produces one
  except your own code.
- **No step budget in native programs**; the interpreter has one, HTTP requests
  get 50M steps.
- **Blocking builtins block a runtime thread.**
- **`ai:intent` blocks only run their `fallback:`**; there is no LLM provider in
  this build.

## Integer safety

- **Checked by default in every backend.** `+ - * / %` refuse to overflow: the
  interpreter stops with `R0001: integer overflow` or `division by zero`, and
  every compiled build (C and Cranelift) prints one line,
  `midad runtime error: integer overflow` (or `division by zero`), and exits 1.
  A compiled program no longer dies on SIGFPE and no longer wraps
  around to a wrong number.
- **The checks cost something.** On the 2e9-iteration `heavy` workload the C
  backend takes 1543 ms with checks and 1393 ms without (about 11% slower), min
  of 5 runs on one vCPU. `MIDAD_C_UNCHECKED=1 midad build ...` restores the old
  behaviour for benchmarking only; do not ship a binary built that way.
- **`int()` refuses rather than guesses.** A string that is not a whole number,
  or a float outside the i64 range, is an error instead of a zero or a
  saturated maximum. For input that may be bad, use `int.parse(s)` (an option)
  or `int_or(s, n)` (a fallback); both now work in the interpreter, the C
  backend and the JIT.
- **`float` arithmetic is unchecked.** `f64` overflow becomes `inf`, not an
  error, and there is no integer type wider than i64.

## Not built at all

- WebAssembly target, JS target, mobile targets.
- A language server, editor integration, or a real formatter beyond `midad fmt`.
- Incremental builds; every `--native-all` build calls `cc` on the whole program.
- A license file: all rights reserved until one is chosen.

## Wildcard permissions do not compile

`fs_read: ["*"]` (and the same for `fs_write`, `net`, `env`) is honoured by the
interpreter, which checks each call at runtime, and refused by the native
backends, which bake the allowed paths into the binary and cannot enforce a set
that has no members. The message is "a native build cannot enforce
`fs_read: ["*"]`: grant exact paths or hosts, or run the program interpreted".

The same rule reaches one level up: a computed target such as
`read_file(path)` needs `"*"` to pass the static checker (`E0300`), so a program
that reads a path chosen at runtime runs interpreted only. A literal path is
what compiles. `examples/sales_report.md` is the worked example.

## A native build cannot serve HTTP

`midad build --native-all` produces one executable that runs the `exec` block
and the functions it calls. A file with `route:` blocks is refused by both
native backends rather than compiled into a binary that ignores its routes: an
artifact that starts, does nothing, and exits 0 is worse than an error. Use
`midad run` for anything that serves.

`command:` blocks are different, and the C backend builds them: the executable
dispatches on `argv[1]` the way `midad run file.md <command>` does, binds `args`
to the words after the command name as a list of strings, runs only that command
(`exec` does not run), and exits 2 with ``unknown command `name` `` on stderr
for a name it does not have. The Cranelift backend does the same: each command
body is compiled to a function of one parameter, `args`, and the generated C
main dispatches to it.

## A native C binary grows with the work it does

The C backend's runtime allocates and never frees. Every string, list, map and
render result stays resident for the life of the process, so a native binary
built from a program that loops a million times holds a million allocations.
Measured on the template workload: 16.7 MB at 100,000 renders, 32.0 MB at
200,000 and 62.6 MB at 400,000, about 160 bytes each (`BENCHMARKS.md` has the
table). The Cranelift backend refcounts and stays flat at 4.3 MB on the same
workload.

This is a memory model, not a bug in one path, and it is written down rather
than fixed badly. An arena freed at the end of a loop body would not be sound
without escape analysis: a render's result can be assigned to a variable
declared outside the loop, and freeing it there is a use-after-free. The sound
fix is reference counting in the C runtime and an emitter that owns incref on
copy and decref on overwrite and on scope exit, which is the discipline the
Cranelift backend already uses. Until then: a native C binary is fine for a
program that does a bounded amount of work, and a program that allocates in an
unbounded loop belongs on the Cranelift backend or the interpreter.

## Functions are arguments, not values

A parameter typed `fn` takes the name of a function (`twice(double, 3)`, see
SPEC 6.2). It is done by writing one ordinary copy of the callee per function
passed, before the checker runs. That keeps all four backends identical and
keeps permissions static, and it has these limits, which are by design:

- No closures: nothing captures a variable.
- A function name cannot be stored in a list or map, returned, bound with `let`
  or computed. There is no run-time function value, so there is no `map(xs, f)`
  over a list of functions and no callback table chosen by data.
- `fn` has no signature. Wrong argument types surface as ordinary type errors
  inside the copy, with a note saying which function it was made for.
- A function with a `fn` parameter is only checked once it is called; a
  `W009` warning marks one that never is.
- Every distinct function passed makes another copy, so a function called with
  many different names grows the compiled program by that many copies.
- There are no builtin `map`, `filter` or `sort_by`: lists are untyped, so a
  general one would need the same untyped-list casts the language already
  asks for. Write the loop, or write the small `fn` helper you need.

Run-time function values (a function in a list, returned from a function) would
need a function type in the checker and an indirect call in each backend, and
closures would also need captured environments and effect tracking. Neither is
planned.
