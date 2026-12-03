---
midad: "0.1"
module: maplookup
---

```exec
let m = {};
m = put(m, "one", 1);
m = put(m, "two", 2);
m = put(m, "three", 3);
print(str(int(unwrap_or(get(m, "two"), "0"))));
```
