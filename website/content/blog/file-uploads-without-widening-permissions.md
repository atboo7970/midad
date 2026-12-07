---
title: "File uploads without widening a language's permission model"
description: "midad is the AI-native language, the language agents write. How it added photo uploads without a second permission model: the bytes never become a value, and the grant is checked before the part is touched."
date: 2026-12-07
tags: permissions, uploads, security, design
---

# File uploads without widening a language's permission model

midad, the AI-native language, is built so that programs declare what they may touch in the frontmatter. A file that wants to write needs an `fs_write` grant naming where it may write. A file that wants to make an HTTP request needs `net`; one that wants to serve needs `listen`. The checker reads that block before anything runs, and the interpreter checks the same grants again at the call site, because a path can be built from a request.

So the awkward request, when it came, was a photo upload. A route that saves a file needs to write bytes that arrived over HTTP, to a path that depends on the request. There are three ways to build that, and two of them are how languages usually lose this property.

- Turn the bytes into a value the program can hold. A value can be copied, logged, stored and passed to any function, so the language needs a byte type that behaves like every other value, and every rule that talks about values now applies to the contents of a file.
- Add a second, weaker door: `upload` writes wherever the framework says, checked by the framework, with its own rules. Now the language has two answers to "where may this program write", and the second one drifts.
- Keep the bytes out of the language, and make the write go through the check that already exists.

midad took the third. This is how it works, including the bug I shipped in the first version of it.

## The bytes never become a value

The only carrier midad has for bytes is a string, and a string is valid UTF-8 by definition. A JPEG is not. So a file part cannot travel as a value at all, and that turns out to be the useful constraint rather than the problem.

A `multipart/form-data` body is split the way a form body is, with one difference. Text fields land in the body map as strings. A file part lands as a map of four things: `filename`, `content_type`, `size`, and `part`, which is a handle. No bytes. This is the map the route sees:

```json
{"photo": {"filename": "cat.jpg", "content_type": "image/jpeg", "size": 12, "part": 4294967296}}
```

The server keeps the bytes and hands the program a number. `upload(part, path)` is the only way back to them, and it is the only builtin that turns a part into a file. A program can copy the handle, log it, compare it, put it in a database row. It cannot read the bytes, because there is no builtin that answers bytes as a value.

## The handle is a request, not a token

A handle that a program could keep and use later would be a capability: save it, and the next request can write the previous request's bytes. That is a hole that looks like a feature. So a handle is `epoch << 32 | index`, where the epoch is allocated per request.

```rust
pub fn put(epoch: u64, index: u64, bytes: Vec<u8>) -> i64 {
    let handle = (epoch << 32) | index;
    if let Ok(mut t) = table().lock() {
        t.insert(handle, bytes);
    }
    handle as i64
}

/// Take the bytes a handle names, removing them. `None` means the handle is not
/// live: another request's, already used, or never issued.
pub fn take(handle: i64) -> Option<Vec<u8>> {
    if handle <= 0 {
        return None;
    }
    let key = handle as u64;
    table().lock().ok()?.remove(&key)
}
```

Three things follow from that, and each one has a test:

- Taking removes the entry, so a handle works once even inside its own request.
- The epoch counter starts at 1, so a handle is never `0`, which is what a program that lost the value and defaulted it would send.
- The server drops the epoch when the response is built, so a handle from an earlier request names nothing rather than the next request's bytes at the same index.

The last one is the interesting test. It puts a part under one epoch, drops that epoch, puts a different part at the same index under a new epoch, and asserts that the first handle names nothing while the second one works:

```rust
#[test]
fn a_handle_from_another_request_is_not_live() {
    let first = new_epoch();
    let second = new_epoch();
    let handle = put(first, 0, b"first".to_vec());
    drop_epoch(first);
    // The second request's table is separate even at the same index.
    let other = put(second, 0, b"second".to_vec());
    assert_ne!(handle, other, "two requests must not issue the same handle");
    assert_eq!(take(handle), None, "a dropped request's handle must name nothing");
    assert_eq!(take(other).as_deref(), Some(&b"second"[..]));
    drop_epoch(second);
}
```

There is an end-to-end version of the same claim in the server tests, because the unit test only proves the table does what the table says. The test uploads a photo, then posts the numbers 1 through 63 as a `part` from a fresh request, and requires that none of them writes a file. Whatever the first request's handle was, a later request must not be able to spend it.

## The grant is checked before the part is touched

Here is the whole of the builtin, from the interpreter:

```rust
"upload" => {
    need(2)?;
    match (&a[0], &a[1]) {
        (Value::Int(handle), Value::Str(p)) => {
            // The grant is checked before the part is touched, so a
            // refused write does not consume the handle and the
            // message is about the permission rather than the part.
            if !fs_ok_runtime(&perms.fs_write, p, &self.prog.dir) {
                return rt(span, format!("`upload` on \"{p}\" denied: missing `fs_write` permission"));
            }
            let bytes = match crate::uploads::take(*handle) {
                Some(b) => b,
                None => {
                    return rt(
                        span,
                        "`upload` refused: that part is not from this request".to_string(),
                    )
                }
            };
            if bytes.len() as u64 > MAX_FILE_BYTES {
                return rt(span, format!("`upload` refused \"{p}\": {} bytes is over the 16 MiB (16777216 byte) limit", bytes.len()));
            }
            Ok(Value::Bool(std::fs::write(crate::check::anchored(&self.prog.dir, p), &bytes).is_ok()))
        }
        _ => bad("expected (number part, string path)"),
    }
}
```

