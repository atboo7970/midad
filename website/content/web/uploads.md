---
title: Uploads
description: A file part is not a string. It arrives as a handle, and upload(part, path) writes it under the program's fs_write grant. The shape of the entry, the route, and the two caps.
---

A multipart body's text fields land in the body map exactly as a urlencoded
form's do: `get(body, "title")` is a string. A file part cannot land that way,
because a file's bytes are not a string. It lands as four fields:

| Field | What it holds |
| --- | --- |
| `filename` | the name the client sent |
| `content_type` | the part's `Content-Type`, or `application/octet-stream` when it sent none |
| `size` | the number of bytes the client sent, as a number |
| `part` | a handle, a number, naming the bytes the server is holding |

`upload(part, path)` is the only way to those bytes. It writes them under the
program's `fs_write` grant, through the same check `fs.write` gets, and answers
`true` when the write happened. The grant is the whole story about where an
upload can land: a path outside it is refused, not written somewhere else. The
directory the path names has to exist already; neither `upload` nor `fs.write`
creates one, and a write into a missing directory is refused with a message
that names the directory rather than the grant.

## The route that takes a photo

The shape of it: read the entry, refuse a body that carries no file, then hand
the handle to `upload`. A request that sends a file part gets `201` and the name
it was written under; a request that sends a JSON body instead gets `400`,
because there is no file in it.

````midad serve
---
midad: "0.1"
module: photo_route
imports:
  - ./request.md
  - ./responses.md
permissions:
  listen: ["127.0.0.1:8813"]
  fs_write: ["./"]
---

```route:POST /photos
let body = get(req, "body");
let photo = get(body, "photo");
if (type_of(photo) != "map") {
  return responses.bad_request("send one file part named photo");
}
let part = int_or(str(get(photo, "part")), 0);
let name = str(get(photo, "filename"));
if (not upload(part, name)) {
  return responses.server_error("the upload could not be written");
}
return responses.created({"url": "/" + name, "size": get(photo, "size")});
```
````

```requests
POST /photos file photo cat.png abc
POST /photos {"photo":"cat.png"}
```

```output
POST /photos -> 201 {"size":3,"url":"/cat.png"}
POST /photos -> 400 {"error":"send one file part named photo"}
```

## Reading the entry without the bytes

Everything except the bytes is ordinary data, so a route can check a file before
it decides to write it: the name, the type, the size. The handle is the one
field that is not data, and `upload` is the only thing that accepts it.

````midad run photo-entry.md
---
midad: "0.1"
module: photo_entry
---

```exec
let body = {"photo": {"filename": "cat.png", "content_type": "image/png", "size": 3, "part": 1}};
let photo = get(body, "photo");
print(str(get(photo, "filename")) + " " + str(get(photo, "content_type")));
print(str(get(photo, "size")));
```
````

```output
cat.png image/png
3
```

## The two caps

- **The body's.** A request body over 1 MiB is a `413` before the route runs.
  There is no streaming: the whole body is read first, so 1 MiB is the largest
  upload a request can carry.
- **The file's.** `upload` refuses a part over 16 MiB, the same ceiling
  `write_file` has. A part that size cannot arrive inside a 1 MiB body, so this
  is the check that keeps the two limits from disagreeing later.

Both are the server's answers, not the program's: a route never sees a body it
was refused.

## Where it runs

`upload` needs the interpreter's capability check, so the C backend and
Cranelift refuse it by name, as they refuse the other builtins that read or
write outside the program's own memory. A program with an upload route runs
with `midad run`; `docs/BUILTIN-SUPPORT.md` carries the measured row.

[A demo app](demo.md) is the framework end to end, and `examples/signin` in the
repository has this same `POST /photos` route inside a real app that also takes
sign-ups and sessions.
