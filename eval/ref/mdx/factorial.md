```fn
function solve(n: number): number {
  let r = 1;
  let i = 2;
  while (i <= n) {
    r = r * i;
    i = i + 1;
  }
  return r;
}
```
