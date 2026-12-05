---
midad: "0.1"
module: t
---

```exec
let found = 0;
let n = 2;
let line = "";
while (found < 10) {
  let is_p = true;
  let d = 2;
  while (d * d <= n) {
    if (n % d == 0) {
      is_p = false;
    }
    d = d + 1;
  }
  if (is_p) {
    if (found > 0) {
      line = line + " ";
    }
    line = line + str(n);
    found = found + 1;
  }
  n = n + 1;
}
print(line);
```
