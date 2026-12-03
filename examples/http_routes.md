---
midad: "0.1"
module: http_routes
permissions:
  listen: ["127.0.0.1:8791"]
---

# HTTP routes

Two routes in one Markdown file: a JSON health check and a greeting that reads a
query parameter. `midad serve` (or `midad run`) starts it; `curl` proves it.

```state
visits: number = 0;
```

```fn
function greet(name: string): string {
  return "hello " + name;
}
```

```route:GET /health
visits = visits + 1;
return respond(200, {"status": "ok", "visits": visits});
```

```route:GET /hello/:name
let name = get(get(req, "params"), "name");
return respond(200, {"message": greet(name)});
```
