---
midad: "0.1"
module: pibench
---

```fn
function pi4(): float {
  let s = 0.0;
  let k = 0.0;
  let sign = 1.0;
  while (k < 4000000.0) {
    s = s + sign / (2.0 * k + 1.0);
    sign = 0.0 - sign;
    k = k + 1.0;
  }
  return s * 4.0;
}
```

```exec
print(str(pi4()));
```
