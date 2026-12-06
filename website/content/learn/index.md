---
title: Learn midad
description: A path from zero: nine stages, each with a runnable example, a checkpoint and one exercise, and the whole language at the end in one program.
---

# Learn midad

This is the path to read if you have never written a midad program. Nine stages,
in order, each one page with one exercise. Everything on them is run by the build
that produces this site, on the binary that ships it, so what you see printed is
what the program prints.

## What you need

A terminal and `midad` installed - `midad --version` should answer. Nothing else:
no Rust toolchain, no editor plugin, no project. If the command does not answer
yet, [install it](../getting-started/install.md) first.

You do not need to know another language, but the path assumes you have written
something before. It does not explain what a variable is; it explains what midad
does differently.

## How a stage works

Every stage has the same six parts, so you always know where you are:

1. one line saying what you can do when the stage is over;
2. the code, in blocks the build executes;
3. a short explanation of what just happened, and no more than that;
4. a **checkpoint** - three things you should be able to do without looking back;
5. one **exercise**, with its solution on the page, also executed;
6. a link to the page that goes deeper.

Read the exercise, try it, then read the solution. The solutions are visible
because the site has nowhere to hide them, and because a solution nobody ran is
worth less than no solution at all.

## The nine stages

| stage | what you can do after it |
| --- | --- |
| [1. Run a program](01-run-a-program.md) | run a file, read the output, fix the two mistakes a first program makes |
| [2. Values and types](02-values.md) | name the type of any value and convert on purpose |
| [3. Decisions and loops](03-decisions.md) | branch, loop, and stop a loop when you mean to |
| [4. Functions](04-functions.md) | move code into a function with typed parameters and a return type |
| [5. Lists, maps and copies](05-lists-and-maps.md) | build a list or map and change it with the right call |
| [6. Missing values and errors](06-missing-and-errors.md) | say in a signature that a call may have no answer or may fail |
| [7. Files and grants](07-files-and-grants.md) | read and write a file, and declare exactly which files a program may touch |
| [8. A project and a server](08-a-project-and-a-server.md) | split a program across files and answer an HTTP request |
| [9. State, build and ship](09-state-build-ship.md) | keep state, build a binary, and put it somewhere a server can reach |

Stage 9 ends with [One program, start to finish](../tour/index.md), the whole
language in one program - the same pieces as the path, together, in about ten
minutes.

## When something does not work

Two commands answer most questions, and both are what the site itself uses:

```console
$ midad check .            # types, lints and permissions, without running anything
$ midad explain E0230      # what one diagnostic means, and the fix
```

Every diagnostic has a code, and every code has a page in the
[diagnostics reference](../reference/diagnostics.md). If an example on this site
behaves differently on your machine, check `midad --version` first: this site
documents 0.2.2.

## After the path

- The [handbook](../handbook/types.md) is the depth behind each stage: routes,
  templates, the database, native libraries, the security model.
- The [reference](../reference/index.md) is generated from the binary, so it
  cannot drift from what you are running.
- [What does not work yet](../limits.md) is the honest list, and it is worth ten
  minutes before you commit to the language.
