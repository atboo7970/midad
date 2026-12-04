---
midad: "0.1"
module: bench
permissions:
  listen: ["127.0.0.1:9101"]
---

```route:GET /health
return respond(200, {"ok": true});
```
