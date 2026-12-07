---
title: midad documentation
description: The documentation for midad, the AI-native language, the language agents write. Its source files are Markdown. Install it, learn the language, and read the reference generated from the compiler.
---

midad is the AI-native language, the language agents write. Its source files are
Markdown: a `.md` file with a `midad:` header is a program: the prose is documentation, and the fenced
blocks are the code. There is no second file to keep in sync, because the
document and the program are the same document.

````midad run hello.md
---
midad: "0.1"
module: hello
---

# Hello

The function below is a fenced block; the sentence above it is documentation.

```fn
function greet(name: string): string {
  return "hello, " + name + "!";
}
```

```exec
print(greet("world"));
```
````

Three commands cover most of the language:

```console
$ midad check hello.md      # type-check, lint, audit permissions
$ midad run hello.md        # run the exec block
$ midad build hello.md -o hello
```

`midad run` on a file with `route:` blocks starts an HTTP server instead of
exiting. The same file can be a script, a CLI tool and a web app.

## Where to go

<div class="cards">
<a href="getting-started/install.md"><strong>Install midad</strong><span>Prebuilt binaries, cargo, Homebrew, or a source build.</span></a>
<a href="tour/index.md"><strong>Take the tour</strong><span>One program, built in steps, with the real output at each step.</span></a>
<a href="handbook/types.md"><strong>Read the handbook</strong><span>Types, control flow, functions, modules, permissions, routes, SQLite, diagnostics.</span></a>
<a href="reference/builtins.md"><strong>Look something up</strong><span>Every builtin, every diagnostic code, the operators and the layout rules, generated from the compiler.</span></a>
<a href="readiness.md"><strong>See how ready it is</strong><span>One score out of 100 across six dimensions, with the measurement and the source behind every point.</span></a>
</div>

## What this documentation is built from

Every page here comes from one of three places: the code at the commit the site
was built from, the two commands that describe the language (`midad spec` and
`midad explain`), or the repository's own `docs/`. The reference pages are
generated from those commands at build time, so they cannot describe a language
the binary does not have.

Every code example on the site is executed by the build, and the output you see
next to it is the output it produced. An example that stops working fails the
build rather than sitting here quietly wrong.

## What it is not

midad is at {{version}}. The `0.1` in a program's frontmatter is the language
version the parser accepts, not the release number. The language has no structs,
no generics, no closures, no package manager, and its lists and maps are untyped.
The compiler is moving fast, and some of what you might expect is missing. The
<a href="limits.md">limits page</a> is the repository's own list, rendered
unedited, and it is the one to read before you trust anything here. The
<a href="readiness.md">readiness score</a> is the same picture as one number,
with the working shown.
