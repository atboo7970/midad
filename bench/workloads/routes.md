---
midad: "0.1"
module: bench_routes
permissions:
  listen: ["127.0.0.1:PORT"]
---

# routes

Serve one dynamic route and answer requests on it. This is the workload the
product exists for: a compiled handler answering HTTP, no interpreter in the
request path. `bench/suite.py` starts it, sends requests over one keep-alive
connection, and times them; the Go and Node files next to this one do the same
work, and the last response body has to match in all three.

```fn
function show(req: map): map {
  let p = get(req, "params");
  let q = get(req, "query");
  return respond(200, str(get(p, "id")) + "|" + str(get(q, "q")));
}
```

```route:GET /k/:id show
```
