# What midad is for

A short, honest memo. What problem this language exists to solve, what it
plausibly solves, what it does not, and what we would have to measure before
claiming more. Written after the first working version; it will be wrong in
places, and the point is to make those places checkable.

## 1. The pain points, with sources

**(a) Memory safety is still the largest single source of serious
vulnerabilities in widely used software.** Microsoft's security response team
reported that about 70% of the CVEs it assigns are memory-safety issues
([MSRC, 2019](https://www.microsoft.com/en-us/msrc/blog/2019/07/a-proactive-approach-to-more-secure-code)).
Chromium reports the same figure for its serious security bugs
([chromium.org](https://www.chromium.org/Home/chromium-security/memory-safety/)),
and CISA cites both when urging a move to memory-safe languages
([CISA, 2023](https://www.cisa.gov/news-events/news/urgent-need-memory-safety-software-products)).

**(b) Code written by AI is measurably less secure than code written by
people, and it is now a large share of new code.** The first systematic study
of GitHub Copilot found about 40% of 1,689 generated programs contained a
security-relevant weakness
([Pearce et al.](https://dl.acm.org/doi/full/10.1145/3610721)). Veracode's 2025
report on 100+ LLMs and 80 CWE-based tasks found 45% of generated samples
failed security tests
([Veracode](https://www.veracode.com/wp-content/uploads/2025_GenAI_Code_Security_Report_Final.pdf),
[summary](https://www.helpnetsecurity.com/2025/08/07/create-ai-code-security-risks/)).
The failure is not that models write nonsense; it is that they write plausible
code that compiles and then does something unsafe with input, files or the
network.

**(c) The supply chain and the build are where ordinary programs get
complicated.** A JavaScript project pulls hundreds of transitive packages from
strangers, and the incidents are well known: `event-stream` (2018) shipped
stolen credentials through a maintainer handoff, `node-ipc` (2022) shipped
protest code to users' machines, and the pattern keeps repeating
([postmortem](https://safeguard.sh/resources/blog/event-stream-npm-2018-package-trust-lessons)).
Meanwhile the languages people reach for are stuck between "fast but dangerous"
and "safe but slow": Python needed a decade to make the GIL optional
([PEP 703](https://peps.python.org/pep-0703/),
[docs](https://docs.python.org/3/howto/free-threading-python.html)), and the
fast-and-safe option has its own costs, below.

## 2. What midad plausibly addresses

**A program is a Markdown file.** The file that explains what a program does is
the program. No build config, no `package.json`, no virtualenv, no lockfile, no
`node_modules`. There is nothing to install to run it and nothing to audit but
the file and the engine. That removes a whole class of supply-chain risk by
removing the dependency graph, and it is the single design decision everything
else follows from.

**Capabilities are declared in the file and enforced by the engine.** A program
that reads files says `fs_read: ["notes/*.md"]`; one that listens says
`listen: ["127.0.0.1:9101"]`. Anything not granted fails at the call. The
native build refuses wildcard grants outright, so "just grant everything" is
not a build that exists. This is the direct answer to (b): the dangerous thing
about generated code is usually what it is allowed to touch, and here that is a
short list a human can read in the header.

**Two execution modes from one source.** `midad run` interprets, which is slow
but never refuses; `midad build --native-all` compiles the typed subset with the
C backend (`cc -O2`), falling back to Cranelift when there is no C compiler;
both are fast. A program outside the subset is refused with the call that is not
supported, never silently downgraded. The measured gap between the paths, and
the ratios to Go and Node, are in [BENCHMARKS.md](../BENCHMARKS.md), which is
regenerated from the harness; this page does not restate them, because a number
quoted here is a number nobody regenerates.

**It is small.** The engine is one 11.4 MB binary (the v0.6.0 linux x86_64
release). A compiled program is small too: the C backend emits 17 KB for the
whole-program example, Cranelift about 1.2 MB. An idle HTTP server sits at
4.8 MB of RSS at 0.033 ms of CPU per request. Those are measured numbers on one
vCPU, not aspirations.

## 3. What midad does not address

- **It is not a systems language.** There is no borrow checker. Memory is
  reference-counted blocks with copy-on-write collections; the runtime is
  `unsafe` Rust with tests under Miri, not a proof. We cannot claim the memory
  safety of Rust, and the engine's own unsafe code has had an authors-only
  review, not an external audit.
- **It is not faster than Go overall.** Against Go the compiled backend now
  wins six of eight (loops 1.14x, strcat 11.4x, lists 1.7x, json 29.6x, fib
  1.55x, heavy 1.77x), ties on maps (1.03x slower) and loses on splitjoin
  (1.7x slower). The interpreter is far behind everything.
- **There is no ecosystem.** No registry, no third-party packages, and
  therefore no library for JSON schemas, HTTP clients beyond the built-in one,
  database drivers, or anything else. For now that is the price of having no
  supply chain.
- **The native path is narrower than the language.** `state` blocks, routes and
  commands do not build natively yet.
- **Markdown as syntax is a trade.** It reads well and it makes prose and code
  one artifact; it also means the grammar has to treat fences and frontmatter
  carefully, and no editor gives you real language support on day one.

## 4. Problems inside Go and Rust that a level above could handle better

**Go: error handling is verbose, and the community has said so for a decade.**
The Go team's own 2025 post opens by calling verbosity "one of the oldest and
most persistent complaints about Go"
([go.dev/blog/error-syntax](https://go.dev/blog/error-syntax)). The pattern is
`if err != nil { return err }` repeated at every call. midad uses `Result<T, E>`
with `?`-style propagation and `unwrap_or`, so the happy path stays linear and
the failure path is visible at the signature. Go also makes "absent" a zero
value (empty string, 0, nil pointer, nil interface that is not nil), which is a
recurring source of bugs; midad has `Option` with an explicit `None`, and
`Some`/`unwrap_or` in the type system.

**Rust: the safety is real and the ergonomics cost is real.** The Rust project
itself frames the problem: "using async I/O makes Rust significantly harder to
use… Async Rust is Rust on hard mode"
([Rust Project Goals, 2025](https://goals.rust-lang.org/2025h1/async.html)).
Lifetimes, `Pin`, `Send + Sync`, and choosing between runtime ecosystems are
costs paid on every program, including the ones that will never be
performance-critical. midad gives up the guarantees that create those costs
(no borrow checker, no lifetimes, no async colouring: I/O inside a program is
blocking, and concurrency is not part of the language yet, the server runs
requests on a thread pool) and pays for it with reference counting. That is a real trade, and it is the wrong trade for a kernel and the
right one for a script that fetches a page and writes a report.

**Both: the program is not the artifact you hand someone.** In Go and Rust a
program is a repository plus a module path plus a toolchain version. midad's
answer is one file, with its permissions, its code and its documentation in the
same place.

## 5. AI compatibility: what actually makes a language easy to write and verify

The evidence so far says models are good at plausible code and bad at knowing
what is safe to do with it. So a language that wants to be AI-friendly should
optimise for **verification**, not for looking like training data:

- **One canonical form.** One way to write a construct; `midad fmt` normalises.
  Generated code is then comparable and diffable. (The AI-first language `toke`
  makes the same argument from the grammar side
  ([tokelang.dev](https://tokelang.dev/docs/about/design/)).)
- **A small, closed surface.** No macros, no operator overloading, no
  metaprogramming, no reflection. A model cannot generate a construct the
  engine does not have, and a reviewer can hold the whole language in their
  head.
- **Effects visible in the header.** The permissions block is a
  machine-checkable statement of what the program may touch. An agent reviewing
  a diff can reject a change that adds `fs_write` without reading the body.
- **Deterministic, loud failures.** Errors are values with a type, not
  exceptions or panics; the runtime traps on bad input rather than continuing
  with a garbage value.
- **Types the compiler actually uses.** The native build is only possible
  because the typed subset is checked, and its refusal message names the call
  it could not compile, which is exactly the feedback a generating model needs.

What we do **not** have yet, and should not claim: no evaluation of midad against
an LLM benchmark, no comparison of generation accuracy against Python or Go, no
canonical-form guarantee strong enough to make two correct programs
byte-identical, and no proof that the permission header stops a determined
adversary (it stops accidents and narrows intent; the sandbox around the
process is the OS's, not ours).

## 6. The pitch, in one sentence

**midad is a small language where the program is a readable Markdown file, the
permissions it needs are declared in the same file and enforced by the engine,
and the same source runs interpreted or compiles to a native binary near Go
speed.**

Everything above that is either measured and cited, or a limit we have written
down.

## 7. What we would have to prove

1. **Generation accuracy.** Same task set, midad vs Python vs Go vs TypeScript,
   N models, scored on correctness and on whether the program stays inside its
   declared capabilities. If midad does not win, the AI argument is decoration.
2. **Sandbox strength.** An adversarial suite: a program that tries to escape
   its grants, in the interpreter and in native builds. Today the grants are
   enforced at the call sites we wrote; that is not the same as a hardened
   sandbox, and the difference is testable.
3. **The speed claim, properly.** A workload with seconds of real work, so
   process startup stops dominating, plus allocations and memory high-water
   marks. Until then "near Go" is a statement about milliseconds.
4. **Ergonomics, measured.** Time-to-first-working-program for people who have
   not seen the language, and error-recovery rate. The Go and Rust complaints
   above are documented; that our answer is better is not.
5. **A real program.** One non-trivial service built in midad, with its
   dependencies counted, so "no supply chain" means something concrete.
6. **LLM-writes-midad.** Give a model the specification only, ask for N small
   programs (parse a file, sum a column, serve a route, handle a bad input),
   and measure the share that parse, type-check and run correctly. Then the
   same tasks in a mainstream language, same model, same prompt budget. Report
   the share, not an anecdote. This is the experiment that decides whether the
   AI-compatibility section is an argument or a claim.

## 8. Where we actually stand on speed

The `heavy` workload (two billion iterations, about two seconds of work, so
process startup is noise) is the one that measures code generation rather than
startup:

| | `heavy` |
| --- | --- |
| midad, C backend (`--backend c`) | **875 ms** |
| Go 1.26.6 | 1589 ms |
| midad, Cranelift | 2276 ms |
| Node 22 | 2420 ms |

The C backend is **1.8x faster than Go** here (1.82x measured; an earlier
session measured 2.04x for the same workload) and 2.6x faster than our Cranelift
path, because an optimizing C compiler strength-reduces the constant `% 7` and
`% 13` that Cranelift leaves as hardware `idiv`. Its hello binary is 20 KB
against Go's 2.3 MB.

It compiles all eight benchmark workloads now: about 28x faster than Go on the
JSON-record row, which is mostly compile-time folding (the record is a literal
in the generated C) and not a runtime win; about 13x on 200,000 string appends
(the backend proves the variable owns its buffer and grows it in place); level
on lists, `fib`, maps and splitjoin. What it still refuses, by name: options, results, `?`, `if let`, `state`
blocks, `ai` blocks, routes, commands and FFI. It also needs a C compiler at
build time, and with no collector, allocation-heavy programs pay in memory.

One question this raises is whether emitting C is wise compared with emitting
Rust, given that C hands us no memory safety. The measured answer so far: the
generated code has no pointer arithmetic of its own (it is calls into a small
runtime plus typed locals), bounds and lookups are checked in every mode, and
checked integer arithmetic costs 7.3% on `heavy` and nothing on the collection
rows (see BENCHMARKS.md). If the checks ever start to show real safety gaps, the
fallback is to emit Rust and let `rustc` own the same job; that alternative is
not built yet, so nothing here claims it is slower or faster.

So the standing phrasing is: "1.8x faster than Go on a sustained numeric loop,
over the language constructs the backend covers, with the spread between
sessions (1.8x to 2.0x) stated rather than hidden." Extending coverage to
options, results and the remaining builtins is what turns that into a
whole-language claim, and that is the next milestone, not a finished result.
