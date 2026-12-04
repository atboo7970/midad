---
midad: "0.1"
module: primecount
---

```fn
function is_prime(n: number): boolean {
  if (n < 2) {
    return false;
  }
  let d = 2;
  while (d * d <= n) {
    if (n % d == 0) {
      return false;
    }
    d = d + 1;
  }
  return true;
}
```

```exec
let i = 2;
let n = 0;
while (i < 50) {
  if (is_prime(i)) {
    n = n + 1;
  }
  i = i + 1;
}
print(str(n));
```
