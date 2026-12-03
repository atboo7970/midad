```fn
function solve(s: string): number {
  let parts = split(s, " ");
  let n = 0;
  let i = 0;
  while (i < len(parts)) {
    if (at(parts, i) != "") {
      n = n + 1;
    }
    i = i + 1;
  }
  return n;
}
```
