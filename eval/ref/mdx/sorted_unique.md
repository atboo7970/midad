```fn
function solve(nums: list): list {
  let out = [];
  let i = 0;
  let s = sort(nums);
  while (i < len(s)) {
    if (len(out) == 0 or at(out, len(out) - 1) != at(s, i)) {
      out = push(out, at(s, i));
    }
    i = i + 1;
  }
  return out;
}
```
