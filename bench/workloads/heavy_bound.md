---
midad: "0.1"
module: bench_heavy_bound
---

# heavy_bound

The same work as `heavy.md`, with the loop bound in a variable instead of a
literal, so the comparison is a runtime value rather than a constant the
compiler could fold. Every runtime prints the same integer as `heavy.md`.

```exec
let n = 2000000000;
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
print(str(total));
```
