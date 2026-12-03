---
midad: "0.1"
module: evens
---

# Sum of even numbers

```fn
function is_even(n: number): boolean {
  return n % 2 == 0;
}
```

```exec
let total = 0;
let i = 1;
while (i <= 10) {
  if (is_even(i)) {
    total = total + i;
  }
  i = i + 1;
}
print(str(total));
```
