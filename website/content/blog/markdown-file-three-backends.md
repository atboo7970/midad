---
title: "A Markdown file that runs: three backends, one output"
description: "midad is the AI-native language, the language agents write. How it compiles one Markdown file through three backends, what the numbers say on one machine, and what the benchmark does not prove."
date: 2026-12-07
tags: backends, compilation, benchmarks, markdown
---

# A Markdown file that runs: three backends, one output

midad is the AI-native language, the language agents write, and its program is a Markdown file. The frontmatter holds the module name and the permissions the program is allowed to use. The prose is the documentation. The fenced blocks are the program, and there is no second file to keep in sync with them.

Here is a whole program, saved as `shift.md`:

````markdown
---
midad: "0.1"
module: shift
---

# What a shift cost

The prose is the documentation. The fenced block is the program.

```fn
function total(amounts: list): number {
  let sum = 0;
  for a in amounts {
    sum = sum + int(a);
  }
  return sum;
}
```

```exec
let amounts = [12, 7, 30, 5];
print("total " + str(total(amounts)));
print("count " + str(len(amounts)));
```
````

`midad check` type-checks it, lints it and audits the permissions before anything runs. `midad run` interprets it. `midad build --native-all` compiles the whole thing ahead of time to a native executable, through one of two backends: a C backend that emits C and calls your compiler, or a Cranelift backend that needs no C compiler at all. `--backend auto`, the default, picks C when a C compiler is on the machine and Cranelift when it is not.

Run all of it on the file above, on a Linux box, with the current release (0.5.0 when I ran this):

```console
$ midad check shift.md
shift.md: ok
$ midad run shift.md
total 54
count 4
$ midad build --native-all --backend cranelift shift.md -o shift.cl
built shift.cl (native executable, whole program)
$ ./shift.cl
total 54
count 4
$ midad build --native-all --backend c shift.md -o shift.cbin
built shift.cbin (native executable via C, whole program)
$ ./shift.cbin
total 54
count 4
```

Three implementations of one language, and the same bytes out. That is the part worth writing about, because it is not free. Two native backends means two more chances to compute something the interpreter would not, and a language whose two compiled paths disagree with its own interpreter is worse than a language with one path.

## Why three

The interpreter is the definition. Every rule in the spec is whatever the interpreter does, and the two native backends are held to it. That ordering is deliberate: it means a new builtin can ship in the interpreter first, and the backends can catch up without anyone having to guess which behaviour was the intended one.

The C backend is the fastest path on every workload I have measured, and its failure mode is a compile error from `cc`. The Cranelift backend exists for the machine that has no C toolchain: it compiles the same subset straight to machine code and links libc and nothing else. On a whole-program C build, `ldd` shows three entries: `linux-vdso`, `libc`, and the loader. No runtime, no garbage collector, no interpreter inside the binary.

## What keeps them honest

Two CI jobs run on every push, and both of them can fail the build.

The first is `bench/examples_parity.py --check`. It takes every program in `examples/`, runs it in the interpreter, builds it with `--native-all --backend cranelift`, builds it with `--native-all --backend c`, runs both binaries, and compares the outputs and the exit codes with the interpreter's. A disagreement exits non-zero. The report it writes is committed, so the numbers are checkable rather than remembered. The latest: 11 examples, 5 of them buildable programs that agree on all three paths, 5 server examples that are interpreter-only by design (a whole-program native build cannot serve HTTP, and says so), and 1 file that must be refused on every path, a plain Markdown document with no `midad` header.

The second is the builtin table. `eval/coverage_cranelift.py` walks every builtin in `midad spec --json`, writes a minimal program for each, and asks each backend to build and run it. The result is one row per builtin and one column per backend, in `docs/BUILTIN-SUPPORT.md`. The counts there are the only place in the repository that states the counts, and a test recounts the table and fails if the rows disagree with it. Today: 74 builtins, the C backend builds 54 of them, Cranelift builds 35, and every cell is a probe result rather than a guess.

That gap is the interesting part. Cranelift does not cover `type_of`, the number parsers, `sort`, `json.*` except `json_get`, `db.*`, `crypto.*` or the HTTP responders yet. The C backend refuses a smaller set, and two of those refusals are principled rather than missing: `upper` and `lower` need a Unicode case table the C runtime does not carry.

