---
midad: "0.1"
module: wordcount
---

```exec
const words = split("the cat sat on the cat mat", " ");
let i = 0;
let n = 0;
while (i < len(words)) {
  if (at(words, i) == "cat") {
    n = n + 1;
  }
  i = i + 1;
}
print(str(n));
```
