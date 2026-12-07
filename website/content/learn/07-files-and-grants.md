---
title: "7. Files and grants"
description: The seventh stage of the path: the permissions block, fs_read and fs_write, why the checker refuses a file before it runs, and where a relative path resolves.
---

# 7. Files and grants

After this stage you can read and write a file, and you can say exactly which
files your program is allowed to touch.

## A program declares what it may reach

Nothing is granted by default. A program that reads a file says so in its
frontmatter, and the grant is part of the program, not a flag on the command
line:

```yaml
---
midad: "0.1"
module: report
permissions:
  fs_read:  ["books.json", "data/"]
  fs_write: ["out.json"]
---
```

`fs_read` covers `read_file`; `fs_write` covers `write_file`. A directory entry
such as `"data/"` covers everything under it. There are grants for the network,
environment variables, a database, a listening address, native libraries and
intents, and they are all in the same table in
[Permissions and the frontmatter](../handbook/permissions.md).

The grant is checked twice: once by `midad check` before anything runs, and again
at run time against the actual path.

## Without the grant, it does not run

````midad check:E0300
---
midad: "0.1"
module: nofile
---

```exec
if let Some(text) = read_file("books.json") {
  print(str(len(text)) + " bytes");
}
```
````

The program never starts. That is the point of declaring the grant in the file:
a reader can see what a program reaches without running it, and the checker can
refuse the ones that reach further than they said.

## With the grant, it writes

````midad run write.md
---
midad: "0.1"
module: write
permissions:
  fs_write: ["out.json"]
---

```exec
let book = {"title": "Dune", "pages": 412, "read": false};
let ok = is_ok(write_file("out.json", json.stringify(book)));
print(str(ok));
```
````
```output
true
```

`write_file` answers a `result`: `Ok(bytes written)` when the write happened, `Err` with the OS message when it did not. `read_file`
answers an `option`: `Some(text)` when it could read, `None` when it could not,
which is why the example above uses `if let Some(text) = ...` and not a check for
an error.

## Where a relative path points

A relative path in a grant and in a call resolves against the directory of the
`.md` file, not the directory you happened to start the program from. So
`fs_read: ["data/"]` and `read_file("data/ok.txt")` mean the `data/` beside the
program, whether a launcher, a service manager or a `--watch` run started it.

That matters more than it looks: a grant that means something different depending
on where the process started is not a grant. Absolute paths are used exactly as
written. A native build refuses a relative grant by name and asks for the
absolute path, because its runtime compares paths as written and cannot anchor
them.

## Checkpoint

- Name the two grants for files, and which call each one covers.
- Say what `read_file` answers when the file is not there, and what the shortest
  honest way to handle it is.
- Explain why the grant lives in the frontmatter rather than in a command-line
  flag.

## Exercise

Write two files in one program, `a.txt` and `b.txt`, with one grant that covers
both, and print both answers.

````midad run two.md
---
midad: "0.1"
module: two
permissions:
  fs_write: ["a.txt", "b.txt"]
---

```exec
print(is_ok(write_file("a.txt", "first")));
print(is_ok(write_file("b.txt", "second")));
```
````
```output
true
true
```

If you wrote `fs_write: ["*.txt"]`, the checker refuses it: a grant is a literal
path or a directory, not a pattern. `"*"` is the wildcard, and it is a decision
you write down on purpose.

## Where to go deeper

[Permissions and the frontmatter](../handbook/permissions.md) has every grant,
how a target is matched, and what a computed path needs.
[The security model](../handbook/security.md) says what the checks do and do not
cover.

Next: [8. A project and a server](08-a-project-and-a-server.md).
