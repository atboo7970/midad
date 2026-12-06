---
midad: "0.1"
module: static_files
static: "./examples/site"
permissions:
  listen: ["127.0.0.1:8792"]
  fs_read: ["./examples/site/"]
---

# Static files

`static:` in the frontmatter serves a directory for every path no route matched.
Run it and fetch `/index.html`.

```route:GET /health
return respond(200, {"status": "ok"});
```
