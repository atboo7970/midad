---
midad: "0.1"
module: primebench
---

```fn
function is_prime(n: number): boolean {
  if (n < 2) {
    return false;
  }
  let i = 2;
  while (i * i <= n) {
    if (n % i == 0) {
      return false;
    }
    i = i + 1;
  }
  return true;
}

function count_primes(n: number): number {
  let c = 0;
  let k = 2;
  while (k < n) {
    if (is_prime(k)) {
      c = c + 1;
    }
    k = k + 1;
  }
  return c;
}
```

```exec
print(str(count_primes(20000)));
```
