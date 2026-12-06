---
title: Reading a request
description: The request module of the midad web library: path params, query values, body fields, and the state a before block declares.
---

Every route receives one map, and the values a route wants are nested inside it:
`get(get(req, "params"), "id")`. The `request` module is that expression, once,
with every absent case decided. Each helper answers a plain value, so a route
stays readable.

| Function | Answers | When it is absent |
| --- | --- | --- |
| `request.param(req, name)` | a path segment, as a string | `""` |
| `request.id(req, name)` | a path segment, as a number | `-1` |
| `request.query(req, name)` | a query-string value | `""` |
| `request.text(req, name)` | a body field, trimmed | `""` |
| `request.int_field(req, name, fallback)` | a body field as a number, from a JSON integer or a form string | the fallback |
| `request.field(req, name)` | a body field, as an option | `None` |
| `request.body(req)` | the whole body, as a map | `{}` |
| `request.body_size(req)` | the body's size in bytes, as it arrived | `0` |
| `request.ctx(req, name)` | what a `before` block declared, as an option | `None` |
| `request.ctx_text(req, name)` | the same, as a string | `""` |
| `request.ctx_id(req, name)` | the same, as a number | `-1` |

A body is JSON (`content-type: application/json`) or a form
(`application/x-www-form-urlencoded`), so a plain `<form method="post">` reaches
the same `request.text(req, "title")` a JSON client does, with no JavaScript
involved. A body of any other type is refused with a message naming the two the
server reads.

`request.ctx` exists because a handler only receives the request. A `before`
block declares the request's state, and that state is copied into `req["ctx"]`
after the block runs, so a route answered by a library handler can read it.

## One request, every helper

````midad run request-example.md
---
midad: "0.1"
module: request_example
imports:
  - ./request.md
---

```exec
let req: map = {
  "params": {"id": "42"},
  "query": {"page": "2"},
  "body": {"title": "  buy ink  ", "n": 7, "tags": ["a"]},
  "ctx": {"user": "amal", "id": 9}
};
print("param id: " + request.param(req, "id"));
print("param absent: [" + request.param(req, "slug") + "]");
print("id: " + str(request.id(req, "id")));
print("id absent: " + str(request.id(req, "slug")));
print("query page: " + request.query(req, "page"));
print("text title: [" + request.text(req, "title") + "]");
print("int_field n: " + str(request.int_field(req, "n", 0)));
print("int_field absent: " + str(request.int_field(req, "m", 5)));
print("ctx_text user: " + request.ctx_text(req, "user"));
print("ctx_id id: " + str(request.ctx_id(req, "id")));
print("field tags present: " + str(is_some(request.field(req, "tags"))));
```
````

```output
param id: 42
param absent: []
id: 42
id absent: -1
query page: 2
text title: [buy ink]
int_field n: 7
int_field absent: 5
ctx_text user: amal
ctx_id id: 9
field tags present: true
```

## The module as it ships

```lib lib/midad-web/request.md
```
