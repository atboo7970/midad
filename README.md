<p align="center"><img src="assets/mdx-logo-512.png" width="140" alt="mdx"></p>

<h1 align="center">mdx</h1>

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

mdx is a programming language whose source files are Markdown. A `.md` file with
an `mdx:` header is a program: the prose is documentation, and fenced blocks are
the program. State, functions, HTTP routes and CLI commands each live in their
own block, in the place a reader would expect to find them.

````md
---
mdx: "0.1"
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
$ mdx run hello.md
10
```

The same file can be served over HTTP. Routes are blocks, not decorators:

````md
```route:GET /todos/:id
let id = get(get(req, "params"), "id");
return respond(200, {"id": id});
```
````

A `.md` file without a valid `mdx:` header is never executed. It is Markdown,
and `mdx check` says so with a diagnostic instead of running it.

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
$ target/release/mdx check examples/todo_api.md     # type-check, lint, audit permissions
examples/todo_api.md: ok

$ target/release/mdx run examples/greeter.md        # prints: hello 55 neutral
$ target/release/mdx run examples/sales_report.md   # run from the repo root
$ target/release/mdx run examples/todo_api.md       # REST API on 127.0.0.1:8787
$ target/release/mdx fmt examples/greeter.md        # format in place
$ target/release/mdx build hello.md -o hello        # bundle interpreter + source
$ target/release/mdx build hello.md --native-all -o hello-native
$ cargo test
```

## The language

| Block | What it declares |
| --- | --- |
| ` ```exec ` | Top-level statements, run by `mdx run` |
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

Full guide: [docs/getting-started.md](docs/getting-started.md).

## Performance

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
| mdx, C backend (`--backend c`) | **739 ms** | **2.1x faster** |
| Go | 1584 ms | |
| mdx, Cranelift | 2296 ms | 1.45x slower |
| Node | 2374 ms | |

The C backend emits the typed subset as C and compiles it with `cc -O2`, so an
optimizing compiler does the strength reduction Cranelift does not do (constant
`% 7` and `% 13` become multiply-and-shift). Its hello-world binary is 20 KB
against Go's 2.3 MB and its peak RSS on the loop workloads is 1.5 MB.

What that number does **not** say: the C backend covers the scalar subset only
(numbers, booleans, string literals, `print`, `if`, `while`, calls), so it
refuses lists, maps, options, results and most builtins by name rather than
guessing, and it needs a C compiler at build time. Five of the seven workloads
above still run through Cranelift or the interpreter. `state` blocks, routes and
commands build interpreted, where they are far behind. Extending the C backend
over the collections is the next step, and until then the honest claim is "2.1x
faster than Go on a sustained numeric loop, over a subset of the language".

Memory and CPU are measured the same way:

| | mdx | Go | Node |
| --- | --- | --- | --- |
| peak RSS, 20,000,000 additions | 1.5 MB (C backend), 2.1 MB (Cranelift) | 1.8 MB | 50.5 MB |
| startup, hello world | 0.4 ms (C backend), 0.5 ms (Cranelift), 5.4 ms (interpreter) | 0.7 ms | 19.7 ms |
| HTTP server, idle RSS | 4.8 MB | 6.6 MB | 46.0 MB |
| HTTP server, CPU per request | 0.033 ms | 0.030 ms | 0.190 ms |

The interpreter's 12.4 MB peak is the Rust binary's own mappings, not the work.
A stripped Cranelift binary is 1.2 MB against Go's 2.3 MB; unstripped it is
5.6 MB, because it carries the Rust runtime and its symbols. The C-backend
binary is 20 KB, since it links only libc.

## Security model

- Permissions are declared per program (`fs_read`, `fs_write`, `net`, `env`,
  `listen`, `ffi`, `eval`) and enforced twice: statically by `mdx check`, then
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
  catch-all routes, JSON bodies
- `option`/`result` with `?`, `if let` and `unwrap_or`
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
| [docs/getting-started.md](docs/getting-started.md) | Write your first program |
| [SPEC.md](SPEC.md) | Language specification, and what is not met yet |
| [BENCHMARKS.md](BENCHMARKS.md) | Measured numbers, method and limits |
| [docs/REVIEW.md](docs/REVIEW.md) | Author review: what was found and fixed |
| [docs/friction-log.md](docs/friction-log.md) | What still gets in the way, and what was fixed |
| [docs/vps-deploy.md](docs/vps-deploy.md) | Run a routed site on a server |

## License

Not yet chosen. Until a license file is added, all rights are reserved.
