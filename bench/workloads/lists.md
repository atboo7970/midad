---
midad: "0.1"
module: bench_lists
---

# lists

```exec
let xs = [];
let i = 0;
while (i < 20000) {
  xs = push(xs, i);
  i = i + 1;
}
let j = 0;
let sum = 0;
while (j < len(xs)) {
  sum = sum + int(at(xs, j));
  j = j + 1;
}
print(str(sum));
```
