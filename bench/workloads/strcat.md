---
midad: "0.1"
module: bench_strcat
---

# strcat

```exec
let s = "";
let i = 0;
while (i < 5000) {
  s = s + "ab";
  i = i + 1;
}
print(str(len(s)));
```
