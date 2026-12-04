<p align="center"><img src="assets/midad-logo-512.png" width="140" alt="midad"></p>

<h1 align="center">midad</h1>

<p align="center">A Markdown file that runs.</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#the-language">The language</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#security-model">Security</a> ·
  <a href="#status-and-roadmap">Roadmap</a> ·
  <a href="docs/getting-started.md">Docs</a>
</p>

---

## What it is

midad is a programming language whose source files are Markdown. A `.md` file with
an `midad:` header is a program: the prose is documentation, and fenced blocks are
the program. State, functions, HTTP routes and CLI commands each live in their
own block, in the place a reader would expect to find them.

````md
---
midad: "0.1"
module: hello
---

# Hello

```fn
function total(n: number): number {
  let i = 0;
  let sum = 0;
  while (i < n) {
    sum = sum + i;
    i = i + 1;
  }
  return sum;
}
```

```exec
print(str(total(5)));
```
````

```console
$ midad run hello.md
10
```

The same file can be served over HTTP. Routes are blocks, not decorators:

````md
```route:GET /todos/:id
let id = get(get(req, "params"), "id");
return respond(200, {"id": id});
```
````

A file written before the rename starts with `mdx: "0.1"` instead. That key is
still accepted, so old programs run untouched; a file with both keys is an
error.

A `.md` file without a valid `midad:` header is never executed. It is Markdown,
and `midad check` says so with a diagnostic instead of running it.

## Design goals

- **One file, one program.** Documentation and code cannot drift apart, because
  they are the same artifact.
- **No panics on bad input.** Type errors, overflow, division by zero and bad
  indexes are runtime errors carrying a source span. The interpreter has a step
  budget, so a runaway loop stops instead of hanging the process.
- **Capabilities are explicit.** File, network, process and listen access is
  granted per program in the frontmatter and checked before the program runs,
  then again at runtime. There is no ambient authority.
- **Two execution paths, one meaning.** A tree-walking interpreter runs the
  whole language. A Cranelift backend compiles a typed subset to native code,
  and a program it cannot compile is refused with a message naming the call,
  never silently reinterpreted.

## Quick start

Requires Rust (stable) and `cc`. Go and Node are only needed for the benchmark
suite.

```console
$ cargo build --release
$ target/release/midad check examples/todo_api.md     # type-check, lint, audit permissions
examples/todo_api.md: ok

$ target/release/midad run examples/greeter.md        # prints: hello 55 neutral
$ target/release/midad run examples/sales_report.md   # run from the repo root
$ target/release/midad run examples/todo_api.md       # REST API on 127.0.0.1:8787
$ target/release/midad run examples/html_page.md      # an HTML page from an `html:` template
$ target/release/midad fmt examples/greeter.md        # format in place
$ target/release/midad vendor lib/midad-web --into examples/notes-app/lib/web
                                                      # copy a library in, and
                                                      # record what was copied
$ target/release/midad build hello.md -o hello        # bundle interpreter + source
$ target/release/midad build hello.md --native-all -o hello-native   # C backend when cc is available
$ cargo test
```

## The language

| Block | What it declares |
| --- | --- |
| ` ```exec ` | Top-level statements, run by `midad run` |
| ` ```fn ` | Typed functions: `number`, `float`, `boolean`, `string`, `list`, `map`, `option`, `result`, `void` |
| ` ```state ` | Program state, optionally persisted to a file |
| ` ```route:METHOD /path ` | An HTTP route; `:name` captures a segment, a trailing `*` matches the rest |
| ` ```command:name ` | A CLI subcommand |
| ` ```native:name ` | A foreign function bound to a shared library, behind the `ffi` permission |
| ` ```ai:intent ` | An intent with a declared fallback (no model provider in this build) |

Errors are values. `option` and `result` carry `Some`/`None` and `Ok`/`Err`,
with `if let`, `?` propagation and `unwrap_or`. Parsing user input never aborts
the program: `int.parse(s)` and `float.parse(s)` return an option.

The standard library covers strings, lists, maps, JSON (`json.parse` once, then
`json.at` to walk it), dates (`time.now`, `time.iso`, `time.parse`,
`time.add_days`, UTC), file and HTTP access, and HTTP serving with request and
response headers, static files and catch-all routes.

A program can be several files. `imports:` in the frontmatter names other `.md`
files, and a directory with a `midad.toml` is a project that `midad run .` can
start:

```yaml
---
midad: "0.1"
module: ledger
imports:
  - ./lib/rows.md
  - ./lib/money.md
