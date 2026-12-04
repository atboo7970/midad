---
midad: "0.1"
module: bench_fib
---

# fib

```fn
function fib(n: number): number {
  if (n < 2) {
    return n;
  }
  return fib(n - 1) + fib(n - 2);
}
```

```exec
print(str(fib(27)));
```
