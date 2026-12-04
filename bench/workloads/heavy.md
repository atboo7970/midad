---
midad: "0.1"
module: bench_heavy
---

# heavy

Seconds of real work, not process startup: 2,000,000,000 loop iterations with a
branch and two modular reductions. Every runtime prints the same integer.

```exec
let total = 0;
let i = 0;
while (i < 2000000000) {
  if (i % 7 == 0) {
    total = total + i % 13;
  } else {
    total = total + 1;
  }
  i = i + 1;
}
print(str(total));
```
