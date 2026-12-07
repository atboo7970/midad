```fn
function solve(a: string, b: string): bool {
  let x = chars(lower(a));
  let y = chars(lower(b));
  sort(x);
  sort(y);
  return join(x, "") == join(y, "");
}
```
