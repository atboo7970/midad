---
midad: "0.1"
module: names
---

# Split, trim, upper, join

```exec
const raw = "ada,grace,alan";
const names = split(raw, ",");
let i = 0;
while (i < len(names)) {
  print(upper(trim(at(names, i))));
  i = i + 1;
}
print(join(names, " | "));
```
