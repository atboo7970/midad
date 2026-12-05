# How midad is built

This note is for someone changing midad, not for someone using it. It says what
each crate does, how a file becomes a running program, and what to touch when
adding a feature. It is deliberately short on prose and specific about file
names, because the point is to save you a search.

## The pipeline

Every entry point runs the same four steps:

    source (.md) -> parse -> analyze -> a backend

1. **Parse** (`crates/midad-core/src/parse.rs`, with the block parser in
   `parse/block.rs`). The file is split into
   frontmatter and fenced blocks. Each fence has a language tag that decides how
   its body is parsed: `exec`, `fn`, `state`, `route:METHOD /path`,
   `command:NAME`, `html:NAME`, `types`, `native:NAME`, `ai:intent`. Prose outside
   fences is documentation and is dropped. The result is a `Program` plus a list
   of diagnostics; a file with no `midad:` version key is not a program at all
   and stops here with `E0001`.
2. **Analyze** (`crates/midad-core/src/check.rs`, exposed as `midad_core::analyze`).
   Types, name resolution, permission grants, route and entry-point rules. Every
   diagnostic carries a code (`E0xxx` static, `R0xxx` runtime), a span, and often
   a help line. This pass is what makes `midad check` useful and it runs before
   anything executes.
3. **A backend** takes the same `Program` and runs it, three ways:
   - the tree-walking interpreter, with a bytecode fast path for straight-line
     code (`crates/midad-core/src/runtime.rs`, `vm.rs`);
   - the C backend, which emits C and calls `cc` (`crates/midad-native/src/c_backend.rs`,
     with the emitters in `c_backend/`);
   - the Cranelift backend, which emits an object file and links it
     (`crates/midad-native/src/lib.rs`).
4. **The runtime** (`crates/midad-rt/src/lib.rs`) is shared by the two native
   backends: allocation, strings, lists, maps, json, the file and net builtins,
   and the `#[no_mangle]` entry points the generated code calls.

## Crates

| crate | what it holds | who calls it |
| --- | --- | --- |
| `midad-core` | lexer, parser, AST, checker, interpreter, bytecode | the CLI, both backends |
| `midad-rt` | the native runtime: values, refcounting, builtins | generated native code |
| `midad-native` | C backend, Cranelift backend, link steps | the CLI |
| `midad-cli` | `check`, `run`, `build`, `serve`, the HTTP server | the user |

The dependency direction is one way: `midad-cli` depends on everything,
`midad-native` depends on `midad-core`, and `midad-rt` depends on nothing in the
workspace. That is why the runtime can be linked into a 20 KB binary.

## Projects and imports

`crates/midad-core/src/project.rs` turns a file and its `imports:` into one
program before anything else runs. It walks the graph depth first, copies every
file into one buffer, and records each file's byte range. Parsing then runs per
range with `parse_at(src, start, end)`, so every span is an offset in the
shared buffer and still points into the file it came from; the CLI maps an
offset back to a path, line and column with `Sources::localize`.

The declarations are merged into the entry program, and the entry program's
frontmatter is the only one kept. That is the whole permissions rule: since the
checker reads `prog.front.permissions`, an imported file's grant cannot exist.

Modules are a rename, not a mechanism. Before merging, `rename_program` walks
one file and rewrites its declaration names to `alias__name`, plus every
reference to them inside that file, and rewrites qualified names (`money.total`,
`store.count`, `html("view.page")`) in every file to the same merged form. Only
name strings change: spans still point at the source bytes, and nothing
downstream of `project.rs` knows that modules exist, which is why the
interpreter and both native backends needed no change at all. The merged names
are allocated with `Box::leak` (one short string per declaration, for the life
of the process) because the AST borrows its names from the source buffer. A
`Sources::display` pass turns a merged name back into `module.name` before any
diagnostic is printed.
`exec`, `routes` and `commands` are simply not merged.

Nothing downstream knows about imports. The interpreter, the C backend and the
Cranelift backend receive a `Program` and cannot tell whether it came from one
file or six, which is why a new backend feature does not have to think about
them, and why `bench/examples_parity.py` runs the multi-file example through
all three paths like any other example.

## Values and memory

A value is a tagged union in the interpreter (`Value`) and a machine word in
native code. Strings and lists are reference counted in both; a string is a
heap block with a header (tag, length, parent, refcount), and lists grow in place
when they are unique and copy when they are shared.

Native code allocates and does not reclaim: there is no GC and no arena yet, so a
loop that builds values grows. `docs/RESOURCES.md` records that as the third
biggest gap and gives the measured peak RSS numbers.

## Permissions

A grant lives in the program's frontmatter and is checked twice:

- statically, in `check.rs`, which rejects a call whose target is not covered
  (`E0300` and friends) and rejects a computed target unless `"*"` is granted;
- at runtime, in the native builtins, which check the actual target again.

The native backends refuse to compile a program with a wildcard grant
(`reject_wildcard_grants`), because a binary that can open any path has thrown
away the property the language exists for. That refusal is deliberate; a program
that needs a runtime-chosen path runs on the interpreter only.

## Adding a feature end to end

A language feature is not done until all of these are true, and the order below
is the order that wastes the least work:

1. **Parse** it in `parse.rs`, with a diagnostic for the malformed case. Every
   rejection gets a code, and that code gets a test in
   `crates/midad-core/tests/error_codes.rs`.
2. **Type-check** it in `check.rs`, including the permission rule if it touches
   the outside world.
3. **Interpret** it in `runtime.rs`. The interpreter is the reference: it defines
   what the feature means.
4. **Compile** it in the C backend, then in the Cranelift backend. A backend that
   silently ignores a block is the bug this project keeps finding: routes were
   ignored, the entry function was never called, `function main` was refused.
   When you add a backend feature, add an example that prints something only that
   feature can produce.
5. **Prove parity**: `bench/examples_parity.py` builds every example on every
   backend and compares output. Server examples are interpreter-only by design
   and are named in the parity basis line rather than quietly dropped.
6. **Measure** anything claimed about speed, with interleaved runs on the same
   machine. `BENCHMARKS.md` records both directions, including the changes that
   were reverted because they were slower.

## Tests and the scoreboard

- `cargo test --workspace` runs everything: unit tests in the crates, the
  checker tests in `crates/midad-core/tests/`, whole-program tests in
  `crates/midad-native/tests/native.rs`, and the sandbox tests.
- `bench/examples_parity.py --check` is the parity gate CI runs.
- `bench/score.py` writes `docs/SCOREBOARD.md` from the source tree. It is
  strict by construction: a capability counts only when a test or an example
  exercises it, and an area with no measurement is left out of the mean instead
  of being scored as zero.

## The HTTP server

`midad serve` (and `midad run` on a file with routes) accepts connections on a
multi-threaded Tokio runtime and then executes the program behind a single mutex
(`crates/midad-cli/src/serve.rs`). Sockets are concurrent; program execution is
serialized. That is a design limit, not a bug: the language has no concurrency
primitives to share state with, so two handlers running at once would have to
share `state` without a rule for it. `docs/RESOURCES.md` records what it costs.

## Where the honest limits are written down

- `docs/LIMITS.md`: what is not checked, and what the backends do not cover.
- `docs/RESOURCES.md`: threads, memory, and the gaps ranked by cost.
- `BENCHMARKS.md`: every number, including the ones that came out badly.
- `docs/REVIEW.md`: the review findings that changed the design.

If you add a feature and it is not perfect, write the imperfection in one of
those four files in the same commit. A limit that is written down is a decision;
one that is not is a trap for the next person.
