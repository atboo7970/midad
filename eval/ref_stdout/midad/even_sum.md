---
midad: "0.1"
module: t
---

```exec
let i = 1;
let total = 0;
while (i <= 100) {
  if (i % 2 == 0) {
    total = total + i;
  }
  i = i + 1;
}
print(str(total));
```
