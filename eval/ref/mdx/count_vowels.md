```fn
function solve(s: string): number {
  let cs = chars(lower(s));
  let n = 0;
  let i = 0;
  while (i < len(cs)) {
    if (contains("aeiou", at(cs, i))) {
      n = n + 1;
    }
    i = i + 1;
  }
  return n;
}
```
