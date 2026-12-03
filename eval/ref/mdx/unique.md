```fn
function solve(nums: list): list {
  let out = [];
  let i = 0;
  while (i < len(nums)) {
    if (not contains(out, at(nums, i))) {
      out = push(out, at(nums, i));
    }
    i = i + 1;
  }
  return out;
}
```
