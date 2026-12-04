---
midad: "0.1"
module: optiondefault
---

```fn
function positive(n: number): option {
  if (n > 0) {
    return Some(n);
  }
  return None;
}
```

```exec
print(str(int(unwrap_or(positive(-3), 0))));
```
