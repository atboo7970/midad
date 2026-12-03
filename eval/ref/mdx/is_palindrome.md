```fn
function solve(s: string): bool {
  let cs = chars(s);
  let i = 0;
  let j = len(cs) - 1;
  while (i < j) {
    if (at(cs, i) != at(cs, j)) {
      return false;
    }
    i = i + 1;
    j = j - 1;
  }
  return true;
}
```
