---
midad: "0.1"
module: bench_loops
---

# loops

```exec
let i = 0;
let sum = 0;
while (i < 20000000) {
  sum = sum + i;
  i = i + 1;
}
print(str(sum));
```
