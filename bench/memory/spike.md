---
midad: "0.1"
module: spike
permissions:
  listen: ["127.0.0.1:8791"]
---

# spike

Two handlers for the one question a steady load cannot answer: does the memory a
single request takes come back when the request is over?

`/big` builds a list of four hundred thousand strings in one request, which is a
few tens of megabytes. `/work` is the small handler from [serve.md](serve.md).
`bench/memory/run.sh` sends one `/big` and then twenty thousand `/work` and
prints the resident set at each stage: a process that gives the memory back
returns to where it started, and one that keeps it for reuse does not.

```fn
function big(req: map): map {
  let l = [];
  let i = 0;
  while (i < 400000) {
    push(l, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" + str(i));
    i = i + 1;
  }
  return respond(200, {"n": len(l)});
}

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

```route:GET /big big
```

```route:GET /work work
```
