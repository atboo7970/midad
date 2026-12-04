---
midad: "0.1"
module: bench_maps
---

# maps

```exec
let m = {};
let i = 0;
while (i < 20000) {
  m = put(m, "k" + str(i), i);
  i = i + 1;
}
print(str(len(keys(m))));
```