The rule that makes those gaps survivable is that a backend refuses by name instead of compiling something that behaves differently. Take this file, `t.md`:

````markdown
---
midad: "0.1"
module: t
---

# type_of

```exec
print(type_of(1));
```
````

```console
$ midad build --native-all --backend cranelift t.md -o t.cl
native build failed: unsupported in native subset: call to non-native function type_of in native subset
$ echo $?
1
```

And this one, `u.md`:

````markdown
---
midad: "0.1"
module: u
---

# upper

```exec
print(upper("abc"));
```
````

```console
$ midad build --native-all --backend c u.md -o u.c
the C backend does not cover this program (native upper() is not supported yet: Unicode case mapping needs tables the C runtime does not carry; the interpreter has it); `--native-all` without `--backend` tries the Cranelift fallback, and `midad run` runs it in the interpreter
$ echo $?
1
```

And `--native-all` with no `--backend` does what that message says it does:

```console
$ midad build --native-all u.md -o u.auto
built u.auto (native executable via Cranelift; the C backend does not cover this program: native upper() is not supported yet: Unicode case mapping needs tables the C runtime does not carry; the interpreter has it)
$ ./u.auto
ABC
```

A refusal that names the builtin is a build you can fix. A backend that quietly answers `abc` for `upper("abc")` would be a bug nobody finds until it matters.

## The same discipline on the docs site

Every runnable code example on [midad.dev](https://midad.dev/) is executed by the build. The content directory holds 111 midad blocks, and `website/build.py` runs 110 of them through the compiler and compares the output with the text printed on the page: 67 that run, 26 that must be rejected by the checker with a named diagnostic, 6 that start a server and answer real requests, 6 that must fail at run time with a particular message, 3 project ones and 2 that pass a command argument to the program. The last block is a route program shown for reading. An example that stops matching is a build failure, not a stale paragraph.

The build also renders the tree twice and compares the two directories byte for byte, so nothing on the site can depend on the clock, the machine or directory order.

## The numbers, with their conditions

Two tables from `BENCHMARKS.md`, both measured on one 1-vCPU Linux box, median of three interleaved runs, whole process.

A 50-row, three-column table template, rendered 200,000 times:

| implementation | median |
| --- | --- |
| midad, interpreter | 543 ms |
| midad, C backend | 302 ms |
| midad, Cranelift backend | 406 ms |
| Go 1.26.6 | 147 ms |
| Node v22.23.5 | 171 ms |

And the interpreter on CPU work, against Go and Node on the same box:

| workload | what it does | midad | Go | Node |
| --- | --- | --- | --- | --- |
| loops | 20,000,000 additions in a `while` | 356 ms | 6.2 ms | 30.9 ms |
| fib | `fib(27)`, 393,000 recursive calls | 122 ms | 1.7 ms | 22.0 ms |
| json | build and stringify a 2,000-record structure | 13.7 ms | 28.3 ms | 22.6 ms |

All five implementations of the template print the same bytes, which the benchmark suite checks before it reports a time.

The interpreter is 57x slower than Go on the loop and 72x on `fib`. That is the honest state of it: the compiled backends are the fast paths, the interpreter is the definition and the thing you develop against. If you want one number to judge the project by, use the first table.

## What this does not prove

Five buildable examples agreeing is five examples. The parity job is a guard against drift on the programs the repository actually ships, not a proof about programs it has never seen. A backend can still be wrong in a way no example reaches, which is why the builtin table exists and why both jobs run on every push.

The other limit is coverage. Cranelift builds 35 of 74 builtins, so a program that leans on `db.*` or `json.*` will not build there today, and the refusal will tell you which function stopped it. That is a known gap with a list, not a surprise.

The language is 0.x, one contributor, no users. If you try it, the thing I want to hear about is a program where the three paths disagree, because that is the failure this whole post is about.

Install: a release archive from [github.com/midadlang/midad](https://github.com/midadlang/midad), `brew install midadlang/tap/midad` on macOS, or `cargo install midad`. Nothing to install if you just want to run something: the playground is at [midad.dev/docs/playground/](https://midad.dev/docs/playground/).