---
```

An imported file contributes its declarations and nothing else: its `exec`,
routes and commands never run, and its `permissions:` are ignored, so a library
cannot widen what the program that imports it is allowed to do.

Each imported file is a module, reached through its name: `rows.row(...)`,
`money.total(doc)`, `html("view.page")`. The name is the file's `module:`, or
what an import line asks for with `as`. Inside its own file a module keeps
writing its own declarations unqualified. Two files may both declare `add`;
`rows.add` and `cart.add` are different names, and `midad check` suggests the
qualified spelling when you forget it.

The files are merged before checking, so the interpreter and both native
backends see one program. [examples/ledger](examples/ledger) is a working project, and it is in
the parity gate: all three paths print the same output.
[examples/notes-app](examples/notes-app) is a framework-sized one: routes in
`main.md`, state in `lib/store.md`, and everything else from
[lib/midad-web](lib/midad-web), a small web framework written in midad itself
(responses, request reading, validation, view) and vendored into the app the way
a project without a package manager vendors anything.
[examples/links-app](examples/links-app) is the second app on the same framework,
with a different shape: it redirects, it generates codes, and it counts visits.

**Known limit:** each app carries its own copy of the four framework files
(`lib/web/`), because midad has no package manager and an import that climbs out
of a project directory does not travel (`W002`). That is three copies of the same
files today. `python3 bench/framework_copies.py` runs in CI and fails if they
drift apart, so they cannot silently disagree. A package manager, with a lock
file and a way to vendor from it, is on the roadmap.

Full guide: [docs/getting-started.md](docs/getting-started.md).

## Performance

Two execution paths, and they are not the same product. The **compiled** path
(`midad build --native-all`) is the fast one; the **interpreter** is the
fallback that runs a `.md` with no build step and serves routes, and it is one
to three orders of magnitude slower. Read the `native` column when comparing
with Go; the `interpreter` column is there to show what you give up for not
compiling.

On the 20-million-addition loop, measured here, min of five runs: C backend
5.1 ms, Cranelift 5.2 ms, Go 5.7 ms, interpreter 1590 ms. The claim is exactly
what that says: level with Go on a numeric loop when compiled, a tree-walking
interpreter otherwise. Nothing here claims midad is faster than Go.

Measured on a single vCPU sandbox, three runs each, median, whole process,
against Go 1.26.6 and Node v22.23.5 doing identical work. Full method, raw
tables and caveats: [BENCHMARKS.md](BENCHMARKS.md).

| workload | native | interpreter | Go | Node |
| --- | --- | --- | --- | --- |
| 20,000,000 additions | 8.8 ms | 3438 ms | 6.4 ms | 39.9 ms |
| `fib(27)` | 1.4 ms | 172.8 ms | 1.8 ms | 29.0 ms |
| 200,000 string appends | 1.4 ms | 7.1 ms | 6.1 ms | 22.3 ms |
| 20,000 pushes into a list | 1.0 ms | 19.1 ms | 1.2 ms | 25.7 ms |
| 20,000 puts into a map | 5.9 ms | 18.4 ms | 3.6 ms | 28.8 ms |
| building 2,000 JSON records | 8.2 ms | 14.4 ms | 29.7 ms | 25.5 ms |
| 200 splits and joins | 2.6 ms | 8.4 ms | 1.9 ms | 22.8 ms |
| HTTP, 8 keep-alive connections | 78,118 req/s | (same server) | 69,961 req/s | 45,426 req/s |

Those rows are milliseconds, so much of each Go time is process startup. The
workload that removes that is `heavy`: two billion iterations, about two
seconds of real work.

| `heavy`, 2e9 iterations | time | against Go |
| --- | --- | --- |
| midad, C backend (`--backend c`) | **772 ms** | **2.0x faster** |
| Go | 1576 ms | |
| midad, Cranelift | 2293 ms | 1.45x slower |
| Node | 2383 ms | |

The C backend emits the typed program as C and compiles it with `cc -O2`, so an
optimizing compiler does the strength reduction Cranelift does not do (constant
`% 7` and `% 13` become multiply-and-shift). It is the default for
`--native-all` when a C compiler is on `PATH`; a construct it does not cover
falls back to the Cranelift path and the build says so. `--backend cranelift`
forces the old path, `--backend c` refuses to fall back. It compiles all eight benchmark
workloads; every one prints the same line as the interpreter, and a test
rebuilds the suite through it and checks the values.

| workload | C backend | Go | |
| --- | --- | --- | --- |
| 20,000,000 additions | 0.4 ms | 6.4 ms | folded at compile time, not a runtime win |
| 5,000 object lookups | 1.0 ms | 29.9 ms | single-key scan, no full parse |
| 5,000 string appends | 0.6 ms | 6.4 ms | grown in place when the backend proves no aliasing |
| `fib(27)` | 0.8 ms | 2.0 ms | |
| 20,000 pushes into a list | 0.9 ms | 1.2 ms | |
| 200 splits and joins | 2.7 ms | 2.0 ms | slower: more allocation per piece |
| 20,000 puts into a map | 4.8 ms | 3.5 ms | slower: open addressing, string hash |

What those numbers do **not** say: the C backend needs a C compiler at build
time, there is no collector (so programs that build many short-lived values pay
in peak memory), and `state` blocks, `ai` blocks, routes, commands and FFI are
still refused by name rather than compiled. Those, plus the Cranelift path for the
rest, are the honest boundary of "2.0x faster than Go on a sustained numeric
loop".

## Security model

- Permissions are declared per program (`fs_read`, `fs_write`, `net`, `env`,
  `listen`, `ffi`, `eval`) and enforced twice: statically by `midad check`, then
  at runtime.
- Native builds refuse wildcard grants, because the compiled runtime has no
  permission table to consult.
- Static file serving refuses `..` and symlink escapes; routes run under a step
  budget and a per-request time budget.
- Errors carry spans and never panic. Fuzzing and stress testing are in progress
  and their results will be published here when they exist.

**No third-party security audit has been performed.** The review in
[docs/REVIEW.md](docs/REVIEW.md) was written by the authors of this project, and
it is not an audit. Treat this as pre-1.0 software.

## Status and roadmap

Status: **0.1, early, not production-ready.** The language is settled enough to
write real programs; the tooling and the native backend are still filling in.

Done:

- Interpreter with the full language, a static checker and a permission audit
- Cranelift native backend: JIT, AOT functions, whole-program AOT for the typed
  subset with `print`, `int`/`float` conversion and collection printing
- HTTP server: routing, params, query, headers in and out, static files,
  catch-all routes, JSON bodies, `before` blocks that run middleware on every
  request and hand the route its per-request state, and routes that mount a
  library's handler (`route:GET /items api.list`)
- `option`/`result` with `?`, `if let` and `unwrap_or`
- `html:` templates that take their hole values as a map, so a view is callable
  from anywhere (`html("view.page", {"title": t})`)
- Multi-file projects: `imports:` with cycle, duplicate and missing-file
  errors, permissions that do not flow, and a `midad.toml` entry manifest
- Measured benchmark suite against Go and Node

Next:

- Native coverage for `split`/`join` and `keys` (string-valued lists), plus
  `state` blocks, routes and commands
- Fuzzing on the parser, checker and JSON path; Miri or a sanitizer run; server
  stress tests
- `try`/`catch` or a `result` channel for the remaining fallible builtins
- String interpolation
- A real `ai:intent` provider, behind the same permission model

## Documentation

- [docs/IDENTITY.md](docs/IDENTITY.md): what this language is for, what it does
  not solve, and what we would have to prove

| | |
| --- | --- |
| [CHANGELOG.md](CHANGELOG.md) | What changed, and what to do about it |
| [docs/getting-started.md](docs/getting-started.md) | Write your first program |
| [docs/tutorial.md](docs/tutorial.md) | One program, built in eleven steps, with real output at each step |
| [docs/cookbook.md](docs/cookbook.md) | Recipes: sum, split, CSV, par, result, option, files, json, routes, ffi |
| [docs/architecture.md](docs/architecture.md) | For changing midad: pipeline, crates, and how to add a feature |
| [SPEC.md](SPEC.md) | Language specification, and what is not met yet |
| [BENCHMARKS.md](BENCHMARKS.md) | Measured numbers, method and limits |
| [docs/RESOURCES.md](docs/RESOURCES.md) | Cores, threads and memory today, the gaps, and the plan |
| [docs/LLM-BRIEF.md](docs/LLM-BRIEF.md) | The language brief a writer gets, and nothing else |
| [docs/LLM-EVAL.md](docs/LLM-EVAL.md) | One measured run: can a model write midad first time |
| [docs/macos.md](docs/macos.md) | Install and run on macOS, and what is unverified there |
| [docs/LIMITS.md](docs/LIMITS.md) | What does not work yet, for a bigger project |
| [docs/REVIEW.md](docs/REVIEW.md) | Author review: what was found and fixed |
| [docs/friction-log.md](docs/friction-log.md) | What still gets in the way, and what was fixed |
| [docs/vps-deploy.md](docs/vps-deploy.md) | Run a routed site on a server |

## License

MIT, copyright 2026 Mohamed Elbayoumi. See [LICENSE](LICENSE).
