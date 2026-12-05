---
midad: "0.1"
module: t
---

```exec
let a = 1;
let b = 1;
let i = 3;
while (i <= 20) {
  let c = a + b;
  a = b;
  b = c;
  i = i + 1;
}
print(str(b));
```
