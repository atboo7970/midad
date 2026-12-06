---
title: "1. Run a program"
description: The first stage of the path: run a midad file, read what it printed, and fix the two mistakes a first program usually makes.
---

# 1. Run a program

After this stage you can run a midad file, read what it printed, and fix the two
mistakes a first program usually makes.

If `midad --version` does not answer yet, [install it](../getting-started/install.md)
first. The path starts once it does.

## A file that runs

Save this as `hello.md`, then run `midad run hello.md`:

````midad run
---
midad: "0.1"
module: hello
---

# Hello

```exec
print("hello, world");
```
````
```output
hello, world
```

Three things are doing work there.

The **frontmatter** is what makes the file a program. `midad:` names the
language version and `"0.1"` is the only one; `module:` names this file for
another file that imports it, and it can wait until stage 8.

The **`exec` fence** holds statements that run from the top. `print` writes one
line to standard output.

The **prose** - the heading, this paragraph, the table you are about to meet -
is documentation. The runtime skips it. That is the idea worth keeping: the
explanation and the code are the same file, and they cannot drift apart because
you moved one.

## The loop you will live in

Change the string, run again, look at the output. That is the whole development
cycle, and it needs no build step and no watcher.

Now break it on purpose. Delete the frontmatter and keep the `exec` block:

````midad check:E0001
# Hello

```exec
print("hello, world");
```
````

A Markdown file without the `midad:` key is never executed, and `midad check`
says which key is missing instead of running half a program. Put it back.

The other mistake a first program makes is joining text to a number:

````midad check:E0230
---
midad: "0.1"
module: hello
---

```exec
print("total: " + 41);
```
````

Nothing converts on its own here, which is the subject of the next stage. The
fix is to convert the number yourself: `print("total: " + str(41));`.

## Checkpoint

Without looking back, you should be able to:

- say which key makes a Markdown file executable, and what happens without it;
- run a file and predict what `print` will output;
- name the fence that holds top-level statements.

## Exercise

Write `greeting.md` so that `midad run greeting.md` prints exactly these two
lines:

```text
hello, Cairo
hello, 2026
```

The second line has a number in it, so the string and the number have to be
joined on purpose.

````midad run greeting.md
---
midad: "0.1"
module: greeting
---

```exec
print("hello, " + "Cairo");
print("hello, " + str(2026));
```
````
```output
hello, Cairo
hello, 2026
```

If you wrote `print("hello, " + 2026)`, the checker refused it with `E0230` and
the program never ran. `str` is the conversion, and it takes any value.

## Where to go deeper

The file shape and the tooling around it - `midad check`, `midad fmt`,
`midad build`, routes - are on [Your first program](../getting-started/first-program.md).
The fence table is there too.

Next: [2. Values and types](02-values.md).
