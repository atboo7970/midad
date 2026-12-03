---
midad: "0.1"
module: functionmax
---

```fn
function larger(a: number, b: number): number {
  if (a > b) {
    return a;
  }
  return b;
}
```

```exec
print(str(larger(17, 42)));
```
