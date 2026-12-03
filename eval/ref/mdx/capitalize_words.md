```fn
function solve(s: string): string {
  let parts = split(s, " ");
  let out = [];
  let i = 0;
  while (i < len(parts)) {
    let w = at(parts, i);
    out = push(out, upper(substr(w, 0, 1)) + lower(substr(w, 1, len(w))));
    i = i + 1;
  }
  return join(out, " ");
}
```
