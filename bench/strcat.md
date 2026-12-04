---
midad: "0.1"
module: strbench
---

```fn
function build(n: number): number {
  let s = "";
  let i = 0;
  while (i < n) {
    s = s + "ab";
    i = i + 1;
  }
  return len(s);
}
```

```exec
print(str(build(20000)));
```