The order of those four checks is the design. The grant comes first, so an unpermitted upload fails with a message about the permission rather than about the part, and a refused write does not consume the handle. The handle comes second, the size third, and the write last.

`fs_ok_runtime` is the same function `write_file` uses. That is the whole point: one answer to "where may this program write", for both builtins.

## Watching the check without an upload

You do not need the upload builtin to see the check work. Any write does it. This program declares one grant, then builds a path that tries to leave it:

````markdown
---
midad: "0.1"
module: w
permissions:
  fs_write: ["./public/"]
---

# where a write can land

```exec
let name = "../escape.txt";
print(str(write_file("public/" + name, "hello")));
```
````

`midad check` accepts it, because the path is computed and a computed path cannot be decided statically. `midad run` refuses it:

```console
$ midad check w.md
w.md: ok
$ midad run w.md
w.md:12:11
  × R0001: `write_file` on "public/../escape.txt" denied: missing `fs_write`
  │ permission
    ╭─[w.md:12:11]
 11 │ let name = "../escape.txt";
 12 │ print(str(write_file("public/" + name, "hello")));
    ·           ──────────────────┬──────────────────
    ·                             ╰── `write_file` on "public/../escape.txt" denied: missing `fs_write` permission
 13 │ ```
    ╰────
$ echo $?
1
```

Nothing was written outside `public/`. The check resolves the target and compares it with the grant on canonical paths, so `public/../escape.txt` is `escape.txt` beside the program, which the grant does not cover. A grant under a symlinked directory still works, because the parent is resolved on both sides; a symlink standing at the granted path refuses, because it would let a link rewrite what the grant covers.

A filename that arrives from a client is exactly this case. The route below builds the path from `photo.filename`, and the grant decides the rest. The program does not sanitise the name, because the answer does not depend on the name looking safe.

## The route

A complete upload route, in the same file as the rest of the app:

````markdown
---
midad: "0.1"
module: photos
permissions:
  listen: ["127.0.0.1:8797"]
  fs_read: ["./public/"]
  fs_write: ["./public/"]
static: "./public"
---

# Photos

```route:POST /photos
let body = get(req, "body");
let photo = get(body, "photo");
if (type_of(photo) != "map") {
  return respond(400, {"error": "send one file part named photo"});
}
let part = int_or(str(get(photo, "part")), 0);
let name = str(get(photo, "filename"));
if (not upload(part, "public/" + name)) {
  return respond(500, {"error": "the write failed"});
}
return respond(201, {"url": "/" + name, "size": get(photo, "size")});
```
````

```console
$ midad run photos.md
midad: listening on http://127.0.0.1:8797
$ curl -s -F 'photo=@cat.jpg;type=image/jpeg' -F 'caption=a caption' http://127.0.0.1:8797/photos
{"size":10,"url":"/cat.jpg"}
```

`cat.jpg` is 10 bytes in that run, and the file on disk is those 10 bytes. The text field arrived beside the file part and the route could have read it, which is what makes a form with a caption and a photo one request rather than two.

Send the same request with a `filename` of `../../etc/passwd` and the grant refuses it, in the answer rather than only in a log:

```console
$ curl -s -F 'photo=@cat.jpg;filename=../../etc/passwd' http://127.0.0.1:8797/photos
{"error":"`upload` on \"public/../../etc/passwd\" denied: missing `fs_write` permission"}
```

A body whose delimiter disagrees with the `boundary` in the header is a 400 before any program sees it, rather than a 200 with a truncated file, and a request with no file part at all is the route's own 400.

Everything in this post was run against midad 0.5.0.

## The bug in the first version

The first version of `upload` read the handle as the target. The grant check takes a path, the call takes `(part, path)`, and the code passed the wrong argument, so every literal path looked like a computed one to the checker: the check that should have accepted `/tmp/x` at compile time refused it, and the whole feature was quietly stricter than `write_file` in a way no example caught, because every example used a computed path.

The fix was one argument. The durable part is the test. `upload` and `write_file` take their target in different positions, and that is the only way they are allowed to differ, so a test holds the pair to the same answer on four shapes of grant:

| grant | call | both must |
| --- | --- | --- |
| the exact literal path | literal | accept |
| a different literal path | literal | refuse, naming `fs_write` |
| the exact literal path | computed | refuse |
| a directory | computed | accept |
| `*` | computed | accept |

Five rows, both builtins, same answers. A change to one that leaves the other behind fails the build.

## What it does not do

- No streaming. The whole body is read before the route runs, and a body over 1 MiB is a 413 before a program sees it. `upload` has a 16 MiB ceiling, the same constant `write_file` uses, but over HTTP the 1 MiB body cap is reached first, so today that second check never fires. The largest file a request can carry is 1 MiB.
- No rename, no move, no delete. `upload` writes the bytes where the program says and answers whether it did.
- No handing a part to another request. That is the point of the epoch. If the route never calls `upload`, the bytes are dropped with the epoch, so a part the program ignores costs memory for one request and nothing after.
- Not in the compiled backends yet. The C backend and Cranelift both refuse `upload` by name, the same way they refuse the other builtins that depend on the interpreter's capability checks, and `docs/BUILTIN-SUPPORT.md` carries the measured row. A whole-program native build of a route program is refused anyway, because it cannot serve HTTP.

The property I wanted is the boring one: an uploaded file is a file the program was already allowed to write. Nothing about the request changes what the program may do, and the language did not grow a second way to answer that question.

midad is MIT, at [github.com/midadlang/midad](https://github.com/midadlang/midad). The playground runs programs in the browser at [midad.dev/docs/playground/](https://midad.dev/docs/playground/).