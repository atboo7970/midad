```fn
function solve(a: string, b: string): bool {
  return join(sort(chars(lower(a))), "") == join(sort(chars(lower(b))), "");
}
```
