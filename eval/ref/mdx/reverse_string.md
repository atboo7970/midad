```fn
function solve(s: string): string {
  let cs = chars(s);
  let out = "";
  let i = len(cs) - 1;
  while (i >= 0) {
    out = out + at(cs, i);
    i = i - 1;
  }
  return out;
}
```
