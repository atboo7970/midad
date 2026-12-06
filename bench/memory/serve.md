---
midad: "0.1"
module: serve
permissions:
  listen: ["127.0.0.1:8791"]
---

# serve

One handler that allocates fifty maps, fifty lists and fifty strings per request
and keeps none of them. `bench/memory/run.sh` puts it under a keep-alive client
and samples the server's resident set while it answers.

The route names the function rather than carrying the body inline: a handler
written inline stays interpreted, and a named one is what `--native-handlers`
compiles.

```fn
function work(req: map): map {
  let i = 0;
  let total = 0;
  while (i < 50) {
    let m = {"k": i, "j": i + 1};
    let l = [i, i + 1, i + 2];
    let s = "abc" + str(i);
    total = total + len(l) + get(m, "k") + len(s);
    i = i + 1;
  }
  return respond(200, {"total": total});
}
```

```route:GET /work work
```
