---
title: Playground
description: Run a midad program in this page. The interpreter is the one the midad binary uses, compiled to WebAssembly, and nothing is installed.
---

# Playground

This box runs a real midad program. The interpreter behind it is the same one
the `midad` binary uses, compiled to WebAssembly, and the program runs in your
browser: nothing to install, no account, and nothing you type is sent anywhere.

Press Run and read what it printed. Change the program and press Run again.

<div class="playground"></div>

## The program it opens with

The box starts on this file, which is a complete midad program: the frontmatter
makes it one, the prose is documentation, and the `exec` block is what runs.

````midad run hello.md
---
midad: "0.1"
module: hello
---

# Hello

```exec
print("hello from midad");
```
````
```output
hello from midad
```

## What it cannot do

The playground grants no permissions at all, so a program that reaches for the
host stops with the diagnostic that names the grant it is missing. The parts of
the interpreter that need an operating system are not in this build either, so
there is nothing behind those grants to use.

- **Files.** `read_file` and `write_file` stop with `E0300`: there is no
  `fs_read` or `fs_write` grant, and no filesystem to grant one for.
- **The database, a native library, a server.** `db.open`, a `native:` block and
  a `route:` stop the same way: `db`, `ffi` and `listen` are not granted, and the
  module is built without SQLite, without a shared library to load and without a
  socket to listen on.
- **The network.** `http_get` is refused by name: the module has no HTTP client,
  so it answers that it is not available in this build rather than pretending
  the request failed.
- **AI intents.** An `intent` stops with `ai permission not granted`; there is no
  model behind this page.
- **One file.** `imports:` are not followed, so a program that imports another
  file stops instead of running with the import silently missing.

A grant written in the program's own frontmatter does not help: the sandbox
replaces the frontmatter before it runs, so a program that grants itself
`fs_read: ["*"]` is still refused.

Every run is bounded, so a mistake cannot hang the page:

| limit | value |
| --- | --- |
| steps | 20 million |
| wall clock | 5 seconds |
| printed output | 64 KB |
| call depth | 128 frames |
| source | 16 KB |

Run past any of them and the run stops with a message naming the limit it hit.
Stop kills the run immediately.

## How it runs

The module is {{wasm_mb}} MB, {{wasm_kb}} kB gzipped, and the page does not fetch it until you
press Run. Each run gets a fresh Web Worker, so a program that loops forever
cannot freeze the page and one that crashes the interpreter cannot leave a
half-broken instance behind: Stop kills the worker, and the next Run starts a
new one. The worker asks the page for the clock and for random bytes, which is
what the interpreter would otherwise get from the operating system.
