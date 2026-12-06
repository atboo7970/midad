---
midad: "0.1"
module: bench_heavy_fn
---

# heavy_fn

The same work as `heavy.md`, with the loop and its bound inside a function
rather than in `main`. Every runtime prints the same integer as `heavy.md`.

```fn
function work(n: number): number {
  let total = 0;
  let i = 0;
  while (i < n) {
    if (i % 7 == 0) {
      total = total + i % 13;
    } else {
      total = total + 1;
    }
    i = i + 1;
  }
  return total;
}
```

```exec
print(str(work(2000000000)));
```
