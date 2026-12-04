---
midad: "0.1"
module: bench_heavy_par
---

# heavy_par

The same work as `heavy.md`, written as a `par` loop: 2,000,000,000
independent iterations with a branch and two modular reductions, summed across
worker threads. On one vCPU this measures the overhead of the parallel form
against the serial one; it cannot measure the speedup, which needs more than one
core. The printed integer must equal `heavy.md`'s.

```exec
let total = 0;
par i in 0..2000000000 with total {
  if (i % 7 == 0) {
    total = total + i % 13;
  } else {
    total = total + 1;
  }
}
print(str(total));
```
