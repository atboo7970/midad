```fn
function solve(a: number, b: number): number {
  while (b != 0) {
    let t = a % b;
    a = b;
    b = t;
  }
  return a;
}
```
