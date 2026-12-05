---
midad: "0.1"
module: t
---

```exec
let s = "the quick brown fox jumps over the lazy dog";
let parts = split(s, " ");
let out = [];
let i = len(parts) - 1;
while (i >= 0) {
  out = push(out, at(parts, i));
  i = i - 1;
}
print(join(out, " "));
```
