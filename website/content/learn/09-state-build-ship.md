---
title: "9. State, build and ship"
description: The ninth stage of the path: state that outlives a call, the three shapes of midad build, and the way from a file to something someone else can run.
---

# 9. State, build and ship

After this stage you can keep a value across calls, turn the program into a
binary, and put it somewhere a server can reach it.

## State that outlives a call

A `state` block declares a value at file scope. Functions and routes read and
write it, and it lives as long as the program does:

```text
state
  visits: number = 0
```

````midad run state.md
---
midad: "0.1"
module: state
---

```state
visits: number = 0
```

```exec
visits = visits + 1;
print("visit " + str(visits));
visits = visits + 1;
print("visit " + str(visits));
```
````
```output
visit 1
visit 2
```

For a server, that is the difference between a counter that survives a request
and one that resets. What it is not is persistence: the value is gone when the
process exits.

To keep it, name a file in the frontmatter with `persist:`, and the state is
loaded at startup and rewritten after every run:

```yaml
---
midad: "0.1"
module: counter
persist: "count.json"
permissions:
  fs_read:  ["count.json"]
  fs_write: ["count.json"]
---
```

That block is not run on this page - it writes a file - so it is written out
rather than executed. `persist` needs both file grants, and the path rules from
stage 7 apply to it exactly as they do to `read_file`.

## Three ways to build

```console
$ midad build hello.md -o hello                 # interpreter and source in one file
$ midad build hello.md --native greet -o hello  # one function compiled to machine code
$ midad build hello.md --native-all -o hello    # the whole program compiled
```

The first is a bundle: the interpreter and your source in one executable, so it
runs anywhere without the `.md` file beside it. The other two emit real machine
code, through a C compiler or through Cranelift, and refuse by name anything they
cannot compile rather than guessing.

All three keep the permission checks. The grants are baked into the binary, and a
program that computes a path at run time is refused instead of being handed a
wildcard it never asked for.

## Ship it

A binary and a route are enough for a small service: copy the binary to a host,
give it the address to listen on, and keep it running. The details - systemd,
a reverse proxy, what the server does and does not do, and the macOS case - are
on [Deploying a site](../getting-started/deployment.md).

## Checkpoint

- Say what a `state` block gives you that a `let` inside a function does not.
- Say what `persist:` adds to that, and which grants it needs.
- Name the build form that produces an executable which does not need the `.md`
  file next to it.

## Exercise

Give the counter a function: `bump(): number` adds one to `visits` and answers
the new value, and the program prints what two calls answer.

````midad run bump.md
---
midad: "0.1"
module: bump
---

```state
visits: number = 0
```

```fn
function bump(): number {
  visits = visits + 1;
  return visits;
}
```

```exec
print(str(bump()));
print(str(bump()));
```
````
```output
1
2
```

A function that changes state is not pure, and that is allowed here on purpose:
state is the program's, and a function can change it the way it can change a
list it was handed.

## Where you are now

You have written a program, named its types, branched and looped, moved code into
functions, used lists and maps, handled absence and failure, touched a file with
a grant, served a request, kept state and built a binary. That is the language.

The tour is the same language in one program, start to finish, if you want to see
the pieces together: [One program, start to finish](../tour/index.md). Everything
else on the site is reference, and the reference pages are generated from the
binary rather than written by hand.
