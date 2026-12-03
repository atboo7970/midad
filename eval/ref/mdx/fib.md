```fn
function solve(n: number): number {
  let a = 0;
  let b = 1;
  let i = 0;
  while (i < n) {
    let t = a + b;
    a = b;
    b = t;
    i = i + 1;
  }
  return a;
}
```
