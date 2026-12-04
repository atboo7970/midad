---
midad: "0.1"
module: sumlist
---

```exec
let xs = [];
let i = 1;
while (i <= 100) {
  xs = push(xs, i);
  i = i + 1;
}
let j = 0;
let total = 0;
while (j < len(xs)) {
  total = total + int(at(xs, j));
  j = j + 1;
}
print(str(total));
```
