---
midad: "0.1"
module: hosted
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function show(req: map): map {
  let id = str(get(get(req, "params"), "id"));
  let q = str(get(get(req, "query"), "q"));
  return respond(200, id + "|" + q + "|0");
}
function big(req: map): map {
  let xs = [];
  let i = 0;
  while i < 500 {
    xs = push(xs, {"id": i, "name": "item-" + str(i), "price": 1.5, "tags": ["a", "b"], "ok": true});
    i = i + 1;
  }
  return respond(200, xs);
}
```
```route:GET /links/:id show
```
```route:GET /big big
```
