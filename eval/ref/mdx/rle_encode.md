```fn
function solve(s: string): string {
  let cs = chars(s);
  let out = "";
  let i = 0;
  while (i < len(cs)) {
    let j = i;
    while (j < len(cs) and at(cs, j) == at(cs, i)) {
      j = j + 1;
    }
    out = out + at(cs, i) + str(j - i);
    i = j;
  }
  return out;
}
```
